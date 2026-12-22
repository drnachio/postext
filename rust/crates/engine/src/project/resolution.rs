//! Resolve print size without stamping a synthetic PPI onto the resource.
//! In particular the review path can distinguish a declaration from a
//! file header. Keep the 1.x half-unit tolerance for placeholder metadata.
use serde_json::Value;

fn positive(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite() && *n > 0.)
}

/// Authored print resolution. An embedded tag alone is not a request
/// to warn when the column is narrower than the picture's print size.
pub(crate) fn print_resolution(bitmap: &Value, policy: &Value) -> Option<f64> {
    positive(&bitmap["resolution"]).or_else(|| positive(policy))
}

pub(crate) fn layout_resolution(bitmap: &Value, policy: &Value, dpi: f64) -> f64 {
    let source = print_resolution(bitmap, policy).or_else(|| {
        if policy != "file" {
            return None;
        }
        positive(&bitmap["fileResolution"]).filter(|n| (n - 72.).abs() >= 0.5 && (n - 96.).abs() >= 0.5)
    });
    source
        .filter(|n| {
            let scale = dpi / n;
            // A finite scale can still overflow when applied to the two
            // physical dimensions. Avoid an infinite / infinite aspect.
            scale.is_normal()
                && ["width", "height"].iter().all(|&key| positive(&bitmap[key]).is_none_or(|v| (v * scale).is_normal()))
        })
        .unwrap_or(dpi)
}

impl super::Resource {
    pub(crate) fn print_width(&self, policy: &Value, dpi: f64, intrinsic: Option<(u32, u32)>) -> Option<f64> {
        let spec = self.metadata();
        let b = if spec["bitmap"].is_object() {
            &spec["bitmap"]
        } else {
            super::entries::bitmap(spec["file"].as_str()?)?;
            spec
        };
        let res = print_resolution(b, policy)?;
        let pixels = positive(&b["width"]).or_else(|| intrinsic.map(|(w, _)| f64::from(w)))?;
        let width = pixels * (dpi / res);
        (width.is_finite() && width > 0.).then_some(width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn header_tolerance_and_authored_precedence() {
        for ppi in [71.5, 72.5, 95.5, 96.5, 180.] {
            let b = json!({"fileResolution":ppi});
            assert_eq!(layout_resolution(&b, &json!("file"), 144.), ppi);
            assert_eq!(print_resolution(&b, &json!("file")), None);
            assert_eq!(layout_resolution(&b, &json!(320), 144.), 320.);
            assert_eq!(layout_resolution(&b, &Value::Null, 144.), 144.);
        }
        for ppi in [-5., 0., 71.51, 72., 72.49, 95.51, 96., 96.49] {
            let mut b = json!({"fileResolution":ppi,"resolution":0});
            assert_eq!(layout_resolution(&b, &json!("file"), 144.), 144.);
            b["resolution"] = 72.into();
            assert_eq!(layout_resolution(&b, &json!("file"), 144.), 72.);
            assert_eq!(print_resolution(&b, &json!(320)), Some(72.));
        }
    }
}
