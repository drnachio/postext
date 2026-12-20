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
