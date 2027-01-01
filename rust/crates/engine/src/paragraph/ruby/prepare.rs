use super::super::{
    Composer, Line,
    cjk::{self, region},
    ink::{Context, Ink, Piece},
};
use super::labels::{Form, Labels};
use crate::{
    Alignment, Color, Error, FontFace, Inline, ParagraphStyle, Result, Typesetter,
    markup::{Span, Text},
    style::{
        annotations::{READING_FONT, READING_INK, RUBY_ID},
        pixels,
    },
};
use postext_measure::cjk::{
    classes::{CjkRegion, cjk_class_of, is_cjk_grapheme, is_vertical_cell, vertical_cell_ems},
    ruby::{Align, Base, Jis, Overhang, Side},
};
use std::{ops::Range, sync::Arc};
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

pub(super) const CENTRAL: f64 = FontFace::DEFAULT_CENTRAL_BASELINE;

pub(in crate::paragraph) struct Seed {
    pub span: usize,
    pub base: Range<usize>,
    pub source: Range<usize>,
    pub ordinal: usize,
    pub text: Arc<str>,
    pub group: bool,
    pub language: Arc<str>,
    pub side: Side,
    pub jis: Option<Jis>,
    pub size: f64,
    pub reading: f64,
    pub count: usize,
    pub dy: f64,
    pub whole: Option<Arc<Line>>,
    pub cells: Vec<Arc<Line>>,
    pub tone: Option<Arc<Line>>,
    pub dot: Option<Arc<Line>>,
    pub zhuyin: bool,
}

fn full_kana(c: char) -> char {
    const SMALL: &str = "ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶㇰㇱㇲㇳㇴㇵㇶㇷㇸㇹㇺㇻㇼㇽㇾㇿｧｨｩｪｫｬｭｮｯ";
    const LARGE: &str = "あいうえおつやゆよわかけアイウエオツヤユヨワカケクシストヌハヒフヘホムラリルレロｱｲｳｴｵﾔﾕﾖﾂ";
    SMALL.chars().position(|v| v == c).and_then(|i| LARGE.chars().nth(i)).unwrap_or(c)
}

fn asked<'a>(s: &'a Span, value: &'a str) -> &'a str {
    s.attrs.get("pos").or_else(|| s.attrs.get("position")).map_or(value, String::as_str)
}

fn position(s: &Span, value: &str, style: &ParagraphStyle, zhuyin: bool) -> Side {
    match asked(s, value) {
        "under" => Side::Under,
        "over" => Side::Over,
        _ if zhuyin && !style.writing.vertical() => Side::Right,
        _ => Side::Over,
    }
}

fn settings(s: &Span, style: &ParagraphStyle, id: usize, paired: bool) -> Option<Jis> {
    let value = &style.cjk["ruby"];
    let japan = region(style) == CjkRegion::Japan;
    let mode = s.attrs.get("mode").map(|v| v.trim());
    let mono = paired && mode == Some("mono");
    let jukugo = paired && !mono && (japan || mode == Some("jukugo"));
    let align = s.attrs.get("align").map(|s| s.trim()).or_else(|| value["align"].as_str());
    let over = s.attrs.get("overhang").map(String::as_str).or_else(|| value["overhang"].as_str());
    if !japan
        && !mono
        && !jukugo
        && !matches!(align, Some("center" | "start" | "jis"))
        && !matches!(over, Some("none" | "kana" | "any"))
        && value["smallKana"] != "full"
        && !s.attrs.contains_key("smallKana")
    {
        return None;
    }
    Some(Jis {
        word: if jukugo { id as u32 } else { 0 },
        align: match align {
            Some("jis") => Align::Jis,
            Some("start") => Align::Start,
            Some("center") => Align::Center,
            _ if japan => Align::Jis,
            _ => Align::Center,
        },
        overhang: match over {
            Some("none") => Overhang::None,
            Some("any") => Overhang::Any,
            Some("kana") => Overhang::Kana,
            _ if japan => Overhang::Kana,
            _ => Overhang::Quarter,
        },
    })
}

