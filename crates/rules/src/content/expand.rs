//! Template expansion over materials (`docs/architecture.md` §11.2): a row
//! with `over: ["birch", "oak"]` stands for one row per material, its
//! strings filled with `{m}` (the material's id), `{m.<var>}` (one of the
//! material's values or `vars`), a sum on one (`{m.rank+12}`,
//! `{m.worth*7+115}`, `{m.rank+1>lump}`: [`sum`]) and `{M}` (its display text). Text keys and
//! their text are filled the same way, over the materials of the template
//! rows their keys name.
//!
//! Rows expand in the file's text, before it is parsed, so a filled number
//! is read as any other (`difficulty: "{m.difficulty}"`). The copies of a
//! row are written on its first line, and the lines it spanned follow
//! them, so every later line keeps its number and a problem in a copy
//! names the template's file and line; its column says which material.

use std::collections::BTreeMap;

use super::scan::{Element, Tk, Tok, elements, tokens};

/// What a template may fill from one material.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MatInfo {
    /// Its values by name: its own fields and its `vars`.
    pub vars: BTreeMap<String, String>,
    /// Its display text (`{M}`).
    pub display: String,
}

/// Every material a template may name, by id.
pub type Mats = BTreeMap<String, MatInfo>;

/// Whether `text` holds a template placeholder.
#[must_use]
pub fn is_template(text: &str) -> bool {
    text.contains("{m}") || text.contains("{m.") || text.contains("{M}")
}

/// `value` times `by`, plus `add`: a decimal number and whole ones, with as
/// many places as `value` has. `None` when `value` is no plain number.
fn times_plus(value: &str, by: i128, add: i128) -> Option<String> {
    let (sign, digits) = match value.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, value),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let plain = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !plain(whole) || !plain(part) || digits.ends_with('.') {
        return None;
    }
    let scale = 10i128.checked_pow(u32::try_from(part.len()).ok()?)?;
    let raw: i128 = format!("{whole}{part}").parse().ok()?;
    let raw = (sign * raw)
        .checked_mul(by)?
        .checked_add(add.checked_mul(scale)?)?;
    let sign = if raw < 0 { "-" } else { "" };
    let (whole, rest) = (raw.abs() / scale, raw.abs() % scale);
    if part.is_empty() {
        return Some(format!("{sign}{whole}"));
    }
    Some(format!("{sign}{whole}.{rest:0width$}", width = part.len()))
}

/// What `{m.<ask>}` stands for: a material's value, or one times a whole
/// number, plus or minus a whole number (`rank`, `rank+12`, `slow*18`,
/// `worth*7+115`), in that order and with no spaces. After a `>` comes the least it may
/// be, a whole number or a value (`rank+11>35`, `rank+1>lump`).
fn sum(ask: &str, info: &MatInfo) -> Option<String> {
    if let Some((ask, least)) = ask.split_once('>') {
        let own = sum(ask, info)?;
        let least = info.vars.get(least).map_or(least, String::as_str);
        let [a, b] = [own.parse::<i64>().ok()?, least.parse().ok()?];
        return Some(a.max(b).to_string());
    }
    let end = ask.find(['*', '+', '-']).unwrap_or(ask.len());
    let (var, rest) = ask.split_at(end);
    let value = info.vars.get(var)?;
    if rest.is_empty() {
        return Some(value.clone());
    }
    let (by, rest) = match rest.strip_prefix('*') {
        Some(rest) => {
            let end = rest.find(['+', '-']).unwrap_or(rest.len());
            (rest[..end].parse().ok()?, &rest[end..])
        }
        None => (1, rest),
    };
    let add = if rest.is_empty() {
        0
    } else {
        rest.parse().ok()?
    };
    times_plus(value, by, add)
}

/// `template` filled for `material`; or the `{m.<var>}` that can't be: the
/// material lacks the value, or it is no number to reckon with.
pub fn fill(template: &str, material: &str, info: &MatInfo) -> Result<String, String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let close = rest.find('}').unwrap_or(0);
        let inner = &rest[1..close.max(1)];
        if close > 0 && inner == "m" {
            out.push_str(material);
        } else if close > 0 && inner == "M" {
            out.push_str(&info.display);
        } else if let (true, Some(var)) = (close > 0, inner.strip_prefix("m.")) {
            out.push_str(&sum(var, info).ok_or_else(|| var.to_owned())?);
        } else {
            out.push('{');
            rest = &rest[1..];
            continue;
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The text of a plain string token, without its quotes.
fn unquote<'a>(text: &'a str, t: &Tok) -> &'a str {
    text.get(t.start + 1..t.end.saturating_sub(1)).unwrap_or("")
}

/// A template row: its id as written, its materials and its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    /// The list it is in (`items`).
    pub field: String,
    /// Its id with placeholders (`log_{m}`).
    pub id: String,
    /// The materials it is written over.
    pub materials: Vec<String>,
    /// Its first line.
    pub line: u32,
}

