//! Dotted field names form a tree. The calculation order is a separate
//! dependency order on its leaves and can cross pages and parent groups.
use super::{File, Forms, Ref, refs, string};
use crate::{Diagnostic, Error, Result};
use std::collections::BTreeMap;
use std::fmt::Write;

struct Branch {
    id: Ref,
    parent: String,
    children: Vec<Ref>,
}
impl Forms {
    fn calculation_order(&self) -> Result<Vec<Ref>> {
        let mut result = vec![];
        if !self.actions {
            return Ok(result);
        }
        let mut state = BTreeMap::new();
        for field in &self.order {
            let mut work = vec![(field.as_str(), false)];
            while let Some((key, visited)) = work.pop() {
                let Some(f) = self.fields.get(key) else { continue };
                let Some(c) = &f.spec.calculation else { continue };
                if visited {
                    result.push(f.id);
                    state.insert(key, true);
                    continue;
                }
                match state.get(key) {
                    Some(true) => continue,
                    Some(false) => return Err(Error::Configuration("cyclic form calculation".into())),
                    None => (),
                }
                state.insert(key, false);
                work.push((key, true));
                for k in c.fields().into_iter().rev() {
                    work.push((k, false))
                }
            }
        }
        Ok(result)
    }
    pub fn write(self, file: &mut File, font: Ref, log: &mut Vec<Diagnostic>) -> Result<String> {
        if self.order.is_empty() {
            return Ok(String::new());
        }
        let mut root = vec![];
        let mut groups = BTreeMap::<String, Branch>::new();
        for key in &self.order {
            let field = &self.fields[key];
            let mut prefix = String::new();
            if key.len() > 16384 || key.split('.').count() > 64 {
                return Err(Error::Limit("form name"));
            }
            let mut parts = key.split('.').peekable();
            while let Some(part) = parts.next() {
                if part.is_empty() {
                    return Err(Error::Configuration(format!("empty component in field {key}")));
                }
                let path = if prefix.is_empty() { part.into() } else { format!("{prefix}.{part}") };
                let leaf = parts.peek().is_none();
                if !leaf && self.fields.contains_key(&path) {
                    return Err(Error::Configuration(format!("{path} used as both field and group")));
                }
                if !leaf && groups.contains_key(&path) {
                    prefix = path;
                    continue;
                }
                let id = if leaf { field.id } else { file.reserve() };
                let parent = if let Some(group) = groups.get_mut(&prefix) {
                    group.children.push(id);
                    format!(" /Parent {}", group.id)
                } else {
                    root.push(id);
                    String::new()
                };
                if leaf {
                    let actions = self.actions(field, log)?;
                    file.write(
                        id,
                        &format!(
                            "<< /T {}{parent} {}{actions} /Kids {} >>",
                            string(part),
                            field.head,
                            refs(&field.widgets)
                        ),
                    )?;
                } else {
                    groups.insert(path.clone(), Branch { id, parent, children: vec![] });
                }
                prefix = path;
            }
        }
        for (path, g) in groups {
            let part = path.rsplit('.').next().unwrap_or(&path);
            file.write(g.id, &format!("<< /T {}{} /Kids {} >>", string(part), g.parent, refs(&g.children)))?;
        }
        let mut dict = format!("<< /Fields {} /DR << /Font {font} >>", refs(&root));
        let order = self.calculation_order()?;
        if !order.is_empty() {
            write!(dict, " /CO {}", refs(&order))?
        }
        if self.refresh {
            dict.push_str(" /NeedAppearances true")
        }
        dict.push_str(" >>");
        let form = file.add(&dict)?;
        Ok(format!(" /AcroForm {form}"))
    }
}
