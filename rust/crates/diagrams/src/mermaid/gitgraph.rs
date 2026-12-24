//! Git graphs. Commits without an id get one of their own, which is not
//! printed.
use super::common::{SourceLine, unquote};
use crate::{
    model::{Commit, CommitForm, Direction, GitGraph, Lane, Model, Parsed, Skipped},
    pattern::re,
    text::number,
};
use std::collections::HashMap;

/// The `key: "value"` options after a command.
struct Options<'t>(Vec<(&'t str, &'t str)>);

impl<'t> Options<'t> {
    fn read(text: &'t str) -> Self {
        let all = re!(r#"([\w-]+)\s*:\s*("[^"]*"|\S+)"#).all(text);
        Self(all.iter().map(|m| (m.at(1), unquote(m.at(2)))).collect())
    }
    /// The last value written for `key`.
    fn get(&self, key: &str) -> Option<&'t str> {
        self.0.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }
    fn said(&self, key: &str) -> Option<&'t str> {
        self.get(key).filter(|v| !v.is_empty())
    }
}

struct Graph {
    branches: Vec<Lane>,
    commits: Vec<Commit>,
    current: String,
    /// The last commit of every branch, none on an empty one.
    heads: HashMap<String, Option<String>>,
    /// The branch of every commit.
    homes: HashMap<String, String>,
    unnamed: usize,
}

impl Graph {
    fn head(&self, branch: &str) -> Option<String> {
        self.heads.get(branch).cloned().flatten()
    }

    /// Add a commit to the current branch, its head being the first parent.
    fn commit(&mut self, id: Option<&str>, form: CommitForm, options: &Options, merged: Option<String>) -> &mut Commit {
        let given = id.filter(|id| !self.homes.contains_key(*id));
        let id = given.map(Into::into).unwrap_or_else(|| {
            loop {
                let id = self.unnamed.to_string();
                self.unnamed += 1;
                if !self.homes.contains_key(&id) {
                    break id;
                }
            }
        });
        let commit = Commit {
            id: id.clone(),
            named: given.is_some(),
            branch: self.current.clone(),
            parents: self.head(&self.current).into_iter().chain(merged).collect(),
            form,
            tags: options.said("tag").map(Into::into).into_iter().collect(),
            source: None,
        };
        self.homes.insert(id.clone(), self.current.clone());
        self.heads.insert(self.current.clone(), Some(id));
        self.commits.push(commit);
        self.commits.last_mut().expect("the commit just added")
    }

    /// Carry out one line. None when it asks for what does not exist.
    fn read(&mut self, text: &str) -> Option<()> {
        if let Some(m) = re!(r"^commit\b\s*(.*)$").find(text) {
            let options = Options::read(m.at(1));
            let form = match options.get("type") {
                Some("REVERSE") => CommitForm::Reverse,
                Some("HIGHLIGHT") => CommitForm::Highlight,
                _ => CommitForm::Normal,
            };
            self.commit(options.said("id"), form, &options, None);
        } else if let Some(m) = re!(r#"^branch\s+("[^"]+"|\S+)\s*(.*)$"#).find(text) {
            let name = unquote(m.at(1));
            if self.heads.contains_key(name) {
                return None;
            }
            let order = Options::read(m.at(2)).get("order").and_then(number).filter(|n| n.is_finite());
            self.branches.push(Lane { name: name.into(), order });
            self.heads.insert(name.into(), self.head(&self.current));
            self.current = name.into();
        } else if let Some(m) = re!(r#"^(?:checkout|switch)\s+("[^"]+"|\S+)$"#).find(text) {
            let name = unquote(m.at(1));
            self.heads.get(name)?;
            self.current = name.into();
        } else if let Some(m) = re!(r#"^merge\s+("[^"]+"|\S+)\s*(.*)$"#).find(text) {
            let from = unquote(m.at(1));
            let theirs = self.head(from).filter(|_| from != self.current)?;
            let options = Options::read(m.at(2));
            self.commit(options.said("id"), CommitForm::Merge, &options, Some(theirs));
        } else {
            let m = re!(r"^cherry-pick\b\s*(.*)$").find(text)?;
            let options = Options::read(m.at(1));
            let source = options.said("id")?;
            self.homes.get(source).filter(|home| **home != self.current)?;
            self.commit(None, CommitForm::CherryPick, &options, None).source = Some(source.into());
        }
        Some(())
    }
}

pub(super) fn parse(lines: &[SourceLine], rest: &str) -> Parsed {
    let direction = match re!(r"^(LR|TB|BT)\s*:?").find(rest).map_or("", |m| m.at(1)) {
        "TB" => Direction::Tb,
        "BT" => Direction::Bt,
        _ => Direction::Lr,
    };
    let mut graph = Graph {
        branches: vec![Lane { name: "main".into(), order: None }],
        commits: vec![],
        current: "main".into(),
        heads: HashMap::from([("main".into(), None)]),
        homes: HashMap::new(),
        unnamed: 0,
    };
    let skipped = lines
        .iter()
        .filter(|l| graph.read(&l.text).is_none())
        .map(|l| Skipped { line: l.line, text: l.text.clone() })
        .collect();
    let model = GitGraph { direction, branches: graph.branches, commits: graph.commits };
    Parsed { skipped, ..Parsed::new(Model::GitGraph(model)) }
}
