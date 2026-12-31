//! Physical book structure. Object numbers follow the 1.x traversal
//! order. ZIP entries follow the reading sequence, independently of
//! hash table iteration and the thread scheduling of layout.
use super::{
    Ids, defaults,
    geometry::{Guides, Space},
    markup::{Attr, HEAD, N, PKG, part},
    sections::{self, Source, Target},
};
use crate::{
    CancellationToken, Result,
    publication::{container::Container, idml::MIMETYPE},
};
use std::fmt::Write;

pub(super) struct Part {
    pub id: String,
    pub xml: String,
}

pub(super) struct Page {
    pub space: Space,
    pub label: Option<String>,
    pub recto: bool,
    pub guides: Guides,
    pub master: Option<String>,
    pub items: String,
    /// Bytes of the items that go below those of both pages of a spread.
    pub under: usize,
}
impl Page {
    fn markup(&self, out: &mut String, n: usize) {
        let s = self.space;
        let origin = s.origin();
        let fallback = (n + 1).to_string();
        let label = self.label.as_deref().unwrap_or(&fallback);
        let master = self.master.as_deref().unwrap_or("n");
        write!(out,r#"<Page Self="pg{n}" Name="{}" AppliedMaster="{master}" GeometricBounds="0 0 {} {}" ItemTransform="1 0 0 1 {} {}" OverrideList="" TabOrder="" GridStartingPoint="TopOutside" UseMasterGrid="true">"#,Attr(label),N(s.height),N(s.width),N(origin.x),N(origin.y)).expect("String writer");
        out.push_str(&self.guides.xml(s.width, s.margins.unwrap_or_default()));
        out.push_str("</Page>");
    }
}
#[derive(Default)]
pub(super) struct Book {
    pub facing: bool,
    pub right_bound: bool,
    pub kinsoku: std::collections::BTreeSet<&'static str>,
    pub pages: Vec<Page>,
    pub stories: Vec<Part>,
    pub masters: Vec<Part>,
    pub variables: String,
    pub layers: String,
}
pub(super) struct Resources {
    pub graphic: String,
    pub fonts: String,
    pub styles: String,
    pub limit: usize,
}
struct Spread {
    id: String,
    start: usize,
    end: usize,
}

impl Book {
    fn preferences(&self) -> String {
        let first = self.pages[0].space;
        let b = N(first.trim.x * first.k);
        let mut out = part("Preferences");
        let binding = if self.right_bound { "RightToLeft" } else { "LeftToRight" };
        write!(out,r#"<DocumentPreference PageHeight="{}" PageWidth="{}" PagesPerDocument="1" FacingPages="{}" DocumentBleedTopOffset="{b}" DocumentBleedBottomOffset="{b}" DocumentBleedInsideOrLeftOffset="{b}" DocumentBleedOutsideOrRightOffset="{b}" DocumentBleedUniformSize="true" PageBinding="{binding}" AllowPageShuffle="false" OverprintBlack="true" ColumnDirection="Horizontal" Intent="PrintIntent"/>"#,N(first.height),N(first.width),self.facing).expect("String writer");
        if let Some(m) = first.margins {
            out.push_str(r#"<MarginPreference ColumnCount="1" ColumnGutter="12""#);
            m.attrs(&mut out);
            out.push_str(r#" ColumnDirection="Horizontal"/>"#);
        }
        out.push_str(defaults::VIEW);
        out
    }
    fn empty_master(&self) -> Part {
        let first = self.pages[0].space;
        let mut xml = part("MasterSpread");
        write!(xml,r#"<MasterSpread Self="umaster" ItemTransform="1 0 0 1 0 0" Name="A-Master" NamePrefix="A" BaseName="Master" ShowMasterItems="true" PageCount="1" OverriddenPageItemProps="" PrimaryTextFrame="n"><Page Self="umasterp" Name="A" AppliedMaster="n" GeometricBounds="0 0 {} {}" ItemTransform="1 0 0 1 0 {}" MasterPageTransform="1 0 0 1 0 0">"#,N(first.height),N(first.width),N(-first.height/2.)).expect("String writer");
        xml.push_str(&Guides::default().xml(first.width, Default::default()));
        xml.push_str("</Page></MasterSpread></idPkg:MasterSpread>");
        Part { id: "umaster".into(), xml }
    }
    fn spreads(&self, ids: &mut Ids) -> Vec<Spread> {
        let mut groups = Vec::new();
        let mut start = 0;
        while start < self.pages.len() {
            let pair = self.facing && !self.pages[start].recto && self.pages.get(start + 1).is_some_and(|p| p.recto);
            let end = start + if pair { 2 } else { 1 };
            groups.push(Spread { id: ids.next(), start, end });
            start = end;
        }
        groups
    }
    fn spread(&mut self, index: usize, group: &Spread) -> Result<String> {
        let pages = &mut self.pages[group.start..group.end];
        let h = pages.iter().map(|p| p.space.height).fold(0., f64::max);
        let binding = pages.iter().filter(|p| p.space.left).count();
        let mut out = part("Spread");
        write!(out,r#"<Spread Self="{}" PageTransitionType="None" ShowMasterItems="true" PageCount="{}" BindingLocation="{binding}" AllowPageShuffle="false" ItemTransform="1 0 0 1 0 {}" FlattenerOverride="Default">"#,group.id,pages.len(),N(index as f64*(h+36.))).expect("String writer");
        for (i, p) in pages.iter().enumerate() {
            p.markup(&mut out, group.start + i)
        }
        // The sheet buffers are consumed here. A placed graphic can
        // occupy several MiB, so keep the first sheet's allocation while
        // adding the header and (for facing pages) the adjacent sheet.
        const END: &str = "</Spread></idPkg:Spread>";
        let mut items = std::mem::take(&mut pages[0].items);
        let extra = pages[1..]
            .iter()
            .try_fold(out.len() + END.len(), |n, page| n.checked_add(page.items.len()))
            .ok_or(crate::Error::Limit("IDML spread"))?;
        items.try_reserve_exact(extra).map_err(|_| crate::Error::Limit("IDML spread"))?;
        let mut below = pages[0].under;
        items.insert_str(0, &out);
        below += out.len();
        for p in &mut pages[1..] {
            let own = std::mem::take(&mut p.items);
            let (under, over) = own.split_at(p.under);
            if !under.is_empty() {
                items.insert_str(below, under);
                below += under.len();
            }
            items.push_str(over);
        }
        items.push_str(END);
        Ok(items)
    }
    fn map(&self, title: &str, ids: &mut Ids, groups: &[Spread], links: &[(Source, Target)]) -> String {
        let mut out = String::from(HEAD);
        out.push_str(
            "<?aid style=\"50\" type=\"document\" readerVersion=\"6.0\" featureSet=\"257\" product=\"8.0(370)\" ?>\n",
        );
        write!(out, r#"<Document {PKG} Self="d" StoryList=""#).expect("String writer");
        for (i, s) in self.stories.iter().enumerate() {
            if i > 0 {
                out.push(' ')
            }
            out.push_str(&s.id)
        }
        write!(out,r#"" Name="{}" ZeroPoint="0 0" ActiveLayer="ulayer" CMYKProfile="$ID/" RGBProfile="$ID/" SolidColorIntent="UseColorSettings" AfterBlendingIntent="UseColorSettings" DefaultImageIntent="UseColorSettings" RGBPolicy="PreserveEmbeddedProfiles" CMYKPolicy="CombinationOfPreserveAndSafeCmyk" AccurateLABSpots="false">"#,Attr(title)).expect("String writer");
        out.push_str(defaults::RESOURCES);
        // Declare the built-in sets before styles. A paragraph reference
        // on its own is discarded when a non-Japanese installation opens it.
        for name in &self.kinsoku {
            write!(out, r#"<KinsokuTable Self="KinsokuTable/$ID/k{name}Name" Name="$ID/k{name}Name"/>"#)
                .expect("String writer");
        }
        out.push_str(defaults::STYLE_RESOURCES);
        out.push_str(&self.variables);
        out.push_str(r#"<Layer Self="ulayer" Name="Postext" Visible="true" Locked="false" IgnoreWrap="false" ShowGuides="true" LockGuides="false" UI="true" Expendable="true" Printable="true"><Properties><LayerColor type="enumeration">LightBlue</LayerColor></Properties></Layer>"#);
        out.push_str(&self.layers);
        for m in &self.masters {
            write!(out, r#"<idPkg:MasterSpread src="MasterSpreads/MasterSpread_{}.xml"/>"#, m.id)
                .expect("String writer")
        }
        for s in groups {
            write!(out, r#"<idPkg:Spread src="Spreads/Spread_{}.xml"/>"#, s.id).expect("String writer")
        }
        out.push_str(&sections::sections(ids, &self.pages));
        out.push_str(defaults::BACKING);
        for s in &self.stories {
            write!(out, r#"<idPkg:Story src="Stories/Story_{}.xml"/>"#, s.id).expect("String writer")
        }
        out.push_str(&sections::links(ids, links, self.pages.len()));
        out.push_str("</Document>");
        out
    }

    pub fn package(
        mut self,
        title: &str,
        ids: &mut Ids,
        links: &[(Source, Target)],
        resources: Resources,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>> {
        cancel.check()?;
        if self.pages.is_empty() {
            return Err(crate::Error::Export("IDML requires at least one composed page".into()));
        }
        if self.masters.is_empty() {
            self.masters.push(self.empty_master())
        }
        let groups = self.spreads(ids);
        let mut zip = Container::new(resources.limit)?;
        zip.add("mimetype", MIMETYPE, 0)?;
        zip.add("designmap.xml", self.map(title, ids, &groups, links), 6)?;
        zip.add("META-INF/container.xml",format!(r#"{HEAD}<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="designmap.xml" media-type="text/xml"/></rootfiles></container>"#),6)?;
        zip.add("Resources/Graphic.xml", resources.graphic, 6)?;
        zip.add("Resources/Fonts.xml", resources.fonts, 6)?;
        zip.add("Resources/Styles.xml", resources.styles, 6)?;
        zip.add("Resources/Preferences.xml", self.preferences(), 6)?;
        for m in self.masters.drain(..) {
            cancel.check()?;
            zip.add(&format!("MasterSpreads/MasterSpread_{}.xml", m.id), m.xml, 6)?;
        }
        for (index, s) in groups.iter().enumerate() {
            cancel.check()?;
            zip.add(&format!("Spreads/Spread_{}.xml", s.id), self.spread(index, s)?, 6)?;
        }
        for s in self.stories {
            cancel.check()?;
            zip.add(&format!("Stories/Story_{}.xml", s.id), s.xml, 6)?;
        }
        zip.add("XML/BackingStory.xml", part("BackingStory") + defaults::EMPTY_STORY, 6)?;
        zip.finish(cancel)
    }
}
