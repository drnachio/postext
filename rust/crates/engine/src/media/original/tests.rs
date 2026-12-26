use super::*;
use crate::color::srgb_profile_bytes;

/// The pictures that the decoder of 1.x is checked with: 20 by 10 pixels
/// saved by a system tool and compressed again by libtiff.
macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../packages/postext/src/__tests__/raster/fixtures/",
            $name
        ))
    };
}
fn open(bytes: &[u8]) -> Result<Original> {
    read(bytes, 100_000_000)
}
fn at(p: &Original, x: usize, y: usize) -> &[u8] {
    let n = p.space.channels();
    &p.data[(y * p.width as usize + x) * n..][..n]
}

#[test]
fn every_compression_gives_the_same_picture() {
    let files: [&[u8]; 6] = [
        fixture!("rgb.tif"),
        fixture!("rgb-lzw.tif"),
        fixture!("rgb-zip-pred.tif"),
        fixture!("rgb-packbits.tif"),
        fixture!("rgb-tiled.tif"),
        fixture!("rgb.psd"),
    ];
    for file in files {
        let p = open(file).unwrap();
        assert_eq!((p.width, p.height, p.space), (20, 10, ColorSpace::Rgb));
        for (x, y) in (0..20).flat_map(|x| (0..10).map(move |y| (x, y))) {
            assert_eq!(at(&p, x, y), [x * 12, y * 25, x * 7 + y * 11].map(|v| v as u8));
        }
    }
    assert!(open(fixture!("rgb.tif")).unwrap().profile.is_some());
}

#[test]
fn ink_and_sixteen_bits() {
    for file in [&fixture!("cmyk.tif")[..], fixture!("cmyk-planar-lzw.tif")] {
        let p = open(file).unwrap();
        assert_eq!(p.space, ColorSpace::Cmyk);
        assert_eq!((at(&p, 0, 0), at(&p, 5, 4)), (&[0, 0, 40, 200][..], &[60, 100, 40, 0][..]));
        assert!(p.to_rgba()[0] < 80);
    }
    for file in [&fixture!("gray16.tif")[..], fixture!("gray16-lzw.tif")] {
        assert_eq!(at(&open(file).unwrap(), 5, 0), [((5 * 3000) >> 8) as u8]);
    }
}

type Tag = (u16, u16, Vec<u32>);
/// A file of one strip. A later tag replaces an earlier one.
fn tiff(tags: &[Tag], data: &[u8], little: bool) -> Vec<u8> {
    let map: std::collections::BTreeMap<u16, (u16, Vec<u32>)> =
        tags.iter().map(|(t, k, v)| (*t, (*k, v.clone()))).collect();
    let two = |v: u16| if little { v.to_le_bytes() } else { v.to_be_bytes() };
    let four = |v: u32| if little { v.to_le_bytes() } else { v.to_be_bytes() };
    let mut out = if little { b"II*\0".to_vec() } else { b"MM\0*".to_vec() };
    let start = (8 + data.len()).next_multiple_of(2);
    out.extend(four(start as u32));
    out.extend_from_slice(data);
    out.resize(start, 0);
    out.extend(two(map.len() as u16));
    let mut extra = vec![];
    let after = start + 2 + map.len() * 12 + 4;
    for (tag, (kind, values)) in map {
        out.extend([two(tag), two(kind)].concat());
        out.extend(four(values.len() as u32));
        let mut body: Vec<u8> =
            values.iter().flat_map(|&v| if kind == 3 { two(v as u16).to_vec() } else { four(v).to_vec() }).collect();
        if body.len() <= 4 {
            body.resize(4, 0);
            out.extend(body);
        } else {
            out.extend(four((after + extra.len()) as u32));
            extra.extend(body);
        }
    }
    out.extend([0; 4]);
    out.extend(extra);
    out
}
fn chunky(w: u32, h: u32, samples: u32, photometric: u32, compression: u32, data: &[u8]) -> Vec<Tag> {
    vec![
        (256, 4, vec![w]),
        (257, 4, vec![h]),
        (258, 3, vec![8; samples as usize]),
        (259, 3, vec![compression]),
        (262, 3, vec![photometric]),
        (273, 4, vec![8]),
        (277, 3, vec![samples]),
        (279, 4, vec![data.len() as u32]),
    ]
}
fn gray(w: u32, h: u32, compression: u32, data: &[u8], more: &[Tag]) -> Vec<u8> {
    let mut tags = chunky(w, h, 1, 1, compression, data);
    tags.extend_from_slice(more);
    tiff(&tags, data, true)
}

