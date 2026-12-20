use super::super::{
    fonts,
    input::{Line, Run},
    markup::{Attr, N},
    style::round,
};
use super::{Piece, Writer, push};
use postext_measure::cjk::classes::{
    CjkRegion, cjk_class_of, is_upright_mark_pair_u16, is_vertical_cell, vertical_cell_ems,
};
use std::fmt::Write;
use unicode_segmentation::UnicodeSegmentation;

const TCY: &str = r#" Tatechuyoko="true""#;
fn track(piece: &mut Piece, pt: f64) {
    if piece.props.size > 0. {
        piece.props.tracking = round((piece.props.tracking + pt / piece.props.size * 1000.) * 10.) / 10.
    }
}
pub(super) fn room(pieces: &mut Vec<Piece>, pt: f64) -> bool {
    let Some(last) = pieces.last_mut() else { return false };
    if last.object.is_some() || !last.extra.is_empty() {
        return false;
    }
    let Some(c) = last.text.pop() else { return false };
    if last.text.is_empty() {
        last.text.push(c);
        track(last, pt);
    } else {
        let mut tail = Piece {
            text: c.to_string(),
            props: last.props.clone(),
            named: last.named.clone(),
            target: last.target.clone(),
            ..Default::default()
        };
        track(&mut tail, pt);
        pieces.push(tail);
    }
    true
}

fn mark_cells(s: &str, region: CjkRegion, digits: usize) -> Vec<(usize, usize)> {
    let mut groups = Vec::new();
    if digits == 0 && region != CjkRegion::Japan {
        return groups;
    }
    let chars = s.char_indices().collect::<Vec<_>>();
    let utf16 = if region == CjkRegion::Japan { s.encode_utf16().collect() } else { Vec::new() };
    let c = |i: usize| chars.get(i).map_or('\0', |&(_, c)| c);
    let at = |i: usize| chars.get(i).map_or(s.len(), |&(pos, _)| pos);
    let mut i = 0;
    let mut units = 0;
    while i < chars.len() {
        let mut end = i + 1;
        if c(i).is_ascii_digit() {
            while c(end).is_ascii_digit() {
                end += 1
            }
            let left = c(i.wrapping_sub(1));
            let right = c(end);
            let stop = |g: char| matches!(g, ',' | '.' | ':' | '/' | '-' | '–');
            let grouped =
                (stop(left) && c(i.wrapping_sub(2)).is_ascii_digit()) || (stop(right) && c(end + 1).is_ascii_digit());
            let latin = |g: char| g.is_alphabetic() && !is_vertical_cell(g as u32);
            let neighbour = |g: char| {
                !g.is_whitespace()
                    && !matches!(
                        g,
                        '\u{ad}' | '\u{200b}'
                            ..='\u{200d}' | '\u{2060}' | '\u{feff}' | '–' | '—' | '‘' | '’' | '“' | '”'
                    )
            };
            if end - i <= digits && !left.is_ascii_alphabetic() && !right.is_ascii_alphabetic() && !grouped {
                let before = chars[..i].iter().rev().map(|&(_, g)| g).find(|&g| neighbour(g));
                let after = chars[end..].iter().map(|&(_, g)| g).find(|&g| neighbour(g));
                if !before.is_some_and(latin) || !after.is_some_and(latin) {
                    groups.push((at(i), at(end)))
                }
            }
        } else if is_upright_mark_pair_u16(&utf16, units, region) {
            end += 1;
            groups.push((at(i), at(end)))
        }
        units += chars[i..end].iter().map(|(_, x)| x.len_utf16()).sum::<usize>();
        i = end;
    }
    groups
}

