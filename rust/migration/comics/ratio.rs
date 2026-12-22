// Standalone arithmetic check against the compiled production source.
#[path = "../../crates/engine/src/comics/lettering/rank/ratio.rs"]
mod ratio;

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn score_log(x: f64) -> f64 {
    ratio::log(x)
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let mut count = 0;
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (x, y) = line.split_once(' ').unwrap();
        let x = x.parse().unwrap();
        let expected = y.parse::<f64>().unwrap();
        let actual = ratio::log(x);
        assert_eq!(actual.to_bits(), expected.to_bits(), "log({x})");
        count += 1;
    }
    assert_eq!(count, 205_837);
}
