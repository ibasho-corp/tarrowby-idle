//! A scan of a content file's RON text, enough to find its rows: each list
//! field of the top-level struct and the line each of its elements starts
//! on. RON's parser gives a typed value but no positions inside it, so a
//! problem found after parsing (an unknown reference, a repeated id) is
//! placed by its row's line from here (engine-notes.md: no row ids or
//! positions in data tables).

use std::collections::BTreeMap;

/// A token of RON text: enough to find a file's rows and their fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tk {
    Open(u8),
    Close,
    Str,
    Word,
    Colon,
    Comma,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    /// What it is.
    pub kind: Tk,
    /// Its first byte.
    pub start: usize,
    /// The byte after it.
    pub end: usize,
    /// Its line.
    pub line: u32,
}

/// The end of the string literal starting at `at` (its opening quote, or
/// the `r`/`b` and `#`s before it).
fn string_end(bytes: &[u8], at: usize) -> usize {
    let mut i = at;
    while bytes.get(i).is_some_and(|b| *b == b'r' || *b == b'b') {
        i += 1;
    }
    let hashes = bytes[i..].iter().take_while(|b| **b == b'#').count();
    let raw = i > at && bytes[at..i].contains(&b'r');
    i += hashes + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if !raw => i += 2,
            b'"' if bytes[i + 1..].iter().take(hashes).all(|b| *b == b'#')
                && bytes.len() >= i + 1 + hashes =>
            {
                return i + 1 + hashes;
            }
            _ => i += 1,
        }
    }
    bytes.len()
}

/// The end of the block comment starting at `at` (comments nest).
fn block_comment_end(bytes: &[u8], at: usize) -> usize {
    let (mut i, mut depth) = (at, 0u32);
    while i < bytes.len() {
        if bytes[i..].starts_with(b"/*") {
            depth += 1;
            i += 2;
        } else if bytes[i..].starts_with(b"*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            i += 1;
        }
    }
    bytes.len()
}

/// The tokens of `text`; comments and whitespace are left out.
pub(crate) fn tokens(text: &str) -> Vec<Tok> {
    let bytes = text.as_bytes();
    let mut toks = Vec::new();
    let (mut i, mut line) = (0, 1u32);
    let lines_in = |from: usize, to: usize| {
        let breaks = text.get(from..to).map_or(0, |s| s.matches('\n').count());
        u32::try_from(breaks).unwrap_or(0)
    };
    while i < bytes.len() {
        let b = bytes[i];
        let next = bytes.get(i + 1).copied();
        let start = i;
        let kind = match b {
            b'\n' => {
                line += 1;
                i += 1;
                continue;
            }
            _ if b.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'/' if next == Some(b'/') => {
                i = bytes[i..]
                    .iter()
                    .position(|b| *b == b'\n')
                    .map_or(bytes.len(), |p| i + p);
                continue;
            }
            b'/' if next == Some(b'*') => {
                i = block_comment_end(bytes, i);
                line += lines_in(start, i);
                continue;
            }
            b'(' | b'[' | b'{' => {
                i += 1;
                Tk::Open(b)
            }
            b')' | b']' | b'}' => {
                i += 1;
                Tk::Close
            }
            b':' => {
                i += 1;
                Tk::Colon
            }
            b',' => {
                i += 1;
                Tk::Comma
            }
            b'"' => {
                i = string_end(bytes, i);
                Tk::Str
            }
            b'r' | b'b' if matches!(next, Some(b'"' | b'#')) => {
                i = string_end(bytes, i);
                Tk::Str
            }
            b'\'' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                Tk::Word
            }
            _ => {
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && !b"()[]{}:,\"'/".contains(&bytes[i])
                {
                    i += 1;
                }
                i = i.max(start + 1);
                Tk::Word
            }
        };
        let i_end = i.min(bytes.len());
        toks.push(Tok {
            kind,
            start,
            end: i_end,
            line,
        });
        if kind == Tk::Str {
            line += lines_in(start, i_end);
        }
        i = i_end;
    }
    toks
}

/// One element of a list field of the file's top-level struct: a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Element {
    /// The list it is in.
    pub field: String,
    /// Its first token.
    pub first: usize,
    /// Its last token.
    pub last: usize,
}

/// The rows of `text`: each list field's elements, as token ranges.
pub(crate) fn elements(text: &str, toks: &[Tok]) -> Vec<Element> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let (mut field, mut list): (Option<String>, Option<String>) = (None, None);
    let mut first: Option<usize> = None;
    let mut finish = |first: &mut Option<usize>, last: usize, list: &Option<String>| {
        if let (Some(f), Some(name)) = (first.take(), list) {
            out.push(Element {
                field: name.clone(),
                first: f,
                last,
            });
        }
    };
    for (i, t) in toks.iter().enumerate() {
        match t.kind {
            Tk::Open(c) => {
                if depth == 2 && list.is_some() && first.is_none() {
                    first = Some(i);
                }
                if depth == 1 {
                    list = if c == b'[' { field.take() } else { None };
                    field = None;
                }
                depth += 1;
            }
            Tk::Close => {
                depth = depth.saturating_sub(1);
                if depth == 1 {
                    finish(&mut first, i.saturating_sub(1), &list);
                    list = None;
                }
            }
            Tk::Comma if depth == 2 => finish(&mut first, i.saturating_sub(1), &list),
            _ if depth == 2 && list.is_some() && first.is_none() => first = Some(i),
            Tk::Word if depth == 1 && toks.get(i + 1).is_some_and(|n| n.kind == Tk::Colon) => {
                field = Some(text[t.start..t.end].to_owned());
            }
            _ => {}
        }
    }
    out
}

/// The rows of each list field of `text`'s top-level struct, by field: the
/// line each row starts on, in order.
#[must_use]
pub fn row_lines(text: &str) -> BTreeMap<String, Vec<u32>> {
    let toks = tokens(text);
    let mut lines: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for e in elements(text, &toks) {
        lines.entry(e.field).or_default().push(toks[e.first].line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_found_by_field_past_comments_strings_and_attributes() {
        let text = "#![enable(implicit_some)]\n(\n skills: [ (id: \"a, b\" /* ) */), // ]\n (id: \"c\") ],\n text: { \"k\": \"v\" },\n items: [],\n)";
        let lines = row_lines(text);
        assert_eq!(lines["skills"], [3, 4]);
        assert!(!lines.contains_key("text") && !lines.contains_key("items"));
    }
}
