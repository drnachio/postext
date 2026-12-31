use postext_layout::vdt::{
    compact::{
        Encoder, Error, Frame, Limits, OwnedFrame, Value, decode, decode_into, decode_with_limits, encode, encode_into,
        encode_pages,
    },
    vdt_delta_decode_i32, vdt_verify_frame,
};

// Independent production JS writer. The exact digest and generating
// command live in rust/migration/baseline/compact-{native,wasm}.json.
const HOST: &[u8] = include_bytes!("data/edge.pvdt");

#[test]
fn public_js_document_survives_the_native_reader_and_writer() {
    let frame = Frame::open(HOST).unwrap();
    assert_eq!(frame.info().version, 1);
    assert_eq!(frame.info().bytes, 16648);
    assert_eq!(frame.info().strings, 669);
    assert_eq!(frame.info().floats, 226);
    assert_eq!(frame.info().delta_integers, 98);
    assert_eq!((frame.page_count(), frame.block_count()), (1, 2));
    assert_eq!(frame.page(1).unwrap(), None);
    assert_eq!(frame.block(2).unwrap(), None);
    assert_eq!(frame.field("unknown").unwrap(), None);
    let doc = decode(HOST).unwrap();
    assert_eq!(encode(&doc).unwrap(), HOST);
    assert_eq!(encode(&frame.root().unwrap()).unwrap(), HOST);
    for (name, n) in [("pages", 1), ("blocks", 2)] {
        let full = doc.get(name).unwrap();
        assert_eq!(frame.field(name).unwrap().as_ref(), Some(full));
        for i in 0..n {
            let part = if name == "pages" { frame.page(i) } else { frame.block(i) };
            assert_eq!(part.unwrap().as_ref(), full.as_array().unwrap().get(i));
        }
    }
    let block = frame.block(0).unwrap().unwrap();
    let line = &block.get("lines").unwrap().as_array().unwrap()[0];
    assert_eq!(line.get("text").unwrap().as_str(), Some("Résumé 🌿. A word and a second word."));
    let edge = frame.field("_wire").unwrap().unwrap();
    assert_eq!(edge.get("absent"), Some(&Value::Undefined));
    assert_eq!(edge.get("nothing"), Some(&Value::Null));
    assert_eq!(edge.get("text").unwrap().as_str(), Some("\u{feff}Title"));
    assert_eq!(edge.get("__proto__").unwrap().as_str(), Some("own property"));
    assert_eq!(edge.get("\u{feff}key").unwrap().as_str(), Some("leading character"));
    let Value::Bytes(bytes) = edge.get("bytes").unwrap() else { panic!() };
    assert_eq!(*bytes, [0, 1, 127, 128, 255]);
    assert!(HOST.as_ptr_range().contains(&bytes.as_ptr()));
    assert_eq!(edge.get("second"), Some(&Value::Integers(vec![-1, -1, 0, 10])));
    let numbers = edge.get("numbers").unwrap().as_array().unwrap();
    assert!(numbers[0].as_number().unwrap().is_sign_negative());
    assert!(numbers[2].as_number().unwrap().is_nan());
    assert_eq!(numbers[3].as_number(), Some(f64::INFINITY));
    assert_eq!(numbers[4].as_number(), Some(f64::NEG_INFINITY));
}

#[test]
fn using_the_index_never_forces_materialization_of_a_whole_book() {
    let budgets = Limits { materialized_bytes: 2048, ..Limits::default() };
    let frame = Frame::open_with_limits(HOST, budgets).unwrap();
    assert_eq!(frame.field("converged").unwrap(), Some(Value::Bool(true)));
    assert!(matches!(frame.root(), Err(Error::Limit("materialized bytes"))));
    assert_eq!(decode_with_limits(HOST, budgets), Err(Error::Limit("materialized bytes")));
    let v = Value::Object(vec![(
        "blocks",
        Value::Array(
            (0..400)
                .map(|i| {
                    Value::Object(vec![
                        ("index", Value::Number(i as f64)),
                        ("bbox", Value::Bounds([i as f64, -1., 10., 20.])),
                        ("sourceMap", Value::Integers(vec![i, i + 1, i + 2, i32::MAX - i])),
                    ])
                })
                .collect(),
        ),
    )]);
    let bytes = encode(&v).unwrap();
    let frame = Frame::open_with_limits(&bytes, budgets).unwrap();
    assert_eq!(frame.block_count(), 400);
    assert!(matches!(frame.field("blocks"), Err(Error::Limit(_))));
    for i in [399, 0, 173, 399] {
        assert_eq!(frame.block(i).unwrap().as_ref(), v.get("blocks").unwrap().as_array().unwrap().get(i));
    }
}

