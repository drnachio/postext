use super::*;
use crate::project::{Chapter, OpenOptions};

fn bundle(value: Value, files: &[(&str, &str)]) -> Document {
    let mut map: BTreeMap<String, Arc<[u8]>> = BTreeMap::new();
    let mut manifest = json!({"version": 2, "id": "x", "name": "X", "configVersion": 29});
    for (key, value) in value.as_object().unwrap() {
        manifest[key] = value.clone();
    }
    map.insert("preset.json".into(), manifest.to_string().into_bytes().into());
    map.extend(files.iter().map(|(name, text)| ((*name).to_owned(), text.as_bytes().into())));
    OpenOptions::default().from_provider(Arc::new(map)).unwrap()
}

fn figure(id: &str, caption: &str) -> Value {
    json!({"id": id, "typeId": "figure", "kind": "table", "caption": caption, "file": format!("figures/{id}.png")})
}

fn book() -> Document {
    bundle(
        json!({
            "locale": "es",
            "chapters": {
                "es": [{"title": "Uno", "file": "es/01-uno.md"}, {"title": "Dos", "file": "es/02-dos.md"},
                    {"title": "Columna", "file": "es/09-columna.md"}, {"title": "Notas", "file": "es/10-notas.md"}],
                "en": [{"title": "One", "file": "en/01-one.md"}],
            },
            "localized": {"en": {"name": "Y", "resources": [{"id": "fig-2-1", "caption": "Hand"}]}},
            "resources": [figure("fig-1-1", ""), figure("fig-2-1", ""), figure("fig-9-1", "")],
            "config": {"customFonts": [{"name": "EB Garamond", "variants": []}],
                "headingStyles": [{"id": "front", "numbered": false}]},
        }),
        &[
            ("es/01-uno.md", "# Uno\n\n::resource{id=\"fig-1-1\"}\n"),
            ("es/02-dos.md", "# Dos\n\nVéase la :ref{id=\"fig-1-1\"}.\n\n::resource{id=\"fig-2-1\"}\n"),
            ("es/09-columna.md", "# Columna {startAt=9}\n\n::resource{id=\"fig-9-1\"}\n"),
            ("es/10-notas.md", "# Notas {style=front}\n"),
            ("en/01-one.md", "# One\n"),
            ("figures/fig-1-1.png", "one"),
            ("figures/fig-2-1.png", "two"),
            ("figures/fig-9-1.png", "nine"),
        ],
    )
}

fn part() -> Document {
    let mut table = figure("tabla-5-1", "Ver :ref{id=\"fig-1-1\"} y :ref{id=\"esquema\"}.");
    table["table"] = json!({"model": {"rows": [[{"content": "x", "image": {"resourceId": "fig-1-1"}}]]}});
    bundle(
        json!({
            "chapters": [{"title": "Dos, corregido", "file": "a.md"}, {"title": "Mano", "file": "b.md"}],
            "resources": [figure("fig-2-1", ""), figure("fig-1-1", "Mano."), table, figure("esquema", ""), figure("suelta", "")],
            "fonts": [{"name": "Barlow", "variants": [{"weight": 400, "style": "normal", "file": "fonts/barlow.ttf"}]}],
            "config": {"customFonts": [{"name": "eb garamond", "variants": []}, {"name": "Lora", "source": "system", "variants": []}]},
        }),
        &[
            ("a.md", "# Dos {startAt=2}\n\n::resource{id=\"fig-2-1\"}\n"),
            (
                "b.md",
                "# Mano {startAt=5 author=\"C. L.\"}\n\n::resource{id=\"fig-1-1\"}\n\nTabla :ref{id=\"tabla-5-1\"}.\n\n::resource{id=\"tabla-5-1\"}\n",
            ),
            ("fonts/barlow.ttf", "font"),
            ("figures/fig-1-1.png", "hand"),
            ("figures/fig-2-1.png", "two again"),
            ("figures/tabla-5-1.png", "table"),
            ("figures/esquema.png", "plan"),
            ("figures/suelta.png", "loose"),
        ],
    )
}

fn text(joined: &Joined, file: &str) -> String {
    String::from_utf8(joined.files[file].to_vec()).unwrap()
}

