//! The page of a part, as its design prints it. The number and the title
//! are attributes of the fence, and the colours of the part hold until the
//! next one.
use super::{
    Block, BlockId, BlockKind, Piece, Result, Story, Track, Writer,
    group::Group,
    heading::{Body, Opens, Owner},
};
use crate::layout::heading_story::HeadingSource;

impl Writer<'_> {
    /// Writes a part that has a design. Returns the block after its fence.
    pub(super) fn part_scope(
        &mut self,
        s: &mut Story<'_>,
        track: &mut Track,
        id: BlockId,
        b: &Block,
        end: usize,
    ) -> Result<Option<usize>> {
        if !matches!(&b.kind, BlockKind::Begin(n) if n.as_ref() == "part") || s.nested() {
            return Ok(None);
        }
        let palette = b.attrs.get("palette").map_or("", String::as_str);
        self.tone = None;
        self.recolour(s, &[palette])?;
        if self.plain || super::group::silent(self, b, "part") {
            return Ok(None);
        }
        let tone = self.tone().clone();
        let source = HeadingSource {
            doc: s.source.document,
            chapters: &s.source.chapters,
            outline: &s.source.outline,
            styles: &tone,
            labels: None,
        };
        let Some(plan) = source.part(id)? else { return Ok(None) };
        self.band(s, id, Piece::Page([true; 2]))?;
        s.last_list = None;
        self.control("ptx:part", Some(b))?;
        s.groups.push(Group::plain(usize::MAX, s.boxes.len(), self.body.len()));
        self.places(track, id)?;
        let local = tone.part_body()?;
        let page = &local.page;
        let top = page.page_to_flow(page.trim()).bounds(page.content_area(0)).y;
        let ink = local.body.text.color;
        let body = Body { track, chapter: id.chapter, range: id.index + 1..end, ink, top };
        self.design(s, &Owner::Part(id, b), plan, Opens::Section, Some(body))?;
        self.close_group(s)?;
        Ok(Some(end + 1))
    }
}
