//! What an EPUB weighs, and the fee that a Kindle store keeps for it.
use crate::{Diagnostic, Error, Result};
use serde_json::{Value, json};

/// A store with its currency, the rate for a megabyte, the least fee and
/// the megabytes from which there is no fee.
type Rate = (&'static str, &'static str, f64, f64, Option<f64>);
/// The delivery rates of KDP for the royalty of 70 %, as of December 2026.
const RATES: [Rate; 13] = [
    ("com", "USD", 0.15, 0.01, None),
    ("ca", "CAD", 0.15, 0.01, None),
    ("com.br", "BRL", 0.3, 0.01, None),
    ("com.mx", "MXN", 1., 0.01, None),
    ("co.uk", "GBP", 0.1, 0.01, None),
    ("de", "EUR", 0.12, 0.01, None),
    ("fr", "EUR", 0.12, 0.01, None),
    ("es", "EUR", 0.12, 0.01, None),
    ("it", "EUR", 0.12, 0.01, None),
    ("nl", "EUR", 0.12, 0.01, None),
    ("in", "INR", 7., 1., None),
    ("co.jp", "JPY", 1., 1., Some(10.)),
    ("com.au", "AUD", 0.15, 0.01, None),
];

/// A file of the archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpubFile {
    /// Its path in the archive.
    pub path: String,
    /// Bytes as it is stored.
    pub bytes: usize,
    /// Bytes once unpacked.
    pub size: usize,
    /// `image`, `font`, `text`, `style`, `script`, `video` or `other`.
    pub kind: &'static str,
}

/// A picture that was written again to weigh less.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpubPicture {
    /// Its file in the project, or `cover`.
    pub file: String,
    /// Bytes of the original.
    pub before: usize,
    /// Bytes in the book.
    pub after: usize,
    /// Media type of the original.
    pub from: &'static str,
    /// Media type in the book.
    pub to: &'static str,
}

/// What a sale at one price leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpubRoyalty {
    /// List price, with its taxes.
    pub price: f64,
    /// Royalty after the fee.
    pub royalty: f64,
    /// Royalty of the same sale without a fee.
    pub without_fee: f64,
}

/// The fee of a store for the delivery of the book.
#[derive(Clone, Debug, PartialEq)]
pub struct EpubDelivery {
    /// The ending of the address of the store, such as `co.uk`.
    pub marketplace: &'static str,
    /// Currency of the store.
    pub currency: &'static str,
    /// Fee for each megabyte.
    pub rate: f64,
    /// The size that the store counts, in whole kilobytes.
    pub megabytes: f64,
    /// Fee of a sale.
    pub fee: f64,
    /// Royalties at each of the prices in the settings.
    pub royalties: Vec<EpubRoyalty>,
}

/// The weight of a written EPUB, under `epubGeneration.delivery`.
#[derive(Clone, Debug, PartialEq)]
pub struct EpubWeight {
    /// Bytes of the EPUB.
    pub bytes: usize,
    /// Every file, the heaviest first.
    pub files: Vec<EpubFile>,
    /// Pictures written again, by file.
    pub pictures: Vec<EpubPicture>,
    /// Estimated fee.
    pub delivery: EpubDelivery,
    /// It weighs more than `warnAboveMb`.
    pub over_limit: bool,
    /// Whether the settings ask to show the report.
    pub shown: bool,
    /// The heaviest files that a report names.
    heaviest: usize,
}

fn kind(path: &str) -> &'static str {
    match path.rsplit_once('.').map_or("", |(_, end)| end).to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" => "image",
        "woff" | "woff2" | "ttf" | "otf" => "font",
        "mp4" | "webm" | "ogv" | "mov" => "video",
        "xhtml" | "html" | "ncx" | "opf" | "xml" => "text",
        "css" => "style",
        "js" => "script",
        _ => "other",
    }
}
fn cents(n: f64) -> f64 {
    (n * 100.).round() / 100.
}
/// Whole numbers without a decimal point, as in the reports of 1.x.
fn plain(n: f64) -> Value {
    if n.fract() == 0. && n.abs() < 1e15 { json!(n as i64) } else { json!(n) }
}

