//! Small, opt-in projections. A compose response never traverses the VDT.
mod composed;
pub(crate) mod design;
mod findings;
#[cfg(feature = "publication")]
pub(crate) use findings::diagnostics;
mod lettering;
mod objects;
pub(crate) mod opening;
mod readings;
mod surface;
use surface::{path, shapes, surface};
mod tabs;
use super::commands::{flag, index, text};
use objects::{image, object};
use postext_engine::{
    BlockId, Color, Error, Fragment, LineId, Location, Offset, PlacedLine, Point, Rect, Result, Snapshot, SourceRange,
    Transform, WritingMode,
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
        "diagnostics":view.diagnostic_count(),"statistics":{
        "parsedChapters":s.parsed_chapters,"parsedBlocks":s.parsed_blocks,"measured":s.measured,
        "reusedParagraphs":s.reused_paragraphs,"passes":s.passes,"composedPages":s.composed_pages,
        "reusedPages":s.reused_pages,"converged":s.converged}})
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
        LineRole::CalloutTitle => "calloutTitle",
        LineRole::CalloutLabel => "calloutLabel",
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
    findings::word_fields(&mut value, l);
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
        lettering::detail(&mut value, view, owner.map(|f| (f, placed.role)), None, l, origin, scale);
    }
    value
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
    if let Some(frame) = f.callout.as_ref() {
        let start = f.lines.len();
        let field = |role| view.callout_source(f, role).map(source);
        let direct = |role| frame.origin(role).is_some_and(|o| o.direct);
        let box_fill = |(r, c)| json!({"bounds":rect(r),"color":color(c)});
        let label = frame.label.as_ref().map(|tab| {
            json!({
                "line":start+frame.header.len(),"placed":line(view,Some(f),&tab.line,glyphs),
                "bounds":rect(tab.bounds),"background":color(tab.background),
                "surface":tab.paint.as_ref().map(surface),
                "source":field(LineRole::CalloutLabel),"direct":direct(LineRole::CalloutLabel),
                "rule":tab.rule.map(box_fill)
            })
        });
        item["callout"] = json!({
            "style":frame.style.as_ref(),"backing":rect(frame.backing),"body":rect(frame.body),
            "background":color(frame.paint.fill),
            "border":frame.paint.line().map(|(c,w)|(color(c),w)),
            "radius":frame.paint.radius,
            "shapes":shapes(&frame.paint.shapes),
            "stripe":frame.stripe.as_ref().map(|(r,p)|(rect(*r),color(p.fill))),
            "stripeShapes":frame.stripe.as_ref().map(|(_,p)|shapes(&p.shapes)),
            "title":frame.title.value.as_ref(),
            "header":frame.header.iter().map(|l|{
                // Keep the original display-only header projection for
                // protocol 1. The line request resolves the typed owner.
                let mut header=line(view,None,l,glyphs);
                header["role"]=json!("generated");
                header
            }).collect::<Vec<_>>(),
            "children":[frame.children.start,frame.children.end],
            "titleField":{"firstLine":start,"lineCount":frame.header.len(),
                          "source":field(LineRole::CalloutTitle),"direct":direct(LineRole::CalloutTitle)},
            "label":label
        });
        if !frame.groups.is_empty() {
            item["callout"]["groups"] = Value::Array(
                frame
                    .groups
                    .iter()
                    .map(|g| {
                        json!({
                            "block":block(g.block),"source":view.column_source(g).map(source),
                            "parallel":g.parallel,"continued":g.continued,"narrow":g.narrow,
                            "columns":g.columns.iter().map(|c|json!({
                                "bounds":rect(c.bounds),"children":[c.children.start,c.children.end]
                            })).collect::<Vec<_>>(),
                            "rules":g.rules.iter().copied().map(box_fill).collect::<Vec<_>>()
                        })
                    })
                    .collect(),
            );
        }
    }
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
            GeneratedKind::Index(_) => ("index", None),
            GeneratedKind::Glossary(id) => ("glossary", Some(id.as_ref())),
            GeneratedKind::Definition(id) => ("definition", Some(id.as_ref())),
            GeneratedKind::Statement => ("statement", None),
            _ => ("other", None),
        };
        item["generated"] = json!({"ordinal":g.ordinal,"kind":kind,"key":key,"before":g.before});
    }
    if let Some(entry) = f.contents_entry() {
        let destination = view.contents_destination(f).and_then(|loc| {
            let placed = view.fragment(loc)?;
            Some(json!({"page":loc.page,"fragment":loc.fragment,"block":block(placed.block)}))
        });
        // A row of a longer book has only its page there.
        let target = entry.book.is_none().then(|| block(entry.target));
        item["contents"] = json!({
            "target":target,"source":view.source(entry.target).map(source),
            "destination":destination,"level":entry.level,"numbered":entry.numbered,
            "title":&*entry.title,"number":&*entry.number,"subtitle":entry.subtitle.as_deref(),
            "label":entry.label.as_deref(),"leader":entry.leader.as_deref(),
        });
        if let Some(row) = &entry.book {
            item["contents"]["bookPage"] = json!(row.page);
        }
    }
    match &f.role {
        Role::Heading(n) | Role::ListItem(n) => item["level"] = json!(n),
        Role::Note(key) => item["note"] = json!(key.as_ref()),
        _ => (),
    }
    item
}

fn column(c: &postext_engine::vdt::Column) -> Value {
    let mut slot = json!({"index":c.index,"band":c.band,"spanning":c.spanning,
        "bounds":rect(c.bounds),"flow":rect(c.flow_bounds),"used":c.used,"fragments":c.fragments.as_ref()});
    if c.reserved_for_floats {
        slot["reservedForFloats"] = true.into();
    }
    slot
}

