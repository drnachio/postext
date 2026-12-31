use super::{
    ColorSpace, Options,
    file::{File, Num, Ref, name, string},
    settings::Target,
};
use crate::{
    Color, Diagnostic, Error, Result, Snapshot,
    color::{
        IccProfile, OutputTransform, Plates, PressProfile, PrintPolicy, Separation, Spot, printable_ink_name,
        srgb_profile_bytes,
    },
};
use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write,
};

pub(super) fn luma(color: Color) -> f64 {
    let [r, g, b] = color.channels();
    0.299 * r + 0.587 * g + 0.114 * b
}

/// What the operators of one colour say.
#[derive(Clone, Debug, PartialEq)]
enum Tone {
    /// Ink of the four process plates.
    Process([f64; 4]),
    /// A tint of one spot plate, by its place in the resources.
    Spot(usize, f64),
    /// Tints of some plates of a job, by the place of their set.
    Plates(usize, Vec<f64>),
}

/// The rich black of a job, or solid black alone.
fn solid(tone: &Tone) -> bool {
    matches!(tone, Tone::Process([c, m, y, k]) if c.max(*m).max(*y) < 1e-4 && (k - 1.).abs() < 1e-4)
}

fn register(file: &mut File, spaces: &mut String, spots: &mut BTreeMap<String, usize>, spot: &Spot) -> Result<()> {
    let id = spots.len();
    if spots.contains_key(&spot.name) {
        return Ok(());
    }
    let ink = name(&printable_ink_name(&spot.name));
    let [c, m, y, k] = spot.alternate.map(Num);
    let tint = file.add(&format!("<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [{c} {m} {y} {k}] /N 1 >>"))?;
    write!(spaces, " /S{id} [/Separation {ink} /DeviceCMYK {tint}]")?;
    spots.insert(spot.name.clone(), id);
    Ok(())
}

