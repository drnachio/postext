//! Static CS6 package defaults shared with Postext 1.x. User content
//! never enters these fragments.
pub(super) const RESOURCES: &str =
    concat!(r#"<idPkg:Graphic src="Resources/Graphic.xml"/>"#, r#"<idPkg:Fonts src="Resources/Fonts.xml"/>"#,);

pub(super) const STYLE_RESOURCES: &str = concat!(
    r#"<idPkg:Styles src="Resources/Styles.xml"/>"#,
    r#"<idPkg:Preferences src="Resources/Preferences.xml"/>"#,
);

pub(super) const BACKING: &str = r#"<idPkg:BackingStory src="XML/BackingStory.xml"/>"#;

pub(super) const VIEW: &str = concat!(
    r#"<ViewPreference HorizontalMeasurementUnits="Millimeters" VerticalMeasurementUnits="Millimeters" TypographicMeasurementUnits="Points" TextSizeMeasurementUnits="Points" LineMeasurementUnits="Points"/>"#,
    r#"</idPkg:Preferences>"#,
);

pub(super) const EMPTY_STORY: &str = concat!(
    r#"<XmlStory Self="ubacking" AppliedTOCStyle="n" TrackChanges="false" StoryTitle="$ID/" AppliedNamedGrid="n">"#,
    r#"<StoryPreference OpticalMarginAlignment="false" OpticalMarginSize="12" FrameType="TextFrameType" StoryOrientation="Horizontal" StoryDirection="LeftToRightDirection"/>"#,
    r#"<InCopyExportOption IncludeGraphicProxies="true" IncludeAllResources="false"/>"#,
    r#"<ParagraphStyleRange AppliedParagraphStyle="ParagraphStyle/$ID/NormalParagraphStyle"><CharacterStyleRange AppliedCharacterStyle="CharacterStyle/$ID/[No character style]"/></ParagraphStyleRange>"#,
    r#"</XmlStory></idPkg:BackingStory>"#,
);

pub(super) const PROCESS_COLORS: &str = concat!(
    r#"<Color Self="Color/Black" Model="Process" Space="CMYK" ColorValue="0 0 0 100" ColorOverride="Specialblack" AlternateSpace="NoAlternateColor" AlternateColorValue="" Name="Black" ColorEditable="false" ColorRemovable="false" Visible="true" SwatchCreatorID="7937"/>"#,
    r#"<Color Self="Color/Paper" Model="Process" Space="CMYK" ColorValue="0 0 0 0" ColorOverride="Specialpaper" AlternateSpace="NoAlternateColor" AlternateColorValue="" Name="Paper" ColorEditable="true" ColorRemovable="false" Visible="true" SwatchCreatorID="7937"/>"#,
    r#"<Color Self="Color/Registration" Model="Registration" Space="CMYK" ColorValue="100 100 100 100" ColorOverride="Specialregistration" AlternateSpace="NoAlternateColor" AlternateColorValue="" Name="Registration" ColorEditable="false" ColorRemovable="false" Visible="true" SwatchCreatorID="7937"/>"#,
);

pub(super) const PROCESS_INKS: &str = concat!(
    r#"<Ink Self="Ink/$ID/Process Cyan" Name="$ID/Process Cyan" Angle="75" ConvertToProcess="false" Frequency="70" NeutralDensity="0.61" PrintInk="true" TrapOrder="1" InkType="Normal"/>"#,
    r#"<Ink Self="Ink/$ID/Process Magenta" Name="$ID/Process Magenta" Angle="15" ConvertToProcess="false" Frequency="70" NeutralDensity="0.76" PrintInk="true" TrapOrder="2" InkType="Normal"/>"#,
    r#"<Ink Self="Ink/$ID/Process Yellow" Name="$ID/Process Yellow" Angle="0" ConvertToProcess="false" Frequency="70" NeutralDensity="0.16" PrintInk="true" TrapOrder="3" InkType="Normal"/>"#,
    r#"<Ink Self="Ink/$ID/Process Black" Name="$ID/Process Black" Angle="45" ConvertToProcess="false" Frequency="70" NeutralDensity="1.7" PrintInk="true" TrapOrder="4" InkType="Normal"/>"#,
);

pub(super) const END_GRAPHIC: &str = concat!(
    r#"<Swatch Self="Swatch/None" Name="None" ColorEditable="false" ColorRemovable="false" Visible="true" SwatchCreatorID="7937"/>"#,
    r#"<StrokeStyle Self="StrokeStyle/$ID/Solid" Name="$ID/Solid"/>"#,
    r#"<StrokeStyle Self="StrokeStyle/$ID/Dashed" Name="$ID/Dashed"/>"#,
    r#"</idPkg:Graphic>"#,
);

pub(super) const KEPT_LINES: &str = concat!(
    r#" Composer="$ID/HL Single" MinimumWordSpacing="0" DesiredWordSpacing="100" MaximumWordSpacing="1000" MinimumLetterSpacing="0" DesiredLetterSpacing="0" MaximumLetterSpacing="0""#,
    r#" MinimumGlyphScaling="100" DesiredGlyphScaling="100" MaximumGlyphScaling="100" SingleWordJustification="LeftAlign" KeepLinesTogether="false" KeepAllLinesTogether="false" KeepWithNext="0""#,
    r#" KerningMethod="$ID/Metrics" Ligatures="true" AlignToBaseline="false" BalanceRaggedLines="NoBalancing" LastLineIndent="0""#,
);

pub(super) const CHARACTER_STYLES: &str = r#"<RootCharacterStyleGroup Self="ucharstyles"><CharacterStyle Self="CharacterStyle/$ID/[No character style]" Imported="false" Name="$ID/[No character style]"/>"#;

pub(super) const PARAGRAPH_STYLES: &str = concat!(
    r#"</RootCharacterStyleGroup>"#,
    r#"<RootParagraphStyleGroup Self="uparastyles">"#,
    r#"<ParagraphStyle Self="ParagraphStyle/$ID/[No paragraph style]" Name="$ID/[No paragraph style]" Imported="false"/>"#,
    r#"<ParagraphStyle Self="ParagraphStyle/$ID/NormalParagraphStyle" Name="$ID/NormalParagraphStyle" Imported="false" NextStyle="ParagraphStyle/$ID/NormalParagraphStyle"><Properties><BasedOn type="string">$ID/[No paragraph style]</BasedOn></Properties></ParagraphStyle>"#,
);

pub(super) const OBJECT_STYLES: &str = concat!(
    r#"</RootParagraphStyleGroup>"#,
    r#"<RootCellStyleGroup Self="ucellstyles"><CellStyle Self="CellStyle/$ID/[None]" AppliedParagraphStyle="ParagraphStyle/$ID/[No paragraph style]" Name="$ID/[None]"/></RootCellStyleGroup>"#,
    r#"<RootTableStyleGroup Self="utablestyles"><TableStyle Self="TableStyle/$ID/[No table style]" Name="$ID/[No table style]"/><TableStyle Self="TableStyle/$ID/[Basic Table]" Name="$ID/[Basic Table]"/></RootTableStyleGroup>"#,
    r#"<RootObjectStyleGroup Self="uobjectstyles">"#,
    r#"<ObjectStyle Self="ObjectStyle/$ID/[None]" Name="$ID/[None]"/>"#,
    r#"<ObjectStyle Self="ObjectStyle/$ID/[Normal Graphics Frame]" Name="$ID/[Normal Graphics Frame]"/>"#,
    r#"<ObjectStyle Self="ObjectStyle/$ID/[Normal Text Frame]" Name="$ID/[Normal Text Frame]"/>"#,
    r#"<ObjectStyle Self="ObjectStyle/$ID/[Normal Grid]" Name="$ID/[Normal Grid]"/>"#,
);
pub(super) const END_STYLES: &str = "</RootObjectStyleGroup></idPkg:Styles>";
