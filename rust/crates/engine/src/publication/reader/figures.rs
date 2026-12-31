//! Tables, captions and listings of a reflowable publication, with the
//! rules of the styles in use. Each style of a table is written in full
//! under its own class, so that no style has to undo another.
use super::{
    Book, N, Reader, Xml,
    boxes::Rules,
    css::{lettering, ratio, readable, token, transform},
    text::{align, hyphens},
};
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, Block, BlockKind, Color, ParagraphStyle, Result, Styles,
    layout::{TableLook, cell_style, table_settings},
    paragraph::listing,
    style::dim,
    vdt::{Cell, Object, Table, TableRules},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

/// What a header cell names: its column, or its row when it opens one.
pub(super) fn scope(t: &Table, c: &Cell) -> &'static str {
    match (c.row < t.header_rows, c.column) {
        (true, _) => r#" scope="col""#,
        (_, 0) => r#" scope="row""#,
        _ => "",
    }
}

/// How the caption and the cells of an object are set.
#[derive(Default)]
pub(super) struct Look {
    /// The named style of a table.
    table: Option<String>,
    /// Its type, if that sets its captions apart.
    kind: Option<String>,
    above: bool,
    /// Part of the measure that the author gives to a picture.
    width: Option<f64>,
    settings: Value,
}

#[derive(Default)]
pub(super) struct Figures {
    items: BTreeMap<usize, Look>,
    tables: BTreeSet<Option<String>>,
    listing: bool,
}

/// Whether a row names those under it.
fn heads(t: &Table, row: usize, cells: &[&Cell]) -> bool {
    row > t.header_rows
        && !cells.is_empty()
        && (cells.iter().all(|c| c.header) || cells.len() == 1 && t.columns > 1 && cells[0].column_span == t.columns)
}

impl Figures {
    pub fn record(&mut self, book: &Book<'_>, i: usize) {
        let item = &book.items[i].read;
        self.listing |= matches!(item.block.kind, BlockKind::Code(_));
        let Some(object) = item.first.object.as_deref() else { return };
        let styles = book.view.styles();
        let doc = book.view.document();
        let resource = item.first.anchor.as_deref().and_then(|key| doc.resource(key));
        let kind = resource.and_then(|r| doc.type_for_resource(r.type_id()));
        let mut look = Look::default();
        if let Ok(caption) = styles.caption_style(kind) {
            look.above = caption["position"] == "above";
        }
        if let Some(r) = resource {
            let own = kind.is_some_and(|k| k["captionStyle"].as_object().is_some_and(|o| !o.is_empty()));
            look.kind = own.then(|| r.type_id().to_owned());
            look.width = r.placement_in(doc).get("width").as_f64().filter(|w| (0. ..1.).contains(w) && *w > 0.);
        }
        if let Object::Table(_) = object {
            let spec = resource.map_or(&Value::Null, |r| r.metadata());
            let settings = table_settings(styles, spec);
            look.table = spec["table"]["styleId"].as_str().filter(|id| settings["id"] == **id).map(str::to_owned);
            look.settings = settings.clone();
            self.tables.insert(look.table.clone());
        }
        self.items.insert(i, look);
    }

    pub fn css(&self, out: &mut String, book: &Book<'_>) -> Result<()> {
        let styles = book.view.styles();
        if !self.tables.is_empty() {
            let sides = if styles.page.writing.vertical() { "0 1em" } else { "1em 0" };
            writeln!(out, ".pt-wide{{margin:{sides};overflow-x:auto}}")?;
        }
        if !self.items.is_empty() {
            caption(out, "", styles.caption_style(None)?.as_ref(), styles)?;
            let kinds = self.items.values().filter_map(|l| l.kind.as_deref()).collect::<BTreeSet<_>>();
            for id in kinds {
                let mut name = String::from(".");
                token(&mut name, "pt-type-", id)?;
                let kind = book.view.document().type_for_resource(id);
                caption(out, &name, styles.caption_style(kind)?.as_ref(), styles)?;
            }
        }
        for id in &self.tables {
            let mut name = String::from("table.pt-table");
            let mut settings = &styles.settings["tableStyle"];
            if let Some(id) = id {
                token(&mut name, "-", id)?;
                let named = crate::style::array(&styles.settings["tableStyles"]).iter().find(|s| s["id"] == **id);
                settings = named.unwrap_or(settings);
            }
            table(out, &name, settings, styles)?;
        }
        if self.listing {
            code(out, book)?;
        }
        Ok(())
    }
}

