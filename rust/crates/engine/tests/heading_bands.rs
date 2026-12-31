//! Page-wide and inline designs share a semantic heading and its source.
use postext_engine::{
    Affinity, Command, Document, Edit, Engine, Location, Position, Result, Selection, Target,
    vdt::{HeadingContent, LineRole, Role},
};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Result<Engine> {
    let mut e = Engine::new();
    for family in ["EB Garamond", "Open Sans"] {
        e.register_font(family, FACE)?;
    }
    Ok(e)
}
fn config() -> Value {
    json!({
        "page":{"dpi":72,"width":{"value":320,"unit":"pt"},"height":{"value":480,"unit":"pt"},
                 "margins":{"top":20,"left":20,"bottom":20,"right":20}},
        "header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"double"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":10,"unit":"pt"},
            "lineHeight":{"value":12,"unit":"pt"},"hyphenation":{"enabled":false}},
        "headings":{"fontFamily":"EB Garamond","levels":[{"level":1,"span":"page",
            "breakBefore":{"enabled":false},"advancedDesign":{"enabled":true,
                "minHeight":{"value":72,"unit":"pt"},"slot":{"elements":[
                {"id":"paper","kind":"box","style":{"backgroundColor":{"hex":"#feeebc"}},
                    "placement":{"anchor":{"to":"page","edge":"top-left"},
                        "size":{"width":"fill","height":{"to":"#lead","edge":"bottom"}}}},
                {"id":"chapter","kind":"text","content":"Chapter {chapterNumber}","align":"left",
                    "placement":{"size":{"width":"fill"}}},
                {"id":"title","kind":"text","content":"{titleText}","fontSize":{"value":14,"unit":"pt"},
                    "align":"left","placement":{"anchor":{"to":"#chapter","edge":"below"},"size":{"width":"fill"}}},
                {"id":"lead","kind":"text","content":"{attr.lead}","align":"right",
                    "placement":{"anchor":{"to":"#title","edge":"below"},
                        "size":{"width":"fill"},"offset":{"y":{"value":4,"unit":"pt"}}}}
        ]}}}]}
    })
}
const RAW: &str = "# The **open** sea {#sea lead=\"Café 🌊 atlas\"}\n\nNotes on a winter voyage.";
#[test]
fn one_heading_owns_the_reservation_and_the_painted_text() -> Result<()> {
    let e = engine()?;
    let v = e.compose(&Document::markdown(RAW).with_config(config())?)?;
    assert_eq!(v.page_count(), 1);
    let p = v.page(0).unwrap();
    assert_eq!(p.columns.len(), 2);
    let band = p.heading_band(0).unwrap();
    assert!(band.opener && band.advanced);
    assert_eq!(band.bounds.width, p.content.width);
    assert!(band.bounds.height >= 72.);
    let f = &p.fragments[0];
    assert_eq!(f.role, Role::Heading(1));
    assert_eq!(f.bounds.width, p.columns[0].bounds.width);
    assert_eq!(p.columns[0].flow_bounds.y, band.bounds.y);
    assert_eq!(p.columns[1].flow_bounds.y, band.bounds.bottom());
    assert_eq!(p.fragments[1].bounds.y, band.bounds.bottom());
    assert_eq!(p.fragments.iter().filter(|f| matches!(f.role, Role::Heading(_))).count(), 1);
    assert_eq!(band.elements[0].id.as_ref(), "paper");
    assert_eq!(band.elements[0].bounds.bottom(), band.elements[3].bounds.bottom());
    assert_eq!(f.lines[0].role, LineRole::Generated);
    assert_eq!(f.lines[1].text(), "The open sea");
    assert_eq!(f.lines[2].text(), "Café 🌊 atlas");
    assert_eq!(band.ordinary.len(), 1);
    let mut ink = String::new();
    v.paint(0, None, |cmd| {
        if let Command::Glyphs(g) = cmd {
            ink.push_str(g.text)
        }
        Ok(())
    })?;
    assert_eq!(ink.matches("The open sea").count(), 1);
    assert_eq!(ink.matches("Café 🌊 atlas").count(), 1);
    let corner = postext_engine::Rect::new(1., 1., 2., 2.);
    assert!(p.visible(corner).any(|piece| piece.block == f.block));
    assert!(v.display_region(0,corner)?.commands.iter().any(|c|matches!(c,Command::Path(_,postext_engine::Brush::Fill(color,_)) if *color==postext_engine::Color::rgb(254,238,188))));
    Ok(())
}

#[test]
fn a_printed_attribute_has_utf8_and_utf16_geometry_beyond_the_title() -> Result<()> {
    let e = engine()?;
    let v = e.compose(&Document::markdown(RAW).with_config(config())?)?;
    let p = v.page(0).unwrap();
    let at = Location { page: 0, fragment: 0 };
    let lead = v.heading_element_source(at, 3).unwrap();
    assert_eq!(&RAW[lead.bytes()], "Café 🌊 atlas");
    assert_eq!(lead.end.utf16 - lead.start.utf16, "Café 🌊 atlas".encode_utf16().count());
    assert!(v.heading_element_source(at, 0).is_none());
    assert_eq!(&RAW[v.heading_element_source(at, 2).unwrap().bytes()], "The **open** sea");
    let f = &p.fragments[0];
    assert!(lead.start.utf8 > v.source(f.block).unwrap().end.utf8);
    assert_eq!(v.line_source(f, &f.lines[2]), Some(lead));
    let bytes = RAW.find("atlas").unwrap();
    let pos = Position::new(0, bytes);
    assert_eq!(v.block_at(pos), Some(f.block));
    let cur = v.caret(pos, Affinity::Downstream).unwrap();
    assert_eq!(cur.position(), pos);
    assert_eq!(cur.line.line, 2);
    assert!(cur.center().x > p.columns[0].bounds.right());
    assert_eq!(v.caret_at(0, cur.center()).unwrap().position(), pos);
    let hit = v.hit_test(0, cur.center()).unwrap();
    assert_eq!(hit.source, lead);
    assert!(matches!(hit.target,Target::Text(c) if c.position()==pos));
    let ranges = [Selection::new(pos, Position::new(0, bytes + 5))];
    let highlights = v.highlights(&ranges)?;
    assert!(!highlights.is_empty());
    assert!(highlights.iter().all(|h| h.line == Some(2) && h.block == f.block && h.source.start.utf8 >= bytes));
    assert_eq!(v.visible_highlights(&ranges, 0..1)?, highlights);
    Ok(())
}

