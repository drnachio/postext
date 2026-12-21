use super::LATIN;
use postext_engine::{Composer, FontLibrary, Result, Styles};
use serde_json::{Value, json};

const TEXT: &str = "فارينيا بلدٌ في جنوب القارة، تحدّها أوستيليا من الشمال وبرونافيا من الشرق. يطلّ";

fn settings(locale: &str, override_body: Value) -> Result<Styles> {
    let body = postext_engine::merge_config(
        &json!({"fontFamily":"Atlas","textAlign":"justify",
        "fontSize":{"unit":"px","value":25},"firstLineIndent":{"unit":"px","value":0},
        "optimalLineBreaking":false,"hyphenation":{"enabled":false}}),
        &override_body,
    );
    Styles::resolve(
        &json!({"direction":"rtl","bodyText":body,
        "paragraphStyles":[{"name":"sidebar","fontFamily":"Aref Ruqaa"},{"name":"note","fontFamily":"Nastaʿlīq","fontSize":{"unit":"px","value":20}}]}),
        locale,
    )
}

#[test]
fn automatic_elongation_follows_the_document_script_and_local_face() -> Result<()> {
    for locale in ["ar", "az-Arab", "ks-Aran", "fa", "pa-PK", "ur"] {
        let s = settings(locale, json!({"language":"en"}))?;
        assert_eq!(s.body.kashida, Some((0, 1, 15.)), "{locale}");
        assert_eq!(s.named["sidebar"].kashida, None);
        assert_eq!(s.named["note"].kashida, Some((2, 1, 12.)));
    }
    for locale in ["en", "ar-Latn", "he", "az"] {
        let s = settings(locale, json!({"language":"ar"}))?;
        assert_eq!(s.body.kashida, None);
        assert_eq!(s.named["note"].kashida, None);
        let s = settings(locale, json!({"kashida":"auto","kashidaPatterns":"simple","kashidaPerWord":2.9}))?;
        assert_eq!(s.named["sidebar"].kashida, Some((1, 2, 15.)));
        assert_eq!(s.named["note"].kashida, Some((1, 2, 12.)));
    }
    for name in ["Diwani", "DĪWĀNĪ", "RUQ'A", "Ruqʿa"] {
        let s = settings("ar", json!({"fontFamily":name}))?;
        assert_eq!(s.body.kashida, None);
        let s = settings("ar", json!({"fontFamily":name,"kashidaPatterns":"naskh"}))?;
        assert_eq!(s.body.kashida, Some((0, 1, 15.)));
    }
    Ok(())
}

#[test]
fn whole_insertions_extend_the_ink_but_not_the_source() -> Result<()> {
    let mut fonts = FontLibrary::new();
    fonts.register("Atlas", LATIN)?;
    let mut composer = Composer::new(fonts);
    for (body, width, inserted) in [
        (json!({}), 450., 4),
        (json!({"kashidaMaxLength":1}), 462.5, 5),
        (json!({"kashida":"none"}), 400., 0),
        (json!({"kashidaMaxLength":0}), 400., 0),
        (json!({"kashidaMaxLength":0.4999}), 400., 0),
        (json!({"kashidaMaxLength":-1,"kashidaPerWord":0}), 450., 4),
        (json!({"kashidaMaxLength":0.5}), 450., 4),
    ] {
        let s = settings("ar", body)?;
        let p = composer.plain(TEXT, &s.body, 476.96850393700794)?;
        let first = &p.lines[0];
        assert_eq!(first.source, 0..35);
        assert_eq!(&*first.text, "فارينيا بلدٌ في جنوب القارة، تحدّها");
        assert!((first.natural - width).abs() < 1e-8, "{}", first.natural);
        let extra = first.glyphs.iter().filter(|g| g.source().is_empty()).count();
        assert_eq!(extra, inserted);
        assert!(first.glyphs.iter().all(|g| g.source_end <= 35));
    }
    Ok(())
}
