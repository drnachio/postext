use postext_engine::{CancellationToken, Error, color::*};
use std::sync::Arc;
const COATED: &[u8] = include_bytes!("../../../../packages/postext/icc/fogra39.icc");

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}")
}
#[test]
fn profile_data_is_shared_and_neutral_ramp_is_monotone() {
    let bytes = Arc::<[u8]>::from(COATED);
    let p = IccProfile::parse(bytes.clone()).unwrap();
    assert!(Arc::ptr_eq(&bytes, p.bytes()));
    assert_eq!(p.info().fingerprint, 0x39ab7d7d);
    assert_eq!(p.info().description, "FOGRA39L Coated");
    let t = OutputTransform::new(p, TransformOptions::default()).unwrap();
    let mut previous = 1.;
    for i in 0..=255 {
        let [c, m, y, k] = t.from_rgb([f64::from(i) / 255.; 3]);
        assert_eq!([c, m, y], [0.; 3]);
        assert!((0.0..=previous).contains(&k));
        previous = k;
    }
    assert_eq!(previous, 0.);
    let red = t.from_rgb([1., 0., 0.]);
    for (a, b) in red.into_iter().zip([0., 0.9623618118458726, 0.9918828688680323, 0.0049293475943450495]) {
        close(a, b)
    }
    close(t.to_lab(red, false).l, 50.80892087188168);
    close(t.to_lab(red, true).l, 47.93087799861608);
    assert!(t.to_lab(red, false).delta_e(t.to_lab(red, true)) > 4.);
}
#[test]
fn d50_and_matrix_profile_are_not_confused_with_a_press() {
    let p = IccProfile::parse(srgb_profile_bytes()).unwrap();
    assert_eq!(p.info().color_space, ColorSpace::Rgb);
    assert_eq!(p.info().version, (2, 1));
    assert_eq!(p.info().fingerprint, 0x3d1207d4);
    let white = p.device_to_xyz(&[1.; 3], Intent::Relative).unwrap();
    close(white[1], 1.);
    assert!(p.device_to_xyz(&[1.; 4], Intent::Relative).is_err());
    assert!(OutputTransform::new(p, Default::default()).is_err());
    for x in 0..=255 {
        let v = f64::from(x) / 255.;
        close(linear_to_srgb(srgb_to_linear(v)), v);
        let xyz = [v, v * v, v * 0.1];
        for (a, b) in Lab::from_xyz(xyz, D50).to_xyz(D50).into_iter().zip(xyz) {
            close(a, b)
        }
    }
}