#[test]
fn editing_only_the_lead_grows_the_band_and_undo_restores_the_original() -> Result<()> {
    let e = engine()?;
    let mut v = config();
    v["headings"]["levels"][0]["advancedDesign"]["minHeight"] = json!(0);
    let mut session = e.session(Document::markdown(RAW).with_config(v)?)?;
    let original = session.compose()?;
    let before = original.page(0).unwrap().heading_band(0).unwrap();
    let n = RAW.find("atlas").unwrap();
    let extra = "This archipelago was unknown to the early cartographers. ".repeat(6);
    let edit = session.edit(Edit::new(&original, 0, n..n, &extra))?;
    let after = edit.snapshot.page(0).unwrap().heading_band(0).unwrap();
    assert!(after.bounds.height > before.bounds.height);
    let HeadingContent::Text { lines, .. } = &after.elements[3].content else { panic!() };
    assert!(lines.len() > 1);
    let fresh = e.compose(edit.snapshot.document())?;
    assert!(fresh.pages().eq(edit.snapshot.pages()));
    assert_eq!(fresh.diagnostics(), edit.snapshot.diagnostics());
    let undo = session.edit(Edit::new(&edit.snapshot, 0, n..n + extra.len(), ""))?;
    assert!(original.pages().eq(undo.snapshot.pages()));
    Ok(())
}

#[test]
fn the_foot_absorbs_a_tall_design_or_just_its_snap() -> Result<()> {
    let e = engine()?;
    for span in ["column", "page"] {
        for extra in [-1., 0., 80.] {
            let mut cfg = config();
            let title = &mut cfg["headings"]["levels"][0];
            title["span"] = json!(span);
            title["snapToGrid"] = json!(true);
            title["marginBottom"] = json!({"value":20,"unit":"pt"});
            title["advancedDesign"]["minHeight"] = json!({"value":440. + extra,"unit":"pt"});
            let v = e.compose(&Document::markdown(RAW).with_config(cfg)?)?;
            let first = v.page(0).unwrap();
            let band = first.heading_band(0).unwrap();
            assert_eq!(band.bounds.bottom(), first.content.bottom(), "{span} {extra}");
            assert_eq!(band.bounds.height, first.fragments[0].bounds.height);
            assert!(!v.diagnostics().iter().any(|d| d.code == "frame-overflow"));
            if span == "page" {
                assert_eq!(first.fragments.len(), 1);
                assert_eq!(first.columns[1].flow_bounds.height, 0.);
                assert_eq!(v.page_count(), 2);
            } else {
                assert_eq!(v.page_count(), 1);
                assert_eq!(first.fragments[1].column, 1);
            }
        }
    }
    Ok(())
}

#[test]
fn explicit_rows_and_inline_faces_preserve_their_own_source() -> Result<()> {
    use postext_engine::FontDescriptor;
    let mut e = engine()?;
    let italic = e.register_font(
        FontDescriptor::new("EB Garamond").style(400, true),
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf").as_slice(),
    )?;
    let bold = e.register_font(
        FontDescriptor::new("EB Garamond").style(700, false),
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice(),
    )?;
    let raw = "# The *cold* \\\\ **sea** {#sea lead=\"One\\n**Étude** and *tides*\"}\n\nLog book.";
    let mut cfg = config();
    let elements = &mut cfg["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"];
    for n in [2, 3] {
        elements[n]["inlineMarks"] = json!(true);
    }
    let mut session = e.session(Document::markdown(raw).with_config(cfg)?)?;
    let v = session.compose()?;
    let page = v.page(0).unwrap();
    let band = page.heading_band(0).unwrap();
    assert_eq!(band.ordinary.len(), 1);
    assert_eq!(band.ordinary[0].text(), "The cold sea");
    let f = &page.fragments[0];
    let rows = &f.lines[1..];
    assert_eq!(rows.iter().map(|l| l.text()).collect::<Vec<_>>(), ["The cold", "sea", "One", "Étude and tides"]);
    assert!(rows[0].line.runs.iter().any(|r| r.font == italic));
    assert!(rows[1].line.runs.iter().all(|r| r.font == bold));
    assert_eq!(rows[3].line.runs.first().unwrap().font, bold);
    assert_eq!(rows[3].line.runs.last().unwrap().font, italic);
    for (row, word) in rows.iter().zip(["cold", "sea", "One", "tides"]) {
        let start = raw.find(word).unwrap();
        let pos = Position::new(0, start);
        let source = v.line_source(f, row).unwrap();
        assert!(source.bytes().contains(&start));
        let cur = v.caret(pos, Affinity::Downstream).unwrap();
        assert_eq!(cur.position(), pos);
        assert_eq!(v.caret_at(0, cur.center()).unwrap().position(), pos);
        let range = Selection::new(pos, Position::new(0, start + word.len()));
        let pieces = v.highlights(&[range])?;
        assert!(!pieces.is_empty());
        assert!(pieces.iter().all(|r| r.line == Some(cur.line.line)));
    }
    let at = raw.find("\\n**").unwrap();
    let changed = session.edit(Edit::new(&v, 0, at..at + 2, " "))?;
    assert_eq!(changed.snapshot.page(0).unwrap().fragments[0].lines.len(), 4);
    let fresh = e.compose(changed.snapshot.document())?;
    assert!(changed.snapshot.pages().eq(fresh.pages()));
    let undo = session.edit(Edit::new(&changed.snapshot, 0, at..at + 1, "\\n"))?;
    assert!(v.pages().eq(undo.snapshot.pages()));
    Ok(())
}

