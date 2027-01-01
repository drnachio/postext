//! Damaged commands of the protocol. Every answer has a status that the
//! caller knows, an error has a code, and the session goes on after it.
use postext_session::{BINARY, FAILURE, Host, JSON};
use serde_json::{Value, json};

#[path = "../../engine/tests/common/hostile.rs"]
mod hostile;
use hostile::{Random, damage, endure};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const FRAME: &[u8] = include_bytes!("../../layout/tests/data/edge.pvdt");
const TEXT: &str = "# A title\n\nOne :index[word]{term=a} here[^n].\n\n| A | B |\n| - | - |\n| 1 | 2 |\n\n$x^2$ and 🦉.\n\n[^n]: A note.\n";
const SIGNS: &[&str] = &[
    "\"",
    "{",
    "}",
    "[",
    "]",
    ":",
    ",",
    "0",
    "-1",
    "1e999",
    "4294967296",
    "18446744073709551616",
    "0.5",
    "null",
    "true",
    "\"\"",
    "\\u0000",
    "\\ud800",
    "\"page\":0",
    "\"revision\":0",
    "\"chapter\":9",
    "\"utf16\":1",
    "\"utf8\":1",
];

/// A header and its payload for each kind of command.
fn commands() -> Vec<(Value, &'static str)> {
    let place = |op: &str| json!({"op":op,"page":0,"fragment":0,"line":0,"run":0,"x":200,"y":200,"glyphs":true});
    let mut list = vec![
        (json!({"op":"edit","chapter":0,"start":12,"end":15,"unit":"utf16","revision":0}), "Two *words*"),
        (json!({"op":"edit","chapter":0,"start":0,"end":0,"unit":"utf8","revision":0}), ":::callout\n"),
        (json!({"op":"preview","chapter":0,"start":12,"end":15,"unit":"utf8","revision":0,"glyphs":true}), "é"),
        (json!({"op":"annotation","chapter":0,"block":1,"annotation":0,"fromPage":0,"toPage":1}), ""),
        (json!({"op":"select","selections":[{"anchor":{"chapter":0,"utf8":1},"focus":{"chapter":0,"utf16":40}}]}), ""),
        (json!({"op":"move","motion":"next","chapter":0,"utf8":12,"goal":4}), ""),
        (json!({"op":"caret","chapter":0,"utf16":12,"affinity":"upstream"}), ""),
        (json!({"op":"offset","chapter":0,"utf16":12}), ""),
        (json!({"op":"source","chapter":0,"start":2,"end":9}), ""),
        (json!({"op":"block","chapter":0,"block":1}), ""),
        (json!({"op":"target","key":"a-title"}), ""),
        (json!({"op":"export","format":"svg","page":0,"region":[0,0,50,50]}), ""),
        (json!({"op":"unknownConfigKeys","config":{"layuot":{"a":[1]}}}), ""),
        (json!({"op":"contentInConfig","config":{"header":{"elements":[{"kind":"text","text":"T"}]}}}), ""),
        (json!({"op":"engrave","scores":[{"format":"abc","source":"X:1","width":10,"staffSize":2,"systems":[]}]}), ""),
        (json!({"op":"open","config":{"page":{"dpi":300}},"locale":"es"}), TEXT),
        (json!({"op":"file","name":"preset.json"}), "{\"version\":2,\"id\":\"a\",\"chapters\":[{\"file\":\"a.md\"}]}"),
        (json!({"op":"closeDocument"}), ""),
        (json!({"op":"openCompact"}), "PVDT"),
        (json!({"op":"compactPage","archive":1,"page":0}), ""),
        (json!({"op":"treeChanges","since":0}), ""),
    ];
    for op in
        ["hit", "nearest", "caretAt", "carets", "page", "fragment", "line", "spread", "tabs", "opening", "equation"]
    {
        list.push((place(op), ""));
    }
    for op in
        ["compose", "summary", "documentTree", "pageTree", "diagnostics", "preflight", "review", "fonts", "bundle"]
    {
        list.push((json!({"op":op,"page":0}), ""));
    }
    list
}