/// Captions and notes. The rules of a type are complete, because those of
/// the document apply to it too.
fn caption(out: &mut String, name: &str, v: &Value, styles: &Styles) -> Result<()> {
    let page = &styles.page;
    let (body, settings) = (&styles.body.text, &styles.settings);
    let vertical = page.writing.vertical();
    let dictionary = &styles.settings["bodyText"];
    let placed = |v: &Value| match v.as_str() {
        Some("center") => Alignment::Center,
        Some("end" | "right") => Alignment::End,
        Some("justify") => Alignment::Justify,
        _ => Alignment::Start,
    };
    let own = !name.is_empty();
    let set = |p: &mut ParagraphStyle, v: &Value| {
        p.align = placed(&v["align"]);
        p.snippet_breaks(dictionary, p.align, v["hyphenation"] == true);
    };
    let mut p = styles.body.overlay(v, page)?;
    set(&mut p, v);
    let t = &p.text;
    let gap = ratio(dim(&v["gap"], page.dpi, t.size, 0.).max(0.) / t.size);
    let scope = if own { format!("{name} ") } else { String::new() };
    write!(
        out,
        "{scope}figcaption,{scope}caption{{caption-side:{};",
        if v["position"] == "above" { "top" } else { "bottom" }
    )?;
    let letters = |out: &mut String, t: &crate::TextStyle, around: &crate::TextStyle| -> Result<()> {
        if own {
            // Every property is written, to replace those of the document.
            super::css::stack(out, &t.family, settings)?;
            write!(
                out,
                "font-size:{}em;font-weight:{};font-style:{};",
                ratio(t.size / around.size),
                t.weight,
                if t.italic { "italic" } else { "normal" }
            )?;
            Ok(())
        } else {
            lettering(out, t, around, settings)
        }
    };
    letters(out, t, body)?;
    let filled = v["backgroundEnabled"] == true;
    let ink = |c: Color| if filled { c } else { readable(styles, c, None) };
    write!(out, "line-height:{};color:{};", ratio(t.leading / t.size), ink(t.color).css_hex())?;
    write!(out, "text-align:{};", align(p.align))?;
    hyphens(out, p.hyphenate);
    if vertical {
        write!(out, "margin:0 {gap}em;")?;
    } else {
        write!(out, "margin:{gap}em 0;")?;
    }
    if filled {
        let pad = ratio(dim(&v["padding"], page.dpi, t.size, 0.).max(0.) / t.size);
        write!(out, "background-color:{};padding:{pad}em;", Color::read(&v["background"], Color::WHITE).css_hex())?;
    } else if own {
        out.push_str("background-color:transparent;padding:0;");
    }
    out.push_str("}\n");
    let label = ink(Color::read(&v["labelColor"], t.color));
    if own || label != ink(t.color) || v["labelLine"] == "own" {
        write!(out, "{scope}.pt-label{{color:{};", label.css_hex())?;
        if v["labelLine"] == "own" {
            let side = if v["labelAlign"].is_string() { placed(&v["labelAlign"]) } else { p.align };
            write!(out, "display:block;text-align:{};", align(side))?;
        } else if own {
            out.push_str("display:inline;");
        }
        out.push_str("}\n");
    }
    let v = &v["note"];
    let mut n = styles.body.overlay(v, page)?;
    n.text.set_family(&t.family);
    set(&mut n, v);
    let note = if own { format!("{name} .resource-note,{name}.resource-note") } else { ".resource-note".into() };
    write!(out, "{note}{{")?;
    letters(out, &n.text, body)?;
    write!(
        out,
        "line-height:{};color:{};text-align:{};",
        ratio(n.text.leading / n.text.size),
        readable(styles, n.text.color, None).css_hex(),
        align(n.align)
    )?;
    hyphens(out, n.hyphenate);
    let gap = ratio(dim(&v["gap"], page.dpi, n.text.size, 0.).max(0.) / n.text.size);
    writeln!(out, "margin:{gap}em 0 0}}")?;
    // Inside the caption the size is that of the caption.
    writeln!(out, "{scope}figcaption .resource-note{{font-size:{}em}}", ratio(n.text.size / t.size))?;
    Ok(())
}

