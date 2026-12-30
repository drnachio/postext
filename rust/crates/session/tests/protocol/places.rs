//! A chapter that a session sets with what its longer book gives to it.
use super::*;

fn chapter(h: &mut Host, book: Option<&[u8]>) -> Reply {
    let preset = json!({"version":2,"id":"one","name":"One chapter","chapters":[{"title":"Own","file":"own.md"}],"config":{"layout":{"layoutType":"single"}}});
    json(h, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(h, json!({"op":"file","name":"preset.json"}), preset.to_string().as_bytes());
    json(h, json!({"op":"file","name":"own.md"}), b"# Own\n\n:::toc\n:::\n\nOne word.\n");
    if let Some(book) = book {
        json(h, json!({"op":"file","name":"book.json"}), book);
    }
    call(h, json!({"op":"open","kind":"project"}), &[])
}
fn outline(label: &str, source: usize) -> Vec<u8> {
    let row = json!({"kind":"heading","level":1,"title":"Elsewhere","number":"","pageIndex":7,"pageLabel":label,"headingSource":source});
    json!({"outline":[row]}).to_string().into_bytes()
}
fn page(h: &mut Host) -> String {
    json(h, json!({"op":"page","page":0}), &[]).to_string()
}

#[test]
fn a_project_has_what_its_book_gives_in_a_file_of_the_session() {
    let mut h = Host::default();
    let all = json(&mut h, json!({"op":"capabilities"}), &[]);
    assert!(all["bookContext"] == true && all["placeInBook"] == true);
    let build = all["build"].as_str().unwrap();
    assert!(build.len() == 16 && build.bytes().all(|b| b.is_ascii_hexdigit()), "{build}");
    assert_eq!(chapter(&mut h, Some(&outline("viii", 0))).status, JSON);
    json(&mut h, json!({"op":"compose"}), &[]);
    let words = page(&mut h);
    assert!(words.contains("Elsewhere") && words.contains("viii"), "{words}");
    assert!(words.contains(r#""bookPage":7"#), "{words}");
    // The book is not a part of the project that is saved.
    let saved = call(&mut h, json!({"op":"bundle"}), &[]);
    let mut other = Host::default();
    json(&mut other, json!({"op":"font","family":"EB Garamond"}), ROMAN);
    json(&mut other, json!({"op":"open","kind":"bundle"}), &saved.bytes);
    json(&mut other, json!({"op":"compose"}), &[]);
    assert!(!page(&mut other).contains("Elsewhere"));
}

#[test]
fn a_book_of_another_form_is_not_opened() {
    let mut h = Host::default();
    assert_eq!(chapter(&mut h, Some(b"{\"outline\":7}")).status, FAILURE);
}

#[test]
fn a_document_moves_in_its_book_without_opening_it_again() {
    let mut h = Host::default();
    assert_eq!(chapter(&mut h, None).status, JSON);
    json(&mut h, json!({"op":"compose"}), &[]);
    assert_eq!(call(&mut h, json!({"op":"treeChanges"}), &[]).status, BINARY);
    let mut place = |start: Value, revision: u64, book: &[u8]| {
        json(&mut h, json!({"op":"placeInBook","revision":revision,"start":start}), book)
    };
    let start = json!({"pageNumbering":{"startAt":12}});
    let moved = place(start.clone(), 0, &outline("viii", 0));
    assert!(moved["composed"] == true && moved["revision"] == 1 && moved["pages"] == 1, "{moved}");
    // Where the title is written in the other chapter does not print.
    let moved = place(start.clone(), 1, &outline("viii", 40));
    assert!(moved["composed"] == false && moved["revision"] == 2, "{moved}");
    let same = place(start, 2, &outline("viii", 40));
    assert!(same["composed"] == false && same["revision"] == 2, "{same}");
    let changes = call(&mut h, json!({"op":"treeChanges","since":0}), &[]);
    assert_eq!(changes.bytes, call(&mut h, json!({"op":"documentTree"}), &[]).bytes);
    let words = page(&mut h);
    assert!(words.contains("Elsewhere") && words.contains("viii"), "{words}");
    // An edit goes on from the place.
    let edit = json!({"op":"edit","chapter":0,"unit":"utf8","start":0,"end":5,"revision":2});
    assert_eq!(json(&mut h, edit, b"# Its")["revision"], 3);
    assert!(page(&mut h).contains("Elsewhere"));
    err(call(&mut h, json!({"op":"placeInBook","revision":2}), &[]), "stale-revision");
    assert_eq!(call(&mut h, json!({"op":"placeInBook"}), &[]).status, FAILURE);
    assert_eq!(call(&mut h, json!({"op":"placeInBook","revision":3,"start":4}), &[]).status, FAILURE);
    assert_eq!(call(&mut h, json!({"op":"placeInBook","revision":3}), b"[]").status, FAILURE);
    assert!(page(&mut h).contains("Elsewhere"));
    // Without a book the chapter is a document of its own again.
    assert_eq!(json(&mut h, json!({"op":"placeInBook","revision":3}), &[])["composed"], true);
    assert!(!page(&mut h).contains("Elsewhere"));
}