#[test]
fn disabling_the_slot_leaves_only_the_span_default() -> Result<()> {
    let e = engine()?;
    for (span, wide) in [("page", true), ("column", false)] {
        let mut cfg = config();
        let title = &mut cfg["headings"]["levels"][0];
        title["span"] = json!(span);
        title["advancedDesign"]["enabled"] = json!(false);
        let v = e.compose(&Document::markdown(RAW).with_config(cfg)?)?;
        let p = v.page(0).unwrap();
        assert_eq!(p.fragments[0].lines.len(), 1);
        assert_eq!(p.fragments[0].lines[0].text(), "The open sea");
        assert_eq!(p.heading_band(0).is_some(), wide);
        if let Some(band) = p.heading_band(0) {
            assert!(band.opener && !band.advanced);
            assert_eq!(band.elements.len(), 1);
            assert_eq!(&*band.elements[0].id, "defaultHeadingOpener");
        }
    }
    Ok(())
}

#[test]
fn anchor_failures_are_local_and_the_last_enabled_name_wins() -> Result<()> {
    let mut cfg = config();
    cfg["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"] = json!([
        {"id":"a","kind":"text","content":"discard"},
        {"id":"b","kind":"text","content":"first","placement":{"anchor":{"to":"#a","edge":"below"}}},
        {"id":"a","kind":"text","content":"second","placement":{"anchor":{"to":"#b","edge":"below"}}},
        {"id":"c","kind":"text","content":"third","placement":{"anchor":{"to":"#absent","edge":"below"}}},
        {"id":"a","kind":"text","content":"hidden","enabled":false},
        // A slot containing unkeyed elements reaches design validation
        // intact. A keyed edition patch first merges the duplicate ids.
        {"kind":"text","enabled":false}
    ]);
    let v = engine()?.compose(&Document::markdown(RAW).with_config(cfg)?)?;
    let p = v.page(0).unwrap();
    let band = p.heading_band(0).unwrap();
    assert_eq!(
        band.elements.len(),
        3,
        "{:?} {:?}",
        band.elements.iter().map(|e| &e.id).collect::<Vec<_>>(),
        v.diagnostics()
    );
    assert_eq!(p.fragments[0].lines.iter().map(|l| l.text()).collect::<Vec<_>>(), ["first", "second", "third"]);
    for code in ["duplicateElement", "cyclicAnchor", "danglingAnchor"] {
        let issues: Vec<_> = v.diagnostics().iter().filter(|d| d.code == code).collect();
        assert_eq!(issues.len(), 1, "{code}");
        assert_eq!(issues[0].page, Some(0));
        assert!(issues[0].source.is_some());
    }
    Ok(())
}

#[test]
fn a_new_page_refreshes_previous_totals_and_an_even_named_design() -> Result<()> {
    let e = engine()?;
    let mut cfg = config();
    cfg["headingStyles"] = json!([{"id":"chapter","name":"Chapter","level":1,"span":"page",
    "advancedDesign":{"enabled":true,"slot":{"elements":[
        {"id":"odd","kind":"text","parity":"odd","content":"{title}"},
        {"id":"even","kind":"text","parity":"even","content":"{titleText}"},
        {"id":"hairline","kind":"rule","color":{"hex":"#112233"},"thickness":{"value":2,"unit":"pt"},
            "placement":{"anchor":{"to":"#pages","edge":"below"},"size":{"width":"fill"}}},
        {"id":"pages","kind":"text","content":"{pageNumber} / {pageCount}",
            "placement":{"anchor":{"to":"slot","edge":"top-right"}}}
    ]}}}]);
    let raw = "---\ntitle: Estuário\n---\n\n# First {style=\"chapter\"}\n\nLog.";
    let mut s = e.session(Document::markdown(raw).with_config(cfg)?)?;
    let v = s.compose()?;
    let p = v.page(0).unwrap();
    let at = Location { page: 0, fragment: 0 };
    let band = p.heading_band(0).unwrap();
    assert_eq!(band.style.as_deref(), Some("chapter"));
    assert_eq!(&raw[v.heading_element_source(at, 0).unwrap().bytes()], "Estuário");
    assert_eq!(p.fragments[0].lines[0].text(), "Estuário");
    assert_eq!(p.fragments[0].lines[1].text(), "1 / 1");
    assert_eq!(band.elements[1].bounds.y, band.elements[2].bounds.bottom());
    assert_eq!(band.elements[1].bounds.height, 2.);
    assert!(matches!(band.elements[1].content,HeadingContent::Rule(c) if c==postext_engine::Color::rgb(17,34,51)));
    let more = "\n\n:::pagebreak\n\n# Second {style=\"chapter\"}\n\nWater.";
    let after = s.edit(Edit::new(&v, 0, raw.len()..raw.len(), more))?.snapshot;
    assert_eq!(after.page_count(), 2);
    assert_eq!(after.page(0).unwrap().fragments[0].lines[1].text(), "1 / 2");
    let other = after.page(1).unwrap();
    assert_eq!(&*other.heading_band(0).unwrap().elements[0].id, "even");
    assert_eq!(other.fragments[0].lines[0].text(), "Second");
    assert_eq!(other.fragments[0].lines[1].text(), "2 / 2");
    let fresh = e.compose(after.document())?;
    assert!(after.pages().eq(fresh.pages()));
    let undo = s.edit(Edit::new(&after, 0, raw.len()..raw.len() + more.len(), ""))?.snapshot;
    assert!(v.pages().eq(undo.pages()));
    Ok(())
}

