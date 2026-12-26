//! Positions select a single chapter and a scalar boundary in either
//! native UTF-8 bytes or the UTF-16 code units used by JavaScript.
use crate::commands::{bad, flag, index, integer, number, text, utf8, view};
use crate::inspect::{address, block, line_id, line_role, mode, offset, point, rect, source, summary};
use postext_engine::{
    Affinity, Caret, Edit, Error, FrameText, HeldTree, Motion, Navigation, Point, Position, Reflow, Result, Selection,
    Session, Snapshot, Target, WordStop,
};
use serde_json::{Value, json};

fn position(view: &Snapshot, v: &Value) -> Result<Position> {
    let chapter = index(v, "chapter")?;
    let input = &view.document().chapter(chapter).ok_or(Error::InvalidPosition)?.source;
    let offset = match (v.get("utf8"), v.get("utf16")) {
        (Some(_), None) => input.at_byte(index(v, "utf8")?)?,
        (None, Some(_)) => input.at_utf16(index(v, "utf16")?)?,
        (Some(_), Some(_)) => {
            let p = input.at_byte(index(v, "utf8")?)?;
            if p.utf16 != index(v, "utf16")? {
                return Err(Error::InvalidPosition);
            }
            p
        }
        _ => return Err(bad("position")),
    };
    Ok(Position::new(chapter, offset.utf8))
}
fn caret(c: Caret) -> Value {
    json!({"revision":c.revision,"block":block(c.block),"page":c.line.location.page,
        "fragment":c.line.location.fragment,"line":c.line.line,"offset":offset(c.offset),
        "affinity":if c.affinity==Affinity::Upstream{"upstream"}else{"downstream"},
        "start":point(c.start),"end":point(c.end),"writing":mode(c.writing),"rtl":c.rtl})
}
fn motion(name: &str) -> Result<Motion> {
    Ok(match name {
        "left" => Motion::Left,
        "right" => Motion::Right,
        "up" => Motion::Up,
        "down" => Motion::Down,
        "next" => Motion::Next,
        "previous" => Motion::Previous,
        "wordStart" => Motion::NextWord(WordStop::Start),
        "wordEnd" => Motion::NextWord(WordStop::End),
        "previousWordStart" => Motion::PreviousWord(WordStop::Start),
        "previousWordEnd" => Motion::PreviousWord(WordStop::End),
        "lineStart" => Motion::LineStart,
        "lineEnd" => Motion::LineEnd,
        "lineAfter" => Motion::LineAfter,
        "lineBefore" => Motion::LineBefore,
        "blockStart" => Motion::BlockStart,
        "blockEnd" => Motion::BlockEnd,
        "textStart" => Motion::TextStart,
        "textEnd" => Motion::TextEnd,
        _ => return Err(bad("motion")),
    })
}
pub fn query(view: &Snapshot, op: &str, v: &Value) -> Result<Value> {
    match op {
        "offset" => Ok(offset(view.offset(position(view, v)?)?)),
        "caret" | "move" => {
            let p = position(view, v)?;
            let side = match v.get("affinity") {
                None => Affinity::Downstream,
                Some(s) if s == "upstream" => Affinity::Upstream,
                Some(s) if s == "downstream" => Affinity::Downstream,
                _ => return Err(bad("affinity")),
            };
            let Some(from) = view.caret(p, side) else { return Ok(Value::Null) };
            if op == "caret" {
                return Ok(caret(from));
            }
            let goal = if v["goal"].is_null() { None } else { Some(number(v, "goal")?) };
            let next = view.move_caret(Navigation { caret: from, goal }, motion(text(v, "motion")?)?)?;
            Ok(json!({"caret":caret(next.caret),"goal":next.goal}))
        }
        "carets" => {
            Ok(Value::Array(view.carets(line_id(v)?).ok_or(Error::InvalidPosition)?.into_iter().map(caret).collect()))
        }
        "frameTextAt" => {
            let page = index(v, "page")?;
            let frame = text(v, "name")?;
            let p = Point::new(number(v, "x")?, number(v, "y")?);
            let sheet = view.page(page).ok_or(Error::InvalidPosition)?.composed.as_ref();
            let Some(f) = sheet.and_then(|s| s.frame(frame)) else { return Ok(Value::Null) };
            let Some(field) = f.panel_hit(p) else { return Ok(Value::Null) };
            let line = match field {
                FrameText::Label => 0,
                FrameText::Title(i) => i,
            };
            Ok(json!({
                "field":field.attribute(),"line":line,
                "bounds":rect(f.panel_bounds(field).ok_or(Error::InvalidPosition)?),
                "source":view.frame_attribute(page,frame,field.attribute()).map(source)
            }))
        }
        "nearest" | "hit" | "caretAt" => {
            let page = index(v, "page")?;
            view.page(page).ok_or(Error::InvalidPosition)?;
            let p = Point::new(number(v, "x")?, number(v, "y")?);
            if op == "caretAt" {
                return Ok(view.caret_at(page, p).map_or(Value::Null, caret));
            }
            if op == "nearest" {
                return Ok(view.nearest_caret(page, p).map_or(Value::Null, caret));
            }
            let Some(h) = view.hit_test(page, p) else { return Ok(Value::Null) };
            let target = match h.target {
                Target::Text(c) => json!({"kind":"text","caret":caret(c)}),
                Target::Cell(row, column) => json!({"kind":"cell","row":row,"column":column}),
                Target::Image => json!({"kind":"image"}),
                Target::Auxiliary(role) => json!({"kind":"auxiliary","role":line_role(role)}),
                _ => json!({"kind":"fragment"}),
            };
            let mut result = json!({"page":page,"fragment":h.location.fragment,"block":block(h.block),
                "source":source(h.source),"bounds":rect(h.bounds),"target":target});
            if page != h.location.page {
                result["ownerPage"] = h.location.page.into();
            }
            Ok(result)
        }
        "annotation" | "select" => {
            let selections = if op == "annotation" {
                vec![view.annotation_range(address(v)?, index(v, "annotation")?).ok_or(Error::InvalidPosition)?.into()]
            } else {
                let spans = v["selections"].as_array().ok_or_else(|| bad("selections"))?;
                if spans.len() > 4096 {
                    return Err(Error::Limit("selections"));
                }
                spans
                    .iter()
                    .map(|s| Ok(Selection::new(position(view, &s["anchor"])?, position(view, &s["focus"])?)))
                    .collect::<Result<Vec<_>>>()?
            };
            let highlights = if v.get("fromPage").is_some() || v.get("toPage").is_some() {
                let pages = integer(v, "fromPage", 0)?..integer(v, "toPage", view.page_count())?;
                if pages.start > pages.end || pages.end > view.page_count() {
                    return Err(Error::InvalidPosition);
                }
                view.visible_highlights(&selections, pages)?
            } else {
                view.highlights(&selections)?
            };
            Ok(Value::Array(
                highlights
                    .iter()
                    .map(|h| {
                        let mut result = json!({"selection":h.selection,"page":h.page,"fragment":h.location.fragment,
                "line":h.line,"block":block(h.block),"source":source(h.source),"bounds":rect(h.bounds),"rtl":h.rtl});
                        if h.page != h.location.page {
                            result["ownerPage"] = h.location.page.into();
                        }
                        result
                    })
                    .collect(),
            ))
        }
        _ => Err(bad("interaction")),
    }
}

