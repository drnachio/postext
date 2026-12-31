use super::super::{content::Marks, copy, inspect};
use super::*;
use crate::{CancellationToken, publication::pdf::file::File};
use std::fmt::Write;

/// A file with a table. Objects are numbered from 1, and the first is the
/// catalog.
fn file(objects: &[&str], trailer: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut table = String::from("0000000000 65535 f \n");
    for (n, body) in objects.iter().enumerate() {
        writeln!(table, "{:010} 00000 n ", out.len()).unwrap();
        write!(out, "{} 0 obj\n{body}\nendobj\n", n + 1).unwrap();
    }
    let (start, count) = (out.len(), objects.len() + 1);
    write!(
        out,
        "xref\n0 {count}\n{table}trailer\n<< /Size {count} /Root 1 0 R {trailer} >>\nstartxref\n{start}\n%%EOF"
    )
    .unwrap();
    out.into_bytes()
}
const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
const PAGES: &str =
    "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 100 50] /Rotate -90 /Resources << /P 5 0 R >> >>";
const PAGE: &str = "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /CropBox [110 40 10 10] >>";
const CONTENT: &str = "<< /Length 13 >>\nstream\n1 0 0 rg 0 g\n\nendstream";

fn plain() -> Vec<u8> {
    file(&[CATALOG, PAGES, PAGE, CONTENT, "(x)"], "")
}
/// Everything that a book does with a file, without the book.
fn whole(bytes: &[u8]) -> Option<Vec<u8>> {
    let (source, leaf) = Source::open(bytes).ok()?;
    let facts = inspect::inspect(&source, &leaf);
    inspect::acts(&source, &leaf);
    let mut out = File::new("1.7", 64 << 20, vec![]).unwrap();
    let rules = copy::Rules {
        marks: Marks { structure: true, layers: false },
        rgb: Some("/X".into()),
        archive: true,
        unlisted: true,
        paper: Some(crate::Color::WHITE),
    };
    let done = copy::copy(&source, &leaf, &facts, rules, &mut out, &CancellationToken::new()).unwrap().ok()?;
    Some(out.finish(done.form, None).unwrap())
}

#[test]
fn separated_inks_survive_the_writer_and_the_placed_pdf_reader() {
    let n = 512u32;
    let original = (0..n * n)
        .flat_map(|i| {
            let x = i % n;
            let y = i / n;
            let noise = i.wrapping_mul(2654435761) >> 29;
            [(x / 4 + y / 8 + noise) as u8, (y / 3 + noise) as u8, (x / 5 + noise) as u8, 0]
        })
        .collect::<Vec<_>>();
    let build = |workers| {
        let mut file = File::new("1.7", 8 << 20, vec![]).unwrap().with_workers(workers);
        let root = file.add(CATALOG).unwrap();
        for object in [PAGES, PAGE, CONTENT] {
            file.add(object).unwrap();
        }
        let fields =
            "/Type /XObject /Subtype /Image /ColorSpace /DeviceCMYK /Width 512 /Height 512 /BitsPerComponent 8";
        crate::publication::pdf::predictor::write(&mut file, fields, original.clone(), n, &CancellationToken::new())
            .unwrap();
        file.finish(root, None).unwrap()
    };
    let pdf = build(1);
    assert!(pdf == build(3));
    let (source, _) = Source::open(&pdf).unwrap();
    let Object::Stream(image) = source.get(5) else { panic!("missing image") };
    assert!(image.dict.contains_key(&b"DecodeParms"[..]));
    assert!(filters::bytes(&source, &image).unwrap() == original);
}

#[test]
fn a_page_inherits_and_its_boxes_are_put_in_order() {
    let bytes = plain();
    let (source, leaf) = Source::open(&bytes).unwrap();
    assert_eq!((leaf.area, leaf.turns), ([10., 10., 100., 40.], 3));
    assert!(leaf.resources.dict().unwrap().contains_key(&b"P"[..]));
    assert_eq!(inspect::contents(&source, &leaf).unwrap(), b"1 0 0 rg 0 g\n\n");
    let moved = [b"some mail header\n".to_vec(), bytes].concat();
    assert_eq!(Source::open(&moved).unwrap().1.area, leaf.area);
}

