use super::model::Parts;
impl Parts {
    pub(super) fn insert(&mut self, tag: &str, src: &str) {
        match tag {
            "Graphic" => self.graphic = Some(src.into()),
            "Fonts" => self.fonts = Some(src.into()),
            "Styles" => self.styles = Some(src.into()),
            "Preferences" => self.preferences = Some(src.into()),
            "Tags" => self.tags = Some(src.into()),
            "BackingStory" => self.backing_story = Some(src.into()),
            "MasterSpread" => self.master_spreads.push(src.into()),
            "Spread" => self.spreads.push(src.into()),
            "Story" => self.stories.push(src.into()),
            _ => {}
        }
    }
}