fn table(out: &mut String, name: &str, v: &Value, styles: &Styles) -> Result<()> {
    let (body, dpi) = (&styles.settings["bodyText"], styles.page.dpi);
    let settings = &styles.settings;
    let cells = [false, true].map(|header| cell_style(&styles.body, v, body, header, dpi));
    let em = cells[0].text.size;
    let padding = dim(&v["cellPadding"], dpi, em, em * 0.3).max(0.);
    let rules = TableLook::read(v, dpi, em);
    let ink = Color::read(&v["borderColor"], Color::BLACK).css_hex();
    let line = |w: f64| format!("{}px solid {ink}", ratio((w * 96. / dpi).max(0.5)));
    write!(out, "{name}{{border-collapse:collapse;width:100%;max-width:100%;text-indent:0;")?;
    if styles.page.writing.vertical() {
        // Tables stand upright, as in print.
        out.push_str("writing-mode:horizontal-tb;-epub-writing-mode:horizontal-tb;");
    }
    let mut every = String::new();
    match &rules.kind {
        None => {
            for side in ["top", "bottom"] {
                if rules.heavy > 0. {
                    write!(out, "border-{side}:{};", line(rules.heavy))?;
                }
            }
        }
        Some(TableRules::Grid) => {
            write!(out, "border:{};", line(rules.grid))?;
            every = format!("border:{};", line(rules.grid));
        }
        Some(TableRules::Outer) => write!(out, "border:{};", line(rules.grid))?,
        Some(TableRules::Horizontal) => every = format!("border-block:{};", line(rules.grid)),
        _ => (),
    }
    out.push_str("}\n");
    let side = &styles.body;
    for (tag, p) in ["td", "th"].into_iter().zip(&cells) {
        let (t, header) = (&p.text, tag == "th");
        let fill = fills(v)[usize::from(header)];
        write!(out, "{name} {tag}{{vertical-align:top;{every}")?;
        write!(out, "padding:{}em;text-align:start;", ratio(padding / t.size))?;
        lettering(out, t, &side.text, settings)?;
        if header && t.weight == side.text.weight {
            // A browser makes these cells bold.
            write!(out, "font-weight:{};", t.weight)?;
        }
        let color = if fill.a == 0 { readable(styles, t.color, None) } else { t.color };
        write!(out, "line-height:{};color:{};", ratio(t.leading / t.size), color.css_hex())?;
        if header && v["headerTextTransform"] == "uppercase" {
            transform(out, true);
        }
        if fill.a != 0 {
            write!(out, "background-color:{};", fill.css_hex())?;
        }
        if p.hyphenate != side.hyphenate {
            hyphens(out, p.hyphenate);
        }
        out.push_str("}\n");
    }
    if v["bodyAlternateBackgroundEnabled"] == true {
        writeln!(out, "{name} td.pt-alt{{background-color:{}}}", fills(v)[2].css_hex())?;
    }
    if rules.kind.is_none() {
        if rules.light > 0. {
            writeln!(out, "{name} thead{{border-bottom:{}}}", line(rules.light))?;
            if rules.groups {
                writeln!(out, "{name} .pt-group>*{{border-top:{}}}", line(rules.light))?;
            }
        }
        match rules.trim {
            Some(trim) if rules.span > 0. && trim > 0. => writeln!(
                out,
                "{name} .pt-span{{background-image:linear-gradient({ink},{ink});background-repeat:no-repeat;background-position:center bottom;background-size:calc(100% - {}em) {}px}}",
                ratio(2. * trim / cells[1].text.size),
                ratio((rules.span * 96. / dpi).max(0.5))
            )?,
            Some(_) if rules.span > 0. => writeln!(out, "{name} .pt-span{{border-bottom:{}}}", line(rules.span))?,
            _ => (),
        }
    }
    Ok(())
}