impl EpubDelivery {
    fn new(bytes: usize, settings: &Value) -> Self {
        let part = |key: &str, or: f64| settings[key].as_f64().map_or(or, |v| v.clamp(0., 1.));
        let name = settings["marketplace"].as_str().unwrap_or("com");
        let &(marketplace, currency, rate, least, free) = RATES.iter().find(|rate| rate.0 == name).unwrap_or(&RATES[0]);
        let rate = settings["ratePerMb"].as_f64().filter(|v| *v >= 0.).unwrap_or(rate);
        let megabytes = bytes.div_ceil(1024) as f64 / 1024.;
        let fee = if free.is_some_and(|from| megabytes >= from) { 0. } else { cents(least.max(megabytes * rate)) };
        let (share, tax) = (part("royaltyRate", 0.7), part("vatRate", 0.));
        let mut prices: Vec<f64> =
            settings["listPrices"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        prices.retain(|price| *price > 0.);
        if prices.is_empty() {
            prices = vec![2.99, 4.99, 9.99, 12.99];
        }
        let royalties = prices.into_iter().map(|price| {
            let net = price / (1. + tax);
            let royalty = |net: f64| cents((share * net).max(0.));
            EpubRoyalty { price, royalty: royalty(net - fee), without_fee: royalty(net) }
        });
        Self { marketplace, currency, rate, megabytes, fee, royalties: royalties.collect() }
    }
}
impl EpubWeight {
    /// The stores whose fee is known.
    pub fn marketplaces() -> impl Iterator<Item = &'static str> {
        RATES.iter().map(|rate| rate.0)
    }
    pub(in crate::publication) fn new(
        epub: &[u8],
        settings: &Value,
        pictures: Vec<EpubPicture>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self> {
        let list = postext_compress::zip_index(epub, 0).map_err(|_| Error::Export("invalid EPUB archive".into()))?;
        let mut files: Vec<_> = list
            .iter()
            .map(|member| {
                let path = String::from_utf8_lossy(member.name()).into_owned();
                EpubFile { kind: kind(&path), path, bytes: member.stored(), size: member.size() }
            })
            .collect();
        files.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
        let delivery = EpubDelivery::new(epub.len(), settings);
        let limit = settings["warnAboveMb"].as_f64().unwrap_or(0.);
        let over_limit = limit > 0. && delivery.megabytes > limit;
        if over_limit {
            diagnostics.push(Diagnostic::warning(
                "epub.epubWeight",
                format!(
                    "the EPUB weighs {:.2} MB, over the {limit} MB set in epubGeneration.delivery.warnAboveMb",
                    delivery.megabytes
                ),
            ));
        }
        let heaviest = settings["heaviest"].as_f64().map_or(10, |n| n.round().max(1.) as usize);
        let shown = settings["report"].as_bool().unwrap_or(true);
        Ok(Self { bytes: epub.len(), files, pictures, delivery, over_limit, shown, heaviest })
    }
    /// Stored bytes of the files of one kind.
    pub fn of(&self, kind: &str) -> usize {
        self.files.iter().filter(|file| file.kind == kind).map(|file| file.bytes).sum()
    }
    /// The heaviest files, as many as the settings ask for.
    pub fn heaviest(&self) -> &[EpubFile] {
        &self.files[..self.heaviest.min(self.files.len())]
    }
    /// Pictures whose format changed.
    pub fn converted(&self) -> usize {
        self.pictures.iter().filter(|p| p.from != p.to).count()
    }
    /// Bytes that the pictures no longer take. Negative when a conversion
    /// weighs more than its original.
    pub fn saved(&self) -> i64 {
        self.pictures.iter().map(|p| p.before as i64 - p.after as i64).sum()
    }
    /// The report of 1.x, with its names.
    pub fn to_json(&self) -> Value {
        let kinds = ["image", "font", "text", "style", "script", "video", "other"];
        let by_kind: serde_json::Map<_, _> =
            kinds.map(|kind| (kind.to_owned(), self.of(kind).into())).into_iter().collect();
        let files = self.heaviest().iter();
        let files: Vec<_> =
            files.map(|f| json!({"path": f.path, "bytes": f.bytes, "size": f.size, "kind": f.kind})).collect();
        let changes = self.pictures.iter();
        let changes: Vec<_> = changes
            .map(
                |p| json!({"fileId": p.file, "before": p.before, "after": p.after, "fromType": p.from, "toType": p.to}),
            )
            .collect();
        let d = &self.delivery;
        let rows: Vec<_> = d
            .royalties
            .iter()
            .map(|r| json!({"listPrice": plain(r.price), "royalty": plain(r.royalty), "royaltyWithoutFee": plain(r.without_fee)}))
            .collect();
        json!({
            "totalBytes": self.bytes, "fileCount": self.files.len(), "heaviest": files, "byKind": by_kind,
            "images": {"changed": self.pictures.len(), "converted": self.converted(), "savedBytes": self.saved(),
                "changes": changes},
            "delivery": {"marketplace": d.marketplace, "currency": d.currency, "ratePerMb": plain(d.rate),
                "megabytes": plain(d.megabytes), "fee": plain(d.fee), "rows": rows},
            "overLimit": self.over_limit,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `estimateEpubDelivery` of 1.x with the same numbers.
    #[test]
    fn the_fee_of_a_store_is_that_of_the_reference() {
        let of = |bytes, settings: Value| {
            let d = EpubDelivery::new(bytes, &settings);
            let rows: Vec<_> = d.royalties.iter().map(|r| (r.price, r.royalty, r.without_fee)).collect();
            (d.currency, d.megabytes, d.fee, rows)
        };
        let rows = vec![(2.99, 1.79, 2.09), (4.99, 3.19, 3.49), (9.99, 6.69, 6.99), (12.99, 8.79, 9.09)];
        assert_eq!(of(3_000_000, Value::Null), ("USD", 2.861328125, 0.43, rows));
        // Large files are free in Japan, and small ones pay the least fee.
        let japan = json!({"marketplace": "co.jp", "listPrices": [500]});
        assert_eq!(of(12_000_000, japan.clone()), ("JPY", 11.4443359375, 0., vec![(500., 350., 350.)]));
        assert_eq!(of(900_000, japan), ("JPY", 0.8583984375, 1., vec![(500., 349.3, 350.)]));
        let own = json!({"marketplace": "de", "vatRate": 0.04, "royaltyRate": 0.35, "listPrices": [0, 3.5]});
        assert_eq!(of(700, own), ("EUR", 0.0009765625, 0.01, vec![(3.5, 1.17, 1.18)]));
    }
}