fn page(view: &Snapshot, n: usize, glyphs: bool, designs: bool) -> Result<Value> {
    let p = view.page(n).ok_or(Error::InvalidPosition)?;
    let mut result = json!({"revision":view.revision(),"index":p.index,"number":p.number,"label":p.label.as_ref(),
        "numberFormat":p.number_format.as_ref(),"explicitPageLabel":p.has_explicit_label(),
        "numberingRestart":view.page_number_restarts().binary_search(&n).is_ok(),
        "bounds":rect(p.bounds),"trim":rect(p.trim),"bleed":rect(p.bleed),
        "cropMarks":p.crop_marks().map(|m|json!([point(m.from),point(m.to)])).collect::<Vec<_>>(),
        "content":rect(p.content),"background":color(p.background),
        "columns":p.columns.iter().map(column).collect::<Vec<_>>(),
        "fragments":p.fragments.iter().map(|f|fragment(view,f,glyphs)).collect::<Vec<_>>(),
        "notes":p.note_areas.iter().map(|a|json!({"bounds":rect(a.bounds),"column":a.column,
            "fragments":[a.fragments.start,a.fragments.end]})).collect::<Vec<_>>(),
        "decorations":p.decorations.iter().map(|d| match d {
            Decoration::Fill(b,c)=>json!({"kind":"fill","bounds":rect(*b),"color":color(*c)}),
            Decoration::Text(l)=>json!({"kind":"text","line":line(view,None,l,glyphs)}),
            Decoration::Image(i)=>image(i),_=>Value::Null,
        }).collect::<Vec<_>>() });
    if designs {
        result["design"] = design::project(view, p, glyphs)?;
    }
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
        "diagnostics"=>Ok(findings::composition(view)),
        "columnNotices"=>Ok(findings::columns(view)),
        "sliceNotices"=>findings::slices(view),
        "overlapNotices"=>Ok(findings::overlaps(view)),
        "furnitureNotices"=>Ok(findings::furniture(view)),
        "contentNotices"=>Ok(findings::content(view)),
        "mediaNotices"=>Ok(findings::media(view)),
        "markupNotices"=>Ok(findings::markup(view)),
        "lineNotices"=>Ok(findings::lines(view)),
        "nameNotices"=>Ok(findings::names(view)),
        "writtenNotices"=>Ok(findings::written(view)),
        "contentsNotices"=>Ok(findings::contents(view)),
        "settingNotices"=>Ok(findings::settings(view)),
        "review"=>review(view),
        "diagnostic"=>Ok(findings::indexed(view,index(v,"index")?)),
        "scores"=>Ok(super::scores::requests(view)),
        "preflight"=>findings::preflight(view,flag(v,"includeContent",false)?),
        "printChecks"=>findings::print_checks(view,v),
        "page"=>page(view,index(v,"page")?,glyphs,flag(v,"designs",false)?),
        "pageDesign"=>design::project(view,view.page(index(v,"page")?).ok_or(Error::InvalidPosition)?,glyphs),
        "contentInConfig"=>Ok(design::findings(view.content_in_config())),
        "module"=>{
            let page=index(v,"page")?;
            let name=text(v,"name")?;
            let sheet=view.page(page).ok_or(Error::InvalidPosition)?.composed.as_ref();
            Ok(sheet.and_then(|s|s.module(name)).map_or(Value::Null,|m|composed::module(view,page,m)))
        }
        "fragment"=>Ok(fragment(view,view.fragment(location(v)?).ok_or(Error::InvalidPosition)?,glyphs)),
        "opening"=>Ok(opening::placed(view,view.fragment(location(v)?).ok_or(Error::InvalidPosition)?)),
        "video"=>{
            let fragment=view.fragment(location(v)?).ok_or(Error::InvalidPosition)?;
            let Some(postext_engine::vdt::Object::Image(img))=fragment.object.as_deref()else{return Ok(Value::Null)};
            Ok(img.video.as_ref().map_or(Value::Null,|video|video.exchange()))
        }
        "equation"=>objects::semantic(view,v),
        "tabs" | "readings"=>{
            let id=line_id(v)?;
            let f=view.fragment(id.location).ok_or(Error::InvalidPosition)?;
            let row=f.positioned_line(id.line).ok_or(Error::InvalidPosition)?;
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
        "target"=>{
            let key=text(v,"key")?;
            let placement=flag(v,"placement",false)?;
            let Some(t)=view.reference_target(key) else {return Ok(Value::Null)};
            let mut item=json!({"block":block(t.block),"title":t.title.as_ref(),
                "number":t.number.as_ref(),"label":t.label.as_ref()});
            if placement {
                let at=view.reference_location(key);
                item["location"]=json!(at.map(|p|[p.page,p.fragment]));
                item["pageLabel"]=json!(at.and_then(|p|view.page(p.page)).map(|p|p.label.as_ref()));
            }
            Ok(item)
        }
        "fonts"=>Ok(Value::Array(view.fonts().iter().chain(view.fonts().instances()).map(|(id,face)| {
            let d=face.descriptor();
            let axes:serde_json::Map<_,_>=d.axes.iter().map(|(tag,v)|(String::from_utf8_lossy(tag).into_owned(),json!(v))).collect();
            json!({"axes":axes,"id":id.index(),"family":d.family.as_ref(),"index":d.index,"weight":d.weight,"italic":d.italic,
                "postscript":face.postscript_name(),"unitsPerEm":face.metrics().units_per_em})
        }).collect())),
        _=>Err(Error::Unsupported(format!("session operation {op}"))),
    }
}
