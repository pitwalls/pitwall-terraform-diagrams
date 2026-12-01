//! A bounded reader for Terraform's default resource-only DOT graph.
//! Attributes affect Graphviz styling, not Terraform dependency semantics.
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DotGraph {
    pub nodes: BTreeSet<String>,
    /// Terraform arrows go from a dependent resource to its dependency.
    pub edges: BTreeSet<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    pub line: u32,
    pub column: u32,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (line {}, column {})",
            self.message, self.line, self.column
        )
    }
}
impl std::error::Error for Error {}
fn error(source: &str, at: usize, message: &str) -> Error {
    let prefix = &source[..at.min(source.len())];
    Error {
        message: message.into(),
        line: prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1,
        column: prefix.rsplit('\n').next().unwrap_or("").chars().count() as u32 + 1,
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Id(String),
    Open,
    Close,
    AttrOpen,
    AttrClose,
    Equal,
    Arrow,
    Separator,
}
#[derive(Debug, Clone)]
struct Token {
    kind: Kind,
    at: usize,
}

fn lex(source: &str) -> Result<Vec<Token>, Error> {
    if source.len() > 512 * 1024 {
        return Err(error(source, 0, "Graph exceeds the 512 KiB import limit"));
    }
    let mut out = Vec::new();
    let mut i = 0;
    let b = source.as_bytes();
    while i < b.len() {
        let at = i;
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b[i] == b'#' || b[i..].starts_with(b"//") {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b[i..].starts_with(b"/*") {
            i += 2;
            while i + 1 < b.len() && !b[i..].starts_with(b"*/") {
                i += 1;
            }
            if i + 1 >= b.len() {
                return Err(error(source, at, "Unclosed DOT comment"));
            }
            i += 2;
            continue;
        }
        let kind =
            match b[i] {
                b'{' => {
                    i += 1;
                    Kind::Open
                }
                b'}' => {
                    i += 1;
                    Kind::Close
                }
                b'[' => {
                    i += 1;
                    Kind::AttrOpen
                }
                b']' => {
                    i += 1;
                    Kind::AttrClose
                }
                b'=' => {
                    i += 1;
                    Kind::Equal
                }
                b';' | b',' => {
                    i += 1;
                    Kind::Separator
                }
                b'-' if b[i..].starts_with(b"->") => {
                    i += 2;
                    Kind::Arrow
                }
                b'"' => {
                    i += 1;
                    let mut text = String::new();
                    let mut ended = false;
                    while i < b.len() {
                        if b[i] == b'"' {
                            i += 1;
                            ended = true;
                            break;
                        }
                        if b[i] == b'\\' {
                            i += 1;
                            let Some(&c) = b.get(i) else { break };
                            match c {
                                b'\n' => {}
                                b'"' => text.push('"'),
                                b'\\' => text.push('\\'),
                                b'n' => text.push('\n'),
                                b'r' => text.push('\r'),
                                b't' => text.push('\t'),
                                _ => {
                                    text.push('\\');
                                    let ch = source[i..].chars().next().unwrap();
                                    text.push(ch);
                                    i += ch.len_utf8() - 1;
                                }
                            }
                            i += 1;
                        } else {
                            let c = source[i..].chars().next().unwrap();
                            text.push(c);
                            i += c.len_utf8();
                        }
                        if text.len() > 4096 {
                            return Err(error(
                                source,
                                at,
                                "DOT identifier or attribute exceeds 4 KiB",
                            ));
                        }
                    }
                    if !ended {
                        return Err(error(source, at, "Unclosed quoted DOT identifier"));
                    }
                    Kind::Id(text)
                }
                c if c.is_ascii_alphanumeric() || c == b'_' || c >= 128 => {
                    i += 1;
                    while i < b.len()
                        && (b[i].is_ascii_alphanumeric() || b"_.:-".contains(&b[i]) || b[i] >= 128)
                    {
                        if b[i..].starts_with(b"->") {
                            break;
                        }
                        i += 1;
                    }
                    Kind::Id(source[at..i].to_string())
                }
                _ => return Err(error(
                    source,
                    at,
                    "Unsupported DOT syntax; export the default `terraform graph` resource graph",
                )),
            };
        out.push(Token { kind, at });
        if out.len() > 30_000 {
            return Err(error(source, at, "Graph has too many DOT tokens"));
        }
    }
    Ok(out)
}

struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    at: usize,
    graph: DotGraph,
}
impl Parser<'_> {
    fn problem(&self, message: &str) -> Error {
        error(
            self.source,
            self.tokens.get(self.at).map_or(self.source.len(), |t| t.at),
            message,
        )
    }
    fn take(&mut self, kind: &Kind) -> bool {
        if self.tokens.get(self.at).is_some_and(|t| &t.kind == kind) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn id(&mut self) -> Result<String, Error> {
        if let Some(Token {
            kind: Kind::Id(value),
            ..
        }) = self.tokens.get(self.at)
        {
            let value = value.clone();
            self.at += 1;
            Ok(value)
        } else {
            Err(self.problem("Expected a DOT identifier"))
        }
    }
    fn attrs(&mut self) -> Result<(), Error> {
        while self.take(&Kind::AttrOpen) {
            let mut depth = 1;
            while depth > 0 {
                let Some(token) = self.tokens.get(self.at) else {
                    return Err(self.problem("Unclosed DOT attribute list"));
                };
                match token.kind {
                    Kind::AttrOpen => depth += 1,
                    Kind::AttrClose => depth -= 1,
                    Kind::Open | Kind::Close | Kind::Arrow => {
                        return Err(self.problem("Invalid DOT attribute list"))
                    }
                    _ => {}
                }
                self.at += 1;
            }
        }
        Ok(())
    }
    fn node(&mut self, id: &str) -> Result<(), Error> {
        if crate::model::Address::parse(id).is_none() {
            return Err(self.problem("Expected a Terraform resource address; use default `terraform graph`, without -type or -plan"));
        }
        self.graph.nodes.insert(id.into());
        if self.graph.nodes.len() > crate::model::MAX_RESOURCES {
            return Err(self.problem("Graph exceeds 200 resources; export a smaller configuration"));
        }
        Ok(())
    }
    fn body(&mut self, depth: usize) -> Result<(), Error> {
        if depth > 32 {
            return Err(self.problem("DOT subgraphs are nested too deeply"));
        }
        loop {
            if self.take(&Kind::Close) {
                return Ok(());
            }
            if self.take(&Kind::Separator) {
                continue;
            }
            if self.take(&Kind::Open) {
                self.body(depth + 1)?;
                continue;
            }
            let name = self.id()?;
            if name == "subgraph" {
                if !self.take(&Kind::Open) {
                    self.id()?;
                    if !self.take(&Kind::Open) {
                        return Err(self.problem("Expected a subgraph body"));
                    }
                }
                self.body(depth + 1)?;
                continue;
            }
            if self.take(&Kind::Equal) {
                self.id()?;
                continue;
            }
            if ["graph", "node", "edge"].contains(&name.as_str())
                && self
                    .tokens
                    .get(self.at)
                    .is_some_and(|t| t.kind == Kind::AttrOpen)
            {
                self.attrs()?;
                continue;
            }
            self.node(&name)?;
            let mut from = name;
            while self.take(&Kind::Arrow) {
                let to = self.id()?;
                self.node(&to)?;
                self.graph.edges.insert((from, to.clone()));
                from = to;
                if self.graph.edges.len() > crate::model::MAX_EDGES {
                    return Err(self.problem("Graph exceeds 600 dependency links"));
                }
            }
            self.attrs()?;
        }
    }
}

pub fn parse(source: &str) -> Result<DotGraph, Error> {
    let tokens = lex(source)?;
    let mut p = Parser {
        source,
        tokens,
        at: 0,
        graph: DotGraph {
            nodes: BTreeSet::new(),
            edges: BTreeSet::new(),
        },
    };
    let mut name = p.id()?;
    if name == "strict" {
        name = p.id()?;
    }
    if name != "digraph" {
        return Err(p.problem("Expected a directed Terraform graph beginning with `digraph`"));
    }
    if !p.take(&Kind::Open) {
        p.id()?;
        if !p.take(&Kind::Open) {
            return Err(p.problem("Expected a DOT graph body"));
        }
    }
    p.body(0)?;
    while p.take(&Kind::Separator) {}
    if p.at != p.tokens.len() {
        return Err(p.problem("Unexpected content after the DOT graph"));
    }
    Ok(p.graph)
}