/// Lines of `header TAB payload`, one of them damaged at least.
fn script(random: &mut Random) -> Vec<u8> {
    let commands = commands();
    let mut out = vec![];
    for _ in 0..2 + random.below(5) {
        let (header, payload) = &commands[random.below(commands.len())];
        let mut header = header.to_string().into_bytes();
        let mut payload = payload.as_bytes().to_vec();
        if random.below(3) != 0 {
            damage(random, &mut header, SIGNS);
        }
        if random.below(4) == 0 {
            damage(random, &mut payload, &["\n\n", ":::", "|", "[^n]", "$", "{", "\u{feff}"]);
        }
        for part in [&mut header, &mut payload] {
            part.retain(|b| !matches!(b, 0 | b'\t'));
        }
        out.extend(header);
        out.push(b'\t');
        out.extend(payload);
        out.push(0);
    }
    out
}

fn call(host: &mut Host, header: &[u8], payload: &[u8]) -> u32 {
    let input = [header, payload].concat();
    let reply = host.call(&input, header.len());
    match reply.status {
        JSON => drop(serde_json::from_slice::<Value>(&reply.bytes).unwrap()),
        FAILURE => {
            let error: Value = serde_json::from_slice(&reply.bytes).unwrap();
            assert!(error["code"].is_string() && error["message"].is_string(), "{error}");
        }
        status => assert_eq!(status, BINARY),
    }
    reply.status
}

#[test]
fn damaged_commands_leave_a_session_at_work() {
    endure("commands", 400, 256, script, |script| {
        let mut host = Host::default();
        let command = |host: &mut Host, v: Value, payload: &[u8]| call(host, v.to_string().as_bytes(), payload);
        assert_eq!(command(&mut host, json!({"op":"font","family":"EB Garamond"}), ROMAN), JSON);
        assert_eq!(command(&mut host, json!({"op":"openCompact"}), FRAME), JSON);
        assert_eq!(command(&mut host, json!({"op":"open"}), TEXT.as_bytes()), JSON);
        assert_eq!(command(&mut host, json!({"op":"compose"}), &[]), JSON);
        for line in script.split(|&b| b == 0).filter(|l| !l.is_empty()) {
            let at = line.iter().position(|&b| b == b'\t').unwrap_or(line.len());
            call(&mut host, &line[..at], line.get(at + 1..).unwrap_or_default());
        }
        // Any length of the header is refused or read, and the session
        // answers after all of it.
        host.call(script, script.len() / 2);
        host.call(&script[..script.len() / 2], script.len());
        assert_eq!(command(&mut host, json!({"op":"capabilities"}), &[]), JSON);
        command(&mut host, json!({"op":"closeDocument"}), &[]);
        assert_eq!(command(&mut host, json!({"op":"open"}), b"Text."), JSON);
        assert_eq!(command(&mut host, json!({"op":"compose"}), &[]), JSON);
    });
}

#[cfg(any(feature = "web", feature = "publication"))]
#[test]
fn damaged_braille_queries_leave_the_builtin_tables_unchanged() {
    let queries = [
        json!({"op":"brailleNormalize","text":"æ\u{200b}e\u{301}\n "}),
        json!({"op":"brailleWrap","width":5,"first":1,"runover":2,"hyphen":"⠤","text":"⠁⠁⠁⠁⠁⠁⠀⠁"}),
        json!({"op":"brailleText","code":"fr","grade":1,"report":true,
               "pieces":[{"text":"ÉTÉ à 9:05 ☃","italic":true},{"cells":"⠁"},{"text":"æ ☃"}]}),
        json!({"op":"brailleText","code":"es","grade":2,"table":{"id":"es","letters":{"a":"⠚⠃"}},
               "pieces":[{"text":"234ae","bold":true}]}),
    ];
    let valid = br#"{"op":"brailleText","code":"es","grade":1,"pieces":[{"text":"a"}]}"#;
    endure(
        "braille",
        400,
        256,
        move |random| {
            let mut input = queries[random.below(queries.len())].to_string().into_bytes();
            damage(random, &mut input, SIGNS);
            input
        },
        move |input| {
            let mut host = Host::default();
            call(&mut host, input, &[]);
            let answer = host.call(valid, valid.len());
            assert_eq!(answer.status, JSON);
            assert_eq!(serde_json::from_slice::<Value>(&answer.bytes).unwrap(), json!({"cells":"⠁","events":[]}));
        },
    );
}

