//! Object offsets are the only part of the finished byte stream retained
//! separately. Callers may refer to a page or a font before writing it.
use crate::{Error, Result};
use postext_compress::ZlibEncoder;
use std::fmt::{self, Write};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Ref(usize);
impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} 0 R", self.0)
    }
}

pub(super) struct File {
    data: Vec<u8>,
    encoder: ZlibEncoder,
    positions: Vec<usize>,
    limit: usize,
}
impl File {
    pub fn new(version: &str, limit: usize, mut data: Vec<u8>) -> Result<Self> {
        data.clear();
        let mut file = Self { data, encoder: ZlibEncoder::default(), positions: vec![0], limit };
        file.push(format!("%PDF-{version}\n").as_bytes())?;
        file.push(b"%\xC4\xE5\xF2\xE5\n")?;
        Ok(file)
    }
    fn push(&mut self, data: &[u8]) -> Result<()> {
        if self.limit - self.data.len() < data.len() {
            return Err(Error::Limit("publication bytes"));
        }
        self.data.extend_from_slice(data);
        Ok(())
    }
    pub fn reserve(&mut self) -> Ref {
        let id = Ref(self.positions.len());
        self.positions.push(0);
        id
    }
    fn start(&mut self, id: Ref) -> Result<()> {
        if self.positions[id.0] != 0 {
            return Err(Error::Export("duplicate PDF object".into()));
        }
        self.positions[id.0] = self.data.len();
        self.push(format!("{} 0 obj\n", id.0).as_bytes())
    }
    pub fn write(&mut self, id: Ref, body: &str) -> Result<()> {
        self.start(id)?;
        self.push(body.as_bytes())?;
        self.push(b"\nendobj\n")
    }
    pub fn add(&mut self, body: &str) -> Result<Ref> {
        let id = self.reserve();
        self.write(id, body)?;
        Ok(id)
    }
    /// Stream dictionaries are supplied without the outer brackets.
    pub fn stream(&mut self, fields: &str, data: &[u8], compress: bool) -> Result<Ref> {
        // The borrowed encoded bytes stay live while writing the object header.
        let mut encoder = std::mem::take(&mut self.encoder);
        let (filter, bytes) = if compress && data.len() > 64 {
            let packed = encoder.compress(data, 6);
            if packed.len() < data.len() { (" /Filter /FlateDecode", packed) } else { ("", data) }
        } else {
            ("", data)
        };
        let id = self.reserve();
        self.start(id)?;
        self.push(format!("<< {fields}{filter} /Length {} >>\nstream\n", bytes.len()).as_bytes())?;
        self.push(bytes)?;
        self.encoder = encoder;
        self.push(b"\nendstream\nendobj\n")?;
        Ok(id)
    }
    pub fn finish(mut self, root: Ref, info: Option<Ref>) -> Result<Vec<u8>> {
        let count = self.positions.len();
        let start = self.data.len();
        if start as u64 > 9_999_999_999 {
            return Err(Error::Limit("classic PDF offset"));
        }
        let id = Uuid::new_v5(&Uuid::NAMESPACE_OID, &self.data).simple();
        self.push(format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes())?;
        let mut line = String::with_capacity(20);
        for n in 1..count {
            let at = self.positions[n];
            if at == 0 {
                return Err(Error::Export(format!("unresolved PDF object {n}")));
            }
            line.clear();
            writeln!(line, "{at:010} 00000 n ").unwrap();
            self.push(line.as_bytes())?;
        }
        let info = info.map_or(String::new(), |r| format!(" /Info {r}"));
        self.push(
            format!("trailer\n<< /Size {count} /Root {root}{info} /ID [<{id}><{id}>] >>\nstartxref\n{start}\n%%EOF\n")
                .as_bytes(),
        )?;
        Ok(self.data)
    }
}

pub(super) use super::super::xml::Number as Num;
pub(super) fn name(s: &str) -> String {
    let mut out = String::from("/");
    for b in s.bytes() {
        if b.is_ascii_graphic() && !b"#%()/<>[]{}".contains(&b) {
            out.push(b as char)
        } else {
            write!(out, "#{b:02X}").unwrap()
        }
    }
    out
}
pub(super) fn utf16(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 4);
    for u in s.encode_utf16() {
        write!(out, "{u:04X}").unwrap()
    }
    out
}
pub(super) fn string(s: &str) -> String {
    if s.bytes().all(|b| (32..=126).contains(&b)) {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('(');
        for c in s.chars() {
            if matches!(c, '(' | ')' | '\\') {
                out.push('\\')
            }
            out.push(c)
        }
        out.push(')');
        out
    } else {
        format!("<FEFF{}>", utf16(s))
    }
}
pub(super) fn refs(ids: &[Ref]) -> String {
    let mut out = String::from("[");
    for id in ids {
        write!(out, " {id}").unwrap()
    }
    out.push_str(" ]");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_and_names_cannot_break_out_of_their_pdf_token() {
        assert_eq!(string("(x)\\a"), r"(\(x\)\\a)");
        assert_eq!(string("x\n😎"), "<FEFF0078000AD83DDE0E>");
        assert_eq!(name("A/B #\u{00f1}"), "/A#2FB#20#23#C3#B1");
        assert_eq!(Num(-0.000000001).to_string(), "0");
        assert_eq!(Num(0.000070002).to_string(), "0.00007");
    }
    #[test]
    fn streams_preserve_the_smaller_encoding_and_obey_the_output_cap() {
        let input = b"Station Three ".repeat(5000);
        let noise: Vec<u8> = (0..=255).collect();
        let packed = postext_compress::zlib(&input, 6);
        let mut file = File::new("1.7", 1_000_000, Vec::new()).unwrap();
        for (data, compress, expected) in [
            (input.as_slice(), true, packed.as_slice()),
            (b"", true, b"".as_slice()),
            (b"x", true, b"x".as_slice()),
            (&noise, true, &noise),
            (&input, false, &input),
            (&input, true, &packed),
        ] {
            let id = file.stream("", data, compress).unwrap();
            let object = &file.data[file.positions[id.0]..];
            let filter = if expected.len() < data.len() { " /Filter /FlateDecode" } else { "" };
            let header = format!("{} 0 obj\n<< {filter} /Length {} >>\nstream\n", id.0, expected.len());
            let bytes = object.strip_prefix(header.as_bytes()).unwrap().strip_suffix(b"\nendstream\nendobj\n").unwrap();
            assert_eq!(bytes, expected);
        }
        let mut file = File::new("1.7", 96, Vec::new()).unwrap();
        assert_eq!(file.stream("", &input, true), Err(Error::Limit("publication bytes")));
    }

    #[test]
    fn forward_references_and_size_limits_are_checked() {
        let mut file = File::new("1.7", 1024, Vec::new()).unwrap();
        let first = file.reserve();
        let last = file.add(&format!("[{first}]")).unwrap();
        assert!(file.finish(last, None).is_err());
        let mut file = File::new("1.7", 48, Vec::new()).unwrap();
        let root = file.add("<<>>").unwrap();
        assert!(file.write(root, "<<>>").is_err());
        assert_eq!(file.finish(root, None), Err(Error::Limit("publication bytes")));
    }
}
