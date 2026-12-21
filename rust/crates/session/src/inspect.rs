//! Small, opt-in projections. A compose response never traverses the VDT.
mod composed;
mod objects;
pub(crate) mod opening;
mod readings;
mod tabs;
use super::commands::{flag, index, text};
use objects::{image, object};
use postext_engine::{
    BlockId, Color, Diagnostic, Error, Fragment, LineId, Location, Offset, PlacedLine, Point, Rect, Result, Severity,
    Snapshot, SourceRange, Transform, WritingMode,
    quality::{ContrastMedia, ContrastProblem, Interruption, ReadingOrderIssue, ReferenceProblem},
    vdt::{Decoration, LineRole, Role},
};
use serde_json::{Value, json};

pub fn point(p: Point) -> Value {
    json!([p.x, p.y])
}
pub fn rect(b: Rect) -> Value {
    json!([b.x, b.y, b.width, b.height])
}
pub fn block(b: BlockId) -> Value {
    json!([b.chapter, b.index])
}
pub fn offset(o: Offset) -> Value {
    json!({"utf8":o.utf8,"utf16":o.utf16})
}
pub fn source(s: SourceRange) -> Value {
    json!({"chapter":s.chapter,"start":offset(s.start),"end":offset(s.end)})
}
pub fn mode(w: WritingMode) -> &'static str {
    match w {
        WritingMode::VerticalRl => "vertical-rl",
        WritingMode::VerticalLr => "vertical-lr",
        _ => "horizontal-tb",
    }
}
fn color(c: Color) -> Value {
    json!([c.r, c.g, c.b, c.a])
}
pub fn location(v: &Value) -> Result<Location> {
    Ok(Location { page: index(v, "page")?, fragment: index(v, "fragment")? })
}
pub fn address(v: &Value) -> Result<BlockId> {
    Ok(BlockId { chapter: index(v, "chapter")?, index: index(v, "block")? })
}
pub fn line_id(v: &Value) -> Result<LineId> {
    Ok(LineId { location: location(v)?, line: index(v, "line")? })
}

pub fn summary(view: &Snapshot) -> Value {
    let s = view.statistics();
    json!({"revision":view.revision(),"pages":view.page_count(),"spreads":view.spread_count(),
        "diagnostics":view.diagnostics().len(),"statistics":{
        "parsedChapters":s.parsed_chapters,"parsedBlocks":s.parsed_blocks,"measured":s.measured,
        "reusedParagraphs":s.reused_paragraphs,"passes":s.passes,"composedPages":s.composed_pages,
        "reusedPages":s.reused_pages,"converged":s.converged}})
}
pub(crate) fn diagnostics(items: &[Diagnostic]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|d| {
                json!({"code":d.code,
        "severity":match d.severity{Severity::Info=>"info",Severity::Warning=>"warning",Severity::Error=>"error"},
        "message":d.message,"source":d.source.map(source),"page":d.page})
            })
            .collect(),
    )
}
pub fn line_role(role: LineRole) -> &'static str {
    match role {
        LineRole::Body => "body",
        LineRole::Initial => "initial",
        LineRole::Hanging => "hanging",
        LineRole::Caption => "caption",
        LineRole::ResourceNote => "resourceNote",
        LineRole::Marker => "marker",
        LineRole::Cell(..) => "cell",
        LineRole::Generated => "generated",
        LineRole::Annotation => "annotation",
        _ => "other",
    }
}

fn line(view: &Snapshot, owner: Option<&Fragment>, placed: &PlacedLine, glyphs: bool) -> Value {
    projected_line(view, owner, placed, glyphs, None)
}

