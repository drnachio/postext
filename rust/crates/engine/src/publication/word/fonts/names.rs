//! Public Word families use GDI's 31 UTF-16 unit limit. The embedded
//! face's internal Windows names must select exactly the same slot.
use super::Slot;
use crate::utf16::Utf16 as _;
use std::collections::BTreeMap;

fn tag(s: &str) -> u32 {
    s.encode_utf16().fold(0x811c9dc5, |h, u| (h ^ u32::from(u)).wrapping_mul(0x01000193))
}

pub(super) fn family(s: &str) -> String {
    let full = format!("{s} PTX");
    if full.utf16_len() <= 31 {
        return full;
    }
    let id = super::super::map::base36(tag(&full) as usize).to_ascii_uppercase();
    let suffix = format!(" {} PTX", &id[..id.len().min(4)]);
    let mut left = 31 - suffix.len();
    let base = s
        .chars()
        .take_while(|c| {
            if left < c.len_utf16() {
                false
            } else {
                left -= c.len_utf16();
                true
            }
        })
        .collect::<String>();
    format!("{}{suffix}", base.trim_end())
}
fn ascii(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_graphic() && !"[](){}<>/%".contains(*c)).collect()
}
fn postscript(family: &str, style: &str) -> String {
    let mut base = ascii(family);
    if base.len() < family.encode_utf16().filter(|&c| c != 32).count() {
        base.truncate(40);
        base.push_str(&format!("{:08X}", tag(family)));
    }
    let mut full = format!("{base}-{}", ascii(style));
    full.truncate(63);
    full
}

fn unicode(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_be_bytes).collect()
}
fn field(data: &[u8], start: usize) -> Option<usize> {
    Some(u16::from_be_bytes(data.get(start..start + 2)?.try_into().ok()?) as usize)
}

/// Retain source credits, version, trademark, provenance and licence.
/// Reject malformed offsets instead of publishing a partially read name.
pub(super) fn table(old: &[u8], family: &str, slot: Slot) -> Option<Vec<u8>> {
    let count = field(old, 2)?;
    let start = field(old, 4)?;
    let mut records = BTreeMap::<u16, Vec<u8>>::new();
    for r in old.get(6..6 + count * 12)?.as_chunks::<12>().0 {
        if field(r, 0)? != 3 || !matches!(field(r, 2)?, 0 | 1) {
            continue;
        }
        let id = field(r, 6)? as u16;
        if !matches!(id, 0 | 5 | 7..=14) || (records.contains_key(&id) && field(r, 4)? != 0x409) {
            continue;
        }
        let length = field(r, 8)?;
        let at = start + field(r, 10)?;
        if length % 2 != 0 {
            return None;
        }
        if length > 0 {
            records.insert(id, old.get(at..at + length)?.to_vec());
        }
    }
    let style = slot.style();
    let full = if slot == Slot::Regular { family.to_owned() } else { format!("{family} {style}") };
    for (id, s) in [
        (1, family),
        (2, style),
        (3, &format!("{full};postext")),
        (4, &full),
        (6, &postscript(family, style)),
        (16, family),
        (17, style),
    ] {
        records.insert(id, unicode(s));
    }
    let n = records.len() as u16;
    let mut out: Vec<u8> = [0, n, 6 + n * 12].into_iter().flat_map(u16::to_be_bytes).collect();
    let mut data = vec![];
    for (id, s) in records {
        let length = u16::try_from(s.len()).ok()?;
        let offset = u16::try_from(data.len()).ok()?;
        out.extend([3, 1, 0x409, id, length, offset].into_iter().flat_map(u16::to_be_bytes));
        data.extend_from_slice(&s);
    }
    out.extend(data);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_and_postscript_names_are_bounded_and_distinguish_scripts() {
        for n in 0..42 {
            let value = format!("{}🔤石墨 Indivisible", "A".repeat(n));
            let x = family(&value);
            assert!(x.utf16_len() <= 31);
            assert!(x.ends_with(" PTX"));
            assert!(postscript(&x, "Bold Italic").is_ascii());
        }
        let a = family(&"あ".repeat(34));
        let b = family(&"あ".repeat(35));
        assert_ne!(a, b);
        assert_ne!(postscript(&a, "Regular"), postscript(&b, "Regular"));
        assert_eq!(postscript("EB Garamond PTX", "Bold Italic"), "EBGaramondPTX-BoldItalic");
        assert!(table(&[0, 0, 255, 255, 0, 0], "A", Slot::Regular).is_none());
    }
}
