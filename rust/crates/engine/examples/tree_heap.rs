//! Count the allocations needed to send an already composed document to a
//! PVDT v1 reader. Use a fresh process for each book.
//!
//!     tree_heap BOOK.postext [FRAME.pvdt]
#[path = "support/heap.rs"]
mod heap;
#[allow(dead_code)]
mod support;
use postext_engine::{Engine, OpenOptions};
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("expected a .postext archive")?;
    let engine = Engine::with_fonts(support::fonts()?);
    let doc = OpenOptions::default().open(std::fs::read(path)?.into())?;
    let book = engine.compose(&doc)?;
    heap::start();
    let frame = book.document_frame()?;
    let [requests, bytes, peak] = heap::read();
    if let Some(output) = std::env::args_os().nth(2) {
        use std::io::Write;
        std::fs::File::create_new(output)?.write_all(&frame)?;
    }
    println!("{}", json!({"pages":book.page_count(),"size":frame.len(),"requests":requests,"bytes":bytes,"peak":peak}));
    Ok(())
}
