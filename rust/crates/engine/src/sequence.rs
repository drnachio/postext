//! A persistent sequence with additive subtree totals. A block counts
//! UTF-8 bytes and UTF-16 units. A page counts placed line findings.
//! An edit copies a logarithmic path. Leaves may contain entire shaped pages.
use crate::Offset;
use std::ops::{Add, Range};
use std::sync::Arc;

type Link<T, E> = Option<Arc<Node<T, E>>>;

#[derive(Debug)]
pub(crate) struct Sequence<T, E = Offset>(Link<T, E>);

impl<T, E> Clone for Sequence<T, E> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

#[derive(Debug)]
struct Node<T, E> {
    count: usize,
    extent: E,
    depth: u8,
    kind: Kind<T, E>,
}

#[derive(Debug)]
enum Kind<T, E> {
    Leaf(T),
    Branch(Arc<Node<T, E>>, Arc<Node<T, E>>),
}

impl<T, E: Copy + Add<Output = E>> Node<T, E> {
    fn pair(a: Arc<Self>, b: Arc<Self>) -> Arc<Self> {
        Arc::new(Self {
            count: a.count + b.count,
            extent: a.extent + b.extent,
            depth: 1 + a.depth.max(b.depth),
            kind: Kind::Branch(a, b),
        })
    }

    fn children(&self) -> (Arc<Self>, Arc<Self>) {
        match &self.kind {
            Kind::Branch(a, b) => (a.clone(), b.clone()),
            Kind::Leaf(_) => unreachable!("only a branch can be two levels taller"),
        }
    }

    // After a recursive join, at most one side is two levels taller.
    fn balance(a: Arc<Self>, b: Arc<Self>) -> Arc<Self> {
        if a.depth > b.depth + 1 {
            let (left, mid) = a.children();
            if mid.depth > left.depth {
                let (x, y) = mid.children();
                return Self::pair(Self::pair(left, x), Self::pair(y, b));
            }
            return Self::pair(left, Self::pair(mid, b));
        }
        if b.depth > a.depth + 1 {
            let (mid, right) = b.children();
            if mid.depth > right.depth {
                let (x, y) = mid.children();
                return Self::pair(Self::pair(a, x), Self::pair(y, right));
            }
            return Self::pair(Self::pair(a, mid), right);
        }
        Self::pair(a, b)
    }

    fn join(a: Arc<Self>, b: Arc<Self>) -> Arc<Self> {
        if a.depth > b.depth + 1 {
            let (left, mid) = a.children();
            return Self::balance(left, Self::join(mid, b));
        }
        if b.depth > a.depth + 1 {
            let (mid, right) = b.children();
            return Self::balance(Self::join(a, mid), right);
        }
        Self::pair(a, b)
    }

    fn append(a: Link<T, E>, b: Link<T, E>) -> Link<T, E> {
        match (a, b) {
            (Some(a), Some(b)) => Some(Self::join(a, b)),
            (a, b) => a.or(b),
        }
    }

    fn split(node: Link<T, E>, at: usize) -> (Link<T, E>, Link<T, E>) {
        let Some(node) = node else { return (None, None) };
        if at == 0 {
            return (None, Some(node));
        }
        if at >= node.count {
            return (Some(node), None);
        }
        let (a, b) = node.children();
        if at < a.count {
            let (left, mid) = Self::split(Some(a), at);
            (left, Self::append(mid, Some(b)))
        } else {
            let (mid, right) = Self::split(Some(b), at - a.count);
            (Self::append(Some(a), mid), right)
        }
    }
}

impl<T, E: Copy + Default + Add<Output = E>> Sequence<T, E> {
    pub fn from_items(items: impl IntoIterator<Item = (T, E)>) -> Self {
        let mut nodes: Vec<_> = items
            .into_iter()
            .map(|(value, extent)| Arc::new(Node { count: 1, depth: 1, extent, kind: Kind::Leaf(value) }))
            .collect();
        while nodes.len() > 1 {
            let mut parents = Vec::with_capacity(nodes.len().div_ceil(2));
            let mut iter = nodes.into_iter();
            while let Some(left) = iter.next() {
                parents.push(match iter.next() {
                    Some(right) => Node::join(left, right),
                    None => left,
                });
            }
            nodes = parents;
        }
        Self(nodes.pop())
    }

