//! Public panel composition and immutable source-relative results.
use postext_engine::{
    CancellationToken, Error, Point, Result, Typesetter,
    comics::{
        Role, Writing,
        lettering::{panel::*, placement::*, *},
    },
};
macro_rules! file {
    ($name:literal) => {
        include_bytes!(concat!("../../../../apps/web/public/presets/pepper-carrot/fonts/", $name, ".woff2")).as_slice()
    };
}

fn worker() -> Result<Typesetter> {
    let mut w = Typesetter::default();
    w.register_font("Letter", file!("ComicNeue-Regular"))?;
    Ok(w)
}

fn panel() -> PanelArea {
    let mut p =
        PanelArea::new(9, vec![Point::new(0., 0.), Point::new(384., 0.), Point::new(384., 280.), Point::new(0., 280.)]);
    p.inset = 7.;
    p
}
fn item(id: &str, order: usize, text: &str) -> LetterItem {
    let mut p = Presets::new(16., "en");
    p.family = Some("Letter");
    let mut s = p.styles().unwrap()[0].clone();
    s.uppercase = true;
    LetterItem::new(id, order, Role::Speech, LetterText::plain(text), s)
}
fn mapped(id: &str, order: usize, base: usize, text: &str) -> Result<LetterItem> {
    let mut a = item(id, order, "");
    let n = text.encode_utf16().count();
    let offsets: Vec<_> = (0..n).map(|i| base + 4 + i).collect();
    a.text.append(text, &Marks::default(), &offsets)?;
    a.mapped = true;
    a.source = base..base + 5 + n;
    Ok(a)
}

#[test]
fn keep_authored_text_and_relocate_mapped_glyphs_without_copying() -> Result<()> {
    let mut fonts = worker()?;
    let mut worker = Letterer::default();
    let panel = panel();
    let prefs = PanelPolicy::default();
    let line = "Straße";
    let first = worker.compose(&mut fonts, &panel, &[mapped("s", 0, 30, line)?], &prefs)?;
    let next = worker.compose(&mut fonts, &panel, &[mapped("s", 0, 4369, line)?], &prefs)?;
    assert!(first.shares_layout(&next));
    assert_eq!(next.base(), 4369);
    assert_eq!(first.index(), 9);
    let b = &next.balloons()[0];
    assert_eq!(next.inputs()[b.input].text.text(), line);
    assert_eq!(next.inputs()[b.input].source, 0..11);
    assert_eq!(b.prepared.text(), "STRASSE");
    assert_eq!(b.prepared.sources(), [4, 5, 6, 7, 8, 8, 9]);
    assert_eq!(first.source_at(0, 4), Some(38));
    assert_eq!(next.source_at(0, 5), Some(4377));
    assert_eq!(next.range(0), Some(4369..4380));
    assert_eq!(first.range(0), Some(30..41));
    assert_eq!(first.source_at(0, 7), None);
    assert_eq!(next.range(1), None);
    assert_eq!(next.conflict_range(0), None);
    worker.clear();
    let art = LetterPainter::default().paint(&mut fonts, &b.prepared, &b.text)?;
    assert_eq!(art.glyphs()[0].source(), 4..5);
    assert_eq!(art.glyphs().last().unwrap().source(), 9..10);
    assert!(art.ink_bounds().unwrap().width > 0.);
    let reset = worker.compose(&mut fonts, &panel, &[mapped("s", 0, 4369, line)?], &prefs)?;
    assert_eq!(next, reset);
    assert!(!reset.shares_layout(&next));
    Ok(())
}

