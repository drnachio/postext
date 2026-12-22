// Compare identical inputs on the two Rust targets. The JS driver
// also computes the original result using V8's Math functions.
#[cfg(feature = "contours")]
mod angle;

#[unsafe(no_mangle)]
pub extern "C" fn probe(mode: u32, x: f64, y: f64) -> f64 {
    match mode {
        0 => x.sin(),
        1 => x.cos(),
        2 => x.powf(y),
        3 => x.hypot(y),
        4 => libm::sin(x),
        5 => libm::cos(x),
        6 => libm::pow(x, y),
        7 => libm::hypot(x, y),
        #[cfg(feature = "contours")]
        9 => angle::sin(x),
        #[cfg(feature = "contours")]
        10 => angle::cos(x),
        #[cfg(feature = "contours")]
        11 => pxfm::f_pow(x, y),
        #[cfg(feature = "contours")]
        12 => angle::skew_tan(x),
        _ => {
            let a = x.abs().max(y.abs());
            if a == 0.0 {
                return 0.0;
            }
            let dx = x / a;
            let dy = y / a;
            (dx * dx + dy * dy).sqrt() * a
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let mut buffer = String::new();
    use std::fmt::Write;
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let mut parts = line.split_whitespace();
        let mut next = || parts.next().unwrap();
        let mode = next().parse::<u32>().unwrap();
        let x = next().parse().unwrap();
        let y = next().parse().unwrap();
        #[cfg(feature = "contours")]
        if mode == 12 {
            writeln!(&mut buffer, "{} {} {}", probe(mode, x, y), x.tan(), pxfm::f_tan(x)).unwrap();
            continue;
        }
        write!(&mut buffer, "{} {} {}", probe(mode, x, y), probe(mode + 4, x, y), probe(8, x, y)).unwrap();
        #[cfg(feature = "contours")]
        if mode < 3 {
            write!(&mut buffer, " {}", probe(9 + mode, x, y)).unwrap();
        }
        buffer.push('\n');
    }
    print!("{buffer}");
}
#[cfg(target_arch = "wasm32")]
fn main() {}
