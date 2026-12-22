//! CJK punctuation box geometry, adjacent-mark compression, line-edge trimming,
//! push-in shrinking, and hanging punctuation (clreq §6.1.3/§6.2.2/§6.3.2 & JLReq §3.1/§3.8).

use super::classes::{CjkClass, CjkRegion};

/// Punctuation width style matching `CjkPunctuationWidth`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkPunctWidth {
    Fullwidth = 0,
    Halfwidth = 1,
    Kaiming = 2,
    LineEndHalf = 3,
}

impl CjkPunctWidth {
    #[inline]
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Halfwidth,
            2 => Self::Kaiming,
            3 => Self::LineEndHalf,
            _ => Self::Fullwidth,
        }
    }
}

/// Hanging punctuation mode matching `CjkHangingPunctuation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkHanging {
    None = 0,
    Allow = 1,
    Force = 2,
}

impl CjkHanging {
    #[inline]
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Allow,
            2 => Self::Force,
            _ => Self::None,
        }
    }
}

/// Paragraph-start opening bracket pattern (`cjk.paragraphStartBracket`, JLReq §3.1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkParaStartBracket {
    None = 0,
    Indent = 1,
    Half = 2,
    Flush = 3,
}

impl CjkParaStartBracket {
    #[inline]
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Indent,
            2 => Self::Half,
            3 => Self::Flush,
            _ => Self::None,
        }
    }
}

/// Resolved CJK composition settings matching `CjkComposition`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CjkCompositionCfg {
    pub region: CjkRegion,
    pub punctuation_width: CjkPunctWidth,
    pub compress_adjacent: bool,
    pub trim_line_start: bool,
    pub hanging: CjkHanging,
    pub latin_spacing_is_px: bool,
    pub latin_spacing_val: f64,
    pub vertical: bool,
    pub space_after_question: bool,
    pub para_start_bracket: CjkParaStartBracket,
    pub keep_all: bool,
    pub title_min_chars: usize,
    pub enclosed_as_cjk: bool,
    pub latin_spacing_edge_western: bool,
    pub grid_full_lines: bool,
}

impl CjkCompositionCfg {
    #[inline]
    pub fn is_plain(&self) -> bool {
        self.punctuation_width == CjkPunctWidth::Fullwidth
            && !self.compress_adjacent
            && !self.trim_line_start
            && self.hanging == CjkHanging::None
            && self.latin_spacing_val == 0.0
            && !self.space_after_question
            && self.para_start_bracket == CjkParaStartBracket::None
    }

    #[inline]
    pub fn is_jlreq(&self) -> bool {
        self.region == CjkRegion::Japan && self.punctuation_width == CjkPunctWidth::Fullwidth
    }

    #[inline]
    pub fn latin_spacing_px(&self, em: f64) -> f64 {
        if self.latin_spacing_is_px { self.latin_spacing_val } else { self.latin_spacing_val * em }
    }
}

/// Side of a mark's adjustable blank along the line (`PunctuationSide`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PunctSide {
    #[default]
    None = 0,
    Start = 1,
    End = 2,
    Both = 3,
}

#[inline]
fn is_qe_box(cp: u16) -> bool {
    matches!(
        cp,
        0xFF1F | 0xFF01 | 0x003F | 0x0021 | 0x203C | 0x2047 | 0x2048 | 0x2049 | 0xFE56 | 0xFE57 | 0xFE16 | 0xFE15
    )
}

#[inline]
fn is_cs_box(cp: u16) -> bool {
    matches!(cp, 0xFF1A | 0xFF1B | 0xFE55 | 0xFE54 | 0xFE13 | 0xFE14)
}

