use super::*;

/// The edits since a reading have a limit, so a reader that never comes
/// back does not make the session larger with each edit.
#[test]
fn a_reader_that_comes_back_after_many_edits_has_the_whole_tree() {
    let mut h = Host::default();
    json(&mut h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut h, json!({"op":"open"}), "One page.\n\n:::pagebreak\n\nAnother page.".as_bytes());
    json(&mut h, json!({"op":"compose"}), &[]);
    let read = |h: &mut Host, command: Value| {
        let reply = call(h, command, &[]);
        assert_eq!(reply.status, BINARY);
        reply.bytes
    };
    read(&mut h, json!({"op":"treeChanges"}));
    let mut revision = 0;
    for (count, whole) in [(1024, false), (1025, true), (3, false)] {
        let since = revision;
        for _ in 0..count {
            let word: &[u8] = if revision % 2 == 0 { b"leaf" } else { b"page" };
            let edit = json!({"op":"edit","chapter":0,"unit":"utf8","start":4,"end":8,"revision":revision});
            revision = json(&mut h, edit, word)["revision"].as_u64().unwrap();
        }
        let changes = read(&mut h, json!({"op":"treeChanges","since":since}));
        assert_eq!(changes == read(&mut h, json!({"op":"documentTree"})), whole, "{count}");
    }
}
