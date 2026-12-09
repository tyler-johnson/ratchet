//! A text form of the kernel's rule language (formats §8, judging §6), of name ranges and of
//! capabilities, for `ratchet.toml`. The kernel reads the values these make; this module only spells
//! them.
//!
//! ```text
//! rule   = all[rule, ...] | any[rule, ...] | met
//!        | count(action, seats, n[, apart]) | share-of(action, seats, num/den[, apart])
//!        | by(seat, action) | none(action, seats[, apart])
//!        | changes(names, rule) | certified(seats, n, rule[, apart])
//! seats  = names | subjects
//! names  = *  (everything) | prefix*  | exact | from..to | from..
//! apart  = author | sponsors | subjects, joined by +, or nobody
//! cap    = "action commons [names]", action a name pattern, commons a name or *
//! ```

use crate::{Error, Result};
use kernel::cbor::Value;
use kernel::rule::{Rule, Seats};
use kernel::scope::Range;

/// The least byte string above every string that starts with `prefix`, or none if there is none.
pub fn after_prefix(prefix: &[u8]) -> Option<Vec<u8>> {
    let mut out = prefix.to_vec();
    while let Some(last) = out.pop() {
        if last < 0xff {
            out.push(last + 1);
            return Some(out);
        }
    }
    None
}

/// A name pattern as a half-open range.
pub fn pattern(text: &str) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    let text = text.trim();
    if text == "*" {
        return Ok((Vec::new(), None));
    }
    if let Some((from, to)) = text.split_once("..") {
        let to = (!to.is_empty()).then(|| to.as_bytes().to_vec());
        if to.as_deref().is_some_and(|t| t <= from.as_bytes()) {
            return Err(Error::new(format!("`{text}` is an empty range")));
        }
        return Ok((from.as_bytes().to_vec(), to));
    }
    if let Some(prefix) = text.strip_suffix('*') {
        if prefix.contains('*') {
            return Err(Error::new(format!("`{text}`: `*` only ends a pattern")));
        }
        return Ok((prefix.as_bytes().to_vec(), after_prefix(prefix.as_bytes())));
    }
    if text.is_empty() || text.contains('*') {
        return Err(Error::new(format!("`{text}` isn't a name pattern")));
    }
    let mut to = text.as_bytes().to_vec();
    to.push(0);
    Ok((text.as_bytes().to_vec(), Some(to)))
}

fn range_value((from, to): (Vec<u8>, Option<Vec<u8>>)) -> [Value; 2] {
    [Value::Bytes(from), to.map_or(Value::Null, Value::Bytes)]
}

/// How a range reads in the text form.
pub fn show_range(from: &[u8], to: Option<&[u8]>) -> String {
    let f = String::from_utf8_lossy(from);
    match to {
        None if from.is_empty() => "*".into(),
        None => format!("{f}.."),
        Some(t) if Some(t.to_vec()) == after_prefix(from) => format!("{f}*"),
        Some(t) if t == [from, &[0]].concat().as_slice() => f.into_owned(),
        Some(t) => format!("{f}..{}", String::from_utf8_lossy(t)),
    }
}

/// A range in the text form.
pub fn show(range: &Range) -> String {
    show_range(range.from(), range.to())
}

/// A capability: `"action commons [names]"`.
pub fn cap(text: &str) -> Result<Value> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let (action, commons, names) = match words.as_slice() {
        [a, c] => (*a, *c, "*"),
        [a, c, n] => (*a, *c, *n),
        _ => {
            return Err(Error::new(format!(
                "`{text}` isn't a capability: write `action commons [names]`, as `rule/approve main`"
            )));
        }
    };
    let [af, at] = range_value(pattern(action)?);
    let [nf, nt] = range_value(pattern(names)?);
    let commons = if commons == "*" {
        Value::Null
    } else {
        Value::Bytes(commons.as_bytes().to_vec())
    };
    Ok(Value::Array(vec![af, at, commons, nf, nt]))
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Punct(char),
}