#[test]
fn other_layouts_of_a_tiff() {
    let data = [1, 2, 3, 4, 5, 6];
    assert_eq!(open(&tiff(&chunky(2, 1, 3, 2, 1, &data), &data, false)).unwrap().data, data);

    let bits = [0b1010_0000];
    let mut tags = chunky(4, 1, 1, 1, 1, &bits);
    tags.push((258, 3, vec![1]));
    assert_eq!(open(&tiff(&tags, &bits, true)).unwrap().data, [255, 0, 255, 0]);
    tags.push((262, 3, vec![0]));
    assert_eq!(open(&tiff(&tags, &bits, true)).unwrap().data, [0, 255, 0, 255]);

    let mut map = vec![0; 768];
    map[1] = 0xff00;
    map[514] = 0x8000;
    let mut tags = chunky(3, 1, 1, 3, 1, &[0, 1, 2]);
    tags.push((320, 3, map));
    assert_eq!(open(&tiff(&tags, &[0, 1, 2], true)).unwrap().data, [0, 0, 0, 255, 0, 0, 0, 0, 128]);

    let data = [100, 50, 20, 128, 10, 20, 30, 255];
    let mut tags = chunky(2, 1, 4, 2, 1, &data);
    tags.push((338, 3, vec![2]));
    let p = open(&tiff(&tags, &data, true)).unwrap();
    assert_eq!((p.data, p.alpha), (vec![100, 50, 20, 10, 20, 30], Some(vec![128, 255])));
    tags.push((338, 3, vec![1]));
    assert_eq!(open(&tiff(&tags, &data, true)).unwrap().data[..3], [199, 100, 40]);

    let differences = [10, 1, 1, 1, 20, 2, 2, 2];
    assert_eq!(
        open(&gray(4, 2, 1, &differences, &[(317, 3, vec![2])])).unwrap().data,
        [10, 11, 12, 13, 20, 22, 24, 26]
    );
}

fn codes(codes: &[u32]) -> Vec<u8> {
    let bits: Vec<bool> = codes.iter().flat_map(|c| (0..9).rev().map(move |k| c >> k & 1 != 0)).collect();
    let byte = |b: &[bool]| b.iter().enumerate().fold(0, |a, (i, &v)| a | u8::from(v) << (7 - i));
    bits.chunks(8).map(byte).chain([0]).collect()
}

