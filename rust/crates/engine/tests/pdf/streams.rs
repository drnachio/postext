//! Inspect text streams of small fixture PDFs emitted by our writer.
//! They use direct lengths and optional Flate compression.
pub fn visit(bytes: &[u8], mut f: impl FnMut(&str)) {
    let marker = b">>\nstream\n";
    for (i, s) in bytes.windows(marker.len()).enumerate() {
        if s != marker {
            continue;
        }
        let header = String::from_utf8_lossy(&bytes[i.saturating_sub(90)..i]);
        let Some((head, length)) = header.rsplit_once("/Length ") else { continue };
        let count: usize = length.trim().parse().unwrap();
        let start = i + marker.len();
        let raw = &bytes[start..start + count];
        let data;
        let decoded = if head.ends_with("/FlateDecode ") {
            data = postext_compress::unzlib(raw, 8 << 20).unwrap();
            &data[..]
        } else {
            raw
        };
        if let Ok(text) = std::str::from_utf8(decoded) {
            f(text)
        }
    }
}