fn tokens(text: &str) -> Result<Vec<Tok>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if "[](),".contains(c) {
            out.push(Tok::Punct(c));
            chars.next();
        } else if c == '"' {
            chars.next();
            let mut word = String::new();
            loop {
                match chars.next() {
                    Some('"') => break,
                    Some(ch) => word.push(ch),
                    None => return Err(Error::new("a quoted name isn't closed")),
                }
            }
            out.push(Tok::Word(word));
        } else {
            let mut word = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() || "[](),\"".contains(ch) {
                    break;
                }
                word.push(ch);
                chars.next();
            }
            out.push(Tok::Word(word));
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.at).cloned();
        self.at += 1;
        t
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at)
    }

    fn expect(&mut self, c: char) -> Result<()> {
        match self.next() {
            Some(Tok::Punct(p)) if p == c => Ok(()),
            other => Err(Error::new(format!("expected `{c}`, found {other:?}"))),
        }
    }

    fn word(&mut self) -> Result<String> {
        match self.next() {
            Some(Tok::Word(w)) => Ok(w),
            other => Err(Error::new(format!("expected a name, found {other:?}"))),
        }
    }

    fn comma(&mut self) -> Result<bool> {
        if self.peek() == Some(&Tok::Punct(',')) {
            self.at += 1;
            return Ok(true);
        }
        Ok(false)
    }

    fn number(&mut self) -> Result<i64> {
        let w = self.word()?;
        w.parse()
            .map_err(|_| Error::new(format!("`{w}` isn't a number")))
    }

    fn seats(&mut self) -> Result<Value> {
        let w = self.word()?;
        if w == "subjects" {
            return Ok(Value::Int(0));
        }
        Ok(Value::Array(range_value(pattern(&w)?).to_vec()))
    }

    fn apart(&mut self) -> Result<i64> {
        if !self.comma()? {
            return Ok(0);
        }
        let w = self.word()?;
        let mut bits = 0;
        for part in w.split('+') {
            bits |= match part {
                "author" => 1,
                "sponsors" => 2,
                "subjects" => 4,
                "nobody" => 0,
                other => {
                    return Err(Error::new(format!(
                        "`{other}` isn't one to set apart: author, sponsors or subjects"
                    )));
                }
            };
        }
        Ok(bits)
    }

    fn rule(&mut self) -> Result<Value> {
        let head = self.word()?;
        let b = |s: String| Value::Bytes(s.into_bytes());
        let rule = match head.as_str() {
            "all" | "any" => {
                self.expect('[')?;
                let mut terms = vec![self.rule()?];
                while self.comma()? {
                    terms.push(self.rule()?);
                }
                self.expect(']')?;
                let form = if head == "all" { 0 } else { 1 };
                return Ok(Value::Array(vec![Value::Int(form), Value::Array(terms)]));
            }
            "met" => return Ok(Value::Array(vec![Value::Int(2)])),
            "count" => {
                self.expect('(')?;
                let action = b(self.word()?);
                self.expect(',')?;
                let seats = self.seats()?;
                self.expect(',')?;
                let n = self.number()?;
                let apart = self.apart()?;
                vec![
                    Value::Int(3),
                    action,
                    seats,
                    Value::Int(n),
                    Value::Int(apart),
                ]
            }
            "share-of" => {
                self.expect('(')?;
                let action = b(self.word()?);
                self.expect(',')?;
                let seats = self.seats()?;
                self.expect(',')?;
                let frac = self.word()?;
                let (num, den) = frac
                    .split_once('/')
                    .and_then(|(n, d)| Some((n.parse::<i64>().ok()?, d.parse::<i64>().ok()?)))
                    .ok_or_else(|| {
                        Error::new(format!("`{frac}` isn't a share: write it as 2/3"))
                    })?;
                let apart = self.apart()?;
                vec![
                    Value::Int(4),
                    action,
                    seats,
                    Value::Int(num),
                    Value::Int(den),
                    Value::Int(apart),
                ]
            }
            "by" => {
                self.expect('(')?;
                let seat = b(self.word()?);
                self.expect(',')?;
                let action = b(self.word()?);
                vec![Value::Int(5), seat, action]
            }
            "none" => {
                self.expect('(')?;
                let action = b(self.word()?);
                self.expect(',')?;
                let seats = self.seats()?;
                let apart = self.apart()?;
                vec![Value::Int(6), action, seats, Value::Int(apart)]
            }
            "changes" => {
                self.expect('(')?;
                let [from, to] = range_value(pattern(&self.word()?)?);
                self.expect(',')?;
                let inner = self.rule()?;
                vec![Value::Int(7), from, to, inner]
            }
            "certified" => {
                self.expect('(')?;
                let seats = self.seats()?;
                self.expect(',')?;
                let n = self.number()?;
                self.expect(',')?;
                let inner = self.rule()?;
                let apart = self.apart()?;
                vec![
                    Value::Int(8),
                    seats,
                    Value::Int(n),
                    inner,
                    Value::Int(apart),
                ]
            }
            other => return Err(Error::new(format!("`{other}` isn't a rule term"))),
        };
        self.expect(')')?;
        Ok(Value::Array(rule))
    }
}

