use super::{N, ScormVersion, Unit, Xml, selection::Entry};
use crate::Result;
use std::{borrow::Cow, fmt::Write};
use unicode_segmentation::UnicodeSegmentation;

const M12: &str = r#"xmlns="http://www.imsproject.org/xsd/imscp_rootv1p1p2"
 xmlns:adlcp="http://www.adlnet.org/xsd/adlcp_rootv1p2"
 xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
 xsi:schemaLocation="http://www.imsproject.org/xsd/imscp_rootv1p1p2 imscp_rootv1p1p2.xsd http://www.imsglobal.org/xsd/imsmd_rootv1p2p1 imsmd_rootv1p2p1.xsd http://www.adlnet.org/xsd/adlcp_rootv1p2 adlcp_rootv1p2.xsd""#;
const M04: &str = r#"xmlns="http://www.imsglobal.org/xsd/imscp_v1p1"
 xmlns:adlcp="http://www.adlnet.org/xsd/adlcp_v1p3"
 xmlns:adlseq="http://www.adlnet.org/xsd/adlseq_v1p3"
 xmlns:adlnav="http://www.adlnet.org/xsd/adlnav_v1p3"
 xmlns:imsss="http://www.imsglobal.org/xsd/imsss"
 xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
 xsi:schemaLocation="http://www.imsglobal.org/xsd/imscp_v1p1 imscp_v1p1.xsd http://www.adlnet.org/xsd/adlcp_v1p3 adlcp_v1p3.xsd http://www.adlnet.org/xsd/adlseq_v1p3 adlseq_v1p3.xsd http://www.adlnet.org/xsd/adlnav_v1p3 adlnav_v1p3.xsd http://www.imsglobal.org/xsd/imsss imsss_v1p0.xsd""#;

pub(super) struct Sco {
    pub title: String,
    pub points: usize,
    pub launch: String,
    pub paths: Vec<String>,
}
impl Sco {
    pub(super) fn new(unit: &Unit) -> Self {
        Self { title: unit.title.clone(), points: 0, launch: format!("sco-{}.html", unit.number + 1), paths: vec![] }
    }
}
pub(super) struct Manifest<'a> {
    pub version: ScormVersion,
    pub title: &'a str,
    pub identifier: &'a str,
    pub units: &'a [Sco],
    pub shared: &'a [String],
    pub passing: Option<f64>,
}
fn fraction(v: f64) -> N {
    N((v * 10_000.).round() / 10_000.)
}
impl Manifest<'_> {
    // The 1.2 schema counts Unicode characters before XML escaping.
    // Keep an entire grapheme on either side of the cut and reserve one
    // character for the ellipsis. SCOs still carry their original titles.
    fn label<'a>(&self, title: &'a str) -> Cow<'a, str> {
        if self.version != ScormVersion::V12 || title.chars().nth(200).is_none() {
            return Cow::Borrowed(title);
        }
        let mut used = 0;
        for (start, cluster) in title.grapheme_indices(true) {
            used += cluster.chars().count();
            if used >= 200 {
                return Cow::Owned(format!("{}…", &title[..start]));
            }
        }
        Cow::Borrowed(title)
    }

    fn items(&self, out: &mut String, entries: &[Entry], counter: &mut usize, max: usize) -> Result<()> {
        for entry in entries {
            *counter += 1;
            let n = *counter;
            match entry {
                Entry::Branch(title, sub) => {
                    writeln!(out, r#"<item identifier="item-{n}"><title>{}</title>"#, Xml(&self.label(title)))?;
                    self.items(out, sub, counter, max)?;
                }
                Entry::Lesson(k) => {
                    let sco = &self.units[*k];
                    let v2004 = self.version == ScormVersion::V2004;
                    write!(
                        out,
                        r#"<item identifier="item-{n}" identifierref="res-{}"{}><title>{}</title>"#,
                        k + 1,
                        if v2004 { "" } else { r#" isvisible="true""# },
                        Xml(&self.label(&sco.title))
                    )?;
                    let passing = self.passing.filter(|_| sco.points > 0);
                    if v2004 {
                        let weight = if max == 0 { 1. } else { sco.points as f64 / max as f64 };
                        write!(
                            out,
                            r#"<imsss:sequencing><imsss:rollupRules objectiveMeasureWeight="{}"/>"#,
                            fraction(weight)
                        )?;
                        if let Some(pass) = passing {
                            write!(
                                out,
                                r#"<imsss:objectives><imsss:primaryObjective objectiveID="item-{n}-score" satisfiedByMeasure="true"><imsss:minNormalizedMeasure>{}</imsss:minNormalizedMeasure></imsss:primaryObjective></imsss:objectives>"#,
                                fraction(pass)
                            )?;
                        }
                        out.push_str("</imsss:sequencing>")
                    } else if let Some(pass) = passing {
                        write!(out, "<adlcp:masteryscore>{}</adlcp:masteryscore>", (pass * 100.).round() as u32)?;
                    }
                }
            }
            out.push_str("</item>\n")
        }
        Ok(())
    }
    pub fn write(&self, entries: &[Entry]) -> Result<String> {
        let id: String = self
            .identifier
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') { c } else { '-' })
            .collect();
        let v2004 = self.version == ScormVersion::V2004;
        let (namespaces, spec, kind) =
            if v2004 { (M04, "2004 4th Edition", "adlcp:scormType") } else { (M12, "1.2", "adlcp:scormtype") };
        let mut out = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<manifest identifier="postext-{id}" version="1.0" {namespaces}>
<metadata><schema>ADL SCORM</schema><schemaversion>{spec}</schemaversion></metadata>
<organizations default="org"><organization identifier="org"><title>{}</title>
"#,
            Xml(&self.label(self.title))
        );
        let max = self.units.iter().map(|u| u.points).max().unwrap_or_default();
        self.items(&mut out, entries, &mut 0, max)?;
        if v2004 {
            out.push_str(r#"<imsss:sequencing><imsss:controlMode choice="true" flow="true"/></imsss:sequencing>"#)
        }
        out.push_str("</organization></organizations>\n<resources>\n");
        for (i, sco) in self.units.iter().enumerate() {
            writeln!(
                out,
                r#"<resource identifier="res-{}" type="webcontent" {kind}="sco" href="{}">"#,
                i + 1,
                Xml(&sco.launch)
            )?;
            for name in std::iter::once(&sco.launch).chain(&sco.paths) {
                writeln!(out, r#"<file href="{}"/>"#, Xml(name))?;
            }
            out.push_str("<dependency identifierref=\"shared\"/></resource>\n")
        }
        writeln!(out, r#"<resource identifier="shared" type="webcontent" {kind}="asset">"#)?;
        for name in self.shared {
            writeln!(out, r#"<file href="{}"/>"#, Xml(name))?;
        }
        out.push_str("</resource></resources></manifest>\n");
        Ok(out)
    }
}
