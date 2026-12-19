//! Each form owns its immediate resources. In particular a mask must
//! never indirectly reference the state that activates the mask itself.
use super::super::{
    ColorSpace,
    file::{File, Num, Ref},
};
use crate::{Rect, Result};
use std::{collections::BTreeMap, fmt::Write};

#[derive(Default)]
pub(super) struct Form {
    pub data: String,
    objects: Vec<Ref>,
    shadings: Vec<Ref>,
    states: BTreeMap<String, usize>,
    pub fonts: BTreeMap<usize, Ref>,
}

impl Form {
    pub fn state(&mut self, fields: String) -> Result<()> {
        if !fields.is_empty() {
            let index = self.states.len();
            let id = self.states.entry(fields).or_insert(index);
            writeln!(self.data, "/G{id} gs")?;
        }
        Ok(())
    }
    pub fn place(&mut self, reference: Ref) -> Result<()> {
        writeln!(self.data, "/X{} Do", self.objects.len())?;
        self.objects.push(reference);
        Ok(())
    }
    pub fn shade(&mut self, reference: Ref) -> Result<()> {
        writeln!(self.data, "/H{} sh", self.shadings.len())?;
        self.shadings.push(reference);
        Ok(())
    }
    pub fn finish(self, file: &mut File, colors: Ref, bounds: Rect, group: Option<ColorSpace>) -> Result<Ref> {
        let [x, y, x1, y1] = [bounds.x, bounds.y, bounds.right(), bounds.bottom()].map(Num);
        let mut fields =
            format!("/Type /XObject /Subtype /Form /BBox [{x} {y} {x1} {y1}] /Resources << /ColorSpace {colors}");
        for (kind, name, entries) in [("XObject", "X", self.objects), ("Shading", "H", self.shadings)] {
            if entries.is_empty() {
                continue;
            }
            write!(fields, " /{kind} <<")?;
            for (i, id) in entries.iter().enumerate() {
                write!(fields, " /{name}{i} {id}")?
            }
            fields.push_str(" >>");
        }
        if !self.fonts.is_empty() {
            fields.push_str(" /Font <<");
            for (index, font) in self.fonts {
                write!(fields, " /F{index} {font}")?;
            }
            fields.push_str(" >>");
        }
        if !self.states.is_empty() {
            fields.push_str(" /ExtGState <<");
            for (keys, id) in self.states {
                let state = file.add(&format!("<< /Type /ExtGState {keys} >>"))?;
                write!(fields, " /G{id} {state}")?;
            }
            fields.push_str(" >>");
        }
        fields.push_str(" >>");
        if let Some(space) = group {
            write!(fields, " /Group << /S /Transparency /I true /CS /{} >>", space.device())?;
        }
        file.stream(&fields, self.data.as_bytes(), true)
    }
}
