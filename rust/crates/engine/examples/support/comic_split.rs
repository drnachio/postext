//! Common split projection for standalone edits and chapter comparisons.
use postext_engine::{
    Offset,
    comics::{Axis, Size, Split, SplitItem, SplitList},
};
use serde_json::{Value, json};
use std::ops::Range;
type Project<'a> = &'a dyn Fn(&Range<Offset>) -> Range<usize>;

pub fn axis(v: Axis) -> &'static str {
    match v {
        Axis::Rows => "rows",
        Axis::Columns => "columns",
    }
}
fn size(item: &SplitItem, project: Project<'_>) -> Value {
    let mut data = json!({"sourceStart":project(&item.token).start,"sourceEnd":project(&item.token).end});
    match item.size {
        Size::Auto { implicit } => {
            data["star"] = true.into();
            if implicit {
                data["implicit"] = true.into();
            }
        }
        Size::Fixed { start, end, percent } => {
            data["star"] = false.into();
            data["start"] = start.into();
            if let Some(value) = end {
                data["end"] = value.into();
            }
            if percent {
                data["percent"] = true.into();
            }
        }
    }
    data
}

fn group(list: &SplitList, project: Project<'_>) -> Value {
    let mut value = json!({"sourceStart":project(&list.source).start,"sourceEnd":project(&list.source).end});
    if let Some(a) = list.axis {
        value["axis"] = axis(a).into();
    }
    value["items"] = list
        .items
        .iter()
        .map(|item| {
            let mut v =
                json!({"sourceStart":project(&item.source).start,"sourceEnd":project(&item.source).end,"size":size(item,project)});
            if let Some(child) = &item.children {
                v["children"] = group(child,project);
            }
            v
        })
        .collect();
    value
}

pub fn parsed(split: &Split, project: Project<'_>) -> Value {
    let mut tokens = vec![];
    split.tree.visit(|path, index, item| tokens.push(json!({"path":path,"index":index,"size":size(item,project)})));
    let issues: Vec<_> = split
        .issues
        .iter()
        .map(|issue| {
            let mut v = json!({"sourceStart":project(&issue.source).start,"sourceEnd":project(&issue.source).end,
            "message":issue.message,"kind":if issue.total.is_some(){"overflow"}else{"syntax"}});
            if let Some(n) = issue.total {
                v["total"] = n.into();
            }
            v
        })
        .collect();
    json!({"tree":group(&split.tree,project),"tokens":tokens,"issues":issues})
}
