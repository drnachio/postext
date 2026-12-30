//! Adapter for the published layoutDigest.ts and scripts/vdtHash.ts
//! interchange format. Hash the existing geometry. Never remeasure text.
use crate::{Result, selection};
use postext::engine::{
    BlockKind, Location, Snapshot,
    vdt::{LineRole, Role},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufWriter, Write};

fn r2(value: f64) -> f64 {
    let v = (value * 100. + 0.5).floor() / 100.;
    if v == 0. { 0. } else { v }
}
fn digest(state: Sha256) -> String {
    let high = u64::from_be_bytes(state.finalize()[..8].try_into().unwrap());
    format!("{high:016x}")
}

pub fn layout(view: &Snapshot) -> Result<Value> {
    let mut dump = std::env::var_os("POSTEXT_LAYOUT_DUMP")
        .filter(|p| !p.is_empty())
        .map(std::fs::File::create)
        .transpose()?
        .map(BufWriter::new);
    let mut places = Sha256::new();
    let mut lines = Sha256::new();
    let mut add = |s: &str| -> Result<()> {
        places.update(s.as_bytes());
        if let Some(writer) = dump.as_mut() {
            writer.write_all(s.as_bytes())?;
        }
        Ok(())
    };
    let pages = selection::pages(view);
    let mut page_digests = Vec::with_capacity(pages.len());
    let mut first = 0;
    for z in 0..view.document().chapter_count() {
        let n = pages[first..].iter().take_while(|p| p.chapter == z + 1).count();
        add(&format!("doc {n}\n"))?;
        lines.update(format!("doc {z} {n}\n").as_bytes());
        let mut ordinal = 0;
        let mut continuation = 0;
        // A figure placed in a float band is absent from doc.blocks but
        // reserves its id at the source, not where the float was painted.
        // A table that crosses pages still has only one source block.
        let floats = pages[first..first + n]
            .iter()
            .flat_map(|p| view.page(p.position - 1).unwrap().fragments.iter())
            .filter(|f| f.floating && f.parent.is_none() && f.object.is_some())
            .filter(|f| view.block(f.block).is_some_and(|b| matches!(b.kind, BlockKind::Resource(_))))
            .map(|f| f.block.index)
            .collect::<std::collections::BTreeSet<_>>();
        let mut floats = floats.into_iter().peekable();
        for (page_index, reference) in pages[first..first + n].iter().enumerate() {
            let page = view.page(reference.position - 1).unwrap();
            let axes = page.flow_axes(&view.styles().page);
            let mut text = Sha256::new();
            let mut physical = Sha256::new();
            // The 1.x interchange stream lists inline resources as one
            // empty line, notes under their definition ids, and markers
            // separately from the line list. Floats live outside doc.blocks.
            let mut frames = std::collections::BTreeMap::<usize, (String, usize)>::new();
            for (index, f) in page.fragments.iter().enumerate() {
                if f.floating && !matches!(f.role, Role::Note(_)) {
                    continue;
                }
                let id = if let Some((parent, child)) = f.parent.and_then(|p| frames.get_mut(&p)) {
                    let id = format!("{parent}-c{child}");
                    *child += 1;
                    id
                } else if let Role::Note(note) = &f.role
                    && f.floating
                {
                    format!("fn-{note}")
                } else if f.first_line == 0 || f.callout.is_some() {
                    while floats.next_if(|i| *i < f.block.index).is_some() {
                        ordinal += 1;
                    }
                    continuation = 0;
                    ordinal += 1;
                    format!("block-{}", ordinal - 1)
                } else {
                    continuation += 1;
                    format!("block-{}-cont-{continuation}", ordinal - 1)
                };
                if f.callout.is_some() {
                    frames.insert(index, (id.clone(), 0));
                }
                let block = view.exchange_block(Location { page: reference.position - 1, fragment: index }).unwrap();
                let (kind, b, column) = (block.kind, block.bounds, block.column);
                let entry = format!("{column} {},{},{},{}\n", r2(b.x), r2(b.y), r2(b.width), r2(b.height));
                let id = if block.spanning {
                    add(&format!("{id} callout {page_index}/{entry}"))?;
                    physical.update(format!("callout {entry}").as_bytes());
                    format!("{id}-c0")
                } else {
                    id
                };
                add(&format!("{id} {kind} {page_index}/{entry}"))?;
                physical.update(format!("{kind} {entry}").as_bytes());
                if kind == "resource" {
                    lines.update(format!("{page_index} 0 \n").as_bytes());
                    text.update(b"|0\n");
                    let entry = format!(" |{},{},{}|{}|0\n", r2(b.x), r2(b.y), r2(b.width), r2(b.y));
                    add(&entry)?;
                    physical.update(entry.as_bytes());
                    continue;
                }
                for line in block.lines.iter().filter(|l| matches!(l.role, LineRole::Body | LineRole::Generated)) {
                    let value = view.exchange_line_text(f, line);
                    let hyphen = u8::from(line.line.hyphenated);
                    lines.update(format!("{page_index} {hyphen} {value}\n").as_bytes());
                    text.update(format!("{value}|{hyphen}\n").as_bytes());
                    let b = line.exchange_bounds(axes);
                    let baseline = b.y + line.exchange_baseline(view.fonts());
                    let entry = format!(" {value}|{},{},{}|{}|{hyphen}\n", r2(b.x), r2(b.y), r2(b.width), r2(baseline));
                    add(&entry)?;
                    physical.update(entry.as_bytes());
                }
            }
            let mut item = json!({"position":reference.position,"chapter":reference.chapter,"label":reference.label,
                "text":digest(text),"places":digest(physical)});
            if let Some(id) = page.stable_id() {
                item["id"] = id.into();
            }
            page_digests.push(item);
        }
        first += n;
    }
    if let Some(writer) = &mut dump {
        writer.flush()?;
    }
    Ok(
        json!({"pages":pages.len(),"measure":"harfbuzz","lines":digest(lines),"places":digest(places),"pageDigests":page_digests}),
    )
}