/// Where one copy of a template row lies in the expanded text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopySpan {
    /// The template's first line, which every copy is written on.
    pub line: u32,
    /// Its first and last column (counted in characters from 1).
    pub columns: (u32, u32),
    /// Its material.
    pub material: String,
}

/// A file's text with its template rows expanded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expanded {
    /// The text, every line where it was.
    pub text: String,
    /// The copies made, for naming the material of a problem in one.
    pub copies: Vec<CopySpan>,
    /// The template rows.
    pub templates: Vec<Template>,
    /// Problems: a line and what is wrong.
    pub errors: Vec<(u32, String)>,
}

impl Expanded {
    /// The material of the copy at `line` and `column`, if one is there.
    #[must_use]
    pub fn material_at(&self, line: u32, column: u32) -> Option<&str> {
        self.copies
            .iter()
            .find(|c| c.line == line && (c.columns.0..=c.columns.1).contains(&column))
            .map(|c| c.material.as_str())
    }
}

/// The parts of a template row: its id token, and its `over` list's
/// opening and closing tokens with the materials between.
struct Parts {
    id: Option<usize>,
    over: Option<(usize, usize, Vec<String>)>,
}

fn parts(text: &str, toks: &[Tok], e: &Element) -> Parts {
    let mut parts = Parts {
        id: None,
        over: None,
    };
    let mut depth = 0usize;
    let mut i = e.first;
    while i <= e.last {
        let t = toks[i];
        match t.kind {
            Tk::Open(_) => depth += 1,
            Tk::Close => depth = depth.saturating_sub(1),
            Tk::Word if depth == 1 && toks.get(i + 1).is_some_and(|n| n.kind == Tk::Colon) => {
                let name = &text[t.start..t.end];
                let value = toks.get(i + 2).copied();
                if name == "id" && value.is_some_and(|v| v.kind == Tk::Str) {
                    parts.id = Some(i + 2);
                } else if name == "over" && value.is_some_and(|v| v.kind == Tk::Open(b'[')) {
                    let open = i + 2;
                    let close = (open..=e.last)
                        .find(|&j| toks[j].kind == Tk::Close)
                        .unwrap_or(e.last);
                    let materials = toks[open..close]
                        .iter()
                        .filter(|t| t.kind == Tk::Str)
                        .map(|t| unquote(text, t).to_owned())
                        .collect();
                    parts.over = Some((open, close, materials));
                    i = close;
                }
            }
            _ => {}
        }
        i += 1;
    }
    parts
}

/// Characters since the last line break of `out`.
fn column_after(out: &str) -> u32 {
    let since = out.rfind('\n').map_or(out, |at| &out[at + 1..]);
    u32::try_from(since.chars().count()).unwrap_or(u32::MAX)
}

/// One copy of the row `e` for `material`: on one line, its strings
/// filled; or the `{m.<var>}` it lacks.
fn copy(
    text: &str,
    toks: &[Tok],
    e: &Element,
    over: (usize, usize),
    material: &str,
    info: &MatInfo,
) -> Result<String, String> {
    let mut out = String::new();
    let mut i = e.first;
    while i <= e.last {
        let t = toks[i];
        if i > e.first && toks[i - 1].end < t.start {
            out.push(' ');
        }
        if i == over.0 {
            out.push_str("[\"");
            out.push_str(material);
            out.push_str("\"]");
            i = over.1 + 1;
            continue;
        }
        let piece = &text[t.start..t.end];
        if t.kind == Tk::Str {
            out.push_str(
                &fill(piece, material, info)?
                    .replace('\n', "\\n")
                    .replace('\r', ""),
            );
        } else {
            out.push_str(piece);
        }
        i += 1;
    }
    Ok(out)
}