#[test]
fn displaced_sources_keep_each_surrogate_and_skip_isolates() -> Result<()> {
    let mut fonts = worker()?;
    let mut worker = Letterer::new(1);
    let p = panel();
    let prefs = PanelPolicy::default();
    let mut row = mapped("a", 0, 12, "A\u{2067}𠮷\u{2069}B")?;
    let uppercase = worker.compose(&mut fonts, &p, std::slice::from_ref(&row), &prefs)?;
    assert_eq!(uppercase.input_source_at(0, 2), Some(18));
    assert_eq!(uppercase.input_source_at(0, 3), Some(19));
    assert_eq!(uppercase.source_at(0, 1), Some(18));
    assert_eq!(uppercase.source_at(0, 2), Some(18));
    row.style.uppercase = false;
    let old = worker.compose(&mut fonts, &p, std::slice::from_ref(&row), &prefs)?;
    let map = old.balloons()[0].printed.as_ref().unwrap();
    assert_eq!(map.text, "A𠮷B");
    assert_eq!(map.offsets, [4, 6, 7, 9]);
    let mut text = LetterText::default();
    text.append(row.text.text(), &Marks::default(), &[16, 17, 18, 18, 20, 21])?;
    row.text = text;
    let new = worker.compose(&mut fonts, &p, std::slice::from_ref(&row), &prefs)?;
    assert!(!old.shares_layout(&new));
    assert_eq!(old.source_at(0, 2), Some(19));
    assert_eq!(new.source_at(0, 2), Some(18));
    assert_eq!(old.balloons()[0].shape, new.balloons()[0].shape);
    row.mapped = false;
    let no_map = worker.compose(&mut fonts, &p, &[row], &prefs)?;
    assert_eq!(no_map.input_source_at(0, 2), None);
    assert!(no_map.balloons()[0].printed.is_none());
    assert_eq!(no_map.inputs()[0].text.sources()[0], 16);
    assert_eq!(no_map.range(0), Some(12..23));
    Ok(())
}

#[test]
fn grouped_items_get_a_single_contour_but_keep_their_own_text_and_ranges() -> Result<()> {
    let mut fonts = worker()?;
    let mut w = Letterer::default();
    let mut scene = panel();
    scene.anchors.push(Anchor {
        id: "alice".into(),
        mouth: Point::new(151., 225.),
        head: None,
        face: None,
        visible: true,
    });
    let mut a = mapped("one", 1, 95, "Hello")?;
    let mut b = mapped("two", 2, 108, "world!")?;
    for entry in [&mut a, &mut b] {
        entry.options.speaker = Some("alice".into())
    }
    b.options.join = Join::Mode(JoinMode::Connector);
    a.style.double = true;
    a.style.dash = Some(Dash::Standard);
    let mut entries = [b, item("empty", 0, " \t"), a];
    entries[1].source = 89..95;
    let policy = PanelPolicy { group_base: 33, ..Default::default() };
    let c = CancellationToken::new();
    let plan = w.plan(&mut fonts, &scene, &entries, &policy, &c)?;
    assert_eq!(plan.base(), 89);
    assert_eq!(plan.units().len(), 1);
    assert_eq!(plan.units()[0].target, Target::Mouth(0));
    assert_eq!(plan.units()[0].source, 6..30);
    assert!(plan.primary()[0] > 0);
    assert_eq!(plan.effect(0), Some((0., 0.)));
    assert_eq!(plan.effect(1), None);
    assert!(plan.body(0, 0, 1)?.bounds().width > 0.);
    assert!(matches!(plan.body(0, 0, 2), Err(Error::InvalidPosition)));
    let direct = plan.finish(&c)?;
    assert_eq!(direct, w.compose(&mut fonts, &scene, &entries, &policy)?);
    let [one, two] = direct.balloons() else { panic!("two constituents") };
    assert_eq!(direct.inputs().len(), 3);
    assert_eq!((one.input, two.input), (2, 0));
    assert_eq!((one.group, two.group), (33, 33));
    assert_eq!(direct.range(1), Some(108..119));
    assert!(two.shape.is_none() && two.tail_tip.is_none());
    let sh = one.shape.as_ref().unwrap();
    assert!(sh.double_gap.is_some() && sh.dash.is_some() && !sh.path.is_empty());
    assert!(one.tail_tip.is_some());
    entries[0].options.pin = Some(Point::new(211., 135.));
    let split = w.compose(&mut fonts, &scene, &entries, &policy)?;
    assert_eq!(split.balloons()[1].group, 34);
    assert!(split.balloons()[1].shape.is_some());
    Ok(())
}

