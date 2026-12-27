//! What the chemistry rules do, and the TeX of each part.
use super::{super::parser::bad, Buffer, Found, Out, Piece, find, go, piece, whole};
use crate::Result;

const PHANTOM: &str = "{\\vphantom{A}}";

fn arrow(s: &str) -> Result<&'static str> {
    Ok(match s {
        "->" | "→" | "⟶" => "rightarrow",
        "<-" => "leftarrow",
        "<->" => "leftrightarrow",
        "<-->" => "leftrightarrows",
        "<=>" | "⇌" => "rightleftharpoons",
        "<=>>" => "Rightleftharpoons",
        "<<=>" => "Leftrightharpoons",
        _ => return Err(bad("reaction arrow")),
    })
}
fn bond(s: &str) -> Result<Piece> {
    Ok(piece(match s {
        "-" | "1" => "{-}",
        "=" | "2" => "{=}",
        "#" | "3" => "{\\equiv}",
        "~" => "{\\tripledash}",
        "~-" => "{\\rlap{\\lower.1em{-}}\\raise.1em{\\tripledash}}",
        "~=" | "~--" => "{\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{\\tripledash}}-}",
        "-~-" => "{\\rlap{\\lower.2em{-}}\\rlap{\\raise.2em{-}}\\tripledash}",
        "..." => "{{\\cdot}{\\cdot}{\\cdot}}",
        "...." => "{{\\cdot}{\\cdot}{\\cdot}{\\cdot}}",
        "->" => "{\\rightarrow}",
        "<-" => "{\\leftarrow}",
        "<" => "{<}",
        ">" => "{>}",
        _ => return Err(bad("chemical bond")),
    }))
}
fn operator(s: &str) -> Result<Piece> {
    let tex = match s {
        "+" | "-" | "=" | "<" | ">" | "\\pm" | "\\approx" => s,
        "<<" => "\\ll",
        ">>" => "\\gg",
        "$\\approx$" => "\\approx",
        "v" | "(v)" => return Ok(piece(" \\downarrow{} ")),
        "^" | "(^)" => return Ok(piece(" \\uparrow{} ")),
        _ => return Err(bad("reaction operator")),
    };
    Ok(piece(format!(" {{}}{tex}{{}} ")))
}
/// Parts with a fixed text, or with the text that was read.
fn part(kind: &str, p: &str) -> Result<Piece> {
    Ok(piece(match kind {
        "hyphen" => "\\text{-}",
        "ellipsis" => "\\ldots ",
        "addition compound" => "\\,{\\cdot}\\,",
        "electron dot" => "\\mkern1mu \\bullet\\mkern1mu ",
        "KV x" => "{\\times}",
        "prime" => "\\prime ",
        "tinySkip" => "\\mkern2mu",
        "circa" => "{\\sim}",
        "commaDecimal" => "{,}",
        "comma enumeration S" => return Ok(piece(format!("{{{p}}}\\mkern1mu "))),
        "1st-level escape" => return Ok(Piece { text: format!("{p} "), bare: true }),
        _ => return Err(bad("chemistry")),
    }))
}
fn text(s: &str) -> Piece {
    if s.contains(['^', '_']) {
        let s = s.replacen(' ', "~", 1).replacen('-', "\\text{-}", 1);
        return piece(format!("\\mathrm{{{s}}}"));
    }
    piece(format!("\\text{{{s}}}"))
}
fn fits(pattern: &str, s: &str) -> Result<bool> {
    Ok(find(pattern, s)?.is_some())
}
fn guarded(s: String) -> String {
    if s.starts_with(['+', '-']) { format!("{{{s}}}") } else { s }
}
fn numerals(a: &str, b: &str) -> String {
    let c = format!("\\frac{{{a}}}{{{b}}}");
    format!("\\mathchoice{{\\textstyle{c}}}{{{c}}}{{{c}}}{{{c}}}")
}

