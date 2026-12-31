use postext_engine::{
    Chapter, Document, Edit, Engine, Equation, Page, Point, Position, Selection, Snapshot, style::Color,
};
use serde_json::{Value, json};
use std::sync::Arc;
const FONT: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    engine
}
fn book(s: &str, math: Value) -> Document {
    Document::book("Equations", "en-us", vec![Chapter::new("source.md", "", s)], json!({"math":math})).unwrap()
}
fn view(s: &str, math: Value) -> Snapshot {
    engine().compose(&book(s, math)).unwrap()
}
fn formulas(s: &Snapshot) -> Vec<&Arc<Equation>> {
    s.pages().flat_map(Page::lines).flat_map(|(_, l)| l.line.runs.iter()).filter_map(|r| r.equation.as_ref()).collect()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.005, "{a} != {b}")
}
#[test]
fn a_formula_past_a_limit_keeps_its_source_and_the_document() {
    let deep = format!("{}x{}", "\\sqrt{".repeat(60), "}".repeat(60));
    for tex in ["\\def\\a{\\a}\\a", "\\def\\a{x\\a\\a}\\a", &deep, "\\boom"] {
        let v = view(&format!("Before ${tex}$ after.\n\nMore."), json!({"macros":{"boom":"\\boom\\boom"}}));
        let eqs = formulas(&v);
        assert_eq!(eqs.len(), 1);
        assert_eq!(eqs[0].authored(), tex);
        assert!(eqs[0].error.is_some());
        assert!(v.diagnostics().iter().any(|d| d.code == "math-error"));
        assert_eq!(v.pages().flat_map(Page::lines).last().unwrap().1.text(), "More.");
    }
}
#[test]
fn inline_and_display_objects_preserve_authored_positions() {
    let s = "Écrire $\\vec{A}$ ici.\n\n$$\\frac{a}{b}$$\n\nAfter.";
    let v = view(s, json!({}));
    let eqs = formulas(&v);
    assert_eq!(eqs.len(), 2);
    assert!(!v.diagnostics().iter().any(|d| matches!(d.code, "missing-glyphs" | "specialized-source" | "math-error")));
    let mut lines = v.page(0).unwrap().lines();
    for (idx, source) in ["$\\vec{A}$", "$$\\frac{a}{b}$$"].iter().enumerate() {
        let (_, line) = lines.next().unwrap();
        let eq = eqs[idx];
        assert_eq!(eq.formula.display(), idx == 1);
        assert!(eq.error.is_none());
        let run = line.line.runs.iter().find(|r| r.equation.is_some()).unwrap();
        let ink = run.ink.unwrap().translate(line.origin());
        let x = line.origin().x + run.start;
        near(run.advance, eq.layout.width);
        near(ink.x, x);
        near(ink.y + eq.layout.ascent, line.baseline());
        // The layout box follows rounded ex dimensions. Contours use a
        // uniform width-based scale independent of those height roundings.
        let vb = eq.layout.view_box;
        near(ink.height, eq.layout.width * vb.height / vb.width);
        if idx == 0 {
            assert_eq!(line.text(), "Écrire \u{fffc} ici.");
            near(run.advance, 25.);
        } else {
            assert_eq!(line.text(), "");
            near(line.bounds.height, eq.layout.height());
            near(line.baseline(), line.bounds.y + eq.layout.ascent);
            assert!(line.line.alignment > 0.);
        }
        let start = s.find(source).unwrap();
        let end = start + source.len();
        let selection = Selection::new(Position::new(0, start), Position::new(0, end));
        let marks = v.highlights(&[selection]).unwrap();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].source.bytes(), start..end);
        near(marks[0].bounds.width, run.advance);
        for (f, at) in [(0.01, start), (0.99, end)] {
            let hit = v.caret_at(0, Point::new(x + run.advance * f, line.bounds.y + line.bounds.height / 2.)).unwrap();
            assert_eq!(hit.offset.utf8, at);
            assert_eq!(hit.offset.utf16, s[..at].encode_utf16().count());
        }
    }
}
#[test]
fn scaled_formulas_and_chips_share_a_single_ordered_width_table() {
    let v = view(
        r"Use $\R$, :chip[Esc] and $\R$.",
        json!({"macros":{"R":"\\mathbb{R}"},"color":{"hex":"#113355"},"fontSizeScale":3}),
    );
    let f = formulas(&v);
    assert_eq!(f.len(), 2);
    assert!(Arc::ptr_eq(f[0], f[1]));
    assert_eq!(f[0].formula.tex(), r"{\mathbb{R}}");
    let l = v.page(0).unwrap().lines().next().unwrap().1;
    assert!(l.line.runs.iter().any(|r| r.chip.is_some()));
    for r in l.line.runs.iter().filter(|r| r.equation.is_some()) {
        assert_eq!(r.color, Color::rgb(17, 51, 85));
        near(f[0].layout.height(), l.bounds.height);
        near(r.advance, f[0].layout.width);
        assert!(f[0].layout.scale < 1.);
    }
}
#[test]
fn disabled_math_preserves_delimiters_and_unknown_tex_stays_visible() {
    let v = view("In $a+b$.\n\n$$x^2$$", json!({"enabled":false}));
    assert!(formulas(&v).is_empty());
    assert_eq!(v.pages().flat_map(Page::lines).map(|(_, l)| l.text()).collect::<Vec<_>>(), ["In $a+b$.", "$$x^2$$"]);
    let v = view("In $\\notDefined{x}$.\n\n$$\\frac{1}$$\n\nAfter.", json!({}));
    let f = formulas(&v);
    assert_eq!(f.len(), 2);
    assert!(!f[0].formula.unknown_macros().is_empty());
    assert!(f[1].error.is_some());
    assert!(v.diagnostics().iter().any(|d| d.code == "math-unknown-macro"));
    assert!(v.diagnostics().iter().any(|d| d.code == "math-error"));
    assert_eq!(v.pages().flat_map(Page::lines).last().unwrap().1.text(), "After.");
}
#[test]
fn incremental_references_and_tags_are_identical_to_a_cold_pass() {
    let s = "See $\\eqref{t}$.\n\n$$x\\label{t}$$";
    let engine = engine();
    let mut session = engine.session(book(s, json!({}))).unwrap();
    let before = session.compose().unwrap();
    let at = s.find("$$x").unwrap();
    let edit = Edit::new(&before, 0, at..at, "$$y\\label{other}$$\n\n");
    let after = session.edit(edit).unwrap().snapshot;
    let cold = engine.compose(after.document()).unwrap();
    assert_eq!(formulas(&after), formulas(&cold));
    assert_eq!(formulas(&before)[0].formula.tex(), r"\text{(1)}");
    assert_eq!(formulas(&after)[0].formula.tex(), r"\text{(2)}");
    assert_eq!(formulas(&after)[2].formula.labels(), ["(2)"]);
}