#[test]
fn a_part_takes_its_places_with_its_resources() {
    let join = Join::new(&book(), vec![Part::Book { name: "part.postext".into(), book: part() }]).unwrap();
    assert_eq!(join.book().iter().map(|c| c.number).collect::<Vec<_>>(), [Some(1), Some(2), Some(9), None]);
    let chapters = join.chapters();
    assert_eq!(chapters[1].resources, ["fig-1-1", "tabla-5-1", "esquema"]);
    let choices = join.propose();
    assert_eq!(choices[0], Choice { action: Action::Replace, target: Target::Number(2) });
    assert_eq!(choices[1], Choice { action: Action::Add, target: Target::Number(5) });
    let review = join.review(&choices, &BTreeMap::new()).unwrap();
    assert_eq!(review.clashes, [Clash { id: "fig-1-1".into(), rename: "fig-1-1-2".into() }]);
    assert_eq!((review.replaces, review.problems, review.bad_names), (vec![Some(1), None], vec![], vec![]));

    let names = BTreeMap::from([("fig-1-1".to_owned(), "fig-5-1".to_owned())]);
    let joined = join.apply(&choices, &names).unwrap();
    assert_eq!(joined.replaced[0].file, "es/02-dos.md");
    assert_eq!(joined.added[0].file, "es/05-mano.md");
    let hand = text(&joined, "es/05-mano.md");
    assert!(hand.starts_with("# Mano {startAt=5 author=\"C. L.\"}\n\n::resource{id=\"fig-5-1\"}"), "{hand}");
    assert!(joined.fonts.iter().any(|name| name == "Barlow"), "{:?}", joined.fonts);
    let manifest: Value = serde_json::from_slice(&joined.files["preset.json"]).unwrap();
    let files: Vec<_> =
        manifest["chapters"]["es"].as_array().unwrap().iter().map(|c| c["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["es/01-uno.md", "es/02-dos.md", "es/05-mano.md", "es/09-columna.md", "es/10-notas.md"]);
    assert_eq!(manifest["chapters"]["en"], book().manifest()["chapters"]["en"]);
    assert_eq!(manifest["localized"]["en"], json!({"name": "Y"}));
    let resource = |id: &str| manifest["resources"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap().clone();
    assert_eq!(resource("fig-1-1")["file"], "figures/fig-1-1.png");
    assert_eq!(resource("fig-5-1")["file"], "figures/fig-1-1-2.png");
    assert_eq!(text(&joined, "figures/fig-1-1-2.png"), "hand");
    assert_eq!(text(&joined, "figures/fig-1-1.png"), "one");
    let table = resource("tabla-5-1");
    assert_eq!(table["caption"], "Ver :ref{id=\"fig-5-1\"} y :ref{id=\"esquema\"}.");
    assert_eq!(table["table"]["model"]["rows"][0][0]["image"]["resourceId"], "fig-5-1");
    assert_eq!(manifest["fonts"][0]["name"], "Barlow");
    assert!(manifest["config"]["customFonts"].as_array().unwrap().iter().any(|f| f["name"] == "Lora"));
    assert!(!joined.files.contains_key("figures/suelta.png"));
    let again = OpenOptions::default().from_provider(Arc::new(joined.files)).unwrap();
    assert_eq!(again.chapter_count(), 5);
}

#[test]
fn loose_chapters_go_by_their_names() {
    let md = |name: &str, text: &str| Part::Markdown { name: name.into(), markdown: text.into() };
    let parts = vec![
        md("10-last.md", "# Last\n"),
        md("03-tres.md", "\u{feff}# Tres\r\n\r\nTexto\r\n"),
        md("00-dedicatoria.md", "Para ti.\n"),
        md("notas.md", "---\ntitle: Notas\n---\n\n# Notas {style=front}\n"),
        md("zeta.md", "# Zeta\n"),
    ];
    let join = Join::new(&book(), parts).unwrap();
    let chapters: Vec<_> = join.chapters().into_iter().map(|c| (c.title, c.number)).collect();
    let expected = [("Dedicatoria", None), ("Tres", Some(3)), ("Last", Some(10)), ("Notas", None), ("Zeta", Some(11))];
    assert_eq!(chapters, expected.map(|(title, number)| (title.to_owned(), number)));
    let choices = join.propose();
    assert_eq!(choices[0], Choice { action: Action::Add, target: Target::Chapter(None) });
    assert_eq!(choices[3], Choice { action: Action::Replace, target: Target::Chapter(Some(3)) });
    let joined = join.apply(&choices, &BTreeMap::new()).unwrap();
    let files: Vec<_> = joined.added.iter().map(|c| c.file.as_str()).collect();
    assert_eq!(files, ["es/03-tres.md", "es/10-last.md", "es/11-zeta.md", "es/00-dedicatoria.md"]);
    assert_eq!(text(&joined, "es/03-tres.md"), "# Tres\n\nTexto\n");
    let order: Vec<_> = OpenOptions::default()
        .from_provider(Arc::new(joined.files))
        .unwrap()
        .chapters()
        .map(|c| c.title.to_string())
        .collect();
    assert_eq!(order, ["Dedicatoria", "Uno", "Dos", "Tres", "Columna", "Last", "Zeta", "Notas"]);
}

#[test]
fn choices_that_do_not_fit_say_why() {
    let join = Join::new(&book(), vec![Part::Book { name: "p".into(), book: part() }]).unwrap();
    let choice = |action, target| Choice { action, target };
    let problems = |a, b| {
        let review = join.review(&[a, b], &BTreeMap::new()).unwrap();
        review.problems.into_iter().map(|issue| (issue.chapter, issue.problem)).collect::<Vec<_>>()
    };
    let skip = choice(Action::Skip, Target::Number(0));
    assert_eq!(problems(choice(Action::Add, Target::Number(9)), skip), [(0, Problem::SameNumber)]);
    assert_eq!(problems(choice(Action::Replace, Target::Number(4)), skip), [(0, Problem::NoSuchChapter)]);
    assert_eq!(problems(skip, choice(Action::Add, Target::Number(0))), [(1, Problem::BadNumber)]);
    assert_eq!(problems(skip, choice(Action::Add, Target::Chapter(None))), [(1, Problem::Numbered)]);
    let twice = choice(Action::Add, Target::Number(4));
    assert_eq!(problems(twice, twice), [(1, Problem::SameNumber)]);
    let names = BTreeMap::from([("fig-1-1".to_owned(), "fig 9".to_owned())]);
    let review = join.review(&join.propose(), &names).unwrap();
    assert_eq!(review.bad_names, ["fig-1-1"]);
    assert!(join.apply(&join.propose(), &names).is_err());
    assert!(join.apply(&[], &BTreeMap::new()).is_err());
    let old = Document::book("a", "en", vec![Chapter::new("a.md", "A", "# A\n")], json!({})).unwrap();
    assert!(Join::new(&old, vec![]).is_ok());
}
