//! Raster pages with the colours of their print.
#![cfg(feature = "raster")]
#[path = "common/pages.rs"]
mod pages;

use postext_engine::{
    CancellationToken, ExportOptions, Rect,
    publication::{Bitmap, Rasterizer},
};
use serde_json::json;

fn paint(render: &mut Rasterizer<'_>, region: Option<Rect>, print_preview: bool) -> Bitmap {
    let options = ExportOptions { region, print_preview, dpi: 72., ..Default::default() };
    render.render(&options, &CancellationToken::new()).unwrap()
}

#[test]
fn a_region_of_a_print_is_the_same_part_of_its_page() {
    let own = json!({"page":{"width":pages::px(600.),"height":pages::px(460.),"backgroundColor":{"hex":"#e02020"},
        "margins":{"top":pages::px(60.),"bottom":pages::px(60.),"left":pages::px(60.),"right":pages::px(60.)}},
        "print":{"enabled":true,"richBlack":true}});
    // The picture is a large black triangle, and the text has no large area.
    let view = pages::view(&format!("{}\n\n![](bee)\n", pages::STORY), own, &[]);
    let mut render = Rasterizer::new(&view);
    let plain = paint(&mut render, None, false);
    let page = paint(&mut render, None, true);
    assert_eq!((page.width, page.height), (plain.width, plain.height));
    assert!(page.rgba != plain.rgba);
    let at = |b: &Bitmap, x: u32, y: u32| {
        let i = 4 * ((y - b.y) * b.width + x - b.x) as usize;
        <[u8; 4]>::try_from(&b.rgba[i..i + 4]).unwrap()
    };
    // Ink on paper is duller than the screen.
    assert_eq!(at(&plain, 2, 2), [0xe0, 0x20, 0x20, 255]);
    let [r, g, _, a] = at(&page, 2, 2);
    assert!(r < 0xe0 && g > 0x20 && a == 255, "{r} {g}");
    // Black areas are of two blacks: the large ones and the rest.
    let blacks: std::collections::BTreeSet<_> = (0..page.rgba.len() / 4)
        .filter(|i| plain.rgba[4 * i..4 * i + 3] == [0; 3])
        .map(|i| page.rgba[4 * i..4 * i + 3].to_vec())
        .collect();
    assert_eq!(blacks.len(), 2, "{blacks:?}");
    for (x, y, w, h) in
        [(0., 0., 90., 70.), (150.3, 110.7, 201.1, 99.9), (301., 160., 40., 40.), (520., 390., 80., 70.)]
    {
        let part = paint(&mut render, Some(Rect::new(x, y, w, h)), true);
        assert!(part.width > 0 && part.height > 0);
        for (i, pixel) in part.rgba.chunks(4).enumerate() {
            let (px, py) = (part.x + i as u32 % part.width, part.y + i as u32 / part.width);
            assert_eq!(pixel, at(&page, px, py), "{px},{py}");
        }
    }
}