/// One entity: amount, element, scripts on both sides and charge.
fn entity(b: &mut Buffer, out: &mut Out, follows: u8, depth: usize) -> Result<()> {
    if !b.arrow.is_empty() {
        out.push(reaction(b, depth)?);
        b.clear();
        return Ok(());
    }
    let none = |all: &[&String]| all.iter().all(|s| s.is_empty());
    if none(&[&b.a, &b.b, &b.p, &b.o, &b.q, &b.d]) && follows == 0 {
        b.clear();
        return Ok(());
    }
    if b.gap {
        out.push(piece("~"))
    }
    let bare = none(&[&b.o, &b.q, &b.d]);
    let scripts = !none(&[&b.b, &b.p]);
    if bare && !scripts && follows != 2 {
        b.o = std::mem::take(&mut b.a)
    } else if bare && scripts {
        b.o = std::mem::take(&mut b.a);
        b.d = std::mem::take(&mut b.b);
        b.q = std::mem::take(&mut b.p);
    } else if !b.o.is_empty() && b.kind == "kv" {
        if fits("d-oxidation$", &b.d)? {
            b.kind = "oxidation"
        } else if b.q.is_empty() {
            b.kind = ""
        }
    }
    let read = |s: &str, name: &'static str| go(s, name, depth + 1).map(|o| whole(&o));
    let charge = if b.kind == "oxidation" { "oxidation" } else { "bd" };
    let mut tex = String::new();
    let a = guarded(read(&b.a, "a")?);
    if !a.is_empty() {
        tex += &a;
        tex += "\\,";
    }
    let (up, down) = (read(&b.b, "bd")?, read(&b.p, "pq")?);
    if !up.is_empty() || !down.is_empty() {
        tex += &format!(
            "{PHANTOM}^{{\\hphantom{{{up}}}}}_{{\\hphantom{{{down}}}}}\\mkern-1.5mu{PHANTOM}\
             ^{{\\smash[t]{{\\vphantom{{2}}}}\\llap{{{up}}}}}_{{\\vphantom{{2}}\\llap{{\\smash[t]{{{down}}}}}}}"
        )
    }
    tex += &guarded(read(&b.o, "o")?);
    let (q, d) = (read(&b.q, "pq")?, read(&b.d, charge)?);
    let sub = if q.is_empty() { q } else { format!("_{{\\smash[t]{{{q}}}}}") };
    let sup = if d.is_empty() { d } else { format!("^{{{d}}}") };
    if b.kind == "kv" {
        if !sub.is_empty() || !sup.is_empty() {
            tex += PHANTOM
        }
        tex += &sup;
        tex += &sub;
    } else {
        let order = if b.kind == "oxidation" { [sup, sub] } else { [sub, sup] };
        for s in order.iter().filter(|s| !s.is_empty()) {
            tex += PHANTOM;
            tex += s;
        }
    }
    out.push(piece(tex));
    b.clear();
    Ok(())
}
fn reaction(b: &Buffer, depth: usize) -> Result<Piece> {
    let label = |(kind, s): &(String, String)| {
        Ok::<_, crate::Error>(match kind.as_str() {
            "M" => whole(&go(s, "tex-math", depth + 1)?),
            "T" => text(s).text,
            _ => whole(&go(s, "ce", depth + 1)?),
        })
    };
    let (above, below) = (label(&b.above)?, label(&b.below)?);
    let name = arrow(&b.arrow)?;
    if above.is_empty() && below.is_empty() {
        return Ok(piece(format!(" {{}}\\mathrel{{\\long{name}}}{{}} ")));
    }
    if matches!(b.arrow.as_str(), "<=>" | "<=>>" | "<<=>" | "<-->") {
        let mut tex = format!("\\long{name}");
        if !above.is_empty() {
            tex = format!("\\overset{{{above}}}{{{tex}}}")
        }
        if !below.is_empty() {
            let drop = if b.arrow == "<-->" { 2 } else { 6 };
            tex = format!("\\underset{{\\lower{drop}mu{{{below}}}}}{{{tex}}}")
        }
        return Ok(piece(format!(" {{}}\\mathrel{{{tex}}}{{}} ")));
    }
    let below = if below.is_empty() { below } else { format!("[{{{below}}}]") };
    Ok(piece(format!(" {{}}\\mathrel{{\\x{name}{below}{{{above}}}}}{{}} ")))
}
fn after_letter(b: &mut Buffer, m: &str, digits: bool, out: &mut Out, depth: usize) -> Result<()> {
    let orbital = find("orbital", &b.o)?;
    let latin = fits("one lowercase latin letter $", &b.o)?;
    let other = fits("one lowercase greek letter $", &b.o)? || fits("$one lowercase latin letter$ $", &b.o)?;
    let whole_orbital = orbital.as_ref().is_some_and(|f| f.used == b.o.len());
    let hyphen = m == "-" && (whole_orbital || latin || other);
    let alone = [&b.a, &b.b, &b.p, &b.d, &b.q].iter().all(|s| s.is_empty());
    if hyphen && alone && orbital.is_none() && latin {
        b.o = format!("${}$", b.o)
    }
    if hyphen {
        entity(b, out, 0, depth)?;
        out.push(part("hyphen", "")?);
    } else if digits && !b.d.is_empty() && b.d.bytes().all(|c| c.is_ascii_digit()) {
        b.d += m;
        entity(b, out, 0, depth)?;
    } else {
        entity(b, out, 0, depth)?;
        out.push(bond("-")?);
    }
    Ok(())
}

