use super::super::{
    CancellationToken, Result, Warning, checkpoint,
    design::{self, Destination},
    xml::Node,
};
use super::{
    Element, Inline, Item, ItemKind, Paragraph, Special, Table,
    range::{Flow, Scope},
};
use std::{collections::HashSet, sync::Arc};

pub(super) struct Context<'a> {
    pub cancel: &'a CancellationToken,
    pub part: &'a str,
    pub story: &'a str,
    pub warnings: &'a mut Vec<Warning>,
    pub destinations: &'a mut Vec<Destination>,
    pub unknown: HashSet<String>,
}
impl Context<'_> {
    fn instruction(&mut self, code: String) -> Inline {
        use Special::*;
        let character = match code.as_str() {
            "3" => EndNestedStyle,
            "4" => FootnoteNumber,
            "7" => IndentHere,
            "8" => RightIndentTab,
            "18" => PageNumber,
            "19" => SectionMarker,
            _ => Unknown,
        };
        if character == Unknown && self.unknown.insert(code.clone()) {
            let short = code.chars().take(20).collect::<String>();
            self.warnings.push(Warning {
                code: "unknownSpecialCharacter".into(),
                message: format!("Special character <?ACE {short}?> is not one the reader knows"),
                part: Some(self.part.into()),
            })
        }
        Inline::Special { character, code: (character == Unknown).then_some(code) }
    }
    fn anchor(&mut self, el: &Element) -> Inline {
        let mut d = design::destination(el).expect("matched a destination element");
        d.story = Some(self.story.into());
        let inline = Inline::Destination { id: d.id.clone(), name: d.name.clone(), destination_type: d.kind };
        self.destinations.push(d);
        inline
    }
}
enum Nested {
    Note,
    Footnote,
    Endnote(Option<String>),
    Cell,
}
enum Exit {
    Continue,
    Child(Nested, Flow),
    Table(Box<Table>),
}
struct Frame {
    children: std::vec::IntoIter<Node>,
    scope: Scope,
    exit: Exit,
}
impl Frame {
    fn new(el: Element, scope: Scope, exit: Exit) -> Self {
        Self { children: el.children.into_iter(), scope, exit }
    }
    fn nested(el: Element, kind: Nested, flow: &mut Flow) -> Self {
        Self::new(el, Scope::default(), Exit::Child(kind, std::mem::take(flow)))
    }
}
// Each input frame holds the currently applicable style ranges. A nested
// note or table cell gets a fresh paragraph builder and restores the
// outer builder when closed. No document recursion on the native stack.
pub(super) fn paragraphs(root: Element, ctx: &mut Context<'_>) -> Result<Vec<Paragraph>> {
    let mut frames = vec![Frame::new(root, Scope::default(), Exit::Continue)];
    let mut flow = Flow::default();
    let mut serial = 0usize;
    while let Some(frame) = frames.last_mut() {
        serial += 1;
        if serial.is_multiple_of(256) {
            checkpoint(ctx.cancel)?
        }
        let Some(node) = frame.children.next() else {
            let end = frames.pop().unwrap();
            let Some(parent) = frames.last_mut() else { break };
            let inline = match end.exit {
                Exit::Continue => continue,
                Exit::Table(table) => Inline::Table { table },
                Exit::Child(kind, outer) => {
                    let paragraphs = std::mem::replace(&mut flow, outer).paragraphs;
                    match kind {
                        Nested::Cell => {
                            let Exit::Table(table) = &mut parent.exit else { unreachable!("cell outside table") };
                            table.cells.last_mut().unwrap().paragraphs = paragraphs;
                            continue;
                        }
                        Nested::Note => Inline::Note { paragraphs },
                        Nested::Footnote => Inline::Footnote { paragraphs },
                        Nested::Endnote(id) => Inline::Endnote { id, paragraphs: Arc::from(paragraphs) },
                    }
                }
            };
            flow.push(&parent.scope, inline);
            continue;
        };
        let Node::Element(el) = node else { continue };
        let mut el = *el;
        if let Exit::Table(table) = &mut frame.exit {
            if let Some(cell) = table.add(el) {
                frames.push(Frame::nested(cell, Nested::Cell, &mut flow))
            }
            continue;
        }
        let scope = &frame.scope;
        match el.local() {
            "Properties"
            | "StoryPreference"
            | "InCopyExportOption"
            | "MetadataPacketPreference"
            | "XMLAttribute"
            | "XMLComment"
            | "XMLInstruction"
            | "GridDataInformation" => {}
            "Content" => {
                for child in el.children {
                    match child {
                        Node::Text(s) => flow.text(scope, s),
                        Node::Instruction(pi) if pi.pi == "ACE" => flow.push(scope, ctx.instruction(pi.data)),
                        _ => {}
                    }
                }
            }
            "Br" => flow.end(scope),
            "Note" | "Footnote" | "Endnote" => {
                let kind = match el.local() {
                    "Footnote" => Nested::Footnote,
                    "Endnote" => Nested::Endnote(el.nonempty("Self").map(String::from)),
                    _ => Nested::Note,
                };
                frames.push(Frame::nested(el, kind, &mut flow))
            }
            "Table" => {
                let table = Table::begin(&mut el);
                frames.push(Frame::new(el, Scope::default(), Exit::Table(Box::new(table))))
            }
            "TextVariableInstance" => flow.push(
                scope,
                Inline::Variable { variable: el.string("AssociatedTextVariable"), result: el.string("ResultText") },
            ),
            "PageReference" => flow.push(
                scope,
                Inline::IndexMark {
                    topic: el.string("ReferencedTopic"),
                    reference_type: el.nonempty("PageReferenceType").map(String::from),
                },
            ),
            "ParagraphDestination" | "HyperlinkTextDestination" => flow.push(scope, ctx.anchor(&el)),
            name => {
                if let Some(kind) = ItemKind::parse(name) {
                    flow.push(scope, Inline::Item { item: Box::new(Item::read(el, kind, 0)) })
                } else if !el.children.is_empty() {
                    let inner = scope.enter(&mut el, serial);
                    frames.push(Frame::new(el, inner, Exit::Continue));
                }
            }
        }
    }
    Ok(flow.paragraphs)
}