#[test]
fn the_writer_selects_js_property_order_and_specializations() {
    use Value::*;
    let keys = Object(vec![
        ("z", Undefined),
        ("10", Null),
        ("3", Bool(true)),
        ("00", Bool(false)),
        ("0", Null),
        ("4294967295", Number(1.)),
        ("4294967294", Number(2.)),
    ]);
    let bytes = encode(&keys).unwrap();
    let Object(fields) = decode(&bytes).unwrap() else { panic!() };
    assert_eq!(
        fields.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
        ["0", "3", "10", "4294967294", "z", "00", "4294967295"]
    );
    assert_eq!(encode(&Array(vec![Number(1.); 4])).unwrap(), encode(&Integers(vec![1; 4])).unwrap());
    assert_eq!(encode(&Array(vec![Number(1.); 3])).unwrap(), encode(&Integers(vec![1; 3])).unwrap());
    let rect = Object(vec![("x", Number(1.)), ("y", Number(2.)), ("width", Number(-0.)), ("height", Number(5.))]);
    assert_eq!(encode(&rect).unwrap(), encode(&Bounds([1., 2., -0., 5.])).unwrap());
    let mut buffer = vec![42; 1234];
    encode_into(&keys, &mut buffer).unwrap();
    assert_eq!(buffer, bytes);
    assert_eq!(encode_into(&Object(vec![("x", Null), ("x", Null)]), &mut buffer), Err(Error::DuplicateKey));
    assert!(buffer.is_empty());
}

#[test]
fn streamed_pages_keep_the_dictionary_key_order_and_delta_across_page_boundaries() {
    use Value::*;
    let page = decode(HOST).unwrap();
    // The same names can occur at the root and on every page. The second
    // occurrence of an integer array continues the running delta.
    let fields = [("title", String("same")), ("5", Null), ("2", Bool(true)), ("lines", Integers(vec![1, 4, 9, 12]))];
    for count in [0, 1, 5] {
        let pages = vec![page.clone(); count];
        let mut full = fields.to_vec();
        full.push(("pages", Array(pages.clone())));
        let bytes = encode_pages(&fields, pages.into_iter()).unwrap();
        assert_eq!(bytes, encode(&Object(full)).unwrap());
        assert_eq!(Frame::open(&bytes).unwrap().page_count(), count);
    }
    let empty = std::iter::empty::<Value>();
    assert_eq!(encode_pages(&[("pages", Null)], empty.clone()), Err(Error::DuplicateKey));
    assert_eq!(encode_pages(&[("x", Null), ("x", Null)], empty), Err(Error::DuplicateKey));
    assert_eq!(encode_pages(&fields, [Number(1.)].into_iter()), Err(Error::Malformed));
    let invalid = Object(vec![("a", Null), ("a", Null)]);
    assert_eq!(encode_pages(&fields, [page, invalid].into_iter()), Err(Error::DuplicateKey));
}

fn unsealed(tree: &[u8]) -> Vec<u8> {
    let mut data = vec![0; 40];
    data[..6].copy_from_slice(b"PVDT\x01\x00");
    data.extend_from_slice(tree);
    set_length(&mut data);
    data
}
fn set_length(data: &mut [u8]) {
    let bytes = (data.len() - 20) as u32;
    data[16..20].copy_from_slice(&bytes.to_le_bytes());
}
fn rejects(frame: &[u8]) {
    assert!(Frame::open(frame).is_err(), "unexpectedly indexed {} bytes", frame.len());
    assert!(decode(frame).is_err(), "unexpectedly decoded {} bytes", frame.len());
}

