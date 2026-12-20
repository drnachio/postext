//! Structural modifiers, cancellation and synthetic alignment boxes.
use super::{Error, Node, Result, Writer, zero};
use std::fmt::Write;

fn accent(mark: &str) -> Option<&'static str> {
    Some(match mark {
        "^" | "ˆ" | "̂" => "\u{302}",
        "~" | "˜" | "̃" => "\u{303}",
        "→" | "⃗" => "\u{20d7}",
        "¯" | "ˉ" | "̄" => "\u{304}",
        "˙" | "̇" => "\u{307}",
        "¨" | "̈" => "\u{308}",
        "´" | "ˊ" | "́" => "\u{301}",
        "\x60" | "ˋ" | "̀" => "\u{300}",
        "˘" | "̆" => "\u{306}",
        "ˇ" | "̌" => "\u{30c}",
        "˚" | "̊" => "\u{30a}",
        "←" => "\u{20d6}",
        "↔" => "\u{20e1}",
        _ => return None,
    })
}

pub(super) fn padded(node: &Node) -> bool {
    ["width", "height", "depth"].iter().any(|k| node.attribute(k).is_some_and(zero))
}
impl Writer {
    pub(super) fn under_over(&mut self, n: &Node, display: bool) -> Result<()> {
        let c = n.children();
        if n.name() == "munderover" {
            self.out.push_str("<m:limUpp><m:e><m:limLow>");
            self.slot("e", c.first(), display)?;
            self.slot("lim", c.get(1), false)?;
            self.out.push_str("</m:limLow></m:e>");
            self.slot("lim", c.get(2), false)?;
            self.out.push_str("</m:limUpp>");
            return Ok(());
        }
        let top = n.name() == "mover";
        let (pos, other) = if top { ("top", "bot") } else { ("bot", "top") };
        let mark = c.get(1).map(super::rows::unwrap).filter(|m| m.name() == "mo").map_or("", Node::text);
        let tag = if matches!(mark, "―" | "‾" | "_" | "̲" | "─") {
            self.out.push_str("<m:bar><m:barPr>");
            self.value("pos", pos)?;
            self.out.push_str("</m:barPr>");
            "bar"
        } else if let Some(ch) = accent(mark).filter(|_| top) {
            self.out.push_str("<m:acc><m:accPr>");
            self.value("chr", ch)?;
            self.out.push_str("</m:accPr>");
            "acc"
        } else if matches!(mark, "⏞" | "⏟" | "⎴" | "⎵" | "⏜" | "⏝" | "←" | "→" | "↔") {
            self.out.push_str("<m:groupChr><m:groupChrPr>");
            self.value("chr", mark)?;
            self.value("pos", pos)?;
            self.value("vertJc", other)?;
            self.out.push_str("</m:groupChrPr>");
            "groupChr"
        } else {
            let tag = if top { "limUpp" } else { "limLow" };
            write!(self.out, "<m:{tag}>")?;
            self.slot("e", c.first(), display)?;
            self.slot("lim", c.get(1), false)?;
            write!(self.out, "</m:{tag}>")?;
            return Ok(());
        };
        self.slot("e", c.first(), display)?;
        write!(self.out, "</m:{tag}>")?;
        Ok(())
    }

    pub(super) fn enclose(&mut self, n: &Node, display: bool) -> Result<()> {
        let notation = n.attribute("notation").unwrap_or("longdiv");
        let mut edges = [false; 4];
        let mut strikes = [false; 4];
        for key in notation.split_ascii_whitespace() {
            match key {
                "box" | "roundedbox" => edges.fill(true),
                "top" => edges[0] = true,
                "bottom" => edges[1] = true,
                "left" => edges[2] = true,
                "right" => edges[3] = true,
                "horizontalstrike" => strikes[0] = true,
                "verticalstrike" => strikes[1] = true,
                "updiagonalstrike" | "updiagonalarrow" | "northeastarrow" => strikes[2] = true,
                "downdiagonalstrike" => strikes[3] = true,
                _ => return Err(Error::Unsupported(format!("Office Math enclosure {key}"))),
            }
        }
        self.out.push_str("<m:borderBox>");
        if edges.contains(&false) || strikes.contains(&true) {
            self.out.push_str("<m:borderBoxPr>");
            for (edge, key) in edges.into_iter().zip(["hideTop", "hideBot", "hideLeft", "hideRight"]) {
                if !edge {
                    self.value(key, "1")?
                }
            }
            for (strike, key) in strikes.into_iter().zip(["strikeH", "strikeV", "strikeBLTR", "strikeTLBR"]) {
                if strike {
                    self.value(key, "1")?
                }
            }
            self.out.push_str("</m:borderBoxPr>");
        }
        self.out.push_str("<m:e>");
        self.row(n.children(), display)?;
        self.out.push_str("</m:e></m:borderBox>");
        Ok(())
    }

    pub(super) fn phantom(&mut self, n: &Node, display: bool) -> Result<()> {
        let mut content = n.children();
        let hidden = n.name() == "mphantom"
            || if let [inner] = content
                && inner.name() == "mphantom"
            {
                content = inner.children();
                true
            } else {
                false
            };
        self.out.push_str("<m:phant><m:phantPr>");
        if hidden {
            self.value("show", "0")?
        }
        for (attr, key) in [("width", "zeroWid"), ("height", "zeroAsc"), ("depth", "zeroDesc")] {
            if n.attribute(attr).is_some_and(zero) {
                self.value(key, "1")?
            }
        }
        self.out.push_str("</m:phantPr><m:e>");
        self.row(content, display)?;
        self.out.push_str("</m:e></m:phant>");
        Ok(())
    }
}