#[test]
fn a_protected_image_uses_the_same_crop_for_the_vdt_and_the_painter() -> Result<()> {
    use postext_engine::{Chapter, OpenOptions};
    let mut cfg = config();
    cfg["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"] = json!([
        {"id":"photo","kind":"image","resourceId":"{attr.photo}","fit":"cover","focus":{"x":0.0,"y":0.5},
            "placement":{"size":{"width":{"value":60,"unit":"pt"},"height":{"value":60,"unit":"pt"}}}},
        {"id":"label","kind":"text","content":"{titleText}",
            "placement":{"anchor":{"to":"#photo","edge":"below"}}}
    ]);
    let manifest = json!({"name":"Figures","version":1,"id":"art","configVersion":postext_engine::CONFIG_VERSION,
    "locale":"en","markdown":"one.md","config":cfg,"resources":[
        {"id":"wide","kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,
            "altText":"Port and estuary","bitmap":{"fileId":"art.png","format":"png","width":3000,"height":1000},
            "safeArea":{"x":0.60,"y":0,"width":0.2,"height":1}}
    ]});
    let doc = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("one.md", "", "# Shores {photo=\"wide\"}")],
        Default::default(),
    )?;
    let v = engine()?.compose(&doc)?;
    let p = v.page(0).unwrap();
    let band = p.heading_band(0).unwrap();
    let HeadingContent::Image(img) = &band.elements[0].content else { panic!() };
    assert_eq!(&*img.alt, "Port and estuary");
    assert_eq!(img.bounds, band.elements[0].bounds);
    assert_eq!(img.bounds.bottom(), band.elements[1].bounds.y);
    let cut = img.crop.unwrap();
    assert!(cut.x <= 0.6 && cut.right() >= 0.8 - 1e-10, "{cut:?}");
    let list = v.display_region(0, img.bounds)?;
    let drawn: Vec<_> =
        list.commands.iter().filter_map(|c| if let Command::Image(i) = c { Some(*i) } else { None }).collect();
    assert_eq!(drawn, [img.as_ref()]);
    Ok(())
}

#[test]
fn the_title_column_does_not_spend_an_empty_column_retry() -> Result<()> {
    let e = engine()?;
    let text = format!("# Tide\n\n{}", "The harbour changed every winter. ".repeat(5));
    let mut cfg = config();
    cfg["page"]["width"] = json!({"value":940,"unit":"pt"});
    cfg["layout"] = json!({"layoutType":"multiple","columnCount":5});
    for field in ["avoidWidows", "avoidOrphans"] {
        cfg["bodyText"][field] = json!(true);
    }
    for field in ["widowMinLines", "orphanMinLines"] {
        cfg["bodyText"][field] = json!(2);
    }
    let h = &mut cfg["headings"]["levels"][0];
    h["marginBottom"] = json!({"value":0,"unit":"pt"});
    h["snapToGrid"] = json!(false);
    h["advancedDesign"] = json!({"enabled":true,"minHeight":{"value":425,"unit":"pt"},
        "slot":{"elements":[{"id":"title","kind":"text","content":"{titleText}"}]}});
    let mut session = e.session(Document::markdown(text.as_str()).with_config(cfg.clone())?)?;
    let v = session.compose()?;
    let p = v.page(0).unwrap();
    assert_eq!(p.columns.len(), 5);
    assert_eq!(p.heading_band(0).unwrap().bounds.height, 425.);
    assert_eq!(p.fragments.len(), 1);
    assert_eq!(p.columns[0].used, 425.);
    for c in &p.columns[1..] {
        assert_eq!(c.flow_bounds.y, p.content.y + 432.);
        assert_eq!(c.flow_bounds.height, 8.);
        assert_eq!(c.used, 0.);
    }
    assert_eq!(v.page_count(), 2);
    assert!(v.page(1).unwrap().fragments[0].lines.len() >= 3);
    let at = text.find("harbour").unwrap();
    let after = session.edit(Edit::new(&v, 0, at..at + 7, "bay"))?.snapshot;
    assert!(e.compose(after.document())?.pages().eq(after.pages()));
    cfg["bodyText"]["avoidWidows"] = json!(false);
    cfg["bodyText"]["avoidOrphans"] = json!(false);
    let free = e.compose(&Document::markdown(text.as_str()).with_config(cfg)?)?;
    let first = free.page(0).unwrap();
    assert_eq!(first.fragments[1].lines.len(), 1);
    assert_eq!(first.fragments[2].bounds.y, first.content.y + 425.);
    assert_eq!(first.columns[1].used, 5.);
    Ok(())
}

fn later_title(columns: usize, depth: f64) -> Value {
    let mut cfg = config();
    cfg["page"]["width"] = json!({"value":40+columns*180,"unit":"pt"});
    cfg["layout"] = if columns == 1 {
        json!({"layoutType":"single"})
    } else if columns == 2 {
        json!({"layoutType":"double"})
    } else {
        json!({"layoutType":"multiple","columnCount":columns})
    };
    cfg["headings"]["balancing"] = json!({"enabled":false});
    cfg["bodyText"]["avoidWidows"] = json!(true);
    cfg["bodyText"]["widowMinLines"] = json!(2);
    let h = &mut cfg["headings"]["levels"][0];
    h["spanBreak"] = json!(false);
    h["marginTop"] = json!({"value":27,"unit":"pt"});
    h["marginBottom"] = json!({"value":0,"unit":"pt"});
    h["snapToGrid"] = json!(true);
    h["advancedDesign"] = json!({"enabled":true,"minHeight":{"value":depth,"unit":"pt"},
        "slot":{"elements":[{"id":"title","kind":"text","content":"{titleText}"}]}});
    cfg
}

