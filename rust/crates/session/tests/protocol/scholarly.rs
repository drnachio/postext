use super::{BINARY, BOOK, Host, call, err, json};

#[test]
fn scholarly_record_returns_the_xml_metadata_and_matching_binary_companions_without_layout() {
    let h = &mut Host::default();
    json(h, json!({"op":"open"}), BOOK);
    let request = json!({"op":"scholarlyRecord","format":"bits","scholarly":{"assetDir":"media"}});
    let record = json(h, request.clone(), &[]);
    assert!(record["metadata"]["title"].is_string());
    assert!(record["abstractText"].is_array());
    assert!(record["references"].is_array());
    assert!(record["warnings"].is_array());
    assert_eq!(record["assetIds"], json!(["lantern"]));
    assert!(record["xml"].as_str().unwrap().contains("media/lantern.svg"));
    let asset = json!({"op":"companion","index":0});
    let image = call(h, asset.clone(), &[]);
    assert_eq!(image.status, BINARY);
    for command in [
        json!({"op":"scholarlyRecord","format":"html"}),
        json!({"op":"scholarlyRecord","format":"bits","hostFigures":"no"}),
        json!({"op":"scholarlyRecord","format":"jats","scholarly":{"package":"meca"}}),
        json!({"op":"scholarlyRecord","format":"bits","scholarly":{"withPdf":true}}),
    ] {
        err(call(h, command, &[]), "configuration");
    }
    let mut limited = request.clone();
    limited["maxBytes"] = 64.into();
    err(call(h, limited, &[]), "limit");
    assert_eq!(call(h, asset, &[]).bytes, image.bytes);
    let mut export = request;
    export["op"] = "export".into();
    assert_eq!(call(h, export, &[]).bytes, record["xml"].as_str().unwrap().as_bytes());
}

#[test]
fn scholarly_record_preserves_the_article_and_leaves_a_synthetic_title_out_of_an_untitled_book() {
    let h = &mut Host::default();
    let article = include_bytes!("../../../../../packages/postext/src/jats/__fixtures__/article.md");
    json(h, json!({"op":"open"}), article);
    let record = json(h, json!({"op":"scholarlyRecord","format":"jats"}), &[]);
    assert!(record["metadata"]["title"].is_string());
    assert_eq!(record["references"].as_array().unwrap().len(), 2);
    assert!(!record["abstractText"].as_array().unwrap().is_empty());
    let h = &mut Host::default();
    json(h, json!({"op":"open","name":"Technical name"}), b"Just a paragraph.");
    let record = json(h, json!({"op":"scholarlyRecord","format":"bits","omitImplicitTitle":true}), &[]);
    assert!(!record["xml"].as_str().unwrap().contains("Technical name"));
    assert!(record["warnings"].as_array().unwrap().iter().any(|w| w["code"] == "missingTitle"));
}

#[test]
fn scholarly_figures_are_requested_by_index_and_do_not_leak_into_the_next_export() {
    let h = &mut Host::default();
    json(h, json!({"op":"open"}), BOOK);
    let list = json!({"op":"scholarlyFigures"});
    let file = json!({"op":"scholarlyFigure","index":0,"format":"svg"});
    let finish = json!({"op":"scholarlyRecord","format":"bits","hostFigures":true});
    let asset = json!({"op":"companion","index":0});
    err(call(h, file.clone(), b"no plan"), "configuration");
    assert_eq!(json(h, list.clone(), &[]), json!(["lantern"]));
    err(call(h, json!({"op":"scholarlyFigure","index":1,"format":"png"}), b"wrong"), "configuration");
    let picture = b"<svg><text>supplied</text></svg>";
    json(h, file.clone(), picture);
    // A failed attempt to replace the host file leaves its bytes intact.
    let mut invalid = file.clone();
    invalid["width"] = 1.into();
    invalid["height"] = 2.into();
    err(call(h, invalid, &[0; 7]), "export");
    let result = json(h, finish.clone(), &[]);
    assert_eq!(result["assetIds"], json!(["lantern"]));
    assert_eq!(call(h, asset.clone(), &[]).bytes, picture);
    err(call(h, finish.clone(), &[]), "configuration");
    assert_eq!(call(h, asset.clone(), &[]).bytes, picture);
    json(h, list, &[]);
    json(h, json!({"op":"closeDocument"}), &[]);
    json(h, json!({"op":"open"}), BOOK);
    err(call(h, finish, &[]), "configuration");
    assert_eq!(call(h, json!({"op":"export","format":"bits"}), &[]).status, BINARY);
    assert_ne!(call(h, asset, &[]).bytes, picture);
}

#[test]
fn markdown_figures_share_one_host_file_but_keep_their_own_ids_and_words() {
    let h = &mut Host::default();
    let manifest = json!({"version":2,"name":"Proofs","id":"proofs","configVersion":postext_engine::CONFIG_VERSION,
        "chapters":[{"file":"p.md","title":"Proofs"}],
        "resources":[{"id":"chart","typeId":"figure","kind":"svg","svg":{"fileId":"host-file"},
        "altText":"Catalogue","alt":"Catalogue","decorative":true}]});
    let source = b"# Proofs\n\n![Left strip](chart.svg)\n\n![Right strip](./chart.svg)\n";
    let picture = br#"<svg xmlns="http://www.w3.org/2000/svg"><title>Sample</title></svg>"#;
    json(h, json!({"op":"file","name":"preset.json"}), manifest.to_string().as_bytes());
    json(h, json!({"op":"file","name":"p.md"}), source);
    json(h, json!({"op":"file","name":"host-file"}), picture);
    json(h, json!({"op":"open","kind":"project"}), &[]);
    for format in ["jats", "bits"] {
        let list = json!({"op":"scholarlyFigures"});
        let request = json!({"op":"scholarlyRecord","format":format,"hostFigures":true});
        assert_eq!(json(h, list.clone(), &[]), json!(["chart"]));
        // A missing host file must still be reported, even with a local copy.
        let missing = json(h, request.clone(), &[]);
        assert!(missing["warnings"].to_string().contains("figureMissing"));
        assert_eq!(missing["assetIds"], json!([]));
        json(h, list, &[]);
        json(h, json!({"op":"scholarlyFigure","index":0,"format":"svg"}), picture);
        let record = json(h, request, &[]);
        let xml = record["xml"].as_str().unwrap();
        assert_eq!(record["assetIds"], json!(["chart", "chart"]));
        assert!(!record["warnings"].to_string().contains("figureMissing"));
        assert_eq!(xml.matches("<graphic ").count(), 2);
        let paths: Vec<_> = xml.split("<graphic xlink:href=\"").skip(1).map(|p| p.split('"').next().unwrap()).collect();
        assert_eq!(paths.len(), 2);
        assert_ne!(paths[0], paths[1]);
        assert!(xml.contains("<alt-text>Left strip</alt-text>"));
        assert!(xml.contains("<alt-text>Right strip</alt-text>"));
        assert!(!xml.contains("Catalogue"));
        for index in 0..2 {
            assert_eq!(call(h, json!({"op":"companion","index":index}), &[]).bytes, picture);
        }
        let direct = json(h, json!({"op":"scholarlyRecord","format":format}), &[]);
        assert_eq!(direct["xml"], record["xml"]);
        assert_eq!(direct["assetIds"], record["assetIds"]);
    }
}
