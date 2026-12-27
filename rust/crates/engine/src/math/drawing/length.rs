//! Lengths of attributes, in em of the element they belong to.

/// Read a length. A share or a number alone is taken of a whole, which is
/// also the answer for anything that is not a length.
pub(super) fn length(text: &str, whole: f64, scale: f64, em: f64) -> f64 {
    let text = text.trim();
    let named = match text {
        "veryverythinmathspace" => 1. / 18.,
        "verythinmathspace" => 2. / 18.,
        "thinmathspace" => 3. / 18.,
        "mediummathspace" => 4. / 18.,
        "thickmathspace" => 5. / 18.,
        "verythickmathspace" => 6. / 18.,
        "veryverythickmathspace" => 7. / 18.,
        "negativeveryverythinmathspace" => -1. / 18.,
        "negativeverythinmathspace" => -2. / 18.,
        "negativethinmathspace" => -3. / 18.,
        "negativemediummathspace" => -4. / 18.,
        "negativethickmathspace" => -5. / 18.,
        "negativeverythickmathspace" => -6. / 18.,
        "negativeveryverythickmathspace" => -7. / 18.,
        "thin" => 0.04,
        "medium" => 0.06,
        "thick" => 0.1,
        "normal" => 1.,
        "big" => 2.,
        "small" => 0.5_f64.sqrt(),
        "infinity" => 1e6,
        _ => f64::NAN,
    };
    if !named.is_nan() {
        return named;
    }
    let sign = text.starts_with(['+', '-']) as usize;
    let digits = text[sign..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(text.len(), |n| n + sign);
    let unit = &text[digits..];
    let m = match text[..digits].parse::<f64>() {
        Ok(m) => m.clamp(-1e7, 1e7),
        // Without digits the unit counts once.
        Err(_) if digits == 0 && sign == 0 => 1.,
        Err(_) => return whole,
    };
    let starts = |u: &str| unit.starts_with(u);
    if starts("em") {
        m
    } else if starts("ex") {
        m * 0.431
    } else if starts("pt") {
        m / 10.
    } else if starts("pc") {
        m * 1.2
    } else if starts("mu") {
        m / 18.
    } else if starts("px") {
        m / em / scale
    } else if starts("in") {
        m * 96. / em / scale
    } else if starts("cm") {
        m * (96. / 2.54) / em / scale
    } else if starts("mm") {
        m * (96. / 25.4) / em / scale
    } else if starts("%") {
        m / 100. * whole
    } else {
        m * whole
    }
}