/// Exact match to `punctuationSide` in `cjkPunctuation/box.ts`.
#[inline]
pub fn punctuation_side(cp: u16, cls: CjkClass, region: CjkRegion, vertical: bool) -> PunctSide {
    match cls {
        CjkClass::Opening => PunctSide::Start,
        CjkClass::Closing => PunctSide::End,
        CjkClass::Interpunct => PunctSide::Both,
        CjkClass::Pause | CjkClass::Stop => {
            if vertical && (is_qe_box(cp) || is_cs_box(cp)) {
                return PunctSide::None;
            }
            if region == CjkRegion::Mainland {
                return PunctSide::End;
            }
            if is_qe_box(cp) {
                return PunctSide::None;
            }
            if region == CjkRegion::Japan && !is_cs_box(cp) {
                return PunctSide::End;
            }
            PunctSide::Both
        }
        _ => PunctSide::None,
    }
}

/// Inline punctuation box stored inside `CjkUnit` (no heap allocation).
#[derive(Clone, Copy, Debug, Default)]
pub struct PunctBox {
    pub valid: bool,
    pub cls: CjkClass,
    pub side: PunctSide,
    pub em: f64,
    pub blank: f64,
    pub cut_start: f64,
    pub cut_end: f64,
    pub pair_start: f64,
    pub pair_end: f64,
    pub carry: f64,
}

impl PunctBox {
    #[inline]
    pub fn create(cp: u16, cls: CjkClass, advance: f64, em: f64, c: &CjkCompositionCfg) -> Self {
        let side = punctuation_side(cp, cls, c.region, c.vertical);
        if side == PunctSide::None || em <= 0.0 || advance < em * 0.75 {
            return Self::default();
        }
        let mut b = Self {
            valid: true,
            cls,
            side,
            em,
            blank: (advance - em / 2.0).max(0.0),
            cut_start: 0.0,
            cut_end: 0.0,
            pair_start: 0.0,
            pair_end: 0.0,
            carry: 0.0,
        };
        let style = c.punctuation_width;
        if style == CjkPunctWidth::Halfwidth
            || (style == CjkPunctWidth::Kaiming && !b.is_stop())
            || (cls == CjkClass::Interpunct && c.region == CjkRegion::Mainland)
        {
            b.give_up(b.blank);
        }
        b
    }

    #[inline]
    pub fn is_stop(&self) -> bool {
        self.cls == CjkClass::Stop
    }

    #[inline]
    pub fn cut(&self) -> f64 {
        self.cut_start + self.cut_end
    }

    #[inline]
    pub fn blank_start(&self) -> f64 {
        match self.side {
            PunctSide::Start => self.blank - self.cut_start,
            PunctSide::Both => self.blank / 2.0 - self.cut_start,
            _ => 0.0,
        }
    }

    #[inline]
    pub fn blank_end(&self) -> f64 {
        match self.side {
            PunctSide::End => self.blank - self.cut_end,
            PunctSide::Both => self.blank / 2.0 - self.cut_end,
            _ => 0.0,
        }
    }

    #[inline]
    pub fn give_up(&mut self, amount: f64) -> f64 {
        if amount <= 0.0 {
            return 0.0;
        }
        match self.side {
            PunctSide::Start => {
                let take = amount.min(self.blank_start());
                self.cut_start += take;
                take
            }
            PunctSide::End => {
                let take = amount.min(self.blank_end());
                self.cut_end += take;
                take
            }
            PunctSide::Both => {
                let each = (amount / 2.0).min(self.blank_start()).min(self.blank_end());
                self.cut_start += each;
                self.cut_end += each;
                each * 2.0
            }
            PunctSide::None => 0.0,
        }
    }

    #[inline]
    pub fn line_start_trim(&self, c: &CjkCompositionCfg) -> f64 {
        if !self.valid || !c.trim_line_start || self.cls != CjkClass::Opening {
            return 0.0;
        }
        self.blank_start().max(0.0)
    }

