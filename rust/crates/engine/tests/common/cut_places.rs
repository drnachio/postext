//! Six reduced chapters used to put words over a cut (#2794). Preserve
//! the original 1.x file and its earlier native exceptions. Check the
//! affected lines against the manuscript and these reviewed line ends,
//! and every other field against the previous projection.
use postext_engine::Snapshot;
use serde_json::{Value, json};

pub(super) fn reviewed(case: &Value, book: &Snapshot) -> Option<Value> {
    let name = case["key"].as_str()?;
    let previous = case.get("own").unwrap_or(&case["placed"]);
    let mut expected = match name {
        "die 1 circle 40 440" | "die 2 circle 40 440" | "die top float 3" => {
            let mut out = previous.clone();
            let caption = &mut out["drawn"][0];
            assert_eq!(caption[1], "caption");
            assert_eq!(caption[2]["x"], 50);
            // The first free point on the caption's own baseline.
            caption[2]["x"] = if name == "die top float 3" { json!(194.9854) } else { json!(144.7739) };
            out
        }
        "die 1 ellipse 190 200" | "die 1 rect 260 300" | "die 1 path 260 300" => previous.clone(),
        _ => return None,
    };
    let report = book.preflight().unwrap();
    assert!(!report.issues.iter().any(|i| i.kind() == "dieCutText"), "{name}");
    let md = case["markdown"].as_str().unwrap();
    let rows = expected["body"].as_array_mut().unwrap();
    // (page, first y, count). The second band on a page starts below
    // the window with the same ten-pixel clearance on either face.
    let bands: &[(usize, usize, usize)] = match name {
        "die 1 ellipse 190 200" => {
            // The two ellipses of the first leaf meet on the reverse.
            rewrite(md, rows, 1135, &[(1197, 390.224), (1261, 393.952), (1296, 212.688)]);
            &[(0, 310, 12), (1, 50, 4), (1, 310, 11), (2, 50, 2), (4, 190, 18), (5, 50, 5)]
        }
        "die 1 rect 260 300" => {
            rewrite(
                md,
                rows,
                556,
                &[(616, 376.896), (680, 383.504), (746, 397.008), (811, 401.152), (875, 383.504), (890, 75.808)],
            );
            rewrite(
                md,
                rows,
                1581,
                &[(1644, 381.456), (1711, 408.848), (1775, 397.056), (1843, 401.888), (1910, 408.528), (1975, 397.632)],
            );
            rewrite(
                md,
                rows,
                2483,
                &[
                    (2547, 373.824),
                    (2609, 377.568),
                    (2677, 414.912),
                    (2711, 192.736),
                    (2746, 200.352),
                    (2778, 199.776),
                    (2808, 188.8),
                    (2842, 204.416),
                    (2873, 181.888),
                    (2936, 382.912),
                    (3005, 400.048),
                ],
            );
            rewrite(
                md,
                rows,
                3021,
                &[
                    (3084, 371.856),
                    (3148, 400.96),
                    (3210, 380.656),
                    (3279, 400.048),
                    (3343, 400.96),
                    (3405, 380.656),
                    (3453, 273.984),
                ],
            );
            rewrite(
                md,
                rows,
                3933,
                &[
                    (3986, 341.744),
                    (4018, 196.704),
                    (4049, 189.584),
                    (4082, 190.72),
                    (4117, 202.112),
                    (4148, 191.696),
                    (4181, 201.248),
                    (4244, 389.488),
                    (4312, 396.032),
                    (4366, 333.84),
                ],
            );
            &[(0, 50, 10), (0, 410, 6), (1, 50, 11), (1, 410, 6), (2, 50, 25), (3, 50, 21)]
        }
        "die 1 path 260 300" => {
            rewrite(md, rows, 757, &[(824, 397.488), (887, 390.224), (951, 393.952), (1019, 397.488), (1076, 350.048)]);
            rewrite(md, rows, 1794, &[(1858, 407.248), (1920, 384.08), (1951, 182.688)]);
            rewrite(
                md,
                rows,
                2844,
                &[
                    (2874, 183.008),
                    (2907, 185.648),
                    (2940, 201.216),
                    (2971, 196.544),
                    (3010, 236.56),
                    (3050, 243.072),
                    (3115, 378.944),
                    (3177, 382.448),
                    (3237, 370.464),
                ],
            );
            rewrite(
                md,
                rows,
                4250,
                &[(4277, 176.752), (4313, 206.928), (4348, 202.112), (4383, 217.504), (4420, 235.056), (4427, 39.072)],
            );
            &[(0, 50, 11), (0, 410, 6), (1, 50, 11), (1, 410, 7), (2, 50, 25), (3, 50, 18)]
        }
        _ => return Some(expected),
    };
    let mut rows = rows.iter_mut();
    for &(page, top, count) in bands {
        for i in 0..count {
            let row = rows.next().unwrap();
            row[0] = json!(page);
            let line = &mut row[3];
            let start = line["source"][0].as_u64().unwrap() as usize;
            let y = top + i * 20;
            let mut x = if start == 0 || md[..start].ends_with('\n') { 74. } else { 50. };
            if page == 3 && (290..410).contains(&y) {
                // On the last face the rectangle and the sloped path
                // leave different amounts of room to the right.
                x += if name.contains("rect") {
                    200.
                } else {
                    [200., 200., 189.6875, 178.2292, 167.9167, 156.4583][(y - 290) / 20]
                };
            }
            line["frame"]["x"] = json!(x);
            line["frame"]["y"] = json!(y);
            line["baseline"] = json!(y + 16);
        }
    }
    assert!(rows.next().is_none());
    for &(page, top, count) in bands {
        expected["columns"][page][3] = json!(top + 20 * count - 50);
    }
    Some(expected)
}

/// Only the source groups whose breaks or natural advances change.
/// The fixtures are ASCII. Line ends are exclusive, with one added
/// hyphen when a word continues on the next line.
fn rewrite(md: &str, rows: &mut Vec<Value>, mut start: usize, ends: &[(usize, f64)]) {
    assert!(md.is_ascii());
    let first = rows.iter().position(|row| row[3]["source"][0] == start).unwrap();
    let last = rows.iter().position(|row| row[3]["source"][1] == ends.last().unwrap().0).unwrap();
    let lines = ends.iter().map(|&(end, width)| {
        start += md[start..].len() - md[start..].trim_start().len();
        let hyphen = md[end..].starts_with(char::is_alphabetic);
        let text = format!("{}{}", &md[start..end], if hyphen { "-" } else { "" });
        let source = [start, end];
        start = end;
        json!([0,0,"paragraph",{"source":source,"text":text,"hyphen":hyphen,"frame":{"width":width,"height":20}}])
    });
    rows.splice(first..=last, lines);
}
