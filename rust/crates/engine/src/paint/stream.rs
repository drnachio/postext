use super::{Brush, Command, Dashed, DisplayList, Group, Letters, Owner, Path, Winding};
use crate::exercises::Pen;
use crate::{
    Color, Error, LineId, Location, PlacedLine, Point, Rect, Result, Snapshot, Transform,
    vdt::{Decoration, Fragment, Object, Table, TableRules},
};

mod comic;
mod video;
struct Stream<'a, 'b> {
    view: &'a Snapshot,
    visible: Rect,
    send: &'b mut dyn FnMut(Command<'a>) -> Result<()>,
}
impl<'a> Stream<'a, '_> {
    fn fill(&mut self, box_: Rect, color: Color) -> Result<()> {
        if color.a != 0 {
            (self.send)(Command::Path(Path::Rect(box_), Brush::Fill(color, Winding::NonZero)))?
        }
        Ok(())
    }
    fn glyphs(&mut self, origin: Point, line: &'a crate::Line, run: &'a crate::GlyphRun) -> Result<()> {
        let face =
            self.view.fonts().get(run.font).ok_or_else(|| Error::InvalidFont("unknown glyph run face".into()))?;
        let glyphs = &line.glyphs[run.glyphs.clone()];
        let text = &line.text[run.text.clone()];
        (self.send)(Command::Glyphs(Letters { origin, run, face, glyphs, text }))
    }

    fn text(&mut self, line: &'a PlacedLine, id: Option<LineId>, mapping: Transform) -> Result<()> {
        if !self.visible.intersects(mapping.bounds(line.paint_bounds())) {
            return Ok(());
        }
        let mut group = Group::new(Owner::Line(id, line));
        if let Some(task) = line.line.task {
            // Keep the square upright in physical coordinates. The frame
            // still owns scaling, offsets, clipping and any explicit turn.
            let rect = line.advance_bounds();
            group.transform =
                Transform::scale(rect.width / 100., rect.height / 100.).then(Transform::translation(rect.origin()));
            let stroke = task.stroke(100.);
            let (outline, tick) = task.paths();
            let ink = line.line.base_color;
            (self.send)(Command::Push(group))?;
            (self.send)(Command::Path(outline, Brush::Stroke(ink, stroke)))?;
            if let Some(tick) = tick {
                (self.send)(Command::Path(tick, Brush::RoundStroke(ink, stroke)))?;
            }
            return (self.send)(Command::Pop);
        }
        if let Some(eq) = line.line.display_equation()
            && eq.layout.width > line.line.advance + 1e-6
            && let Some(id) = id
            && let Some(fragment) = self.view.fragment(id.location)
            && !fragment.floating
            && fragment.transform == Transform::IDENTITY
            && let Some(col) = self.view.page(id.location.page).and_then(|p| p.columns.get(fragment.column))
        {
            // Reserve exactly the column measure, but draw at the original
            // scale. Keep the 2 pt lateral allowance for overhanging ink.
            let side = 2. * self.view.styles().page.dpi / 72.;
            let b = col.bounds;
            let clip = if line.line.writing.vertical() {
                Rect::new(b.x, b.y - side, b.width, b.height + 2. * side)
            } else {
                Rect::new(b.x - side, b.y, b.width + 2. * side, b.height)
            };
            if !self.visible.intersects(clip) {
                return Ok(());
            }
            group.clip = Some(clip);
        }
        (self.send)(Command::Push(group))?;
        let origin = line.origin();
        // Keep the fill in the decorative layer. The example's actual
        // glyphs and link still belong to the enclosing logical line.
        for code in line.line.code_boxes() {
            if code.frame.background.a == 0 && code.frame.stroke.a == 0 {
                continue;
            }
            let mut background = Group::new(Owner::Decoration);
            background.transform = code.transform.then(Transform::translation(origin));
            if self.visible.intersects(background.transform.then(mapping).bounds(code.frame.bounds())) {
                (self.send)(Command::Push(background))?;
                self.frame(&code.frame)?;
                (self.send)(Command::Pop)?;
            }
        }
        for i in 0..line.line.tabs().len() {
            if let Some(rule) = line.tab_rule_bounds(i) {
                let left = Point::new(rule.x, rule.center().y);
                let right = Point::new(rule.right(), left.y);
                let width = rule.height;
                (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
                (self.send)(Command::Path(Path::Rule(left, right), Brush::Stroke(line.line.base_color, width)))?;
                (self.send)(Command::Pop)?;
            }
        }
        for run in line.line.runs.iter() {
            if let Some(equation) = run.equation.as_deref() {
                let transform = equation
                    .placement(run.start, line.line.baseline, line.line.writing.vertical())
                    .then(Transform::translation(origin));
                if self.visible.intersects(transform.then(mapping).bounds(equation.layout.view_box)) {
                    (self.send)(Command::Equation(super::EquationInk { equation, run, transform }))?;
                }
                continue;
            }
            if let Some(chip) = run.chip.as_deref() {
                self.chip(chip, run, line, mapping)?;
                continue;
            }
            if run.is_leader() {
                (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
            }
            self.glyphs(origin, &line.line, run)?;
            if run.is_leader() {
                (self.send)(Command::Pop)?;
            }
            if !run.underline && !run.strike {
                continue;
            }
            let width = (run.size / 20.0).max(0.1);
            let across = |offset: f64| {
                let base = line.baseline() + offset;
                if line.line.writing.vertical() {
                    let top = origin.y + run.start;
                    Path::Rule(Point::new(base, top), Point::new(base, top + run.advance))
                } else {
                    let left = origin.x + run.start;
                    Path::Rule(Point::new(left, base), Point::new(left + run.advance, base))
                }
            };
            for (enabled, delta) in [(run.underline, 0.1), (run.strike, -0.28)] {
                if enabled {
                    (self.send)(Command::Path(across(run.size * delta), Brush::Stroke(run.color, width)))?;
                }
            }
        }
        for rule in line.line.overlines() {
            let cross = line.baseline() + rule.offset;
            let point = |at| {
                if line.line.writing.vertical() {
                    Point::new(cross, origin.y + at)
                } else {
                    Point::new(origin.x + at, cross)
                }
            };
            let path = Path::Rule(point(rule.start), point(rule.start + rule.length));
            (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
            (self.send)(Command::Path(path, Brush::Stroke(rule.color, rule.thickness)))?;
            (self.send)(Command::Pop)?;
        }
        // Draw the annotation layer once per attached base, independent of
        // the number or visual order of fallback runs in the base.
        for (i, reading) in line.line.annotations().enumerate() {
            for part in reading.runs.iter() {
                if part.ink_bounds().is_some_and(|ink| !self.visible.intersects(mapping.bounds(ink.translate(origin))))
                {
                    continue;
                }
                (self.send)(Command::Push(Group::new(Owner::Reading(i, reading, part))))?;
                for run in part.line.runs.iter() {
                    self.glyphs(origin + part.origin, &part.line, run)?;
                }
                (self.send)(Command::Pop)?;
            }
        }
        (self.send)(Command::Pop)
    }
    fn chip(
        &mut self,
        chip: &'a crate::Chip,
        run: &'a crate::GlyphRun,
        line: &'a PlacedLine,
        mapping: Transform,
    ) -> Result<()> {
        let mut group = Group::new(Owner::Chip(chip, run));
        group.transform = chip
            .placement(run.start, line.line.baseline, line.line.writing.vertical())
            .then(Transform::translation(line.origin()));
        (self.send)(Command::Push(group))?;
        self.frame(chip)?;
        if let Some(picture) = &chip.picture {
            self.poster(picture)?;
        }
        if let Some(label) = &chip.label {
            self.text(label, None, group.transform.then(mapping))?;
        }
        (self.send)(Command::Pop)
    }
    fn frame(&mut self, chip: &'a crate::Chip) -> Result<()> {
        let bounds = chip.bounds();
        if chip.background.a != 0 {
            let fill = if chip.plain_swatch { bounds.expand(-chip.border / 2.) } else { bounds };
            (self.send)(Command::Path(chip.paths.fill(fill), Brush::Fill(chip.background, Winding::NonZero)))?;
        }
        if let Some(rule) = &chip.rule {
            let (path, brush) = match rule {
                super::Rule::Line(p) => (p, Brush::Stroke(chip.stroke, chip.border)),
                super::Rule::Dots(p) => (p, Brush::Fill(chip.stroke, Winding::NonZero)),
            };
            (self.send)(Command::Path(Path::Contours(path), brush))?;
        } else if chip.stroke.a != 0 && chip.border > 0. {
            (self.send)(Command::Path(
                chip.paths.stroke(bounds, chip.border),
                Brush::Stroke(chip.stroke, chip.border),
            ))?;
        }
        Ok(())
    }
    fn table(&mut self, table: &'a Table) -> Result<()> {
        for cell in table.cells.iter() {
            self.fill(cell.bounds, cell.fill)?
        }
        if let Some(sheet) = &table.answer {
            let mut group = Group::new(Owner::Decoration);
            group.transform = Transform::translation(Point::new(table.bounds.x, table.bounds.y));
            (self.send)(Command::Push(group))?;
            for layer in sheet.layers.iter() {
                let path = Path::Contours(&layer.path);
                let color = layer.color;
                (self.send)(match &layer.pen {
                    Pen::Fill => Command::Path(path, Brush::Fill(color, Winding::NonZero)),
                    Pen::Stroke(width) => Command::Path(path, Brush::Stroke(color, *width)),
                    Pen::Dashed(width, pattern) => {
                        Command::Dashed(Dashed { path: &layer.path, color, width: *width, pattern, factor: 1. })
                    }
                })?;
            }
            (self.send)(Command::Pop)?;
            return Ok(());
        }
        if table.stroke_width > 0.0 && table.stroke.a != 0 {
            let width = table.stroke_width;
            let pen = Brush::Stroke(table.stroke, width);
            match &table.rules {
                TableRules::Grid => {
                    for cell in table.cells.iter() {
                        (self.send)(Command::Path(Path::Rect(cell.bounds), pen))?;
                    }
                }
                TableRules::Outer => (self.send)(Command::Path(Path::Rect(table.bounds), pen))?,
                TableRules::Horizontal => {
                    for cell in table.cells.iter() {
                        let r = cell.bounds;
                        self.fill(Rect::new(r.x, r.y - width / 2., r.width, width), table.stroke)?;
                        if cell.row + cell.row_span == table.end_row() {
                            self.fill(Rect::new(r.x, r.bottom() - width / 2., r.width, width), table.stroke)?;
                        }
                    }
                }
                TableRules::Booktabs(rules) => {
                    for &rule in rules.iter() {
                        self.fill(rule, table.stroke)?;
                    }
                }
                TableRules::None => (),
            }
        }
        for cell in table.cells.iter() {
            if let Some(img) = cell.image.as_deref() {
                (self.send)(Command::Push(Group::new(Owner::CellImage(cell.row, cell.column))))?;
                self.image(img, Transform::IDENTITY)?;
                (self.send)(Command::Pop)?;
            }
        }
        Ok(())
    }
    fn image(&mut self, img: &'a crate::vdt::Image, mapping: Transform) -> Result<()> {
        if let Some(video) = &img.video { self.video(img, video, mapping) } else { self.poster(img) }
    }
    fn poster(&mut self, img: &'a crate::vdt::Image) -> Result<()> {
        if img.crop.is_none() {
            return (self.send)(Command::Image(img));
        }
        let mut group = Group::new(Owner::ImageCrop);
        group.clip = Some(img.bounds);
        (self.send)(Command::Push(group))?;
        (self.send)(Command::Image(img))?;
        (self.send)(Command::Pop)
    }
    fn panel(&mut self, frame: &'a crate::ComposedFrame) -> Result<()> {
        let Some(panel) = &frame.panel else { return Ok(()) };
        let mut group = Group::new(Owner::Decoration);
        group.transform = frame.transform;
        (self.send)(Command::Push(group))?;
        for surface in panel.surfaces.iter() {
            let color = surface.fill;
            let path =
                if surface.outline.is_empty() { Path::Rect(surface.bounds) } else { Path::Contours(&surface.outline) };
            if color.a != 0 {
                (self.send)(Command::Path(path, Brush::Fill(color, Winding::NonZero)))?
            }
            if let Some((ink, width)) = surface.border
                && width > 0.
            {
                (self.send)(Command::Path(path, Brush::Stroke(ink, width)))?;
            }
        }
        if frame.scale != 1. && (panel.label.is_some() || !panel.title.is_empty()) {
            (self.send)(Command::Pop)?;
            let mut group = Group::new(Owner::Decoration);
            group.transform = frame.content_transform;
            (self.send)(Command::Push(group))?;
        }
        for line in panel.label.iter().chain(panel.title.iter()) {
            self.text(line, None, frame.content_transform)?;
        }
        (self.send)(Command::Pop)
    }
    fn painted_panel(&mut self, rect: Rect, panel: &'a crate::vdt::RunningBox) -> Result<()> {
        if panel.fill.a != 0 {
            (self.send)(Command::Path(panel.paths.fill(rect), Brush::Fill(panel.fill, Winding::NonZero)))?;
        }
        if panel.stroke.a != 0 && panel.border > 0. {
            (self.send)(Command::Path(
                panel.paths.stroke(rect, panel.border),
                Brush::Stroke(panel.stroke, panel.border),
            ))?;
        }
        Ok(())
    }

    /// An element that is no part of the text around it.
    fn drawing(
        &mut self,
        element: &'a crate::vdt::HeadingElement,
        lines: &'a [PlacedLine],
        mapping: Transform,
    ) -> Result<()> {
        use crate::vdt::HeadingContent;
        match &element.content {
            HeadingContent::Text { lines: range, panel, .. } => {
                if let Some(panel) = panel {
                    self.painted_panel(element.bounds, panel)?;
                }
                for line in &lines[range.clone()] {
                    self.text(line, None, mapping)?;
                }
                Ok(())
            }
            HeadingContent::Image(img) => self.image(img, mapping),
            HeadingContent::Rule(color) => self.fill(element.bounds, *color),
            HeadingContent::Box(panel) => self.painted_panel(element.bounds, panel),
        }
    }

    fn heading(
        &mut self,
        band: &'a crate::vdt::HeadingBand,
        f: &'a Fragment,
        location: Location,
        mapping: Transform,
    ) -> Result<()> {
        use crate::vdt::HeadingContent;
        for (index, element) in band.elements.iter().enumerate() {
            if band.advanced {
                (self.send)(Command::Push(Group::new(Owner::HeadingElement(element, index))))?;
            }
            match &element.content {
                HeadingContent::Text { lines, panel, .. } => {
                    if let Some(panel) = panel {
                        self.painted_panel(element.bounds, panel)?;
                    }
                    for line in lines.clone() {
                        self.text(&f.lines[line], Some(LineId { location, line }), mapping)?;
                    }
                }
                HeadingContent::Image(img) => self.image(img, mapping)?,
                HeadingContent::Rule(color) => self.fill(element.bounds, *color)?,
                HeadingContent::Box(panel) => self.painted_panel(element.bounds, panel)?,
            }
            if band.advanced {
                (self.send)(Command::Pop)?;
            }
        }
        Ok(())
    }
    fn fragment(&mut self, f: &'a Fragment, location: Location) -> Result<()> {
        self.paint_fragment(f, Some(location), Transform::IDENTITY)
    }
    fn paint_fragment(&mut self, f: &'a Fragment, location: Option<Location>, by: Transform) -> Result<()> {
        let heading = location.and_then(|at| self.view.page(at.page)?.heading_band(at.fragment));
        let mut bounds = f.paint_bounds();
        if let Some(band) = heading {
            bounds = bounds.union(band.paint_bounds())
        }
        let bounds = if location.is_some() { bounds } else { by.bounds(bounds) };
        // Comic effects and cut-outs can extend beyond the frame.
        // Query their own bounds inside the dedicated drawing pass.
        if f.comic().is_none() && !self.visible.intersects(bounds) {
            return Ok(());
        }
        // Facing content has no second semantic identity. In particular
        // repeated text fields and links must not add another annotation.
        let mut group = Group::new(location.map_or(Owner::Decoration, |at| Owner::Fragment(f.block, at)));
        let mapping = if location.is_some() { f.transform } else { f.transform.then(by) };
        group.transform = mapping;
        (self.send)(Command::Push(group))?;
        if let Some(frame) = &f.callout {
            self.fill(frame.backing, frame.background)?;
            for &(area, color) in frame.highlights.iter().chain(frame.column_rules()) {
                self.fill(area, color)?;
            }
            if let Some((area, color)) = frame.stripe {
                self.fill(area, color)?;
            }
            if let Some((color, width)) = frame.border {
                (self.send)(Command::Path(Path::Rect(frame.backing), Brush::Stroke(color, width)))?;
            }
            if let Some(tab) = &frame.label {
                if let Some((r, c)) = tab.rule {
                    self.fill(r, c)?;
                }
                self.fill(tab.bounds, tab.background)?;
            }
            if let Some(art) = &frame.art {
                let owner = if art.printed.is_empty() || location.is_none() {
                    Owner::Decoration
                } else {
                    Owner::Printed(&art.printed, art.paint_bounds(frame.backing))
                };
                (self.send)(Command::Push(Group::new(owner)))?;
                for e in art.elements.iter() {
                    self.drawing(e, &art.lines, mapping)?;
                }
                (self.send)(Command::Pop)?;
            }
            for (line, placed) in f.positioned_lines().enumerate().skip(f.lines.len()) {
                self.text(placed, location.map(|location| LineId { location, line }), mapping)?;
            }
        }
        match f.object.as_deref() {
            Some(Object::Comic(sheet)) => self.comic(sheet, mapping)?,
            Some(Object::Image(img)) => self.image(img, mapping)?,
            Some(Object::Table(table)) => self.table(table)?,
            Some(Object::Vector { bounds, svg, alt }) => (self.send)(Command::Vector(*bounds, svg, alt))?,
            None => (),
        }
        if let Some(&(area, color)) = f.caption_background.as_deref() {
            self.fill(area, color)?;
        }
        if let Some((band, at)) = heading.zip(location) {
            self.heading(band, f, at, mapping)?;
        } else if let Some(design) = f.contents_design() {
            use crate::vdt::PartContent;
            // Each glyph in the overlay belongs to the single reserved row.
            let row = location.map(|location| LineId { location, line: 0 });
            for element in design.elements.iter() {
                match &element.content {
                    PartContent::Text { lines, .. } => {
                        for placed in &design.lines[lines.clone()] {
                            self.text(placed, row, mapping)?;
                        }
                    }
                    PartContent::Box(ink) | PartContent::Rule(ink) => self.fill(element.bounds, *ink)?,
                    PartContent::Image(image) => {
                        (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
                        self.poster(image)?;
                        (self.send)(Command::Pop)?;
                    }
                }
            }
        } else {
            for (line, placed) in f.lines.iter().enumerate() {
                self.text(placed, location.map(|location| LineId { location, line }), mapping)?;
            }
        }
        if let Some(code) = f.generated.as_deref().and_then(|g| g.code.as_deref())
            && f.first_line == 0
            && code.color.a != 0
        {
            (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
            (self.send)(Command::Qr(code.ink(f.bounds.origin())))?;
            (self.send)(Command::Pop)?;
        }
        (self.send)(Command::Pop)
    }
    fn decoration(
        &mut self,
        index: usize,
        item: &'a Decoration,
        design: Option<&'a crate::vdt::RunningElement>,
    ) -> Result<()> {
        let bounds = match item {
            Decoration::Fill(rect, _) => *rect,
            Decoration::Text(l) => l.paint_bounds(),
            Decoration::Image(img) => img.bounds,
        };
        let clip = design.filter(|e| e.clip).map(|e| e.bounds);
        if !self.visible.intersects(bounds) || clip.is_some_and(|r| !self.visible.intersects(r)) {
            return Ok(());
        }
        let owner =
            design.filter(|e| e.content.is_some()).map_or(Owner::Decoration, |e| Owner::SectionElement(e, index));
        let mut group = Group::new(owner);
        group.clip = clip;
        (self.send)(Command::Push(group))?;
        match item {
            Decoration::Fill(rect, color) => {
                if let Some(panel) = design.and_then(|e| e.panel.as_deref()) {
                    self.painted_panel(*rect, panel)?;
                } else {
                    self.fill(*rect, *color)?;
                }
            }
            Decoration::Text(l) => self.text(l, None, Transform::IDENTITY)?,
            Decoration::Image(img) => self.image(img, Transform::IDENTITY)?,
        }
        (self.send)(Command::Pop)
    }
}

impl Snapshot {
    /// Stream drawing commands without allocating an intermediate display
    /// list. A backend can stop by returning an error at any instruction.
    /// The callback owns no font, text or media buffers.
    pub fn paint<'a>(
        &'a self,
        page: usize,
        region: Option<Rect>,
        mut visit: impl FnMut(Command<'a>) -> Result<()>,
    ) -> Result<()> {
        let p = self.page(page).ok_or(Error::InvalidPosition)?;
        let area = region.unwrap_or(p.bounds);
        if !area.is_valid() {
            return Err(Error::Layout("invalid visible region".into()));
        }
        let Some(visible) = p.bounds.intersection(area) else { return Ok(()) };
        let mut group = Group::new(Owner::Page(page));
        group.clip = Some(visible);
        visit(Command::Push(group))?;
        let mut stream = Stream { view: self, visible, send: &mut visit };
        if p.cut_lines.is_some() {
            let mut group = Group::new(Owner::Bleed);
            group.clip = Some(p.bleed);
            (stream.send)(Command::Push(group))?;
        }
        stream.fill(p.bleed, p.background)?;
        // Column, part and footnote rules sit below the body. Running
        // boxes and images instead follow the authored stacking order.
        for (i, d) in p.decorations.iter().enumerate() {
            if matches!(d, Decoration::Fill(..)) && p.running_at(i).is_none() {
                stream.decoration(i, d, None)?;
            }
        }
        if let Some(sheet) = &p.composed {
            for &index in sheet.paint_order.iter() {
                let frame = &sheet.frames[index];
                stream.panel(frame)?;
                let (owner, original, by) = if frame.facing.is_some() {
                    self.frame_owner(page, &frame.name).ok_or(Error::InvalidPosition)?
                } else {
                    (p, frame, Transform::IDENTITY)
                };
                for fragment in original.fragments.clone() {
                    let address = frame.facing.is_none().then_some(Location { page, fragment });
                    stream.paint_fragment(&owner.fragments[fragment], address, by)?;
                }
                if !original.marks.is_empty() {
                    let mut group = Group::new(Owner::Decoration);
                    let mapping = original.content_transform.then(by);
                    group.transform = mapping;
                    (stream.send)(Command::Push(group))?;
                    for line in original.marks.iter() {
                        stream.text(line, None, mapping)?
                    }
                    (stream.send)(Command::Pop)?;
                }
            }
            for fragment in p.sheet_notes() {
                stream.fragment(&p.fragments[fragment], Location { page, fragment })?;
            }
        } else {
            for (fragment, f) in p.fragments.iter().enumerate() {
                stream.fragment(f, Location { page, fragment })?;
            }
        }
        for (i, d) in p.decorations.iter().enumerate() {
            let element = p.running_at(i);
            if element.is_some() || !matches!(d, Decoration::Fill(..)) {
                stream.decoration(i, d, element)?;
            }
        }
        if let Some(marks) = &p.cut_lines {
            visit(Command::Pop)?;
            visit(Command::Push(Group::new(Owner::Registration)))?;
            for mark in p.crop_marks() {
                visit(Command::Path(Path::Rule(mark.from, mark.to), Brush::Stroke(marks.color, marks.width)))?;
            }
            visit(Command::Pop)?;
        }
        visit(Command::Pop)
    }

    /// Collect all commands on a physical page.
    pub fn display_list(&self, page: usize) -> Result<DisplayList<'_>> {
        let p = self.page(page).ok_or(Error::InvalidPosition)?;
        self.display_region(page, p.bounds)
    }

    /// Collect a clipped display list. A region outside the page gives an
    /// empty stream. Coordinates remain in page space when zooming or panning.
    pub fn display_region(&self, page: usize, region: Rect) -> Result<DisplayList<'_>> {
        let sheet = self.page(page).ok_or(Error::InvalidPosition)?;
        let bounds = sheet.bounds;
        let mut commands = vec![];
        // Repeated full-page lists can reserve one buffer. A small viewport
        // must never inherit the allocation size of the whole comic.
        let hint = sheet.comic().filter(|_| region == bounds).map(crate::Comic::command_count);
        if let Some(size) = hint.and_then(|n| n.get()) {
            commands.try_reserve_exact(*size).map_err(|_| Error::Limit("display list"))?;
        }
        self.paint(page, Some(region), |command| {
            commands.push(command);
            Ok(())
        })?;
        if let Some(count) = hint {
            count.get_or_init(|| commands.len());
        }
        Ok(DisplayList { page, bounds, visible: bounds.intersection(region), commands })
    }
}