#[test]
fn three_bands_keep_their_own_cut_gap_destination_and_editable_rows() -> Result<()> {
    let e = engine()?;
    let raw = "# Wind {#wind}\n\nSafe.\n\n# Rain {#rain}\n\nReef.\n\n# Snow {#snow}\n\nAnchor.";
    for count in 1..=4 {
        let cfg = later_title(count, 48.);
        let mut session = e.session(Document::markdown(raw).with_config(cfg)?)?;
        let v = session.compose()?;
        assert_eq!(v.page_count(), 1);
        let p = v.page(0).unwrap();
        assert_eq!(p.columns.len(), count * 3);
        for (i, key) in ["wind", "rain", "snow"].into_iter().enumerate() {
            let at = v.reference_location(key).unwrap();
            assert_eq!(at.page, 0);
            let f = &p.fragments[at.fragment];
            let h = p.heading_band(at.fragment).unwrap();
            assert_eq!(h.opener, i == 0);
            assert_eq!(f.column, i * count);
            let col = &p.columns[f.column];
            assert_eq!(h.bounds.y, col.flow_bounds.y);
            assert_eq!(h.bounds.width, p.content.width);
            assert_eq!(col.used, h.bounds.height + 12.);
            for j in 0..count {
                let col = &p.columns[f.column + j];
                assert_eq!(col.band, i);
                if i < 2 {
                    assert_eq!(col.flow_bounds.bottom(), h.bounds.bottom() + 12.);
                    assert_eq!(p.columns[(i + 1) * count].flow_bounds.y, col.flow_bounds.bottom() + 36.);
                }
            }
            let at = raw.find(f.lines[0].text()).unwrap();
            let position = Position::new(0, at + 1);
            let c = v.caret(position, Affinity::Downstream).unwrap();
            assert_eq!(v.caret_at(0, c.center()).unwrap().position(), position);
        }
        let at = raw.find("Safe.").unwrap();
        let more = "The coast was out of sight. ".repeat(45);
        let changed = session.edit(Edit::new(&v, 0, at..at, &more))?.snapshot;
        assert!(changed.pages().eq(e.compose(changed.document())?.pages()));
        let location = changed.reference_location("rain").unwrap();
        assert_ne!(
            changed.fragment(location).unwrap().bounds,
            p.fragments[v.reference_location("rain").unwrap().fragment].bounds
        );
        let undo = session.edit(Edit::new(&changed, 0, at..at + more.len(), ""))?.snapshot;
        assert!(v.pages().eq(undo.pages()));
    }
    Ok(())
}

#[test]
fn the_last_empty_band_distinguishes_a_keep_from_a_failed_initial_fit() -> Result<()> {
    let e = engine()?;
    for count in 1..=4 {
        for (depth, receivers) in [(368., true), (369., false)] {
            let raw = "Wind.\n\n# Tide {#tide}\n\nA long day.";
            let mut s = e.session(Document::markdown(raw).with_config(later_title(count, depth))?)?;
            let v = s.compose()?;
            assert_eq!(v.page_count(), 2);
            let first = v.page(0).unwrap();
            assert_eq!(first.columns.len(), if receivers { count * 2 } else { count });
            for c in &first.columns[..count] {
                assert_eq!(c.flow_bounds.height, if receivers { 12. } else { 440. });
            }
            for c in &first.columns[count..] {
                assert_eq!(c.band, 1);
                assert!(c.fragments.is_empty());
                assert_eq!(c.used, 0.);
                assert_eq!(c.flow_bounds.y, first.content.y + 48.);
                assert_eq!(c.flow_bounds.bottom(), first.content.bottom());
            }
            let at = v.reference_location("tide").unwrap();
            assert_eq!(at.page, 1);
            assert!(v.page(1).unwrap().heading_band(at.fragment).unwrap().opener);
            let start = raw.find('#').unwrap();
            let changed = s.edit(Edit::new(&v, 0, 0..start, ""))?.snapshot;
            assert_eq!(changed.page_count(), 1);
            assert_eq!(changed.reference_location("tide").unwrap().page, 0);
            assert!(changed.pages().eq(e.compose(changed.document())?.pages()));
            let undo = s.edit(Edit::new(&changed, 0, 0..0, &raw[..start]))?.snapshot;
            assert!(v.pages().eq(undo.pages()));
        }
    }
    Ok(())
}

fn inset_title(columns: usize, depth: f64, balance: bool, keep: bool) -> Value {
    let mut cfg = later_title(columns, depth);
    cfg["page"]["height"] = json!({"value":500,"unit":"pt"});
    cfg["headings"]["balancing"]["enabled"] = json!(balance);
    cfg["calloutStyles"] = json!([{"id":"board","keepTogether":keep}]);
    cfg
}

fn rows(n: usize) -> String {
    vec!["Shore"; n].join("\\\n")
}

fn departure(columns: usize, children: &[usize]) -> String {
    let before = vec![rows(3); columns * 2].join("\n\n");
    let inside = children.iter().copied().map(rows).collect::<Vec<_>>().join("\n\n");
    format!("{before}\n\n# Wind {{#wind}}\n\n:::callout{{type=\"board\" title=\"Sailings\"}}\n{inside}\n:::")
}