#[test]
fn headers_section_accounting_varints_and_bounds_are_checked_separately() {
    let valid = unsealed(&[3]);
    assert!(vdt_verify_frame(&valid));
    let frame = Frame::open(&valid).unwrap();
    assert!(!frame.info().checksum);
    assert_eq!(frame.root().unwrap(), Value::Bool(true));
    let mut corrupt = encode(&Value::Null).unwrap();
    corrupt[40] ^= 1;
    rejects(&corrupt);
    let mut truncated = HOST.to_vec();
    truncated.truncate(20);
    truncated[16..].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(!vdt_verify_frame(&truncated));
    for n in 0..HOST.len() {
        assert!(Frame::open(&HOST[..n]).is_err());
    }
    for pos in [20, 24, 28, 32, 36] {
        let mut bytes = valid.clone();
        bytes[pos..pos + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(vdt_verify_frame(&bytes));
        rejects(&bytes);
    }
    for tree in [
        &[][..],
        &[0, 0],
        &[0xff],
        &[4, 0x80],
        &[4, 0xff, 0xff, 0xff, 0xff, 0x10],
        &[5],
        &[6, 0],
        &[7, 1],
        &[8, 4],
        &[9, 1, 1, 0],
        &[10],
        &[11, 3, 1, 2],
        &[7, 0xff, 0xff, 0xff, 0xff, 0x0f],
        &[9, 0xff, 0xff, 0xff, 0xff, 0x0f],
    ] {
        rejects(&unsealed(tree))
    }
    let mut s = encode(&Value::String("x")).unwrap();
    s[6] = 0;
    s[41] = 0xff;
    rejects(&s);
    let mut bad_keys = encode(&Value::Object(vec![("a", Value::Null), ("b", Value::Null)])).unwrap();
    bad_keys[6] = 0;
    let end = bad_keys.len();
    bad_keys[end - 2] = 0;
    assert_eq!(decode(&bad_keys), Err(Error::DuplicateKey));
    rejects(&bad_keys);
    let mut remaining = encode(&Value::Number(1.5)).unwrap();
    remaining[6] = 0;
    *remaining.last_mut().unwrap() = 0;
    rejects(&remaining);
    let mut numbers = encode(&Value::Integers(vec![1; 5])).unwrap();
    numbers[6] = 0;
    *numbers.last_mut().unwrap() = 4;
    rejects(&numbers);
    let mut out = vec![];
    assert!(!vdt_delta_decode_i32(&[], usize::MAX, &mut out));
    assert!(!vdt_delta_decode_i32(&[255, 255, 255, 255, 31], 1, &mut out));
}

#[test]
fn nesting_and_allocation_budgets_apply_even_to_well_formed_payloads() {
    for limits in [
        Limits { bytes: HOST.len() - 1, ..Limits::default() },
        Limits { values: 23, ..Limits::default() },
        Limits { strings: 668, ..Limits::default() },
        Limits { depth: 2, ..Limits::default() },
    ] {
        assert!(matches!(Frame::open_with_limits(HOST, limits), Err(Error::Limit(_))));
        assert!(matches!(decode_with_limits(HOST, limits), Err(Error::Limit(_))));
    }
    let mut raw = [7, 1].repeat(97);
    raw.push(0);
    rejects(&unsealed(&raw));
    let mut tree = Value::Null;
    for _ in 0..97 {
        tree = Value::Array(vec![tree]);
    }
    assert!(matches!(encode(&tree), Err(Error::Limit("depth"))));
    let deep = Value::Object(vec![
        ("a", Value::Array(vec![Value::Object(vec![("a", Value::Null)])])),
        ("a", Value::Bool(false)),
    ]);
    assert_eq!(encode(&deep), Err(Error::DuplicateKey));
}

#[test]
fn many_numeric_values_and_prefixes_round_trip_canonically() {
    let mut state = 0x17a44e77u64;
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state
    };
    for _ in 0..256 {
        let ints = Value::Integers((0..4 + next() % 60).map(|_| next() as i32).collect());
        let values = (0..1 + next() % 14).map(|_| Value::Number(f64::from_bits(next()))).collect();
        let data = Value::Object(vec![
            ("x", ints),
            ("y", Value::Array(values)),
            ("z", Value::Bounds([1., -0., f64::NAN, f64::INFINITY])),
        ]);
        let frame = encode(&data).unwrap();
        assert_eq!(encode(&decode(&frame).unwrap()).unwrap(), frame);
        assert_eq!(encode(&Frame::open(&frame).unwrap().root().unwrap()).unwrap(), frame);
        let mut partial = frame;
        partial[6] = 0;
        partial.truncate(40 + (next() as usize % (partial.len() - 40)));
        set_length(&mut partial);
        rejects(&partial);
    }
}