    pub fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |n| n.count)
    }

    pub fn extent(&self) -> E {
        self.0.as_ref().map_or(E::default(), |n| n.extent)
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        self.locate(|n, _| index < n).map(|(_, _, v)| v)
    }

    pub fn prefix(&self, end: usize) -> E {
        if end == self.len() {
            return self.extent();
        }
        self.locate(|n, _| end < n).map_or(E::default(), |(_, prefix, _)| prefix)
    }

    /// The first leaf whose cumulative end satisfies a monotone predicate.
    pub fn locate(&self, before: impl Fn(usize, E) -> bool) -> Option<(usize, E, &T)> {
        let mut node = self.0.as_deref()?;
        if !before(node.count, node.extent) {
            return None;
        }
        let (mut index, mut offset) = (0, E::default());
        loop {
            match &node.kind {
                Kind::Leaf(value) => return Some((index, offset, value)),
                Kind::Branch(a, _) if before(index + a.count, offset + a.extent) => node = a,
                Kind::Branch(a, b) => {
                    index += a.count;
                    offset = offset + a.extent;
                    node = b;
                }
            }
        }
    }

    pub fn replace(&self, index: usize, item: T, extent: E) -> Self {
        self.splice(index..index + 1, Self::from_items([(item, extent)]))
    }

    pub fn splice(&self, range: Range<usize>, insert: Self) -> Self {
        debug_assert!(range.start <= range.end && range.end <= self.len());
        let (before, rest) = Node::split(self.0.clone(), range.start);
        let (_, after) = Node::split(rest, range.len());
        Self(Node::append(Node::append(before, insert.0), after))
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.iter_from(0)
    }

    /// Descend once to the start of a suffix. The stack holds the right
    /// siblings that still need visiting, never the skipped leaves.
    pub fn iter_from(&self, mut start: usize) -> impl Iterator<Item = &T> {
        let mut stack = Vec::new();
        if let Some(mut node) = self.0.as_deref().filter(|n| start < n.count) {
            while start > 0 {
                let Kind::Branch(left, right) = &node.kind else { unreachable!("start inside a leaf") };
                if start < left.count {
                    stack.push(right.as_ref());
                    node = left;
                } else {
                    start -= left.count;
                    node = right;
                }
            }
            stack.push(node);
        }
        Self::walk::<false>(stack)
    }

    pub fn iter_rev(&self) -> impl Iterator<Item = &T> {
        Self::walk::<true>(self.0.as_deref().into_iter().collect())
    }

    fn walk<const REVERSE: bool>(mut stack: Vec<&Node<T, E>>) -> impl Iterator<Item = &T> {
        std::iter::from_fn(move || {
            while let Some(node) = stack.pop() {
                match &node.kind {
                    Kind::Leaf(value) => return Some(value),
                    Kind::Branch(a, b) => {
                        let (first, last) = if REVERSE { (b, a) } else { (a, b) };
                        stack.push(last);
                        stack.push(first);
                    }
                }
            }
            None
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_balanced<T>(node: &Node<T, Offset>) {
        if let Kind::Branch(a, b) = &node.kind {
            assert!(a.depth.abs_diff(b.depth) <= 1);
            assert_balanced(a);
            assert_balanced(b);
        }
    }

    #[test]
    fn suffix_iteration_matches_a_slice_across_splices() {
        let items = |range: Range<usize>| Sequence::from_items(range.map(|n| (n, 1usize)));
        let tree = items(0..147).splice(8..121, items(200..283));
        let flat: Vec<_> = (0..8).chain(200..283).chain(121..147).collect();
        assert!(tree.iter_rev().eq(flat.iter().rev()));
        for start in 0..=flat.len() + 1 {
            assert!(tree.iter_from(start).eq(flat.iter().skip(start)));
        }
        assert_eq!(items(0..0).iter_from(0).next(), None);
    }

    #[test]
    fn splices_match_a_vector_and_keep_a_balanced_tree() {
        let mut state = 0x684d8715u32;
        let mut random = |bound: usize| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as usize % bound
        };
        let mut items = Vec::new();
        let mut tree = Sequence::from_items([]);
        for _ in 0..2000 {
            let at = random(items.len() + 1);
            let end = (at + random(11)).min(items.len());
            let next: Vec<_> = (0..random(12)).map(|_| random(100)).collect();
            let added = Sequence::from_items(next.iter().map(|&x| (x, Offset { utf8: x, utf16: 1 })));
            tree = tree.splice(at..end, added);
            items.splice(at..end, next);
            assert!(tree.iter().eq(&items));
            assert_eq!(tree.extent().utf8, items.iter().sum::<usize>());
            assert_eq!(tree.prefix(at).utf8, items[..at].iter().sum::<usize>());
            if let Some(root) = tree.0.as_ref() {
                assert_balanced(root);
            }
        }
    }
}
