//! Host-verified, caller-owned font data. The command harness verifies
//! each file's size and digest, then pipes exactly those bytes. Never
//! open a system font directory from the benchmark or from the engine.
use postext_engine::{Error, FontDescriptor, FontLibrary, Result, Snapshot};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;

const MANIFEST: &[u8] = include_bytes!("../../../../migration/composed/named-faces.json");

pub fn register(mut data: impl Read) -> Result<FontLibrary> {
    let mut fonts = FontLibrary::new();
    let mut read = |len| -> Result<Vec<u8>> {
        let mut bytes = vec![0; len];
        data.read_exact(&mut bytes).map_err(|e| Error::Resource(format!("named font input {e}")))?;
        Ok(bytes)
    };
    if read(MANIFEST.len())? != MANIFEST {
        return Err(Error::Resource("named font manifest differs from the compiled control".into()));
    }
    let spec: Value = serde_json::from_slice(MANIFEST).expect("checked font profile");
    for (i, f) in spec["faces"].as_array().unwrap().iter().enumerate() {
        let bytes = read(f["bytes"].as_u64().unwrap() as usize)?;
        let descriptor = FontDescriptor::new(f["family"].as_str().unwrap())
            .style(u16::try_from(f["weight"].as_u64().unwrap()).unwrap(), f["style"] == "italic");
        let id = fonts.register(descriptor, bytes)?;
        assert_eq!(id.index(), i);
    }
    Ok(fonts)
}

/// Count real selected glyphs outside every timing sample. This inventory
/// is intentionally about placed lines. It includes a separate total for
/// missing glyphs inside inline objects and mathematical fallbacks.
pub fn coverage(doc: &Snapshot) -> Value {
    let mut used = BTreeMap::new();
    let mut missing = Vec::new();
    let mut all_missing = 0;
    for page in doc.pages() {
        for (f, l) in page.lines() {
            all_missing += l.line.missing_glyphs();
            for run in l.line.runs.iter() {
                if run.chip.is_some() || run.equation.is_some() {
                    continue;
                }
                let glyphs = l.line.run_glyphs(run).unwrap();
                let ordinal = run.font.index();
                if !glyphs.is_empty() {
                    let counts = used.entry(ordinal).or_insert([0usize, 0]);
                    counts[0] += 1;
                    counts[1] += glyphs.len();
                }
                for g in glyphs.iter().filter(|g| g.id == 0) {
                    let units = l
                        .text()
                        .encode_utf16()
                        .skip(g.cluster as usize)
                        .take((g.cluster_end - g.cluster) as usize)
                        .collect::<Vec<_>>();
                    missing.push(json!({"page":page.index,"block":f.block.index,"ordinal":ordinal,
                        "source":[g.source_start,g.source_end],"cluster":[g.cluster,g.cluster_end],
                        "text":String::from_utf16_lossy(&units)}));
                }
            }
        }
    }
    let mut diagnostics = BTreeMap::<_, usize>::new();
    for issue in doc.diagnostics() {
        *diagnostics.entry(issue.code).or_default() += 1;
    }
    let selected = used
        .into_iter()
        .map(|(i, [runs, glyphs])| json!({"ordinal":i,"runs":runs,"glyphs":glyphs}))
        .collect::<Vec<_>>();
    json!({"registered":doc.fonts().len(),"selected":selected,"missing":missing,"allMissing":all_missing,"diagnostics":diagnostics})
}
