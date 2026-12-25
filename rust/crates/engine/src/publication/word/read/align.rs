//! The fragments of a map written again from the book, matched with the
//! bookmarks of a file exported earlier. The writer names fragments with a
//! counter, so a change in the book moves every name after it. They are
//! matched by their text instead, in order: the equal ones first, then
//! between two of those the ones that share most of their words. What pairs
//! with only a half of itself stays without partner. Changing a passage into
//! its half would drop the other half.
use super::{CancellationToken, Result, review::shortest, trace::counter};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;

#[derive(Clone, Debug)]
pub(super) struct Named<'a> {
    pub id: &'a str,
    pub text: std::borrow::Cow<'a, str>,
}
#[derive(Debug, Default)]
pub(super) struct Alignment {
    /// Name in the map, then the name in the file.
    pub ids: BTreeMap<String, String>,
    /// Fragments of the map with no text in the file.
    pub unplaced: BTreeSet<String>,
    /// Bookmarks of the file with no text in the map.
    pub foreign: BTreeSet<String>,
    /// Fragments without partner that stand where the file lacks as many
    /// names, with those names.
    pub lost: BTreeMap<String, String>,
}

/// A text as it is compared: one space for several, and no case, since an
/// editor can type out the capitals of a style.
pub(super) fn loose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.extend(word.chars().flat_map(char::to_lowercase));
    }
    out
}
fn words(text: &str) -> Vec<String> {
    loose(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}
type Set = HashSet<String>;
fn likeness(a: &Set, b: &Set) -> f64 {
    if a.is_empty() || b.is_empty() {
        return if a.len() == b.len() { 1. } else { 0. };
    }
    a.intersection(b).count() as f64 / a.len().max(b.len()) as f64
}
/// The part of their words that two texts share. None without words.
pub(super) fn shared(a: &str, b: &str) -> f64 {
    let (a, b): (Set, Set) = (words(a).into_iter().collect(), words(b).into_iter().collect());
    if a.is_empty() || b.is_empty() { 0. } else { likeness(&a, &b) }
}
/// Whether `part` reads as the start or the end of `whole`.
fn stands_at(part: &[String], whole: &[String], start: bool) -> bool {
    if part.len() < 2 || part.len() >= whole.len() {
        return false;
    }
    let span = (part.len() + 2).min(whole.len());
    let there: HashSet<_> = if start { &whole[..span] } else { &whole[whole.len() - span..] }.iter().collect();
    part.iter().filter(|w| there.contains(w)).count() as f64 / part.len() as f64 >= 0.8
}

/// Two texts that share this much are one passage, edited.
const SAME: f64 = 0.5;
/// A run this short between two pairs is the same passages rewritten.
const SHORT: usize = 3;
/// Larger products are not weighed.
const WEIGHED: usize = 250_000;

/// The pairs that weigh most together, none crossing another.
pub(super) fn in_order(n: usize, m: usize, weight: impl Fn(usize, usize) -> Option<f64>) -> Vec<(usize, usize)> {
    let at = |i: usize, j: usize| i * (m + 1) + j;
    let mut best = vec![0f64; (n + 1) * (m + 1)];
    let mut own = vec![None; n * m];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let w = weight(i, j);
            own[i * m + j] = w;
            let both = w.map_or(0., |w| w + best[at(i + 1, j + 1)]);
            best[at(i, j)] = both.max(best[at(i + 1, j)]).max(best[at(i, j + 1)]);
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = vec![];
    while i < n && j < m {
        if own[i * m + j].is_some_and(|w| best[at(i, j)] == w + best[at(i + 1, j + 1)]) {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if best[at(i, j)] == best[at(i, j + 1)] {
            j += 1;
        } else {
            i += 1;
        }
    }
    out
}

/// Pairs what stands between two matches. `bounded` when something around
/// it did match, so that the two lists are the same text at all.
fn gap(r: &[Named<'_>], f: &[Named<'_>], bounded: bool, out: &mut Alignment) {
    let ordered = |list: &[Named<'_>]| list.iter().map(|x| words(&x.text)).collect::<Vec<_>>();
    let (ro, fo) = (ordered(r), ordered(f));
    let sets = |list: &[Vec<String>]| list.iter().map(|w| w.iter().cloned().collect::<Set>()).collect::<Vec<_>>();
    let (rw, fw) = (sets(&ro), sets(&fo));
    let mut pairs = if r.len() * f.len() <= WEIGHED {
        in_order(r.len(), f.len(), |i, j| Some(likeness(&rw[i], &fw[j])).filter(|&v| v >= SAME))
    } else {
        vec![]
    };
    if bounded {
        let (mut i, mut j) = (0, 0);
        for (a, b) in pairs.clone().into_iter().chain([(r.len(), f.len())]) {
            if a - i == b - j && a - i <= SHORT {
                pairs.extend((i..a).zip(j..b));
            }
            (i, j) = (a + 1, b + 1);
        }
        pairs.sort_unstable();
    }
    let used: HashSet<_> = pairs.iter().map(|p| p.0).collect();
    let taken: HashSet<_> = pairs.iter().map(|p| p.1).collect();
    let union = |a: &Set, b: &Set| a.union(b).cloned().collect::<Set>();
    pairs.retain(|&(i, j)| {
        let like = likeness(&rw[i], &fw[j]);
        let whole = |k: Option<usize>, start| {
            k.is_some_and(|k| {
                k < f.len()
                    && !taken.contains(&k)
                    && stands_at(&fo[k], &ro[i], start)
                    && likeness(&rw[i], &union(&fw[j], &fw[k])) > like
            })
        };
        let half = |k: Option<usize>, start| {
            k.is_some_and(|k| {
                k < r.len()
                    && !used.contains(&k)
                    && stands_at(&ro[k], &fo[j], start)
                    && likeness(&union(&rw[i], &rw[k]), &fw[j]) > like
            })
        };
        !(whole(j.checked_sub(1), true)
            || whole(Some(j + 1), false)
            || half(i.checked_sub(1), true)
            || half(Some(i + 1), false))
    });
    let used: BTreeMap<_, _> = pairs.iter().copied().collect();
    let taken: HashSet<_> = used.values().copied().collect();
    for (i, x) in r.iter().enumerate() {
        if let Some(&j) = used.get(&i) {
            out.ids.insert(x.id.into(), f[j].id.into());
        } else {
            out.unplaced.insert(x.id.into());
        }
    }
    out.foreign.extend(f.iter().enumerate().filter(|(j, _)| !taken.contains(j)).map(|(_, x)| x.id.to_owned()));
}

/// Match `r`, the fragments of the book as it is now, with `f`, the
/// bookmarks of the file. Both in the order they were written in.
pub(super) fn fragments(r: &[Named<'_>], f: &[Named<'_>], cancel: &CancellationToken) -> Result<Alignment> {
    let mut out = Alignment::default();
    let mut codes = HashMap::new();
    let mut code = |list: &[Named<'_>]| -> Vec<usize> {
        list.iter()
            .map(|x| {
                let next = codes.len();
                *codes.entry(loose(&x.text)).or_insert(next)
            })
            .collect()
    };
    let (a, b) = (code(r), code(f));
    let head = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (x, y) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let hunks: Vec<(Range<usize>, Range<usize>)> = shortest(x, y, cancel)?.map_or_else(
        || vec![(head..head + x.len(), head..head + y.len())],
        |v| v.into_iter().map(|h| (head + h.a..head + h.end, head + h.b..head + h.to)).collect(),
    );
    let (mut i, mut j) = (0, 0);
    for (old, new) in hunks.into_iter().chain([(a.len()..a.len(), b.len()..b.len())]) {
        out.ids.extend(r[i..old.start].iter().zip(&f[j..new.start]).map(|(x, y)| (x.id.to_owned(), y.id.to_owned())));
        let bounded = old.len() < a.len() || new.len() < b.len();
        gap(&r[old.clone()], &f[new.clone()], bounded, &mut out);
        (i, j) = (old.end, new.end);
    }
    Ok(out)
}

/// The fragments without partner that stand where the file lacks names. A
/// file has no gap in its names but where a bookmark went. `range` bounds
/// the names of `r`. Nothing is said past an end that is not known.
pub(super) fn missing(r: &[Named<'_>], file: &HashSet<&str>, start: u64, end: Option<u64>, out: &mut Alignment) {
    let mut from = Some(start);
    let mut i = 0;
    while i < r.len() {
        if !out.unplaced.contains(r[i].id) {
            from = out.ids.get(r[i].id).and_then(|id| counter(id)).map(|n| n + 1);
            i += 1;
            continue;
        }
        let run = r[i..].iter().take_while(|x| out.unplaced.contains(x.id)).count();
        let next = match r.get(i + run) {
            Some(x) => out.ids.get(x.id).and_then(|id| counter(id)),
            None => end,
        };
        if let (Some(from), Some(next)) = (from, next)
            && next.saturating_sub(from) <= (r.len() + file.len()) as u64
        {
            let gone: Vec<_> = (from..next)
                .map(|n| super::map::base36(n as usize))
                .filter(|name| !file.contains(name.as_str()))
                .collect();
            if gone.len() == run {
                out.lost.extend(r[i..i + run].iter().map(|x| x.id.to_owned()).zip(gone));
            }
        }
        i += run;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn named<'a>(list: &[(&'a str, &'a str)]) -> Vec<Named<'a>> {
        list.iter().map(|&(id, text)| Named { id, text: text.into() }).collect()
    }
    fn run(r: &[(&str, &str)], f: &[(&str, &str)]) -> Alignment {
        fragments(&named(r), &named(f), &CancellationToken::new()).unwrap()
    }
    fn pairs(a: &Alignment) -> Vec<(&str, &str)> {
        a.ids.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
    }
    #[test]
    fn names_follow_a_passage_that_the_book_gained() {
        let out = run(
            &[("0", "One"), ("1", "Written since"), ("2", "A long day ends"), ("3", "Last")],
            &[("0", "ONE"), ("1", "A long  night ends"), ("2", "Last")],
        );
        assert_eq!(pairs(&out), [("0", "0"), ("2", "1"), ("3", "2")]);
        assert_eq!(out.unplaced.iter().collect::<Vec<_>>(), ["1"]);
        assert!(out.foreign.is_empty());
    }
    #[test]
    fn a_word_of_its_own_pairs_by_its_place() {
        let out = run(&[("0", "a"), ("1", "blue"), ("2", "c")], &[("0", "a"), ("1", "red"), ("2", "c")]);
        assert_eq!(out.ids["1"], "1");
        let out = run(&[("0", "blue sea")], &[("0", "green field")]);
        assert!(out.ids.is_empty() && out.foreign.len() == 1 && out.unplaced.len() == 1);
    }
    #[test]
    fn no_passage_pairs_with_its_half() {
        let whole = "The sea was calm that morning. Nobody spoke on deck until noon.";
        let (a, b) = ("The sea was calm that morning.", "Nobody spoke on deck until noon.");
        let out = run(&[("0", "In"), ("1", whole), ("2", "Out")], &[("0", "In"), ("1", a), ("2", b), ("3", "Out")]);
        assert_eq!(pairs(&out), [("0", "0"), ("2", "3")]);
        assert_eq!(out.foreign.len(), 2);
    }
    #[test]
    fn the_names_a_file_lacks_go_to_the_fragments_that_stand_there() {
        let r = named(&[("0", "In"), ("1", "Gone"), ("2", "Out")]);
        let f = named(&[("0", "In"), ("2", "Out")]);
        let mut out = fragments(&r, &f, &CancellationToken::new()).unwrap();
        let names = f.iter().map(|x| x.id).collect();
        missing(&r, &names, 0, Some(3), &mut out);
        assert_eq!(out.lost["1"], "1");
        // With a passage gained there too nothing tells the two apart.
        let r = named(&[("0", "In"), ("1", "Gone"), ("2", "New"), ("3", "Out")]);
        let mut out = fragments(&r, &f, &CancellationToken::new()).unwrap();
        missing(&r, &names, 0, Some(3), &mut out);
        assert!(out.lost.is_empty());
    }
}