#[test]
fn the_first_legal_panel_cut_owns_the_heading_keep_and_both_column_margins() -> Result<()> {
    let engine = engine()?;
    let raw = departure(2, &[2; 6]);
    for keep in [false, true] {
        let cfg = inset_title(2, 180., false, keep);
        let mut session = engine.session(Document::markdown(raw.as_str()).with_config(cfg)?)?;
        let v = session.compose()?;
        let at = v.reference_location("wind").unwrap();
        assert_eq!(at.page, usize::from(keep));
        let p = v.page(at.page).unwrap();
        let box_at = p.fragments.iter().position(|f| f.callout.is_some()).unwrap();
        let frame = &p.fragments[box_at];
        let note = frame.callout.as_ref().unwrap();
        assert_eq!(note.header[0].bounds.height, 12.);
        assert_eq!(note.body.y - frame.bounds.y, 24.5);
        assert_eq!(frame.bounds.height, if keep { 176. } else { 80. });
        assert_eq!(note.children.len(), if keep { 6 } else { 2 });
        if keep {
            let receivers = &v.page(0).unwrap().columns[2..];
            assert_eq!(receivers.len(), 2);
            assert!(receivers.iter().all(|c| c.used == 0. && c.fragments.is_empty()));
            assert_eq!(receivers[1].flow_bounds.y - receivers[0].flow_bounds.y, 180.);
        } else {
            assert_eq!(p.columns[2].used, 276.);
            assert_eq!(p.columns[3].used, 96.);
            assert_eq!(v.page(1).unwrap().columns[0].used, 48.);
        }
        let edit = raw.rfind("Shore").unwrap();
        let changed = session.edit(Edit::new(&v, 0, edit..edit, "North\\\n"))?.snapshot;
        assert!(changed.pages().eq(engine.compose(changed.document())?.pages()));
        let undone = session.edit(Edit::new(&changed, 0, edit..edit + "North\\\n".len(), ""))?.snapshot;
        assert!(undone.pages().eq(v.pages()));
    }
    Ok(())
}

#[test]
fn a_continued_box_ends_level_where_the_cuts_before_it_leave_it() -> Result<()> {
    let engine = engine()?;
    let raw = departure(2, &[33]);
    // The level cut under the title moves the rows that reach the second
    // page. The closing band is measured with the rows it really holds.
    for (depth, expected, used) in [(144., 60., 0.), (244., 156., 144.)] {
        let v = engine.compose(&Document::markdown(raw.as_str()).with_config(inset_title(2, depth, true, false))?)?;
        assert_eq!(v.page_count(), 2);
        let tail = v.page(1).unwrap();
        assert_eq!(tail.columns[0].flow_bounds.height, expected);
        assert_eq!(tail.columns[1].used, used);
        let count = v
            .pages()
            .flat_map(|p| p.fragments.iter())
            .filter(|f| f.parent.is_some())
            .map(|f| f.lines.len())
            .sum::<usize>();
        assert_eq!(count, 33);
    }
    Ok(())
}

fn port_titles(before: usize, mixed: bool, repetitions: usize) -> String {
    let mut parts = vec![rows(3); before];
    parts.push("# Wind {#wind}".into());
    for i in 0..repetitions {
        parts.push(format!("## The ship sailed early on Tuesday {{#ship{i}}}"));
        let prefix = if mixed { "###" } else { "##" };
        parts.push(format!("{prefix} East {{#east{i}}}"));
    }
    parts.push(rows(3));
    parts.join("\n\n")
}

#[test]
fn the_three_line_body_has_no_legal_split_below_the_headings() -> Result<()> {
    let e = engine()?;
    let raw = port_titles(6, true, 1);
    let cfg = inset_title(3, 82., false, false);
    let mut session = e.session(Document::markdown(raw.as_str()).with_config(cfg)?)?;
    let v = session.compose()?;
    assert_eq!(v.page_count(), 2);
    for name in ["wind", "ship0", "east0"] {
        assert_eq!(v.reference_location(name).unwrap().page, 1);
    }
    let previous = &v.page(0).unwrap().columns[3..];
    assert_eq!(previous[0].used, 40.5);
    assert!(previous.iter().all(|c| c.fragments.is_empty()));
    let p = v.page(1).unwrap();
    assert_eq!(p.fragments.last().unwrap().lines.len(), 3);
    assert_eq!(p.columns[0].used, 216.);
    Ok(())
}

#[test]
fn a_heading_in_the_next_column_shares_the_origin_below_the_design() -> Result<()> {
    let e = engine()?;
    let raw = port_titles(0, false, 2);
    let cfg = inset_title(2, 292., false, false);
    let mut session = e.session(Document::markdown(raw.as_str()).with_config(cfg)?)?;
    let v = session.compose()?;
    let p = v.page(0).unwrap();
    let first = &p.fragments[v.reference_location("ship0").unwrap().fragment];
    let last = &p.fragments[v.reference_location("east1").unwrap().fragment];
    assert_eq!((first.column, last.column), (0, 1));
    assert_eq!(first.bounds.y - p.content.y, 314.5);
    assert_eq!(last.bounds.y, first.bounds.y);
    assert_eq!(p.columns[1].used, 84.);
    Ok(())
}

#[test]
fn balancing_a_moved_run_debits_the_previous_band_once_per_extra_line() -> Result<()> {
    let e = engine()?;
    let raw = port_titles(2, true, 2);
    for (enabled, cap, first, gap) in [(false, 4, 266.5, 40.5), (true, 0, 266.5, 40.5), (true, 4, 278.5, 52.5)] {
        let mut cfg = inset_title(1, 244., enabled, false);
        cfg["headings"]["balancing"]["maxLinesPerHeading"] = json!(cap);
        let mut session = e.session(Document::markdown(raw.as_str()).with_config(cfg)?)?;
        let v = session.compose()?;
        let at = v.reference_location("ship0").unwrap();
        assert_eq!(at.page, 1);
        let p = v.page(at.page).unwrap();
        assert_eq!(p.fragments[at.fragment].bounds.y - p.content.y, first);
        assert_eq!(v.page(0).unwrap().columns[1].used, gap);
        assert_eq!(v.page(2).unwrap().columns[0].used, 36.);
    }
    Ok(())
}

