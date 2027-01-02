//! What the author is told about objects that ask for text beside them.
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, px, view};
use serde_json::{Value, json};

/// Reason, page, and the object or the box of each notice.
fn told(text: &str, own: Value, more: &[Value]) -> Vec<(String, usize, String)> {
    let boxes = json!([{"id":"note","name":"Note","placement":"here","label":{"enabled":false}}]);
    let mut config = json!({ "calloutStyles": boxes });
    for (key, value) in own.as_object().unwrap() {
        config[key] = value.clone();
    }
    let v = view(text, config, more);
    let row = |d: &postext_engine::Diagnostic| {
        let known = d.details.as_ref().unwrap();
        let word = |key: &str| known.get(key).and_then(|v| v.as_str()).map(str::to_owned);
        let boxed = word("box");
        assert!(boxed.is_none() || d.source.is_some(), "a box without its place");
        (word("reason").unwrap(), d.page.unwrap(), boxed.or(word("resourceId")).unwrap())
    };
    v.diagnostics().iter().filter(|d| d.code == "textWrap").map(row).collect()
}
fn row(reason: &str, page: usize, who: &str) -> (String, usize, String) {
    (reason.into(), page, who.into())
}
fn picture(placement: Value) -> Value {
    json!({"id":"hive","typeId":"figure","kind":"svg","createdAt":0,"updatedAt":0,"placement":placement,
        "svg":{"fileId":"bee.svg","width":40,"height":20}})
}

