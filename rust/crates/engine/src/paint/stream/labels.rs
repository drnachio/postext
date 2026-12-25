//! The words on a picture: every leader first, then each label with its
//! plate and the outline of its letters.
use super::{Command, Group, Owner, Stream};
use crate::{Result, Transform, vdt::Image};

impl<'a> Stream<'a, '_> {
    pub(super) fn labels(&mut self, img: &'a Image, mapping: Transform) -> Result<()> {
        let Some(labels) = img.labels.as_deref() else { return Ok(()) };
        let origin = img.bounds.origin();
        if labels.items.iter().any(|l| !l.leader.is_empty()) {
            let mut group = Group::new(Owner::Decoration);
            group.transform = Transform::translation(origin);
            (self.send)(Command::Push(group))?;
            for label in labels.items.iter() {
                self.shapes(&label.leader)?;
            }
            (self.send)(Command::Pop)?;
        }
        for label in labels.items.iter() {
            let mut group = Group::new(Owner::PictureLabel(labels, label));
            group.transform = label.placement(origin);
            let mapping = group.transform.then(mapping);
            if !self.visible.intersects(mapping.bounds(label.own_paint_bounds())) {
                continue;
            }
            (self.send)(Command::Push(group))?;
            if let Some((area, paint)) = &label.plate {
                (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
                self.painted_panel(*area, paint)?;
                (self.send)(Command::Pop)?;
            }
            if let Some((color, width)) = label.halo {
                (self.send)(Command::Push(Group::new(Owner::Decoration)))?;
                for placed in label.lines.iter() {
                    for run in placed.line.runs.iter().filter(|r| r.chip.is_none() && r.equation.is_none()) {
                        self.halo(placed, run, color, 2. * width)?;
                    }
                }
                (self.send)(Command::Pop)?;
            }
            for placed in label.lines.iter() {
                self.text(placed, None, mapping)?;
            }
            (self.send)(Command::Pop)?;
        }
        Ok(())
    }
}
