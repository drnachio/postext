use super::super::xml::Node;
use super::{
    Anchor, AnchorPosition, Element, Graphic, GraphicKind, Item, ItemKind, Properties, State, TextFrame, TextPath, Wrap,
};
const EFFECTS: [&str; 9] = [
    "DropShadowSetting",
    "FeatherSetting",
    "InnerShadowSetting",
    "OuterGlowSetting",
    "InnerGlowSetting",
    "BevelAndEmbossSetting",
    "SatinSetting",
    "DirectionalFeatherSetting",
    "GradientFeatherSetting",
];
impl Anchor {
    fn read(el: &Element) -> Self {
        Self {
            position: match el.attr("AnchoredPosition") {
                Some("AboveLine") => AnchorPosition::AboveLine,
                Some("Anchored") => AnchorPosition::Anchored,
                _ => AnchorPosition::InlinePosition,
            },
            props: el.attrs.clone(),
        }
    }
}
impl Item {
    fn effect(&mut self, value: String) {
        if !self.effects.contains(&value) {
            self.effects.push(value)
        }
    }
    fn transparency(&mut self, el: &Element) {
        for source in [
            "TransparencySetting",
            "FillTransparencySetting",
            "StrokeTransparencySetting",
            "ContentTransparencySetting",
        ] {
            let Some(t) = el.child(source) else { continue };
            let blending = t.child("BlendingSetting");
            let opacity = blending.and_then(|b| b.number("Opacity")).unwrap_or(100.);
            if source == "TransparencySetting" {
                self.opacity = opacity;
                self.blend_mode =
                    blending.and_then(|b| b.nonempty("BlendMode")).filter(|s| *s != "Normal").map(String::from);
            } else if opacity < 100. {
                self.effect(format!("{} opacity", source.trim_end_matches("TransparencySetting")));
            }
            for key in EFFECTS {
                let Some(e) = t.child(key) else { continue };
                if e.nonempty("Mode").map_or_else(|| e.boolean("Applied") == Some(true), |v| v != "None") {
                    self.effect(key.trim_end_matches("Setting").into());
                }
            }
        }
    }
    pub(in super::super) fn read(mut el: Element, kind: ItemKind, depth: usize) -> Self {
        let mut item = Self {
            kind,
            element: el.local().into(),
            id: el.string("Self"),
            name: el.nonempty("Name").filter(|s| *s != "$ID/").map(String::from),
            transform: el.matrix("ItemTransform"),
            paths: el.paths(),
            layer: el.reference("ItemLayer"),
            visible: el.boolean("Visible") != Some(false),
            locked: el.boolean("Locked") == Some(true),
            nonprinting: el.boolean("Nonprinting") == Some(true),
            object_style: el.reference("AppliedObjectStyle"),
            content_type: el.nonempty("ContentType").map(String::from),
            overrides: el.reference("OverriddenMasterPageItem"),
            text_frame: (kind == ItemKind::TextFrame).then(|| Box::new(TextFrame::read(&el))),
            wrap: Wrap::read(&el).map(Box::new),
            anchored: el.child("AnchoredObjectSetting").map(Anchor::read).map(Box::new),
            opacity: 100.,
            alt_text: el
                .child("ObjectExportOption")
                .filter(|v| v.attr("AltTextSourceType") == Some("SourceCustom"))
                .and_then(|v| v.nonempty("CustomAltText"))
                .filter(|s| *s != "$ID/")
                .map(String::from),
            ..Default::default()
        };
        item.transparency(&el);
        let mut original = Element { attrs: std::mem::take(&mut el.attrs), ..Default::default() };
        for child in el.into_elements() {
            match child.local() {
                "Properties" | "TextFramePreference" => original.children.push(Node::Element(Box::new(child))),
                _ if depth > 64 => continue,
                "TextPath" => item.text_paths.push(TextPath { story: child.string("ParentStory"), props: child.attrs }),
                "State" => item.states.get_or_insert_default().push(State {
                    name: child.string("Name"),
                    active: child.boolean("Active") == Some(true),
                    items: child
                        .into_elements()
                        .filter_map(|c| {
                            let kind = ItemKind::parse(c.local())?;
                            Some(Self::read(c, kind, depth + 1))
                        })
                        .collect(),
                }),
                name => {
                    if let Some(media) = GraphicKind::parse(name) {
                        item.graphic.get_or_insert_with(|| Box::new(Graphic::read(child, media)));
                    } else if let Some(kind) = ItemKind::parse(name) {
                        item.children.push(Self::read(child, kind, depth + 1));
                    }
                }
            }
        }
        item.props = Properties::from_owned(original, true);
        item
    }
}