// Only plain generated panel lines have their scale folded into the
// projection. Protocol 1 readers apply the surface turn to all of panel.
// Ink and glyphs are relative to the line. The baseline is absolute.
fn projected_line(
    view: &Snapshot,
    owner: Option<&Fragment>,
    placed: &PlacedLine,
    glyphs: bool,
    fit: Option<(Point, f64)>,
) -> Value {
    let l = &placed.line;
    let (bounds, origin, baseline, scale) = if let Some((anchor, scale)) = fit {
        let map = Transform::scale_about(anchor, scale);
        let b = map.bounds(placed.bounds);
        let base = if l.writing.vertical() { b.x } else { b.y };
        (b, map.apply(placed.origin()), base + l.baseline * scale, scale)
    } else {
        (placed.bounds, placed.origin(), placed.baseline(), 1.)
    };
    let mut value = json!({"text":l.text.as_ref(),"role":line_role(placed.role),
        "source":owner.and_then(|f|view.line_source(f,placed)).map(source),
        "bounds":rect(bounds),"origin":point(origin),"advance":l.advance*scale,
        "baseline":baseline,"writing":mode(l.writing),"rtl":l.rtl,
        "hyphenated":l.hyphenated,"overfull":l.overfull,"spaceRatio":l.space_ratio,"tracking":l.tracking*scale,
        "letterSpacing":l.letter_spacing*scale,"glyphCount":l.glyphs.len()});
    if let Some(task) = placed.task_box() {
        value["taskBox"] = json!({
            "checked":task.checked,"color":color(task.color),"bounds":rect(task.bounds),
            "stroke":task.stroke,"outline":rect(task.outline()),"tick":task.tick().map(|points|points.map(point))
        });
    }
    if let LineRole::Cell(row, column) = placed.role {
        value["cell"] = json!([row, column]);
    }
    if glyphs {
        if !l.tabs().is_empty() {
            value["tabs"] = tabs::project(l, owner.map(|f| (view, f, placed)), scale);
        }
        if !l.readings().is_empty() {
            value["readings"] = readings::project(l, owner.map(|f| (view, f, placed)), scale);
        }
        lettering(&mut value, l, scale);
        for (i, run) in l.runs.iter().enumerate() {
            if let Some(index) = l.reading_index(run) {
                value["runs"][i]["readingIndex"] = json!(index);
            }
            if run.is_leader() {
                value["runs"][i]["leader"] = Value::Bool(true);
            }
            if let Some(eq) = &run.equation {
                value["runs"][i]["equation"] = objects::equation(view, owner, placed, run, eq);
            }
            if let Some(chip) = &run.chip {
                let map = chip
                    .placement(run.start, l.baseline, l.writing.vertical())
                    .then(postext_engine::Transform::translation(placed.origin()));
                value["runs"][i]["chip"] = json!({
                    "kind":match chip.kind {
                        postext_engine::InlineBoxKind::Label=>"label",
                        postext_engine::InlineBoxKind::Swatch=>"swatch",
                        _=>"other"
                    },
                    "style":chip.style.as_ref(),"field":chip.field.as_deref(),"attributes":chip.attrs,
                    "bounds":rect(map.bounds(chip.bounds())),"transform":map.0,
                    "size":chip.size,"width":chip.width,"ascent":chip.ascent,"descent":chip.descent,
                    "marginLeft":chip.left,"marginRight":chip.right,"paddingX":chip.padding,"borderWidth":chip.border,"borderRadius":chip.radius,
                    "background":color(chip.background),"borderColor":color(chip.stroke),
                    "label":chip.label.as_ref().map(|l|line(view,None,l,true))
                });
            }
        }
    }
    value
}
fn lettering(value: &mut Value, l: &postext_engine::Line, scale: f64) {
    value["runs"]=Value::Array(l.runs.iter().map(|run|json!({
        "glyphs":[run.glyphs.start,run.glyphs.end],"bytes":[run.text.start,run.text.end],"font":run.font.index(),
        "size":run.size*scale,"weight":run.weight,"italic":run.italic,"color":color(run.color),"level":run.level,
        "scale":point(run.scale),"rotation":run.rotation,"advance":run.advance*scale,"start":run.start*scale,
        "underline":run.underline,"strike":run.strike,"ink":run.ink.map(|r|rect(Rect::new(r.x*scale,r.y*scale,r.width*scale,r.height*scale)))
    })).collect());
    value["glyphs"] = Value::Array(
        l.glyphs
            .iter()
            .map(|g| {
                json!([
                    g.id,
                    g.cluster,
                    g.cluster_end,
                    g.source_start,
                    g.source_end,
                    g.origin.x * scale,
                    g.origin.y * scale,
                    g.advance * scale,
                    g.pen * scale
                ])
            })
            .collect(),
    );
}
fn role(r: &Role) -> &str {
    match r {
        Role::Paragraph => "paragraph",
        Role::Heading(_) => "heading",
        Role::ListItem(_) => "listItem",
        Role::Quote => "quote",
        Role::Code => "code",
        Role::Figure => "figure",
        Role::Table => "table",
        Role::Note(_) => "note",
        Role::Callout => "callout",
        Role::Formula => "formula",
        Role::Score => "score",
        Role::Diagram => "diagram",
        Role::Navigation => "navigation",
        Role::Other(name) => name,
        _ => "other",
    }
}