fn pictured_title(
    columns: usize,
    across: Option<usize>,
    height: usize,
    position: &str,
    balance: bool,
    source: &str,
) -> Result<Document> {
    use postext_engine::{Chapter, OpenOptions};
    let mut cfg = later_title(columns, 24.);
    cfg["page"]["height"] = json!({"value":500,"unit":"pt"});
    cfg["headings"]["balancing"]["enabled"] = json!(balance);
    let placement = match across {
        Some(n) => json!({"position":position, "span":"column","columns":n}),
        None => json!({"position":position, "span":"page"}),
    };
    let manifest = json!({"name":"Figures","version":1,"id":"art","configVersion":postext_engine::CONFIG_VERSION,
    "locale":"en","markdown":"one.md","config":cfg,"resources":[
        {"id":"lamp","kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,"caption":"Lamp.",
         "altText":"Brass lantern","bitmap":{"fileId":"lamp.png","format":"png","width":200,"height":height},
         "placement":placement}
    ]});
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", source)], Default::default())
}

#[test]
fn the_float_stays_in_the_band_that_accepted_it_before_the_title() -> Result<()> {
    let source = "Port.\n\nShores.\n\n::resource{id=\"lamp\"}\n\n# Coast\n\nEnd.";
    let engine = engine()?;
    for (columns, across, position, owner) in
        [(1, 1, "bottom", 0), (2, 1, "bottom", 0), (2, 1, "top", 1), (3, 2, "top", 1)]
    {
        let doc = pictured_title(columns, Some(across), 240, position, false, source)?;
        let mut session = engine.session(doc)?;
        let old = session.compose()?;
        let start = source.find("Coast").unwrap();
        let modified = session.edit(Edit::new(&old, 0, start..start, "New "))?.snapshot;
        assert!(modified.pages().eq(engine.compose(modified.document())?.pages()));
        for snapshot in [&old, &modified] {
            let page = snapshot.page(0).unwrap();
            let (index, f) = page.fragments.iter().enumerate().find(|(_, f)| f.floating).unwrap();
            assert_eq!(f.column, owner);
            assert!(page.columns[owner].fragments.contains(&index));
            assert_eq!(page.columns.iter().filter(|c| c.fragments.contains(&index)).count(), 1);
            let heading = page.fragments.iter().find(|f| f.role == Role::Heading(1)).unwrap();
            assert_eq!(heading.column, columns);
            let body = page.fragments.iter().rfind(|f| f.role == Role::Paragraph).unwrap();
            assert_eq!(body.column, columns);
            assert!(body.bounds.y >= heading.bounds.bottom());
            if position == "top" {
                assert!(heading.bounds.y >= f.bounds.bottom());
                assert!(page.columns[columns].used >= heading.bounds.height + body.bounds.height);
            } else {
                assert!(f.bounds.y >= body.bounds.bottom());
            }
        }
    }
    Ok(())
}

#[test]
fn the_next_column_head_belongs_to_the_article_that_released_the_picture() -> Result<()> {
    let source = "Port.\n\n# Coast\n\nArrivals.\n\n::resource{id=\"lamp\"}\n\n# Tides\n\nEnd.";
    let engine = engine()?;
    for columns in [2, 3] {
        for balance in [true, false] {
            let book = pictured_title(columns, Some(1), 80, "top", balance, source)?;
            let view = engine.compose(&book)?;
            let page = view.page(0).unwrap();
            let art = page.fragments.iter().find(|f| f.floating).unwrap();
            let mut headings = page.fragments.iter().filter(|f| f.role == Role::Heading(1));
            let first = headings.next().unwrap();
            let next = headings.next().unwrap();
            let paragraph = page.fragments.iter().find(|f| f.role == Role::Paragraph && f.column == columns).unwrap();
            assert_eq!(first.column, columns);
            assert_eq!(art.column, columns + 1);
            assert_eq!(next.column, columns * 2);
            assert_eq!(paragraph.bounds.y, art.bounds.y);
            assert!(art.bounds.y >= first.bounds.bottom());
            assert!(page.columns[art.column].flow_bounds.y >= art.bounds.bottom());
            assert!(next.bounds.y >= page.columns[art.column].flow_bounds.y);
            assert_eq!(page.columns[1].flow_bounds.y, page.content.y);
            assert_eq!(page.columns[1].flow_bounds.height, page.columns[0].flow_bounds.height);
        }
    }
    Ok(())
}

#[test]
fn a_head_across_the_page_waits_for_the_closing_band_without_stealing_the_title() -> Result<()> {
    let source = "::resource{id=\"lamp\"}\n\nThe port.\n\n# Coast\n\nEnd.";
    let doc = pictured_title(2, None, 80, "top", false, source)?;
    let engine = engine()?;
    let placed = engine.compose(&doc)?;
    let mut cfg = doc.config().clone();
    cfg["layout"]["hugClosingFloats"] = json!(false);
    let at_foot = engine.compose(&doc.with_config(cfg)?)?;
    let a = placed.page(0).unwrap();
    let b = at_foot.page(0).unwrap();
    let lifted = a.fragments.iter().find(|f| f.floating).unwrap();
    let original = b.fragments.iter().find(|f| f.floating).unwrap();
    let shift = lifted.bounds.y - original.bounds.y;
    assert!(shift < 0.);
    assert_eq!(lifted.column, 2);
    assert_eq!(lifted.column, original.column);
    assert_eq!(lifted.bounds.height, original.bounds.height);
    assert_eq!(a.columns, b.columns);
    let before = original.lines.iter().find(|l| l.role == LineRole::Caption).unwrap();
    let after = lifted.lines.iter().find(|l| l.role == LineRole::Caption).unwrap();
    assert_eq!(after.baseline(), before.baseline() + shift);
    assert_eq!(after.bounds.y, before.bounds.y + shift);
    assert!(lifted.bounds.y > a.fragments.iter().find(|f| f.role == Role::Heading(1)).unwrap().bounds.bottom());
    Ok(())
}

