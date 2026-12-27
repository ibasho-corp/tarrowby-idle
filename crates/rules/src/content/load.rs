//! Reading the files into raw rows: materials first (templates fill from
//! them), then each file expanded and parsed, its rows merged with every
//! other file's by kind, sorted by id and checked (id spelling, one row
//! per id, at most `u16::MAX`), and its text merged with templates filled.

use std::collections::BTreeMap;

use serde::Deserialize;
use shuyi_assets::ContentError;
use shuyi_assets::error::codes;
use shuyi_assets::ron::parse_ron_implicit_some;

use super::ContentFile;
use super::cx::{AllNames, Cx, Origin, Row, Source};
use super::expand::{MatInfo, Mats, Template, expand_rows, fill, is_template};
use super::kinds::{
    action::RawAction, animal::RawSpecies, animal::RawTrait, area::RawArea, casket::RawCasket,
    char::RawChar, creature::RawCreature, creature::RawPrefix, crop::RawCrop, improve::RawImprove,
    item::RawItem, loot::RawLoot, material::RawMaterial, page::RawGroup, page::RawPage,
    pet::RawPet, project::RawProject, road::RawRoad, shop::RawShop, skill::RawSkill,
    track::RawTrack, tuning::RawTuning,
};
use super::pack::{Pack, RawGone, RawRename};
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
            /// The items cut.
            pub gone: Vec<Row<RawGone>>,
        }

        impl Raws {
            /// Takes `pack`'s rows, from file `file`, whose rows start on
            /// `lines` (by field).
            pub fn take(&mut self, file: usize, pack: Pack, lines: &BTreeMap<String, Vec<u32>>) {
                $(take(&mut self.$field, file, pack.$field, lines.get(stringify!($field)));)*
                take(&mut self.tuning, file, pack.tuning, lines.get("tuning"));
                take(&mut self.renames, file, pack.renames, lines.get("renames"));
                take(&mut self.gone, file, pack.gone, lines.get("gone"));
            }

            /// Sorts each kind by id, refusing bad and repeated ids.
            pub fn finish(&mut self, cx: &mut Cx) {
                $(sort_rows(&mut self.$field, $what, cx);)*
                for row in &mut self.items {
                    row.at.material = row.raw.over.first().cloned();
                }
                for row in &mut self.actions {
                    row.at.material = row.raw.over.first().cloned();
                }
                for row in &mut self.loot {
                    row.at.material = row.raw.over.first().cloned();
                }
            }

            /// Every kind's ids.
            #[must_use]
            pub fn names(&self) -> AllNames {
                let items = &self.items;
                AllNames {
                    $($field: Names::new(self.$field.iter().map(|r| r.raw.id.clone())),)*
                    tags: Names::new(items.iter().flat_map(|r| r.raw.tags.iter().chain(&r.raw.asked).cloned())),
                    tool_kinds: Names::new(
                        items.iter().filter_map(|r| r.raw.tool.as_ref().map(|t| t.kind.clone())),
                    ),
                    slots: Names::new(
                        items.iter().filter_map(|r| r.raw.equip.as_ref()).flat_map(|e| std::iter::once(e.slot.clone()).chain(e.also.clone())),
                    ),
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
    items: RawItem, "item";
    actions: RawAction, "action";
    improve: RawImprove, "improve profile";
    loot: RawLoot, "loot table";
    creatures: RawCreature, "creature";
    areas: RawArea, "area";
    prefixes: RawPrefix, "prefix";
    shops: RawShop, "shop";
    projects: RawProject, "project";
    roads: RawRoad, "road";
    pets: RawPet, "pet";
    tracks: RawTrack, "track";
    crops: RawCrop, "crop";
    species: RawSpecies, "species";
    traits: RawTrait, "trait";
    caskets: RawCasket, "casket";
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

/// What a file holds for the templates: its materials and its text, read
/// past everything else.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ForTemplates {
    materials: Option<Vec<RawMaterial>>,
    text: Option<BTreeMap<String, String>>,
}

/// Every material of `files`, with what templates fill from each. A file
/// that doesn't parse gives none here: its problem is reported when it is
/// read whole.
#[must_use]
pub fn materials(files: &[ContentFile<'_>]) -> Mats {
    let read: Vec<ForTemplates> = files
        .iter()
        .filter_map(|f| parse_ron_implicit_some::<ForTemplates>(f.path, f.text).ok())
        .collect();
    let text: BTreeMap<&str, &str> = read
        .iter()
        .flat_map(|r| r.text.iter().flatten())
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let mut mats = Mats::new();
    for m in read.iter().flat_map(|r| r.materials.iter().flatten()) {
        let key = format!("material.{}", m.id);
        let display = text
            .get(key.as_str())
            .map_or(m.id.as_str(), |t| *t)
            .to_owned();
        mats.entry(m.id.clone()).or_insert(MatInfo {
            vars: m.template_vars(),
            display,
        });
    }
    mats
}

/// Each file's text map, by the file's place in the list.
pub type Texts = Vec<(usize, BTreeMap<String, String>)>;

/// Reads every file into `raws` and `cx.files`, collecting the template
/// rows and each file's text.
pub fn read(
    files: &[ContentFile<'_>],
    mats: &Mats,
    raws: &mut Raws,
    cx: &mut Cx,
) -> (Vec<Template>, Texts) {
    let mut templates = Vec::new();
    let mut texts = Vec::new();
    for (i, f) in files.iter().enumerate() {
        let ex = expand_rows(f.text, mats);
        cx.files.push(Source {
            path: f.path.to_owned(),
            text: ex.text.clone(),
        });
        templates.extend(ex.templates.iter().cloned());
        if !ex.errors.is_empty() {
            for (line, message) in &ex.errors {
                cx.errors
                    .push(ContentError::new(f.path, message.clone()).at(*line, None));
            }
            continue;
        }
        match parse_ron_implicit_some::<Pack>(f.path, &ex.text) {
            Ok(mut pack) => {
                if let Some(text) = pack.text.take() {
                    texts.push((i, text));
                }
                raws.take(i, pack, &row_lines(&ex.text));
            }
            Err(mut e) => {
                if let (Some(line), Some(column)) = (e.line, e.column)
                    && let Some(m) = ex.material_at(line, column)
                {
                    e.message = format!("{} (in the copy for material `{m}`)", e.message);
                }
                cx.errors.push(e);
            }
        }
    }
    (templates, texts)
}

/// The content text of every file, template keys filled over the materials
/// of the template rows they name (`item.log_{m}.about` names `log_{m}`);
/// with each key's origin.
pub fn text(
    texts: Texts,
    templates: &[Template],
    mats: &Mats,
    cx: &mut Cx,
) -> (BTreeMap<String, String>, BTreeMap<String, Origin>) {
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
            let mut filled = Vec::new();
            if is_template(&key) {
                let materials: Vec<&String> = templates
                    .iter()
                    .filter(|t| key.split('.').nth(1) == Some(t.id.as_str()))
                    .flat_map(|t| &t.materials)
                    .collect();
                if materials.is_empty() {
                    cx.error(
                        &at,
                        None,
                        format!("text `{key}`: no template row has the id it names"),
                    );
                }
                for m in materials {
                    let info = mats.get(m.as_str()).cloned().unwrap_or_default();
                    match (fill(&key, m, &info), fill(&value, m, &info)) {
                        (Ok(k), Ok(v)) => filled.push((k, v, Some(m.clone()))),
                        (Err(var), _) | (_, Err(var)) => cx.error(
                            &at,
                            None,
                            format!("text `{key}`: material `{m}` has no `{var}`"),
                        ),
                    }
                }
            } else if is_template(&value) {
                cx.error(
                    &at,
                    None,
                    format!("text `{key}` fills a material but its key has no `{{m}}`"),
                );
            } else {
                filled.push((key, value, None));
            }
            for (key, value, material) in filled {
                let here = Origin {
                    material,
                    ..at.clone()
                };
                if let Some(first) = at_of.get(&key) {
                    let path = cx.files.get(first.file).map_or("", |f| f.path.as_str());
                    let message = format!("text `{key}` again (first at {path}:{})", first.line);
                    let e = cx.problem(&here, None, message).with_code(codes::DUPLICATE);
                    cx.errors.push(e);
                    continue;
                }
                at_of.insert(key.clone(), here);
                out.insert(key, value);
            }
        }
    }
    (out, at_of)
}
