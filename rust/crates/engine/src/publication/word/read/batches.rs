//! Bound the lifetime of Word body subtrees without reconstructing the
//! original XML from events. The pull reader only identifies safe cuts.
//! roxmltree still validates all bytes and resolves all namespaces.
use super::{CancellationToken, Error, ReadOptions, Result, invalid};
use postext_compress::ZipReader;
use quick_xml::{Reader, events::Event};
use roxmltree::{Document, ParsingOptions};
use std::io::{self, BufRead, Read};

pub(super) const TARGET: usize = 512 << 10;
const REFILL: usize = 64 << 10;

// A bounded lookahead buffer that keeps the consumed prefix intact until
// the last complete child. Never let a long text node or attribute grow
// the pull reader's event buffer beyond the batch allowance.
struct Input<'a> {
    stream: ZipReader<'a>,
    cancel: &'a CancellationToken,
    bytes: Vec<u8>,
    pos: usize,
    limit: usize,
    limited: bool,
}
impl BufRead for Input<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.pos == self.bytes.len() {
            if self.cancel.check().is_err() {
                return Err(io::Error::other("cancelled"));
            }
            let available = self.stream.fill_buf()?;
            let n = available.len().min(REFILL).min(self.limit - self.pos);
            if n == 0 && !available.is_empty() {
                self.limited = true;
                return Err(io::Error::other("Word XML batch limit"));
            }
            self.bytes.extend_from_slice(&available[..n]);
            self.stream.consume(n);
        }
        Ok(&self.bytes[self.pos..])
    }
    fn consume(&mut self, n: usize) {
        self.pos += n;
    }
}
impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let data = self.fill_buf()?;
        let n = data.len().min(buf.len());
        buf[..n].copy_from_slice(&data[..n]);
        self.consume(n);
        Ok(n)
    }
}

fn tree(bytes: &[u8], limit: u32) -> Result<Document<'_>> {
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("invalid UTF-8 main story"))?;
    let options = ParsingOptions { allow_dtd: false, nodes_limit: limit, ..Default::default() };
    Document::parse_with_options(text, options).map_err(|e| invalid(format!("main story: {e}")))
}

struct Budget {
    left: u32,
    wrapper: u32,
}
impl Budget {
    fn parse(&mut self, bytes: &[u8], visit: &mut impl FnMut(&Document<'_>) -> Result<()>) -> Result<()> {
        let doc = tree(bytes, self.left.saturating_add(self.wrapper))?;
        let count = u32::try_from(doc.descendants().count()).map_err(|_| Error::Limit("Word XML nodes"))?;
        self.left = self.left.checked_sub(count.saturating_sub(self.wrapper)).ok_or(Error::Limit("Word XML nodes"))?;
        visit(&doc)
    }
}

pub(super) fn read(
    stream: ZipReader<'_>,
    options: &ReadOptions,
    cancel: &CancellationToken,
    mut visit: impl FnMut(&Document<'_>) -> Result<()>,
) -> Result<()> {
    let limit = options.xml_batch_bytes;
    let target = TARGET.min(limit / 2);
    let mut budget = Budget { left: options.xml_nodes, wrapper: 0 };
    let mut reader = Reader::from_reader(Input { stream, cancel, bytes: Vec::new(), pos: 0, limit, limited: false });
    let mut event = Vec::new();
    let mut depth = 0usize;
    let mut inside = false;
    let mut prefix = 0;
    let mut suffix = vec![];
    let mut root = vec![];
    loop {
        event.clear();
        let token = match reader.read_event_into(&mut event) {
            Ok(ev) => ev,
            Err(e) => {
                cancel.check()?;
                if reader.get_ref().limited {
                    return Err(Error::Limit("Word XML batch"));
                }
                return Err(invalid(format!("main story: {e}")));
            }
        };
        let cut = match token {
            Event::DocType(_) => return Err(invalid("unexpected DTD in main story")),
            Event::Start(name) => {
                if depth == 0 {
                    root = name.name().as_ref().as_bytes().to_vec();
                } else if depth == 1 && name.local_name().as_ref() == "body" {
                    if prefix != 0 {
                        return Err(invalid("duplicate document body"));
                    }
                    inside = true;
                    prefix = reader.get_ref().pos;
                    suffix.extend_from_slice(b"</");
                    suffix.extend_from_slice(name.name().as_ref().as_bytes());
                    suffix.extend_from_slice(b"></");
                    suffix.extend_from_slice(&root);
                    suffix.push(b'>');
                }
                depth += 1;
                if depth > 512 {
                    return Err(Error::Limit("Word XML depth"));
                }
                false
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or_else(|| invalid("unpaired closing tag"))?;
                if depth == 1 {
                    inside = false;
                }
                depth == 2
            }
            Event::Empty(_) => depth == 2,
            Event::Eof => break,
            _ => false,
        };
        if !inside || !cut || reader.get_ref().pos - prefix < target {
            continue;
        }
        cancel.check()?;
        let input = reader.get_mut();
        let tail = input.bytes.split_off(input.pos);
        input.bytes.extend_from_slice(&suffix);
        budget.parse(&input.bytes, &mut visit)?;
        input.bytes.truncate(prefix);
        if budget.wrapper == 0 {
            // The namespace context and any preamble nodes are charged
            // once, including when a processing instruction was present.
            input.bytes.extend_from_slice(&suffix);
            budget.wrapper = tree(&input.bytes, options.xml_nodes)?.descendants().count() as u32;
            input.bytes.truncate(prefix);
        }
        input.bytes.extend_from_slice(&tail);
        input.pos = prefix;
    }
    cancel.check()?;
    let input = reader.into_inner();
    if depth != 0 || input.pos != input.bytes.len() {
        return Err(invalid("incomplete main story"));
    }
    input.stream.finish().map_err(|e| invalid(format!("main story archive: {e:?}")))?;
    budget.parse(&input.bytes, &mut visit)
}
