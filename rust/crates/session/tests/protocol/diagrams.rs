use super::{BINARY, ROMAN, call, err, json};
use postext_session::Host;
use serde_json::Value;

const CELLS: &[u8] = include_bytes!("../../../../../packages/postext/src/__tests__/fixtures/measurement/Unit500.ttf");

#[test]
fn diagram_preview_uses_the_book_slot_without_replacing_the_editable_page() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open","editing":true}), b"My paragraph.");
    let before = json(&mut h, json!({"op":"compose"}), &[]);
    let page = call(&mut h, json!({"op":"pageTree","page":0}), &[]);
    assert_eq!(page.status, BINARY);
    assert_eq!(json(&mut h, json!({"op":"capabilities"}), &[])["diagramPreview"], true);
    let mut command = json!({"op":"diagramPreview","width":120.0,"revision":before["revision"]});
    let resource = json!({"typeId":"figure","caption":"A map","diagram":{"source":"flowchart LR\n A[First] --> B[Second]\n B --> C[Third]", "format":"mermaid","nudge":{"Gone":{"x":1,"y":1}}}});
    let data = resource.to_string();
    let preview = json(&mut h, command.clone(), data.as_bytes());
    assert_eq!(preview["diagram"]["type"], "flowchart");
    assert_eq!(preview["diagram"]["nodes"].as_array().unwrap().len(), 3);
    let width = preview["systems"][0]["system"]["widthPx"].as_f64().unwrap();
    let scale = preview["diagram"]["scale"].as_f64().unwrap();
    assert!(width > 120. && (width * scale - 120.).abs() < 1e-6);
    assert!(
        preview["diagram"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["problem"] == "staleHint" && d["name"] == "Gone")
    );
    command["fit"] = false.into();
    assert_eq!(json(&mut h, command.clone(), data.as_bytes())["diagram"]["scale"], 1.0);
    err(call(&mut h, command.clone(), b"{}"), "configuration");
    command["width"] = 0.into();
    err(call(&mut h, command.clone(), data.as_bytes()), "configuration");
    command["revision"] = (before["revision"].as_u64().unwrap() + 1).into();
    err(call(&mut h, command, data.as_bytes()), "stale-revision");
    assert_eq!(json(&mut h, json!({"op":"summary"}), &[]), before);
    assert_eq!(call(&mut h, json!({"op":"pageTree","page":0}), &[]).bytes, page.bytes);
}

fn diagram(source: &str) -> Value {
    json!({
        "source":source, "format":"mermaid", "width":205.4, "lang":"en",
        "diagrams":{"theme":"book","fit":"column","print":{"minStrokeWidth":{"value":3,"unit":"px"}}},
        "book":{"dpi":96,"bodyFamily":"Cells","bodySizePx":19.2,"monoFamily":"Cells","textHex":"#222222","inkHex":"#334455"}
    })
}

fn render(host: &mut Host, req: &Value) -> Value {
    json(host, json!({"op":"diagramRender"}), &serde_json::to_vec(req).unwrap())
}

#[test]
fn diagram_items_keep_precision_links_and_the_print_minimum() {
    let mut host = Host::default();
    assert_eq!(json(&mut host, json!({"op":"capabilities"}), &[])["diagramRender"], true);
    json(&mut host, json!({"op":"font","family":"Cells"}), CELLS);
    let req = diagram("flowchart LR\nA[First] --> B[Second] --> C[Third]\nclick A \"#top\" \"Jump\"");
    let out = render(&mut host, &req);
    assert_eq!(out["kind"], "flowchart");
    assert_eq!(out["nodes"][0]["link"], "#top");
    assert_eq!(out["nodes"][0]["tooltip"], "Jump");
    let drawing = &out["drawing"];
    assert_eq!(drawing["textFont"], "Cells");
    let width = drawing["widthPx"].as_f64().unwrap();
    assert!(width > 205.4);
    let floor = 3. * width / 205.4;
    assert!((out["minStroke"].as_f64().unwrap() - floor).abs() < 1e-8);
    let items = drawing["items"].as_array().unwrap();
    assert!(items.iter().any(|i| i["text"] == "First" && i["anchor"] == "middle"));
    assert!(items.iter().filter_map(|i| i["strokeWidth"].as_f64()).all(|w| w >= floor - 1e-8));
    json(&mut host, json!({"op":"open"}), b"An independent book.");
    json(&mut host, json!({"op":"compose"}), &[]);
    let page = json!({"op":"pageTree","page":0});
    let before = call(&mut host, page.clone(), &[]).bytes;
    assert_eq!(render(&mut host, &req), out);
    assert_eq!(call(&mut host, page, &[]).bytes, before);
}