#[test]
fn formula_paint_is_deferred_clipped_and_semantic() {
    use postext_engine::{Command, Rect};
    let v = view("Only $x^2$ here.\n\n$$x\\tag{A}$$", json!({}));
    v.preflight().unwrap();
    let display = v.display_list(0).unwrap();
    let mut boxes = vec![];
    for cmd in &display.commands {
        match cmd {
            Command::Equation(ink) => {
                let mut n = 0;
                ink.visit(|_, part| {
                    let postext_engine::paint::EquationPart::Contours(path) = part else {
                        panic!("unexpected text fallback")
                    };
                    assert!(!path.is_empty());
                    n += 1;
                    Ok::<_, ()>(())
                })
                .unwrap();
                assert_eq!(n, ink.equation.layout.path_count());
                assert!(n > 0);
                assert!(ink.visit(|_, _| Err::<(), _>("stop")).is_err());
                boxes.push(ink.transform.bounds(ink.equation.layout.view_box));
            }
            Command::Glyphs(g) => assert!(!g.text.contains('\u{fffc}')),
            _ => (),
        }
    }
    assert_eq!(boxes.len(), 2);
    for area in boxes {
        let clip = Rect::new(area.x + area.width / 2., area.y + area.height / 2., 1., 1.);
        let partial = v.display_region(0, clip).unwrap();
        assert_eq!(partial.commands.iter().filter(|c| matches!(c, Command::Equation(_))).count(), 1);
    }
    let empty = v.display_region(0, Rect::new(0., 0., 1., 1.)).unwrap();
    assert!(!empty.commands.iter().any(|c| matches!(c, Command::Equation(_))));
}
#[cfg(feature = "publication")]
#[test]
fn scientific_svg_exposes_tex_without_serializing_a_whole_book() {
    use postext_engine::Format;
    let v = view("$$a<b$$", json!({"color":{"hex":"#113355"}}));
    let bytes = v.export(Format::Svg).unwrap().bytes;
    let svg = std::str::from_utf8(&bytes).unwrap();
    assert!(svg.contains("role=\"math\" aria-label=\"a&lt;b\""));
    assert!(svg.contains("fill=\"#113355\""));
    assert!(!svg.contains('\u{fffc}'));
}
#[cfg(feature = "raster")]
#[test]
fn region_in_a_display_has_real_cpu_ink() {
    use postext_engine::{CancellationToken, ExportOptions, publication::Rasterizer};
    let v = view("$$\\sqrt{x^2+y^2}$$", json!({"color":{"hex":"#800000"}}));
    let (_, line) = v.page(0).unwrap().lines().next().unwrap();
    let mut renderer = Rasterizer::new(&v);
    let cancel = CancellationToken::new();
    let options = ExportOptions { region: line.ink_bounds().map(|b| b.expand(2.)), dpi: 300., ..Default::default() };
    let pixels = renderer.render(&options, &cancel).unwrap();
    assert!(pixels.rgba.as_chunks::<4>().0.iter().any(|p| p[0] > 100 && p[1] < 40 && p[2] < 40 && p[3] > 230));
    assert_eq!(renderer.render(&options, &cancel).unwrap(), pixels);
}
#[cfg(feature = "pdf")]
#[test]
fn tagged_pdf_covers_each_inline_and_display_occurrence() {
    use postext_engine::Format;
    let v = view("For $a$ and $a$.\n\n$$b$$", json!({}));
    let pdf = v.export(Format::Pdf).unwrap();
    let syntax = String::from_utf8_lossy(&pdf.bytes);
    assert_eq!(syntax.matches("/S /Formula").count(), 3);
    assert_eq!(syntax.matches("/Alt <FEFF0061>").count(), 2);
    assert_eq!(syntax.matches("/Alt <FEFF0062>").count(), 1);
}