/// The grounds that a style gives to body cells, headers and even rows.
fn fills(v: &Value) -> [Color; 3] {
    let on = |on: bool, key: &str, default: Color| if on { Color::read(&v[key], default) } else { Color::CLEAR };
    let body = on(v["bodyBackgroundEnabled"] == true, "bodyBackground", Color::CLEAR);
    let head = on(v["headerBackgroundEnabled"] != false, "headerBackground", Color::rgb(240, 240, 240));
    let even = v["bodyAlternateBackgroundEnabled"] == true;
    [body, head, if even { Color::read(&v["bodyAlternateBackground"], Color::CLEAR) } else { body }]
}

/// The box of a listing takes the rules of any other box.
fn code(out: &mut String, book: &Book<'_>) -> Result<()> {
    let styles = book.view.styles();
    let cfg = &styles.settings["codeStyle"];
    Rules::listing(book).listed(out)?;
    let face = &styles.code.text;
    write!(out, ".chapter .pt-code-box pre{{line-height:{};", ratio(face.leading / face.size))?;
    out.push_str("margin:0;font-family:inherit;font-size:1em;white-space:pre-wrap;overflow-wrap:anywhere;");
    let tabs = cfg["tabSize"].as_u64().unwrap_or(4).clamp(1, 1024);
    writeln!(out, "tab-size:{tabs};-moz-tab-size:{tabs};text-align:left;hyphens:none}}")?;
    out.push_str(".pt-code-box code{font:inherit;background:none}\n");
    let ink =
        |key: &str, default: &str| Color::read(&cfg[key], Color::from_hex(default).unwrap_or(Color::BLACK)).css_hex();
    writeln!(
        out,
        ".pt-code-num{{color:{};margin-right:1em;-webkit-user-select:none;user-select:none}}",
        ink("lineNumberColor", "#666666")
    )?;
    writeln!(out, ".pt-code-hl{{background-color:{};color:inherit}}", ink("highlightBackground", "#fff4c2"))?;
    out.push_str(".pt-code-box .pt-conum{margin-left:.75em;-webkit-user-select:none;user-select:none}\n");
    Ok(())
}

