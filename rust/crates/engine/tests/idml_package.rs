#![cfg(feature = "publication")]
use postext_compress::{ZipEntryInput, zip};
use postext_engine::{
    CancellationToken,
    publication::idml::{Code, Limits, MIMETYPE, Package},
};

fn stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    zip(&entries
        .iter()
        .map(|(name, data)| ZipEntryInput { name: name.as_bytes(), data, level: 0, dos_time: 0, dos_date: 33 })
        .collect::<Vec<_>>())
}

const MAP: &[u8] = b"<Document/>";
const HOST: &[u8] = include_bytes!("../../../../packages/postext-idml/src/__fixtures__/reference.idml");

#[test]
fn reads_all_eight_reference_archives_in_memory() {
    let files = &[
        HOST,
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/anchored.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/book-flow.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/cjk-rtl.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/links-notes.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/magazine-pages.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/styles.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/tables.idml"),
    ];
    let (mut count, mut size) = (0, 0);
    for input in files {
        let pkg = Package::open(input).unwrap();
        assert_eq!(pkg.mimetype(), Some(MIMETYPE));
        assert!(pkg.text("./designmap.xml").unwrap().unwrap().contains("<Document"));
        for name in pkg.names() {
            assert!(pkg.contains(name));
            count += 1;
            size += pkg.bytes(name).unwrap().unwrap().len();
            if name.ends_with(".xml") {
                let xml = pkg.xml(name, Limits::default(), &CancellationToken::new()).unwrap().unwrap();
                assert!(!xml.root.local().is_empty());
            }
        }
    }
    assert_eq!((count, size), (159, 1834361));
}

#[test]
fn trailing_damage_is_checked_on_demand_and_never_partially_returned() {
    let large = "independent byte stream".repeat(9000);
    let mut raw = stored(&[("designmap.xml", MAP), ("Links/example.bin", large.as_bytes())]);
    let at = raw.windows(12).position(|w| w == b"independent ").unwrap();
    raw[at + large.len() - 1] ^= 1;
    let pkg = Package::open(&raw).unwrap();
    assert!(pkg.mimetype().is_none());
    assert_eq!(pkg.bytes("designmap.xml").unwrap().unwrap(), MAP);
    let err = pkg.bytes("Links\\example.bin").unwrap_err();
    assert_eq!(err.code, Code::Malformed);
    assert_eq!(err.part.as_deref(), Some("Links/example.bin"));
    assert!(pkg.bytes("Links/missing").unwrap().is_none());
}

#[test]
fn bounds_apply_before_inflation_and_cancellation_remains_distinct() {
    let token = CancellationToken::new();
    let data = stored(&[("designmap.xml", MAP), ("extra", b"1234")]);
    let small = Limits { max_total_bytes: MAP.len() + 4, max_part_bytes: MAP.len(), max_parts: 2, ..Limits::default() };
    assert!(Package::open_with(&data, small, &token).is_ok());
    for (limits, code) in [
        (Limits { max_parts: 1, ..small }, Code::TooManyParts),
        (Limits { max_total_bytes: MAP.len() + 3, ..small }, Code::TooLarge),
        (Limits { max_total_bytes: 0, ..small }, Code::TooLarge),
        (Limits { max_part_bytes: MAP.len() - 1, ..small }, Code::TooLarge),
        (Limits { max_archive_bytes: data.len() - 1, ..small }, Code::TooLarge),
    ] {
        assert_eq!(Package::open_with(&data, limits, &token).err().unwrap().code, code);
    }
    let pkg = Package::open(&data).unwrap();
    token.cancel();
    assert_eq!(Package::open_with(&data, small, &token).err().unwrap().code, Code::Cancelled);
    assert_eq!(pkg.bytes_with("extra", &token).unwrap_err().code, Code::Cancelled);
}

#[test]
fn relative_names_and_error_codes_are_unambiguous() {
    let mut indd = [0; 64];
    indd[..4].copy_from_slice(&[6, 6, 0xed, 0xf5]);
    assert_eq!(Package::open(&indd).err().unwrap().code, Code::Indd);
    assert_eq!(Package::open(b"text").err().unwrap().code, Code::NotZip);
    for bytes in [
        stored(&[("word/document.xml", MAP)]),
        stored(&[("mimetype", b"application/epub+zip"), ("designmap.xml", MAP)]),
    ] {
        assert_eq!(Package::open(&bytes).err().unwrap().code, Code::NotIdml)
    }
    let repeated = stored(&[("designmap.xml", MAP), ("./designmap.xml", MAP)]);
    assert_eq!(Package::open(&repeated).err().unwrap().code, Code::Malformed);
    let data = stored(&[("designmap.xml", b"\xef\xbb\xbf<Document/>"), ("Stories//./s.xml", b"abc"), ("../x", b"bad")]);
    let pkg = Package::open(&data).unwrap();
    assert_eq!(pkg.text("designmap.xml").unwrap().as_deref(), Some("<Document/>"));
    assert_eq!(pkg.names().collect::<Vec<_>>(), ["designmap.xml", "Stories/s.xml"]);
    for key in ["../x", "/x", "\\x", "./C:/a", "..\\x", "x\0", "folder/../x"] {
        assert!(!pkg.contains(key));
        assert_eq!(pkg.bytes(key).unwrap_err().code, Code::UnsafePath);
    }
    for end in 0..data.len() {
        assert!(Package::open(&data[..end]).is_err());
    }
}

fn parse(
    source: &str,
    limits: Limits,
) -> postext_engine::publication::idml::Result<postext_engine::publication::idml::xml::Part> {
    let bytes = stored(&[("designmap.xml", source.as_bytes())]);
    Package::open(&bytes)?.xml("designmap.xml", limits, &CancellationToken::new()).map(Option::unwrap)
}

#[test]
fn text_and_property_trees_keep_names_instructions_entities_and_whitespace() {
    use postext_engine::publication::idml::xml::Node;
    let data = r#"<?xml version="1.0"?><?aid product="21.6(57)"?>
        <!DOCTYPE idPkg:Story [<!ENTITY ext SYSTEM "file:///never">]>
        <idPkg:Story><Story Self="s&amp;&#x31;" Hidden="false"><Properties>
        <Width type="unit">12 pt</Width></Properties>
        <Content>  A&amp;&#65;&#x1f989;&ext;&unknown;&#0;<?ACE 4?>  </Content>
        <Content><![CDATA[<em>&lt;</em>]]></Content></Story></idPkg:Story>"#;
    let doc = parse(data, Limits::default()).unwrap();
    assert_eq!(doc.prolog.len(), 1);
    assert_eq!(doc.prolog[0].pi, "aid");
    assert_eq!(doc.prolog[0].data, "product=\"21.6(57)\"");
    assert_eq!(doc.root.name, "idPkg:Story");
    assert_eq!(doc.root.local(), "Story");
    let story = doc.root.child("Story").unwrap();
    assert_eq!(story.attr("Self"), Some("s&1"));
    assert_eq!(story.boolean("Hidden"), Some(false));
    assert_eq!(story.property("Width").unwrap().text(), "12 pt");
    let content = story.child("Content").unwrap();
    assert_eq!(content.text(), "  A&A🦉&ext;&unknown;&#0;  ");
    assert!(matches!(&content.children[1],Node::Instruction(op) if op.pi=="ACE" && op.data=="4"));
    assert_eq!(story.named("Content").nth(1).unwrap().text(), "<em>&lt;</em>");
    assert_eq!(
        doc.root.descendants().map(|e| e.local()).collect::<Vec<_>>(),
        ["Story", "Properties", "Width", "Content", "Content"]
    );
}

