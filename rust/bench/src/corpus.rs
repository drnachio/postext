//! A corpus recorded by `bench-layout.ts --kp-dump`: one Knuth–Plass call
//! per JSON line, with the breaks the recording host chose.

use postext_linebreak::{ItemKind, Items, LoosenessMode, Options, Rules};
use serde::Deserialize;
use std::fs::File;
use std::io::{BufRead, BufReader};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawOptions {
    widths: Vec<f64>,
    line_width_uniform_from: Option<u32>,
    #[serde(default)]
    normal_space_width: f64,
    #[serde(default)]
    max_stretch_ratio: f64,
    consecutive_hyphen_demerit: Option<f64>,
    fitness_class_demerit: Option<f64>,
    runt_penalty: Option<f64>,
    runt_min_width: Option<f64>,
    runt_graded: Option<bool>,
    avoid_hyphen_at_lines: Option<Vec<u32>>,
    fixed_breaks: Option<Vec<u32>>,
    looseness: Option<i32>,
    tracking_per_char: Option<f64>,
    ragged_stretch: Option<f64>,
    hyphenation_zone: Option<f64>,
    stacks: Option<Cost>,
    ladders: Option<Cost>,
    last_word_demerits: Option<f64>,
    extra_hyphen_penalty: Option<f64>,
}

#[derive(Deserialize)]
struct Cost {
    demerits: f64,
}

#[derive(Deserialize)]
struct RawCall {
    /// `[kind, width, stretch, shrink, penalty, flags, chars, postWidth, postChars, postShift]`
    items: Vec<[f64; 10]>,
    options: RawOptions,
    breaks: Vec<u32>,
    edges: Option<Vec<u32>>,
    hyphens: Option<(u32, f64, f64, f64)>,
}

/// One recorded call.
pub struct Call {
    pub items: Items,
    pub options: Options,
    /// What the recording host returned.
    pub breaks: Vec<u32>,
}

pub fn load(path: &str) -> Result<Vec<Call>, String> {
    let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut calls = Vec::new();
    for (i, line) in BufReader::new(file).lines().enumerate() {
        let n = i + 1;
        let line = line.map_err(|e| format!("{path}:{n}: {e}"))?;
        if line.trim().is_empty() {
            continue;
        }
        let raw = serde_json::from_str(&line).map_err(|e| format!("{path}:{n}: {e}"))?;
        calls.push(convert(raw).map_err(|e| format!("{path}:{n}: {e}"))?);
    }
    Ok(calls)
}

fn rules(raw: &RawCall) -> Result<Rules, &'static str> {
    let o = &raw.options;
    let active = o.ladders.as_ref().is_some_and(|x| x.demerits > 0.)
        || o.last_word_demerits.unwrap_or_default() > 0.
        || o.extra_hyphen_penalty.unwrap_or_default() > 0.;
    if active != raw.hyphens.is_some() {
        return Err("Missing or unexpected hyphen rules, record this corpus again");
    }
    let (ladder_run, ladder_demerits, last_word_demerits, extra_hyphen_penalty) = raw.hyphens.unwrap_or_default();
    let mut rules =
        Rules { ladder_run, ladder_demerits, last_word_demerits, extra_hyphen_penalty, ..Default::default() };
    if let Some(cost) = o.stacks.as_ref().filter(|x| x.demerits > 0.) {
        let n = raw.items.len() + 1;
        let packed = raw.edges.as_ref().ok_or("Missing edges for stacks, record this corpus again")?;
        if packed.len() != 9 * n {
            return Err("Incorrect stack edge count");
        }
        rules.stack_demerits = Some(cost.demerits);
        // Same rows as the WASM adapter, including the first start
        // and the item offset at the end of the paragraph.
        let mut rows = packed.chunks_exact(n);
        for dst in [
            &mut rules.end_word,
            &mut rules.end_chars,
            &mut rules.end_word_reach,
            &mut rules.end_chars_reach,
            &mut rules.start_word,
            &mut rules.start_chars,
            &mut rules.start_word_reach,
            &mut rules.start_chars_reach,
            &mut rules.offset,
        ] {
            dst.extend_from_slice(rows.next().unwrap());
        }
        if !rules.offset.is_sorted() {
            return Err("Stack offsets are out of order");
        }
    } else if raw.edges.is_some() {
        return Err("Unexpected edges with stacks disabled");
    }
    Ok(rules)
}