fn grouped(s: &str, whole_part: bool, out: &mut Out) {
    let n = s.len();
    let first = if whole_part && n > 4 { (n - 1) % 3 + 1 } else { 3.min(n) };
    if n <= 4 || !s.is_ascii() {
        return out.push(piece(s));
    }
    out.push(piece(&s[..first]));
    let mut i = first;
    while i < n {
        out.push(piece("\\mkern2mu "));
        let end = (i + 3).min(n);
        out.push(piece(&s[i..end]));
        i = end;
    }
}
fn degrees(s: &str) -> String {
    let mut s = s.to_owned();
    for unit in ["C", "F"] {
        for old in ["°", "^o", "^{o}"] {
            s = s.replace(&format!("{old}{unit}"), &format!("{{}}^{{\\circ}}{unit}"))
        }
    }
    s
}
fn unwrap(s: &str) -> Result<String> {
    let inner = find("{(...)}", s)?.filter(|f| f.used == s.len());
    Ok(inner.map_or_else(|| s.to_owned(), |f| f.text().to_owned()))
}
fn unit(b: &mut Buffer, out: &mut Out, depth: usize) -> Result<()> {
    let (top, low) = (degrees(&unwrap(&b.d)?), degrees(&unwrap(&b.q)?));
    if low.is_empty() {
        out.extend(go(&top, "pu-2", depth + 1)?);
    } else {
        let (top, low) = (go(&top, "pu", depth + 1)?, go(&low, "pu", depth + 1)?);
        if b.o == "//" {
            out.push(piece(numerals(&whole(&top), &whole(&low))))
        } else {
            let wide = top.len() > 1 || low.len() > 1;
            out.extend(top);
            out.push(piece(if wide { "\\,/\\," } else { "/" }));
            out.extend(low);
        }
    }
    b.clear();
    Ok(())
}
fn measured(m: &Found, out: &mut Out, power: bool, depth: usize) -> Result<()> {
    let g = |i: usize| m.groups.get(i).map_or("", String::as_str);
    match g(0) {
        "" => {}
        "+-" | "+/-" => out.push(piece("\\pm ")),
        s => out.push(piece(s)),
    }
    if power {
        out.extend(go(g(1), "pu-9,9", depth + 1)?);
        out.push(piece(format!("^{{{}}}", g(2))));
        return Ok(());
    }
    if !g(1).is_empty() {
        out.extend(go(g(1), "pu-9,9", depth + 1)?);
        if g(2).contains([',', '.']) {
            out.extend(go(g(2), "pu-9,9", depth + 1)?)
        } else if !g(2).is_empty() {
            out.push(piece(g(2)))
        }
        if !g(3).is_empty() || !g(4).is_empty() {
            out.push(piece(if g(3) == "e" || g(4) == "*" { "\\cdot " } else { "\\times " }))
        }
    }
    if !g(5).is_empty() {
        out.push(piece(format!("10^{{{}}}", g(5))))
    }
    Ok(())
}