#[test]
fn damaged_files_are_refused_before_they_cost_memory() {
    let good = gray(4, 2, 1, &[1, 2, 3, 4, 5, 6, 7, 8], &[]);
    assert_eq!(open(&good).unwrap().data, [1, 2, 3, 4, 5, 6, 7, 8]);
    for end in 0..good.len() - 4 {
        assert!(read(&good[..end], 1000).is_err(), "{end}");
    }
    // Any one byte changed gives a picture or an error, never a panic.
    for i in 0..good.len() {
        for v in [0, 1, 0x7f, 0xff] {
            let mut file = good.clone();
            file[i] = v;
            let _ = read(&file, 1000);
        }
    }
    let eight = [0; 8];
    let zlib = postext_compress::zlib(&[0; 64], 6);
    let bomb = postext_compress::zlib(&vec![0; 1 << 22], 6);
    for file in [
        gray(0, 2, 1, &eight, &[]),
        gray(60_000, 60_000, 1, &eight, &[]),
        gray(9_000, 9_000, 1, &eight, &[]),
        gray(9_000, 9_000, 8, &zlib, &[]),
        gray(4, 2, 1, &eight, &[(277, 3, vec![40])]),
        gray(4, 2, 1, &eight, &[(278, 4, vec![0])]),
        gray(4, 4, 1, &[0; 16], &[(278, 4, vec![1])]),
        gray(4, 2, 1, &eight, &[(273, 4, vec![1_000_000])]),
        gray(4, 2, 7, &eight, &[]),
        gray(4, 2, 1, &eight, &[(262, 3, vec![6])]),
        gray(4, 4, 32773, &[7, 1, 2, 3, 4, 5, 6, 7, 8], &[]),
        gray(4, 4, 5, &codes(&[256, 0, 0, 0, 0, 0, 0, 0, 0, 257]), &[]),
        gray(4, 2, 5, &codes(&[256, 0, 400, 1, 2, 3, 4, 5, 6, 257]), &[]),
        gray(64, 64, 8, &bomb, &[]),
    ] {
        assert!(open(&file).is_err());
    }
}

fn psd(
    size: (u32, u32),
    channels: u16,
    bits: u16,
    mode: u16,
    resources: &[u8],
    compression: u16,
    image: &[u8],
) -> Vec<u8> {
    let mut out = b"8BPS\0\x01\0\0\0\0\0\0".to_vec();
    out.extend(channels.to_be_bytes());
    out.extend(size.1.to_be_bytes());
    out.extend(size.0.to_be_bytes());
    out.extend([bits.to_be_bytes(), mode.to_be_bytes()].concat());
    out.extend([0; 4]);
    out.extend((resources.len() as u32).to_be_bytes());
    out.extend_from_slice(resources);
    out.extend([0; 4]);
    out.extend(compression.to_be_bytes());
    out.extend_from_slice(image);
    out
}

#[test]
fn photoshop_documents() {
    let data = |f: &[u8]| open(f).unwrap().data;
    assert_eq!(data(&psd((2, 2), 1, 8, 1, &[], 1, &[0, 2, 0, 2, 0xff, 7, 0xff, 9])), [7, 7, 9, 9]);
    assert_eq!(data(&psd((1, 1), 4, 8, 4, &[], 0, &[255, 0, 200, 55])), [0, 255, 55, 200]);
    assert_eq!(data(&psd((2, 1), 1, 16, 1, &[], 0, &[0x12, 0x34, 0xab, 0xcd])), [0x12, 0xab]);

    let icc = srgb_profile_bytes();
    let mut resources = b"8BIM\x03\xed\0\0\0\0\0\x01\x07\0".to_vec();
    resources.extend(b"8BIM\x04\x0f\0\0");
    resources.extend((icc.len() as u32).to_be_bytes());
    resources.extend_from_slice(icc);
    let file = psd((1, 1), 3, 8, 3, &resources, 0, &[9, 8, 7]);
    let p = open(&file).unwrap();
    assert_eq!((p.data.as_slice(), p.profile.is_some()), (&[9, 8, 7][..], true));

    let good = psd((2, 2), 1, 8, 1, &[], 0, &[1, 2, 3, 4]);
    for end in 0..good.len() {
        assert!(open(&good[..end]).is_err());
    }
    for file in [
        psd((60_000, 60_000), 1, 8, 1, &[], 0, &[0; 4]),
        psd((60_000, 60_000), 1, 8, 1, &[], 1, &[0; 4]),
        psd((4, 4), 1, 8, 1, &[], 0, &[0; 4]),
        psd((2, 2), 1, 8, 1, &[], 1, &[0, 9, 0, 9, 1, 5, 1, 6]),
        psd((2, 2), 1, 8, 9, &[], 0, &[0; 4]),
    ] {
        assert!(open(&file).is_err());
    }
}
