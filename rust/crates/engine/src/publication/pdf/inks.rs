use super::{
    ColorSpace, Options,
    file::{File, Num, Ref, name, string},
    settings::Target,
};
use crate::{
    Color, Diagnostic, Error, Result, Snapshot,
    color::{
        IccProfile, OutputTransform, PressProfile, PrintPolicy, Separation, printable_ink_name, srgb_profile_bytes,
    },
};
use std::{collections::BTreeMap, fmt::Write};

pub(super) fn luma(color: Color) -> f64 {
    let [r, g, b] = color.channels();
    0.299 * r + 0.587 * g + 0.114 * b
}

pub(super) struct Inks<'a> {
    pub policy: &'a PrintPolicy,
    pub press: Option<OutputTransform>,
    pub intents: String,
    pub spaces: Ref,
    pub states: Ref,
    alpha: BTreeMap<(u8, bool), usize>,
    spots: BTreeMap<String, usize>,
    paper: Color,
    gray: bool,
    negative: bool,
    classic: bool,
    strict: bool,
    flattened: usize,
    /// Opacity of the groups around the mark. A graphics state replaces the
    /// one before it.
    pub opacity: f64,
    /// The ink of the figure at hand, its plate and the tint of its full
    /// strength.
    pub single: Option<(Color, usize, f64)>,
}
impl<'a> Inks<'a> {
    pub fn new(
        file: &mut File,
        view: &'a Snapshot,
        opts: &Options,
        target: Target,
        paper: Color,
        dies: &str,
    ) -> Result<Self> {
        let policy = view.styles().print();
        let press = if target.space == ColorSpace::Cmyk {
            Some(if let Some(p) = &opts.output_profile {
                OutputTransform::new(IccProfile::parse(p.clone())?, policy.options)?
            } else {
                policy.transform(view.document())?
            })
        } else {
            None
        };
        let mut spaces = format!("<<{dies}");
        let mut intents = String::new();
        let mut spots = BTreeMap::new();
        if let Some(t) = &press {
            if target.press.is_some() || target.part > 0 {
                let stream = file.stream("/N 4", t.profile().bytes(), true)?;
                let info = PressProfile::find(&policy.profile);
                let id = string(info.map_or("Custom", |p| p.registry_name));
                let condition = string(info.map_or("Custom printing condition", |p| p.condition));
                let mut objects = vec![];
                if target.press.is_some() {
                    objects.push(file.add(&format!(
                        "<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier {id} /OutputCondition {condition} /Info {condition} /RegistryName (http://www.color.org) /DestOutputProfile {stream} >>"
                    ))?);
                }
                if target.part > 0 {
                    objects.push(file.add(&format!(
                        "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier {id} /Info {condition} /DestOutputProfile {stream} >>"
                    ))?);
                }
                intents = format!(" /OutputIntents {}", super::file::refs(&objects));
            }
            for (_, spot) in policy.spots() {
                let id = spots.len();
                if spots.contains_key(&spot.name) {
                    continue;
                }
                let ink = name(&printable_ink_name(&spot.name));
                let [c, m, y, k] = spot.alternate.map(Num);
                let tint =
                    file.add(&format!("<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [{c} {m} {y} {k}] /N 1 >>"))?;
                write!(spaces, " /S{id} [/Separation {ink} /DeviceCMYK {tint}]")?;
                spots.insert(spot.name.clone(), id);
            }
        } else if target.part > 0 {
            let stream = file.stream("/N 3", srgb_profile_bytes(), true)?;
            let intent=file.add(&format!("<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) /Info (sRGB) /DestOutputProfile {stream} >>"))?;
            intents = format!(" /OutputIntents [{intent}]");
        }
        if view.styles().page.cut_lines.is_some() {
            // /All still addresses every plate. Its preview must work with
            // the selected archive intent, including gray files tagged sRGB.
            let all = file.add(if target.part > 0 && press.is_none() {
                "[ /Separation /All /DeviceRGB << /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 0 0] /N 1 >> ]"
            } else {
                "[ /Separation /All /DeviceCMYK << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 1 1 1] /N 1 >> ]"
            })?;
            write!(spaces, " /Register {all}")?;
        }
        spaces.push_str(" >>");
        Ok(Self {
            policy,
            press,
            intents,
            spaces: file.add(&spaces)?,
            states: file.reserve(),
            alpha: BTreeMap::new(),
            spots,
            paper,
            gray: target.space == ColorSpace::Grayscale,
            negative: target.negative,
            classic: target.classic(),
            strict: target.strict,
            flattened: 0,
            opacity: 1.,
            single: None,
        })
    }
    /// The spot plate that prints this color.
    pub fn plate(&self, color: Color) -> Option<(Color, usize, f64)> {
        match self.policy.authored(color)? {
            Separation::Spot(s) => Some((color, *self.spots.get(&s.name)?, s.tint)),
            Separation::Process(_) => None,
        }
    }
    pub(super) fn space(&self) -> ColorSpace {
        match (&self.press, self.gray) {
            (Some(_), _) => ColorSpace::Cmyk,
            (_, true) => ColorSpace::Grayscale,
            _ => ColorSpace::Rgb,
        }
    }
    /// The amounts of a colour in [Self::space], without a plate of its own.
    pub(super) fn channels(&self, color: Color) -> String {
        if let Some(t) = &self.press {
            let [c, m, y, k] = self.policy.process(color, Some(t)).unwrap_or_default().map(Num);
            format!("{c} {m} {y} {k}")
        } else if self.gray {
            Num(luma(color)).to_string()
        } else {
            let [r, g, b] = color.channels().map(Num);
            format!("{r} {g} {b}")
        }
    }
    fn tinted(&self, color: Color) -> Option<(usize, f64)> {
        let (ink, id, full) = self.single?;
        Some((id, super::super::single::strength(color, ink)? * full))
    }
    pub fn flatten(&mut self, c: Color) -> Result<Color> {
        if self.classic && c.a != 255 {
            if self.strict {
                return Err(Error::Export("transparency in an opaque PDF target".into()));
            }
            self.flattened += 1;
            let a = u32::from(c.a);
            let mix = |front: u8, back: u8| ((u32::from(front) * a + u32::from(back) * (255 - a) + 127) / 255) as u8;
            return Ok(Color::rgb(mix(c.r, self.paper.r), mix(c.g, self.paper.g), mix(c.b, self.paper.b)));
        }
        Ok(c)
    }
    pub fn set(&mut self, out: &mut String, color: Color, stroke: bool, large: bool) -> Result<()> {
        let color = self.flatten(color)?;
        let over = self.overprint(color);
        if color.a != 255 || over {
            let n = self.alpha.len();
            let a = if color.a == 255 { 255 } else { (f64::from(color.a) * self.opacity).round() as u8 };
            let id = self.alpha.entry((a, over)).or_insert(n);
            writeln!(out, "/G{id} gs")?;
        }
        self.paint(out, color, stroke, large)
    }
    pub(super) fn overprint(&self, color: Color) -> bool {
        self.press.is_some()
            && (self.policy.overprints(color) || (self.policy.overprint_black && color.opaque() == Color::BLACK))
    }
    pub(super) fn paint(&self, out: &mut String, color: Color, stroke: bool, large: bool) -> Result<()> {
        if let Some(t) = &self.press {
            let spot = self.tinted(color).or_else(|| self.plate(color).map(|(_, id, tint)| (id, tint)));
            if let Some((id, tint)) = spot {
                let (cs, op) = if stroke { ("CS", "SCN") } else { ("cs", "scn") };
                writeln!(out, "/S{id} {cs} {} {op}", Num(tint))?;
            } else {
                let black = large && color.opaque() == Color::BLACK && self.policy.authored(color).is_none();
                let ink = if black { self.policy.rich_black } else { None };
                let [c, m, y, k] = ink
                    .or_else(|| self.policy.process(color, Some(t)))
                    .unwrap()
                    .map(|n| Num((n * 10000.).round() / 10000.));
                writeln!(out, "{c} {m} {y} {k} {}", if stroke { "K" } else { "k" })?;
            }
        } else if self.gray {
            writeln!(out, "{} {}", luma(color), if stroke { "G" } else { "g" })?;
        } else {
            let [r, g, b] = color.channels();
            writeln!(out, "{r} {g} {b} {}", if stroke { "RG" } else { "rg" })?;
        }
        Ok(())
    }
    pub fn finish(
        &self,
        file: &mut File,
        shadings: &super::shading::Shadings,
        dies: bool,
        log: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        let mut states = String::from("<<");
        if self.negative {
            let invert = file.add("<< /Type /ExtGState /BM /Difference >>")?;
            write!(states, " /Invert {invert}")?;
        }
        if dies {
            write!(states, " {}", super::die::STATE)?;
        }
        for (&(a, over), id) in &self.alpha {
            let mut s = String::from("<< /Type /ExtGState");
            if a != 255 {
                let alpha = Num(f64::from(a) / 255.);
                write!(s, " /ca {alpha} /CA {alpha}")?
            }
            if over {
                s.push_str(" /OP true /op true /OPM 1")
            }
            s.push_str(" >>");
            write!(states, " /G{id} {}", file.add(&s)?)?;
        }
        shadings.write_states(file, &mut states)?;
        states.push_str(" >>");
        file.write(self.states, &states)?;
        if self.flattened > 0 {
            log.push(Diagnostic::warning(
                "pdfaTransparency",
                format!("flattened {} translucent samples over the paper", self.flattened),
            ))
        }
        Ok(())
    }
}
