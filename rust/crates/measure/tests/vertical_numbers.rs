//! Same neighbour decisions as an independent search on either side.
use postext_measure::cjk::classes::{upright_digit_candidates, upright_digit_runs};

fn cells(text: &str, digits: u8) -> Vec<(usize, u8)> {
    upright_digit_runs(&text.encode_utf16().collect::<Vec<_>>(), digits).collect()
}

#[test]
fn groups_identifiers_and_mixed_context() {
    assert_eq!(cells("A12 1,000.50 42g 2025 1.2", 2), []);
    assert_eq!(cells("12 2025", 4), [(0, 2), (3, 4)]);
    assert_eq!(cells("12 2025", 0), []);
    assert_eq!(cells("12 pages 3–5 of 17", 2), [(0, 2), (16, 2)]);
    assert_eq!(cells("上午12:30:45开会", 2), [(2, 2), (5, 2), (8, 2)]);
    assert!(cells("said “49” of 32 items", 2).is_empty());
    assert_eq!(cells("A 2 × 4 B", 2), [(2, 1), (6, 1)]);
    assert_eq!(cells("字 1, 2 and 3, 4 B 12", 2), [(2, 1), (5, 1), (18, 2)]);
}

#[test]
fn compare_many_short_contexts_with_independent_neighbour_search() {
    // All length-six strings with adjacent and separated numbers, letters,
    // boundaries and punctuation. This intentionally uses a slower oracle.
    const ALPHABET: &[char] = &['A', '2', ' ', '.', '字', '—', 'β'];
    let mut word = [0; 6];
    for mut n in 0..ALPHABET.len().pow(word.len() as u32) {
        for u in &mut word {
            *u = ALPHABET[n % ALPHABET.len()] as u16;
            n /= ALPHABET.len();
        }
        let letter = |c: &u16| match char::from_u32(u32::from(*c)).unwrap() {
            'A' | 'β' => Some(true),
            '字' => Some(false),
            _ => None,
        };
        let expected = upright_digit_candidates(&word, 2).filter(|&(i, len)| {
            let before = word[..i].iter().rev().find_map(letter);
            let after = word[i + usize::from(len)..].iter().find_map(letter);
            before != Some(true) || after != Some(true)
        });
        assert!(upright_digit_runs(&word, 2).eq(expected), "{word:?}");
    }
}

#[test]
fn consider_a_whole_sequence_of_digits_once_per_side() {
    let source = format!("text {}end", "3 ".repeat(100_000));
    assert!(cells(&source, 2).is_empty());
}