#[test]
fn a_file_without_a_good_table_is_searched() {
    let bytes = plain();
    let text = String::from_utf8(bytes).unwrap();
    let cut = text.split("xref").next().unwrap();
    for broken in [
        cut.to_owned(),
        text.replace("startxref\n", "startxref\n9"),
        text.replace("0 6\n", "1 6\n"),
        text.replace("/Length 13", "/Length 99999"),
        text.replace("/Length 13", "/Length 4 0 R"),
        text.replace("5 0 obj", "6 0 obj"),
        text.replace("/Kids [3 0 R]", "/Kids [2 0 R 9 0 R 1 0 R 3 0 R]"),
    ] {
        let (source, leaf) = Source::open(broken.as_bytes()).unwrap_or_else(|e| panic!("{e}: {broken}"));
        assert!(inspect::contents(&source, &leaf).unwrap().starts_with(b"1 0 0 rg 0 g\n"));
        assert!(whole(broken.as_bytes()).is_some());
    }
}

#[test]
fn streams_of_objects_and_tables_are_read() {
    let inner = [CATALOG, PAGES, PAGE];
    let mut head = String::new();
    let mut body = String::new();
    for (n, text) in inner.iter().enumerate() {
        write!(head, "{} {} ", n + 1, body.len()).unwrap();
        body += &format!("{text} ");
    }
    let packed = postext_compress::zlib(format!("{head}{body}").as_bytes(), 6);
    let mut out = b"%PDF-1.5\n".to_vec();
    let content = out.len();
    out.extend(format!("4 0 obj\n{CONTENT}\nendobj\n").bytes());
    let holder = out.len();
    let fields = format!("/Type /ObjStm /N 3 /First {} /Filter /FlateDecode /Length {}", head.len(), packed.len());
    out.extend(format!("6 0 obj\n<< {fields} >>\nstream\n").bytes());
    out.extend(packed);
    out.extend(b"\nendstream\nendobj\n");
    let table = out.len();
    let mut rows: Vec<[u8; 5]> = vec![[0; 5]];
    rows.extend((0..3).map(|n| [2, 0, 6, 0, n]));
    let at = |n: usize| [1, (n >> 8) as u8, n as u8, 0, 0];
    rows.extend([at(content), [0; 5], at(holder), at(table)]);
    // Each row with the difference from the one above.
    let (mut above, mut data) = ([0u8; 5], vec![]);
    for row in rows {
        data.push(2);
        data.extend((0..5).map(|i| row[i].wrapping_sub(above[i])));
        above = row;
    }
    let data = postext_compress::zlib(&data, 6);
    let fields =
        "/Type /XRef /Size 8 /W [1 2 2] /Root 1 0 R /Filter /FlateDecode /DecodeParms << /Predictor 12 /Columns 5 >>";
    out.extend(format!("7 0 obj\n<< {fields} /Length {} >>\nstream\n", data.len()).bytes());
    out.extend(data);
    out.extend(format!("\nendstream\nendobj\nstartxref\n{table}\n%%EOF").bytes());
    assert_eq!(Source::open(&out).unwrap().1.area, [10., 10., 100., 40.]);
    // And without the table.
    let mut lost = out.clone();
    let end = lost.len() - 12;
    lost.truncate(end);
    assert_eq!(Source::open(&lost).unwrap().1.area, [10., 10., 100., 40.]);
    assert!(whole(&lost).is_some());
}

#[test]
fn what_cannot_be_placed_says_why() {
    let why = |bytes: &[u8]| Source::open(bytes).map(|_| ()).unwrap_err();
    assert_eq!(why(b"%!PS"), Fault::Unreadable("it is not a PDF"));
    assert_eq!(why(b"%PDF-1.7 truncated"), Fault::Unreadable("its objects cannot be read"));
    assert_eq!(why(&file(&[CATALOG, PAGES, PAGE, CONTENT], "/Encrypt 9 0 R")), Fault::Encrypted);
    let loops = "<< /Type /Pages /Kids [2 0 R] >>";
    assert_eq!(why(&file(&[CATALOG, loops], "")), Fault::Unreadable("it has no page"));
    let bare = "<< /Type /Page >>";
    assert_eq!(why(&file(&["<< /Pages 2 0 R >>", bare], "")), Fault::Unreadable("its page has no size"));
}

