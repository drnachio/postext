//! Words and rules of the languages, packed one by one. Each is unpacked
//! once, when a formula is first read in it.
use super::meaning::Signs;
use std::sync::OnceLock;

static DATA: &[u8] = include_bytes!("../../../data/math-speech.bin");

/// A part of the data: its name, its length and its packed text.
fn section(name: &str) -> Option<&'static str> {
    let mut rest = DATA;
    while let Some((head, after)) = rest.split_first_chunk::<13>() {
        let number = |at: usize| Some(u32::from_le_bytes(head[at..at + 4].try_into().ok()?) as usize);
        let (length, packed) = (number(5)?, number(9)?);
        let (data, next) = after.split_at_checked(packed)?;
        if std::str::from_utf8(&head[..5]).ok()?.trim_end_matches('\0') == name {
            let text = String::from_utf8(postext_compress::inflate_raw(data, length).ok()?).ok()?;
            return Some(Box::leak(text.into_boxed_str()));
        }
        rest = next
    }
    None
}

pub(super) struct Base {
    pub signs: Signs,
    pub symbols: Vec<&'static str>,
    pub categories: Vec<Vec<&'static str>>,
    pub alphabets: Vec<(&'static str, &'static str, Vec<char>)>,
    pub expressions: Vec<&'static str>,
}
impl Base {
    pub fn get() -> Option<&'static Self> {
        static BASE: OnceLock<Option<Base>> = OnceLock::new();
        BASE.get_or_init(Self::read).as_ref()
    }
    fn read() -> Option<Self> {
        let parts: [&'static str; 6] = section("base")?.split('\x1d').collect::<Vec<_>>().try_into().ok()?;
        let alphabet = |line: &'static str| {
            let mut fields = line.split('\t');
            Some((fields.next()?, fields.next()?, fields.next()?.chars().collect()))
        };
        Some(Self {
            signs: Signs::new(parts[0], parts[1])?,
            symbols: parts[2].lines().collect(),
            categories: parts[3].lines().map(|l| l.split('\t').collect()).collect(),
            alphabets: parts[4].lines().map(alphabet).collect::<Option<_>>()?,
            expressions: parts[5].lines().collect(),
        })
    }
}
/// The parts of a language, in the order of the generator.
pub(super) fn language(name: &str) -> Option<[&'static str; 8]> {
    section(name)?.split('\x1d').collect::<Vec<_>>().try_into().ok()
}
