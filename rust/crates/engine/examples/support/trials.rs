//! Independent, fully materialized control for the Latin-majority
//! paragraph fixtures in this directory. Keep the candidate order and
//! the original quality test independent of the production shortcut.
use postext_engine::{Block, Composer, Measures, Paragraph, ParagraphStyle, Result};

fn profile(paragraph: &Paragraph) -> (f64, usize) {
    let (mut widest, mut ragged) = (0.0_f64, 0);
    for line in paragraph.lines.iter().filter(|l| !l.last) {
        if line.ragged_space_ratio.is_some() {
            ragged += 1;
        } else if let Some(r) = line.space_ratio {
            widest = widest.max(r);
        }
    }
    (widest, ragged)
}

pub fn control(
    composer: &mut Composer,
    block: &Block,
    style: &ParagraphStyle,
    widths: &Measures<'_>,
) -> Result<(Paragraph, usize)> {
    let mut full = style.clone();
    full.tighten = None;
    let natural = composer.compose(block, &full, widths)?;
    if !natural.runt || widths.looseness != 0 || natural.lines.len() < 2 {
        return Ok((natural, 0));
    }
    let Some(limit) = style.tighten else {
        return Ok((natural, 0));
    };
    let (widest, ragged) = profile(&natural);
    let mut measure = widths.clone();
    measure.looseness = -1;
    let mut offset = 0.0;
    let mut attempts = 0;
    loop {
        attempts += 1;
        full.text.tracking = style.text.tracking - offset / 1000. * style.text.size;
        let mut candidate = composer.compose(block, &full, &measure)?;
        if candidate.lines.len() + 1 == natural.lines.len() && !candidate.runt {
            let (w, r) = profile(&candidate);
            if r <= ragged && w <= style.max_space.max(widest) + 1e-9 {
                candidate.tightened = Some(offset);
                return Ok((candidate, attempts));
            }
        }
        if offset >= limit {
            return Ok((natural, attempts));
        }
        offset = (offset + 5.0).min(limit);
    }
}
