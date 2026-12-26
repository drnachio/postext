//! Pictures and text boxes of a run.
use super::{Block, Diagnostic, Item, Node, Picture, REL, Result, story::Reader, w};
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";

impl Reader<'_, '_> {
    pub(super) fn drawing(&mut self, n: Node<'_, '_>, items: &mut Vec<Item>, depth: usize) -> Result<()> {
        if let Some(boxes) = n.descendants().find(|c| w(*c, "txbxContent")) {
            let mut blocks: Vec<Block> = vec![];
            let outer = self.out.review.contain();
            self.blocks(boxes, &mut blocks, depth + 1)?;
            self.out.review.container = outer;
            items.push(Item::Box(blocks));
            return Ok(());
        }
        let Some(blip) = n.descendants().find(|c| c.has_tag_name((DRAWING, "blip"))) else {
            return Ok(());
        };
        let Some(link) = blip
            .attribute((REL, "embed"))
            .and_then(|id| self.links.get(id))
            .filter(|l| l.kind == "image" && !l.external)
        else {
            self.out.diagnostics.push(Diagnostic::warning("docxExternalImage", "no internal picture relationship"));
            return Ok(());
        };
        let props = n.descendants().find(|c| c.has_tag_name((WP, "docPr")));
        let ext = n.descendants().find(|c| c.has_tag_name((WP, "extent")));
        let dimension = |key: &str| ext.and_then(|e| e.attribute(key)).and_then(|v| v.parse::<u64>().ok());
        let index = self.out.pictures.len();
        let id = props.and_then(|p| p.attribute("name")).unwrap_or_default().into();
        let alt = props
            .and_then(|p| p.attribute("descr").or_else(|| p.attribute("title")))
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let bytes = self.parts.image(&link.target)?;
        self.out.pictures.push(Picture {
            id,
            path: link.target.clone(),
            alt,
            width: dimension("cx"),
            height: dimension("cy"),
            bytes,
            caption: None,
        });
        items.push(Item::Picture(index));
        Ok(())
    }
}
