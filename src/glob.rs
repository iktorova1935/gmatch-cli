//! Glob expansion, compilation, and matching.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_BRACE_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlobError {
    Empty,
    UnclosedBrace(usize),
    UnclosedBracket(usize),
    InvalidEscape(usize),
    TooDeep,
    Io(String),
}

impl fmt::Display for GlobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GlobError::Empty => write!(f, "pattern is empty"),
            GlobError::UnclosedBrace(at) => write!(f, "unclosed brace at byte {at}"),
            GlobError::UnclosedBracket(at) => write!(f, "unclosed bracket at byte {at}"),
            GlobError::InvalidEscape(at) => write!(f, "dangling escape at byte {at}"),
            GlobError::TooDeep => write!(f, "brace nesting exceeds {MAX_BRACE_DEPTH} levels"),
            GlobError::Io(msg) => write!(f, "walk failed: {msg}"),
        }
    }
}

impl std::error::Error for GlobError {}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Lit(char),
    Star,
    One,
    Class { negated: bool, ranges: Vec<(char, char)> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Recursive,
    Tokens(Vec<Token>),
}

/// Expand every `{a,b}` group into a flat list of patterns.
pub fn expand(pattern: &str) -> Result<Vec<String>, GlobError> {
    expand_at(pattern, 0)
}

fn expand_at(pattern: &str, depth: usize) -> Result<Vec<String>, GlobError> {
    if depth > MAX_BRACE_DEPTH {
        return Err(GlobError::TooDeep);
    }
    let open = match pattern.find('{') {
        Some(at) => at,
        None => return Ok(vec![pattern.to_string()]),
    };
    let close = match_brace(&pattern[open..]).ok_or(GlobError::UnclosedBrace(open))? + open;
    let prefix = &pattern[..open];
    let body = &pattern[open + 1..close];
    let suffix = &pattern[close + 1..];
    let mut out = Vec::new();
    for alt in split_alternatives(body) {
        out.extend(expand_at(&format!("{prefix}{alt}{suffix}"), depth + 1)?);
    }
    Ok(out)
}

fn match_brace(slice: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, c) in slice.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_alternatives(body: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    for c in body.chars() {
        match c {
            '{' => {
                depth += 1;
                current.push(c);
            }
            '}' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    parts.push(current);
    parts
}

fn compile(pattern: &str) -> Result<Vec<Segment>, GlobError> {
    if pattern.is_empty() {
        return Err(GlobError::Empty);
    }
    let mut segments = Vec::new();
    for part in pattern.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == "**" {
            segments.push(Segment::Recursive);
        } else {
            segments.push(Segment::Tokens(compile_segment(part)?));
        }
    }
    if segments.is_empty() {
        return Err(GlobError::Empty);
    }
    Ok(segments)
}

fn compile_segment(part: &str) -> Result<Vec<Token>, GlobError> {
    let mut tokens = Vec::new();
    let mut chars = part.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some((_, escaped)) => tokens.push(Token::Lit(escaped)),
                None => return Err(GlobError::InvalidEscape(at)),
            },
            '*' => tokens.push(Token::Star),
            '?' => tokens.push(Token::One),
            '[' => {
                let rest = &part[at + 1..];
                let end = rest.find(']').ok_or(GlobError::UnclosedBracket(at))?;
                let raw = &rest[..end];
                let (negated, body) = match raw.strip_prefix('!').or_else(|| raw.strip_prefix('^')) {
                    Some(stripped) => (true, stripped),
                    None => (false, raw),
                };
                let ranges = parse_class(body);
                if ranges.is_empty() {
                    return Err(GlobError::UnclosedBracket(at));
                }
                tokens.push(Token::Class { negated, ranges });
                for _ in 0..raw.chars().count() + 1 {
                    chars.next();
                }
            }
            other => tokens.push(Token::Lit(other)),
        }
    }
    Ok(tokens)
}