#[test]
fn deterministic_mutation_corpus_agrees_on_scan_and_materialization() {
    let original = encode(&Value::Object(vec![
        (
            "pages",
            Value::Array(vec![Value::Object(vec![
                ("name", Value::String("世界")),
                ("bytes", Value::Bytes(&[1, 2, 3])),
            ])]),
        ),
        ("blocks", Value::Array(vec![Value::Integers(vec![3, -2, i32::MAX, i32::MIN]), Value::Number(-0.)])),
    ]))
    .unwrap();
    for at in 20..original.len() {
        for bit in 0..8 {
            let mut data = original.clone();
            data[6] = 0;
            data[at] ^= 1 << bit;
            let scan = Frame::open(&data);
            let owner = OwnedFrame::open(data.clone());
            assert_eq!(owner.is_ok(), scan.is_ok());
            if let Ok(archive) = owner {
                let built = encode(&archive.view().root().unwrap()).unwrap();
                assert_eq!(built, encode(&scan.as_ref().unwrap().root().unwrap()).unwrap());
            }
            let value = decode(&data);
            assert_eq!(scan.is_ok(), value.is_ok());
            if let (Ok(frame), Ok(v)) = (scan, value) {
                let canonical = encode(&v).unwrap();
                assert_eq!(encode(&frame.root().unwrap()).unwrap(), canonical);
                assert_eq!(encode(&decode(&canonical).unwrap()).unwrap(), canonical);
            }
        }
    }
}

#[test]
fn reading_into_existing_storage_never_leaves_old_fields_or_partial_output() {
    use Value::*;
    let a = Object(vec![("a", Array(vec![Bool(true), Null, String("first")])), ("b", Integers(vec![1, 2, 3, 4, 5]))]);
    let b = Object(vec![("c", Array(vec![Bool(false), String("last")])), ("d", Integers(vec![-1, -2, -3, -4]))]);
    let x = encode(&a).unwrap();
    let y = encode(&b).unwrap();
    let invalid = unsealed(&[7, 2, 0, 254]);
    let mut dst = decode(&x).unwrap();
    let (old_fields, old_children) = {
        let Object(v) = &dst else { panic!() };
        (v.as_ptr(), v[0].1.as_array().unwrap().as_ptr())
    };
    decode_into(&y, &mut dst, Limits::default()).unwrap();
    assert_eq!(dst, b);
    let Object(fields) = &dst else { panic!() };
    assert_eq!(fields.as_ptr(), old_fields);
    assert_eq!(fields[0].1.as_array().unwrap().as_ptr(), old_children);
    decode_into(&x, &mut dst, Limits::default()).unwrap();
    assert_eq!(dst, a);
    assert!(decode_into(&invalid, &mut dst, Limits::default()).is_err());
    assert_eq!(dst, Undefined);
    decode_into(&y, &mut dst, Limits::default()).unwrap();
    assert_eq!(dst, b);
    let mut writer = Encoder::default();
    let mut out = Vec::new();
    writer.write(&a, &mut out).unwrap();
    assert_eq!(out, x);
    assert_eq!(writer.write(&Object(vec![("c", Null), ("c", Null)]), &mut out), Err(Error::DuplicateKey));
    assert!(out.is_empty());
    writer.write(&b, &mut out).unwrap();
    assert_eq!(out, y);
    let frame = Frame::open(HOST).unwrap();
    for index in [0, 1, 1, 0] {
        assert!(frame.block_into(index, &mut dst).unwrap());
        assert_eq!(Some(&dst), frame.block(index).unwrap().as_ref());
    }
    assert!(frame.page_into(0, &mut dst).unwrap());
    assert_eq!(Some(&dst), frame.page(0).unwrap().as_ref());
    assert!(!frame.page_into(1, &mut dst).unwrap());
    assert_eq!(dst, Undefined);
    let limited = Frame::open_with_limits(HOST, Limits { materialized_bytes: 8, ..Limits::default() }).unwrap();
    dst = Bool(true);
    assert!(limited.block_into(0, &mut dst).is_err());
    assert_eq!(dst, Undefined);
}

