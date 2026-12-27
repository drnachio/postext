//! The colours of the named model.
use super::parser::bad;
use crate::Result;

const NAMES: [(&str, u32); 68] = [
    ("Apricot", 0xfbb982),
    ("Aquamarine", 0x00b5be),
    ("Bittersweet", 0xc04f17),
    ("Black", 0x221e1f),
    ("Blue", 0x2d2f92),
    ("BlueGreen", 0x00b3b8),
    ("BlueViolet", 0x473992),
    ("BrickRed", 0xb6321c),
    ("Brown", 0x792500),
    ("BurntOrange", 0xf7921d),
    ("CadetBlue", 0x74729a),
    ("CarnationPink", 0xf282b4),
    ("Cerulean", 0x00a2e3),
    ("CornflowerBlue", 0x41b0e4),
    ("Cyan", 0x00aeef),
    ("Dandelion", 0xfdbc42),
    ("DarkOrchid", 0xa4538a),
    ("Emerald", 0x00a99d),
    ("ForestGreen", 0x009b55),
    ("Fuchsia", 0x8c368c),
    ("Goldenrod", 0xffdf42),
    ("Gray", 0x949698),
    ("Green", 0x00a64f),
    ("GreenYellow", 0xdfe674),
    ("JungleGreen", 0x00a99a),
    ("Lavender", 0xf49ec4),
    ("LimeGreen", 0x8dc73e),
    ("Magenta", 0xec008c),
    ("Mahogany", 0xa9341f),
    ("Maroon", 0xaf3235),
    ("Melon", 0xf89e7b),
    ("MidnightBlue", 0x006795),
    ("Mulberry", 0xa93c93),
    ("NavyBlue", 0x006eb8),
    ("OliveGreen", 0x3c8031),
    ("Orange", 0xf58137),
    ("OrangeRed", 0xed135a),
    ("Orchid", 0xaf72b0),
    ("Peach", 0xf7965a),
    ("Periwinkle", 0x7977b8),
    ("PineGreen", 0x008b72),
    ("Plum", 0x92268f),
    ("ProcessBlue", 0x00b0f0),
    ("Purple", 0x99479b),
    ("RawSienna", 0x974006),
    ("Red", 0xed1b23),
    ("RedOrange", 0xf26035),
    ("RedViolet", 0xa1246b),
    ("Rhodamine", 0xef559f),
    ("RoyalBlue", 0x0071bc),
    ("RoyalPurple", 0x613f99),
    ("RubineRed", 0xed017d),
    ("Salmon", 0xf69289),
    ("SeaGreen", 0x3fbc9d),
    ("Sepia", 0x671800),
    ("SkyBlue", 0x46c5dd),
    ("SpringGreen", 0xc6dc67),
    ("Tan", 0xda9d76),
    ("TealBlue", 0x00aeb3),
    ("Thistle", 0xd883b7),
    ("Turquoise", 0x00b4ce),
    ("Violet", 0x58429b),
    ("VioletRed", 0xef58a0),
    ("White", 0xffffff),
    ("WildStrawberry", 0xee2967),
    ("Yellow", 0xfff200),
    ("YellowGreen", 0x98cc70),
    ("YellowOrange", 0xfaa21a),
];

pub(super) fn named(name: &str) -> Option<u32> {
    NAMES.binary_search_by(|c| c.0.cmp(name)).ok().map(|i| NAMES[i].1)
}
/// A colour given by numbers, as a hexadecimal one.
pub(super) fn value(model: &str, def: &str) -> Result<String> {
    let none = || bad("colour value");
    let count = match model {
        "" | "named" => return Ok(def.to_owned()),
        "rgb" | "RGB" => 3,
        "gray" => 1,
        _ => return Err(bad("colour model")),
    };
    let mut out = String::from("#");
    let parts: Vec<_> = def.split(',').map(str::trim).collect();
    if parts.len() != count {
        return Err(none());
    }
    for p in parts {
        let digits = p.bytes().all(|b| b.is_ascii_digit() || b == b'.' && model != "RGB");
        let n: f64 = p.parse().ok().filter(|_| digits).ok_or_else(none)?;
        let n = if model == "RGB" { n } else { n * 255. };
        if n > 255. {
            return Err(none());
        }
        let part = format!("{:02x}", n as u8);
        out.push_str(&part.repeat(if count == 1 { 3 } else { 1 }));
    }
    Ok(out)
}