#[test]
fn an_inline_page_figure_and_the_following_title_share_one_gap() -> Result<()> {
    let engine = engine()?;
    for n in [1, 2, 3] {
        let doc = pictured_title(n, None, 80, "here", false, "Port.\n\n::resource{id=\"lamp\"}\n\n# Coast\n\nEnd.")?;
        let mut cfg = doc.config().clone();
        cfg["layout"]["inlineResourceGap"] = json!("above");
        let above = engine.compose(&doc.with_config(cfg)?)?;
        let both = engine.compose(&doc)?;
        let a = above.page(0).unwrap();
        let b = both.page(0).unwrap();
        let y =
            |page: &postext_engine::Page| page.fragments.iter().find(|f| f.role == Role::Heading(1)).unwrap().bounds.y;
        assert_eq!(y(b) - y(a), 12.);
        assert_eq!(a.columns.len(), b.columns.len());
        assert_eq!(a.columns.len(), if n == 1 { 2 } else { n * 2 + 1 });
    }
    Ok(())
}

#[test]
fn the_balanced_column_edges_measure_the_picture_and_its_caption() -> Result<()> {
    let source = "Jetty.\n\n".repeat(18) + "::resource{id=\"lamp\"}\n\n# Coast\n\nEnd.";
    let engine = engine()?;
    for position in ["bottom", "top"] {
        let doc = pictured_title(3, Some(1), 80, position, true, &source)?;
        let snapshot = engine.compose(&doc)?;
        let page = snapshot.page(0).unwrap();
        let picture = page.fragments.iter().find(|f| f.floating).unwrap();
        let column = &page.columns[picture.column];
        assert_eq!(picture.column, 2);
        let width = column.flow_bounds.right() - column.flow_bounds.x;
        assert_ne!(width, column.flow_bounds.width);
        assert_eq!(picture.bounds.width, width);
        let image = page.images().next().unwrap();
        assert_eq!(image.bounds.width, width);
        assert_eq!(image.bounds.height, width * (80. / 200.));
        let caption = picture.lines.iter().find(|l| l.role == LineRole::Caption).unwrap();
        assert!(caption.bounds.y >= image.bounds.bottom());
        assert!(snapshot.diagnostics().iter().all(|d| d.code != "float-convergence"));
    }
    Ok(())
}

#[test]
fn an_unquoted_opener_value_keeps_its_own_range_in_the_band_and_tree() -> Result<()> {
    let source = "# The 🦉 {#owl lead=Doe draft}\r\n\r\nNotes.";
    let engine = engine()?;
    let mut session = engine.session(Document::markdown(source).with_config(config())?)?;
    let mut view = session.compose()?;
    let at = source.find("Doe").unwrap();
    let location = Location { page: 0, fragment: 0 };
    for name in ["Doe", "Álvarez"] {
        let span = view.heading_element_source(location, 3).unwrap();
        let chapter = &view.document().chapter(0).unwrap().source;
        assert_eq!(chapter.slice(span.bytes())?, name);
        assert_eq!(span.start.utf8, at);
        assert_eq!(span.start.utf16, source[..at].encode_utf16().count());
        assert_eq!(span.end.utf16 - span.start.utf16, name.encode_utf16().count());
        let tree = view.document_tree();
        let places = &tree["pages"][0]["columns"][0]["blocks"][0]["attrSources"];
        assert_eq!(places["lead"], json!({"start":span.start.utf16,"end":span.end.utf16}));
        for (attr, expected) in [("id", "owl"), ("draft", "draft")] {
            let start = chapter.at_utf16(places[attr]["start"].as_u64().unwrap() as usize)?.utf8;
            let end = chapter.at_utf16(places[attr]["end"].as_u64().unwrap() as usize)?.utf8;
            assert_eq!(chapter.slice(start..end)?, expected);
        }
        if name == "Doe" {
            view = session.edit(Edit::new(&view, 0, span.bytes(), "Álvarez"))?.snapshot;
            assert!(view.document_tree() == engine.compose(view.document())?.document_tree());
        }
    }
    Ok(())
}

#[test]
fn a_long_number_separator_keeps_one_number_and_the_source_of_the_first_letter() -> Result<()> {
    let source = "# A title to look for\n\nBody.";
    let e = engine()?;
    for (span, design) in [(false, false), (true, false), (true, true)] {
        let mut cfg = config();
        cfg["page"]["width"]["value"] = json!(640);
        let h = &mut cfg["headings"]["levels"][0];
        h["numberingTemplate"] = json!("{1}");
        h["numberSeparator"] = json!("     ");
        if !span {
            h.as_object_mut().unwrap().remove("span");
        }
        if !design {
            h.as_object_mut().unwrap().remove("advancedDesign");
        }
        let v = e.compose(&Document::markdown(source).with_config(cfg)?)?;
        let p = v.page(0).unwrap();
        let f = &p.fragments[0];
        if design {
            assert_eq!(f.lines[1].text(), "A title to look for");
        } else {
            assert_eq!(f.lines[0].text(), "1 A title to look for");
        }
        let tree = v.document_tree();
        let heading = &tree["pages"][0]["columns"][0]["blocks"][0];
        assert_eq!(heading["plainPrefixLen"], 2, "span={span} design={design}");
        assert_eq!(heading["sourceMap"], json!((2..21).collect::<Vec<_>>()));
        assert_eq!(heading["lines"][0]["sourceEnd"], 21);
        let letter = v.highlights(&[Selection::new(Position::new(0, 2), Position::new(0, 3))])?;
        assert!(!letter.is_empty());
    }
    Ok(())
}
