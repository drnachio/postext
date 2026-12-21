//! Exhaust both classification entry points. Build the reference
//! independently from the Unicode ranges, including unpaired surrogates.
use super::*;

#[test]
fn classification_matches_every_range_and_every_utf16_encoding() {
    let mut classes = vec![L; 0x110000];
    for (a, b, cls) in BMP_CLASS_RANGES {
        classes[a as usize..=b as usize].fill(cls);
    }
    for (a, b, cls) in ASTRAL_CLASS_RANGES {
        classes[a as usize..=b as usize].fill(cls);
    }
    for (u, &expected) in classes.iter().enumerate() {
        assert_eq!(class_code(u as u32), expected, "U+{u:04X}");
    }

    let mut worker = WorkBuf::new();
    let mut got = Vec::new();
    // Descending order leaves both surrogate ranges unpaired.
    let mut units: Vec<u16> = (0..=u16::MAX).rev().collect();
    worker.classes_of(&units, &mut got);
    assert_eq!(got.len(), 0x10000);
    for (&u, &class) in units.iter().zip(&got) {
        assert_eq!(class, classes[u as usize], "unpaired U+{u:04X}");
    }
    for (page, chunk) in classes[0x10000..].chunks(512).enumerate() {
        let start = 0x10000 + page * 512;
        units.clear();
        for u in start..start + chunk.len() {
            let c = char::from_u32(u as u32).unwrap();
            units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
        }
        worker.classes_of(&units, &mut got);
        assert_eq!(got.len(), 2 * chunk.len());
        for (i, &expected) in chunk.iter().enumerate() {
            assert_eq!(got[2 * i..2 * i + 2], [expected, TAIL], "U+{:X}", start + i);
        }
    }
}

#[test]
fn workers_resolve_opposite_directions_with_independent_buffers() {
    let texts = ["", "Café\t42,50", "「本」📚", "𝄞 \u{2067}السَّلَام ٢٧\u{2069} (מים 12)"];
    let inputs = texts.map(|text| text.encode_utf16().collect::<Vec<_>>());
    let run = |t: &[u16], base: i8, w: &mut WorkBuf| {
        let mut classes = vec![];
        let mut levels = vec![];
        let p = resolve_paragraph(t, base, &[], base == 1, w, &mut classes, &mut levels);
        (p, classes, levels)
    };
    let expected = [-1, 0, 1].map(|base| inputs.each_ref().map(|t| run(t, base, &mut WorkBuf::new())));
    std::thread::scope(|s| {
        for lane in 0..4 {
            let input = &inputs;
            let reference = &expected;
            s.spawn(move || {
                let mut w = WorkBuf::new();
                for step in 0..96 {
                    let i = (step + lane) % input.len();
                    let j = (step + 2 * lane) % reference.len();
                    assert_eq!(run(&input[i], j as i8 - 1, &mut w), reference[j][i]);
                }
            });
        }
    });
}

#[test]
#[ignore = "requires Unicode 18 DerivedBidiClass.txt in POSTEXT_UCD_DIR"]
fn matches_the_published_unicode_classes_including_unassigned_code_points() {
    let dir = std::env::var_os("POSTEXT_UCD_DIR").expect("set POSTEXT_UCD_DIR to the Unicode 18 fixtures");
    let file = std::path::PathBuf::from(dir).join("DerivedBidiClass.txt");
    let data = std::fs::read_to_string(file).unwrap();
    assert!(data.starts_with("# DerivedBidiClass-18.0.0.txt"));
    let mut classes = vec![None; 0x110000];
    // Apply UCD defaults from broadest to most specific. Explicit
    // assignments override defaults, including in reserved ranges.
    for defaults in [true, false] {
        for row in data.lines() {
            let assignment = if defaults {
                let Some(rule) = row.strip_prefix("# @missing:") else { continue };
                rule
            } else {
                row.split('#').next().unwrap()
            };
            let Some((range, property)) = assignment.split_once(';') else { continue };
            let class = match property.trim() {
                "Left_To_Right" => L,
                "Right_To_Left" => R,
                "European_Terminator" => ET,
                "Arabic_Letter" => AL,
                name => super::tests::NAMES.iter().position(|&n| n == name).expect("known Bidi_Class") as u8,
            };
            let r = range.trim();
            let (a, b) = r.split_once("..").unwrap_or((r, r));
            let (a, b) = (usize::from_str_radix(a, 16).unwrap(), usize::from_str_radix(b, 16).unwrap());
            classes[a..=b].fill(Some(class));
        }
    }
    for (cp, want) in classes.into_iter().enumerate() {
        assert_eq!(Some(class_code(cp as u32)), want, "U+{cp:04X}");
    }
}

#[test]
fn short_and_long_runs_report_the_same_classes_and_seen_mask_at_the_boundary() {
    let mut buffer = WorkBuf::new();
    let mut actual = Vec::new();
    let sample: Vec<_> = "2\u{202e}أ\u{202c}\u{2066}א.8\u{2069}本\tα١".encode_utf16().collect();
    for len in [0, 1, 15, 16, 30, 31, 32, 33, 63, 64, 65, 240] {
        let input: Vec<_> = sample.iter().copied().cycle().take(len).collect();
        for tail in [vec![], vec![0xd7ff], vec![0xd800], vec![0xfeff], vec![0xdbff, 0xdfff]] {
            let mut units = input.clone();
            units.extend(&tail);
            let mut expected = units.iter().map(|&u| class_code(u.into())).collect::<Vec<_>>();
            if tail.len() == 2 {
                expected[len] = class_code(0x10ffff);
                expected[len + 1] = TAIL;
            }
            let mask = expected.iter().fold(0u32, |m, &cls| m | (1 << cls));
            assert_eq!(buffer.classes_of_masked(&units, &mut actual), mask);
            assert_eq!(actual, expected);
        }
    }
}