pub(crate) fn annotation_style(style: &ParagraphStyle, kind: &str) -> Result<ParagraphStyle> {
    let cfg = &style.cjk[kind];
    let mut s = style.clone();
    let font = &mut s.text;
    let px = if cfg["fontSize"].is_null() { font.size * 0.5 } else { pixels(&cfg["fontSize"], style.dpi, font.size)? };
    let px = crate::style::extent(px).ok_or_else(|| Error::Configuration(format!("{kind} size out of range")))?;
    font.size = px;
    font.leading = px;
    font.tracking = 0.;
    font.word_spacing = 0.;
    font.color = Color::read(&cfg["color"], Color::read(&style.cjk["annotationColor"], font.color));
    if let Some(name) = cfg["fontFamily"].as_str().filter(|v| !v.is_empty()) {
        font.set_family(name);
        font.weight = 400;
        font.italic = false;
    }
    s.align = Alignment::Start;
    s.first_indent = 0.;
    s.indent = 0.;
    s.inset = 0.;
    s.end_inset = None;
    s.uppercase = false;
    s.small_caps = false;
    s.strike = false;
    s.hyphenate = false;
    s.tighten = None;
    s.fill = None;
    s.tabs = None;
    s.runt.0 = 0.;
    Ok(s)
}

pub(in crate::paragraph) fn prepare(c: &mut Composer, text: &Text, style: &ParagraphStyle) -> Result<Vec<Seed>> {
    if !text.spans.iter().any(|s| matches!(s.role, Inline::Ruby(..))) {
        return Ok(vec![]);
    }
    let mut out: Vec<Seed> = vec![];
    let cfg = &style.cjk["ruby"];
    let mut labels = Labels::take(c, annotation_style(style, "ruby")?);
    let mut previous = (None, None);
    let em = style.text.size;
    let mut lift = None;
    let mut ordinal = 0;
    for (index, s) in text.spans.iter().enumerate() {
        let Inline::Ruby(label, group) = &s.role else { continue };
        if label.trim().is_empty() {
            continue;
        }
        // A pre-resolved reading may use a different face from the one
        // before it. Reuse prepared glyphs only within that face.
        let face = (s.attrs.get(READING_FONT), s.attrs.get(READING_INK));
        if face != previous {
            let mut own = annotation_style(style, "ruby")?;
            if let Some((px, family)) = face.0.and_then(|font| super::super::standalone::marks::reading_face(font)) {
                own.text.size = px;
                own.text.leading = px;
                if let Some(name) = family {
                    own.text.fallback =
                        std::iter::once(own.text.family.clone()).chain(own.text.fallback.iter().cloned()).collect();
                    own.text.set_family(name);
                }
            }
            if let Some(color) = face.1.and_then(|v| Color::from_hex(v)) {
                own.text.color = color;
            }
            labels = Labels::take(c, own);
            previous = face;
            lift = None;
        }
        let size = labels.style.text.size;
        let source = text.original_range(s.range.clone()).ok_or(Error::InvalidPosition)?;
        let paired = !*group;
        let same = paired
            && out.last().is_some_and(|p| {
                !p.group
                    && p.base.end == s.range.start
                    && text.spans[p.span].attrs.get(RUBY_ID) == s.attrs.get(RUBY_ID)
                    && (p.source.end == source.start || text.reading_across(s.range.start))
            });
        if !same {
            ordinal += 1;
        }
        let zhuyin = label.chars().any(|c| matches!(c,'㄀'..='ㄯ'|'ㆠ'..='ㆿ'));
        let side = position(s, cfg["position"].as_str().unwrap_or("auto"), style, zhuyin);
        // Beside its base stand only the symbols of bopomofo. Another
        // reading asked for there goes over it, without the Japanese rules.
        let beside = !style.writing.vertical() && asked(s, cfg["position"].as_str().unwrap_or("auto")) == "right";
        let jis = if zhuyin || beside { None } else { settings(s, style, ordinal, paired) };
        let form = if zhuyin { Form::Zhuyin } else { Form::Normal };
        let rt = if zhuyin { size * 0.6 } else { size };
        let painted = if (cfg["smallKana"] == "full" || s.attrs.contains_key("smallKana")) && jis.is_some() {
            label.chars().map(full_kana).collect::<String>().into()
        } else {
            label.clone()
        };
        let mut tone = None;
        let mut dot = None;
        let mut cells = Vec::new();
        let mut symbols = String::new();
        let mut advance = 0.;
        let mut n = 0;
        for g in painted.graphemes(true) {
            if zhuyin {
                if matches!(g, "ˊ" | "ˇ" | "ˋ" | "ˉ") {
                    if tone.is_none() {
                        tone = Some(labels.mark(c, g, Form::Tone)?);
                    }
                    continue;
                }
                if g == "˙" {
                    if dot.is_none() {
                        dot = Some(labels.mark(c, g, Form::Tone)?);
                    }
                    continue;
                }
                symbols.push_str(g);
            }
            if jis.is_some() || zhuyin {
                let cell = labels.mark(c, g, form)?;
                advance += cell.advance;
                cells.push(cell);
            }
            n += 1;
        }
        let whole = if side == Side::Right || (zhuyin && symbols.is_empty()) {
            None
        } else if cells.len() == 1 {
            Some(cells[0].clone())
        } else {
            Some(labels.mark(c, if zhuyin { &symbols } else { &painted }, form)?)
        };
        let reading = if side == Side::Right {
            0.04 * em + rt + tone.as_ref().map_or(0., |t| t.advance)
        } else if jis.is_some() {
            advance
        } else {
            whole.as_ref().map_or(0., |w| w.advance)
        };
        let mut dy = CENTRAL * (rt - em) + if side == Side::Under { (em + rt) * 0.5 } else { -(em + rt) * 0.5 };
        if side == Side::Over && !zhuyin && label.chars().any(|c| c.script() == Script::Latin) {
            if lift.is_none() {
                let probe = labels.mark(c, "gjpqy", Form::Probe)?;
                let descent =
                    probe.runs.iter().filter_map(|r| r.ink).map(|r| r.bottom() - probe.baseline).reduce(f64::max);
                lift = Some(descent.map_or(0., |d| (d + 0.04 * em - (0.5 - CENTRAL) * rt).max(0.)));
            }
            dy -= lift.unwrap_or(0.);
        }
        out.push(Seed {
            span: index,
            base: s.range.clone(),
            source,
            ordinal,
            text: label.clone(),
            group: *group,
            language: labels.style.text.language.clone(),
            side,
            jis,
            size,
            reading,
            count: n.max(1),
            dy,
            whole,
            cells,
            tone,
            dot,
            zhuyin,
        });
    }
    // A one-cell pairing is mono unless a later cell belongs to the
    // same annotation. Arabic, Chinese and Japanese words may be adjacent.
    for i in 0..out.len() {
        if (i == 0 || out[i - 1].ordinal != out[i].ordinal)
            && out.get(i + 1).is_none_or(|b| b.ordinal != out[i].ordinal)
            && let Some(j) = &mut out[i].jis
        {
            j.word = 0;
        }
    }
    c.labels = Some(labels);
    Ok(out)
}