#[test]
fn circles_and_bombs_come_to_an_end() {
    // Forms that draw one another, a length that is itself, a space inside
    // itself, and a reference to a reference.
    let form = |other: u32| {
        format!(
            "<< /Subtype /Form /BBox [0 0 1 1] /Resources << /XObject << /A {other} 0 R >> /ColorSpace << /S 7 0 R >> >> \
             /Length 5 0 R >>\nstream\n/A Do\nendstream"
        )
    };
    let page =
        "<< /Type /Page /MediaBox [0 0 9 9] /Contents 4 0 R /Resources << /XObject << /A 5 0 R /B 8 0 R >> >> >>";
    let bytes = file(
        &[
            "<< /Pages 2 0 R >>",
            "<< /Kids [3 0 R] >>",
            page,
            CONTENT,
            &form(6),
            &form(5),
            "[/Indexed 7 0 R 1 (a)]",
            "9 0 R",
            "8 0 R",
        ],
        "",
    );
    assert!(whole(&bytes).is_some());
    let deep = format!("{}{}", "[".repeat(200_000), "]".repeat(200_000));
    assert!(whole(&file(&[CATALOG, PAGES, PAGE, CONTENT, &deep], "")).is_some());
    let zeros = postext_compress::zlib(&vec![b' '; 40 << 20], 6);
    let text = zeros.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let one = format!("<< /Filter [/ASCIIHexDecode /FlateDecode] /Length {} >>\nstream\n{text}\nendstream", text.len());
    let many = format!("<< /Type /Page /Contents [{}] >>", "4 0 R ".repeat(1000));
    let bytes = file(&[CATALOG, PAGES, &many, &one, "1"], "");
    assert!(whole(&bytes).is_none());
}

#[test]
fn small_files_cannot_ask_for_endless_work() {
    let started = std::time::Instant::now();
    // Every object runs to the end of the file, in three ways.
    for part in ["obj<</A[", "obj<<>>stream\n", "obj(("] {
        let mut text = String::from("%PDF-1.4\n");
        for n in 1..150_000 {
            writeln!(text, "{n} 0 {part}").unwrap();
        }
        assert!(whole(text.as_bytes()).is_none(), "{part}");
    }
    // One long list that many objects share, packed to almost nothing.
    let count = 20_000;
    let head = (10..10 + count).map(|n| format!("{n} 0 ")).collect::<String>();
    let body = format!("{head}[{}]", "0 ".repeat(4 << 20));
    let packed = postext_compress::zlib(body.as_bytes(), 6);
    let hex = packed.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let holder = format!(
        "<< /Type /ObjStm /N {count} /First {} /Filter [/AHx /Fl] /Length {} >>\nstream\n{hex}\nendstream",
        head.len(),
        hex.len()
    );
    let fonts = (10..10 + count).map(|n| format!("/F{n} {n} 0 R ")).collect::<String>();
    let page = format!("<< /Type /Page /Contents 4 0 R /Resources << /Font << {fonts} >> >> >>");
    let whole_file = file(&[CATALOG, PAGES, &page, CONTENT, "1", &holder], "");
    let lost = String::from_utf8(whole_file).unwrap().replace("startxref", "");
    whole(lost.as_bytes());
    // Rows that no memory holds.
    let wide = "<< /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 64 /BitsPerComponent 16 \
        /Columns 16777216 >> /Length 9 >>\nstream\nx\u{1}\u{3}\0\0\0\0\u{1}\0\nendstream";
    whole(&file(&[CATALOG, PAGES, PAGE, wide, "1"], ""));
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}

#[test]
fn the_last_version_of_an_object_counts() {
    let pack = |id: u32, page: &str| {
        let text = format!("3 0 {page}");
        format!(
            "{id} 0 obj\n<< /Type /ObjStm /N 1 /First 4 /Length {} >>\nstream\n{text}\nendstream\nendobj\n",
            text.len()
        )
    };
    let sized = |w: u32| format!("<< /Type /Page /Contents 4 0 R /MediaBox [0 0 {w} 9] >>");
    let start = format!(
        "%PDF-1.5\n1 0 obj\n{CATALOG}\nendobj\n2 0 obj\n<< /Kids [3 0 R] >>\nendobj\n4 0 obj\n{CONTENT}\nendobj\n"
    );
    let own = |w| format!("3 0 obj\n{}\nendobj\n", sized(w));
    for (text, width) in [
        (format!("{start}{}{}", pack(9, &sized(5)), pack(8, &sized(7))), 7.),
        (format!("{start}{}{}", own(5), pack(8, &sized(7))), 7.),
        (format!("{start}{}{}", pack(8, &sized(7)), own(5)), 5.),
    ] {
        assert_eq!(Source::open(text.as_bytes()).unwrap().1.area[2], width);
    }
}

