//! Independently measure an in-memory IDML package and emit the fields
//! used by the host differential. JSON is outside all operation timers.
#[cfg(feature = "publication")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "publication")]
mod driver {
    use super::timings::Recorder;
    use postext_engine::{
        CancellationToken,
        publication::idml::{
            self, Document, Limits, Package,
            resources::{StyleKind, StyleResolver, Styles},
        },
    };
    use serde_json::{Value, json};
    use std::hint::black_box;
    use std::io::{self, Write};
    use std::path::PathBuf;

    #[derive(serde::Serialize)]
    struct Geometry<'a> {
        key: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        spread: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        page: Option<&'a str>,
        #[serde(flatten)]
        location: Option<idml::geometry::ItemGeometry<'a>>,
        parents: Vec<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<idml::geometry::TextBox>,
        columns: Vec<idml::geometry::Column>,
        #[serde(skip_serializing_if = "Option::is_none")]
        crop: Option<idml::geometry::GraphicCrop>,
    }
    fn geometry<'a>(items: &idml::geometry::ItemIndex<'a>) -> Vec<Geometry<'a>> {
        items
            .iter()
            .map(|(key, at)| {
                let location = at.geometry();
                let text = at.item.text_box(location.as_ref());
                let columns = at.item.text_columns();
                assert!(columns.len() < 100_000, "unexpected control column count");
                Geometry {
                    key,
                    spread: location.as_ref().map(|g| g.spread.id.as_str()),
                    page: location.as_ref().and_then(|g| g.page).map(|p| p.id.as_str()),
                    location,
                    parents: at.parents.iter().map(|p| p.id.as_str()).collect(),
                    text,
                    columns: columns.collect(),
                    crop: at.item.graphic_crop(),
                }
            })
            .collect()
    }
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Placed<'a> {
        item: &'a str,
        master: &'a str,
        master_page: &'a str,
        to_page: postext_engine::Transform,
        #[serde(rename = "box")]
        bounds: idml::geometry::Bounds,
        depth: usize,
    }
    #[derive(serde::Serialize)]
    struct Master<'a> {
        page: &'a str,
        items: Vec<Placed<'a>>,
    }
    fn masters<'a>(doc: &'a Document, index: &idml::geometry::ItemIndex<'a>) -> Vec<Master<'a>> {
        doc.layout
            .pages()
            .map(|p| Master {
                page: &p.id,
                items: index
                    .master_items(p)
                    .into_iter()
                    .map(|m| Placed {
                        item: &m.item.id,
                        master: &m.master.id,
                        master_page: &m.master_page.id,
                        to_page: m.to_page,
                        bounds: m.bounds,
                        depth: m.depth,
                    })
                    .collect(),
            })
            .collect()
    }
    #[derive(serde::Serialize)]
    struct ResolvedParagraph {
        paragraph: idml::format::ParagraphFormat,
        runs: Vec<idml::format::CharacterFormat>,
    }
    #[derive(serde::Serialize)]
    struct FormattedStory<'a> {
        key: &'a str,
        text: String,
        paragraphs: Vec<ResolvedParagraph>,
    }
    fn formats<'a>(doc: &'a Document, resolver: &mut StyleResolver<'_>) -> Vec<FormattedStory<'a>> {
        doc.stories
            .iter()
            .map(|(key, s)| FormattedStory {
                key,
                text: s.plain_text(),
                paragraphs: s
                    .paragraphs
                    .iter()
                    .map(|p| ResolvedParagraph {
                        paragraph: resolver.paragraph(p).paragraph_format(),
                        runs: p.runs.iter().map(|run| resolver.run(p, run).character_format()).collect(),
                    })
                    .collect(),
            })
            .collect()
    }
    #[derive(serde::Serialize)]
    struct Colors<'a> {
        key: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        full: Option<idml::resources::ResolvedColor>,
        #[serde(skip_serializing_if = "Option::is_none")]
        half: Option<idml::resources::ResolvedColor>,
    }
    fn colors(doc: &Document) -> idml::Result<Vec<Colors<'_>>> {
        let r = &doc.resources;
        r.swatches
            .keys()
            .map(|key| Ok(Colors { key, full: r.resolve_color(key, None)?, half: r.resolve_color(key, Some(50.))? }))
            .collect()
    }
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct PlacedFrame<'a> {
        item: &'a str,
        spread: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        page: Option<&'a str>,
        page_index: isize,
        #[serde(skip_serializing_if = "Option::is_none", rename = "box")]
        bounds: Option<idml::geometry::Bounds>,
        text_path: bool,
        hidden: bool,
        hidden_layer: bool,
        nonprinting: bool,
        pasteboard: bool,
    }
    #[derive(serde::Serialize)]
    struct Attachment<'a> {
        item: &'a str,
        paragraph: usize,
        within: idml::order::Within,
        entry: Entry<'a>,
    }
    #[derive(serde::Serialize)]
    struct Entry<'a> {
        story: &'a str,
        flags: idml::order::StoryFlags,
        frames: Vec<PlacedFrame<'a>>,
        anchored: Vec<Attachment<'a>>,
    }
    fn ordered<'a>(
        order: &idml::order::ReadingOrder<'a>,
        e: &idml::order::OrderedStory<'a>,
        depth: usize,
    ) -> Entry<'a> {
        assert!(depth < 128, "unexpected control anchor depth");
        Entry {
            story: &e.story.id,
            flags: e.flags,
            frames: e
                .frames
                .iter()
                .map(|p| PlacedFrame {
                    item: &p.item.id,
                    spread: &p.spread.id,
                    page: p.page.map(|v| v.id.as_str()),
                    page_index: p.page_index,
                    bounds: p.bounds,
                    text_path: p.text_path,
                    hidden: p.hidden,
                    hidden_layer: p.hidden_layer,
                    nonprinting: p.nonprinting,
                    pasteboard: p.pasteboard,
                })
                .collect(),
            anchored: e
                .anchored
                .iter()
                .map(|a| Attachment {
                    item: &a.item.id,
                    paragraph: a.paragraph,
                    within: a.within,
                    entry: ordered(order, order.get(a.story).unwrap(), depth + 1),
                })
                .collect(),
        }
    }
    fn sequence<'a>(items: &idml::geometry::ItemIndex<'a>) -> Vec<Entry<'a>> {
        let order = items.reading_order();
        order.iter().map(|e| ordered(&order, e, 0)).collect()
    }
    fn families() -> [(&'static str, StyleKind); 5] {
        use StyleKind::*;
        [("paragraph", Paragraph), ("character", Character), ("object", Object), ("table", Table), ("cell", Cell)]
    }
    fn projection(styles: &Styles, resolver: &mut StyleResolver<'_>) -> Value {
        let mut result = json!({});
        for (name, kind) in families() {
            result[name] = Value::Array(
                styles
                    .family(kind)
                    .iter()
                    .map(|(key, style)| {
                        let chain: Vec<_> = styles.chain(kind, key).into_iter().map(|s| &s.id).collect();
                        json!({"key":key,"path":style.path(),"chain":chain,"props":resolver.computed(kind,key)})
                    })
                    .collect(),
            );
        }
        result
    }
    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut args = std::env::args_os().skip(1);
        let path = PathBuf::from(args.next().ok_or("missing input")?);
        let out = PathBuf::from(args.next().ok_or("missing output")?);
        let reps: usize = args.next().ok_or("missing iterations")?.to_string_lossy().parse()?;
        assert!(reps > 0);
        std::fs::create_dir(&out)?;
        let bytes = std::fs::read(path)?;
        let limits = Limits::default();
        let cancel = CancellationToken::new();
        let mut rec = Recorder::default();
        macro_rules! measure {
            ($name:literal,$expr:expr) => {{
                let mut last = None;
                for _ in 0..reps {
                    last = Some(rec.time($name, || $expr)?);
                }
                last.unwrap()
            }};
        }
        let model_only = args.next().is_some_and(|s| s == "--model-only");
        if !model_only {
            let pkg = measure!("open", Package::open(&bytes));
            let design = measure!("design", pkg.design_map(limits, &cancel));
            let (resources, mut warnings) = measure!("resources", pkg.resources(&design.parts, limits, &cancel));
            let (spreads, spread_warnings) =
                measure!("spreads", pkg.spreads(&design.parts, resources.preferences.facing_pages, limits, &cancel));
            warnings.extend(spread_warnings);
            let styles = &resources.styles;
            let mut resolver = StyleResolver::new(styles);
            for _ in 0..reps {
                rec.time("styles", || {
                    let mut views = Vec::new();
                    for (_, kind) in families() {
                        for (id, style) in styles.family(kind) {
                            black_box(resolver.computed(kind, id));
                            views.push((
                                style.path(),
                                styles.chain(kind, id).into_iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
                            ));
                        }
                    }
                    views
                });
            }
            for (i, name) in pkg.names().enumerate() {
                std::fs::write(out.join(format!("{i}.bin")), pkg.bytes(name)?.unwrap())?;
            }
            let names = pkg.names().collect::<Vec<_>>();
            std::fs::write(out.join("parts.json"), serde_json::to_vec(&names)?)?;
            std::fs::write(out.join("design.json"), serde_json::to_vec(&design)?)?;
            std::fs::write(out.join("resources.json"), serde_json::to_vec(&resources)?)?;
            std::fs::write(out.join("spreads.json"), serde_json::to_vec(&spreads)?)?;
            std::fs::write(out.join("warnings.json"), serde_json::to_vec(&warnings)?)?;
            std::fs::write(out.join("styles.json"), serde_json::to_vec(&projection(styles, &mut resolver))?)?;
        }
        let doc = measure!("read", Document::read_with(&bytes, limits, &cancel));
        println!("@resident");
        io::stdout().flush()?;
        io::stdin().read_line(&mut String::new())?;
        if !model_only {
            let mut resolver = StyleResolver::new(&doc.resources.styles);
            let mut formatted = Vec::new();
            for _ in 0..reps {
                formatted = rec.time("formats", || formats(&doc, &mut resolver));
            }
            std::fs::write(out.join("formats.json"), serde_json::to_vec(&formatted)?)?;
            let swatches = measure!("colours", colors(&doc));
            std::fs::write(out.join("colours.json"), serde_json::to_vec(&swatches)?)?;
            let items = rec.time("index", || doc.item_index());
            let mut threads = Vec::new();
            for _ in 0..reps {
                threads = rec.time("order", || sequence(&items));
            }
            std::fs::write(out.join("order.json"), serde_json::to_vec(&threads)?)?;
            let mut summary = items.inspect();
            for _ in 0..reps {
                summary = rec.time("inspect", || items.inspect());
            }
            std::fs::write(out.join("inspect.json"), serde_json::to_vec(&summary)?)?;
            let mut inherited = Vec::new();
            for _ in 0..reps {
                inherited = rec.time("master", || masters(&doc, &items));
            }
            std::fs::write(out.join("master.json"), serde_json::to_vec(&inherited)?)?;
            let mut placed = Vec::new();
            for _ in 0..reps {
                placed = rec.time("geometry", || geometry(&items));
            }
            std::fs::write(out.join("geometry.json"), serde_json::to_vec(&placed)?)?;
            let text: Vec<_> = doc.stories.values().map(|s| s.plain_text()).collect();
            std::fs::write(out.join("text.json"), serde_json::to_vec(&text)?)?;
        }
        let mut writer = io::BufWriter::new(std::fs::File::create(out.join("model.json"))?);
        serde_json::to_writer(&mut writer, &doc)?;
        writer.flush()?;
        println!(
            "{}",
            json!({"backend":"rust","samples":rec.samples,"allocationRequests":rec.requests,"allocatedBytes":rec.bytes})
        );
        Ok(())
    }
}

#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    driver::run()
}
#[cfg(not(feature = "publication"))]
fn main() {
    eprintln!("enable publication to run the IDML probe");
}
