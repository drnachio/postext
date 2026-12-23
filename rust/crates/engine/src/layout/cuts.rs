//! What a cut between two blocks of a box or a composed frame keeps
//! together: a heading with its text, and the items of a list.
use super::Item;
use crate::vdt::Role;
use serde_json::Value;

#[derive(Clone, Copy)]
pub(super) struct Rules {
    keep_heading: bool,
    left: usize,
    right: usize,
    /// A list of at most this many items stays whole.
    whole: usize,
}

impl Rules {
    pub fn read(settings: &Value) -> Self {
        let body = &settings["bodyText"];
        Self {
            keep_heading: settings["headings"]["keepWithNext"] != false,
            left: if body["avoidOrphansInLists"] == false { 1 } else { 2 },
            right: if body["avoidWidowsInLists"] == false { 1 } else { 2 },
            whole: if body["shortListSplit"] == "avoid" {
                body["shortListMaxItems"].as_u64().unwrap_or(3).min(1_000_000) as usize
            } else {
                0
            },
        }
    }

    /// Whether a piece may end after `head`, with `tail` in the next one.
    pub fn allow<'a>(
        &self,
        head: impl DoubleEndedIterator<Item = &'a Item>,
        tail: impl Iterator<Item = &'a Item>,
    ) -> bool {
        let list = |it: &&Item| matches!(it.role, Role::ListItem(_));
        let mut head = head.rev().peekable();
        let mut tail = tail.peekable();
        let Some(last) = head.peek() else { return true };
        if self.keep_heading && matches!(last.role, Role::Heading(_)) {
            return false;
        }
        if !list(last) || !tail.peek().is_some_and(list) {
            return true;
        }
        let before = head.take(self.whole.max(self.left) + 1).take_while(list).count();
        let after = tail.take(self.whole.max(self.right) + 1).take_while(list).count();
        before >= self.left && after >= self.right && before + after > self.whole
    }
}
