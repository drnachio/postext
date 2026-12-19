use std::collections::BTreeSet;

/// Arithmetic in a calculated form field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Add all terms.
    Sum,
    /// Multiply all terms.
    Product,
    /// Smallest value.
    Min,
    /// Largest value.
    Max,
    /// Arithmetic mean.
    Average,
}
impl Operation {
    /// Source name of this operation.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sum => "sum",
            Self::Product => "product",
            Self::Min => "min",
            Self::Max => "max",
            Self::Average => "avg",
        }
    }
}
/// An operand, in authored order. Repeated terms remain distinct.
#[derive(Clone, Debug, PartialEq)]
pub enum Argument {
    /// A named field.
    Field(String),
    /// A finite decimal constant.
    Number(f64),
    /// A nested calculation.
    Call(Calculation),
}
/// A parsed expression. Only the five documented operations are accepted.
/// Depth is limited to 48 and source size to 64 KiB.
#[derive(Clone, Debug, PartialEq)]
pub struct Calculation {
    op: Operation,
    args: Vec<Argument>,
}
impl Calculation {
    /// Read one complete call. Invalid or trailing input yields None.
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.is_empty() || raw.len() > 65536 {
            return None;
        }
        let mut rest = raw;
        let result = call(&mut rest, 0)?;
        rest.trim().is_empty().then_some(result)
    }
    /// Operation at the root of this expression.
    pub fn operation(&self) -> Operation {
        self.op
    }
    /// Its arguments in source order.
    pub fn arguments(&self) -> &[Argument] {
        &self.args
    }
    /// Distinct referenced names in order of first use.
    pub fn fields(&self) -> Vec<&str> {
        fn collect<'a>(c: &'a Calculation, seen: &mut BTreeSet<&'a str>, out: &mut Vec<&'a str>) {
            for a in &c.args {
                match a {
                    Argument::Field(s) if seen.insert(s.as_str()) => out.push(s),
                    Argument::Call(inner) => collect(inner, seen, out),
                    _ => (),
                }
            }
        }
        let mut out = vec![];
        collect(self, &mut BTreeSet::new(), &mut out);
        out
    }
    /// Evaluate with a caller-provided field resolver. Empty or unavailable
    /// entries contribute zero. Nonfinite results return None. Only the
    /// outermost result is rounded, to six decimal places.
    pub fn evaluate(&self, mut read: impl FnMut(&str) -> Option<f64>) -> Option<f64> {
        fn compute(c: &Calculation, read: &mut impl FnMut(&str) -> Option<f64>) -> Option<f64> {
            let mut value = match c.op {
                Operation::Product => 1.,
                Operation::Min => f64::INFINITY,
                Operation::Max => f64::NEG_INFINITY,
                _ => 0.,
            };
            for a in &c.args {
                let x = match a {
                    Argument::Field(k) => read(k).unwrap_or(0.),
                    Argument::Number(n) => *n,
                    Argument::Call(inner) => compute(inner, read)?,
                };
                if !x.is_finite() {
                    return None;
                }
                value = match c.op {
                    Operation::Product => value * x,
                    Operation::Min => value.min(x),
                    Operation::Max => value.max(x),
                    _ => value + x,
                };
            }
            if c.op == Operation::Average {
                value /= c.args.len() as f64
            }
            value.is_finite().then_some(value)
        }
        let n = compute(self, &mut read)? * 1e6;
        n.is_finite().then(|| (n.floor() + f64::from(n - n.floor() >= 0.5)) / 1e6)
    }
}
fn call(rest: &mut &str, depth: usize) -> Option<Calculation> {
    if depth >= 48 {
        return None;
    }
    let (name, after) = rest.trim_start().split_once('(')?;
    let op = match name.trim_end().to_ascii_lowercase().as_str() {
        "sum" => Operation::Sum,
        "product" => Operation::Product,
        "min" => Operation::Min,
        "max" => Operation::Max,
        "avg" => Operation::Average,
        _ => return None,
    };
    *rest = after;
    let mut args = vec![];
    loop {
        let at = rest.find(['(', ')', ','])?;
        if rest.as_bytes()[at] == b'(' {
            args.push(Argument::Call(call(rest, depth + 1)?));
            *rest = rest.trim_start();
        } else {
            let word = rest[..at].trim();
            if !word.is_empty() {
                let digits = word.strip_prefix('-').unwrap_or(word);
                let number = digits.bytes().all(|c| c.is_ascii_digit() || c == b'.')
                    && digits.bytes().any(|c| c.is_ascii_digit())
                    && digits.matches('.').count() <= 1;
                if number {
                    let n = word.parse::<f64>().ok()?;
                    if !n.is_finite() {
                        return None;
                    }
                    args.push(Argument::Number(n))
                } else {
                    args.push(Argument::Field(word.to_owned()))
                }
            }
            *rest = &rest[at..];
        }
        match rest.as_bytes().first()? {
            b',' => *rest = &rest[1..],
            b')' => {
                *rest = &rest[1..];
                break;
            }
            _ => return None,
        }
    }
    (!args.is_empty()).then_some(Calculation { op, args })
}