pub(super) struct Inks<'a> {
    pub policy: &'a PrintPolicy,
    pub press: Option<OutputTransform>,
    pub intents: String,
    pub spaces: Ref,
    pub states: Ref,
    /// Entries of the resources, written at the end.
    named: String,
    /// The plates that the colours of a job on a few plates have asked for,
    /// and their colour spaces once something needed them.
    sets: Vec<(Vec<usize>, Option<Ref>)>,
    tones: HashMap<Color, Tone>,
    // Temporary paint identities in the current vector figure only.
    drawing: HashMap<Color, Separation>,
    /// The page or drawing at hand has painted a white or a varnish, and
    /// then something that cuts its shape out of them.
    layered: bool,
    cut: bool,
    /// Only whites and varnishes are painted, over everything else.
    pub replay: bool,
    dropped: BTreeMap<String, usize>,
    /// Opacity, overprint, and whether both are said when they are plain.
    alpha: BTreeMap<(u8, bool, bool), usize>,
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
    /// The one spot ink of the figure at hand.
    pub single: Option<Color>,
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
            // A job on a few plates names its own when a colour needs them.
            for (_, spot) in policy.spots().filter(|_| policy.plates.inks.is_empty()) {
                register(file, &mut spaces, &mut spots, spot)?;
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
        Ok(Self {
            policy,
            press,
            intents,
            spaces: file.reserve(),
            states: file.reserve(),
            named: spaces,
            sets: vec![],
            tones: HashMap::new(),
            drawing: HashMap::new(),
            layered: false,
            cut: false,
            replay: false,
            dropped: BTreeMap::new(),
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
    #[cfg(feature = "raster")]
    pub(super) fn figure_paints(&mut self, file: &mut File, paints: Vec<(Color, Separation)>) -> Result<()> {
        for (key, paint) in paints {
            if let Separation::Spot(spot) = &paint
                && self.job().is_none()
            {
                register(file, &mut self.named, &mut self.spots, spot)?;
            }
            self.drawing.insert(key, paint);
        }
        Ok(())
    }
    #[cfg(feature = "raster")]
    pub(super) fn clear_figure(&mut self) {
        self.single = None;
        self.drawing.clear();
    }
    fn separation(&self, color: Color) -> Option<&Separation> {
        self.drawing.get(&color.opaque()).or_else(|| self.policy.authored(color))
    }
    fn spot(&self, color: Color) -> Option<&Spot> {
        match self.separation(color)? {
            Separation::Spot(s) => Some(s),
            Separation::Process(_) => None,
        }
    }
    /// The color, when a spot ink prints it.
    #[cfg(feature = "raster")]
    pub fn plate(&self, color: Color) -> Option<Color> {
        self.spot(color).map(|_| color.opaque())
    }
    /// The plates of a job that does not print in all four inks.
    pub fn job(&self) -> Option<&'a Plates> {
        let plates = &self.policy.plates;
        (self.press.is_some() && !plates.inks.is_empty()).then_some(plates)
    }
    /// A white lies under the colours and a varnish over them.
    fn layer(&self, color: Color) -> bool {
        self.press.is_some() && self.spot(color).is_some_and(|s| matches!(s.finish, Some(("white" | "varnish", _))))
    }
    /// Whether this colour leaves no mark: a varnish on a screen, a white or
    /// a varnish that the job does not print, and in the drawing of those
    /// two, everything else.
    pub fn hides(&mut self, color: Color) -> bool {
        if self.replay && !self.layer(color) {
            return true;
        }
        let Some(spot) = self.spot(color) else { return false };
        match spot.finish {
            Some(("varnish", _)) if self.press.is_none() => true,
            Some(("white" | "varnish", _)) if self.job().is_some_and(|j| j.index(&spot.name).is_none()) => {
                *self.dropped.entry(spot.name.clone()).or_default() += 1;
                true
            }
            _ => false,
        }
    }
    /// Start a page or a drawing. The state of the one around it comes back
    /// through [Self::resume].
    pub fn sheet(&mut self) -> (bool, bool) {
        (std::mem::take(&mut self.layered), std::mem::take(&mut self.cut))
    }
    #[cfg(feature = "raster")]
    pub fn resume(&mut self, (layered, cut): (bool, bool)) {
        (self.layered, self.cut) = (layered, cut);
    }
    /// Whether a white or a varnish has to be painted again.
    pub fn is_cut(&self) -> bool {
        self.cut && !self.replay
    }
    /// A picture, a drawing or a gradient. None of them overprints.
    pub fn knock(&mut self) {
        self.cut |= self.layered;
    }
    fn set_of(&mut self, plates: Vec<usize>) -> usize {
        self.sets.iter().position(|s| s.0 == plates).unwrap_or_else(|| {
            self.sets.push((plates, None));
            self.sets.len() - 1
        })
    }
    /// The colour space of some plates of the job: the Separation of one,
    /// the DeviceN of several. Its samples are the corners of the cube of
    /// tints, and a reader mixes what lies between them.
    fn set_space(&mut self, file: &mut File, set: usize) -> Result<Ref> {
        if let Some(id) = self.sets[set].1 {
            return Ok(id);
        }
        let job = &self.policy.plates;
        let ids = &self.sets[set].0;
        let label = |i: &usize| {
            let p = &job.inks[*i];
            name(&if p.process.is_some() { p.name.clone() } else { printable_ink_name(&p.name) })
        };
        let id = if let [one] = ids[..] {
            let [c, m, y, k] = job.alternate(&[(one, 1.)]).map(Num);
            file.add(&format!(
                "[/Separation {} /DeviceCMYK << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [{c} {m} {y} {k}] /N 1 >>]",
                label(&one)
            ))?
        } else {
            let mut samples = Vec::with_capacity(8 << ids.len());
            for corner in 0..1usize << ids.len() {
                let tints = ids.iter().enumerate().map(|(i, &p)| (p, (corner >> i & 1) as f64)).collect::<Vec<_>>();
                for v in job.alternate(&tints) {
                    samples.extend(((v * 65535.).round() as u16).to_be_bytes());
                }
            }
            let function = file.stream(
                &format!(
                    "/FunctionType 0 /Domain [{}] /Range [0 1 0 1 0 1 0 1] /Size [{}] /BitsPerSample 16",
                    "0 1 ".repeat(ids.len()),
                    "2 ".repeat(ids.len())
                ),
                &samples,
                true,
            )?;
            let names = ids.iter().map(label).collect::<Vec<_>>().join(" ");
            file.add(&format!("[/DeviceN [{names}] /DeviceCMYK {function}]"))?
        };
        self.sets[set].1 = Some(id);
        Ok(id)
    }
    /// The space of the pictures of a job, and the ink of each of its plates
    /// for every tone, from paper to the darkest shadow.
    #[cfg(feature = "raster")]
    pub fn picture_plates(&mut self, file: &mut File) -> Result<Option<(Ref, Vec<[u8; 256]>)>> {
        let Some(job) = self.job() else { return Ok(None) };
        let curves = (0..job.images.len()).map(|i| job.tone_curve(i)).collect();
        let set = self.set_of(job.images.clone());
        Ok(Some((self.set_space(file, set)?, curves)))
    }
    fn process(&self, color: Color, press: &OutputTransform) -> [f64; 4] {
        match self.drawing.get(&color.opaque()) {
            Some(Separation::Spot(s)) => s.process(),
            Some(Separation::Process(c)) => *c,
            None => self.policy.process(color, Some(press)).unwrap_or_default(),
        }
    }
    /// The tone of `strength` of a colour, from paper to the colour itself.
    fn tone(&mut self, color: Color, strength: f64) -> Result<Tone> {
        let color = color.opaque();
        let cache = strength == 1. && !self.drawing.contains_key(&color);
        if cache && let Some(tone) = self.tones.get(&color) {
            return Ok(tone.clone());
        }
        let press = self.press.as_ref().expect("press colours");
        let round = |v: f64| (v * strength * 10000.).round() / 10000.;
        let tone = if self.job().is_some() {
            let mix = self.policy.mix_paint(color, press, self.separation(color))?;
            let tints = mix.tints.iter().map(|&(i, t)| (i, round(t))).collect::<Vec<_>>();
            let job = &self.policy.plates;
            if tints.iter().all(|t| job.inks[t.0].process.is_some()) {
                Tone::Process(job.alternate(&tints))
            } else {
                let (plates, tints) = tints.into_iter().unzip();
                Tone::Plates(self.set_of(plates), tints)
            }
        } else if let Some((&id, spot)) = self.spot(color).and_then(|s| Some((self.spots.get(&s.name)?, s))) {
            Tone::Spot(id, round(spot.tint))
        } else {
            Tone::Process(self.process(color, press).map(round))
        };
        if cache {
            self.tones.insert(color, tone.clone());
        }
        Ok(tone)
    }
    /// The ink of a colour of the figure at hand, and how much of it.
    fn tinted(&self, color: Color) -> Option<(Color, f64)> {
        let ink = self.single?;
        Some((ink, super::super::single::strength(color, ink)?))
    }
    pub(super) fn space(&self) -> ColorSpace {
        match (&self.press, self.gray) {
            (Some(_), _) => ColorSpace::Cmyk,
            (_, true) => ColorSpace::Grayscale,
            _ => ColorSpace::Rgb,
        }
    }
    /// A colour space that holds all of these colours, and their amounts in
    /// it. Without a job, a spot ink is mixed from the process ones.
    pub(super) fn ramp(&mut self, file: &mut File, colors: &[Color]) -> Result<(String, Vec<String>)> {
        let list = |v: &[f64]| v.iter().map(|&n| Num(n).to_string()).collect::<Vec<_>>().join(" ");
        if self.job().is_some() {
            let press = self.press.as_ref().expect("press of a job");
            let mixes = colors
                .iter()
                .map(|&c| self.policy.mix_paint(c, press, self.separation(c)))
                .collect::<Result<Vec<_>>>()?;
            let mut plates = mixes.iter().flat_map(|m| m.tints.iter().map(|t| t.0)).collect::<Vec<_>>();
            plates.sort_unstable();
            plates.dedup();
            if !plates.is_empty() {
                let amounts = mixes.iter().map(|m| {
                    let tint = |p: &usize| m.tints.iter().find(|t| t.0 == *p).map_or(0., |t| t.1);
                    list(&plates.iter().map(tint).collect::<Vec<_>>())
                });
                let amounts = amounts.collect();
                let set = self.set_of(plates);
                return Ok((self.set_space(file, set)?.to_string(), amounts));
            }
        }
        let amounts = colors.iter().map(|&c| {
            if let Some(t) = &self.press {
                list(&self.process(c, t))
            } else if self.gray {
                list(&[luma(c)])
            } else {
                list(&c.channels())
            }
        });
        Ok((format!("/{}", self.space().device()), amounts.collect()))
    }
    /// Count samples whose transparency the target cannot keep.
    pub fn flattens(&mut self, samples: usize) -> Result<()> {
        if samples > 0 && self.strict {
            return Err(Error::Export("transparency in an opaque PDF target".into()));
        }
        self.flattened += samples;
        Ok(())
    }
    /// The colour over the paper, for a target without transparency.
    pub fn over_paper(&self, c: Color) -> Color {
        let a = u32::from(c.a);
        let mix = |front: u8, back: u8| ((u32::from(front) * a + u32::from(back) * (255 - a) + 127) / 255) as u8;
        Color::rgb(mix(c.r, self.paper.r), mix(c.g, self.paper.g), mix(c.b, self.paper.b))
    }
    pub fn flatten(&mut self, c: Color) -> Result<Color> {
        if self.classic && c.a != 255 {
            self.flattens(1)?;
            return Ok(self.over_paper(c));
        }
        Ok(c)
    }
    pub fn set(&mut self, out: &mut String, color: Color, stroke: bool, large: bool) -> Result<()> {
        self.select(out, color, stroke, large, false)
    }
    /// Take a colour where another one was in use. A graphics state of the
    /// one before must not stay.
    pub fn change(&mut self, out: &mut String, color: Color, stroke: bool) -> Result<()> {
        self.select(out, color, stroke, false, true)
    }
    fn select(&mut self, out: &mut String, color: Color, stroke: bool, large: bool, used: bool) -> Result<()> {
        // An ink of its own stays on its plate, lighter over white paper.
        let named = self.classic && color.a != 255 && self.press.is_some() && self.policy.authored(color).is_some();
        let (color, strength) = if named && self.paper.opaque() == Color::WHITE {
            self.flattens(1)?;
            (color.opaque(), f64::from(color.a) / 255.)
        } else {
            (self.flatten(color)?, 1.)
        };
        let over = self.overprint(color, large)?;
        if color.a != 255 || over || used {
            let n = self.alpha.len();
            let a = if color.a == 255 && !used { 255 } else { (f64::from(color.a) * self.opacity).round() as u8 };
            let id = self.alpha.entry((a, over, used)).or_insert(n);
            writeln!(out, "/G{id} gs")?;
        }
        self.write(out, color, strength, stroke, large, over)
    }
    /// Large black areas of a job that prints all the inks of the recipe.
    fn rich(&mut self, color: Color, large: bool) -> Result<Option<[f64; 4]>> {
        let recipe = self.policy.rich_black.filter(|_| large && self.press.is_some());
        let Some(recipe) = recipe.filter(|c| self.job().is_none_or(|j| j.missing(*c).is_empty())) else {
            return Ok(None);
        };
        Ok(solid(&self.tone(color, 1.)?).then_some(recipe))
    }
    pub(super) fn overprint(&mut self, color: Color, large: bool) -> Result<bool> {
        if self.press.is_none() {
            return Ok(false);
        }
        let over = match self.drawing.get(&color.opaque()) {
            Some(Separation::Spot(s)) => s.overprint,
            Some(Separation::Process(_)) => false,
            None => self.policy.overprints(color),
        };
        if self.replay || over {
            return Ok(true);
        }
        let tone = self.tone(color, 1.)?;
        if let (Tone::Plates(set, _), Some(job)) = (&tone, self.job()) {
            return Ok(self.sets[*set].0.iter().all(|&i| job.inks[i].overprint));
        }
        Ok(self.policy.overprint_black && solid(&tone) && self.rich(color, large)?.is_none())
    }
    pub(super) fn paint(&mut self, out: &mut String, color: Color, stroke: bool) -> Result<()> {
        let over = self.overprint(color, false)?;
        self.write(out, color, 1., stroke, false, over)
    }
    fn write(
        &mut self,
        out: &mut String,
        color: Color,
        strength: f64,
        stroke: bool,
        large: bool,
        over: bool,
    ) -> Result<()> {
        if self.press.is_none() {
            let op = |fill, line| if stroke { line } else { fill };
            if self.gray {
                writeln!(out, "{} {}", luma(color), op("g", "G"))?;
            } else {
                let [r, g, b] = color.channels();
                writeln!(out, "{r} {g} {b} {}", op("rg", "RG"))?;
            }
            return Ok(());
        }
        let (ink, strength) = self.tinted(color).map_or((color, strength), |(ink, s)| (ink, s * strength));
        self.cut |= self.layered && !over;
        self.layered |= self.layer(ink);
        let tone = match self.rich(ink, large)? {
            Some(recipe) => Tone::Process(recipe),
            None => self.tone(ink, strength)?,
        };
        let (cs, op) = if stroke { ("CS", "SCN") } else { ("cs", "scn") };
        match tone {
            Tone::Process(ink) => {
                let [c, m, y, k] = ink.map(|n| Num((n * 10000.).round() / 10000.));
                writeln!(out, "{c} {m} {y} {k} {}", if stroke { "K" } else { "k" })?;
            }
            Tone::Spot(id, tint) => writeln!(out, "/S{id} {cs} {} {op}", Num(tint))?,
            Tone::Plates(set, tints) => {
                write!(out, "/N{set} {cs}")?;
                for t in tints {
                    write!(out, " {}", Num(t))?;
                }
                writeln!(out, " {op}")?;
            }
        }
        Ok(())
    }
    pub fn finish(
        &mut self,
        file: &mut File,
        shadings: &super::shading::Shadings,
        dies: bool,
        log: &mut Vec<Diagnostic>,
    ) -> Result<()> {
        let mut spaces = std::mem::take(&mut self.named);
        for set in 0..self.sets.len() {
            write!(spaces, " /N{set} {}", self.set_space(file, set)?)?;
        }
        spaces.push_str(" >>");
        file.write(self.spaces, &spaces)?;
        for (ink, n) in &self.dropped {
            log.push(Diagnostic::warning(
                "finishInkDropped",
                format!("the job does not print {ink:?}, a white or a varnish: {n} marks of it were left out"),
            ));
        }
        let mut states = String::from("<<");
        if self.negative {
            let invert = file.add("<< /Type /ExtGState /BM /Difference >>")?;
            write!(states, " /Invert {invert}")?;
        }
        if dies {
            write!(states, " {}", super::die::STATE)?;
        }
        for (&(a, over, said), id) in &self.alpha {
            let mut s = String::from("<< /Type /ExtGState");
            if a != 255 || said && !self.classic {
                let alpha = Num(f64::from(a) / 255.);
                write!(s, " /ca {alpha} /CA {alpha}")?
            }
            if over {
                s.push_str(" /OP true /op true /OPM 1")
            } else if said {
                s.push_str(" /OP false /op false")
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
