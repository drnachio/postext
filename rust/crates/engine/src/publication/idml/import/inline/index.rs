use super::super::super::design::Topic;
use super::super::{Context, Severity::*, escape::attribute};

impl Context<'_> {
    pub fn index_term(&mut self, topic: &Topic) -> String {
        let mut keys = Vec::new();
        for level in topic.path.iter().chain([&topic.name]) {
            let (value, changed) = attribute(level);
            if changed || value.contains('!') {
                self.rep.add("indexTermRewritten",Warning,"An index term holding a quote, a brace or an exclamation mark is written with a look-alike character",Some(level));
            }
            keys.push(value.replace('!', "！"));
        }
        keys.join("!")
    }
    pub(super) fn index_mark(&mut self, key: &str, reference_type: Option<&str>) -> Option<String> {
        let Some(topic) = self.doc.design.topics.get(key) else {
            self.rep.add(
                "indexTopicMissing",
                Loss,
                "An index mark names a topic the document does not hold; the mark is left out",
                Some(key),
            );
            return None;
        };
        self.counts.index_marks += 1;
        let mut attrs = vec![format!(r#"term="{}""#, self.index_term(topic))];
        if !topic.sort_order.is_empty() && topic.sort_order != topic.name {
            attrs.push(format!(r#"sort="{}""#, attribute(&topic.sort_order).0))
        }
        if self.seen_topics.insert(&topic.id) {
            let mut also = topic.cross_references.iter().filter(|r| r.kind.to_ascii_lowercase().contains("also"));
            if let Some(target) = also.next().and_then(|r| self.doc.design.topics.get(&r.topic)) {
                attrs.push(format!(r#"seealso="{}""#, self.index_term(target)));
            }
            let extra = also.count();
            if extra > 0 {
                self.rep.count(
                    "indexSeeAlsoMany",
                    Warning,
                    "A topic with several \"see also\" references keeps the first",
                    Some(&topic.name),
                    extra,
                )
            }
        }
        match reference_type{
            Some("SuppressPageNumbers")=>self.rep.add("indexSuppressedPage",Warning,"An index entry set to print no page number prints its page",Some(&topic.name)),
            Some("CurrentPage")|None=>{},
            Some(k)=>self.rep.add("indexRange",Warning,"An index entry over a range of pages (to the next style change, for N pages…) prints the page of its mark",Some(&format!("{}: {k}",topic.name))),
        }
        Some(format!(":index{{{}}}", attrs.join(" ")))
    }
}