#[test]
fn interrupted_content_is_readable_and_pathological_parts_are_bounded() {
    let part = parse("<Story><Content>Kept</Content><Content>cut he", Limits::default()).unwrap();
    assert_eq!(part.root.text(), "Keptcut he");
    let part = parse("<Story><Range><Content>A</Story>", Limits::default()).unwrap();
    assert_eq!(part.root.text(), "A");
    for raw in ["no document", "", &"<Group>".repeat(10000), &"<".repeat(1_000_000)] {
        let error = parse(raw, Limits::default()).unwrap_err();
        assert_eq!(error.code, Code::Malformed);
        assert_eq!(error.part.as_deref(), Some("designmap.xml"));
    }
    let limit = Limits { max_depth: 1, ..Limits::default() };
    assert_eq!(parse("<Document><Spread></Spread></Document>", limit).unwrap_err().code, Code::Malformed);
    let limit = Limits { max_nodes: 2, ..Limits::default() };
    assert_eq!(parse("<Document><Page/><Page/></Document>", limit).unwrap_err().code, Code::TooLarge);
    let nested = format!("{}x{}", "<A>".repeat(256), "</A>".repeat(256));
    assert_eq!(parse(&nested, Limits::default()).unwrap().root.text(), "x");
}

#[test]
fn design_map_preserves_source_order_and_rejects_escaping_parts() {
    use postext_engine::publication::idml::design::language_tag;
    let cancel = CancellationToken::new();
    let limits = Limits::default();
    let pkg = Package::open(HOST).unwrap();
    let design = pkg.design_map(limits, &cancel).unwrap();
    assert_eq!(design.languages.len(), 61);
    assert_eq!(design.parts.stories.len(), 18);
    assert_eq!(language_tag("Language/$ID/English%3a%20UK").as_deref(), Some("en-GB"));
    assert_eq!(language_tag("pt_BR_2009").as_deref(), Some("pt-BR"));
    assert_eq!(language_tag("Spanish: Unlisted").as_deref(), Some("es"));
    assert_eq!(language_tag("new_dictionary"), None);
    let (resources, warnings) = pkg.resources(&design.parts, limits, &cancel).unwrap();
    assert!(warnings.is_empty());
    assert!(!resources.fonts.is_empty());
    assert!(!resources.swatches.is_empty());
    assert_eq!(pkg.design_map(Limits { max_nodes: 2, ..limits }, &cancel).unwrap_err().code, Code::TooLarge);
    let bytes = stored(&[("designmap.xml", br#"<Document><idPkg:Story src="../hidden.xml"/></Document>"#)]);
    assert_eq!(Package::open(&bytes).unwrap().design_map(limits, &cancel).unwrap_err().code, Code::UnsafePath);
    let bytes = stored(&[("designmap.xml", br#"<Document><idPkg:Graphic src="absent.xml"/></Document>"#)]);
    let pkg = Package::open(&bytes).unwrap();
    let design = pkg.design_map(limits, &cancel).unwrap();
    let (_, warnings) = pkg.resources(&design.parts, limits, &cancel).unwrap();
    assert_eq!(warnings.len(), 4);
    assert_eq!(warnings[0].part.as_deref(), Some("absent.xml"));
    assert!(warnings.iter().all(|w| w.code == "missingResource"));
}

#[test]
fn inherited_values_from_named_groups_survive_cycles_and_duplicate_ids() {
    use postext_engine::publication::idml::resources::{ColorModel, ColorSpace, Paint, StyleKind, StyleResolver};
    let graphic = br#"<Graphic>
        <Color Self="ink" Space="CMYK" ColorValue="0 50 0 0" Model="Spot"/>
        <Gradient Self="g" Type="Radial"><GradientStop StopColor="ink" Location="37"/></Gradient>
        </Graphic>"#;
    let styles = br#"<Styles><RootParagraphStyleGroup>
        <ParagraphStyle Self="a" Name="A" FontStyle="Bold" PointSize="8">
           <Properties><BasedOn type="object">ParagraphStyle/B</BasedOn></Properties>
        </ParagraphStyle>
        <ParagraphStyle Self="ParagraphStyle/B" Name="B" PointSize="9">
           <Properties><BasedOn type="object">a</BasedOn></Properties>
        </ParagraphStyle>
        <ParagraphStyle Self="a" Name="discard" PointSize="18"/>
        <ParagraphStyleGroup Name="Body">
          <ParagraphStyle Self="ParagraphStyle/Body%3aSmall" Name="Body:Small" PointSize="7"/>
        </ParagraphStyleGroup>
        <ParagraphStyle Self="c" Name="Notes">
           <Properties><BasedOn type="string">Body:Small</BasedOn></Properties>
        </ParagraphStyle>
        </RootParagraphStyleGroup></Styles>"#;
    let design=br#"<Document><idPkg:Styles src="s"/><idPkg:Graphic src="g"/><idPkg:Fonts src="f"/><idPkg:Preferences src="p"/></Document>"#;
    let bytes = stored(&[
        ("designmap.xml", design),
        ("s", styles),
        ("g", graphic),
        ("f", b"<Fonts/>"),
        ("p", b"<Preferences/>"),
    ]);
    let pkg = Package::open(&bytes).unwrap();
    let cancel = CancellationToken::new();
    let limits = Limits::default();
    let design = pkg.design_map(limits, &cancel).unwrap();
    let (res, warnings) = pkg.resources(&design.parts, limits, &cancel).unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].code, "duplicateId");
    let Paint::Color(ink) = &res.swatches["ink"].paint else { panic!() };
    assert_eq!(ink.model, ColorModel::Spot);
    assert_eq!(ink.space, ColorSpace::Cmyk);
    assert_eq!(ink.value, [0., 50., 0., 0.]);
    let Paint::Gradient(g) = &res.swatches["g"].paint else { panic!() };
    assert_eq!(g.stops[0].location, 37.);
    assert_eq!(g.stops[0].midpoint, 50.);
    let p = StyleKind::Paragraph;
    assert_eq!(res.styles.by_path(p, &["Body", "Small"]).unwrap().path(), "Body/Small");
    let mut resolver = StyleResolver::new(&res.styles);
    assert_eq!(res.styles.chain(p, "a").len(), 2);
    assert_eq!(resolver.computed(p, "a").attrs["PointSize"], "8");
    assert_eq!(resolver.computed(p, "ParagraphStyle/B").attrs["PointSize"], "9");
    assert_eq!(resolver.computed(p, "ParagraphStyle/B").attrs["FontStyle"], "Bold");
    assert_eq!(resolver.computed(p, "c").attrs["PointSize"], "7");
    assert!(!resolver.computed(p, "c").properties.contains_key("BasedOn"));
    assert!(resolver.computed(p, "missing").attrs.is_empty());
}

#[test]
fn template_pages_retain_media_insets_effects_and_thread_references() {
    use postext_engine::publication::idml::spreads::{ItemKind, Side, link_name};
    let design = br#"<Document>
        <idPkg:MasterSpread src="m"/><idPkg:Spread src="s"/><idPkg:Spread src="s"/>
        <idPkg:Spread src="missing"/><idPkg:Spread src="empty"/></Document>"#;
    let master = br#"<MasterSpread Self="tm" Name="A-Master" BaseName="$ID/Master">
        <Page Self="tp" AppliedMaster="other"/></MasterSpread>"#;
    let spread=br#"<Spread Self="s" BindingLocation="0">
        <Page Self="p1" ItemTransform="1 0 0 1 -150 0" GeometricBounds="0 0 200 150"/>
        <Page Self="p2" AppliedMaster="tm" OverrideList="one two"/>
        <TextFrame Self="frame" ParentStory="body" NextTextFrame="next" ItemLayer="n">
          <TextFramePreference TextColumnCount="2" TextColumnGutter="16"><Properties>
           <InsetSpacing><ListItem>5</ListItem></InsetSpacing></Properties></TextFramePreference>
          <TextWrapPreference TextWrapMode="Contour"><Properties><TextWrapOffset Top="7"/></Properties></TextWrapPreference>
          <TransparencySetting><BlendingSetting Opacity="68" BlendMode="Multiply"/>
            <InnerShadowSetting Applied="true"/></TransparencySetting>
          <FillTransparencySetting><BlendingSetting Opacity="45"/></FillTransparencySetting>
        </TextFrame>
        <Button Self="b"><State Active="true" Name="pressed"><Rectangle Self="photo">
         <ObjectExportOption AltTextSourceType="SourceCustom" CustomAltText="Sea"/>
         <Image Space="$ID/#RGB" EffectivePpi="250 250">
           <Properties><Contents> Y Q </Contents><GraphicBounds Left="-3" Bottom="10"/></Properties>
           <Link LinkResourceURI="file:///art/old%20photo.jpg?rev=1"/>
         </Image>
        </Rectangle></State></Button>
        </Spread>"#;
    let bytes = stored(&[("designmap.xml", design), ("m", master), ("s", spread), ("empty", MAP)]);
    let pkg = Package::open(&bytes).unwrap();
    let cancel = CancellationToken::new();
    let limits = Limits::default();
    let design = pkg.design_map(limits, &cancel).unwrap();
    let (book, warnings) = pkg.spreads(&design.parts, true, limits, &cancel).unwrap();
    assert_eq!(
        warnings.iter().map(|w| w.code.as_str()).collect::<Vec<_>>(),
        ["duplicateId", "missingPart", "emptyPart"]
    );
    let template = &book.master_spreads[0];
    assert_eq!(template.pages[0].index, -1);
    assert_eq!(template.base_name.as_deref(), Some("Master"));
    assert_eq!(template.based_on.as_deref(), Some("other"));
    assert_eq!(book.pages().map(|p| (p.index, p.side)).collect::<Vec<_>>(), [(0, Side::Left), (1, Side::Right)]);
    let items = &book.spreads[0].items;
    let txt = &items[0];
    assert_eq!(txt.kind, ItemKind::TextFrame);
    let frame = txt.text_frame.as_ref().unwrap();
    assert_eq!(frame.inset, [5.; 4]);
    assert_eq!(frame.columns, 2);
    assert_eq!(frame.next.as_deref(), Some("next"));
    assert!(txt.layer.is_none());
    assert_eq!(txt.wrap.as_ref().unwrap().offset, [7., 0., 0., 0.]);
    assert_eq!(txt.opacity, 68.);
    assert_eq!(txt.effects, ["InnerShadow", "Fill opacity"]);
    assert_eq!(txt.blend_mode.as_deref(), Some("Multiply"));
    let state = &items[1].states.as_ref().unwrap()[0];
    assert!(state.active);
    assert_eq!(state.items[0].alt_text.as_deref(), Some("Sea"));
    let graphic = state.items[0].graphic.as_ref().unwrap();
    assert_eq!(graphic.data.as_deref(), Some(b"a".as_slice()));
    assert_eq!(graphic.link.as_ref().unwrap().name, "old photo.jpg");
    assert_eq!(graphic.space.as_deref(), Some("RGB"));
    assert_eq!(graphic.effective_ppi, Some([250.; 2]));
    assert_eq!(link_name("file:C:\\books\\%GG.svg#xy"), "%GG.svg");
    assert_eq!(link_name("FILE:a%2Fb%3F%20c"), "b? c");
}
#[test]
fn authoring_geometry_respects_flattened_transforms_and_separate_handles() {
    use postext_engine::{
        Point, Transform,
        publication::idml::geometry::{Bounds, Path, PathPoint, decompose, inverse, path_extent, rectangle},
    };
    let mut path = Path {
        open: false,
        points: [(0., 0.), (0., 40.), (20., 40.), (20., 0.)]
            .map(|(x, y)| {
                let p = Point::new(x, y);
                PathPoint { anchor: p, left: p, right: p }
            })
            .to_vec(),
    };
    let b = Bounds::from_edges([0., 0., 40., 20.]);
    assert_eq!(rectangle(std::slice::from_ref(&path)), Some(b));
    let m = Transform([0., 1., -1., 0., 72., 36.]);
    assert_eq!(decompose(m).rotation, 90.);
    assert_eq!(inverse(m).then(m), Transform::IDENTITY);
    assert_eq!(inverse(Transform::scale(1e-14, 1.)), Transform::IDENTITY);
    assert!(decompose(Transform::scale(-2., 1.)).flipped);
    assert_eq!(b.transformed(m), Bounds::from_edges([36., 32., 56., 72.]));
    path.points[1].left.x = 150.;
    assert!(rectangle(std::slice::from_ref(&path)).is_none());
    assert_eq!(path_extent(&[path], m), Some(b.transformed(m)));
}

fn stories_fixture(body: &[u8], notes: &[u8]) -> Vec<u8> {
    let map = br#"<Document><idPkg:Story src="body.xml"/><idPkg:Story src="notes.xml"/></Document>"#;
    let xmp = br#"<meta><dc:title><rdf:Alt><rdf:li> Title </rdf:li><rdf:li>other</rdf:li></rdf:Alt></dc:title>
    <dc:creator><rdf:Seq><rdf:li>Writer</rdf:li></rdf:Seq></dc:creator></meta>"#;
    stored(&[
        ("designmap.xml", map),
        ("body.xml", body),
        ("notes.xml", notes),
        ("META-INF/metadata.xml", xmp),
        ("Links/a.png", &[0, 255, 1]),
    ])
}

#[test]
fn restores_ranges_after_notes_conditions_changes_and_tables() {
    use postext_engine::publication::idml::{
        Document,
        story::{Change, Direction, Inline, Orientation, RowBand, Special, plain_text},
    };
    use std::sync::Arc;
    let notes = br#"<Story Self="N" IsEndnoteStory="true">
        <EndnoteRange SourceEndnote="i"><Content>One</Content><Br/><Content>Two</Content></EndnoteRange></Story>"#;
    let body=br#"<idPkg:Story><Story Self="S" TrackChanges="true"><StoryPreference StoryDirection="RightToLeftDirection" StoryOrientation="Vertical"/>
        <ParagraphStyleRange AppliedParagraphStyle="body">
          <CharacterStyleRange AppliedCharacterStyle="em" AppliedConditions="n A%20B" ParagraphBreakType="NextColumn">
            <Content>a<?ACE 8?>b&#x2028;c&#xad;&#x2011;&#x200b;</Content><Br/>
            <Content>c<?ACE 101?><?ACE 101?></Content>
            <HiddenText><Change ChangeType="InsertedText"><XMLElement MarkupTag="XMLTag/date">
              <CrossReferenceSource Self="src" AppliedFormat="format"><Content>ref</Content></CrossReferenceSource>
            </XMLElement></Change></HiddenText>
            <ParagraphDestination Self="p" Name="target"/><Endnote Self="i"/><Endnote Self="i"/>
            <Endnote Self="i"><Content>local</Content></Endnote>
            <Table Self="t" HeaderRowCount="1" FooterRowCount="1">
              <Column SingleColumnWidth="96"/><Row/><Row/><Row/>
              <Cell Name="0:0" RowSpan="2"><Content>cell</Content><Table Self="inner"><Cell Name="invalid"><Content>d</Content></Cell></Table></Cell>
              <Cell Name="0:2" CellType="GraphicTypeCell"><Rectangle Self="photo"/></Cell>
            </Table><Content>after</Content>
          </CharacterStyleRange>
        </ParagraphStyleRange>
    </Story></idPkg:Story>"#;
    let doc = Document::read(&stories_fixture(body, notes)).unwrap();
    assert_eq!(doc.title.as_deref(), Some("Title"));
    assert_eq!(doc.author.as_deref(), Some("Writer"));
    assert_eq!(doc.files["Links/a.png"], [0, 255, 1]);
    assert_eq!(doc.warnings.iter().filter(|w| w.code == "unknownSpecialCharacter").count(), 1);
    assert_eq!(doc.design.destinations["p"].story.as_deref(), Some("S"));
    let s = &doc.stories["S"];
    assert_eq!(s.direction, Direction::Rtl);
    assert_eq!(s.orientation, Orientation::Vertical);
    assert_eq!(s.plain_text(), "a\tb\nc\u{2011}\ncrefafter");
    assert_eq!(s.paragraphs[0].break_after.as_deref(), Some("NextColumn"));
    let r = &s.paragraphs[1].runs;
    assert!(Arc::ptr_eq(&s.paragraphs[0].props, &s.paragraphs[1].props));
    assert!(Arc::ptr_eq(&s.paragraphs[0].runs[0].props, &r[0].props));
    assert!(matches!(&r[0].content[1],Inline::Special{character:Special::Unknown,code:Some(v)}if v=="101"));
    assert_eq!(r[1].link_source.as_deref(), Some("src"));
    assert_eq!(r[1].change, Some(Change::Inserted));
    assert_eq!(r[1].tags, ["date"]);
    assert_eq!(r[1].conditions, ["A B"]);
    assert_eq!(r[1].hidden, Some(true));
    assert_eq!(r[2].hidden, None);
    let [
        Inline::Destination { .. },
        Inline::Endnote { paragraphs: a, .. },
        Inline::Endnote { paragraphs: b, .. },
        Inline::Endnote { paragraphs: c, .. },
        Inline::Table { table },
        Inline::Text { .. },
    ] = r[2].content.as_slice()
    else {
        panic!()
    };
    assert!(Arc::ptr_eq(a, b));
    assert_eq!(plain_text(a), "One\nTwo");
    assert_eq!(plain_text(c), "local");
    assert_eq!(table.body_rows, 1);
    assert_eq!(table.row_band(0), RowBand::Header);
    assert_eq!(table.row_band(1), RowBand::Body);
    assert_eq!(table.row_band(2), RowBand::Footer);
    assert_eq!(table.cell_at(0, 2).unwrap().items[0].id, "photo");
    let merged = table.cell_at(0, 1).unwrap();
    assert_eq!(merged.row, 0);
    assert_eq!(plain_text(&merged.paragraphs), "cell");
    let Inline::Table { table: inner } = &merged.paragraphs[0].runs[0].content[1] else { panic!() };
    assert_eq!(plain_text(&inner.cell_at(0, 0).unwrap().paragraphs), "d");
}

#[test]
fn handles_deep_note_input_incomplete_content_and_shared_document_limits() {
    use postext_engine::publication::idml::{Document, story::Inline};
    let mut body = String::from("<Story Self='s'>");
    body.push_str(&"<Footnote>".repeat(180));
    body.push_str("<Content>inner</Content>");
    body.push_str(&"</Footnote>".repeat(180));
    body.push_str("<Content>visible");
    let input = stories_fixture(body.as_bytes(), b"<empty/>");
    let doc = Document::read(&input).unwrap();
    assert_eq!(doc.stories["s"].plain_text(), "visible");
    let mut para = &doc.stories["s"].paragraphs;
    for _ in 0..180 {
        let Inline::Footnote { paragraphs } = &para[0].runs[0].content[0] else { panic!() };
        para = paragraphs;
    }
    assert!(matches!(&para[0].runs[0].content[0],Inline::Text{text} if text=="inner"));
    assert!(doc.warnings.iter().any(|w| w.code == "emptyPart"));
    let cancel = CancellationToken::new();
    let limits = Limits { max_nodes: 190, ..Limits::default() };
    let pkg = Package::open(&input).unwrap();
    assert!(pkg.xml("body.xml", limits, &cancel).is_ok());
    assert_eq!(pkg.document(limits, &cancel).unwrap_err().code, Code::TooLarge);
    cancel.cancel();
    assert_eq!(Document::read_with(&input, Limits::default(), &cancel).unwrap_err().code, Code::Cancelled);
}
#[test]
fn deeply_grouped_spread_is_bounded() {
    use postext_engine::publication::idml::Document;
    let mut source = String::from("<Spread Self='s'>");
    source.push_str(&"<Group>".repeat(120));
    source.push_str("<Rectangle/>");
    source.push_str(&"</Group>".repeat(120));
    source.push_str("</Spread>");
    let input =
        stored(&[("designmap.xml", br#"<Document><idPkg:Spread src="s"/></Document>"#), ("s", source.as_bytes())]);
    let doc = Document::read(&input).unwrap();
    let mut count = 0;
    let mut items = &doc.layout.spreads[0].items;
    while let Some(item) = items.first() {
        count += 1;
        items = &item.children;
    }
    assert_eq!(count, 66);
}

#[test]
fn shared_read_budget_includes_repeated_xml_and_optional_metadata() {
    use postext_engine::publication::idml::Document;
    let design = br#"<Document><idPkg:Story src="s.xml"/><idPkg:Story src="./s.xml"/></Document>"#;
    let story = br#"<Story Self="s"><Content>One</Content></Story>"#;
    let data = stored(&[("designmap.xml", design), ("s.xml", story)]);
    let limits = Limits { max_total_bytes: design.len() + story.len(), ..Limits::default() };
    let cancel = CancellationToken::new();
    let pkg = Package::open_with(&data, limits, &cancel).unwrap();
    assert_eq!(pkg.document(limits, &cancel).unwrap_err().code, Code::TooLarge);
    let read = Document::read(&data).unwrap();
    assert_eq!(read.stories.len(), 1);
    assert_eq!(read.warnings.last().unwrap().code, "duplicateId");
    let metadata = br#"<meta><title><li>Data</li></title></meta>"#;
    let data = stored(&[("designmap.xml", MAP), ("META-INF/metadata.xml", metadata)]);
    let limits = Limits { max_nodes: 4, ..Limits::default() };
    let err = Document::read_with(&data, limits, &cancel).unwrap_err();
    assert_eq!(err.code, Code::TooLarge);
    assert_eq!(err.part.as_deref(), Some("META-INF/metadata.xml"));
}

#[test]
fn lookup_composes_group_transforms_and_preserves_page_and_spread_coordinates() {
    use postext_engine::publication::idml::{
        Document,
        geometry::{Bounds, Path, PathPoint},
        spreads::{Graphic, Item, Page, Spread, TextFrame},
    };
    use postext_engine::{Point, Transform};
    let path = |w, h| Path {
        open: false,
        points: [(0., 0.), (0., h), (w, h), (w, 0.)]
            .map(|(x, y)| {
                let p = Point::new(x, y);
                PathPoint { anchor: p, left: p, right: p }
            })
            .to_vec(),
    };
    let mut doc = Document::default();
    let mut spread = Spread { id: "s".into(), ..Default::default() };
    spread.pages.push(Page {
        id: "left".into(),
        bounds: Bounds::from_edges([0., 0., 100., 100.]),
        ..Default::default()
    });
    spread.pages.push(Page {
        id: "right".into(),
        index: 1,
        bounds: Bounds::from_edges([5., 10., 105., 110.]),
        transform: Transform::translation(Point::new(90., -5.)),
        ..Default::default()
    });
    let child = Item {
        id: "frame".into(),
        paths: vec![path(50., 30.)],
        transform: Transform::translation(Point::new(15., 10.)),
        text_frame: Some(Box::new(TextFrame { columns: 2, gutter: 4., inset: [1., 2., 3., 4.], ..Default::default() })),
        graphic: Some(Box::new(Graphic { bounds: Bounds::from_edges([0., 0., 60., 100.]), ..Default::default() })),
        ..Default::default()
    };
    spread.items.push(Item {
        id: "group".into(),
        children: vec![child],
        transform: Transform::translation(Point::new(100., 5.)),
        ..Default::default()
    });
    spread.items.push(Item {
        id: "off".into(),
        paths: vec![path(20., 20.)],
        transform: Transform::translation(Point::new(300., 0.)),
        ..Default::default()
    });
    spread.items.push(Item { id: "line".into(), paths: vec![path(0., 10.)], ..Default::default() });
    spread.items.push(Item { id: "off".into(), ..Default::default() });
    doc.layout.spreads.push(spread);
    let index = doc.item_index();
    assert_eq!(index.iter().len(), 4);
    let located = index.get("frame").unwrap();
    assert_eq!(located.parents[0].id, "group");
    let g = located.geometry().unwrap();
    assert_eq!(g.page.unwrap().id, "right");
    assert_eq!(g.page_index, 1);
    assert_eq!(g.spread_box, Bounds::from_edges([15., 115., 45., 165.]));
    assert_eq!(g.bounds, Bounds::from_edges([15., 15., 45., 65.]));
    assert_eq!(g.bounds, index.geometry("group").unwrap().bounds);
    assert_eq!(located.item.text_box(Some(&g)).unwrap().bounds, Bounds::from_edges([16., 17., 42., 61.]));
    let mut cols = located.item.text_columns();
    assert_eq!(cols.next().unwrap().width, 20.);
    assert_eq!(cols.next().unwrap().left, 24.);
    let crop = located.item.graphic_crop().unwrap();
    assert_eq!((crop.width, crop.height), (0.5, 0.5));
    assert!(index.geometry("off").unwrap().pasteboard);
    assert!(index.locate(&doc.layout.spreads[0].items[3]).is_none());
    assert_eq!(index.geometry("line").unwrap().page.unwrap().id, "left");
}

#[test]
fn master_chains_apply_transforms_overrides_visibility_and_cycle_guards() {
    use postext_engine::publication::idml::{
        Document,
        geometry::{Path, PathPoint},
        spreads::{Item, Page, Side, Spread},
    };
    use postext_engine::{Point, Transform};
    let translate = |dx| Transform::translation(Point::new(dx, 0.));
    let page = |id: &str, parent: &str| {
        let mut p = Page {
            id: id.into(),
            side: Side::Right,
            applied_master: Some(parent.into()),
            master_page_transform: translate(3.),
            ..Default::default()
        };
        p.bounds.right = 100.;
        p.bounds.bottom = 100.;
        p
    };
    let shape = |id: &str| Item {
        id: id.into(),
        paths: vec![Path {
            open: false,
            points: [(10., 10.), (10., 30.), (30., 30.), (30., 10.)]
                .map(|(x, y)| {
                    let p = Point::new(x, y);
                    PathPoint { anchor: p, left: p, right: p }
                })
                .to_vec(),
        }],
        ..Default::default()
    };
    let mut doc = Document::default();
    doc.layout.spreads.push(Spread {
        id: "regular".into(),
        pages: vec![page("P", "A")],
        show_master_items: true,
        ..Default::default()
    });
    for (id, parent) in [("A", "B"), ("B", "A")] {
        doc.layout.master_spreads.push(Spread {
            id: id.into(),
            master: true,
            pages: vec![page(id, parent)],
            show_master_items: true,
            items: vec![shape(id)],
            ..Default::default()
        });
    }
    let painted = |doc: &Document| {
        doc.item_index()
            .master_items(&doc.layout.spreads[0].pages[0])
            .iter()
            .map(|m| (m.item.id.clone(), m.depth, m.bounds.left))
            .collect::<Vec<_>>()
    };
    assert_eq!(painted(&doc), vec![("B".into(), 1, 16.), ("A".into(), 0, 13.)]);
    doc.layout.master_spreads[0].show_master_items = false;
    assert_eq!(painted(&doc), vec![("A".into(), 0, 13.)]);
    doc.layout.master_spreads[0].show_master_items = true;
    doc.layout.spreads[0].pages[0].override_list.push("A".into());
    assert_eq!(painted(&doc), vec![("B".into(), 1, 16.)]);
    let mut replace = shape("replacement");
    replace.overrides = Some("B".into());
    doc.layout.spreads[0].items.push(replace);
    assert!(painted(&doc).is_empty());
    doc.layout.spreads[0].items.clear();
    doc.layout.spreads[0].show_master_items = false;
    assert!(painted(&doc).is_empty());
}

#[test]
fn preview_keeps_ink_components_separate_from_tinted_screen_color() {
    use postext_engine::publication::idml::{
        Document,
        resources::{ColorKind, cmyk_preview, hsb_preview, lab_preview},
    };
    let map = br#"<Document><idPkg:Graphic src="graphic.xml"/></Document>"#;
    let graphic=br#"<Graphic>
        <Color Self="Color/Violet" Name="Violet" Space="RGB" Model="Spot" ColorValue="100 0 200" AlternateSpace="CMYK" AlternateColorValue="40 80 0 0"/>
        <Tint Self="quarter" BaseColor="Color/Violet" TintValue="25"/>
        <MixedInk Self="mix" InkList="Ink/Process Cyan Ink/Violet" InkPercentages="35 50" Space="MixedInk"/>
        <Gradient Self="gradient" Type="Linear">
          <GradientStop StopColor="absent"/><GradientStop StopColor="quarter"/>
        </Gradient>
        <Tint Self="loop" BaseColor="loop" TintValue="90"/>
        <Swatch Self="clear"/>
        </Graphic>"#;
    let doc = Document::read(&stored(&[("designmap.xml", map), ("graphic.xml", graphic)])).unwrap();
    let r = &doc.resources;
    let solid = r.resolve_color("Color/Violet", Some(-1.)).unwrap().unwrap();
    assert_eq!(solid.spot.as_deref(), Some("Violet"));
    assert_eq!(solid.cmyk, Some([40., 80., 0., 0.]));
    assert_eq!(solid.hex, "#6400c8");
    let quarter = r.resolve_color("quarter", Some(50.)).unwrap().unwrap();
    assert_eq!(quarter.tint, 0.125);
    assert_eq!(quarter.cmyk, solid.cmyk);
    assert_eq!(quarter.hex, "#ecdff8");
    let mix = r.resolve_color("mix", None).unwrap().unwrap();
    assert_eq!(mix.kind, ColorKind::MixedInk);
    assert_eq!(mix.cmyk, Some([55., 40., 0., 0.]));
    assert_eq!(mix.mixed_spots.unwrap(), ["Violet"]);
    let g = r.resolve_color("gradient", Some(50.)).unwrap().unwrap();
    assert_eq!(g.hex, quarter.hex);
    let stops = g.stops.unwrap();
    assert!(stops[0].color.is_none());
    assert_eq!(stops[1].color.as_ref(), Some(&quarter));
    assert_eq!(r.resolve_color_with("gradient", None, 1).unwrap_err().code, Code::TooLarge);
    assert!(r.resolve_color("loop", None).unwrap().is_none());
    assert!(r.is_no_color("clear"));
    assert_eq!(cmyk_preview([0., 0., 0., 100.]), [0.; 3]);
    assert_eq!(hsb_preview([-120., 100., 100.]), [0., 0., 255.]);
    assert_eq!(lab_preview([100., 0., 0.]).map(f64::round), [255.; 3]);
}

#[test]
fn format_views_prefer_local_values_and_leave_source_ranges_unchanged() {
    use postext_engine::publication::idml::{
        Document,
        format::{Alignment, Position, StyleResolver, TabAlignment},
    };
    let map = br#"<Document><idPkg:Story src="body.xml"/><idPkg:Styles src="styles.xml"/></Document>"#;
    let styles=br#"<Styles><RootParagraphStyleGroup>
        <ParagraphStyle Self="p" Justification="LeftJustified" SpaceBefore="9" PointSize="10" OTFContextualAlternate="true" OTFLigatures="false">
         <Properties><AppliedFont>$ID/Book</AppliedFont>
         <TabList><ListItem><Position>40</Position><Alignment>RightAlign</Alignment></ListItem>
            <ListItem><Position>12</Position><Alignment>CharacterAlign</Alignment><AlignmentCharacter>.</AlignmentCharacter></ListItem></TabList>
         </Properties></ParagraphStyle></RootParagraphStyleGroup>
        <RootCharacterStyleGroup><CharacterStyle Self="c" FontStyle="$ID/Bold" PointSize="18" OTFLigatures="true">
         <Properties><Leading type="unit">24</Leading></Properties></CharacterStyle></RootCharacterStyleGroup></Styles>"#;
    let body=br#"<Story Self="s"><ParagraphStyleRange AppliedParagraphStyle="p" PointSize="11" RuleAbove="true" BulletsAndNumberingListType="BulletList">
        <Properties><BulletChar BulletCharacterType="GlyphWithFont" BulletCharacterValue="14"/></Properties>
        <CharacterStyleRange AppliedCharacterStyle="c" PointSize="20" Position="OTNumerator" OTFContextualAlternate="false">
          <Content>X</Content></CharacterStyleRange></ParagraphStyleRange></Story>"#;
    let data = stored(&[("designmap.xml", map), ("body.xml", body), ("styles.xml", styles)]);
    let doc = Document::read(&data).unwrap();
    let para = &doc.stories["s"].paragraphs[0];
    let mut resolver = StyleResolver::new(&doc.resources.styles);
    let view = resolver.paragraph(para);
    let pf = view.paragraph_format();
    assert_eq!(pf.align, Alignment::Justify);
    assert_eq!(pf.tabs[0].alignment, TabAlignment::CharacterAlign);
    assert_eq!(pf.tabs[0].position, 12.);
    assert_eq!(pf.rule_above.unwrap().weight, 1.);
    assert_eq!(pf.list.unwrap().bullet_glyph, Some(14.));
    assert_eq!(view.leading(11.), (13.2, true));
    let view = resolver.run(para, &para.runs[0]);
    let cf = view.character_format();
    assert_eq!(cf.open_type, ["OTFLigatures"]);
    assert_eq!(cf.font_family.as_deref(), Some("Book"));
    assert_eq!(cf.font_style, "Bold");
    assert_eq!(cf.position, Position::OtNumerator);
    assert_eq!(cf.point_size, 20.);
    assert_eq!(cf.leading, 24.);
    assert!(!cf.auto_leading);
    assert_eq!(view.attr("AppliedParagraphStyle"), Some("p"));
    let merged = view.merged();
    assert!(!merged.attrs.contains_key("AppliedParagraphStyle"));
    assert!(!merged.attrs.contains_key("AppliedCharacterStyle"));
    assert_eq!(para.props.attrs["PointSize"], "11");
}

#[test]
fn disconnected_cycles_and_dangling_frame_threads_stay_queryable() {
    use postext_engine::publication::idml::{
        Document,
        spreads::{Item, Spread, TextFrame},
        story::{Inline, Paragraph, Run, Story},
    };
    let mut doc = Document::default();
    let frame = |id: &str, parent: &str, prev: Option<&str>, next: Option<&str>| Item {
        id: id.into(),
        visible: true,
        text_frame: Some(Box::new(TextFrame {
            story: parent.into(),
            previous: prev.map(String::from),
            next: next.map(String::from),
            ..Default::default()
        })),
        ..Default::default()
    };
    for (id, other) in [("A", "B"), ("B", "A"), ("C", "A")] {
        let run =
            Run { content: vec![Inline::Item { item: Box::new(frame(id, other, None, None)) }], ..Default::default() };
        let p = Paragraph { runs: vec![run], ..Default::default() };
        doc.stories.insert(id.into(), Story { id: id.into(), paragraphs: vec![p], ..Default::default() });
    }
    doc.layout.spreads.push(Spread {
        id: "spread".into(),
        items: vec![
            frame("f3", "C", Some("f2"), Some("f2")),
            frame("f1", "C", Some("absent"), Some("f2")),
            frame("f2", "C", Some("f1"), Some("f3")),
        ],
        ..Default::default()
    });
    let order = doc.reading_order();
    assert_eq!(order.iter().map(|s| s.story.id.as_str()).collect::<Vec<_>>(), ["C", "A", "B"]);
    assert_eq!(order.all().len(), 3);
    assert!(order.get("A").unwrap().flags.unplaced);
    assert!(order.get("B").unwrap().flags.unplaced);
    assert!(order.get("C").unwrap().flags.pasteboard);
    assert_eq!(
        order.get("C").unwrap().frames.iter().map(|f| f.item.id.as_str()).collect::<Vec<_>>(),
        ["f1", "f2", "f3"]
    );
}

#[test]
fn reversed_columns_and_anchored_notes_preserve_logical_story_context() {
    use postext_engine::publication::idml::{
        Document,
        geometry::{Bounds, Path, PathPoint},
        order::Within,
        spreads::{Item, Page, Spread, TextFrame},
        story::{Direction, Inline, Paragraph, Run, Story},
    };
    use postext_engine::{Point, Transform};
    let mut doc = Document::default();
    let mut spread = Spread {
        id: "s".into(),
        pages: vec![Page {
            id: "p".into(),
            index: 0,
            bounds: Bounds::from_edges([0., 0., 120., 160.]),
            ..Default::default()
        }],
        ..Default::default()
    };
    for (id, x) in [("L", 5.), ("R", 90.)] {
        let path = Path {
            open: false,
            points: [(0., 0.), (0., 70.), (50., 70.), (50., 0.)]
                .map(|(x, y)| {
                    let p = Point::new(x, y);
                    PathPoint { anchor: p, left: p, right: p }
                })
                .to_vec(),
        };
        spread.items.push(Item {
            id: id.into(),
            visible: true,
            paths: vec![path],
            transform: Transform::translation(Point::new(x, 0.)),
            text_frame: Some(Box::new(TextFrame { story: id.into(), ..Default::default() })),
            ..Default::default()
        });
        doc.stories.insert(id.into(), Story { id: id.into(), direction: Direction::Rtl, ..Default::default() });
    }
    doc.layout.spreads.push(spread);
    let note_item = Item {
        text_frame: Some(Box::new(TextFrame { story: "N".into(), ..Default::default() })),
        ..Default::default()
    };
    let paragraph =
        |inline| Paragraph { runs: vec![Run { content: vec![inline], ..Default::default() }], ..Default::default() };
    let host = paragraph(Inline::Footnote { paragraphs: vec![paragraph(Inline::Item { item: Box::new(note_item) })] });
    doc.stories["L"].paragraphs.push(host);
    doc.stories.insert("N".into(), Story { id: "N".into(), ..Default::default() });
    let order = doc.reading_order();
    assert_eq!(order.iter().map(|s| s.story.id.as_str()).collect::<Vec<_>>(), ["R", "L"]);
    let a = &order.get("L").unwrap().anchored[0];
    assert_eq!(a.within, Within::Footnote);
    assert!(order.get(a.story).unwrap().flags.anchored);
    doc.stories["L"].direction = Direction::Ltr;
    assert_eq!(doc.reading_order().iter().next().unwrap().story.id, "L");
    doc.resources.preferences.right_to_left = true;
    assert_eq!(doc.reading_order().iter().next().unwrap().story.id, "R");
}

#[test]
fn inspection_counts_utf16_notes_and_variables_without_recounting_joined_endnotes() {
    use postext_engine::publication::idml::{Document, inspect::AttentionCode};
    let data=stories_fixture(br#"<Story Self="s"><HiddenText>
        <CharacterStyleRange AppliedLanguage="$ID/Greek" AppliedConditions="c">
          <Properties><AppliedFont>Body</AppliedFont></Properties>
          <Content>&#x1F989;</Content><TextVariableInstance ResultText="XX"/><Footnote><Content>y</Content></Footnote>
          <Endnote Self="i"/><Note><Content>editor</Content></Note></CharacterStyleRange>
        </HiddenText></Story>"#,br#"<Story Self="N" IsEndnoteStory="true"><EndnoteRange SourceEndnote="i"><Content>b</Content></EndnoteRange></Story>"#);
    let doc = Document::read(&data).unwrap();
    let summary = doc.inspect();
    assert_eq!(summary.characters, 6);
    assert_eq!(summary.footnotes, 1);
    assert_eq!(summary.endnotes, 1);
    assert_eq!(summary.languages, ["Greek"]);
    assert_eq!(summary.fonts[0].family, "Body");
    assert_eq!(summary.fonts[0].characters, 4);
    assert_eq!(summary.readable_stories, 0);
    assert!(summary.attention.iter().any(|a| a.code == AttentionCode::Conditions && a.count == 1));
    assert!(summary.attention.iter().any(|a| a.code == AttentionCode::HiddenContent && a.count == 1));
}

#[test]
fn deliveries_borrow_documents_and_resolve_links_without_external_access() {
    use postext_engine::publication::idml::{Archive, Document, link_key};
    let raw = Archive::open(HOST).unwrap();
    assert_eq!(raw.documents(), &[""]);
    assert_eq!(raw.document("").unwrap().as_ptr(), HOST.as_ptr());
    assert_eq!(raw.size(""), Some(HOST.len()));
    let data = stored(&[
        ("old/copy/B.IDML", HOST),
        ("A.idml", HOST),
        ("A.INDD", b"native"),
        ("images/Cafe\u{301}.png", b"near"),
        ("old/copy/links/CAFÉ.png", b"far"),
        ("Document fonts/Suitcase", b"legacy"),
        ("Found/Other.TTC", b"ttcf"),
        ("fonts/LICENSE.txt", b"rights"),
        ("._Bad.idml", b"bad"),
        ("found/.DS_Store", b"bad"),
        ("__MACOSX/hello.otf", b"bad"),
        ("../evil.idml", b"outside"),
    ]);
    let a = Archive::open(&data).unwrap();
    assert_eq!(a.documents(), &["A.idml", "old/copy/B.IDML"]);
    assert_eq!(a.indd(), &["A.INDD"]);
    assert_eq!(a.fonts(), &["Document fonts/Suitcase", "Found/Other.TTC"]);
    assert_eq!(a.files().len(), 8);
    assert_eq!(a.document("A.INDD").unwrap_err().code, Code::MissingPart);
    let doc = a.document("A.idml").unwrap();
    assert_eq!(doc.as_ptr(), a.document("A.idml").unwrap().as_ptr());
    assert!(Document::read(&doc).is_ok());
    assert_eq!(link_key(r"D:\Shop\CaF%C3%A9.PNG"), "café.png");
    assert_eq!(link_key("broken%Q1"), "broken%q1");
    assert!(a.link_bytes("A.idml", None, None).unwrap().is_none());
    assert!(a.link_bytes("absent", Some("file:///etc/passwd"), None).unwrap().is_none());
    assert_eq!(&*a.link_bytes("absent", Some("file:///Caf%C3%A9.PNG"), None).unwrap().unwrap(), b"near");
    assert_eq!(&*a.link_bytes("café.png", None, Some("old/copy/B.IDML")).unwrap().unwrap(), b"far");
    assert_eq!(
        &*a.link_bytes("café.png", Some("file:///IMAGES/Cafe%CC%81.png"), Some("old/copy/B.IDML")).unwrap().unwrap(),
        b"near"
    );
    let token = CancellationToken::new();
    token.cancel();
    assert_eq!(a.document_with("A.idml", &token).unwrap_err().code, Code::Cancelled);
}
#[test]
fn delivery_ties_are_stable_and_ignored_entries_count_toward_admission() {
    use postext_engine::publication::idml::Archive;
    assert_eq!(Archive::open(&[6, 6, 0xed, 0xf5]).err().unwrap().code, Code::Indd);
    let mut entries: [(&str, &[u8]); 3] = [("Z/x.png", b"z"), ("a/x.png", b"a"), ("._X", b"jar")];
    for _ in 0..2 {
        let data = stored(&entries);
        let a = Archive::open(&data).unwrap();
        assert_eq!(a.resolve_link("x.png", None, None), Some("a/x.png"));
        assert_eq!(
            Archive::open_with(&data, Limits { max_parts: 2, ..Default::default() }, &CancellationToken::new())
                .err()
                .unwrap()
                .code,
            Code::TooManyParts
        );
        assert!(a.documents().is_empty());
        entries.reverse();
    }
    let ambiguous = stored(&[("a/x", b"a"), ("a/./x", b"b")]);
    assert_eq!(Archive::open(&ambiguous).err().unwrap().code, Code::Malformed);
}

#[test]
fn companion_lookup_prefers_named_files_before_the_delivery_and_limits_callbacks() {
    use postext_engine::publication::idml::{
        Archive,
        import::{Assets, Companions, Options},
    };
    use std::{cell::RefCell, sync::Arc};
    const BOOK: &[u8] = include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/book-flow.idml");
    const LAMP: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");
    const SEA: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/sea.png");
    let bytes = stored(&[("Shop/book.idml", BOOK), ("Shop/Links/sea.png", SEA)]);
    let delivery = Archive::open(&bytes).unwrap();
    let calls = RefCell::new(Vec::new());
    let last = |name: &str, _: &str| {
        calls.borrow_mut().push(name.to_owned());
        Ok(Some(Arc::<[u8]>::from(LAMP)))
    };
    let token = CancellationToken::new();
    let import = |supplied| {
        delivery.import_document_with("Shop/book.idml", &Options::default(), Limits::default(), supplied, &token)
    };
    let fallback = Companions { fallback_links: Some(&last), ..Default::default() };
    let selected = import(fallback).unwrap();
    assert_eq!(selected.package_links, ["sea.png"]);
    assert_eq!(*calls.borrow(), ["lamp.png"]);
    assert_eq!(&*selected.book.files["resources/sea.png"], SEA);
    let source = |name: &str, _: &str| Ok((name == "sea.png").then(|| Arc::<[u8]>::from(LAMP)));
    let chosen = import(Companions { preferred: Assets { links: Some(&source), fonts: &[] }, ..fallback }).unwrap();
    assert!(chosen.package_links.is_empty());
    assert_eq!(&*chosen.book.files["resources/sea.png"], LAMP);
    assert_eq!(*calls.borrow(), ["lamp.png", "lamp.png"]);
    let stop = |_: &str, _: &str| {
        token.cancel();
        Ok(None)
    };
    let err = import(Companions { preferred: Assets { links: Some(&stop), fonts: &[] }, ..fallback }).unwrap_err();
    assert_eq!(err.code, Code::Cancelled);
    assert_eq!(calls.borrow().len(), 2);
}

#[test]
fn delivery_font_catalogues_obey_part_and_total_limits() {
    use postext_engine::publication::idml::{
        Archive,
        import::{Assets, Companions, FontFile, Options},
    };
    let bytes = stored(&[("Book.idml", HOST)]);
    let delivery = Archive::open(&bytes).unwrap();
    let mut limits = Limits { max_part_bytes: 1 << 20, ..Default::default() };
    let token = CancellationToken::new();
    let file = FontFile { name: "face.ttf".into(), bytes: vec![0; limits.max_part_bytes + 1].into() };
    let supplied = [file];
    let overlays = Companions { preferred: Assets { links: None, fonts: &supplied }, ..Default::default() };
    let run = |limits| delivery.import_document_with("Book.idml", &Options::default(), limits, overlays, &token);
    assert_eq!(run(limits).unwrap_err().code, Code::TooLarge);
    limits.max_total_bytes = limits.max_part_bytes;
    limits.max_part_bytes += 1;
    assert_eq!(run(limits).unwrap_err().code, Code::TooLarge);
}