pub fn edit(
    session: &mut Session,
    v: &Value,
    bytes: &[u8],
    preview: bool,
    held: Option<&mut HeldTree>,
) -> Result<Value> {
    let old = view(session)?;
    if v["revision"].as_u64() != Some(old.revision()) {
        return Err(Error::StaleRevision);
    }
    let chapter = index(v, "chapter")?;
    let span = index(v, "start")?..index(v, "end")?;
    let content = utf8(bytes)?;
    let edit = match text(v, "unit")? {
        "utf8" => Edit::new(old, chapter, span, content),
        "utf16" => Edit::utf16(old, chapter, span, content)?,
        _ => return Err(bad("unit")),
    };
    if preview {
        let glyphs = flag(v, "glyphs", false)?;
        let prediction = if glyphs {
            session.preview_with_text(edit)?.map(|(p, text)| (p, Some(text)))
        } else {
            session.preview(edit)?.map(|p| (p, None))
        };
        let Some((p, text)) = prediction else { return Ok(Value::Null) };
        let detail = if let Some(t) = text.as_ref() { Some((view(session)?, t)) } else { None };
        use crate::inspect::opening;
        let mut item = json!({"revision":p.revision,"block":block(p.block),
            "preservesFlow":p.preserves_flow,"depth":p.paragraph.depth,
            "lines":p.paragraph.lines.iter().map(|l|opening::preview_line(l,detail)).collect::<Vec<_>>()});
        if let Some(o) = &p.paragraph.opening {
            item["opening"] = opening::preview(o, detail);
        }
        return Ok(item);
    }
    let change = session.edit(edit)?;
    if let Some(held) = held {
        held.edited(&change);
    }
    let mut reply = summary(&change.snapshot);
    reply["before"] = source(change.before);
    reply["after"] = source(change.after);
    reply["reflow"] = json!(match change.reflow {
        Reflow::Unchanged => "unchanged",
        Reflow::Paragraph => "paragraph",
        Reflow::Region => "region",
        _ => "publication",
    });
    reply["removedPages"] = json!([change.removed_pages.start, change.removed_pages.end]);
    reply["damage"] = Value::Array(
        change
            .damage
            .iter()
            .map(|d| {
                json!({"page":d.page,
        "bounds":rect(d.bounds),"block":d.block.map(block)})
            })
            .collect(),
    );
    Ok(reply)
}
