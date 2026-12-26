//! Scores drawn in the process, against the drawings of 1.x.
#![cfg(feature = "music")]
use postext::engine::{FontLibrary, ScoreRequest};
use postext::music::{self, Engraver};
use postext::{CancellationToken, Document, Engine};

const TUNE: &str = include_str!("music/tune.abc");

fn request(format: &str, source: &str) -> ScoreRequest {
    ScoreRequest {
        format: format.into(),
        source: source.into(),
        width: 480.5,
        staff_size: 24.,
        music_font: "Bravura".into(),
        text_font: "Open Sans".into(),
        spacing: 1.,
        bar_numbers: "system".into(),
    }
}

/// `tune.svgs` has a system on each line, written by `renderScore` of 1.x
/// with the same request and the metrics of Times New Roman.
#[test]
fn a_score_is_the_one_that_1x_draws() {
    let fonts = FontLibrary::bundled().unwrap();
    let requests = [request("abc", TUNE), request("abc", TUNE)];
    let drawn = Engraver::shared().engrave(&requests, &fonts, &CancellationToken::new());
    let expected: Vec<_> = include_str!("music/tune.svgs").lines().collect();
    for score in drawn {
        let score = score.unwrap();
        assert_eq!((score.title.as_deref(), score.composer.as_deref()), (Some("River tune"), Some("Trad.")));
        let systems: Vec<_> = score.systems.iter().map(|s| &*s.svg).collect();
        assert_eq!(systems, expected);
    }
}

#[test]
fn a_notation_that_cannot_be_read_does_not_stop_the_others() {
    let fonts = FontLibrary::bundled().unwrap();
    let mut every = request("abc", TUNE);
    every.bar_numbers = "every".into();
    let mut none = request("abc", TUNE);
    none.bar_numbers = "none".into();
    let requests = [request("mei", "<mei><broken"), every, none];
    let drawn = Engraver::shared().engrave(&requests, &fonts, &CancellationToken::new());
    assert!(drawn[0].is_err());
    let numbers = |i: usize| {
        let systems = &drawn[i].as_ref().unwrap().systems;
        systems.iter().map(|s| s.svg.matches("font-style=\"italic\" text-anchor=\"middle\"").count()).sum::<usize>()
    };
    assert!(numbers(1) > numbers(2) + 5, "{} {}", numbers(1), numbers(2));
}

#[test]
fn a_document_is_composed_with_its_music() {
    let text = format!("Before.\n\n```abc\n{TUNE}```\n\nAfter.\n\n```mei\n<mei><broken\n```\n");
    let mut session = Engine::with_fonts(FontLibrary::bundled().unwrap()).session(Document::markdown(text)).unwrap();
    let cancel = CancellationToken::new();
    let done = music::compose(&mut session, &cancel, |_| {}).unwrap();
    assert_eq!(done.failures.len(), 1);
    assert_eq!(&*done.failures[0].request.format, "mei");
    assert_eq!(done.snapshot.document().engravings().len(), 1);
    assert_eq!(done.snapshot.score_requests().len(), 1);
}
