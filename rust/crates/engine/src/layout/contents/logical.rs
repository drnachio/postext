//! A contents before any page is known, for the formats that count their
//! own pages: its rows, the type of each, and no folios.
use super::{Format, Level, resources, selection};
use crate::{
    Block, BlockId, CancellationToken, Color, ParagraphStyle, Result,
    layout::{headings::HeadingSource, parts},
    markup::{Marks, Text},
    style::dim,
    vdt::ContentsEntry,
};

pub(crate) struct Row {
    pub entry: ContentsEntry,
    pub title: Text,
    /// The type of the words, and that of the number before them.
    pub style: ParagraphStyle,
    pub marker: ParagraphStyle,
    /// Where the row begins, the measure of the column of its number and
    /// the room between the two.
    pub indent: f64,
    pub width: f64,
    pub gap: f64,
    /// The box that the design of a part draws beside its name.
    pub mark: Option<Color>,
}

pub(crate) struct Listing {
    pub rows: Vec<Row>,
    pub folio: ParagraphStyle,
    pub subtitle: ParagraphStyle,
    /// How far a second line stands in from the title above it.
    pub inset: f64,
    pub leader: bool,
    /// The levels it lists.
    pub levels: Vec<u8>,
    /// The types of resource it lists instead.
    pub types: Vec<String>,
}

impl Listing {
    pub fn read(source: HeadingSource<'_>, id: BlockId, cancel: &CancellationToken) -> Result<Option<Self>> {
        let Some(b) = source.chapters.get(id.chapter).and_then(|c| c.block(id.index)) else { return Ok(None) };
        let settings = &source.doc.config()["toc"];
        let format = Format::new(settings, source.styles, &source.styles.body)?;
        let em = format.subtitle.text.size;
        let mut out = Self {
            rows: vec![],
            inset: dim(&settings["subtitle"]["indent"], source.styles.page.dpi, em, 0.),
            leader: settings["leader"]["enabled"] != false,
            levels: vec![],
            types: vec![],
            folio: format.label.clone(),
            subtitle: format.subtitle.clone(),
        };
        if let Some(types) = b.attrs.get("of").and_then(|v| resources::types(v)) {
            for row in resources::rows(source, b, &format, &types, cancel)? {
                let level = format.list(row.group)?;
                out.push(row.entry, row.text, level);
            }
            out.types = types.into_iter().map(str::to_owned).collect();
        } else {
            out.headings(source, b, &format, cancel)?;
        }
        Ok(Some(out))
    }

    fn headings(
        &mut self,
        source: HeadingSource<'_>,
        b: &Block,
        format: &Format<'_>,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let include = selection(b, format);
        self.levels.extend((1..=6).filter(|&n| include(n)));
        for target in source.outline.contents.iter().filter(|t| t.listed && include(t.level)) {
            cancel.check()?;
            let (entry, title) = target.resolve(source, format)?;
            if target.level > 0 {
                self.push(entry, title, format.entry(target.level, target.numbered)?);
                continue;
            }
            let block = source.chapters[target.id.chapter].block(target.id.index).expect("a part in the contents");
            let (words, mut style, mark) = parts::row_look(source, block, &entry)?;
            let margins = format.part()?;
            (style.before, style.after) = (margins.before, margins.after);
            let title = Text::labelled(&words, "", Marks::default(), Marks::default());
            let marker = style.clone();
            self.rows.push(Row { entry, title, style, marker, indent: 0., width: 0., gap: 0., mark });
        }
        Ok(())
    }

    fn push(&mut self, entry: ContentsEntry, title: Text, level: Level) {
        let Level { style, marker, width, gap, indent } = level;
        self.rows.push(Row { entry, title, style, marker, indent, width, gap, mark: None });
    }
}