#[test]
fn bottom_wraps_lend_room_to_lines_but_keep_their_ink_clear() {
    let config = json!({
        "page":{"width":px(488.),"height":px(600.),
            "margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.)},
        "calloutStyles":[{"id":"note","label":{"enabled":false}}]
    });
    let figure = |id: &str, side: &str| {
        json!({"id":id,"typeId":"figure","kind":"svg","svg":{"fileId":"bee.svg","width":300,"height":120},
            "caption":"The garden.","placement":{"position":"bottom","width":0.3,"wrap":side}})
    };
    let both = "As :ref{id=\"a\"} shows. The river rises in the hills and runs for many miles.\n\n\
        As :ref{id=\"b\"} shows. It runs through a valley before it meets the sea.\n\nThe end.";
    for (side, other) in [("start", "end"), ("end", "start")] {
        for b in [side, other] {
            let v = view(both, config.clone(), &[figure("a", side), figure("b", b)]);
            assert_eq!(v.page_count(), 1);
            let page = v.page(0).unwrap();
            let floats = page.floats().map(|f| f.page_bounds()).collect::<Vec<_>>();
            assert_eq!(floats.len(), 2);
            let (a, second) = (floats[0], floats[1]);
            assert!(!a.intersects(second), "{a:?} {second:?}");
            assert_eq!((a.bottom() - second.bottom()).abs() < 0.01, side != b);
        }
        for kind in ["foot", "chapter", "box"] {
            let mut cfg = config.clone();
            let mut figures = Vec::new();
            let text = if kind == "box" {
                format!(
                    ":::callout{{type=\"note\" wrap=\"{side}\" width=\"0.3\" placement=\"bottom\"}}\nThe river rises in the hills.\n:::\n\n"
                )
            } else {
                figures.push(figure("a", side));
                "As :ref{id=\"a\"} shows. ".to_owned()
            };
            if kind == "chapter" {
                cfg["footnotes"] = json!({"placement":"chapterEnd"});
            }
            let source = text + "The river rises here.\n\nIt runs to the sea.[^n]\n\n[^n]: At the harbour.";
            let v = view(&source, cfg, &figures);
            assert_eq!(v.page_count(), 1);
            let p = v.page(0).unwrap();
            let foot = p.floats().next().unwrap().page_bounds();
            let note = p.notes().next().unwrap();
            let end = note.lines.last().unwrap().bounds.bottom();
            assert!(end < foot.y, "{kind} {side} {end} {foot:?}");
            assert!(p.note_areas[0].rule.unwrap().0.bottom() < foot.y);
            assert!(note.lines[0].text().contains("harbour"));
        }
    }
}

#[test]
fn a_box_that_leaves_no_room_for_text_is_named_wherever_it_stands() {
    let wide = |place: &str| {
        format!("{STORY}\n\n:::callout{{type=\"note\" wrap=\"left\" width=\"0.9\"{place}}}\nOne.\n:::\n\n{STORY}")
    };
    for place in ["", " placement=\"top\"", " placement=\"bottom\""] {
        let found = told(&wide(place), json!({}), &[]);
        assert_eq!(found, [row("tooNarrow", found[0].1, "note")], "{place}");
    }
}

#[test]
fn a_picture_that_leaves_its_page_tells_so_and_that_its_outline_is_unknown() {
    let long = [STORY; 7].join(" ");
    let text = format!("{long}\n\n::resource{{id=\"hive\"}}\n\n{STORY}");
    let pic = picture(json!({"position":"here","wrap":"contour","align":"left","width":0.5}));
    assert_eq!(
        told(&text, json!({}), std::slice::from_ref(&pic)),
        [row("moved", 1, "hive"), row("noContour", 1, "hive")]
    );
    // The author ended the page, so nothing pushed the picture out of it.
    let text = format!("{STORY}\n\n:::pagebreak\n\n::resource{{id=\"hive\"}}\n\n{STORY}");
    assert_eq!(told(&text, json!({}), &[pic]), [row("noContour", 1, "hive")]);
}

#[test]
fn a_refused_picture_is_told_of_on_the_page_that_the_text_was_at() {
    let long = [STORY; 7].join(" ");
    let text = format!("{long}\n\n::resource{{id=\"hive\"}}\n\n{STORY}");
    let pic = picture(json!({"position":"here","wrap":"left","width":0.95}));
    assert_eq!(told(&text, json!({}), &[pic]), [row("tooNarrow", 0, "hive")]);
}

#[test]
fn a_page_fence_does_not_count_as_a_column_too_short() {
    let story = json!({"name":"story","width":px(480.),"height":px(200.),
        "placement":{"anchor":{"to":"container","edge":"top-left"}}});
    let own = json!({"pageTemplates":[{"id":"p","frames":[story]}]});
    let text = format!("{STORY}\n\n::::page{{template=p}}\n{STORY}\n::::\n\n::resource{{id=\"hive\"}}\n\n{STORY}");
    let pic = picture(json!({"position":"here","wrap":"left","width":0.4}));
    assert_eq!(told(&text, own, &[pic]), []);
}

/// The box that lines may run beside, over `next`.
fn under_a_box(words: usize, next: &str) -> postext_engine::Snapshot {
    let boxes = json!([{"id":"note","name":"Note","placement":"here","label":{"enabled":false}}]);
    let text = ["bees"; 200][..words].join(" ");
    let text = format!(":::callout{{type=\"note\" wrap=\"left\" width=\"0.3\"}}\n{text}\n:::\n\n{next}");
    let pic = picture(json!({"position":"here"}));
    view(&text, json!({ "calloutStyles": boxes }), &[pic])
}

#[test]
fn a_block_too_tall_for_the_rest_of_the_column_goes_on_after_a_box() {
    let next = "::resource{id=\"hive\"}\n\n## The bees leave the hive early and fly\n\nText.";
    let mut moved = false;
    for words in (10..200).step_by(6) {
        let v = under_a_box(words, next);
        for page in 0..v.page_count() {
            for f in v.page(page).unwrap().fragments.iter() {
                assert!(f.bounds.bottom() <= 401., "{words}: {:?} on page {page}", f.bounds);
            }
        }
        moved |= v.page_count() > 1;
    }
    assert!(moved);
}

#[test]
fn a_divided_block_at_the_head_of_a_column_under_a_box_has_no_space_above() {
    let top = |next: &str| {
        let v = under_a_box(10, next);
        let page = v.page(0).unwrap();
        page.fragments.iter().filter(|f| !f.floating).map(|f| f.bounds.y).fold(f64::INFINITY, f64::min)
    };
    let code = "```\nlet a = 1;\nlet b = 2;\n```";
    assert_eq!(top(code), top("::resource{id=\"hive\"}"));
}

#[test]
fn the_room_under_a_wrapped_box_includes_the_start_of_a_kept_paragraph() {
    use postext_engine::vdt::Role;

    let text = format!(
        ":::callout{{type=\"note\" wrap=\"end\" width=\"0.3\"}}\n{STORY} {STORY}\n:::\n\n## At the hive\n\nAfterwards, {STORY} {STORY}"
    );
    let placed = |height, keep| {
        let config = json!({
            "page":{"width":px(500.),"height":px(height),
                "margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.)},
            "headings":{"fontFamily":"EB Garamond","keepWithNext":keep},
            "calloutStyles":[{"id":"note","label":{"enabled":false},"marginTop":px(12.),"marginBottom":px(12.)}]
        });
        let v = view(&text, config, &[]);
        let start = |role, prefix: &str| {
            let begins = |f: &postext_engine::Fragment| {
                f.role == role && f.lines.first().is_some_and(|l| l.text().contains(prefix))
            };
            v.pages().find(|p| p.fragments.iter().any(begins)).unwrap().index
        };
        (start(Role::Heading(2), "hive"), start(Role::Paragraph, "Afterwards"))
    };
    // At 560 even the title has to move. At 660 two lines fit below it.
    for keep in [false, true] {
        assert_eq!(placed(560., keep), (1, 1));
        assert_eq!(placed(660., keep), (0, 0));
    }
    assert_eq!(placed(600., false), (0, 1));
    assert_eq!(placed(600., true), (1, 1));
}

/// A level closing band took the second title away from the first one, and
/// the chapter could not be composed.
#[test]
fn titles_over_a_box_stay_together_when_the_columns_are_cut() {
    let boxes = json!([{"id":"note","name":"Note","placement":"here","label":{"enabled":false}}]);
    let words = "the hive early and fly over the wide garden while the gardener counts them one by one until noon and \
        writes the number in a small book kept under the bench by the door of";
    for wrap in ["", " wrap=\"end\""] {
        for width in [0.3, 0.4, 0.5, 0.6, 1.] {
            let text = format!(
                "- The bench by\n\n### The door\n\n## In a small book kept\n\n:::callout{{type=\"note\"{wrap} width=\"{width}\"}}\nThe {words}.\n:::"
            );
            for layout in ["double", "oneAndHalf"] {
                let config = json!({"layout":{"layoutType":layout,"gutterWidth":px(24.)},"calloutStyles":boxes});
                assert!(view(&text, config, &[]).page_count() > 0);
            }
        }
    }
}

#[test]
fn a_refused_picture_after_a_column_of_nothing_but_a_box_names_that_page() {
    let boxed = |n: usize| {
        let words = ["bees"; 400][..n].join(" ");
        format!(
            ":::callout{{type=\"note\" wrap=\"left\" width=\"0.3\"}}\n{words}\n:::\n\n::resource{{id=\"hive\"}}\n\nText."
        )
    };
    let mut pic = picture(json!({"position":"here","wrap":"left","width":0.95}));
    pic["svg"]["height"] = json!(30);
    let pages = |n: usize| {
        let found = told(&boxed(n), json!({}), std::slice::from_ref(&pic));
        found.iter().find(|r| r.2 == "hive").map(|r| r.1)
    };
    let found: Vec<_> = (10..=38).step_by(4).map(pages).collect();
    assert!(found.iter().all(|page| *page == Some(0)), "{found:?}");
}

#[test]
fn the_column_keeps_the_owner_and_gap_on_both_sides_of_the_text() {
    for (direction, side) in [("ltr", "left"), ("rtl", "right")] {
        let own = json!({"direction":direction});
        let picture = picture(json!({"position":"here","wrap":side,"width":0.4,"wrapGap":px(12.)}));
        let set = view(&format!("::resource{{id=\"hive\"}}\n\n{STORY}"), own, &[picture]);
        let page = set.page(0).unwrap();
        let col = &page.columns[0];
        let [ex] = col.exclusions.as_ref() else { panic!("{:?}", col.exclusions) };
        let owner = &page.fragments[ex.fragment];
        assert!(owner.object.is_some());
        assert_eq!(ex.end, side == "right");
        assert!((ex.gap - 12.).abs() < 0.01);
        assert!((ex.width - ex.gap - col.bounds.width * 0.4).abs() < 0.01);
        assert!(ex.contour.is_none());
        let tree = set.document_tree();
        let p = &tree["pages"][0];
        let col = &p["columns"][0];
        let area = &col["exclusions"][0];
        assert_eq!(area["side"], side);
        assert_eq!(area["gap"], 12.);
        let blocks = col["blocks"].as_array().unwrap().iter().chain(p["floats"].as_array().into_iter().flatten());
        assert_eq!(blocks.filter(|b| b["id"] == area["ownerId"]).count(), 1);
    }
}

#[test]
fn a_box_and_an_image_keep_their_exclusions_but_a_refused_wrap_has_none() {
    let source = format!(
        ":::callout{{type=\"note\" wrap=\"left\" width=\"0.4\"}}\nA box of words, long enough for more than one line.\n:::\n\n{STORY}"
    );
    let tree = view(&source, json!({}), &[]).document_tree();
    let page = &tree["pages"][0];
    let area = &page["columns"][0]["exclusions"][0];
    assert_eq!(area["side"], "left");
    assert_eq!(area["ownerId"], page["floats"][0]["id"]);

    let source = format!("::resource{{id=\"hive\"}}\n\n{STORY}");
    let pic = picture(json!({"position":"here","wrap":"left","width":0.99}));
    assert!(view(&source, json!({}), &[pic]).page(0).unwrap().columns[0].exclusions.is_empty());

    let mut pic = picture(json!({"position":"here","wrap":"contour","align":"left","width":0.4}));
    pic["contour"] = json!({"points":[{"x":0,"y":0},{"x":1,"y":0},{"x":0,"y":1}],"margin":px(3.)});
    let set = view(&source, json!({}), &[pic]);
    let tree = set.document_tree();
    let outline = &tree["pages"][0]["columns"][0]["exclusions"][0]["contour"];
    let rows = outline["spans"].as_array().unwrap();
    // The triangle narrows all the way to its foot. The fixed caption
    // under it has a rectangular band that spans the whole picture.
    let (caption, triangle) = rows.split_last().unwrap();
    let right = |row: &Value| row["right"].as_f64().unwrap();
    assert!(triangle.len() > 1 && triangle.windows(2).all(|pair| right(&pair[0]) > right(&pair[1])));
    assert_eq!(right(caption), right(&triangle[0]));
    assert_eq!(outline["margin"], 3.);
}

#[test]
fn a_figure_used_for_a_box_title_and_its_style_words_survive_interchange() {
    let style = json!({"id":"key","title":"Read this","icon":{"kind":"resource","resourceId":"hive","size":px(20.)}});
    let set = view(":::callout{type=\"key\"}\nRemember.\n:::", json!({"calloutStyles":[style]}), &[picture(json!({}))]);
    let tree = set.document_tree();
    let frame = &tree["pages"][0]["columns"][0]["blocks"][0];
    assert_eq!(frame["callout"]["iconFileId"], "bee.svg");
    let blocks = frame["designOverlay"]["blocks"].as_array().unwrap();
    let title = blocks.iter().find(|b| b["kind"] == "text").unwrap();
    assert_eq!(title["lines"][0]["text"], "Read this");
    assert!(title["artifact"] != true && title["sourceStart"].is_null());
}