pub(in crate::paragraph) fn measures(
    worker: &mut Typesetter,
    ink: &mut Ink,
    ctx: &Context<'_>,
    seeds: &[Seed],
) -> Result<Vec<Base>> {
    let input = ctx.input;
    let mut bases = Vec::new();
    if seeds.is_empty() {
        return Ok(bases);
    }
    let first = input.map[0] as usize;
    let end = input.map[input.units.len()] as usize;
    let enclosed = ctx.style.cjk["enclosedAsCjk"] != false;
    let region = cjk::region(ctx.style);
    for seed in &seeds[seeds.partition_point(|s| s.base.end <= first)..] {
        if seed.base.start >= end {
            break;
        }
        let at = input.unit(seed.base.start);
        let stop = input.map.partition_point(|&v| (v as usize) < seed.base.end).min(input.units.len());
        if stop <= at {
            continue;
        }
        let index = input.spans.partition_point(|s| (s.start + s.len) as usize <= at);
        let slot = usize::from(input.spans.get(index).ok_or(Error::InvalidPosition)?.font_slot);
        let mut pos = at;
        let mut edges = [0; 2];
        let mut count = 0;
        let mut width = 0.;
        let mut ends = input.clusters[input.clusters.partition_point(|&e| e as usize <= at)..].iter();
        while pos < stop {
            let next = ends.next().map_or(pos + 1, |&e| e as usize).min(stop);
            if next <= pos {
                return Err(Error::InvalidPosition);
            }
            let cp = char::decode_utf16(input.units[pos..next].iter().copied())
                .next()
                .and_then(|c| c.ok())
                .ok_or(Error::InvalidPosition)? as u32;
            if count == 0 {
                edges[0] = cp;
            }
            edges[1] = cp;
            count += 1;
            if ctx.style.writing.vertical() && is_cjk_grapheme(cp, enclosed) && is_vertical_cell(cp) {
                width += ctx.faces.specs[slot].px * vertical_cell_ems(region, cjk_class_of(cp, enclosed))
                    + ctx.style.text.tracking;
            } else {
                let mut piece = Piece::new(pos..next, slot, 0, false, 0.);
                piece.rotation = 1;
                width += ink.measure(worker, ctx, &piece)?;
            }
            pos = next;
        }
        bases.push(Base {
            start: at as u32,
            width,
            graphemes: count,
            edges,
            reading: seed.reading,
            count: seed.count as u32,
            em: seed.size,
            side: seed.side,
            zhuyin: seed.zhuyin,
            jis: seed.jis,
        });
    }
    Ok(bases)
}