    #[inline]
    pub fn line_end_trim(&self, c: &CjkCompositionCfg) -> f64 {
        if !self.valid || self.side == PunctSide::Start {
            return 0.0;
        }
        let rest = if self.side == PunctSide::Both {
            self.blank_start().max(0.0) + self.blank_end().max(0.0)
        } else {
            self.blank_end().max(0.0)
        };
        if c.punctuation_width == CjkPunctWidth::LineEndHalf {
            return rest;
        }
        if c.punctuation_width == CjkPunctWidth::Kaiming && (self.is_stop() || self.cls == CjkClass::Closing) {
            return rest;
        }
        if c.trim_line_start && self.cls == CjkClass::Closing && !c.is_jlreq() {
            return rest;
        }
        0.0
    }

    #[inline]
    pub fn apply_line_trim(&mut self, start: f64, end: f64) {
        if start > 0.0 {
            self.cut_start += start;
        }
        if end <= 0.0 {
            return;
        }
        if self.side == PunctSide::Both {
            let s = end.min(self.blank_start().max(0.0));
            self.cut_start += s;
            self.cut_end += end - s;
        } else {
            self.cut_end += end;
        }
    }

    #[inline]
    pub fn apply_line_edges(&mut self, c: &CjkCompositionCfg, start: bool, end: bool) -> f64 {
        if !self.valid {
            return 0.0;
        }
        let before = self.cut();
        if start {
            if self.pair_start != 0.0 {
                self.cut_start -= self.pair_start;
                self.pair_start = 0.0;
            }
            if self.carry != 0.0 {
                self.cut_end += self.carry;
                self.carry = 0.0;
            }
            let st = self.line_start_trim(c);
            self.apply_line_trim(st, 0.0);
        }
        if end {
            if self.pair_end != 0.0 {
                self.cut_end -= self.pair_end;
                self.pair_end = 0.0;
            }
            let et = self.line_end_trim(c);
            self.apply_line_trim(0.0, et);
        }
        self.cut() - before
    }

    #[inline]
    pub fn line_edge_cut(&self, c: &CjkCompositionCfg, start: bool, end: bool) -> f64 {
        if !self.valid {
            return 0.0;
        }
        if !(start && (self.pair_start != 0.0 || self.carry != 0.0)) && !(end && self.pair_end != 0.0) {
            return (if start { self.line_start_trim(c) } else { 0.0 })
                + (if end { self.line_end_trim(c) } else { 0.0 });
        }
        let mut copy = *self;
        copy.apply_line_edges(c, start, end)
    }

    #[inline]
    pub fn shrink_cap(&self, c: &CjkCompositionCfg, at_end: bool) -> f64 {
        if !self.valid {
            return 0.0;
        }
        let rest = (self.blank - self.cut()).max(0.0);
        if c.is_jlreq() {
            if at_end {
                return self.blank_end().max(0.0);
            }
            return if self.cls == CjkClass::Stop { 0.0 } else { rest };
        }
        match c.punctuation_width {
            CjkPunctWidth::Kaiming => {
                if self.is_stop() || self.carry != 0.0 {
                    rest
                } else {
                    0.0
                }
            }
            CjkPunctWidth::LineEndHalf => rest,
            _ => 0.0,
        }
    }

    #[inline]
    pub fn shrink(&mut self, amount: f64, at_end: bool) -> f64 {
        if at_end {
            let take = amount.min(self.blank_end().max(0.0));
            if take <= 0.0 {
                return 0.0;
            }
            self.cut_end += take;
            return take;
        }
        self.give_up(amount)
    }

    #[inline]
    pub fn shrink_step(&self) -> u8 {
        if self.carry != 0.0 {
            return 6;
        }
        match self.cls {
            CjkClass::Interpunct => 2,
            CjkClass::Opening | CjkClass::Closing => 3,
            CjkClass::Pause => 4,
            _ => 6,
        }
    }

    #[inline]
    pub fn jlreq_shrink_step(&self, at_end: bool) -> u8 {
        if at_end {
            if self.side == PunctSide::Both { 3 } else { 2 }
        } else if self.side == PunctSide::Both {
            4
        } else {
            5
        }
    }
}