#[test]
fn diagram_label_queries_are_local_to_a_request() {
    let mut host = Host::default();
    let mut req = diagram("flowchart LR\nA[Same] --> B[Same]");
    req["widths"] = json!([]);
    let first = render(&mut host, &req);
    let mut answers = first["measure"].clone();
    assert_eq!(answers.as_array().unwrap().iter().filter(|x| x["text"] == "Same").count(), 1);
    for label in answers.as_array_mut().unwrap() {
        assert_eq!(label["face"]["family"], "Cells");
        label["width"] = json!(42);
    }
    req["widths"] = answers;
    let narrow = render(&mut host, &req);
    for label in req["widths"].as_array_mut().unwrap() {
        label["width"] = json!(127);
    }
    let wide = render(&mut host, &req);
    assert!(wide["drawing"]["widthPx"].as_f64().unwrap() > narrow["drawing"]["widthPx"].as_f64().unwrap());
    req["widths"] = json!([]);
    assert_eq!(render(&mut host, &req), first);
}

#[test]
fn an_unreadable_diagram_retains_its_warning_and_bad_arguments_fail() {
    let mut host = Host::default();
    let mut req = diagram("unknownGraph\nA");
    let out = render(&mut host, &req);
    assert_eq!(out["failed"], true);
    assert_eq!(out["drawing"]["items"], json!([]));
    assert_eq!(out["drawing"]["textFont"], "Cells");
    assert!(!out["warnings"].as_array().unwrap().is_empty());
    for key in ["book", "format", "width", "source", "diagrams", "widths"] {
        req[key] = Value::Null;
        err(call(&mut host, json!({"op":"diagramRender"}), &serde_json::to_vec(&req).unwrap()), "configuration");
        req = diagram("flowchart LR\nA");
    }
    err(call(&mut host, json!({"op":"diagramRender"}), b"{"), "configuration");
}

#[test]
fn diagram_readers_can_inspect_incomplete_source_before_registering_fonts() {
    let mut host = Host::default();
    assert_eq!(json(&mut host, json!({"op":"capabilities"}), &[])["diagramParse"], true);
    let dot = json!({"op":"diagramParse","format":"dot"});
    assert_eq!(json(&mut host, dot.clone(), b"// blank"), json!({"ok":false,"error":"empty"}));
    assert_eq!(json(&mut host, dot.clone(), b"strict"), json!({"ok":false,"error":"unknown"}));
    let graph = json(&mut host, dot, b"digraph { a -> b }");
    assert_eq!(graph["diagram"]["model"]["kind"], "flowchart");
    assert!(graph["diagram"].get("title").is_none());
    let mermaid = json!({"op":"diagramParse","format":"mermaid"});
    let sequence = json(&mut host, mermaid.clone(), "sequenceDiagram\nAna->>Ben: ¡Hola!".as_bytes());
    assert_eq!(sequence["diagram"]["model"]["autonumber"], false);
    assert_eq!(sequence["diagram"]["model"]["events"][0]["text"], "¡Hola!");
    assert!(sequence["diagram"]["model"]["events"][0].get("activate").is_none());
    let other = json(&mut host, mermaid, b"\nsankey-beta\nx,y,1");
    assert_eq!(other["error"], "unsupported");
    assert_eq!(other["line"], 2);
    err(call(&mut host, json!({"op":"diagramParse","format":"svg"}), b"<svg/>"), "configuration");
}