/// `text` with every template row written out once per material of its
/// `over` list (`mats` holds them all).
#[must_use]
pub fn expand_rows(text: &str, mats: &Mats) -> Expanded {
    let toks = tokens(text);
    let mut ex = Expanded::default();
    let mut cursor = 0;
    for e in elements(text, &toks) {
        let p = parts(text, &toks, &e);
        let Some((open, close, materials)) = p.over else {
            continue;
        };
        let (start, end) = (toks[e.first].start, toks[e.last].end);
        let line = toks[e.first].line;
        let id =
            p.id.map_or_else(String::new, |i| unquote(text, &toks[i]).to_owned());
        ex.text.push_str(&text[cursor..start]);
        let mut written = 0;
        // A file with a template problem isn't parsed (`Content::build`), so
        // a row with no copy written needs no stand-in.
        for material in &materials {
            let Some(info) = mats.get(material) else {
                ex.errors
                    .push((line, format!("template `{id}`: no material `{material}`")));
                continue;
            };
            match copy(text, &toks, &e, (open, close), material, info) {
                Ok(row) => {
                    if written > 0 {
                        ex.text.push_str(", ");
                    }
                    let first = column_after(&ex.text) + 1;
                    ex.text.push_str(&row);
                    ex.copies.push(CopySpan {
                        line,
                        columns: (first, column_after(&ex.text)),
                        material: material.clone(),
                    });
                    written += 1;
                }
                Err(var) => ex.errors.push((
                    line,
                    format!(
                        "template `{id}`: material `{material}` has no `{var}` for `{{m.{var}}}`"
                    ),
                )),
            }
        }
        let breaks = text[start..end].matches('\n').count();
        ex.text.push_str(&"\n".repeat(breaks));
        cursor = end;
        ex.templates.push(Template {
            field: e.field,
            id,
            materials,
            line,
        });
    }
    ex.text.push_str(&text[cursor..]);
    ex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mats() -> Mats {
        let oak = MatInfo {
            vars: [("tier_req".to_owned(), "10".to_owned())].into(),
            display: "Oak".into(),
        };
        let birch = MatInfo {
            vars: [("tier_req".to_owned(), "0".to_owned())].into(),
            display: "Birch".into(),
        };
        [("oak".to_owned(), oak), ("birch".to_owned(), birch)].into()
    }

    #[test]
    fn fills_id_vars_and_display() {
        let m = mats();
        assert_eq!(fill("log_{m}", "oak", &m["oak"]), Ok("log_oak".into()));
        assert_eq!(fill("{M} log", "oak", &m["oak"]), Ok("Oak log".into()));
        assert_eq!(fill("{m.tier_req}", "oak", &m["oak"]), Ok("10".into()));
        assert_eq!(
            fill("{game} {x}", "oak", &m["oak"]),
            Ok("{game} {x}".into())
        );
        assert_eq!(fill("{m.nope}", "oak", &m["oak"]), Err("nope".into()));
        assert!(is_template("a_{m}") && is_template("{M}") && !is_template("{game}"));
    }

    #[test]
    fn sums_reckon_on_a_materials_numbers() {
        let info = MatInfo {
            vars: [
                ("rank", "20"),
                ("slow", "1.25"),
                ("cold", "-3"),
                ("name", "iron"),
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .into(),
            display: String::new(),
        };
        let filled = |t: &str| fill(t, "iron", &info);
        assert_eq!(filled("{m.rank+12}"), Ok("32".into()));
        assert_eq!(filled("{m.rank*7+115}c"), Ok("255c".into()));
        assert_eq!(filled("{m.rank-25}"), Ok("-5".into()));
        assert_eq!(filled("{m.slow*18}s"), Ok("22.50s".into()));
        assert_eq!(filled("{m.slow*2-3}"), Ok("-0.50".into()));
        assert_eq!(filled("{m.cold*2+1}"), Ok("-5".into()));
        assert_eq!(filled("{m.rank+1>35}"), Ok("35".into()));
        assert_eq!(filled("{m.rank+16>35}"), Ok("36".into()));
        assert_eq!(filled("{m.cold+1>rank}"), Ok("20".into()));
        for bad in [
            "name+1",
            "rank+",
            "rank*x",
            "rank+1*2",
            "none+1",
            "rank**2",
            "rank>none",
            "slow>1",
        ] {
            assert_eq!(filled(&format!("{{m.{bad}}}")), Err(bad.into()));
        }
    }

    #[test]
    fn rows_expand_per_material_and_keep_their_lines() {
        let text = "(items: [\n  (id: \"shaft\"),\n  (id: \"log_{m}\", over: [\"birch\", \"oak\"],\n   // a comment\n   req: \"{m.tier_req}\"),\n  (id: \"after\"),\n])\n";
        let ex = expand_rows(text, &mats());
        assert_eq!(ex.errors, []);
        assert_eq!(ex.text.lines().count(), text.lines().count());
        let third = ex.text.lines().nth(2).unwrap_or_default();
        assert!(
            third.contains(r#"(id: "log_birch", over: ["birch"], req: "0")"#),
            "{third}"
        );
        assert!(
            third.contains(r#"(id: "log_oak", over: ["oak"], req: "10")"#),
            "{third}"
        );
        assert_eq!(
            super::super::scan::row_lines(&ex.text)["items"],
            [2, 3, 3, 6]
        );
        assert_eq!(ex.templates[0].id, "log_{m}");
        assert_eq!(ex.templates[0].materials, ["birch", "oak"]);
        let oak = &ex.copies[1];
        assert_eq!(ex.material_at(3, oak.columns.0 + 2), Some("oak"));
        assert_eq!(ex.material_at(3, 1), None);
    }

    #[test]
    fn a_missing_material_or_var_is_named() {
        let text = "(items: [(id: \"x_{m}\", over: [\"elm\", \"oak\"], v: \"{m.size}\")])";
        let ex = expand_rows(text, &mats());
        assert_eq!(ex.errors.len(), 2, "{:?}", ex.errors);
        assert!(ex.errors[0].1.contains("no material `elm`"));
        assert!(ex.errors[1].1.contains("`oak` has no `size`"));
    }
}