#[inline]
pub fn is_mark_class(cls: CjkClass) -> bool {
    matches!(cls, CjkClass::Opening | CjkClass::Closing | CjkClass::Pause | CjkClass::Stop | CjkClass::Interpunct)
}

/// Exact match to `compressPair` in `cjkPunctuation/lineEdges.ts`.
pub fn compress_pair(a: &mut PunctBox, b: &mut PunctBox, jlreq: bool) {
    if !a.valid || !b.valid || !is_mark_class(a.cls) || !is_mark_class(b.cls) {
        return;
    }
    let max_em = a.em.max(b.em);
    let mut limit = max_em / 2.0;
    let mut ok = false;
    if (b.cls == CjkClass::Closing
        && (a.cls == CjkClass::Closing
            || ((a.cls == CjkClass::Pause || a.cls == CjkClass::Stop) && a.side == PunctSide::End)))
        || (a.cls == CjkClass::Closing && (b.cls == CjkClass::Pause || b.cls == CjkClass::Stop))
        || (b.cls == CjkClass::Opening && a.cls != CjkClass::Interpunct)
    {
        ok = true;
    } else if (a.cls == CjkClass::Closing && b.cls == CjkClass::Interpunct)
        || (a.cls == CjkClass::Interpunct && b.cls == CjkClass::Opening)
    {
        ok = true;
        if !jlreq {
            limit = max_em / 4.0;
        }
    }
    if !ok {
        return;
    }
    let over = (a.blank - a.cut()) + (b.blank - b.cut()) - max_em / 2.0;
    let mut want = limit.min(over);
    if want <= 1e-9 {
        return;
    }
    let take_end = |box_: &mut PunctBox, n: f64| -> f64 {
        let t = n.min(box_.blank_end().max(0.0));
        box_.cut_end += t;
        if t > 0.0 {
            box_.pair_end += t;
        }
        t
    };
    let take_start = |box_: &mut PunctBox, n: f64| -> f64 {
        let t = n.min(box_.blank_start().max(0.0));
        box_.cut_start += t;
        if t > 0.0 {
            box_.pair_start += t;
        }
        t
    };
    if a.side == PunctSide::End || a.side == PunctSide::Start {
        want -= take_end(a, want);
        let _ = take_start(b, want);
    } else {
        want -= take_start(b, want);
        let _ = take_end(a, want);
    }
}

/// Exact match to `carryStopBlank` in `cjkPunctuation/lineEdges.ts`.
pub fn carry_stop_blank(a: &mut PunctBox, b: &mut PunctBox) {
    if !a.valid || !b.valid || b.cls != CjkClass::Closing || b.side != PunctSide::End || a.side != PunctSide::End {
        return;
    }
    if !a.is_stop() && a.carry == 0.0 {
        return;
    }
    let moved = a.blank_end().max(0.0).min(b.cut_end);
    if moved <= 1e-9 {
        return;
    }
    a.cut_end += moved;
    a.pair_end += moved;
    if a.carry != 0.0 {
        a.carry = (a.carry - moved).max(0.0);
    }
    b.cut_end -= moved;
    b.carry += moved;
}

/// Exact match to `mayHang` in `cjkPunctuation.ts`.
#[inline]
pub fn may_hang(cp: u16, cls: CjkClass, c: &CjkCompositionCfg) -> bool {
    if c.hanging == CjkHanging::None {
        return false;
    }
    if cls != CjkClass::Pause && cls != CjkClass::Stop {
        return false;
    }
    if c.hanging == CjkHanging::Allow && c.region != CjkRegion::Mainland && c.region != CjkRegion::Japan && !c.vertical
    {
        return false;
    }
    matches!(cp, 0x3001 | 0xFF0C | 0x3002 | 0xFF0E | 0xFF64 | 0xFF61) || c.region == CjkRegion::Mainland
}