fn parse_class(body: &str) -> Vec<(char, char)> {
    let mut ranges = Vec::new();
    let mut chars = body.chars().peekable();
    while let Some(lo) = chars.next() {
        if chars.peek() == Some(&'-') {
            chars.next();
            match chars.next() {
                Some(hi) => ranges.push((lo, hi)),
                None => ranges.push((lo, lo)),
            }
        } else {
            ranges.push((lo, lo));
        }
    }
    ranges
}

#[derive(Debug, Clone)]
pub struct Pattern {
    segments: Vec<Segment>,
}

impl Pattern {
    pub fn new(source: &str) -> Result<Self, GlobError> {
        let trimmed = source.trim_start_matches("./");
        Ok(Pattern { segments: compile(trimmed)? })
    }

    pub fn matches(&self, path: &str) -> bool {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
        match_segments(&self.segments, &parts)
    }
}

fn match_segments(segments: &[Segment], parts: &[&str]) -> bool {
    match segments.first() {
        None => parts.is_empty(),
        Some(Segment::Recursive) => {
            (0..=parts.len()).any(|skip| match_segments(&segments[1..], &parts[skip..]))
        }
        Some(Segment::Tokens(tokens)) => match parts.first() {
            Some(part) => match_tokens(tokens, part) && match_segments(&segments[1..], &parts[1..]),
            None => false,
        },
    }
}

fn match_tokens(tokens: &[Token], text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    walk(tokens, &chars)
}

fn walk(tokens: &[Token], chars: &[char]) -> bool {
    match tokens.first() {
        None => chars.is_empty(),
        Some(Token::Star) => (0..=chars.len()).any(|skip| walk(&tokens[1..], &chars[skip..])),
        Some(Token::One) => !chars.is_empty() && walk(&tokens[1..], &chars[1..]),
        Some(Token::Lit(c)) => !chars.is_empty() && chars[0] == *c && walk(&tokens[1..], &chars[1..]),
        Some(Token::Class { negated, ranges }) => {
            if chars.is_empty() {
                return false;
            }
            let hit = ranges.iter().any(|(lo, hi)| chars[0] >= *lo && chars[0] <= *hi);
            hit != *negated && walk(&tokens[1..], &chars[1..])
        }
    }
}

#[derive(Debug, Clone)]
pub struct Matcher {
    root: PathBuf,
    patterns: Vec<Pattern>,
}

impl Matcher {
    pub fn new(patterns: &[String], root: &Path) -> Result<Self, GlobError> {
        let mut compiled = Vec::new();
        for raw in patterns {
            for expanded in expand(raw)? {
                compiled.push(Pattern::new(&expanded)?);
            }
        }
        if compiled.is_empty() {
            return Err(GlobError::Empty);
        }
        Ok(Matcher { root: root.to_path_buf(), patterns: compiled })
    }

    pub fn patterns(&self) -> usize {
        self.patterns.len()
    }

    pub fn matches(&self, relative: &str) -> bool {
        self.patterns.iter().any(|pattern| pattern.matches(relative))
    }

    pub fn collect(&self) -> Result<Vec<String>, GlobError> {
        let mut hits = Vec::new();
        self.visit(&self.root, "", &mut hits)?;
        hits.sort();
        Ok(hits)
    }

    fn visit(&self, dir: &Path, prefix: &str, hits: &mut Vec<String>) -> Result<(), GlobError> {
        let entries = fs::read_dir(dir).map_err(|e| GlobError::Io(format!("{}: {e}", dir.display())))?;
        for entry in entries {
            let entry = entry.map_err(|e| GlobError::Io(e.to_string()))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
            let kind = entry.file_type().map_err(|e| GlobError::Io(e.to_string()))?;
            if kind.is_dir() {
                self.visit(&entry.path(), &rel, hits)?;
            } else if kind.is_file() && self.matches(&rel) {
                hits.push(rel);
            }
        }
        Ok(())
    }
}
