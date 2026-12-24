//! How the rows of a generated list keep together between two columns.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Rows {
    /// A row that breaks from its neighbours anywhere.
    Free,
    /// An entry in a group of an index. A break leaves at least `least`
    /// entries of the group on each side.
    Index { group: usize, least: u32 },
    /// A row in a kept block of a contents.
    Contents { group: usize, least: u32, part: ContentsRow },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ContentsRow {
    /// The row of a part right above the head of the block.
    Above,
    /// The head. It can open the block or follow the row of a part.
    Head,
    Entry,
    /// The row of a part between the entries.
    Division,
    /// The head again, for a column in which the block goes on.
    Repeat,
}

impl Rows {
    pub fn group(&self) -> usize {
        match *self {
            Self::Free => 0,
            Self::Index { group, .. } | Self::Contents { group, .. } => group,
        }
    }
    /// The rule of the head when it is set again.
    pub fn again(self) -> Self {
        match self {
            Self::Contents { group, least, .. } => Self::Contents { group, least, part: ContentsRow::Repeat },
            other => other,
        }
    }
    pub fn repeats(&self) -> bool {
        matches!(self, Self::Contents { part: ContentsRow::Repeat, .. })
    }
}
