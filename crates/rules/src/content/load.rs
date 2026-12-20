//! Reading the files into raw rows: each file parsed, its rows merged with
//! every other file's by kind, sorted by id and checked (id spelling, one
//! row per id, at most `u16::MAX`), and its text merged.

use std::collections::BTreeMap;

use shuyi_assets::error::codes;
use shuyi_assets::ron::parse_ron_implicit_some;

use super::ContentFile;
use super::cx::{AllNames, Cx, Origin, Row, Source};
use super::kinds::{
    char::RawChar, material::RawMaterial, page::RawGroup, page::RawPage, project::RawProject,
    skill::RawSkill, track::RawTrack, tuning::RawTuning,
};
use super::pack::{Pack, RawRename};
use super::scan::row_lines;
use crate::ids::{MAX_ROWS, Names};

/// A row kind with a string id.
pub trait HasId {
    /// Its id.
    fn id(&self) -> &str;
}

/// Declares every row kind with an id: its raw rows in `Raws` and how a
/// pack hands them over.
macro_rules! row_kinds {
    ($($field:ident: $raw:ty, $what:literal;)*) => {
        $(impl HasId for $raw {
            fn id(&self) -> &str {
                &self.id
            }
        })*

        /// Every file's raw rows, by kind; after [`Raws::finish`], each
        /// kind's sorted by id, one per id, so a row's place is its dense id.
        #[derive(Debug, Default)]
        pub struct Raws {
            $(
                #[doc = concat!("The ", $what, " rows.")]
                pub $field: Vec<Row<$raw>>,
            )*
            /// The tuning parts.
            pub tuning: Vec<Row<RawTuning>>,
            /// The renames.
            pub renames: Vec<Row<RawRename>>,
            /// The terms no id or text may hold, and the file that lists each.
            pub deny: Vec<(String, Origin)>,
        }

        impl Raws {
            /// Takes `pack`'s rows, from file `file`, whose rows start on
            /// `lines` (by field).
            pub fn take(&mut self, file: usize, pack: Pack, lines: &BTreeMap<String, Vec<u32>>) {
                $(take(&mut self.$field, file, pack.$field, lines.get(stringify!($field)));)*
                take(&mut self.tuning, file, pack.tuning, lines.get("tuning"));
                take(&mut self.renames, file, pack.renames, lines.get("renames"));
                for (k, term) in pack.deny.into_iter().flatten().enumerate() {
                    let line = lines.get("deny").and_then(|l| l.get(k)).copied().unwrap_or(0);
                    self.deny.push((term, Origin { file, line, material: None }));
                }
            }

            /// Sorts each kind by id, refusing bad and repeated ids.
            pub fn finish(&mut self, cx: &mut Cx) {
                $(sort_rows(&mut self.$field, $what, cx);)*
            }

            /// Every kind's ids.
            #[must_use]
            pub fn names(&self) -> AllNames {
                AllNames {
                    $($field: Names::new(self.$field.iter().map(|r| r.raw.id.clone())),)*
                }
            }

            /// Every row's id with its kind and origin, for checks over all.
            pub fn ids(&self) -> impl Iterator<Item = (&'static str, &str, &Origin)> {
                let out = std::iter::empty();
                $(let out = out.chain(self.$field.iter().map(|r| ($what, r.raw.id.as_str(), &r.at)));)*
                out
            }
        }
    };
}

row_kinds! {
    chars: RawChar, "characteristic";
    groups: RawGroup, "group";
    pages: RawPage, "page";
    skills: RawSkill, "skill";
    materials: RawMaterial, "material";
    projects: RawProject, "project";
    tracks: RawTrack, "track";
}

fn take<T>(to: &mut Vec<Row<T>>, file: usize, rows: Option<Vec<T>>, lines: Option<&Vec<u32>>) {
    for (k, raw) in rows.into_iter().flatten().enumerate() {
        let line = lines.and_then(|l| l.get(k)).copied().unwrap_or(0);
        to.push(Row {
            at: Origin {
                file,
                line,
                material: None,
            },
            raw,
        });
    }
}

/// Whether `id` is spelled as ids are: `[a-z0-9_]+`.
#[must_use]
pub fn good_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn sort_rows<T: HasId>(rows: &mut Vec<Row<T>>, what: &str, cx: &mut Cx) {
    for row in rows.iter() {
        let id = row.raw.id();
        if !good_id(id) {
            let quoted = format!("\"{id}\"");
            let message = format!("{what} id `{id}`: write ids in a-z, 0-9 and _");
            let e = cx.problem(&row.at, Some(&quoted), message);
            cx.errors.push(e.with_code(codes::OUT_OF_RANGE));
        }
    }
    rows.sort_by(|a, b| a.raw.id().cmp(b.raw.id()));
    let mut kept: Vec<Row<T>> = Vec::with_capacity(rows.len());
    for row in rows.drain(..) {
        match kept.last() {
            Some(first) if first.raw.id() == row.raw.id() => {
                let id = row.raw.id();
                let path = cx.files.get(first.at.file).map_or("", |f| f.path.as_str());
                let message = format!("{what} `{id}` again (first at {path}:{})", first.at.line);
                let quoted = format!("\"{id}\"");
                let e = cx.problem(&row.at, Some(&quoted), message);
                cx.errors.push(e.with_code(codes::DUPLICATE));
            }
            _ => kept.push(row),
        }
    }
    if kept.len() > MAX_ROWS {
        let at = kept[MAX_ROWS].at.clone();
        let message = format!("more than {MAX_ROWS} {what} rows");
        let e = cx
            .problem(&at, None, message)
            .with_code(codes::OUT_OF_RANGE);
        cx.errors.push(e);
        kept.truncate(MAX_ROWS);
    }
    *rows = kept;
}

/// Each file's text map, by the file's place in the list.
pub type Texts = Vec<(usize, BTreeMap<String, String>)>;

/// Reads every file into `raws` and `cx.files`, collecting each file's
/// text.
pub fn read(files: &[ContentFile<'_>], raws: &mut Raws, cx: &mut Cx) -> Texts {
    let mut texts = Vec::new();
    for (i, f) in files.iter().enumerate() {
        cx.files.push(Source {
            path: f.path.to_owned(),
            text: f.text.to_owned(),
        });
        match parse_ron_implicit_some::<Pack>(f.path, f.text) {
            Ok(mut pack) => {
                if let Some(text) = pack.text.take() {
                    texts.push((i, text));
                }
                raws.take(i, pack, &row_lines(f.text));
            }
            Err(e) => cx.errors.push(e),
        }
    }
    texts
}

/// The content text of every file, with each key's origin; a key twice is
/// a problem.
pub fn text(texts: Texts, cx: &mut Cx) -> (BTreeMap<String, String>, BTreeMap<String, Origin>) {
    let mut out = BTreeMap::new();
    let mut at_of: BTreeMap<String, Origin> = BTreeMap::new();
    for (file, map) in texts {
        for (key, value) in map {
            let at = Origin {
                file,
                line: 1,
                material: None,
            };
            let quoted = format!("\"{key}\"");
            let line = cx.problem(&at, Some(&quoted), "").line.unwrap_or(1);
            let at = Origin { line, ..at };
            if let Some(first) = at_of.get(&key) {
                let path = cx.files.get(first.file).map_or("", |f| f.path.as_str());
                let message = format!("text `{key}` again (first at {path}:{})", first.line);
                let e = cx.problem(&at, None, message).with_code(codes::DUPLICATE);
                cx.errors.push(e);
                continue;
            }
            at_of.insert(key.clone(), at);
            out.insert(key, value);
        }
    }
    (out, at_of)
}