#[test]
fn damaged_paragraph_requests_leave_the_next_measurement_unchanged() {
    const FACE: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/fixtures/measurement/TestCells.ttf");
    let request = |spans: Value| {
        json!({
            "op":"measureParagraph","font":{"families":["Test"],"px":16},"spans":spans,
            "widths":[36,64],"indents":[2,0],"lineHeight":22,
            "options":{"textAlign":"justify","optimal":true,"breakAt":2}
        })
    };
    let cases = [
        request(json!([{"text":"漢😀字","links":[{"start":1,"end":3,"href":"#x"}]},
            {"text":"甲乙","warichu":{"id":1,"open":"〔","close":"〕","fontString":"400 8px Test"}}])),
        request(json!([{"text":"a"},{"text":"x","script":"sub"},{"text":"y","script":"sup"},
            {"text":"\u{e1a0}","chip":{"spans":[{"text":"A"}],"box":{"fontSizePx":18,"gapPx":4}}}])),
        request(json!([{"text":"§","refPageIndex":0,"refResourceId":"abc"},{"text":"\u{fffc}",
            "math":{"tex":"x"},"mathRender":{"widthPx":18,"svg":"<svg/>"}}])),
        request(json!([{"text":"甲乙\u{200b}丙丁https://example.org/a/test?q=1#entry"}])),
    ];
    let valid = request(json!([{"text":"Abcd"}])).to_string();
    endure(
        "paragraphs",
        400,
        256,
        move |random| {
            let mut input = cases[random.below(cases.len())].to_string().into_bytes();
            damage(random, &mut input, SIGNS);
            input
        },
        move |bytes| {
            let mut host = Host::default();
            assert_eq!(call(&mut host, br#"{"op":"font","family":"Test"}"#, FACE), JSON);
            let before = host.call(valid.as_bytes(), valid.len());
            assert_eq!(before.status, JSON);
            call(&mut host, bytes, &[]);
            let after = host.call(valid.as_bytes(), valid.len());
            assert_eq!(after.status, JSON);
            assert_eq!(before.bytes, after.bytes);
        },
    );
}

#[test]
fn damaged_formula_requests_do_not_affect_a_later_equation() {
    let cases = [
        json!({"op":"formula","format":"drawing","tex":r"\frac{x^2}{y_1}","em":16,"lineBoxPx":12.5}),
        json!({"op":"formula","format":"drawing","tex":r"\text{石} \tag{5}","em":16,"display":true,"containerWidthPx":200}),
        json!({"op":"formula","format":"mathml","tex":r"x < \unknown + \text{é}","display":true}),
        json!({"op":"formula","format":"omml","tex":r"\sqrt{x}","font":"A&B","size":24}),
    ];
    let valid = cases[1].to_string();
    let expected = Host::default().call(valid.as_bytes(), valid.len());
    assert_eq!(expected.status, JSON);
    endure(
        "formula",
        400,
        256,
        move |random| {
            let mut input = cases[random.below(cases.len())].to_string().into_bytes();
            damage(random, &mut input, SIGNS);
            input
        },
        move |bytes| {
            let mut host = Host::default();
            call(&mut host, bytes, &[]);
            let after = host.call(valid.as_bytes(), valid.len());
            assert_eq!(after.status, JSON);
            assert_eq!(after.bytes, expected.bytes);
        },
    );
}