fn fragment(view: &Snapshot, f: &Fragment, glyphs: bool) -> Value {
    let mut item = json!({"block":block(f.block),"source":view.fragment_source(f).map(source),
        "kind":view.interchange_kind(f),"role":role(&f.role),"parent":f.parent,"bounds":rect(f.bounds),
        "column":f.column,"firstLine":f.first_line,"last":f.last,"floating":f.floating,"transform":f.transform.0,
        "language":f.language.as_ref(),"anchor":f.anchor.as_deref(),"object":f.object.as_deref().map(object),
        "lines":f.lines.iter().map(|l|line(view,Some(f),l,glyphs)).collect::<Vec<_>>()});
    if f.opening.is_some() {
        item["opening"] = opening::placed(view, f);
    }
    if let Some(g) = &f.generated {
        use postext_engine::vdt::GeneratedKind;
        let (kind, key) = match &g.kind {
            GeneratedKind::BibliographyHeading => ("bibliographyHeading", None),
            GeneratedKind::BibliographyEntry(id) => ("bibliographyEntry", Some(id.as_ref())),
            GeneratedKind::CitationNote(id) => ("citationNote", Some(id.as_ref())),
            GeneratedKind::Contents(_) => ("contents", None),
            _ => ("other", None),
        };
        item["generated"] = json!({"ordinal":g.ordinal,"kind":kind,"key":key,"before":g.before});
    }
    if let Some(entry) = f.contents_entry() {
        let destination = view.contents_destination(f).and_then(|loc| {
            let placed = view.fragment(loc)?;
            Some(json!({"page":loc.page,"fragment":loc.fragment,"block":block(placed.block)}))
        });
        item["contents"] = json!({
            "target":block(entry.target),"source":view.source(entry.target).map(source),
            "destination":destination,"level":entry.level,"numbered":entry.numbered,
            "title":&*entry.title,"number":&*entry.number,"subtitle":entry.subtitle.as_deref(),
            "label":entry.label.as_deref(),"leader":entry.leader.as_deref(),
        });
    }
    match &f.role {
        Role::Heading(n) | Role::ListItem(n) => item["level"] = json!(n),
        Role::Note(key) => item["note"] = json!(key.as_ref()),
        _ => (),
    }
    if let Some(frame) = &f.callout {
        item["callout"] = json!({"style":frame.style.as_ref(),"body":rect(frame.body),
            "children":[frame.children.start,frame.children.end],"title":frame.title.value.as_ref(),
            "header":frame.header.iter().map(|l|line(view,None,l,glyphs)).collect::<Vec<_>>(),
            "background":color(frame.background),"border":frame.border.map(|(c,w)|(color(c),w)),
            "stripe":frame.stripe.map(|(r,c)|(rect(r),color(c)))});
    }
    item
}

