use super::{Brush, Command, Dashed, DisplayList, Group, LetterInk, Letters, Owner, Path, Winding};
use crate::exercises::Pen;
use crate::style::links::{LinkLine, LinkLook};
use crate::{
    Color, Error, LineId, Location, Medium, PlacedLine, Point, Rect, Result, Snapshot, Transform,
    vdt::{Decoration, Fragment, Object, Table, TableRules},
};

mod comic;
mod labels;
mod video;
struct Stream<'a, 'b> {
    view: &'a Snapshot,
    visible: Rect,
    links: Option<LinkLook>,
    /// Send the runs of a line in the order of its text.
    logical: bool,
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
        let letters = self.letters(origin, line, run)?;
        if !letters.face.is_colored() || letters.ink != LetterInk::Filled {
            return (self.send)(Command::Glyphs(letters));
        }
        // The text stays, without ink where a glyph is a drawing.
        let picture = |g: &crate::Glyph| letters.face.picture(g.id, letters.color);
        let drawn = letters.glyphs.iter().any(|g| picture(g).is_some());
        (self.send)(Command::Glyphs(Letters { ink: if drawn { LetterInk::Hidden } else { letters.ink }, ..letters }))?;
        for glyph in letters.glyphs.iter().filter(|_| drawn) {
            let Some(picture) = letters.face.picture(glyph.id, letters.color) else { continue };
            let mut group = Group::new(Owner::Decoration);
            group.transform = Transform::scale(1., -1.).then(letters.placement(glyph));
            (self.send)(Command::Push(group))?;
            (self.send)(Command::Vector(picture.bounds, &picture.svg, ""))?;
            (self.send)(Command::Pop)?;
        }
        Ok(())
    }
    fn halo(&mut self, placed: &'a PlacedLine, run: &'a crate::GlyphRun, color: Color, width: f64) -> Result<()> {
        let letters = self.letters(placed.origin(), &placed.line, run)?;
        (self.send)(Command::Halo(letters, color, width))
    }
    fn letters(&self, origin: Point, line: &'a crate::Line, run: &'a crate::GlyphRun) -> Result<Letters<'a>> {
        let face =
            self.view.fonts().get(run.font).ok_or_else(|| Error::InvalidFont("unknown glyph run face".into()))?;
        let glyphs = &line.glyphs[run.glyphs.clone()];
        let text = &line.text[run.text.clone()];
        let ink = self.links.as_ref().filter(|_| run.linked).and_then(|l| l.color);
        let pen = line.pen.as_ref().filter(|_| !run.is_leader()).map_or_else(Default::default, |p| p.ink());
        Ok(Letters { origin, run, face, glyphs, text, color: ink.unwrap_or(run.color), ink: pen })
    }
    /// The lines under the links of a line, for the outputs that have them.
    fn link_lines(&mut self, line: &'a PlacedLine, origin: Point) -> Result<()> {
        let Some((look, kind)) = self.links.and_then(|l| Some((l, l.line?))) else { return Ok(()) };
        let rules = line.line.link_underlines();
        if rules.is_empty() {
            return Ok(());
        }
        let color = look.line_ink(line.line.base_color);
        let mut group = Group::new(Owner::Decoration);
        group.transform = Transform::translation(origin);
        (self.send)(Command::Push(group))?;
        for rule in rules {
            let w = rule.thickness;
            // Lengths of a stroke and of the pattern. A dot is a round pen
            // set down on one point.
            let (dash, pitch, brush) = match kind {
                LinkLine::Solid => (rule.length, f64::INFINITY, Brush::Stroke(color, w)),
                LinkLine::Dotted => (0.01, 0.01 + 2.2 * w, Brush::RoundStroke(color, w)),
                LinkLine::Dashed => (3. * w, 5. * w, Brush::Stroke(color, w)),
            };
            let (mut x, right) = (rule.start, rule.start + rule.length);
            while x < right {
                let end = (x + dash).min(right);
                (self.send)(Command::Path(Path::Rule(Point::new(x, rule.y), Point::new(end, rule.y)), brush))?;
                x += pitch;
            }
        }
        (self.send)(Command::Pop)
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
        self.marks(line.line.highlights(), origin)?;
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
        if let Some(pen) = &line.line.pen
            && let Some((rows, size)) = pen.dots(&line.line, self.view.fonts())?
        {
            let mut group = Group::new(Owner::Decoration);
            group.transform = Transform::translation(origin);
            (self.send)(Command::Push(group))?;
            for row in rows {
                (self.send)(Command::Path(Path::Contours(&row.path), Brush::RoundStroke(row.color, size)))?;
            }
            (self.send)(Command::Pop)?;
        }
        let order = self.order(line);
        for i in 0..line.line.runs.len() {
            let run = &line.line.runs[order.as_ref().map_or(i, |order| order[i])];
            if let Some(equation) = run.equation.as_deref() {
                let transform = equation
                    .placement(run.start, line.line.seat(equation.formula.display()), line.line.writing.vertical())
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
        }
        self.marks(line.line.marks(), origin)?;
        self.link_lines(line, origin)?;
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
    /// Where the runs of a line go in the order of its text. A file with a
    /// text layer keeps the words as they were written.
    fn order(&self, line: &PlacedLine) -> Option<Vec<usize>> {
        let runs = &line.line.runs;
        if !self.logical || runs.iter().all(|r| r.level == 0) {
            return None;
        }
        let mut order: Vec<usize> = (0..runs.len()).collect();
        order.sort_by_key(|&i| (runs[i].text.start, runs[i].text.end));
        // The parts of one right-to-left word, such as a letter in another
        // ink, stay from left to right, as the glyphs of each part do.
        let whole = |run: &crate::GlyphRun| {
            run.rtl()
                && !run.script_size
                && run.chip.is_none()
                && run.equation.is_none()
                && !line.text()[run.text.clone()].contains(char::is_whitespace)
        };
        let joined = |&a: &usize, &b: &usize| {
            let (a, b) = (&runs[a], &runs[b]);
            whole(a) && whole(b) && a.level == b.level && a.hyperlink_span() == b.hyperlink_span()
        };
        order.chunk_by_mut(joined).for_each(|word| word.reverse());
        Some(order)
    }
    /// Bands and lines that go with the letters.
    fn marks(&mut self, marks: &'a [crate::LineMark], origin: Point) -> Result<()> {
        if marks.is_empty() {
            return Ok(());
        }
        let mut group = Group::new(Owner::Decoration);
        group.transform = Transform::translation(origin);
        (self.send)(Command::Push(group))?;
        let ruled = self.links.is_some_and(|l| l.line.is_some());
        for mark in marks.iter().filter(|m| !(ruled && m.linked)) {
            let brush = match mark.stroke {
                Some(width) => Brush::Stroke(mark.color, width),
                None => Brush::Fill(mark.color, Winding::NonZero),
            };
            (self.send)(Command::Path(Path::Contours(&mark.path), brush))?;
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
            .placement(run.start, line.line.seat(false), line.line.writing.vertical())
            .then(Transform::translation(line.origin()));
        (self.send)(Command::Push(group))?;
        self.frame(chip)?;
        if let Some(picture) = &chip.picture {
            self.poster(picture)?;
        }
        if let Some(label) = &chip.label {
            self.text(label, None, group.transform.then(mapping))?;
        }
        for reading in chip.readings() {
            self.text(reading, None, group.transform.then(mapping))?;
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
        let frame = table.frame.as_deref();
        if let Some(frame) = frame {
            (self.send)(Command::Push(Group::new(Owner::ContourClip(&frame.line))))?;
        }
        for cell in table.cells.iter() {
            self.fill(cell.bounds, cell.fill)?
        }
        if frame.is_some() {
            (self.send)(Command::Pop)?;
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
            let cut = frame.filter(|_| matches!(table.rules, TableRules::Grid | TableRules::Horizontal));
            if let Some(frame) = cut {
                (self.send)(Command::Push(Group::new(Owner::ContourClip(&frame.edge))))?;
            }
            match &table.rules {
                TableRules::Grid => {
                    for cell in table.cells.iter() {
                        (self.send)(Command::Path(Path::Rect(cell.bounds), pen))?;
                    }
                }
                TableRules::Outer if frame.is_some() => (),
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
            if cut.is_some() {
                (self.send)(Command::Pop)?;
            }
            if let Some(frame) = frame.filter(|_| matches!(table.rules, TableRules::Grid | TableRules::Outer)) {
                (self.send)(Command::Path(Path::Contours(&frame.line), pen))?;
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
        if let Some(slices) = &img.slices {
            let mut group = Group::new(Owner::ImageCrop);
            group.transform = Transform::translation(img.bounds.origin());
            (self.send)(Command::Push(group))?;
            for piece in slices.pieces.iter() {
                self.poster(piece)?;
            }
            return (self.send)(Command::Pop);
        }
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
            self.painted_panel(surface.bounds, &surface.paint)?;
        }
        if frame.scale != 1. && (panel.label.is_some() || !panel.title.is_empty()) {
            (self.send)(Command::Pop)?;
            return self.lettering(frame, panel);
        }
        self.panel_lines(frame, panel)?;
        (self.send)(Command::Pop)
    }
    /// The tab and the title of a frame, without its box.
    fn lettering(&mut self, frame: &'a crate::ComposedFrame, panel: &'a crate::vdt::FramePanel) -> Result<()> {
        let mut group = Group::new(Owner::Decoration);
        group.transform = frame.content_transform;
        (self.send)(Command::Push(group))?;
        self.panel_lines(frame, panel)?;
        (self.send)(Command::Pop)
    }
    fn panel_lines(&mut self, frame: &'a crate::ComposedFrame, panel: &'a crate::vdt::FramePanel) -> Result<()> {
        panel.label.iter().chain(panel.title.iter()).try_for_each(|l| self.text(l, None, frame.content_transform))
    }
    fn painted_panel(&mut self, rect: Rect, panel: &'a crate::vdt::BoxPaint) -> Result<()> {
        if !panel.shapes.is_empty() {
            return self.shapes(&panel.shapes);
        }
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
        let open = self.effect(element.effect.as_deref(), element.bounds)?;
        self.element(element, lines, mapping)?;
        self.close(open)
    }
    fn element(
        &mut self,
        element: &'a crate::vdt::HeadingElement,
        lines: &'a [PlacedLine],
        mapping: Transform,
    ) -> Result<()> {
        use crate::vdt::HeadingContent;
        match &element.content {
            HeadingContent::Text { lines: range, panel, clip, .. } => {
                if let Some(panel) = panel {
                    self.painted_panel(element.bounds, panel)?;
                }
                let open = self.cut(*clip, element.bounds)?;
                for line in &lines[range.clone()] {
                    self.text(line, None, mapping)?;
                }
                self.close(open)
            }
            HeadingContent::Image(img) => self.image(img, mapping),
            HeadingContent::Rule(color) => self.fill(element.bounds, *color),
            HeadingContent::Box(panel) => self.painted_panel(element.bounds, panel),
            HeadingContent::Drawing(shapes) => self.shapes(shapes),
        }
    }

    fn shapes(&mut self, shapes: &'a [crate::paint::Shape]) -> Result<()> {
        for shape in shapes {
            let alone = shape.opacity == 1. && shape.blend == crate::paint::Blend::Normal;
            if !alone {
                let group = Group { opacity: shape.opacity, blend: shape.blend, ..Group::new(Owner::Decoration) };
                (self.send)(Command::Push(group))?;
            }
            (self.send)(Command::Shape(shape))?;
            if !alone {
                (self.send)(Command::Pop)?;
            }
        }
        Ok(())
    }

    /// Open the groups that put an element on the page as its design says.
    /// Returns how many of them to close.
    fn effect(&mut self, effect: Option<&'a crate::paint::Effect>, bounds: Rect) -> Result<usize> {
        let Some(e) = effect else { return Ok(0) };
        let mut open = 0;
        if !e.is_flat() {
            (self.send)(Command::Push(Group { opacity: e.opacity, blend: e.blend, ..Group::new(Owner::Effect(e)) }))?;
            open += 1;
        }
        if e.turn != 0. {
            (self.send)(Command::Push(Group { transform: e.rotation(bounds), ..Group::new(Owner::Decoration) }))?;
            open += 1;
        }
        Ok(open)
    }
    /// A design text ends at the edge of its box when it asks for that.
    fn cut(&mut self, clip: bool, bounds: Rect) -> Result<usize> {
        if clip {
            (self.send)(Command::Push(Group { clip: Some(bounds), ..Group::new(Owner::TextCut) }))?;
        }
        Ok(clip.into())
    }
    fn close(&mut self, groups: usize) -> Result<()> {
        (0..groups).try_for_each(|_| (self.send)(Command::Pop))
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
            let open = self.effect(element.effect.as_deref(), element.bounds)?;
            match &element.content {
                HeadingContent::Text { lines, panel, clip, .. } => {
                    if let Some(panel) = panel {
                        self.painted_panel(element.bounds, panel)?;
                    }
                    let open = self.cut(*clip, element.bounds)?;
                    for line in lines.clone() {
                        self.text(&f.lines[line], Some(LineId { location, line }), mapping)?;
                    }
                    self.close(open)?;
                }
                HeadingContent::Image(img) => self.image(img, mapping)?,
                HeadingContent::Rule(color) => self.fill(element.bounds, *color)?,
                HeadingContent::Box(panel) => self.painted_panel(element.bounds, panel)?,
                HeadingContent::Drawing(shapes) => self.shapes(shapes)?,
            }
            self.close(open)?;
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
            self.painted_panel(frame.backing, &frame.paint)?;
            for &(area, color) in frame.highlights.iter().chain(frame.column_rules()) {
                self.fill(area, color)?;
            }
            if let Some((area, paint)) = &frame.stripe {
                self.painted_panel(*area, paint)?;
            }
            if let Some(tab) = &frame.label {
                if let Some((r, c)) = tab.rule {
                    self.fill(r, c)?;
                }
                if let Some(paint) = &tab.paint {
                    self.painted_panel(tab.bounds, paint)?;
                }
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
            Some(Object::Image(img)) => {
                self.image(img, mapping)?;
                self.labels(img, mapping)?;
            }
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
                let open = self.effect(element.effect.as_deref(), element.bounds)?;
                match &element.content {
                    PartContent::Text { lines, clip, .. } => {
                        if let Some(panel) = &element.panel {
                            self.painted_panel(element.bounds, panel)?;
                        }
                        let open = self.cut(*clip, element.bounds)?;
                        for placed in &design.lines[lines.clone()] {
                            self.text(placed, row, mapping)?;
                        }
                        self.close(open)?;
                    }
                    PartContent::Box(ink) | PartContent::Rule(ink) => self.fill(element.bounds, *ink)?,
                    PartContent::Panel(panel) => self.painted_panel(element.bounds, panel)?,
                    PartContent::Drawing(shapes) => self.shapes(shapes)?,
                    PartContent::Image(image) => {
                        (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
                        self.poster(image)?;
                        (self.send)(Command::Pop)?;
                    }
                }
                self.close(open)?;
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
    /// A frame of a composed page with its box, its story and its marks.
    fn composed(&mut self, page: &'a crate::Page, frame: &'a crate::vdt::ComposedFrame) -> Result<()> {
        self.panel(frame)?;
        self.story(page, frame)
    }
    fn story(&mut self, page: &'a crate::Page, frame: &'a crate::vdt::ComposedFrame) -> Result<()> {
        let (owner, original, by) = if frame.facing.is_some() {
            self.view.frame_owner(page.index, &frame.name).ok_or(Error::InvalidPosition)?
        } else {
            (page, frame, Transform::IDENTITY)
        };
        for fragment in original.fragments.clone() {
            let address = frame.facing.is_none().then_some(Location { page: page.index, fragment });
            self.paint_fragment(&owner.fragments[fragment], address, by)?;
        }
        if !original.marks.is_empty() {
            let mut group = Group::new(Owner::Decoration);
            let mapping = original.content_transform.then(by);
            group.transform = mapping;
            (self.send)(Command::Push(group))?;
            for line in original.marks.iter() {
                self.text(line, None, mapping)?
            }
            (self.send)(Command::Pop)?;
        }
        Ok(())
    }
    /// The decoration of a page template under or over its frames.
    fn template(&mut self, page: &'a crate::Page, over: bool) -> Result<()> {
        for element in page.running.iter().filter(|e| e.source.is_template(over)) {
            for i in element.decorations.clone() {
                self.decoration(i, &page.decorations[i], Some(element))?;
            }
        }
        Ok(())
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
            Decoration::Drawing(shapes) => crate::paint::area(shapes),
        };
        let effect = design.and_then(|e| e.effect.as_deref());
        // A turned element covers other places than its box.
        let bounds = effect.map_or(bounds, |e| e.rotation(design.map_or(bounds, |d| d.bounds)).bounds(bounds));
        let clip = design.filter(|e| e.clip).map(|e| e.bounds);
        if !self.visible.intersects(bounds) || clip.is_some_and(|r| !self.visible.intersects(r)) {
            return Ok(());
        }
        let owner = design
            .filter(|e| e.content.is_some() || e.href.is_some())
            .map_or(Owner::Decoration, |e| Owner::SectionElement(e, index));
        let mut group = Group::new(owner);
        group.clip = clip;
        (self.send)(Command::Push(group))?;
        let open = self.effect(effect, design.map_or(bounds, |d| d.bounds))?;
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
            Decoration::Drawing(shapes) => self.shapes(shapes)?,
        }
        self.close(open)?;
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
        visit: impl FnMut(Command<'a>) -> Result<()>,
    ) -> Result<()> {
        self.paint_for(Medium::Screen, page, region, visit)
    }

    /// The words on a picture, on the axes that hold the picture.
    #[cfg(feature = "publication")]
    pub(crate) fn paint_labels<'a>(
        &'a self,
        image: &'a crate::vdt::Image,
        mut visit: impl FnMut(Command<'a>) -> Result<()>,
    ) -> Result<()> {
        let Some(area) = image.labels.as_ref().and_then(|l| l.paint_bounds(image.bounds.origin())) else {
            return Ok(());
        };
        let links = LinkLook::read(&self.styles().settings, Medium::Screen);
        Stream { view: self, visible: area, links, logical: false, send: &mut visit }.labels(image, Transform::IDENTITY)
    }

    /// What a frame of a composed page holds, without its box, cut at the
    /// edge of the sheet.
    #[cfg(feature = "publication")]
    pub(crate) fn paint_story<'a>(
        &'a self,
        page: usize,
        frame: &'a crate::vdt::ComposedFrame,
        mut visit: impl FnMut(Command<'a>) -> Result<()>,
    ) -> Result<()> {
        let p = self.page(page).ok_or(Error::InvalidPosition)?;
        let mut group = Group::new(Owner::Page(page));
        group.clip = Some(p.bounds);
        visit(Command::Push(group))?;
        let links = LinkLook::read(&self.styles().settings, Medium::Screen);
        let mut stream = Stream { view: self, visible: p.bounds, links, logical: false, send: &mut visit };
        if let Some(panel) = &frame.panel {
            stream.lettering(frame, panel)?;
        }
        stream.story(p, frame)?;
        visit(Command::Pop)
    }

    /// [Self::paint] with the look that the links have in one output.
    pub fn paint_for<'a>(
        &'a self,
        medium: Medium,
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
        let mut stream = Stream {
            view: self,
            visible,
            links: LinkLook::read(&self.styles().settings, medium),
            logical: medium == Medium::Pdf,
            send: &mut visit,
        };
        if p.cut_lines.is_some() {
            let mut group = Group::new(Owner::Bleed);
            group.clip = Some(p.bleed);
            (stream.send)(Command::Push(group))?;
        }
        stream.fill(p.bleed, p.background)?;
        // The rules of the columns and the parts sit below the body, and those
        // of the notes over it, clear of the design of an opener. Running
        // boxes and images instead follow the authored stacking order.
        // The design of a part is under its title, all of it.
        let part = |i: usize| matches!(p.decoration_sources.get(i), Some(crate::vdt::DecorationSource::Part(_)));
        let note = |i: usize| matches!(p.decoration_sources.get(i), Some(crate::vdt::DecorationSource::NoteRule));
        for (i, d) in p.decorations.iter().enumerate() {
            if part(i) || matches!(d, Decoration::Fill(..)) && !note(i) && p.running_at(i).is_none() {
                stream.decoration(i, d, None)?;
            }
        }
        if let Some(sheet) = &p.composed {
            // The decoration of the template goes between the frames behind
            // the page and the others, or over them all.
            let mut under = Some(false);
            for &index in sheet.paint_order.iter() {
                let frame = &sheet.frames[index];
                if frame.layer >= 0.
                    && let Some(over) = under.take()
                {
                    stream.template(p, over)?;
                }
                stream.composed(p, frame)?;
            }
            if let Some(over) = under {
                stream.template(p, over)?;
            }
            stream.template(p, true)?;
            for fragment in p.sheet_notes() {
                stream.fragment(&p.fragments[fragment], Location { page, fragment })?;
            }
        } else {
            for (fragment, f) in p.fragments.iter().enumerate() {
                stream.fragment(f, Location { page, fragment })?;
            }
        }
        for (i, d) in p.decorations.iter().enumerate().filter(|(i, _)| note(*i)) {
            stream.decoration(i, d, None)?;
        }
        for (i, d) in p.decorations.iter().enumerate() {
            let element = p.running_at(i);
            if element.is_some_and(|e| matches!(e.source, crate::vdt::DecorationSource::Template { .. })) {
                continue;
            }
            if element.is_some() || !matches!(d, Decoration::Fill(..)) && !part(i) {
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
