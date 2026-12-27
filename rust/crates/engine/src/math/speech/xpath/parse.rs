use super::{Axis, Call, Compare, Expression, Step, Test};

struct Reader {
    rest: &'static str,
}
/// An expression of the rules, or nothing for one that is not understood.
pub(in super::super) fn parse(text: &'static str) -> Option<Expression> {
    if text.starts_with("CQF") || text.starts_with("CSF") {
        return Some(Expression::Custom(text));
    }
    let mut reader = Reader { rest: text };
    let expression = reader.any()?;
    reader.space();
    reader.rest.is_empty().then_some(expression)
}
impl Reader {
    fn space(&mut self) {
        self.rest = self.rest.trim_start()
    }
    fn take(&mut self, sign: &str) -> bool {
        self.space();
        match self.rest.strip_prefix(sign) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }
    fn word(&mut self) -> &'static str {
        self.space();
        let end = self.rest.find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_')).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        word
    }
    /// `and` and `or` are names where a name can be.
    fn joined(&mut self, by: &str) -> bool {
        self.space();
        self.rest.strip_prefix(by).is_some_and(|r| !r.starts_with(char::is_alphanumeric)) && self.take(by)
    }
    fn list(
        &mut self,
        one: fn(&mut Self) -> Option<Expression>,
        more: impl Fn(&mut Self) -> bool,
        all: fn(Vec<Expression>) -> Expression,
    ) -> Option<Expression> {
        let mut list = vec![one(self)?];
        while more(self) {
            list.push(one(self)?)
        }
        if list.len() == 1 { list.pop() } else { Some(all(list)) }
    }
    fn any(&mut self) -> Option<Expression> {
        self.list(Self::all, |r| r.joined("or"), Expression::Any)
    }
    fn all(&mut self) -> Option<Expression> {
        self.list(Self::compare, |r| r.joined("and"), Expression::All)
    }
    fn compare(&mut self) -> Option<Expression> {
        let left = self.minus()?;
        let signs = [("!=", Compare::Other), ("=", Compare::Same), ("<", Compare::Less), (">", Compare::More)];
        for (sign, kind) in signs {
            if self.take(sign) {
                return Some(Expression::Compare(kind, Box::new([left, self.minus()?])));
            }
        }
        Some(left)
    }
    fn minus(&mut self) -> Option<Expression> {
        let mut left = self.union()?;
        while self.take("-") {
            left = Expression::Less(Box::new([left, self.union()?]))
        }
        Some(left)
    }
    fn union(&mut self) -> Option<Expression> {
        self.list(Self::path, |r| r.take("|"), Expression::Union)
    }
    fn path(&mut self) -> Option<Expression> {
        self.space();
        let first = self.rest.chars().next()?;
        if first == '"' {
            let (text, rest) = self.rest[1..].split_once('"')?;
            self.rest = rest;
            return Some(Expression::Text(text));
        }
        if first.is_ascii_digit() {
            return self.word().parse().ok().map(Expression::Number);
        }
        let from = if self.take("(") {
            let inside = self.any()?;
            if !self.take(")") {
                return None;
            }
            Some(inside)
        } else {
            self.call()?
        };
        let Some(from) = from else {
            return Some(Expression::Path(self.steps()?));
        };
        let only = self.only()?;
        let steps = if self.rest.starts_with('/') { self.steps_after()? } else { vec![] };
        if only.is_empty() && steps.is_empty() {
            return Some(from);
        }
        Some(Expression::From(Box::new(from), only, steps))
    }
    fn call(&mut self) -> Option<Option<Expression>> {
        let before = self.rest;
        let name = self.word();
        let call = match name {
            "name" => Call::Name,
            "count" => Call::Count,
            "contains" => Call::Contains,
            "not" => Call::Not,
            "translate" => Call::Translate,
            "string-length" => Call::Length,
            "last" => Call::Last,
            "position" => Call::Position,
            "grammar" => Call::Grammar,
            "category" => Call::Category,
            "characters" => Call::Characters,
            _ => {
                self.rest = before;
                return Some(None);
            }
        };
        if !self.take("(") {
            self.rest = before;
            return Some(None);
        }
        let mut list = vec![];
        while !self.take(")") {
            if !list.is_empty() && !self.take(",") {
                return None;
            }
            list.push(self.any()?)
        }
        Some(Some(Expression::Call(call, list)))
    }
    fn only(&mut self) -> Option<Vec<Expression>> {
        let mut list = vec![];
        while self.take("[") {
            list.push(self.any()?);
            if !self.take("]") {
                return None;
            }
        }
        Some(list)
    }
    fn steps(&mut self) -> Option<Vec<Step>> {
        let mut steps = vec![self.step()?];
        steps.extend(self.steps_after()?);
        Some(steps)
    }
    fn steps_after(&mut self) -> Option<Vec<Step>> {
        let mut steps = vec![];
        while self.take("/") {
            if self.take("/") {
                steps.push(Step { axis: Axis::ThisAndInside, test: Test::Node, only: vec![] })
            }
            steps.push(self.step()?)
        }
        Some(steps)
    }
    fn step(&mut self) -> Option<Step> {
        for (sign, axis) in [("..", Axis::Parent), (".", Axis::This)] {
            if self.take(sign) {
                return Some(Step { axis, test: Test::Node, only: self.only()? });
            }
        }
        let mut axis = Axis::Child;
        if self.take("@") {
            axis = Axis::Attribute
        } else {
            let before = self.rest;
            let name = self.word();
            if self.take("::") {
                axis = match name {
                    "self" => Axis::This,
                    "parent" => Axis::Parent,
                    "descendant" => Axis::Inside,
                    "descendant-or-self" => Axis::ThisAndInside,
                    "ancestor" => Axis::Around,
                    "preceding-sibling" => Axis::Before,
                    "following-sibling" => Axis::After,
                    _ => return None,
                }
            } else {
                self.rest = before
            }
        }
        let test = if self.take("*") {
            Test::Any
        } else if self.take("text()") {
            Test::Text
        } else {
            match self.word() {
                "" => return None,
                name => Test::Name(name),
            }
        };
        Some(Step { axis, test, only: self.only()? })
    }
}
