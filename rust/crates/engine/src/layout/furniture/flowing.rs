//! Running heads and feet of a text that flows in another application.
//! The sheet is known before the text has pages, and so is where each
//! element hangs. Only the width of the words is a guess.
use super::{Fields, Master, Order, PageTotals, RunningChapter, marks::Words};
use crate::{DesignRole, PageStyle, Rect, Styles, article::Front, layout::design, style::dim};
use serde_json::Value;

/// What a page is, as far as its running heads ask.
#[derive(Clone, Copy)]
pub(crate) struct Side<'a> {
    pub header: bool,
    pub recto: bool,
    /// The first page of the book.
    pub first: bool,
    pub role: DesignRole<'a>,
}

/// What the fields of a running head stand for.
pub(crate) struct Values<'a> {
    pub front: &'a Front<'a>,
    pub chapter: &'a RunningChapter,
    pub part: Option<&'a crate::Part>,
    pub page: &'a str,
    pub total: &'a PageTotals,
}

/// Which point of a box stays where it is when the box grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Hold {
    Left,
    Middle,
    Right,
}

/// An element and its box on the sheet, measured from the trim.
pub(crate) struct Hung<'a> {
    pub definition: &'a Value,
    pub bounds: Rect,
    pub hold: Hold,
    /// The box has a width of its own, and does not follow its words.
    pub sized: bool,
    /// It goes on the line of another element of the design.
    pub beside: bool,
    /// The page edge that it hangs from is that of the slot.
    pub contained: bool,
}

/// The text of an element with its fields.
pub(crate) fn words(styles: &Styles, values: &Values<'_>, template: &str) -> String {
    use crate::layout::design::art::Source;
    let marks = Words::default();
    let fields = Fields {
        styles,
        label: values.page,
        total: values.total,
        front: values.front,
        chapter: values.chapter,
        top: values.chapter,
        part: values.part,
        module: None,
        attrs: None,
        words: &marks,
        numbers: None,
        palette: None,
    };
    fields.label(template, false, false).0.text
}

/// The text area and what `elements` place round it, in their order.
/// `size` is asked for the room that the words of a text take.
pub(crate) fn hung<'a>(
    styles: &Styles,
    page: &PageStyle,
    elements: &'a [Value],
    side: Side<'a>,
    size: impl Fn(&Value) -> Option<(f64, f64)>,
) -> (Rect, Vec<Hung<'a>>) {
    let index = usize::from(page.recto(0) != side.recto);
    let (area, trim) = (page.content_area(index), page.trim());
    let master = Master::flowing(styles, page, elements, side, [area, trim, page.bleed()]);
    let drawn = master.wanted();
    let order = Order::new(elements, |i, _| drawn[i]);
    let mut boxes = vec![None; elements.len()];
    let mut out: Vec<_> = elements.iter().map(|_| None).collect();
    let local = |r: Rect| Rect { x: r.x - trim.x, y: r.y - trim.y, ..r };
    for &i in &order.steps {
        let e = &elements[i];
        let p = master.frames.placement(e, |to| order.relative(to, &boxes));
        let (w, h) = match e["kind"].as_str() {
            Some("text") => match size(e) {
                Some((w, h)) => (p.width.unwrap_or(w), p.height.unwrap_or(h)),
                // A text without a word is a point that others can hang from.
                None => (p.width.unwrap_or(0.), p.height.unwrap_or(0.)),
            },
            Some("rule") => {
                let stroke = dim(&e["thickness"], page.dpi, styles.body.text.size, page.dpi / 144.);
                if e["direction"] == "vertical" {
                    (design::thickness(e, "width", p.width, stroke), p.height.unwrap_or(p.depth))
                } else {
                    (p.width.unwrap_or(p.room), design::thickness(e, "height", p.height, stroke))
                }
            }
            // Nobody has opened the picture. It is taken for a square.
            Some("image") => {
                let w = p.width.or(p.height).unwrap_or(p.room);
                (w, p.height.unwrap_or(w.min(p.depth)))
            }
            _ => (p.width.unwrap_or(p.room), p.height.unwrap_or(p.depth)),
        };
        let bounds = p.rect(w, h);
        boxes[i] = Some(bounds);
        let moved = p.rect(w + 2., h).x - bounds.x;
        let anchor = &e["placement"]["anchor"];
        let to = anchor["to"].as_str().unwrap_or("container");
        out[i] = Some(Hung {
            definition: e,
            bounds: local(bounds),
            hold: if moved < -1.5 {
                Hold::Right
            } else if moved < -0.5 {
                Hold::Middle
            } else {
                Hold::Left
            },
            sized: p.width.is_some(),
            beside: to.starts_with('#') && anchor["edge"].as_str().is_some_and(|e| e.ends_with("-of")),
            contained: to == "container",
        });
    }
    (local(area), out.into_iter().flatten().collect())
}
