//! The operators of a content stream.
use super::object::{Lexer, Object, ROOM, Token, space};
use std::ops::Range;

/// One operator with what stands before it.
pub(super) struct Op<'a> {
    pub name: &'a [u8],
    pub operands: &'a [Object],
    /// Its bytes, from the first operand on.
    pub at: Range<usize>,
}

/// Visit the operators. A picture inside the stream is one operator `BI`
/// with its keys and values.
pub(super) fn each(data: &[u8], mut visit: impl FnMut(&Op<'_>)) {
    let mut lexer = Lexer::new(data, 0);
    let mut operands = vec![];
    let mut start = None;
    loop {
        lexer.blanks();
        let here = lexer.at;
        let Some(token) = lexer.token() else { return };
        let first = *start.get_or_insert(here);
        match token {
            Token::Word(name) => {
                if name == b"BI" {
                    operands.clear();
                    while let Some(token) = lexer.token() {
                        match token {
                            Token::Word(b"ID") => break,
                            Token::Word(_) => (),
                            token => operands.extend(lexer.value(token, false, 8)),
                        }
                    }
                    lexer.at = picture_end(data, lexer.at);
                }
                visit(&Op { name, operands: &operands, at: first..lexer.at });
                operands.clear();
                start = None;
                lexer.room = ROOM;
            }
            // More than any operator takes is not kept.
            token => {
                if let Some(value) = lexer.value(token, false, 32)
                    && operands.len() < 64
                {
                    operands.push(value);
                }
            }
        }
    }
}

/// The place after the `EI` of a picture, whose data can hold these letters.
fn picture_end(data: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    while let Some(found) = data.get(at..).and_then(|d| d.windows(2).position(|w| w == b"EI")) {
        let end = at + found + 2;
        let after = &data[end..data.len().min(end + 12)];
        let alone = space(data[end - 3]) && after.first().is_none_or(|&b| space(b));
        if alone && after.iter().all(|&b| space(b) || (0x20..0x7f).contains(&b)) {
            return end;
        }
        at = end - 1;
    }
    data.len()
}

/// What the marks of a stream mean to the file that takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    /// The structure of the source, which stays behind.
    pub structure: bool,
    /// Its layers.
    pub layers: bool,
}

/// The stream without the marks that have no meaning in the new file, and
/// with an end for each `q` and mark. `None` if nothing has to change.
pub(super) fn settle(data: &[u8], drop: Marks) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut done = 0;
    let mut open: Vec<bool> = vec![];
    let mut states = 0usize;
    each(data, |op| {
        let layer = op.name == b"BDC" && op.operands.first().is_some_and(|o| o.is("OC"));
        let keep = match op.name {
            b"BMC" | b"BDC" => {
                let keep = !if layer { drop.layers } else { drop.structure };
                open.push(keep);
                keep
            }
            // Without a start it would end a mark of the book.
            b"EMC" => open.pop() == Some(true),
            b"MP" | b"DP" => !drop.structure,
            b"q" => {
                states += 1;
                true
            }
            b"Q" if states == 0 => false,
            b"Q" => {
                states -= 1;
                true
            }
            _ => true,
        };
        if !keep {
            out.extend_from_slice(&data[done..op.at.start]);
            done = op.at.end;
        }
    });
    let ends = open.iter().filter(|o| **o).count();
    if done == 0 && ends == 0 && states == 0 {
        return None;
    }
    out.extend_from_slice(&data[done..]);
    out.push(b'\n');
    out.extend(b"Q\n".repeat(states));
    out.extend(b"EMC\n".repeat(ends));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structure_goes_and_layers_stay_balanced() {
        let text = b"/P <</MCID 0>> BDC q /OC /L BDC (EMC) Tj EMC EMC Q Q /T /X DP\n1 w";
        let kept = settle(text, Marks { structure: true, layers: false }).unwrap();
        let kept = String::from_utf8(kept).unwrap();
        assert_eq!(kept.split_whitespace().collect::<Vec<_>>().join(" "), "q /OC /L BDC (EMC) Tj EMC Q 1 w");
        let all = settle(text, Marks { structure: true, layers: true }).unwrap();
        assert!(!String::from_utf8(all).unwrap().contains("BDC"));
        assert_eq!(settle(b"q 1 0 0 rg /A BMC EMC Q", Marks::default()), None);
        assert_eq!(settle(b"q /A BMC q", Marks::default()).unwrap(), b"q /A BMC q\nQ\nQ\nEMC\n");
        assert_eq!(settle(b"EMC Q", Marks::default()).unwrap(), b" \n");
    }

    #[test]
    fn the_data_of_a_picture_is_no_operator() {
        let mut data = b"q BI /W 2 /CS /RGB /IM false ID \x00 EI \xff\xfe Q rg (".to_vec();
        data.extend(b"\nEI Q");
        let mut names = vec![];
        each(&data, |op| {
            names.push(String::from_utf8_lossy(op.name).into_owned());
            assert_eq!(op.operands.len(), if op.name == b"BI" { 6 } else { 0 });
        });
        assert_eq!(names, ["q", "BI", "Q"]);
    }
}