fn page(view: &Snapshot, n: usize, glyphs: bool) -> Result<Value> {
    let p = view.page(n).ok_or(Error::InvalidPosition)?;
    let mut result = json!({"revision":view.revision(),"index":p.index,"number":p.number,"label":p.label.as_ref(),
        "numberFormat":p.number_format.as_ref(),"explicitPageLabel":p.has_explicit_label(),
        "numberingRestart":view.page_number_restarts().binary_search(&n).is_ok(),
        "bounds":rect(p.bounds),"trim":rect(p.trim),"bleed":rect(p.bleed),
        "cropMarks":p.crop_marks().map(|m|json!([point(m.from),point(m.to)])).collect::<Vec<_>>(),
        "content":rect(p.content),"background":color(p.background),
        "columns":p.columns.iter().map(|c|json!({"index":c.index,"band":c.band,"spanning":c.spanning,
            "bounds":rect(c.bounds),"flow":rect(c.flow_bounds),"used":c.used,"fragments":c.fragments.as_ref()})).collect::<Vec<_>>(),
        "fragments":p.fragments.iter().map(|f|fragment(view,f,glyphs)).collect::<Vec<_>>(),
        "notes":p.note_areas.iter().map(|a|json!({"bounds":rect(a.bounds),"column":a.column,
            "fragments":[a.fragments.start,a.fragments.end]})).collect::<Vec<_>>(),
        "decorations":p.decorations.iter().map(|d| match d {
            Decoration::Fill(b,c)=>json!({"kind":"fill","bounds":rect(*b),"color":color(*c)}),
            Decoration::Text(l)=>json!({"kind":"text","line":line(view,None,l,glyphs)}),
            Decoration::Image(i)=>image(i),_=>Value::Null,
        }).collect::<Vec<_>>() });
    if let Some(reason) = p.blank_reason {
        let field = match reason {
            postext_engine::vdt::BlankReason::Forced => "blankForForce",
            postext_engine::vdt::BlankReason::Parity => "blankForParity",
        };
        result[field] = true.into();
    }
    if let Some(id) = p.stable_id() {
        result["id"] = id.into();
    }
    if let Some(sheet) = &p.composed {
        result["composed"] = composed::project(view, p, sheet, glyphs)?;
    }
    Ok(result)
}

fn review(view: &Snapshot) -> Result<Value> {
    let r = view.review()?;
    Ok(json!({"revision":r.revision,
        "contrast":{"enabled":r.contrast.enabled,"unknown":r.contrast.unknown_backgrounds,
            "issues":r.contrast.issues.iter().map(|i|{
                let p=&i.pair;
                let problem=match i.problem {
                    ContrastProblem::LowContrast{failing}=>json!({"kind":"low-contrast","media":match failing{
                        ContrastMedia::Screen=>"screen",ContrastMedia::Print=>"print",ContrastMedia::Both=>"both"}}),
                    ContrastProblem::ReversedText(r)=>json!({"kind":"reversed-text","small":r.small,"light":r.light,
                        "italic":r.italic,"minimumPt":r.minimum_pt,"inks":r.inks})
                };
                json!({"problem":problem,"text":p.text,"page":p.page,"bounds":rect(p.rect),
                    "source":p.source.map(source),"screen":p.screen,"print":p.print,"required":p.required})
            }).collect::<Vec<_>>()},
        "references":r.references.iter().map(|i|json!({"source":source(i.source),"id":i.id,
            "kind":match i.kind{ReferenceProblem::NumberMismatch=>"number-mismatch",ReferenceProblem::TypeMismatch=>"type-mismatch"},"written":i.written,"expected":i.expected})).collect::<Vec<_>>(),
        "readingOrder":r.reading_order.iter().map(|i|match i {
            ReadingOrderIssue::HeadingSkip{source:s,from,to,text}=>json!({"kind":"heading-skip","source":source(*s),"from":from,"to":to,"text":text}),
            ReadingOrderIssue::InterruptedParagraph{source:s,interruption,before,after}=>json!({"kind":"interrupted","source":source(*s),
                "element":match interruption{Interruption::Box=>"box",Interruption::Figure=>"figure",Interruption::Table=>"table",Interruption::MarginNote=>"margin-note"},"before":before,"after":after})
        }).collect::<Vec<_>>()}))
}

