//! Page numbers and hyperlink destinations belong to the document, even
//! when the clickable text lives in a nested story.
use super::{Ids, markup::Attr, parts::Page};
use crate::format_numeral;
use std::{collections::HashMap, fmt::Write};

fn folio(raw: &str) -> Option<(&'static str, usize)> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 15 {
        return None;
    }
    if s.len() <= 6 && s.bytes().all(|c| c.is_ascii_digit()) {
        return Some(("Arabic", s.parse().ok()?));
    }
    let lower = s.as_bytes()[0].is_ascii_lowercase();
    let mut total = 0i64;
    let mut last = 0i64;
    for c in s.bytes().rev() {
        let n = match c.to_ascii_lowercase() {
            b'i' => 1,
            b'v' => 5,
            b'x' => 10,
            b'l' => 50,
            b'c' => 100,
            b'd' => 500,
            b'm' => 1000,
            _ => return None,
        };
        total += if n < last { -n } else { n };
        last = n;
    }
    let (tag, series) = if lower { ("LowerRoman", "roman") } else { ("UpperRoman", "Roman") };
    (total > 0 && format_numeral(total, series) == s).then_some((tag, total as usize))
}

pub(super) fn sections(ids: &mut Ids, pages: &[Page]) -> String {
    let mut starts = Vec::new();
    let mut expect = None;
    for (i, p) in pages.iter().enumerate() {
        if let Some((_, n)) = &mut expect {
            *n += 1;
        }
        let Some((style, n)) = p.label.as_deref().and_then(folio) else { continue };
        if expect == Some((style, n)) {
            continue;
        }
        // Count initial silent leaves when the first printed folio
        // belongs to a run that began on an earlier page.
        let silent = if expect.is_none() { i.min(n.saturating_sub(1)) } else { 0 };
        starts.push((i - silent, style, n - silent));
        expect = Some((style, n));
    }
    if starts.first().is_none_or(|s| s.0 > 0) {
        starts.insert(0, (0, "Arabic", 1))
    }
    let mut out = String::new();
    for (i, &(at, style, start)) in starts.iter().enumerate() {
        let len = starts.get(i + 1).map_or(pages.len(), |s| s.0) - at;
        write!(out,r#"<Section Self="{}" Length="{len}" Name="" ContinueNumbering="false" IncludeSectionPrefix="false" PageNumberStart="{start}" Marker="" PageStart="pg{at}" SectionPrefix=""><Properties><PageNumberStyle type="enumeration">{style}</PageNumberStyle></Properties></Section>"#,ids.next()).expect("String writer");
    }
    out
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub(super) enum Target {
    Url(String),
    Page(usize),
}

pub(super) enum Source {
    Text(String),
    Frame { id: String, frame: String },
}

pub(super) fn links(ids: &mut Ids, sources: &[(Source, Target)], pages: usize) -> String {
    let mut destinations = HashMap::new();
    let mut out = String::new();
    let mut urls = 0;
    let mut links = String::new();
    for (i, (source, target)) in sources.iter().enumerate() {
        if matches!(target,Target::Page(p) if *p>=pages) {
            continue;
        }
        let source = match source {
            Source::Text(id) => id,
            Source::Frame { id, frame } => {
                write!(
                    out,
                    r#"<HyperlinkPageItemSource Self="{}" Name="Link {}" SourcePageItem="{}" Hidden="false"/>"#,
                    Attr(id),
                    i + 1,
                    Attr(frame)
                )
                .expect("String writer");
                id
            }
        };
        let key = destinations.len() + 1;
        let (id,number)=destinations.entry(target).or_insert_with(||{
            let id=match target{
                Target::Url(url)=>{
                    urls+=1;
                    let id=format!("HyperlinkURLDestination/URL {urls}");
                    write!(out,r#"<HyperlinkURLDestination Self="{id}" Name="URL {urls}" DestinationURL="{}" Hidden="true" DestinationUniqueKey="{key}"/>"#,Attr(url)).expect("String writer");
                    id
                }
                Target::Page(p)=>{
                    let name=p+1;
                    let id=format!("HyperlinkPageDestination/Page {name}");
                    write!(out,r#"<HyperlinkPageDestination Self="{id}" Name="Page {name}" NameManually="true" DestinationPage="pg{p}" ViewSetting="Fit" ViewPercentage="100" Hidden="false" DestinationUniqueKey="{key}"/>"#).expect("String writer");
                    id
                }
            };
            (id,key)
        });
        write!(links,r#"<Hyperlink Self="{}" Name="Link {}" Source="{}" Visible="false" Highlight="None" Width="Thin" BorderStyle="Solid" Hidden="false" DestinationUniqueKey="{number}"><Properties><BorderColor type="enumeration">Black</BorderColor><Destination type="object">{id}</Destination></Properties></Hyperlink>"#,ids.next(),i+1,Attr(source)).expect("String writer");
    }
    out.push_str(&links);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_canonical_roman_numbers_are_labels() {
        assert_eq!(folio("iv"), Some(("LowerRoman", 4)));
        assert_eq!(folio("MIX"), Some(("UpperRoman", 1009)));
        assert_eq!(folio(" 004 "), Some(("Arabic", 4)));
        for s in ["", "IIX", "vI", "iiii", "-2", "1000000", "Chapter"] {
            assert_eq!(folio(s), None)
        }
    }
}
