//! Decode a host-produced PVDT file and write an independently rebuilt
//! copy. Use the external measurement driver for RSS and hash checks.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::vdt::compact::{Encoder, Frame, Limits, OwnedFrame, Value, decode, decode_into, encode};
use serde_json::json;
use std::io::{self, Write};
use std::path::PathBuf;
use timings::Recorder;

fn extension() -> Value<'static> {
    use Value::*;
    Object(vec![
        ("from", String("Rust 🦉")),
        ("10", Bool(false)),
        ("1", Bool(true)),
        ("__proto__", Null),
        ("\u{feff}title", String("\u{feff}title")),
        ("absent", Undefined),
        ("inline", Bytes(&[1, 2, 128, 255])),
        ("vector", Integers(vec![i32::MIN, i32::MAX, -1, 0, 9, 12])),
        ("nested", Array(vec![Number(-0.0), Number(f64::INFINITY), Number(f64::NAN), Number(2.5)])),
        ("bounds", Bounds([1., 2., 3., 4.])),
    ])
}

fn retained(path: &std::path::Path, bytes: &[u8], reps: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut record = Recorder::default();
    let mut current = None;
    for _ in 0..reps {
        current = Some(record.time("open", || OwnedFrame::open(bytes.to_vec()))?);
    }
    let archive = current.unwrap();
    let frame = archive.view();
    let info = frame.info();
    let pages = frame.page_count();
    let blocks = frame.block_count();
    assert!(frame.has_document_arrays() && pages > 0 && blocks > 0);
    println!("@resident");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    for op in ["page", "block", "document"] {
        for i in 0..reps {
            let reply = record.time(op, || {
                let view = archive.view();
                let value = match op {
                    "page" => view.page(pages * 3 / 4)?.unwrap(),
                    "block" => view.block(blocks * 3 / 4)?.unwrap(),
                    _ => return archive.canonical_bytes().map(<[u8]>::to_vec),
                };
                encode(&value)
            })?;
            if i + 1 == reps {
                if op == "document" {
                    assert!(reply == bytes);
                    std::fs::write(path, reply)?;
                } else {
                    std::fs::write(path.with_extension(format!("{op}.pvdt")), reply)?;
                }
            }
        }
    }
    println!(
        "{}",
        json!({"backend":"rust","reuse":false,"retained":true,"pages":pages,"blocks":blocks,
        "byteLength":info.bytes,"stringCount":info.strings,"f64Count":info.floats,"deltaIntCount":info.delta_integers,
        "samples":record.samples,"allocationRequests":record.requests,"allocatedBytes":record.bytes})
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().ok_or("missing frame name")?);
    let out = PathBuf::from(args.next().ok_or("missing output name")?);
    let reps: usize = args.next().ok_or("missing iterations")?.to_string_lossy().parse()?;
    let mode = args.next();
    let reuse = mode.as_ref().is_some_and(|v| v == "--reuse");
    assert!(reps > 0 && !out.exists());
    let bytes = std::fs::read(&path)?;
    if mode.as_ref().is_some_and(|v| v == "--retained") {
        return retained(&out, &bytes, reps);
    }
    let mut record = Recorder::default();
    let mut index = None;
    for _ in 0..reps {
        index = Some(record.time("open", || Frame::open(&bytes))?);
    }
    let frame = index.unwrap();
    let info = frame.info();
    let pages = frame.page_count();
    let blocks = frame.block_count();
    assert!(pages > 0 && blocks > 0);
    println!("@resident");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    let (mut page, mut block) = (Value::Undefined, Value::Undefined);
    for _ in 0..reps {
        if reuse {
            assert!(record.time("page", || frame.page_into(pages * 3 / 4, &mut page))?);
            assert!(record.time("block", || frame.block_into(blocks * 3 / 4, &mut block))?);
        } else {
            page = record.time("page", || frame.page(pages * 3 / 4))?.unwrap();
            block = record.time("block", || frame.block(blocks * 3 / 4))?.unwrap();
        }
        assert_eq!(page.get("index").and_then(Value::as_number), Some((pages * 3 / 4) as f64));
        assert!(block.get("pageIndex").is_some());
    }
    // Measure both fresh storage and a worker that reuses its buffers.
    // In both cases read every value, validate each frame and generate
    // a new checksum. Comparisons and file I/O are outside the samples.
    let mut encoder = Encoder::default();
    let mut doc = Value::Undefined;
    let mut data = Vec::new();
    for i in 0..reps {
        if reuse {
            record.time("decode", || decode_into(&bytes, &mut doc, Limits::default()))?;
            record.time("encode", || encoder.write(&doc, &mut data))?;
        } else {
            doc = record.time("decode", || decode(&bytes))?;
            data = record.time("encode", || encode(&doc))?;
        }
        if i + 1 == reps {
            assert!(data == bytes, "writer produced different bytes for {}", path.display());
            for (field, n) in [("pages", pages), ("blocks", blocks)] {
                let selected = doc.get(field).and_then(Value::as_array).unwrap();
                assert_eq!(selected.len(), n);
                for (j, expected) in selected.iter().enumerate() {
                    let item = if field == "pages" { frame.page(j) } else { frame.block(j) }?.unwrap();
                    assert!(item == *expected, "{field}[{j}] differs from the full decode");
                }
            }
            std::fs::write(&out, &data)?;
            if path.file_stem().is_some_and(|s| s == "edge") {
                let Value::Object(ref mut fields) = doc else { panic!() };
                fields.push(("_native", extension()));
                let edited = out.with_file_name("edited.pvdt");
                assert!(!edited.exists());
                std::fs::write(edited, encode(&doc)?)?;
            }
        }
        if !reuse {
            doc = Value::Undefined;
            data = Vec::new();
        }
    }
    println!(
        "{}",
        json!({"backend":"rust","reuse":reuse,"pages":pages,"blocks":blocks,"byteLength":info.bytes,
        "stringCount":info.strings,"f64Count":info.floats,"deltaIntCount":info.delta_integers,
        "samples":record.samples,"allocationRequests":record.requests,"allocatedBytes":record.bytes})
    );
    Ok(())
}
