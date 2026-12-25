//! What `pdfGeneration` asks of a PDF that no file can meet, and what the
//! writer keeps.
use super::{Review, SettingNotice, items, string};
use serde_json::Value;

/// The part and the level of a PDF/A target.
fn archive(id: &str) -> Option<(u8, &str)> {
    let known = "1b 1a 2b 2u 2a 3b 3u 3a 4 4f";
    let name = id.strip_prefix("pdfa-").filter(|name| super::words(known).any(|word| word == *name))?;
    Some((name.as_bytes()[0] - b'0', &name[1..]))
}

impl Review {
    pub(super) fn conformance(&mut self, settings: &Value) {
        let pdf = &settings["pdfGeneration"];
        let mut tell = |problem: &str, setting: &str, value: String, used: &str| {
            let path = format!("pdfGeneration.{setting}");
            let mut notice = SettingNotice::new("pdfConformanceConflict", path, value, used);
            notice.suggestion = Some(problem.to_owned());
            self.0.push(notice);
        };
        let list = &pdf["conformance"];
        let asks = |name: &str| items(list).any(|(_, id)| id == name);
        let mut kept = None;
        for (_, id) in items(list).filter(|(_, id)| *id != "pdfua-1" && *id != "pdfua-2") {
            let target = id.as_str().and_then(|id| Some((id, archive(id)?)));
            match target {
                None => tell("unknown", "conformance", string(id), ""),
                Some(_) if kept.is_some() => tell("twoPdfA", "conformance", string(id), ""),
                found => kept = found,
            }
        }
        let (first, second) = (asks("pdfua-1"), asks("pdfua-2"));
        let press = settings["print"]["standard"].as_str().is_some_and(|name| !name.is_empty() && name != "none");
        if first && second {
            tell("twoPdfUa", "conformance", "pdfua-1".into(), "pdfua-2");
        }
        let part = kept.map_or(0, |(_, (part, _))| part);
        let name = kept.map_or("", |(id, _)| id);
        if part == 4 && first && !second {
            tell("pdfA4WithUa1", "conformance", name.into(), "pdfua-1");
        } else if part == 4 && press {
            tell("pdfA4WithPdfX", "conformance", name.into(), "print.standard");
        }
        let earlier = (1..4).contains(&part);
        if second && earlier {
            tell("pdfUa2WithEarlierPdfA", "conformance", "pdfua-2".into(), "pdfua-1");
        } else if second && press {
            tell("pdfUa2WithPdfX", "conformance", "pdfua-2".into(), "pdfua-1");
        }
        let level = kept.map_or("", |(_, (_, level))| level);
        if pdf["accessible"] == false && (first || second || level == "a") {
            let value = match (first, second) {
                (_, true) => "pdfua-2",
                (true, _) => "pdfua-1",
                _ => name,
            };
            tell("untagged", "accessible", value.into(), "accessible");
        }
        let files: Vec<_> = items(&pdf["archive"]["attach"]).map(|(_, file)| string(file)).collect();
        if !files.is_empty() && kept.is_some() && part != 3 && level != "f" {
            tell("attachNotAllowed", "archive.attach", files.join(", "), "");
        }
        if let Some(mode @ ("associated" | "structure")) = pdf["formulaMathML"].as_str() {
            if !second || earlier || press {
                tell("mathmlWithoutUa2", "formulaMathML", mode.into(), "none");
            } else if mode == "associated" && name == "pdfa-4" {
                tell("mathmlFileWithPdfA4", "formulaMathML", mode.into(), "structure");
            }
        }
    }
}
