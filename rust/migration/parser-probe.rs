//! Measure admission to the original Rust parser before any host fallback.
//! One little-endian byte count then UTF-8 bytes per input, repeatedly.
use postext_parse::{ChapterArena, ChapterParser, arena::*};
use std::io::{self, Read};

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut parser = ChapterParser::new();
    let mut arena = ChapterArena::new();
    let mut size = [0; 4];
    while input.read(&mut size[..1])? == 1 {
        input.read_exact(&mut size[1..])?;
        let mut bytes = vec![0; u32::from_le_bytes(size) as usize];
        input.read_exact(&mut bytes)?;
        let text = std::str::from_utf8(&bytes).unwrap();
        let options = OPT_FENCES | OPT_GFM | OPT_DIAGRAMS | OPT_SCORES;
        if !parser.parse(text, options, &mut arena) {
            println!("chapter-fallback");
        } else if arena.ts_inline_blocks != 0 {
            println!("inline-fallback");
        } else {
            println!("accepted");
        }
    }
    Ok(())
}