fn one_tag(space: &[u8; 4], tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = vec![0u8; 144];
    b[0..4].copy_from_slice(&((144 + body.len()) as u32).to_be_bytes());
    b[8] = 4;
    b[12..16].copy_from_slice(b"scnr");
    b[16..20].copy_from_slice(space);
    b[20..24].copy_from_slice(b"Lab ");
    b[36..40].copy_from_slice(b"acsp");
    b[131] = 1;
    b[132..136].copy_from_slice(tag);
    b[139] = 144;
    b[140..144].copy_from_slice(&(body.len() as u32).to_be_bytes());
    b.extend(body);
    b
}
#[test]
fn gray_gamma_and_multistage_curves_are_checked_with_local_bounds() {
    let mut gray = vec![0; 16];
    gray[..4].copy_from_slice(b"curv");
    gray[11] = 1;
    gray[12] = 2;
    let profile = IccProfile::parse(one_tag(b"GRAY", b"kTRC", &gray)).unwrap();
    close(profile.device_to_xyz(&[0.5], Intent::Perceptual).unwrap()[1], 0.25);
    let mut tag = vec![0; 32];
    tag[..4].copy_from_slice(b"mAB ");
    tag[8] = 3;
    tag[9] = 3;
    tag[15] = 32;
    for _ in 0..3 {
        let mut curve = [0; 16];
        curve[..4].copy_from_slice(b"para");
        curve[13] = 1;
        tag.extend(curve);
    }
    let p = IccProfile::parse(one_tag(b"RGB ", b"A2B0", &tag)).unwrap();
    let xyz = p.device_to_xyz(&[0.4, 128. / 255., 128. / 255.], Intent::Relative).unwrap();
    close(Lab::from_xyz(xyz, D50).l, 40.);
    tag[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(IccProfile::parse(one_tag(b"RGB ", b"A2B0", &tag)).is_err());
}
#[test]
fn truncated_and_mutated_profiles_never_read_past_a_tag() {
    for len in 0..srgb_profile_bytes().len() {
        assert!(IccProfile::parse(&srgb_profile_bytes()[..len]).is_err());
    }
    for i in 0..900 {
        let mut profile = if i % 3 == 0 { COATED.to_vec() } else { srgb_profile_bytes().to_vec() };
        let at = (i * 1069) % (profile.len().min(512) - 3);
        profile[at..at + 4].copy_from_slice(&[0xff; 4]);
        if let Ok(p) = IccProfile::parse(profile) {
            let channels = p.info().color_space.channels();
            let xyz = p.device_to_xyz(&[0.4; 4][..channels], Intent::Relative).unwrap();
            assert!(xyz.iter().all(|v| v.is_finite()));
        }
    }
}
#[test]
fn image_lookup_checks_lengths_and_cancellation_and_preserves_alpha() {
    let output = OutputTransform::new(IccProfile::parse(COATED).unwrap(), Default::default()).unwrap();
    let token = CancellationToken::new();
    let t = SeparationLut::new(&output, 5, &token).unwrap();
    let p = ProofLut::new(&output, 5, true, &token).unwrap();
    let pixels = [0, 0, 0, 255, 255, 0, 0, 0];
    let mut dest = [0; 8];
    let mut alpha = [0; 2];
    assert!(t.apply(&pixels, &mut dest, Some(&mut alpha)).unwrap());
    assert_eq!(&dest[..4], &[0, 0, 0, 255]);
    assert_eq!(alpha, [255, 0]);
    assert!(!t.apply(&pixels, &mut dest, None).unwrap());
    assert_eq!(&dest[4..], &[0; 4]);
    p.apply(&pixels, &mut dest).unwrap();
    assert_eq!([dest[3], dest[7]], alpha);
    assert!(t.apply(&pixels, &mut dest[..7], None).is_err());
    assert!(p.apply(&pixels, &mut dest[..4]).is_err());
    token.cancel();
    assert!(matches!(ProofLut::new(&output, 33, true, &token), Err(Error::Cancelled)));
}
#[test]
fn catalog_metadata_does_not_depend_on_file_access() {
    assert_eq!(press_profiles().len(), 15);
    assert_eq!(PressProfile::find("fogra39").unwrap().registry_name, "FOGRA39");
    for p in press_profiles() {
        #[cfg(not(feature = "press-profiles"))]
        assert!(matches!(p.load(), Err(Error::Resource(_))));
        #[cfg(feature = "press-profiles")]
        assert_eq!(p.load().unwrap().info().color_space, ColorSpace::Cmyk);
    }
}

#[test]
fn different_inks_with_one_screen_colour_reach_their_own_plates() {
    use postext_engine::{Color, Styles};
    use serde_json::json;
    let spot = |name: &str| {
        json!({"model":"spot", "hex":"#1F3F9980", "spot":{
        "name":name, "cmyk":{"c":95,"m":70,"y":0,"k":5}}})
    };
    let config = json!({
        "colorPalette":[{"id":"a","value":spot("A")},{"id":"b","value":spot("B")}],
        "bodyText":{"color":{"model":"hex","hex":"#1f3f99","paletteId":"b"}},
        "headings":{"color":spot("B")},
        "page":{"backgroundColor":{"model":"hex","hex":"#1f3f9a"}}
    });
    let styles = Styles::resolve(&config, "es").unwrap();
    // The following channel is already in use. Repeated and linked colours
    // must find the same alternate, with the original transparency.
    assert_eq!(config["colorPalette"][1]["value"]["hex"], "#1F3F9980");
    assert_eq!(styles.settings["colorPalette"][1]["value"]["hex"], "#1f3f9880");
    assert_eq!(styles.settings["headings"]["color"]["hex"], "#1f3f9880");
    assert_eq!(styles.body.text.color, Color::from_hex("#1f3f9880").unwrap());
    for policy in [styles.print(), &PrintPolicy::resolve(&config, 72.)] {
        for (hex, name) in [("#1f3f99", "A"), ("#1f3f98", "B")] {
            let Some(Separation::Spot(ink)) = policy.authored(Color::from_hex(hex).unwrap()) else { panic!("{name}") };
            assert_eq!(ink.name, name);
        }
    }
}

#[test]
fn a_screen_colour_keeps_knocking_out_next_to_an_overprinting_copy() {
    use postext_engine::{Color, Styles};
    let config = serde_json::json!({"bodyText":{
        "color":{"model":"hex","hex":"#ffffff","overprint":true},
        "boldColor":{"model":"hex","hex":"#ffffff"}}});
    let styles = Styles::resolve(&config, "en").unwrap();
    assert_eq!(styles.body.text.color.hex(), "#fffffe");
    assert!(styles.print().overprints(styles.body.text.color));
    assert!(!styles.print().overprints(Color::from_hex("#fff").unwrap()));
}