#[test]
fn vertical_ruby_and_inline_runs_survive_positioning() -> Result<()> {
    let mut fonts = Typesetter::default();
    fonts.register_font("Letter", file!("NotoSansJP-Regular"))?;
    let mut w = Letterer::default();
    let mut a = item("jp", 1, "");
    a.style.uppercase = false;
    a.style.line_height = 1.1;
    a.options.writing = Some(Writing::Vertical);
    a.options.scale = Some(1.25);
    a.source = 100..138;
    a.mapped = true;
    let ruby = Reading { id: 1, text: "とうだい".into(), group: true };
    a.text.append("灯台", &Marks { ruby: Some(ruby), ..Default::default() }, &[114, 115])?;
    a.text.append("！？…", &Marks::default(), &[121, 122, 123])?;
    let mut japanese = panel();
    japanese.locale = "ja".into();
    let result = w.compose(&mut fonts, &japanese, &[a], &PanelPolicy::default())?;
    let b = &result.balloons()[0];
    assert!(b.text.block.vertical.is_some());
    assert_eq!(b.style.line_height, 1.5);
    assert_eq!(b.style.size, 20.);
    assert_eq!(b.text.readings.len(), 1);
    let reading = &b.text.readings[0];
    assert_eq!(reading.units, 0..2);
    assert!(b.bounds.contains(reading.block.bounds.center()));
    let paint = LetterPainter::default().paint(&mut fonts, &b.prepared, &b.text)?;
    let pair = paint.commands().iter().find(|r| r.run.combined).unwrap();
    assert_eq!(pair.paint_text(), "!?");
    assert_eq!(pair.text(), "！？");
    assert!(paint.ink_bounds().unwrap().height > 0.);
    Ok(())
}

#[test]
fn invalidate_every_dimension_of_the_job_and_the_font_catalogue() -> Result<()> {
    let mut w = Letterer::default();
    let mut fonts = worker()?;
    let mut panel = panel();
    let mut policy = PanelPolicy::default();
    let mut entries = [item("same", 0, "WAVE")];
    let a = w.compose(&mut fonts, &panel, &entries, &policy)?;
    assert!(a.shares_layout(&w.compose(&mut fonts, &panel, &entries, &policy)?));
    policy.mirrored = true;
    let b = w.compose(&mut fonts, &panel, &entries, &policy)?;
    assert!(!b.shares_layout(&a));
    entries[0].style.color = "#814855".into();
    let c = w.compose(&mut fonts, &panel, &entries, &policy)?;
    assert!(!c.shares_layout(&b));
    entries[0].options.pin = Some(Point::new(230., 153.));
    let d = w.compose(&mut fonts, &panel, &entries, &policy)?;
    assert!(!d.shares_layout(&c));
    panel.inset = 10.;
    let e = w.compose(&mut fonts, &panel, &entries, &policy)?;
    assert!(!e.shares_layout(&d));
    panel.foreign.push(ForeignBox { bounds: e.balloons()[0].bounds, round: true });
    let f = w.compose(&mut fonts, &panel, &entries, &policy)?;
    assert!(!f.shares_layout(&e));
    let mut other = Typesetter::default();
    other.register_font("Letter", file!("NotoSansJP-Regular"))?;
    assert_eq!(other.fonts().len(), fonts.fonts().len());
    let g = w.compose(&mut other, &panel, &entries, &policy)?;
    assert!(!g.shares_layout(&f));
    assert_ne!(g.balloons()[0].text.ink_box.width, f.balloons()[0].text.ink_box.width);
    other.register_font("Unused", file!("ComicNeue-Regular"))?;
    let h = w.compose(&mut other, &panel, &entries, &policy)?;
    assert!(!h.shares_layout(&g));
    Ok(())
}

#[test]
fn lru_and_zero_retention_preserve_old_results() -> Result<()> {
    let mut fonts = worker()?;
    let prefs = PanelPolicy::default();
    let mut w = Letterer::new(2);
    let mut compose = |w: &mut Letterer, id| w.compose(&mut fonts, &panel(), &[item(id, 0, "Test!")], &prefs);
    let a = compose(&mut w, "a")?;
    let b = compose(&mut w, "b")?;
    assert!(a.shares_layout(&compose(&mut w, "a")?));
    drop(compose(&mut w, "c")?);
    assert!(a.shares_layout(&compose(&mut w, "a")?));
    assert!(!b.shares_layout(&compose(&mut w, "b")?));
    let mut once = Letterer::new(0);
    let first = compose(&mut once, "a")?;
    let second = compose(&mut once, "a")?;
    assert!(!first.shares_layout(&second));
    assert_eq!(first, second);
    assert_eq!(a, first);
    Ok(())
}

