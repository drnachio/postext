//! Recognize a generated story by the paragraph styles which dominate it.
use super::*;
pub(super) enum Generated {
    Index,
    Contents,
}
impl Generated {
    pub fn kind(doc: &Document, t: &Thread<'_>) -> Option<Self> {
        let (mut index, mut toc, mut n) = (0, 0, 0);
        for p in t.paragraphs.iter() {
            if own_text(p).trim().is_empty() {
                continue;
            }
            n += 1;
            let name = p
                .paragraph_style
                .as_ref()
                .and_then(|k| doc.resources.styles.paragraph.get(k))
                .map(|s| s.name.to_lowercase())
                .unwrap_or_default();
            let word = |s: &str| name.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').any(|w| w == s);
            if word("toc")
                || ["contents", "contenido", "sommaire", "inhalt", "sommario"].iter().any(|w| name.contains(w))
            {
                toc += 1
            } else if word("index") || ["índice", "indice", "stichwort", "registro"].iter().any(|w| name.contains(w)) {
                index += 1
            }
        }
        if n >= 2 && index * 5 >= n * 3 && !doc.design.topics.is_empty() {
            Some(Self::Index)
        } else if n >= 2 && toc * 5 >= n * 3 {
            Some(Self::Contents)
        } else {
            None
        }
    }
    pub fn blocks(self, ctx: &mut Context<'_>, t: &Thread<'_>) -> Vec<Chunk> {
        let title = t.paragraphs.iter().map(|p| flat(&own_text(p))).find(|s| !s.is_empty()).unwrap_or_else(|| {
            match self {
                Self::Index => "Index",
                Self::Contents => "Contents",
            }
            .into()
        });
        let mut out = vec![Chunk {
            kind: Kind::Heading,
            level: 1,
            title: title.clone(),
            ..Chunk::block(format!("# {title} {{toc=\"false\"}}"))
        }];
        if matches!(self, Self::Contents) {
            out.push(Chunk::block(":::toc"));
            ctx.rep.add("generatedContents",Info,"A table of contents InDesign generated is replaced by Postext's own (:::toc), which follows the book's pages",Some(&title));
            return out;
        }
        let mut see = Vec::new();
        for t in ctx.doc.design.topics.values() {
            for x in &t.cross_references {
                if x.kind.to_ascii_lowercase().contains("also") {
                    continue;
                }
                if let Some(target) = ctx.doc.design.topics.get(&x.topic) {
                    see.push(format!(":index{{term=\"{}\" see=\"{}\"}}", ctx.index_term(t), ctx.index_term(target)))
                } else if let Some(s) = x.custom_text.as_deref().filter(|s| !s.is_empty()) {
                    ctx.rep.add(
                        "indexCustomReference",
                        Warning,
                        "An index cross-reference with custom text and no topic is left out",
                        Some(&format!("{}: {s}", t.name)),
                    )
                }
            }
        }
        if !see.is_empty() {
            out.push(Chunk::block(see.join("\n")))
        }
        out.push(Chunk::block(":::index"));
        ctx.rep.add("generatedIndex",Info,"The index story InDesign generated is replaced by Postext's own index (:::index), built from the marks in the text",Some(&title));
        out
    }
}