pub(super) fn act(
    machine: &'static str,
    action: &str,
    option: Option<&str>,
    b: &mut Buffer,
    found: &Found,
    out: &mut Out,
    depth: usize,
) -> Result<()> {
    let m = found.text();
    let read = |s: &str, name: &'static str| go(s, name, depth + 1);
    let two = |name: &'static str| {
        let second = found.groups.get(1).map_or("", String::as_str);
        Ok::<_, crate::Error>((whole(&read(m, name)?), whole(&read(second, name)?)))
    };
    let given = option.unwrap_or(m);
    match action {
        "a=" => b.a += m,
        "b=" => b.b += m,
        "p=" => b.p += m,
        "o=" => b.o += m,
        "o=+p1" => b.o += given,
        "q=" => b.q += m,
        "d=" => b.d += m,
        "rm=" => b.rm += m,
        "text=" => b.text += m,
        "insert" | "insert+p1" => out.push(part(given, m)?),
        "copy" => out.push(piece(m)),
        "write" => out.push(piece(given)),
        "rm" => out.push(piece(format!("\\mathrm{{{m}}}"))),
        "text" => out.extend(read(m, "text")?),
        "tex-math" => out.extend(read(m, "tex-math")?),
        "tex-math tight" => out.extend(read(m, "tex-math tight")?),
        "ce" => out.extend(read(m, "ce")?),
        "pu" => out.extend(read(m, "pu")?),
        "9,9" => out.extend(read(m, "9,9")?),
        "bond" => out.push(bond(given)?),
        "color0-output" => out.push(piece(format!("\\color{{{m}}}"))),
        "1/2" => {
            let k = usize::from(m.starts_with(['+', '-']));
            if k > 0 {
                out.push(piece(&m[..1]))
            }
            let (top, low) = m[k..].split_once('/').unwrap_or((&m[k..], ""));
            let n = low.bytes().take_while(u8::is_ascii_digit).count();
            out.push(piece(numerals(&top.replace('$', ""), &low[..n])));
            if n < low.len() {
                out.push(piece(low[n..].replace('$', "") + " "))
            }
        }
        "o after d" => {
            let counts = b.d.bytes().all(|c| c.is_ascii_digit()) && b.d.starts_with(|c: char| ('1'..='9').contains(&c));
            let kept = if counts { std::mem::take(&mut b.d) } else { String::new() };
            entity(b, out, 0, depth)?;
            if counts {
                out.push(piece("\\mkern2mu"));
                b.b = kept
            }
            b.o += m
        }
        "d= kv" => {
            b.d = m.to_owned();
            b.kind = "kv"
        }
        "charge or bond" => {
            if b.bond_first {
                entity(b, out, 0, depth)?;
                out.push(bond("-")?)
            } else {
                b.d = m.to_owned()
            }
        }
        "- after o/d" => after_letter(b, m, option == Some("true"), out, depth)?,
        "a to o" => b.o = std::mem::take(&mut b.a),
        "sb=true" => b.gap = true,
        "sb=false" => b.gap = false,
        "beginsWithBond=true" => b.bond_first = true,
        "beginsWithBond=false" => b.bond_first = false,
        "parenthesisLevel++" => b.parens += 1,
        "parenthesisLevel--" => b.parens -= 1,
        "state of aggregation" => {
            let gap = if machine == "pq" { 1 } else { 2 };
            out.push(piece(format!("\\mskip{gap}mu {}", whole(&read(m, "o")?))))
        }
        "comma" if machine == "ce" => {
            let mark = m.trim_end();
            let gap = if mark != m && b.parens == 0 { 6 } else { 3 };
            out.push(piece(format!("{{{mark}}}\\mkern{gap}mu ")))
        }
        "comma" => out.push(piece("{,}")),
        "output" => match machine {
            "ce" => {
                let follows = option.and_then(|o| o.parse().ok()).unwrap_or(0);
                entity(b, out, follows, depth)?
            }
            "text" => {
                if !b.text.is_empty() {
                    out.push(text(&b.text));
                    b.clear()
                }
            }
            "pu" => unit(b, out, depth)?,
            "pu-2" => {
                if let Some(f) = find("{(...)}", &b.rm)?.filter(|f| f.used == b.rm.len()) {
                    out.extend(read(f.text(), "pu")?)
                } else if !b.rm.is_empty() {
                    out.push(piece(format!("\\mathrm{{{}}}", b.rm)))
                }
                b.clear()
            }
            _ => {
                if !b.o.is_empty() {
                    out.push(piece(format!("{} ", b.o)));
                    b.clear()
                }
            }
        },
        "output-0" | "output-o" => {
            grouped(&b.text, action == "output-0", out);
            b.clear()
        }
        "oxidation-output" => {
            out.push(piece("{"));
            out.extend(read(m, "oxidation")?);
            out.push(piece("}"))
        }
        "frac-output" => {
            let (a, c) = two("ce")?;
            out.push(piece(format!("\\frac{{{a}}}{{{c}}}")))
        }
        "overset-output" | "underset-output" => {
            let (a, c) = two("ce")?;
            let name = if action.starts_with('o') { "overset" } else { "underset" };
            out.push(piece(format!("\\{name}{{{a}}}{{{c}}}")))
        }
        "underbrace-output" => {
            let (a, c) = two("ce")?;
            out.push(piece(format!("\\underbrace{{{a}}}_{{{c}}}")))
        }
        "color-output" => {
            let (_, body) = match machine {
                "pq" | "bd" => (String::new(), whole(&read(found.groups.get(1).map_or("", String::as_str), machine)?)),
                _ => (String::new(), whole(&read(found.groups.get(1).map_or("", String::as_str), "ce")?)),
            };
            out.push(piece(format!("{{\\color{{{m}}}{{{body}}}}}")))
        }
        "r=" => b.arrow = m.to_owned(),
        "rdt=" => b.above.0 = m.to_owned(),
        "rd=" => b.above.1 = m.to_owned(),
        "rqt=" => b.below.0 = m.to_owned(),
        "rq=" => b.below.1 = m.to_owned(),
        "operator" => out.push(operator(given)?),
        "roman-numeral" => out.push(piece(format!("\\mathrm{{{}}}", b.o))),
        "tight operator" => b.o += &format!("{{{m}}}"),
        "enumber" => measured(found, out, false, depth)?,
        "number^" => measured(found, out, true, depth)?,
        "space" => out.push(piece(if machine == "pu" { "~" } else { "\\mkern3mu " })),
        "cdot" => out.push(piece("\\mkern1mu{\\cdot}\\mkern1mu ")),
        "^(-1)" => b.rm += &format!("^{{{m}}}"),
        _ => return Err(bad("chemistry")),
    }
    Ok(())
}
