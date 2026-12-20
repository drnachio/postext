//! Measure one entry on the same input without parsing XML or writing
//! uncompressed bytes to disk. Run the selected modes in separate processes.
use postext_compress::{crc32, zip_index};
use std::{env, fs, hint::black_box, io::Read, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let bytes = fs::read(args.next().ok_or("archive path required")?)?;
    let name = args.next().ok_or("member name required")?;
    let mode = args.next().ok_or("expected full, stream or crc")?;
    let count = args.next().unwrap_or_else(|| "1".into()).parse::<usize>()?;
    let file = zip_index(&bytes, 1 << 30)
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .find(|f| f.name() == name.as_bytes())
        .ok_or("missing member")?;
    let data = if mode == "crc" { file.read(&bytes).map_err(|e| format!("{e:?}"))? } else { Vec::new() };
    let batch = if mode == "crc" { (524288 / data.len().max(1)).clamp(1, 65536) } else { 1 };
    for _ in 0..count {
        let start = Instant::now();
        let size = match mode.as_str() {
            "crc" => {
                for _ in 0..batch {
                    black_box(crc32(black_box(&data)));
                }
                data.len()
            }
            "stream" => {
                let mut reader = file.reader(&bytes).map_err(|e| format!("{e:?}"))?;
                let mut buf = [0; 65536];
                let mut total = 0;
                loop {
                    let n = reader.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    black_box(&buf[..n]);
                    total += n;
                }
                reader.finish().map_err(|e| format!("{e:?}"))?;
                total
            }
            "full" => black_box(file.read(&bytes).map_err(|e| format!("{e:?}"))?).len(),
            _ => return Err("unknown mode".into()),
        };
        println!("{} {:.8}", size, start.elapsed().as_secs_f64() * 1000. / batch as f64);
    }
    Ok(())
}
