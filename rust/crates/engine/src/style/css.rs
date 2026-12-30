//! Resolve the RGB forms used in authored Postext colours. Keep hexadecimal
//! parsing separate for consumers that explicitly require a hexadecimal id.
use super::Color;

fn channel(token: &str, scale: f64) -> Option<u8> {
    let token = token.trim();
    let (n, denominator) = token.strip_suffix('%').map_or((token, scale), |s| (s, 100.));
    let n: f64 = n.parse().ok()?;
    n.is_finite().then(|| ((n / denominator).clamp(0., 1.) * 255.).round() as u8)
}

impl Color {
    /// An RGB colour in a Postext style. Both comma-separated and space
    /// separated channels are allowed. A slash precedes the latter's alpha.
    pub(crate) fn css(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.starts_with('#') {
            return Self::from_hex(text);
        }
        if text.eq_ignore_ascii_case("transparent") {
            return Some(Self::CLEAR);
        }
        let (function, body) = text.strip_suffix(')')?.split_once('(')?;
        if !function.eq_ignore_ascii_case("rgb") && !function.eq_ignore_ascii_case("rgba") {
            return None;
        }
        let (r, g, b, a) = if body.contains(',') {
            let mut parts = body.split(',');
            let channels = (parts.next()?, parts.next()?, parts.next()?, parts.next());
            if parts.next().is_some() {
                return None;
            }
            channels
        } else {
            let (rgb, a) = body.split_once('/').map_or((body, None), |(rgb, a)| (rgb, Some(a)));
            let mut parts = rgb.split_whitespace();
            let channels = (parts.next()?, parts.next()?, parts.next()?, a);
            if parts.next().is_some() {
                return None;
            }
            channels
        };
        let a = if let Some(token) = a { channel(token, 1.)? } else { 255 };
        Some(Self { r: channel(r, 255.)?, g: channel(g, 255.)?, b: channel(b, 255.)?, a })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn styles_accept_rgb_components_and_opacity() {
        for (text, hex) in [
            ("rgb(0 10 255)", "#000aff"),
            ("RGBA(100%, 0, 0, .5)", "#ff000080"),
            ("rgb(-2 0 300 / 25%)", "#0000ff40"),
            ("transparent", "#00000000"),
        ] {
            assert_eq!(Color::css(text), Color::from_hex(hex));
        }
        for text in ["rgb(1 2)", "rgb(3,4,5,NaN)", "rgba(0 0 0 /)", "rg(2 2 2)", "rgb(1,2,3,4,5)"] {
            assert_eq!(Color::css(text), None);
        }
    }
}
