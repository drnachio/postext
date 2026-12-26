//! Font commands. A face reaches every letter and digit of its argument.
//! An inner font command and a symbol with a name of its own keep theirs.
use super::Node;

pub(super) fn styled(nodes: Vec<Node>, variant: &'static str) -> Vec<Node> {
    let mut merged: Vec<Node> = Vec::new();
    for mut node in nodes {
        let last = merged.last_mut().filter(|n| joins(n));
        if joins(&node)
            && let Some(last) = last
        {
            last.text.push_str(&node.text);
            continue;
        }
        if matches!(node.name, "msup" | "msub" | "msubsup")
            && node.children.first().is_some_and(joins)
            && last.is_some()
            && let Some(mut first) = merged.pop()
        {
            first.text.push_str(&node.children[0].text);
            node.children[0] = first;
        }
        merged.push(node);
    }
    for node in &mut merged {
        face(node, variant)
    }
    merged
}
/// Letters without a face yet. Side by side they are one identifier.
fn joins(n: &Node) -> bool {
    n.name == "mi" && !n.settled && !n.operator && n.text.starts_with(|c: char| c.is_ascii_alphabetic())
}
fn face(node: &mut Node, variant: &'static str) {
    if node.settled {
        return;
    }
    if matches!(node.name, "mrow" | "mstyle" | "msqrt" | "mtd" | "mpadded" | "mphantom" | "menclose") {
        node.children = styled(std::mem::take(&mut node.children), variant)
    } else {
        for n in &mut node.children {
            face(n, variant)
        }
    }
    let long = node.text.chars().count() > 1;
    let takes = match node.name {
        "mi" => !(variant == "normal" && long),
        "mn" => variant != "normal",
        _ => false,
    };
    if takes && !node.operator {
        node.attrs = vec![("mathvariant", variant.to_owned())]
    }
    node.settled = true;
}
