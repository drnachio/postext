//! Fast path for the natural search (`Search::run` with `fast == true`).
//!
//! Groups surviving finite active nodes by their break position (at most four
//! fitness classes per position, all sharing the same line totals and uniform
//! measure), skips `f64::INFINITY` loose-line nodes entirely, and evaluates
//! `ratio`, `badness` and base demerits once per active position instead of
//! once per fitness class. If any skipped loose node could ever change a
//! tie-breaking choice on the winning path, or no finite setting reaches the
//! end, returns `false` so the caller runs the full search.

use crate::adjust::{badness, fitness_class, ratio};
use crate::constants::*;
use crate::items::{ItemKind, Items};
use crate::node::{Arena, MAX_RUN, NONE, Node};
use crate::options::Options;
use crate::prefix::Prefix;

/// All surviving finite active nodes at a single break position (1..=4).
#[derive(Clone, Copy)]
pub(crate) struct FastGroup {
    position: i32,
    total_width: f64,
    total_stretch: f64,
    total_shrink: f64,
    count: u8,
    /// Bit `k` is set if node `k`'s predecessor choice depended on intra-group
    /// tie-breaking order after a loose line was skipped.
    tied_mask: u8,
    fitness: [u8; 4],
    run: [u8; 4],
    ids: [u32; 4],
    line: [u32; 4],
    faults: [u32; 4],
    demerits: [f64; 4],
}