#[test]
fn rejected_inputs_and_cancelled_jobs_do_not_evict_a_usable_layout() -> Result<()> {
    let mut fonts = worker()?;
    let p = panel();
    let mut w = Letterer::new(1);
    let base = PanelPolicy::default();
    let entries = [item("line", 0, "abc")];
    let complete = w.compose(&mut fonts, &p, &entries, &base)?;
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(matches!(w.compose_with(&mut fonts, &p, &entries, &base, &cancelled), Err(Error::Cancelled)));
    let plan = w.plan(&mut fonts, &p, &entries, &base, &CancellationToken::new())?;
    assert!(matches!(plan.finish(&cancelled), Err(Error::Cancelled)));
    for limits in [
        PanelLimits { items: 0, ..Default::default() },
        PanelLimits { units: 2, ..Default::default() },
        PanelLimits { evaluations: 0, ..Default::default() },
    ] {
        let policy = PanelPolicy { limits, ..base.clone() };
        assert!(matches!(w.compose(&mut fonts, &p, &entries, &policy), Err(Error::Limit(_))));
    }
    let mut a = entries[0].clone();
    a.source = std::ops::Range { start: 31, end: 27 };
    assert!(matches!(w.compose(&mut fonts, &p, &[a], &base), Err(Error::InvalidPosition)));
    let mut a = entries[0].clone();
    a.options.scale = Some(f64::INFINITY);
    assert!(matches!(w.compose(&mut fonts, &p, &[a], &base), Err(Error::Layout(_))));
    let mut a = entries[0].clone();
    a.style.dash = Some(Dash::Pattern(vec![1., f64::NAN].into()));
    assert!(matches!(w.compose(&mut fonts, &p, &[a], &base), Err(Error::Layout(_))));
    let mut a = entries[0].clone();
    a.options.speaker = Some("alice".into());
    assert!(matches!(w.compose(&mut fonts, &p, &[a.clone(), a], &base), Err(Error::Layout(_))));
    let over = PanelPolicy { group_base: usize::MAX, ..base.clone() };
    assert!(matches!(w.compose(&mut fonts, &p, &[item("a", 0, "A"), item("b", 1, "B")], &over), Err(Error::Limit(_))));
    assert!(complete.shares_layout(&w.compose(&mut fonts, &p, &entries, &base)?));
    Ok(())
}

#[test]
fn physical_effects_use_the_declared_centre_and_rebase_conflicts() -> Result<()> {
    let mut fonts = worker()?;
    let p = panel();
    let mut w = Letterer::default();
    let prefs = PanelPolicy::default();
    let mut row = mapped("sound", 1, 19, "SPLASH")?;
    row.role = Role::Sound;
    row.style.outline.shape = BodyKind::None;
    row.style.outline.halo = 4.;
    row.options.skew = Some(-83.);
    row.options.rotate = Some(8.);
    row.options.pin = Some(Point::new(-35., 26.));
    let entries = [row.clone()];
    let plan = w.plan(&mut fonts, &p, &entries, &prefs, &CancellationToken::new())?;
    assert_eq!(plan.effect(0), Some((8., -60.)));
    assert!(plan.units()[0].variants[0].turned);
    let report = w.compose(&mut fonts, &p, &entries, &prefs)?;
    let a = &report.balloons()[0];
    assert_eq!(a.skew, -60.);
    assert!(a.shape.is_none());
    // An authored effect is allowed to break the border. Constrain
    // both the panel and sheet to make overflow unavoidable.
    assert_eq!(report.conflict_range(0), None);
    let mut p =
        PanelArea::new(1, vec![Point::new(0., 0.), Point::new(30., 0.), Point::new(30., 10.), Point::new(0., 10.)]);
    p.trim = Some(p.bounds);
    p.limit = Some(p.bounds);
    p.sheet = Some(p.bounds);
    let report = w.compose(&mut fonts, &p, &entries, &prefs)?;
    assert_eq!(report.conflict_range(0), Some(19..30));
    let mut moved = mapped("sound", 1, 219, "SPLASH")?;
    moved.role = row.role;
    moved.options = row.options;
    moved.style = row.style;
    let report2 = w.compose(&mut fonts, &p, &[moved], &prefs)?;
    assert!(report2.shares_layout(&report));
    assert_eq!(report2.conflict_range(0), Some(219..230));
    assert_eq!(report2.conflicts()[0].detail.source, 0..11);
    Ok(())
}
