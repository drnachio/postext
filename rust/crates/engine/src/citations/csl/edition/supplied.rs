//! Explicit output of an application-provided processor. Only plain runs
//! with a small set of typographic properties cross the book boundary.
//! Placement, notes, anchors and chapter selection are still native.
use super::{
    BTreeMap, CancellationToken, Context, Entry, Error, Formatted, Output, Result, Rich, Value, Vertical, list,
};
use crate::citations::csl::{Bibliography, Formatting, Run};

fn rich(v: &Value) -> Rich {
    Rich(
        list(v)
            .iter()
            .filter_map(|s| {
                Some(Run {
                    text: s["text"].as_str()?.to_owned(),
                    href: s["links"][0]["href"].as_str().map(str::to_owned),
                    format: Formatting {
                        italic: s["italic"] == true,
                        bold: s["bold"] == true,
                        small_caps: s["smallCaps"] == true,
                        underline: s["underline"] == true,
                        vertical: match s["script"].as_str() {
                            Some("sup") => Vertical::Superscript,
                            Some("sub") => Vertical::Subscript,
                            _ => Vertical::Baseline,
                        },
                    },
                })
            })
            .collect(),
    )
}

fn entries(v: &Value) -> Vec<Entry> {
    list(v)
        .iter()
        .filter_map(|e| {
            Some(Entry {
                id: e["id"].as_str()?.to_owned(),
                label: rich(&e["label"]),
                body: rich(&e["body"]),
                block: false,
            })
        })
        .collect()
}

impl Formatted {
    pub(super) fn supplied(
        v: &Value,
        ctx: &Context,
        config: &Value,
        language: &str,
        cancel: &CancellationToken,
    ) -> Result<Self> {
        let spans = list(&v["citations"]);
        if spans.len() != ctx.clusters().len() {
            return Err(Error::Configuration("citation processor returned the wrong number of clusters".into()));
        }
        let mut output = Output::default();
        for row in spans {
            cancel.check()?;
            output.citations.push(rich(row));
        }
        let number = |n: &Value| usize::try_from(n.as_u64()?).ok();
        for pair in list(&v["numbers"]) {
            if let (Some(key), Some(n)) = (pair[0].as_str(), number(&pair[1])) {
                output.numbers.insert(key.to_owned(), n);
            }
        }
        output.bibliography = Bibliography {
            entries: entries(&v["entries"]),
            label_column: v["labelColumn"] == true,
            hanging_indent: v["hangingIndent"] == true,
            entry_spacing: 0,
        };
        let mut sections = BTreeMap::new();
        for pair in list(&v["sections"]) {
            cancel.check()?;
            if let Some(i) = number(&pair[0]) {
                sections.insert(i, entries(&pair[1]));
            }
        }
        let who = list(&v["narrative"])
            .iter()
            .enumerate()
            .filter_map(|(i, name)| Some((i, name.as_str()?.to_owned())))
            .collect();
        Ok(Self::finish(
            output,
            v["numbered"] == true,
            v["note"] == true,
            who,
            sections,
            &config["bibliography"],
            language,
        ))
    }
}
