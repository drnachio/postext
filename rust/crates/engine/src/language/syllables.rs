//! Syllable patterns for six Cyrillic orthographies without a bundled trie.
use std::fmt::Write;

pub(super) fn patterns(tag: &str) -> Option<String> {
    let (vowels, consonants) = match tag {
        "kk" => ("аәеёиоөуұүыіэюя", "бвгғджзйкқлмнңпрстфхһцчшщ"),
        "ky" => ("аеёиоөуүыэюя", "бвгджзйклмнңпрстфхцчшщ"),
        "tt" => ("аәеёиоөуүыэюя", "бвгджҗзйклмнңпрстфхһцчшщ"),
        "ba" => ("аәеёиоөуүыэюя", "бвгғдҙжзйкҡлмнңпрсҫтфхһцчшщ"),
        "tg" => ("аеёиӣоуӯэюя", "бвгғджзйкқлмнпрстфхҳчҷш"),
        "mk" => ("аеиоу", "бвгдѓжзѕјклљмнњпрстќфхцчџш"),
        _ => return None,
    };
    let mut s = String::new();
    for c in consonants.chars() {
        for v in vowels.chars() {
            writeln!(s, "1{c}{v}").unwrap();
        }
    }
    for a in vowels.chars() {
        for b in vowels.chars() {
            writeln!(s, "{a}1{b}").unwrap();
        }
    }
    s.push_str("8ь\n8ъ\n");
    for c in consonants.chars() {
        for m in ['ь', 'ъ'] {
            for v in vowels.chars() {
                writeln!(s, "1{c}{m}{v}\n{c}{m}8{v}").unwrap();
            }
        }
    }
    match tag {
        "kk" => {
            let vowels = vowels.replace('у', "");
            for a in vowels.chars() {
                for b in vowels.chars() {
                    writeln!(s, "{a}3у4{b}").unwrap();
                }
            }
            for a in vowels.chars().filter(|c| *c != 'и') {
                for b in consonants.chars().chain(['_']) {
                    writeln!(s, "{a}2у{b}").unwrap();
                }
            }
        }
        "ky" => {
            for v in "аоөуүэ".chars() {
                writeln!(s, "{v}4{v}").unwrap();
            }
        }
        "mk" => {
            let obstruents = "бвгдѓжзѕкпстќфхцчџш";
            for o in obstruents.chars() {
                for l in "рлв".chars().filter(|&l| l != o) {
                    for v in vowels.chars() {
                        writeln!(s, "1{o}2{l}{v}").unwrap();
                    }
                }
            }
            for o in obstruents.chars() {
                for c in obstruents.chars() {
                    writeln!(s, "{o}р1{c}").unwrap();
                }
            }
        }
        _ => (),
    }
    Some(s)
}