impl FastGroup {
    fn start(id: u32) -> Self {
        Self {
            position: -1,
            total_width: 0.0,
            total_stretch: 0.0,
            total_shrink: 0.0,
            count: 1,
            tied_mask: 0,
            fitness: [1, 0, 0, 0],
            run: [0; 4],
            ids: [id, 0, 0, 0],
            line: [0; 4],
            faults: [0; 4],
            demerits: [0.0; 4],
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn run_fast(
    items: &Items,
    o: &Options,
    p: &Prefix,
    arena: &mut Arena,
    active: &mut Vec<u32>,
    groups: &mut Vec<FastGroup>,
    ladder_run: u32,
    last_word: f64,
    extra_hyphen: f64,
    last_word_space: i32,
    loose_floor: f64,
) -> bool {
    let n = items.len();
    let terminal = n - 1;
    let ragged = o.ragged_stretch.max(0.0);
    let first_width = o.line_width(0);
    let rest_width = o.line_width(1);
    let fitness_demerit = o.fitness_class_demerit;
    let consec_demerit = o.consecutive_hyphen_demerit;
    let rules = &o.rules;

    arena.clear();
    active.clear();
    groups.clear();
    let start_id = arena.push(Node::start());
    groups.push(FastGroup::start(start_id));

    let mut skipped_loose = false;
    let mut saw_run_tie = false;

    for i in 0..n {
        let kind = items.kind[i];
        let legal = match kind {
            ItemKind::Glue => i > 0 && items.kind[i - 1] == ItemKind::Box,
            ItemKind::Penalty => items.penalty[i] < KP_INFINITY,
            ItemKind::Box => false,
        };
        if !legal {
            continue;
        }
        let is_penalty = kind == ItemKind::Penalty;
        let break_width = if is_penalty { items.width[i] } else { 0.0 };
        let is_flagged = items.is_flagged_penalty(i);
        let space_cost = if is_penalty { 0.0 } else { items.penalty[i] };
        let pen = if !is_penalty {
            0.0
        } else if is_flagged {
            items.penalty[i] + extra_hyphen
        } else {
            items.penalty[i]
        };

        let p_w = p.width[i];
        let p_st = p.stretch[i];
        let p_sh = p.shrink[i];
        let check_runt = o.runt_penalty > 0.0 && i == terminal;
        let check_last_word = last_word > 0.0 && i == terminal;
        let base_faults = u32::from(space_cost > 0.0);

        let mut cand_demerits = [f64::INFINITY; 4];
        let mut cand_prev = [NONE; 4];
        let mut cand_prev_pos = [-2i32; 4];
        let mut cand_line = [0u32; 4];
        let mut cand_run = [0u8; 4];
        let mut cand_faults = [0u32; 4];
        let mut cand_tied = [false; 4];
        let mut cand_run_tie = [false; 4];
        let mut cand_order = [0u8; 4];
        let mut cand_count = 0usize;

        let mut keep = 0usize;
        let glen = groups.len();
        for gi in 0..glen {
            let g_pos = groups[gi].position;
            let content = p_w - groups[gi].total_width + break_width;
            let available = if g_pos < 0 { first_width } else { rest_width };
            let slack = available - content;
            let line_stretch = p_st - groups[gi].total_stretch + ragged;
            let line_shrink = p_sh - groups[gi].total_shrink;
            let r = ratio(slack, line_stretch, line_shrink);

            // Overfull past its shrink: this position can reach no later break.
            if r < -1.0 {
                continue;
            }
            if keep != gi {
                groups[keep] = groups[gi];
            }
            let g_idx = keep;
            keep += 1;
            if r > 1.0 {
                skipped_loose = true;
                // Past the paragraph's first line every measure is the same:
                // every later position is as loose or looser.
                if g_pos >= 0 {
                    let rest = glen - (gi + 1);
                    if keep != gi + 1 && rest > 0 {
                        groups.copy_within(gi + 1..glen, keep);
                    }
                    keep += rest;
                    break;
                }
                continue;
            }

            let is_runt = check_runt && content > 0.0 && content < o.runt_min_width;
            let runt_cost = if !is_runt {
                0.0
            } else if o.runt_graded {
                o.runt_penalty * (1.0 - content / o.runt_min_width)
            } else {
                o.runt_penalty
            };
            let eff = badness(r) + runt_cost;
            let base_d = if pen >= 0.0 {
                (1.0 + eff + pen) * (1.0 + eff + pen)
            } else if pen > -KP_INFINITY {
                (1.0 + eff) * (1.0 + eff) - pen * pen
            } else {
                (1.0 + eff) * (1.0 + eff)
            };
            let fc = fitness_class(r);
            let fci = fc as usize;
            let fc_i32 = i32::from(fc);
            let last_word_here = check_last_word && last_word_space < g_pos;
            let g = &groups[g_idx];
            let cnt = g.count as usize;

            if !is_flagged && !last_word_here {
                let base_d_sc = base_d + space_cost;
                for k in 0..cnt {
                    let mut d = base_d_sc;
                    if (fc_i32 - i32::from(g.fitness[k])).abs() > 1 {
                        d += fitness_demerit;
                    }
                    let total_demerits = g.demerits[k] + d;
                    if total_demerits >= loose_floor {
                        return false;
                    }
                    let prev_best = cand_demerits[fci];
                    if prev_best == f64::INFINITY {
                        cand_order[cand_count] = fc;
                        cand_count += 1;
                        cand_demerits[fci] = total_demerits;
                        cand_prev[fci] = g.ids[k];
                        cand_prev_pos[fci] = g_pos;
                        cand_line[fci] = g.line[k] + 1;
                        cand_run[fci] = 0;
                        cand_faults[fci] = g.faults[k] + base_faults;
                        cand_tied[fci] = (g.tied_mask & (1 << k)) != 0;
                        cand_run_tie[fci] = false;
                    } else if total_demerits < prev_best {
                        cand_demerits[fci] = total_demerits;
                        cand_prev[fci] = g.ids[k];
                        cand_prev_pos[fci] = g_pos;
                        cand_line[fci] = g.line[k] + 1;
                        cand_run[fci] = 0;
                        cand_faults[fci] = g.faults[k] + base_faults;
                        cand_tied[fci] = (g.tied_mask & (1 << k)) != 0;
                        cand_run_tie[fci] = false;
                    } else if total_demerits == prev_best && cand_prev_pos[fci] == g_pos {
                        cand_tied[fci] = true;
                        if cand_faults[fci] != g.faults[k] + base_faults {
                            cand_run_tie[fci] = true;
                        }
                    }
                }
            } else {
                for k in 0..cnt {
                    let a_run = u32::from(g.run[k]);
                    let run = if is_flagged { (a_run + 1).min(MAX_RUN) } else { 0 };
                    let mut d = base_d;
                    if run > 1 {
                        d += consec_demerit;
                    }
                    d += space_cost;
                    let mut faults = base_faults;
                    if ladder_run > 0 && run > ladder_run {
                        d += rules.ladder_demerits;
                        faults += 1;
                    }
                    if last_word_here && a_run > 0 {
                        d += last_word;
                        faults += 1;
                    }
                    if (fc_i32 - i32::from(g.fitness[k])).abs() > 1 {
                        d += fitness_demerit;
                    }
                    let total_demerits = g.demerits[k] + d;
                    if total_demerits >= loose_floor {
                        return false;
                    }
                    let prev_best = cand_demerits[fci];
                    if prev_best == f64::INFINITY {
                        cand_order[cand_count] = fc;
                        cand_count += 1;
                        cand_demerits[fci] = total_demerits;
                        cand_prev[fci] = g.ids[k];
                        cand_prev_pos[fci] = g_pos;
                        cand_line[fci] = g.line[k] + 1;
                        cand_run[fci] = run as u8;
                        cand_faults[fci] = g.faults[k] + faults;
                        cand_tied[fci] = (g.tied_mask & (1 << k)) != 0;
                        cand_run_tie[fci] = false;
                    } else if total_demerits < prev_best {
                        cand_demerits[fci] = total_demerits;
                        cand_prev[fci] = g.ids[k];
                        cand_prev_pos[fci] = g_pos;
                        cand_line[fci] = g.line[k] + 1;
                        cand_run[fci] = run as u8;
                        cand_faults[fci] = g.faults[k] + faults;
                        cand_tied[fci] = (g.tied_mask & (1 << k)) != 0;
                        cand_run_tie[fci] = false;
                    } else if total_demerits == prev_best && cand_prev_pos[fci] == g_pos {
                        cand_tied[fci] = true;
                        if cand_run[fci] != run as u8 || cand_faults[fci] != g.faults[k] + faults {
                            cand_run_tie[fci] = true;
                        }
                    }
                }
            }
        }
        groups.truncate(keep);

        if cand_count > 0 {
            let tw = p.width[i + 1];
            let tst = p.stretch[i + 1];
            let tsh = p.shrink[i + 1];
            let mut next = FastGroup {
                position: i as i32,
                total_width: tw,
                total_stretch: tst,
                total_shrink: tsh,
                count: cand_count as u8,
                tied_mask: 0,
                fitness: [0; 4],
                run: [0; 4],
                ids: [0; 4],
                line: [0; 4],
                faults: [0; 4],
                demerits: [0.0; 4],
            };
            for (c, &fc) in cand_order.iter().enumerate().take(cand_count) {
                let fci = fc as usize;
                if cand_run_tie[fci] {
                    saw_run_tie = true;
                }
                if cand_tied[fci] {
                    next.tied_mask |= 1 << c;
                }
                let node = Node {
                    position: i as i32,
                    line: cand_line[fci],
                    fitness: fc,
                    total_width: tw,
                    total_stretch: tst,
                    total_shrink: tsh,
                    total_demerits: cand_demerits[fci],
                    faults: cand_faults[fci],
                    run: u32::from(cand_run[fci]),
                    previous: cand_prev[fci],
                    ..Node::default()
                };
                let id = arena.push(node);
                next.fitness[c] = fc;
                next.run[c] = cand_run[fci];
                next.ids[c] = id;
                next.line[c] = cand_line[fci];
                next.faults[c] = cand_faults[fci];
                next.demerits[c] = cand_demerits[fci];
            }
            groups.push(next);
        }

        // A forced break: no line may run past it.
        if is_penalty && pen <= -KP_INFINITY {
            groups.retain(|g| g.position == i as i32);
        }
        if groups.is_empty() {
            return false;
        }
    }

    // Must have at least one finite setting reaching the terminal break, and
    // no order-sensitive tie on the winning path when loose nodes were skipped.
    let mut best_terminal = f64::INFINITY;
    let mut terminal_min_count = 0u32;
    let mut best_tied = false;
    for g in groups.iter() {
        let cnt = g.count as usize;
        for k in 0..cnt {
            active.push(g.ids[k]);
        }
        if g.position == terminal as i32 {
            for k in 0..cnt {
                let d = g.demerits[k];
                if d < best_terminal {
                    best_terminal = d;
                    terminal_min_count = 1;
                    best_tied = (g.tied_mask & (1 << k)) != 0;
                } else if d == best_terminal {
                    terminal_min_count += 1;
                }
            }
        }
    }
    if best_terminal == f64::INFINITY || (skipped_loose && (saw_run_tie || best_tied || terminal_min_count > 1)) {
        return false;
    }
    true
}
