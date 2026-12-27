//! The structure tree in the file: its elements, the markup of formulas and
//! the reverse index of marked content.
use super::super::{
    attachments,
    file::{File, Ref, name, refs, string},
    path,
    settings::{FormulaMarkup, Target},
};
use super::{Kid, Structure, Tags};
use crate::{CancellationToken, Result, math::Formula};
use std::{collections::BTreeMap, fmt::Write};

impl Tags {
    pub fn write(self, file: &mut File, target: Target, cancel: &CancellationToken) -> Result<Structure> {
        let mut files = BTreeMap::new();
        if self.nodes.is_empty() {
            return Ok(Structure { catalog: String::new(), files });
        }
        let root = file.reserve();
        let mut nodes = self.destinations;
        nodes.resize_with(self.nodes.len(), || file.reserve());
        let mut options = String::new();
        let ns = if target.ua == 2 {
            let new = file.add("<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) >>")?;
            let old = file.add("<< /Type /Namespace /NS (http://iso.org/pdf/ssn) >>")?;
            let math = if self.markup == FormulaMarkup::Structure {
                Some(file.add("<< /Type /Namespace /NS (http://www.w3.org/1998/Math/MathML) >>")?)
            } else {
                None
            };
            let space = math.map_or_else(String::new, |math| format!(" {math}"));
            write!(options, " /Namespaces [{new} {old}{space}]")?;
            Some((new, old, math))
        } else {
            None
        };
        for (i, node) in self.nodes.into_iter().enumerate() {
            cancel.check()?;
            let parent = node.parent.map_or(root, |p| nodes[p]);
            let mut s = format!("<< /Type /StructElem /S /{} /P {parent}{}", node.kind, node.attrs);
            if let Some(Some(f)) = self.figures.get(&i) {
                let bounds = path::bounds(f.rect, f.scale, f.height);
                write!(s, " /Pg {} /A << /O /Layout /BBox {bounds} /Placement /Block >>", f.page)?;
            }
            if let Some((new, old, _)) = ns {
                let space =
                    if matches!(node.kind, "BlockQuote" | "Code" | "TOC" | "TOCI" | "Reference") { old } else { new };
                write!(s, " /NS {space}")?;
            }
            let formula = self.formulas.get(&i);
            // The markup comes before the ink that it reads.
            let math = match (formula, ns) {
                (Some(formula), Some((_, _, Some(space)))) => Some(elements(file, formula, nodes[i], space)?),
                _ => None,
            };
            if let Some(formula) = formula.filter(|_| self.markup == FormulaMarkup::Associated) {
                let name = format!("formula-{}.mml", files.len() + 1);
                let spec = attachments::formula(file, &name, &formula.mathml())?;
                write!(s, " /AF [{spec}]")?;
                files.insert(name, spec);
            }
            if math.is_some() || !node.children.is_empty() {
                s.push_str(" /K [");
                if let Some(math) = math {
                    write!(s, " {math}")?
                }
                for kid in node.children {
                    match kid {
                        Kid::Element(n) => write!(s, " {}", nodes[n])?,
                        Kid::Content(p, id) => write!(s, " << /Type /MCR /Pg {p} /MCID {id} >>")?,
                        Kid::Object(p, id) => write!(s, " << /Type /OBJR /Pg {p} /Obj {id} >>")?,
                    }
                }
                s.push_str(" ]");
            }
            s.push_str(" >>");
            file.write(nodes[i], &s)?;
        }
        let mut numbers = Vec::with_capacity(self.content.len() + self.objects.len());
        for content in self.content {
            let parents = content.into_iter().map(|n| nodes[n]).collect::<Vec<_>>();
            numbers.push(file.add(&refs(&parents))?);
        }
        numbers.extend(self.objects.into_iter().map(|n| nodes[n]));
        let parent_tree = number_tree(file, &numbers)?;
        if !self.ids.is_empty() {
            let mut names = String::from("<< /Names [");
            for (name, node) in self.ids {
                write!(names, " {} {}", string(&name), nodes[node])?
            }
            names.push_str(" ] >>");
            write!(options, " /IDTree {}", file.add(&names)?)?;
        }
        file.write(
            root,
            &format!(
                "<< /Type /StructTreeRoot /K [{}] /ParentTree {parent_tree} /ParentTreeNextKey {}{options} >>",
                nodes[0],
                numbers.len()
            ),
        )?;
        Ok(Structure { catalog: format!(" /StructTreeRoot {root} /MarkInfo << /Marked true >>"), files })
    }
}
/// The presentation of a formula as elements of the MathML namespace. They
/// own no ink, so the text of a token is its replacement text.
fn elements(file: &mut File, formula: &Formula, parent: Ref, space: Ref) -> Result<Ref> {
    fn element(file: &mut File, node: &crate::math::Node, parent: Ref, space: Ref) -> Result<Ref> {
        let id = file.reserve();
        let kids = node.children().iter().map(|kid| element(file, kid, id, space)).collect::<Result<Vec<_>>>()?;
        let mut s = format!("<< /Type /StructElem /S /{} /P {parent} /NS {space}", node.name());
        if !kids.is_empty() {
            write!(s, " /K {}", refs(&kids))?
        }
        if matches!(node.name(), "mi" | "mn" | "mo" | "mtext" | "ms") {
            write!(s, " /ActualText {}", string(node.text()))?
        }
        let mut attrs = node.attributes().peekable();
        if attrs.peek().is_some() {
            write!(s, " /A << /O /NSO /NS {space}")?;
            attrs.try_for_each(|(key, value)| write!(s, " {} {}", name(key), string(value)))?;
            s.push_str(" >>")
        }
        s.push_str(" >>");
        file.write(id, &s)?;
        Ok(id)
    }
    let id = file.reserve();
    let root = element(file, formula.root(), id, space)?;
    let block =
        if formula.display() { format!(" /A << /O /NSO /NS {space} /display (block) >>") } else { String::new() };
    file.write(id, &format!("<< /Type /StructElem /S /math /P {parent} /NS {space} /K [{root}]{block} >>"))?;
    Ok(id)
}
/// Keep the reverse index bounded on books with thousands of pages.
fn number_tree(file: &mut File, entries: &[Ref]) -> Result<Ref> {
    const WIDTH: usize = 64;
    let mut level = Vec::new();
    for (i, chunk) in entries.chunks(WIDTH).enumerate() {
        let start = i * WIDTH;
        let end = start + chunk.len() - 1;
        let mut s = String::from("<< /Nums [");
        for (j, id) in chunk.iter().enumerate() {
            write!(s, " {} {id}", start + j)?
        }
        s.push_str(" ]");
        if entries.len() > WIDTH {
            write!(s, " /Limits [{start} {end}]")?
        }
        s.push_str(" >>");
        level.push((start, end, file.add(&s)?));
    }
    while level.len() > 1 {
        let mut next = Vec::new();
        for group in level.chunks(WIDTH) {
            let start = group[0].0;
            let end = group[group.len() - 1].1;
            let kids = refs(&group.iter().map(|g| g.2).collect::<Vec<_>>());
            let limits = if level.len() > WIDTH { format!(" /Limits [{start} {end}]") } else { String::new() };
            next.push((start, end, file.add(&format!("<< /Kids {kids}{limits} >>"))?))
        }
        level = next;
    }
    if let Some((_, _, id)) = level.pop() { Ok(id) } else { file.add("<< /Nums [] >>") }
}
