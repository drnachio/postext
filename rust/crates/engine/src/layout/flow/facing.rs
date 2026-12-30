//! The paginator counts the pages of this book alone, and only asks for the
//! side of a page where a title may close its last column. After an odd number
//! of pages the count goes on from one more, so that the sides are the real ones.
use super::FlowCursor;
use postext_layout::paginate::*;

struct Shifted<'e, E>(&'e mut E);

fn own(turn: ColumnTurn) -> ColumnTurn {
    ColumnTurn { page: turn.page - 1, ..turn }
}

impl<E: ColumnEvents> ColumnEvents for Shifted<'_, E> {
    fn rewind(&mut self, event: HeadingRewind) {
        self.0.rewind(HeadingRewind { page: event.page - 1, ..event });
    }
    fn lines(&mut self, turn: ColumnTurn) -> Option<u32> {
        self.0.lines(own(turn))
    }
    fn height(&mut self, turn: ColumnTurn) -> Option<f64> {
        self.0.height(own(turn))
    }
    fn margins(&mut self, turn: ColumnTurn) -> Option<FlowMargins> {
        self.0.margins(own(turn))
    }
    fn joins(&mut self, turn: ColumnTurn, line: u32) -> Option<bool> {
        self.0.joins(own(turn), line)
    }
    fn beside(&mut self, turn: ColumnTurn, y: f64) -> Option<u32> {
        self.0.beside(own(turn), y)
    }
    fn headed(&self, turn: ColumnTurn) -> bool {
        self.0.headed(own(turn))
    }
    fn gives(&self, turn: ColumnTurn) -> bool {
        self.0.gives(own(turn))
    }
    fn room(&mut self, turn: ColumnTurn, cursor: &mut FlowCursor) -> f64 {
        cursor.page_index -= 1;
        let room = self.0.room(own(turn), cursor);
        cursor.page_index += 1;
        room
    }
    fn owed(&mut self, turn: ColumnTurn, end: (usize, u32)) -> f64 {
        self.0.owed(own(turn), end)
    }
    fn split(&mut self, turn: ColumnTurn, at: u32, remaining: u32) -> Option<u32> {
        self.0.split(own(turn), at, remaining)
    }
    fn placed(&mut self, part: ColumnPart) {
        self.0.placed(ColumnPart { page: part.page - 1, ..part });
    }
}

/// [paginate_by_column] in a book with `before` pages before its first one.
#[allow(clippy::too_many_arguments)]
pub(super) fn paginate(
    before: usize,
    blocks: FlowBlocks<'_>,
    pages: FlowPages,
    begins: FlowCursor,
    out: &mut FlowRunOutput,
    trial: FlowTrial<'_>,
    edges: FlowEdges<'_>,
    events: &mut impl ColumnEvents,
) {
    if !edges.facing || before.is_multiple_of(2) {
        paginate_by_column(blocks, pages, begins, out, trial, edges, events);
        return;
    }
    let frames: Vec<_> = trial.limits.frames.iter().map(|f| FlowFrame { page: f.page + 1, ..*f }).collect();
    let FlowTrial { limits, measure } = trial;
    let limits = FlowLimits { frames: &frames, ..limits };
    let trial = FlowTrial { limits, measure: &mut |index, room| measure(index, room) };
    let begins = FlowCursor { page_index: begins.page_index + 1, ..begins };
    paginate_by_column(blocks, pages, begins, out, trial, edges, &mut Shifted(events));
    out.slices_u32.as_chunks_mut::<SLICE_U32_STRIDE>().0.iter_mut().for_each(|slice| slice[2] -= 1);
    out.cursor.page_index -= 1;
}