#[test]
fn what_is_missing_does_not_spoil_the_rest() {
    let page = "<< /Type /Page /Contents [9 0 R 4 0 R null] /Resources null /MediaBox [0 0 9 9] >>";
    let pages = "<< /Type /Pages /Kids [3 0 R] /Resources 8 0 R >>";
    let bytes = file(&[CATALOG, pages, page, CONTENT], "");
    let done = String::from_utf8_lossy(&whole(&bytes).unwrap()).into_owned();
    // Red of the device has a meaning although the page has no resources.
    assert!(done.contains("/Resources << /ColorSpace << /DefaultRGB /X >> >>"), "{done}");
    // Nor has a form that takes them from the page.
    let page = "<< /Type /Page /Contents 4 0 R /Resources << /XObject << /X 5 0 R >> >> >>";
    let form = "<< /Subtype /Form /BBox [0 0 9 9] /Resources null /Length 8 >>\nstream\n1 0 0 rg\nendstream";
    let done = whole(&file(&[CATALOG, PAGES, page, CONTENT, form], "")).unwrap();
    let done = String::from_utf8_lossy(&done);
    assert_eq!(done.matches("/ColorSpace << /DefaultRGB /X >>").count(), 2, "{done}");
    // A picture in no ink at all.
    let page = "<< /Type /Page /Contents 4 0 R /Resources << /XObject << /I 5 0 R >> >> >>";
    let image = "<< /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace [/DeviceN [] /DeviceCMYK null] \
        /SMask 6 0 R /Length 1 >>\nstream\nx\nendstream";
    let mask = "<< /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceGray /Length 1 >>\nstream\n@\nendstream";
    assert!(whole(&file(&[CATALOG, PAGES, page, CONTENT, image, mask], "")).is_some());
}

#[test]
fn damage_anywhere_is_never_a_panic() {
    let state = "<< /ca 0.5 /SMask << /G 7 0 R >> /HT 9 0 R /TR /Identity >>";
    let page = "<< /Type /Page /Contents [4 0 R] /Resources 5 0 R /Annots [<< /A << /S /Launch >> >>] >>";
    let all = "<< /Font << /F << /Subtype /Type3 /CharProcs << /a 4 0 R >> >> >> /ExtGState << /G 6 0 R >> \
        /XObject << /X 7 0 R /I 8 0 R >> /ColorSpace << /C [/DeviceN [/A /Black] /DeviceRGB 9 0 R << /Colorants << >> >>] >> >>";
    let form = "<< /Subtype /Form /BBox [0 0 1 1] /Group << /S /Transparency /CS /DeviceRGB >> /Length 9 >>\nstream\nq BI ID x\nendstream";
    let image = "<< /Subtype /Image /Width 2 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /SMask 10 0 R \
        /Filter /ASCIIHexDecode /Length 13 >>\nstream\n0102030405FF>\nendstream";
    let mask = "<< /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceGray /Length 1 >>\nstream\n@\nendstream";
    let good = file(&[CATALOG, PAGES, page, CONTENT, all, state, form, image, "<< /HalftoneType 6 >>", mask], "");
    let copied = String::from_utf8_lossy(&whole(&good).unwrap()).into_owned();
    assert!(copied.contains("/ca 1") && copied.contains("/SMask /None") && !copied.contains("/TR "), "{copied}");
    assert!(!copied.contains("/HT") && !copied.contains("/Group") && copied.contains("/DefaultRGB /X"), "{copied}");
    let mut seed = 1u32;
    for _ in 0..4000 {
        let mut bytes = good.clone();
        for _ in 0..3 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let at = (seed >> 8) as usize % bytes.len();
            bytes[at] = b"0 9/<>[]()R\xff%\n1"[(seed >> 4) as usize % 15];
        }
        whole(&bytes);
    }
    for end in 0..good.len() {
        whole(&good[..end]);
    }
}