impl Writer<'_> {
    pub(super) fn vertical(&mut self, out: &mut Vec<Piece>, line: &Line, run: &Run, mut p: Piece, keep: bool) {
        if run.kunten.is_some() {
            self.warn(
                "text.vertical.kunten",
                format!(
                    "Kanbun marks (kaeriten, okurigana) are left out: \"{}\"",
                    line.text.chars().take(40).collect::<String>()
                ),
            );
        }
        if p.text != run.text {
            push(out, p);
            return;
        }
        let cjk = &self.config["cjk"];
        let region = match cjk["region"].as_str() {
            Some("japan") => CjkRegion::Japan,
            Some("taiwan") => CjkRegion::Taiwan,
            Some("hongKong") => CjkRegion::HongKong,
            _ => CjkRegion::Mainland,
        };
        let digits = cjk["uprightDigits"].as_u64().unwrap_or(2).min(255) as usize;
        if let Some(r) = run.ruby.as_deref() {
            let kind =
                if r.group || p.text.graphemes(true).nth(1).is_some() { "GroupRuby" } else { "PerCharacterRuby" };
            let pos = if r.position == "under" { "BelowLeft" } else { "AboveRight" };
            write!(
                p.extra,
                r#" RubyFlag="1" RubyString="{}" RubyType="{kind}" RubyPosition="{pos}" RubyFontSize="{}""#,
                Attr(&r.text),
                N(fonts::parse(&r.font_string).3 * self.k)
            )
            .expect("String writer");
        }
        if run.warichu.is_some() {
            p.extra.push_str(r#" Warichu="true" WarichuLines="2""#);
            push(out, p);
            return;
        }
        if run.tcy {
            p.extra.push_str(TCY);
            push(out, p);
            return;
        }
        let cell = |g: &str| g.chars().next().is_some_and(|c| is_vertical_cell(c as u32));
        if run.orientation.as_deref() == Some("sideways") {
            if p.text.graphemes(true).any(cell) {
                self.warn("text.vertical.sideways",format!("Characters turned sideways in vertical text (:sideways) are written with a character rotation; check them: \"{}\"",p.text.chars().take(40).collect::<String>()));
                p.extra.push_str(r#" CharacterRotation="-90""#);
            }
            push(out, p);
            return;
        }
        if run.orientation.as_deref() == Some("upright") {
            if run.ruby.is_some() {
                push(out, p);
                return;
            }
            for g in p.text.graphemes(true) {
                push(
                    out,
                    Piece {
                        text: g.into(),
                        extra: if cell(g) { String::new() } else { TCY.into() },
                        props: p.props.clone(),
                        target: p.target.clone(),
                        named: p.named.clone(),
                        object: None,
                    },
                )
            }
            return;
        }
        let groups = mark_cells(&p.text, region, digits);
        if run.ruby.is_some() {
            if groups.as_slice() == [(0, p.text.len())] {
                p.extra.push_str(TCY)
            }
            push(out, p);
            return;
        }
        if !groups.is_empty() {
            let mut start = 0;
            let mut emit = |s: &str, tcy: bool| {
                if !s.is_empty() {
                    push(
                        out,
                        Piece {
                            text: s.into(),
                            extra: if tcy { TCY.into() } else { String::new() },
                            props: p.props.clone(),
                            target: p.target.clone(),
                            named: p.named.clone(),
                            object: None,
                        },
                    )
                }
            };
            for (a, b) in groups {
                emit(&p.text[start..a], false);
                emit(&p.text[a..b], true);
                start = b
            }
            emit(&p.text[start..], false);
            return;
        }
        if keep && p.text.graphemes(true).all(cell) {
            let mut cells = 0;
            let mut ems = 0.;
            for g in p.text.graphemes(true) {
                if let Some(c) = g.chars().next() {
                    cells += 1;
                    ems += vertical_cell_ems(region, cjk_class_of(c as u32, true));
                }
            }
            let size = fonts::parse(&run.font_string).3;
            let delta = run.width - (ems * size + run.tracking * cells as f64);
            if cells > 0 && delta.abs() > 0.02 * size {
                if delta < 0. && cells == 1 && p.text.starts_with(|c| "（「『【〔〈《［｛〖〘〚“‘〝".contains(c))
                {
                    if !room(out, delta * self.k) {
                        p.extra.push_str(r#" OTFProportionalMetrics="true""#)
                    }
                } else {
                    track(&mut p, delta * self.k / cells as f64)
                }
            }
        }
        push(out, p)
    }
}