pub fn query(view: &Snapshot, op: &str, v: &Value) -> Result<Value> {
    let glyphs = flag(v, "glyphs", false)?;
    match op {
        "summary"=>Ok(summary(view)),
        "diagnostics"=>Ok(diagnostics(view.diagnostics())),
        "review"=>review(view),
        "preflight"=>{
            let r=view.preflight()?;
            Ok(json!({"critical":r.has_critical(),"issues":r.issues.iter().map(|i|i.to_value()).collect::<Vec<_>>(),
                "images":r.images.iter().map(|i|i.to_value()).collect::<Vec<_>>(),"diagnostics":diagnostics(&r.diagnostics)}))
        }
        "page"=>page(view,index(v,"page")?,glyphs),
        "module"=>{
            let page=index(v,"page")?;
            let name=text(v,"name")?;
            let sheet=view.page(page).ok_or(Error::InvalidPosition)?.composed.as_ref();
            Ok(sheet.and_then(|s|s.module(name)).map_or(Value::Null,|m|composed::module(view,page,m)))
        }
        "fragment"=>Ok(fragment(view,view.fragment(location(v)?).ok_or(Error::InvalidPosition)?,glyphs)),
        "opening"=>Ok(opening::placed(view,view.fragment(location(v)?).ok_or(Error::InvalidPosition)?)),
        "equation"=>objects::semantic(view,v),
        "tabs" | "readings"=>{
            let id=line_id(v)?;
            let f=view.fragment(id.location).ok_or(Error::InvalidPosition)?;
            let row=f.lines.get(id.line).ok_or(Error::InvalidPosition)?;
            let project=if op=="tabs" {tabs::project} else {readings::project};
            Ok(project(&row.line,Some((view,f,row)),1.))
        }
        "line"=>{
            let id=line_id(v)?;
            Ok(line(view,view.fragment(id.location),view.line(id).ok_or(Error::InvalidPosition)?,glyphs))
        }
        "spread"=>{
            let spread=view.spread(index(v,"spread")?).ok_or(Error::InvalidPosition)?;
            Ok(json!({"left":spread.left.map(|p|p.index),"right":spread.right.map(|p|p.index)}))
        }
        "block"=>{
            let id=address(v)?;
            let b=view.block(id).ok_or(Error::InvalidPosition)?;
            let t=view.resolved_text(id).unwrap_or(&b.text);
            Ok(json!({"block":block(id),"kind":b.kind.name(),"source":view.source(id).map(source),
                "text":t.value.as_ref(),"attrs":b.attrs,"locations":view.locations(id).iter().map(|l|[l.page,l.fragment]).collect::<Vec<_>>()}))
        }
        "target"=>Ok(view.reference_target(text(v,"key")?).map_or(Value::Null,|t|json!({"block":block(t.block),
            "title":t.title.as_ref(),"number":t.number.as_ref(),"label":t.label.as_ref()}))),
        "fonts"=>Ok(Value::Array(view.fonts().iter().map(|(id,face)| {
            let d=face.descriptor();
            json!({"id":id.index(),"family":d.family.as_ref(),"index":d.index,"weight":d.weight,"italic":d.italic,
                "postscript":face.postscript_name(),"unitsPerEm":face.metrics().units_per_em})
        }).collect())),
        _=>Err(Error::Unsupported(format!("session operation {op}"))),
    }
}