#[test]
fn literal_math_exposes_character_edges_and_keeps_unresolved_source() {
    let source = "É $x+y$ then $\\eqref{t}$.\n\n$$x\\label{t}$$";
    let v = view(source, json!({"enabled":false}));
    let (_, line) = v.page(0).unwrap().lines().next().unwrap();
    assert_eq!(line.text(), "É $x+y$ then $\\eqref{t}$.");
    for i in source.find('$').unwrap()..source.find(" then").unwrap() {
        let mark = v.highlights(&[Selection::new(Position::new(0, i), Position::new(0, i + 1))]).unwrap();
        assert_eq!(mark.len(), 1);
        assert_eq!(mark[0].source.bytes(), i..i + 1);
    }
}
#[test]
fn each_tag_belongs_to_its_own_row() {
    use postext_engine::math::{Formula, MathOptions};
    let f = Formula::parse(r"\begin{align}a&=b\tag{A}\\c&=d\\e&=f\tag{B}\end{align}", true).unwrap();
    let mut m = MathOptions::new(16.);
    m.measure = Some(480.);
    let layout = f.layout(m).unwrap();
    near(layout.width, 480.);
    let mut points = vec![];
    layout.paths(|_, p| {
        if let Some(postext_engine::PathElement::Move(p)) = p.first()
            && p.x > 430.
        {
            points.push(*p)
        }
    });
    assert_eq!(points.len(), 6);
    near(points[3].y - points[0].y, layout.height() * 2.6 / 3.6);
}
#[test]
fn fallback_text_resolves_through_the_registered_face() {
    use postext_engine::{Command, GlyphCache, paint::EquationPart};
    let v = view(r"Value $x+\text{é}$.", json!({}));
    let list = v.display_list(0).unwrap();
    let ink =
        list.commands.iter().find_map(|op| if let Command::Equation(ink) = op { Some(*ink) } else { None }).unwrap();
    let mut chars = String::new();
    ink.visit(|_, item| {
        if let EquationPart::Glyph(glyph) = item {
            assert!(glyph.id > 0);
            chars.push(glyph.scalar)
        }
        Ok::<_, ()>(())
    })
    .unwrap();
    assert_eq!(chars, "é");
    let mut cache = GlyphCache::new(v.fonts(), 1 << 20);
    let mut n = 0;
    ink.paths(&mut cache, |_, _| {
        n += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(n, 3);
    assert_eq!(cache.len(), 1);
}

#[test]
fn adjacent_formulas_are_distinct_and_inherit_their_own_foreground() {
    let v = view("Test $x$$y$ and *$z$*.", json!({}));
    let f = formulas(&v);
    assert_eq!(f.iter().map(|q| q.formula.tex()).collect::<Vec<_>>(), ["x", "y", "z"]);
    let colors = v
        .pages()
        .flat_map(Page::lines)
        .flat_map(|(_, l)| l.line.runs.iter())
        .filter(|r| r.equation.is_some())
        .map(|r| r.color)
        .collect::<Vec<_>>();
    assert_eq!(colors, [v.styles().body.text.color, v.styles().body.text.color, v.styles().body.text.italic_color]);
    let c = view("Test *$x$*.", json!({"color":{"hex":"#123456"}}));
    assert!(
        c.pages()
            .flat_map(Page::lines)
            .flat_map(|(_, l)| l.line.runs.iter())
            .any(|r| r.equation.is_some() && r.color == Color::rgb(18, 52, 86))
    );
}

#[test]
#[cfg(feature = "publication")]
fn typed_formula_and_label_names_leave_the_author_offsets_alone() {
    use postext_engine::Format;
    let v = view("Use $x+1$, :chip[Esc] and :swatch{color=#18ac}.\n\n$$a<b$$", json!({}));
    let reading: Vec<_> = v.pages().flat_map(|p| p.lines()).map(|(_, l)| l.line.accessible_text()).collect();
    let joined = reading.join(" ");
    assert!(joined.contains("Use x+1, Esc and #1188aacc.") && joined.contains("a<b"), "{joined:?}");
    let display = v.pages().flat_map(|p| p.lines()).find(|(_, l)| l.line.display_equation().is_some()).unwrap().1;
    assert_eq!(display.text(), "");
    assert_eq!(&*display.line.text, "\u{fffc}");
    for format in [Format::Svg, Format::Html, Format::HtmlReflowable] {
        let written = String::from_utf8(v.export(format).unwrap().bytes).unwrap();
        assert!(!written.contains(['\u{2064}', '\u{e1a0}', '\u{fffc}']), "{format:?}");
        for label in ["x+1", "a&lt;b"] {
            // The words of a page read the MathML, and a drawing has its name.
            let name = if format == Format::Svg { "role=\"math\" aria-label" } else { "alttext" };
            assert!(written.contains(&format!("{name}=\"{label}\"")), "{format:?} {label}");
        }
    }
}

#[test]
fn a_multline_uses_its_own_column_and_warns_only_when_the_content_is_too_wide() {
    let equation = r"$$\begin{multline}a\\b\\c\end{multline}$$";
    let widths = ["single", "double"].map(|kind| {
        let config = json!({"layout":{"layoutType":kind}});
        let doc = Document::book("Columns", "en", vec![Chapter::new("one.md", "", equation)], config).unwrap();
        let snapshot = engine().compose(&doc).unwrap();
        assert!(!snapshot.diagnostics().iter().any(|d| d.code == "math-overflow"), "{kind}");
        let eq = formulas(&snapshot)[0];
        let (_, line) = snapshot.page(0).unwrap().lines().next().unwrap();
        near(eq.layout.width, line.line.measure);
        near(line.line.runs[0].advance, eq.layout.width);
        assert_eq!(eq.layout.path_count(), 3);
        eq.layout.width
    });
    assert!(widths[1] < widths[0] / 2., "{widths:?}");
    let long = equation.replace("a\\\\", &format!("{}\\\\", "a".repeat(512)));
    let snapshot = view(&long, json!({}));
    assert!(snapshot.diagnostics().iter().any(|d| d.code == "math-overflow"));
    assert_eq!(formulas(&snapshot)[0].layout.scale, 1.);
}