#[test]
fn owned_views_share_the_directory_and_borrow_the_original_bytes() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<OwnedFrame>();
    let original = HOST.to_vec();
    let pointer = original.as_ptr();
    let archive = OwnedFrame::open(original).unwrap();
    let page = archive.view().page(0).unwrap().unwrap();
    let borrowed = Frame::open(HOST).unwrap();
    let view = archive.view();
    assert!(view.has_document_arrays());
    assert_eq!(view.info(), borrowed.info());
    assert_eq!(Some(page), borrowed.page(0).unwrap());
    assert_eq!(view.block(1).unwrap(), borrowed.block(1).unwrap());
    assert!(view.block(2).unwrap().is_none());
    let extension = view.field("_wire").unwrap().unwrap();
    assert_eq!(extension.get("text").unwrap().as_str(), Some("\u{feff}Title"));
    assert_eq!(encode(&view.root().unwrap()).unwrap(), HOST);
    let bytes = archive.into_bytes();
    assert_eq!(bytes.as_ptr(), pointer);
    assert_eq!(bytes, HOST);
    let bounds = Limits { materialized_bytes: 0, ..Limits::default() };
    let owned = OwnedFrame::open_with_limits(bytes, bounds).unwrap();
    assert!(matches!(owned.view().page(0), Err(Error::Limit(_))));
    for (field, ok) in [(Value::Null, false), (Value::Array(vec![]), true), (Value::String("no"), false)] {
        let data = encode(&Value::Object(vec![("pages", field), ("blocks", Value::Array(vec![]))])).unwrap();
        assert_eq!(Frame::open(&data).unwrap().has_document_arrays(), ok);
        assert_eq!(OwnedFrame::open(data).unwrap().view().has_document_arrays(), ok);
    }
}

#[test]
fn cached_rebuilds_are_lazy_shared_and_never_mutate_the_original() {
    let source = HOST.to_vec();
    let pointer = source.as_ptr();
    let archived = OwnedFrame::open(source).unwrap();
    assert_eq!(archived.canonical_bytes().unwrap().as_ptr(), pointer);
    assert_eq!(archived.canonical_bytes().unwrap(), HOST);
    let mut unchecked = HOST.to_vec();
    unchecked[6] = 0;
    unchecked[8..16].fill(0);
    let saved = OwnedFrame::open(unchecked.clone()).unwrap();
    assert!(!saved.view().info().checksum);
    let first = saved.canonical_bytes().unwrap();
    assert_eq!(first, HOST);
    assert_eq!(saved.canonical_bytes().unwrap().as_ptr(), first.as_ptr());
    assert_eq!(saved.into_bytes(), unchecked);
    let limited = Limits { materialized_bytes: 16000, ..Limits::default() };
    let saved = OwnedFrame::open_with_limits(HOST.to_vec(), limited).unwrap();
    for _ in 0..2 {
        assert!(matches!(saved.canonical_bytes(), Err(Error::Limit(_))));
        assert!(saved.view().page(0).unwrap().is_some());
    }
}