/// Parses a rule and checks that the kernel reads it.
pub fn parse(text: &str) -> Result<Value> {
    let mut p = Parser {
        toks: tokens(text)?,
        at: 0,
    };
    let rule = p
        .rule()
        .map_err(|e| Error::new(format!("rule `{text}`: {e}")))?;
    if p.at < p.toks.len() {
        return Err(Error::new(format!(
            "rule `{text}`: something follows the rule"
        )));
    }
    if Rule::read(rule.clone()).is_none() {
        return Err(Error::new(format!(
            "rule `{text}` breaks the rule language (formats §8): a range is empty, it nests past 8, \
             it counts `waive` or `set-aside`, or a number is out of bounds"
        )));
    }
    Ok(rule)
}

fn show_seats(seats: &Seats) -> String {
    match seats {
        Seats::Subjects => "subjects".into(),
        Seats::Range(r) => show(r),
    }
}

fn show_apart(apart: kernel::Apart) -> String {
    let mut parts = Vec::new();
    if apart.sponsors() {
        parts.push("sponsors");
    } else if apart.author() {
        parts.push("author");
    }
    if apart.subjects() {
        parts.push("subjects");
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(", {}", parts.join("+"))
    }
}

/// Whether some proposal can open with nobody's ruling: every `count`, `share-of` and `by` the rule
/// needs is in a branch of an `any` another branch escapes, or in a `changes` term a proposal escapes by
/// changing no name in its range. `none` and `met` need no ruling. A reading for a warning, never a
/// judgment: a `certified` term is read by its rule alone, a judge's verdict being nobody's ruling.
pub fn lands_unruled(rule: &Rule) -> bool {
    match rule {
        Rule::All(rules) => rules.iter().all(lands_unruled),
        Rule::Any(rules) => rules.iter().any(lands_unruled),
        Rule::Met | Rule::None { .. } => true,
        Rule::Count { .. } | Rule::ShareOf { .. } | Rule::By { .. } => false,
        Rule::Changes { names, rule } => {
            !(names.from().is_empty() && names.to().is_none()) || lands_unruled(rule)
        }
        Rule::Certified { rule, .. } => lands_unruled(rule),
    }
}

/// A rule in the text form.
pub fn display(rule: &Rule) -> String {
    let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    match rule {
        Rule::All(rules) => format!(
            "all[{}]",
            rules.iter().map(display).collect::<Vec<_>>().join(", ")
        ),
        Rule::Any(rules) => format!(
            "any[{}]",
            rules.iter().map(display).collect::<Vec<_>>().join(", ")
        ),
        Rule::Met => "met".into(),
        Rule::Count {
            action,
            seats,
            at_least,
            apart,
        } => format!(
            "count({}, {}, {at_least}{})",
            s(action),
            show_seats(seats),
            show_apart(*apart)
        ),
        Rule::ShareOf {
            action,
            seats,
            num,
            den,
            apart,
        } => format!(
            "share-of({}, {}, {num}/{den}{})",
            s(action),
            show_seats(seats),
            show_apart(*apart)
        ),
        Rule::By { seat, action } => format!("by({}, {})", s(seat), s(action)),
        Rule::None {
            action,
            seats,
            apart,
        } => {
            format!(
                "none({}, {}{})",
                s(action),
                show_seats(seats),
                show_apart(*apart)
            )
        }
        Rule::Changes { names, rule } => format!("changes({}, {})", show(names), display(rule)),
        Rule::Certified {
            seats,
            at_least,
            rule,
            apart,
        } => format!(
            "certified({}, {at_least}, {}{})",
            show_seats(seats),
            display(rule),
            show_apart(*apart)
        ),
    }
}