fn convert(raw: RawCall) -> Result<Call, &'static str> {
    if raw.options.widths.is_empty() {
        return Err("A measure is required");
    }
    let rules = rules(&raw)?;
    let mut items = Items::default();
    for r in &raw.items {
        let (kind, mask) = match r[0] {
            0. => (ItemKind::Box, 4),
            1. => (ItemKind::Glue, 8),
            2. => (ItemKind::Penalty, 3),
            _ => return Err("Invalid line item kind"),
        };
        items.push(kind, r[1], r[2], r[3], r[4], (r[5] as u8) & mask, r[6], r[7] + r[9], r[8]);
    }
    let o = raw.options;
    let options = Options {
        widths: o.widths,
        uniform_from: o.line_width_uniform_from,
        normal_space_width: o.normal_space_width,
        max_stretch_ratio: o.max_stretch_ratio,
        consecutive_hyphen_demerit: o
            .consecutive_hyphen_demerit
            .unwrap_or(Options::default().consecutive_hyphen_demerit),
        fitness_class_demerit: o.fitness_class_demerit.unwrap_or(Options::default().fitness_class_demerit),
        runt_penalty: o.runt_penalty.unwrap_or(0.0),
        runt_min_width: o.runt_min_width.unwrap_or(0.0),
        runt_graded: o.runt_graded.unwrap_or(false),
        avoid_hyphen_at_lines: o.avoid_hyphen_at_lines.unwrap_or_default(),
        fixed_breaks: o.fixed_breaks.unwrap_or_default(),
        looseness: o.looseness.unwrap_or(0),
        looseness_mode: LoosenessMode::Single,
        tracking_per_char: o.tracking_per_char.unwrap_or(0.0),
        ragged_stretch: o.ragged_stretch.unwrap_or(0.0),
        hyphenation_zone: o.hyphenation_zone,
        rules,
    };
    Ok(Call { items, options, breaks: raw.breaks })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn replay_keeps_glue_cost_without_inventing_word_spaces_or_hyphens() {
        let row: RawCall = serde_json::from_value(json!({
            "items":[[0,10,0,0,0,12,2,0,0,0], [1,4,2,1,25000,8,0,0,0,0], [2,3,0,0,30,43,1,2,1,-0.5]],
            "options":{"widths":[36]}, "breaks":[2]
        }))
        .unwrap();
        let data = convert(row).unwrap();
        assert_eq!(data.items.flags, [4, 8, 3]);
        assert_eq!(data.items.penalty, [0., 25000., 30.]);
        assert_eq!(data.items.post_width[2], 1.5);
    }

    #[test]
    fn an_active_rule_cannot_silently_disappear_from_an_old_record() {
        for rule in [
            json!({"stacks":{"demerits":100}}),
            json!({"lastWordDemerits":4000}),
            json!({"ladders":{"demerits":10}}),
            json!({"extraHyphenPenalty":50}),
        ] {
            let mut options = rule;
            options["widths"] = json!([20]);
            let call = json!({"items":[],"options":options,"breaks":[]});
            assert!(convert(serde_json::from_value(call).unwrap()).is_err());
        }
    }

    #[test]
    fn edge_rows_include_the_first_start_and_the_end_offset() {
        let mut row = json!({
            "items":[[0,12,0,0,0,8,3,0,0,0]],"options":{"widths":[20],"stacks":{"demerits":25}},
            "breaks":[], "edges":[2,0,3,0,3,0,2,0,2,0,4,0,3,0,2,0,0,3]
        });
        let rules = convert(serde_json::from_value(row.clone()).unwrap()).unwrap().options.rules;
        assert_eq!(rules.stack_demerits, Some(25.));
        assert_eq!(rules.start_chars, [4, 0]);
        assert_eq!(rules.offset, [0, 3]);
        row["edges"].as_array_mut().unwrap().pop();
        assert!(convert(serde_json::from_value(row).unwrap()).is_err());
    }
}
