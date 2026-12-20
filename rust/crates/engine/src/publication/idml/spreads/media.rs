use super::super::geometry::Bounds;
use super::{Element, Graphic, GraphicKind, Link, Properties, TextFrame, Wrap};
use crate::project::decode_url;
use base64::{
    Engine as _, alphabet,
    engine::{GeneralPurpose, GeneralPurposeConfig},
};

fn decode(data: String) -> Option<Vec<u8>> {
    // Match the forgiving Base64 behavior used for embedded previews.
    const PAD: GeneralPurpose =
        GeneralPurpose::new(&alphabet::STANDARD, GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true));
    let mut buffer = data;
    buffer.retain(|c| !c.is_whitespace() && c != '\u{feff}');
    if buffer.is_empty() {
        return None;
    }
    if !buffer.ends_with('=') {
        match buffer.len() % 4 {
            2 => buffer.push_str("=="),
            3 => buffer.push('='),
            _ => {}
        }
    }
    PAD.decode(buffer.as_bytes()).ok()
}
/// File name for a link, without resolving or fetching it.
pub fn link_name(uri: &str) -> String {
    let path = if uri.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:")) { &uri[5..] } else { uri };
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let decoded = decode_url(path, true);
    decoded.as_deref().unwrap_or(path).rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or_default().into()
}
impl Link {
    fn read(el: &Element) -> Option<Self> {
        let uri = el.attr("LinkResourceURI")?;
        Some(Self {
            uri: uri.into(),
            stored: el.attr("StoredState").unwrap_or("Normal").into(),
            format: el.nonempty("LinkResourceFormat").map(|_| el.plain("LinkResourceFormat")),
            name: link_name(uri),
        })
    }
}
impl Graphic {
    pub(super) fn read(el: Element, kind: GraphicKind) -> Self {
        let clip = el.child("ClippingPathSettings").filter(|c| c.nonempty("ClippingType").is_some_and(|v| v != "None"));
        let [top, left, bottom, right] = edges(el.property("GraphicBounds"));
        Self {
            kind,
            id: el.string("Self"),
            transform: el.matrix("ItemTransform"),
            bounds: Bounds { left, top, right, bottom },
            link: el.child("Link").and_then(Link::read),
            data: el.property("Contents").and_then(|c| decode(c.text())),
            space: el
                .nonempty("Space")
                .map(|v| v.strip_prefix("$ID/").map_or(v, |s| s.strip_prefix('#').unwrap_or(s)).into()),
            actual_ppi: el.values("ActualPpi"),
            effective_ppi: el.values("EffectivePpi"),
            page_number: el.child("PDFAttribute").and_then(|pdf| pdf.number("PageNumber")),
            clipping_path: clip.map(Element::paths).filter(|p| !p.is_empty()),
            props: Properties::from_owned(el, false),
        }
    }
}
fn edges(el: Option<&Element>) -> [f64; 4] {
    ["Top", "Left", "Bottom", "Right"].map(|k| el.and_then(|e| e.number(k)).unwrap_or_default())
}
impl Wrap {
    pub(super) fn read(item: &Element) -> Option<Self> {
        let w = item.child("TextWrapPreference")?;
        let mode = w.nonempty("TextWrapMode").filter(|v| *v != "None")?;
        let contour = w.paths();
        Some(Self {
            mode: mode.into(),
            offset: edges(w.property("TextWrapOffset")),
            side: w.attr("TextWrapSide").unwrap_or("BothSides").into(),
            inverse: w.boolean("Inverse") == Some(true),
            contour: (!contour.is_empty()).then_some(contour),
        })
    }
}
impl TextFrame {
    pub(super) fn read(el: &Element) -> Self {
        let pref = el.child("TextFramePreference");
        let num = |key| pref.and_then(|p| p.number(key));
        let attr = |key| pref.and_then(|p| p.attr(key));
        let inset = pref.and_then(|p| p.property("InsetSpacing")).and_then(Element::list_numbers);
        let inset = match inset.as_deref() {
            Some([t, l, b, r]) => [*t, *l, *b, *r],
            Some([one]) => [*one; 4],
            _ => [num("InsetSpacing").unwrap_or_default(); 4],
        };
        Self {
            story: el.string("ParentStory"),
            previous: el.reference("PreviousTextFrame"),
            next: el.reference("NextTextFrame"),
            columns: num("TextColumnCount").unwrap_or(1.).round().max(1.) as usize,
            gutter: num("TextColumnGutter").unwrap_or(12.),
            inset,
            first_baseline: attr("FirstBaselineOffset").unwrap_or("AscentOffset").into(),
            min_first_baseline: num("MinimumFirstBaselineOffset").unwrap_or_default(),
            vertical_justification: attr("VerticalJustification").unwrap_or("TopAlign").into(),
            auto_sizing: attr("AutoSizingType").unwrap_or("Off").into(),
            ignore_wrap: attr("IgnoreWrap") == Some("true"),
            column_fixed_width: num("TextColumnFixedWidth").filter(|_| attr("UseFixedColumnWidth") == Some("true")),
        }
    }
}
