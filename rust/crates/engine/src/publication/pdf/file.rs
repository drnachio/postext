//! Object offsets are the only part of the finished byte stream retained
//! separately. Callers may refer to a page or a font before writing it.
use crate::{Error, Result, parallel};
use postext_compress::ZlibEncoder;
use std::borrow::Cow;
use std::fmt::{self, Write};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Ref(usize);
impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} 0 R", self.0)
    }
}

/// Bytes that wait at most to be compressed together.
const WINDOW: usize = 16 << 20;
/// Bytes under which threads cost more than they give.
const ENOUGH: usize = 256 << 10;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Packing {
    Plain,
    Smaller,
    // Predicted image samples must always carry a Flate filter.
    #[cfg(feature = "raster")]
    Runs,
}

/// A stream that several workers will compress.
struct Waiting {
    id: Ref,
    fields: String,
    data: Vec<u8>,
    packing: Packing,
    /// How many of the later objects come before it.
    after: usize,
}

pub(super) struct File {
    data: Vec<u8>,
    encoder: ZlibEncoder,
    workers: usize,
    waiting: Vec<Waiting>,
    weight: usize,
    /// Objects written while some stream waits. They stand in the file
    /// after the ones that were asked for before them.
    later: Vec<(Ref, Vec<u8>)>,
    positions: Vec<usize>,
    limit: usize,
}
impl File {
    pub fn new(version: &str, limit: usize, mut data: Vec<u8>) -> Result<Self> {
        data.clear();
        let mut file = Self {
            data,
            encoder: ZlibEncoder::default(),
            workers: 1,
            waiting: Vec::new(),
            weight: 0,
            later: Vec::new(),
            positions: vec![0],
            limit,
        };
        file.push(format!("%PDF-{version}\n").as_bytes())?;
        file.push(b"%\xC4\xE5\xF2\xE5\n")?;
        Ok(file)
    }
    /// Let several workers compress the streams. The bytes stay the same.
    pub fn with_workers(mut self, workers: usize) -> Self {
        self.workers = workers;
        self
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
        if !self.waiting.is_empty() {
            self.later.push((id, body.as_bytes().to_vec()));
            return Ok(());
        }
        self.object(id, body.as_bytes())
    }
    fn object(&mut self, id: Ref, body: &[u8]) -> Result<()> {
        self.start(id)?;
        self.push(body)?;
        self.push(b"\nendobj\n")
    }
    pub fn add(&mut self, body: &str) -> Result<Ref> {
        let id = self.reserve();
        self.write(id, body)?;
        Ok(id)
    }
    /// Stream dictionaries are supplied without the outer brackets.
    pub fn stream(&mut self, fields: &str, data: &[u8], compress: bool) -> Result<Ref> {
        let id = self.reserve();
        self.fill(id, fields, data, compress)?;
        Ok(id)
    }
    /// The same for an object that something has referred to.
    pub fn fill(&mut self, id: Ref, fields: &str, data: &[u8], compress: bool) -> Result<()> {
        let packing = if compress && data.len() > 64 { Packing::Smaller } else { Packing::Plain };
        self.stream_data(id, fields, Cow::Borrowed(data), packing)
    }

    /// Take ownership of the filtered rows so parallel writers need no copy.
    #[cfg(feature = "raster")]
    pub fn predicted(&mut self, fields: &str, data: Vec<u8>) -> Result<Ref> {
        let id = self.reserve();
        self.stream_data(id, fields, Cow::Owned(data), Packing::Runs)?;
        Ok(id)
    }

    fn stream_data(&mut self, id: Ref, fields: &str, data: Cow<'_, [u8]>, packing: Packing) -> Result<()> {
        if self.workers > 1 && (packing != Packing::Plain || !self.waiting.is_empty()) {
            return self.wait(id, fields, data, packing);
        }
        // The borrowed encoded bytes stay live while writing the object header.
        let mut encoder = std::mem::take(&mut self.encoder);
        let (filter, bytes) = encode(&mut encoder, &data, packing);
        self.stored(id, fields, filter, bytes)?;
        self.encoder = encoder;
        Ok(())
    }
    fn stored(&mut self, id: Ref, fields: &str, filter: &str, bytes: &[u8]) -> Result<()> {
        self.start(id)?;
        self.push(format!("<< {fields}{filter} /Length {} >>\nstream\n", bytes.len()).as_bytes())?;
        self.push(bytes)?;
        self.push(b"\nendstream\nendobj\n")
    }
    fn wait(&mut self, id: Ref, fields: &str, data: Cow<'_, [u8]>, packing: Packing) -> Result<()> {
        let size = data.len();
        if packing != Packing::Plain {
            self.waiting.push(Waiting {
                id,
                fields: fields.into(),
                data: data.into_owned(),
                packing,
                after: self.later.len(),
            });
        } else {
            let mut body = format!("<< {fields} /Length {} >>\nstream\n", data.len()).into_bytes();
            body.extend_from_slice(&data);
            body.extend_from_slice(b"\nendstream");
            self.later.push((id, body));
        }
        self.weight += size;
        if self.weight >= WINDOW {
            self.settle()?;
        }
        Ok(())
    }
    /// Compress the streams that wait and write every object in the order
    /// in which it was asked for.
    fn settle(&mut self) -> Result<()> {
        let (waiting, later) = (std::mem::take(&mut self.waiting), std::mem::take(&mut self.later));
        let workers = if std::mem::take(&mut self.weight) < ENOUGH { 1 } else { self.workers };
        let packed = parallel::map(&waiting, workers, ZlibEncoder::default, |encoder, w| {
            let (filter, bytes) = encode(encoder, &w.data, w.packing);
            (!filter.is_empty()).then(|| bytes.to_vec())
        });
        let mut later = later.into_iter();
        let mut written = 0;
        for (w, packed) in waiting.iter().zip(&packed) {
            for (id, body) in later.by_ref().take(w.after - written) {
                self.object(id, &body)?;
            }
            written = w.after;
            let filter = if packed.is_some() { FLATE } else { "" };
            self.stored(w.id, &w.fields, filter, packed.as_deref().unwrap_or(&w.data))?;
        }
        later.try_for_each(|(id, body)| self.object(id, &body))
    }
    pub fn finish(mut self, root: Ref, info: Option<Ref>) -> Result<Vec<u8>> {
        self.settle()?;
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

const FLATE: &str = " /Filter /FlateDecode";

/// The stream bytes and the filter needed to decode them.
fn encode<'a>(encoder: &'a mut ZlibEncoder, data: &'a [u8], packing: Packing) -> (&'static str, &'a [u8]) {
    match packing {
        Packing::Plain => ("", data),
        Packing::Smaller => {
            let packed = encoder.compress(data, 6);
            if packed.len() < data.len() { (FLATE, packed) } else { ("", data) }
        }
        #[cfg(feature = "raster")]
        Packing::Runs => (FLATE, encoder.compress_runs(data)),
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
    fn several_workers_write_the_same_file() {
        let build = |workers: usize| {
            let mut file = File::new("1.7", 100_000_000, Vec::new()).unwrap().with_workers(workers);
            let root = file.reserve();
            for n in 0..400_usize {
                let text = format!("{n} a line of a page\n").repeat(n * 3);
                file.stream("/A 1", text.as_bytes(), n % 7 != 0).unwrap();
                if n % 3 == 0 {
                    file.add("<< /B 2 >>").unwrap();
                }
            }
            file.write(root, "<< /C 3 >>").unwrap();
            file.finish(root, None).unwrap()
        };
        let one = build(1);
        assert!([2, 5].into_iter().all(|n| build(n) == one));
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