impl Reader<'_> {
    fn look(&self, i: usize) -> Option<&Look> {
        self.assets.figures.items.get(&i)
    }
    pub(super) fn caption_above(&self, i: usize) -> bool {
        self.look(i).is_some_and(|l| l.above)
    }
    /// Classes of an object whose captions follow its type.
    pub(super) fn kind_class(
        &self,
        out: &mut String,
        i: usize,
        first: &str,
        classes: super::directives::Classes,
    ) -> Result<()> {
        let kind = self.look(i).and_then(|l| l.kind.as_deref());
        let Some(kind) = kind else { return classes.attribute(out, first) };
        write!(out, " class=\"{first}")?;
        token(out, if first.is_empty() { "pt-type-" } else { " pt-type-" }, kind)?;
        classes.write(out, true)?;
        out.push('"');
        Ok(())
    }
    pub(super) fn picture_width(&self, out: &mut String, i: usize) -> Result<()> {
        if let Some(w) = self.look(i).and_then(|l| l.width) {
            write!(out, "<div style=\"width:{}%;margin:0 auto\">", N((w * 10000.).round() / 100.))?;
        }
        Ok(())
    }
    pub(super) fn has_width(&self, i: usize) -> bool {
        self.look(i).is_some_and(|l| l.width.is_some())
    }
    pub(super) fn table_class(&self, out: &mut String, i: usize) -> Result<()> {
        let mut name = String::from("pt-table");
        if let Some(id) = self.look(i).and_then(|l| l.table.as_deref()) {
            token(&mut name, "-", id)?;
        }
        self.kind_class(out, i, &name, Default::default())
    }
    /// Widths of the columns that the author gives.
    pub(super) fn columns(&self, out: &mut String, i: usize, t: &Table) -> Result<()> {
        let anchor = self.book.items[i].read.first.anchor.as_deref();
        let Some(r) = anchor.and_then(|key| self.book.view.document().resource(key)) else { return Ok(()) };
        let given = crate::style::array(&r.metadata()["table"]["model"]["columnWidths"]);
        let widths = given.iter().filter_map(Value::as_f64).filter(|w| *w > 0.).collect::<Vec<_>>();
        if widths.len() != t.columns {
            return Ok(());
        }
        let sum = widths.iter().sum::<f64>();
        out.push_str("<colgroup>");
        for w in widths {
            write!(out, "<col style=\"width:{}%\"/>", N((w / sum * 1000.).round() / 10.))?;
        }
        out.push_str("</colgroup>");
        Ok(())
    }
    pub(super) fn row(&self, out: &mut String, t: &Table, row: usize, cells: &[&Cell]) {
        out.push_str(if heads(t, row, cells) { "<tr class=\"pt-group\">" } else { "<tr>" });
    }
    /// Class and own settings of a cell.
    pub(super) fn cell(&self, out: &mut String, i: usize, t: &Table, c: &Cell) -> Result<()> {
        let even = !c.header && c.row >= t.header_rows && (c.row - t.header_rows) % 2 == 1;
        let settings = self.look(i).map_or(&Value::Null, |l| &l.settings);
        let span = c.column_span > 1 && c.row + c.row_span < t.header_rows;
        if span {
            out.push_str(" class=\"pt-span\"");
        } else if even && settings["bodyAlternateBackgroundEnabled"] == true {
            out.push_str(" class=\"pt-alt\"");
        }
        let mut style = String::new();
        if c.alignment != Alignment::Start {
            write!(style, "text-align:{};", align(c.alignment))?;
        }
        let fill = fills(settings)[if c.header { 1 } else { 2 * usize::from(even) }];
        if c.fill != fill {
            let ground = if c.fill.a == 0 { "transparent".into() } else { c.fill.css_hex() };
            write!(style, "background-color:{ground};")?;
        }
        let spec = self.book.items[i].read.first.anchor.as_deref().and_then(|k| self.book.view.document().resource(k));
        let source = spec.zip(c.source_column).map(|(r, at)| &r.metadata()["table"]["model"]["rows"][c.row][at]);
        if let Some(v @ ("middle" | "bottom")) = source.and_then(|v| v["verticalAlign"].as_str()) {
            write!(style, "vertical-align:{v};")?;
        }
        if !style.is_empty() {
            write!(out, " style=\"{}\"", style.trim_end_matches(';'))?;
        }
        Ok(())
    }

    /// A link over a picture of a page.
    pub(super) fn picture_area(
        &self,
        out: &mut String,
        page: &crate::Page,
        picture: (&crate::vdt::Image, crate::Transform),
        url: &str,
    ) -> Result<()> {
        let (img, transform) = picture;
        let alt = self.book.alternative(img);
        let label = if alt.trim().is_empty() { url } else { alt };
        link_area(out, page, transform.bounds(img.bounds), url, label)
    }

    /// A listing: the lines as written, with their numbers and callouts.
    pub(super) fn listing(&self, out: &mut String, i: usize, block: &Block, breaks: &[(usize, usize)]) -> Result<()> {
        let styles = self.book.view.styles();
        let rows = listing::rows(block, styles);
        let width = rows.iter().filter_map(|r| r.number).map(|n| n.to_string().len()).max().unwrap_or(0);
        let title = |key: &str| block.attrs.get(key).map(|s| s.trim()).filter(|s| !s.is_empty());
        let tabbed = styles.settings["codeStyle"]["label"].is_object();
        let tab = title("label").or_else(|| title("title").filter(|_| tabbed));
        let head = title("title").filter(|_| !tabbed);
        out.push_str("<div");
        self.assets.directives.at(i).attribute(out, "pt-code-box")?;
        if let Some(name) = title("title").or(tab) {
            write!(out, " role=\"figure\" aria-label=\"{}\"", Xml(name))?;
        }
        out.push('>');
        for (class, words) in [("title", head), ("label", tab.filter(|_| tabbed))] {
            if let Some(words) = words {
                writeln!(out, "<p class=\"pt-callout-{class}\">{}</p>", Xml(words))?;
            }
        }
        out.push_str("<pre dir=\"ltr\"");
        self.text_attributes(out, i, Default::default())?;
        out.push_str("><code");
        if let BlockKind::Code(name) = &block.kind {
            let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "+#.-_".contains(*c)).collect();
            if !name.is_empty() {
                write!(out, " class=\"language-{name}\"")?;
            }
        }
        out.push('>');
        let mut breaks = breaks.iter().peekable();
        let mut at = 0;
        let numbers = self.book.numbers(i);
        let base = styles.code.text.color;
        for (n, row) in rows.iter().enumerate() {
            if n > 0 {
                out.push('\n');
            }
            let end = at + row.runs.iter().map(|r| r.0.utf16_len()).sum::<usize>();
            while let Some(&&(_, page)) = breaks.peek().filter(|b| b.0 <= end) {
                self.page_mark(out, page)?;
                breaks.next();
            }
            at = end + 1;
            if let Some(number) = row.number {
                write!(out, "<span class=\"pt-code-num\" aria-hidden=\"true\">{number:>width$}</span>")?;
            }
            self.number_places(out, i, numbers, n, "");
            out.push_str(if row.highlight { "<mark class=\"pt-code-hl\">" } else { "" });
            for &(words, color, bold, italic) in &row.runs {
                let plain = (color, bold, italic) == (base, false, false) || words.trim().is_empty();
                if plain {
                    write!(out, "{}", Xml(words))?;
                    continue;
                }
                out.push_str("<span style=\"");
                let mut rules = vec![];
                if color != base {
                    rules.push(format!("color:{}", color.css_hex()));
                }
                if bold {
                    rules.push("font-weight:bold".into());
                }
                if italic {
                    rules.push("font-style:italic".into());
                }
                write!(out, "{}\">{}</span>", rules.join(";"), Xml(words))?;
            }
            out.push_str(if row.highlight { "</mark>" } else { "" });
            for n in &row.callouts {
                out.push(' ');
                let link = self.explanation(numbers, *n);
                super::objects::callout(out, &n.to_string(), &styles.body, true, link.as_deref())?;
            }
        }
        for &(_, page) in breaks {
            self.page_mark(out, page)?;
        }
        out.push_str("</code></pre></div>\n");
        Ok(())
    }
}

/// The colon and the space that end the label of a caption are kept. A line
/// of its own needs no break after it.
pub(super) fn label_words(text: &str) -> &str {
    text.trim_end_matches('\u{2028}')
}

/// A link over a part of the drawing of a page.
pub(super) fn link_area(out: &mut String, page: &crate::Page, area: crate::Rect, url: &str, label: &str) -> Result<()> {
    let x = |n| N(100. * n / page.bounds.width);
    let y = |n| N(100. * n / page.bounds.height);
    write!(
        out,
        r#"<a href="{}" aria-label="{}" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%"></a>"#,
        Xml(url),
        Xml(label),
        x(area.x),
        y(area.y),
        x(area.width),
        y(area.height)
    )?;
    Ok(())
}
