//! Scripts at the four corners of a base, one of each at most.
use super::{Error, Node, Result, Writer};
use std::fmt::Write;

impl Writer {
    pub(super) fn corners(&mut self, n: &Node, display: bool) -> Result<()> {
        let c = n.children();
        let at = c.iter().position(|n| n.name() == "mprescripts").unwrap_or(c.len());
        let after = c.get(1..at).unwrap_or_default();
        let before = c.get(at + 1..).unwrap_or_default();
        if [after, before].iter().any(|s| !matches!(s.len(), 0 | 2)) {
            return Err(Error::Unsupported("Office Math scripts in more than one place of a corner".into()));
        }
        let set = |n: &[Node], i: usize| n.get(i).is_some_and(|n| n.name() != "none");
        let left = set(before, 0) || set(before, 1);
        if left {
            self.out.push_str("<m:sPre>");
            for (i, tag) in ["sub", "sup"].into_iter().enumerate() {
                self.slot(tag, before.get(i).filter(|_| set(before, i)), false)?
            }
            self.out.push_str("<m:e>");
        }
        let tag = match (set(after, 0), set(after, 1)) {
            (true, true) => "sSubSup",
            (true, false) => "sSub",
            (false, true) => "sSup",
            _ => "",
        };
        if tag.is_empty() {
            self.row(&c[..c.len().min(1)], display)?
        } else {
            write!(self.out, "<m:{tag}>")?;
            self.slot("e", c.first(), display)?;
            for (i, name) in ["sub", "sup"].into_iter().enumerate() {
                if set(after, i) {
                    self.slot(name, after.get(i), false)?
                }
            }
            write!(self.out, "</m:{tag}>")?
        }
        if left {
            self.out.push_str("</m:e></m:sPre>")
        }
        Ok(())
    }
}
