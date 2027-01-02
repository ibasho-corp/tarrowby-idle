//! Cross-kind checks of the built content (`docs/architecture.md` §11.3
//! #5-#7): the skill tree's cycles, curves that must not turn back,
//! reachability (pages with no skill among it), text keys and the
//! forbidden words. A row's own shape is checked
//! by its kind's `resolve`. Filled by ticket 0203 and grown by each kind's
//! ticket: each kind's checks are one call line in [`all`].

use std::collections::{BTreeMap, BTreeSet};

use super::cx::{Cx, Origin};
use super::kinds::action::{ActionDef, ActionKind, Input};
use super::kinds::casket::VeinDef;
use super::kinds::shop::Give;
use super::kinds::skill::SkillKind;
use super::load::Raws;
use super::opens::{self, Opener};
use super::{BuildOptions, Content};
use crate::ids::{ItemId, TagId};
use crate::rarity::{pass, sure};
use crate::state::ImproveStep;
use crate::units::Pts;

/// Every check, in order.
pub fn all(
    content: &Content,
    raws: &Raws,
    text_at: &BTreeMap<String, Origin>,
    options: &BuildOptions,
    cx: &mut Cx,
) {
    skill_tree(content, raws, cx);
    curves(content, raws, cx);
    practice(content, raws, options, cx);
    reachable(content, raws, options, cx);
    parts_first(content, raws, options, cx);
    better_later(content, raws, options, cx);
    builds(content, raws, cx);
    serving(content, raws, cx);
    wares(content, raws, cx);
    entries(content, raws, cx);
    sets(content, raws, cx);
    sures(content, raws, cx);
    seams(content, raws, cx);
    text_keys(content, raws, cx);
    deny(content, raws, text_at, options, cx);
}

/// No skill is its own ancestor.
fn skill_tree(content: &Content, raws: &Raws, cx: &mut Cx) {
    for (id, _) in content.skills.iter() {
        let mut at = content.skills.get(id).parent;
        let mut seen = BTreeSet::from([id]);
        while let Some(parent) = at {
            if !seen.insert(parent) {
                // Report a cycle once, at its smallest member.
                if parent == id && seen.iter().next() == Some(&id) {
                    let row = &raws.skills[usize::from(id.0)];
                    let message = format!(
                        "skill `{}` is its own ancestor: its parents go round",
                        row.raw.id
                    );
                    cx.error(&row.at, Some("parent"), message);
                }
                break;
            }
            at = content.skills.get(parent).parent;
        }
    }
}

/// The curves declared monotonic never turn back.
fn curves(content: &Content, raws: &Raws, cx: &mut Cx) {
    let Some(row) = raws.tuning.iter().find(|r| r.raw.name() == "Core") else {
        return;
    };
    for (name, ok) in content.tuning.core.monotonic() {
        if !ok {
            let message = format!("curve `{name}` must only rise or only fall");
            cx.error(&row.at, Some(name), message);
        }
    }
}

/// Each kind of tool that practice is worth something with is one of an item's: else it
/// would give nothing, without a word. The public stand-ins lack some.
fn practice(content: &Content, raws: &Raws, options: &BuildOptions, cx: &mut Cx) {
    let Some(row) = raws.tuning.iter().find(|r| r.raw.name() == "Core") else {
        return;
    };
    let kinds = content
        .tuning
        .core
        .tool_practice
        .iter()
        .map(|own| &own.kind);
    for kind in kinds.filter(|kind| content.tool_kinds.get(kind).is_none()) {
        let message = format!("`tool_practice`: no item is a tool of the kind `{kind}`");
        soft(cx, options, &row.at, Some(&format!("\"{kind}\"")), message);
    }
}

/// Every piece of armour names a set the tuning has.
fn sets(content: &Content, raws: &Raws, cx: &mut Cx) {
    let known = &content.tuning.combat.sets;
    for (id, item) in content.items.iter() {
        let armour = item.equip.as_ref().and_then(|e| e.armour.as_ref());
        let Some(set) = armour.and_then(|a| a.set.as_ref()) else {
            continue;
        };
        if known.iter().all(|s| s.id != *set) {
            let at = &raws.items[usize::from(id.0)].at;
            let quoted = format!("\"{set}\"");
            cx.error(at, Some(&quoted), format!("no set of armour `{set}`"));
        }
    }
}

/// A problem that only warns on the public stand-ins.
fn soft(cx: &mut Cx, options: &BuildOptions, at: &Origin, near: Option<&str>, message: String) {
    let e = cx.problem(at, near, message);
    if options.strict {
        cx.errors.push(e);
    } else {
        cx.warnings.push(e.as_warning());
    }
}

/// Every vein is of a rock face, what is searched for has veins, and a trail ends at
/// what stacks.
fn veins(content: &Content, raws: &Raws, cx: &mut Cx) {
    for (id, a) in content.actions.iter() {
        let at = &raws.actions[usize::from(id.0)].at;
        let faceless = |v: &VeinDef| content.actions.get(v.of).face.is_none();
        if a.vein.as_ref().is_some_and(faceless) {
            let message = format!("action `{}`: its `vein` is `of` no rock `face`", a.id);
            cx.error(at, Some("vein"), message);
        }
        if a.seeks
            .is_some_and(|m| content.actions.get(m).vein.is_none())
        {
            let message = format!("action `{}` `seeks` what has no `vein`", a.id);
            cx.error(at, Some("seeks"), message);
        }
        if let Some((_, leaves, _)) = a.trail
            && !content.items.get(leaves).stack
        {
            let message = format!("action `{}`: what its `trail` ends at must stack", a.id);
            cx.error(at, Some("trail"), message);
        }
    }
}

/// Whether `had` has an item of `tag`.
fn has_one(content: &Content, had: &BTreeSet<ItemId>, tag: TagId) -> bool {
    let items = content.items_with_tag.get(&tag);
    items.is_some_and(|all| all.iter().any(|i| had.contains(i)))
}

/// Every input can be had, every `Main` skill of the phase has an action,
/// every page hosts a skill (the character's shows them all).
fn reachable(content: &Content, raws: &Raws, options: &BuildOptions, cx: &mut Cx) {
    veins(content, raws, cx);
    let mut had: BTreeSet<ItemId> = BTreeSet::new();
    for (_, a) in content.actions.iter() {
        had.extend(a.outputs.iter().map(|o| o.item));
        had.extend(
            a.tree
                .iter()
                .flat_map(|t| t.heart.into_iter().chain([t.log]))
                .chain(a.tree.iter().filter_map(|t| t.clear).map(|(item, _)| item)),
        );
        had.extend(a.trail.map(|(_, leaves, _)| leaves));
    }
    for (_, l) in content.loot.iter() {
        had.extend(l.entries.iter().chain(&l.always).map(|r| r.item));
    }
    for (_, s) in content.shops.iter() {
        had.extend(s.offers.iter().filter_map(|o| match o.give {
            Give::Item { item, .. } => Some(item),
            _ => None,
        }));
    }
    had.extend(content.crops.iter().map(|(_, c)| c.item));
    had.extend(content.creatures.iter().filter_map(|(_, c)| c.corpse));
    let start = &content.tuning.start;
    had.extend(
        start
            .bank
            .iter()
            .map(|b| b.0)
            .chain(start.tools.iter().chain(&start.worn).map(|t| t.0)),
    );
    let tagged = |tag: TagId| has_one(content, &had, tag);
    for (id, a) in content.actions.iter() {
        let at = &raws.actions[usize::from(id.0)].at;
        for input in &a.inputs {
            let (ok, name) = match input {
                Input::Item { item, .. } => {
                    (had.contains(item), content.items.get(*item).id.clone())
                }
                Input::Tag { tag, .. } => (tagged(*tag), content.tags.name(*tag).to_owned()),
            };
            if !ok {
                let message = format!("action `{}` needs `{name}`, which nothing gives", a.id);
                let quoted = format!("\"{name}\"");
                soft(cx, options, at, Some(&quoted), message);
            }
        }
    }
    parts(content, raws, options, &had, cx);
    upgrades(content, raws, options, &had, cx);
    hosted(content, raws, options, cx);
}

/// Every material and tool an upgrade profile uses can be had.
fn upgrades(
    content: &Content,
    raws: &Raws,
    options: &BuildOptions,
    had: &BTreeSet<ItemId>,
    cx: &mut Cx,
) {
    let tagged = |tag: TagId| has_one(content, had, tag);
    for (id, profile) in content.improve.iter() {
        let at = &raws.improve[usize::from(id.0)].at;
        let steps = profile.steps.iter().map(|s| s.uses);
        for uses in steps.chain([ImproveStep::Material(profile.restore)]) {
            let (ok, name) = match uses {
                ImproveStep::Material(tag) => (tagged(tag), content.tags.name(tag)),
                ImproveStep::Tool(kind) => {
                    let of_kind = |i: &ItemId| {
                        let tool = content.items.get(*i).tool.as_ref();
                        tool.is_some_and(|t| t.kind == kind)
                    };
                    (had.iter().any(of_kind), content.tool_kinds.name(kind))
                }
                // The action's, looked at above.
                ImproveStep::Inputs => continue,
            };
            if !ok {
                let message = format!(
                    "profile `{}` needs `{name}`, which nothing gives",
                    profile.id
                );
                soft(cx, options, at, Some(&format!("\"{name}\"")), message);
            }
        }
    }
}

/// Every `Main` skill of the phase has an action, and every page hosts a skill.
fn hosted(content: &Content, raws: &Raws, options: &BuildOptions, cx: &mut Cx) {
    for (id, s) in content.skills.iter() {
        let has_action = content.actions_of_skill.contains_key(&id);
        if s.kind == SkillKind::Main && s.phase <= options.phase && !has_action {
            let message = format!("skill `{}` has no action yet", s.id);
            soft(
                cx,
                options,
                &raws.skills[usize::from(id.0)].at,
                None,
                message,
            );
        }
    }
    for (id, p) in content.pages.iter() {
        if p.hosts.is_empty() && !p.layout.of_things() {
            let message = format!("page `{}` hosts no skill", p.id);
            soft(
                cx,
                options,
                &raws.pages[usize::from(id.0)].at,
                None,
                message,
            );
        }
    }
}

/// Nothing opens before what it needs ([`opens::early`]).
fn parts_first(content: &Content, raws: &Raws, options: &BuildOptions, cx: &mut Cx) {
    for early in opens::early(content) {
        let (what, id, at) = match early.by {
            Opener::Work(id) => {
                let at = &raws.actions[usize::from(id.0)].at;
                ("action", &content.actions.get(id).id, at)
            }
            Opener::Crop(id) => {
                let at = &raws.crops[usize::from(id.0)].at;
                ("crop", &content.crops.get(id).id, at)
            }
        };
        let [opens, had] = [early.at, early.part_at].map(Pts::whole);
        let part = &early.part;
        let message =
            format!("{what} `{id}` opens at {opens}, before its `{part}`, had from {had}");
        soft(cx, options, at, Some(&format!("\"{part}\"")), message);
    }
}

/// The same work in a material of a higher tier opens no earlier.
fn better_later(content: &Content, raws: &Raws, options: &BuildOptions, cx: &mut Cx) {
    // The copies of a template are all written on its line.
    let mut templates: BTreeMap<(usize, u32), Vec<_>> = BTreeMap::new();
    for (row, (_, def)) in raws.actions.iter().zip(content.actions.iter()) {
        let material = row.at.material.as_ref();
        if let Some((_, m)) = material.and_then(|m| content.materials.find(m)) {
            let copies = templates.entry((row.at.file, row.at.line)).or_default();
            copies.push((m.tier, opens::own(def), def, &row.at));
        }
    }
    for copies in templates.values() {
        for (tier, level, def, at) in copies {
            let better = copies.iter().filter(|(t, l, ..)| t > tier && l < level);
            for (_, early, other, _) in better {
                let (id, other) = (&def.id, &other.id);
                let [level, early] = [level, early].map(|l| l.whole());
                let message = format!(
                    "action `{id}` opens at {level}, after `{other}` of a better material, at {early}"
                );
                soft(cx, options, at, None, message);
            }
        }
    }
}

/// Every `Build` sets pieces of a project or lays one grade of one road, and
/// what lays a road is a `Build` that takes something.
fn builds(content: &Content, raws: &Raws, cx: &mut Cx) {
    let mut lays: BTreeSet<crate::ids::ActionId> = BTreeSet::new();
    for (id, road) in content.roads.iter() {
        let at = &raws.roads[usize::from(id.0)].at;
        // With no action at all, the missing name is the problem told.
        let known = |lay: crate::ids::ActionId| lay.0 < content.actions.len();
        for grade in road.grades.iter().filter(|g| known(g.lay)) {
            let def = content.actions.get(grade.lay);
            let fits = def.kind == ActionKind::Build && def.project.is_none();
            if !fits || def.inputs.is_empty() || !lays.insert(grade.lay) {
                let message = format!(
                    "road `{}`: `{}` must be a `Build` with `inputs`, for this grade alone",
                    road.id, def.id
                );
                cx.error(at, Some(&format!("\"{}\"", def.id)), message);
            }
        }
    }
    for (id, def) in content.actions.iter() {
        if def.kind == ActionKind::Build && def.project.is_none() && !lays.contains(&id) {
            let at = &raws.actions[usize::from(id.0)].at;
            let message = format!("action `{}` builds nothing: no project, no road", def.id);
            cx.error(at, None, message);
        }
    }
}

/// A station that serves one tab alone names one with work of its skills.
fn serving(content: &Content, raws: &Raws, cx: &mut Cx) {
    for (id, def) in content.projects.iter() {
        let Some(station) = def.station.as_ref().filter(|s| s.serves_tab.is_some()) else {
            continue;
        };
        if !content.actions.iter().any(|(_, a)| station.serves(a)) {
            let at = &raws.projects[usize::from(id.0)].at;
            let message = format!("project `{}`: `serves_tab` has none of its work", def.id);
            cx.error(at, Some("serves_tab"), message);
        }
    }
}

/// A ware is of work that makes something, stacks, and is neither used up nor
/// made by that work.
fn wares(content: &Content, raws: &Raws, cx: &mut Cx) {
    let known = |ware: &ItemId| ware.0 < content.items.len();
    for (id, def) in content.actions.iter() {
        let Some(ware) = def.ware.filter(known) else {
            continue;
        };
        let used = def.inputs.iter().any(|input| match input {
            Input::Item { item, .. } => *item == ware,
            Input::Tag { tag, .. } => content
                .items_with_tag
                .get(tag)
                .is_some_and(|all| all.contains(&ware)),
        });
        let wrong = if !matches!(def.kind, ActionKind::Make | ActionKind::Burn) {
            "only a `Make` or a `Burn` has one"
        } else if !content.items.get(ware).stack {
            "it must stack"
        } else if used {
            "it can't be an input too"
        } else if def.outputs.iter().any(|out| out.item == ware) {
            "it can't be made with itself"
        } else {
            continue;
        };
        let at = &raws.actions[usize::from(id.0)].at;
        let name = &content.items.get(ware).id;
        let message = format!("action `{}` has the ware `{name}`: {wrong}", def.id);
        cx.error(at, Some("ware"), message);
    }
}

/// The work of one entry is the same on other materials: of one skill, on one tab, each
/// from an item of its own first and making one thing. The entry has its words.
fn entries(content: &Content, raws: &Raws, cx: &mut Cx) {
    let mut firsts: BTreeMap<&str, &ActionDef> = BTreeMap::new();
    for (id, def) in content.actions.iter() {
        let Some(entry) = &def.one_of else {
            continue;
        };
        let first = *firsts.entry(entry).or_insert(def);
        let words = [format!("entry.{entry}"), format!("entry.{entry}.pick")];
        let wrong = if (first.skill, &first.tab) != (def.skill, &def.tab) {
            format!("`{}` is of another skill or tab", first.id)
        } else if !matches!(def.inputs.first(), Some(Input::Item { .. })) {
            "its first input must be an `Item`".to_owned()
        } else if def.outputs.len() != 1 {
            "it must make one thing".to_owned()
        } else if let Some(key) = words.iter().find(|key| !content.text.contains_key(*key)) {
            format!("no text `{key}`")
        } else {
            continue;
        };
        let at = &raws.actions[usize::from(id.0)].at;
        let message = format!("action `{}` is one of `{entry}`: {wrong}", def.id);
        cx.error(at, Some("one_of"), message);
    }
}

/// A sure material stacks, is not of a kind it stands for, is named by no recipe and
/// brought by none but its own rule, and some recipe that makes a single thing takes
/// each kind it stands for.
fn sures(content: &Content, raws: &Raws, cx: &mut Cx) {
    for (id, def) in content.items.iter() {
        if def.sure_for.is_empty() {
            continue;
        }
        let at = &raws.items[usize::from(id.0)].at;
        let mut wrong = |why: &str| {
            let message = format!("`{}` has a `sure_for`: {why}", def.id);
            cx.error(at, Some("sure_for"), message);
        };
        if !def.stack {
            wrong("it must stack");
        }
        let work = || content.actions.iter().map(|(_, action)| action);
        for tag in &def.sure_for {
            let name = content.tags.name(*tag);
            if def.tags.contains(tag) {
                wrong(&format!("it can't be a `{name}` itself"));
            }
            let of_it = |input: &Input| match input {
                Input::Item { item, .. } => content.items.get(*item).tags.contains(tag),
                Input::Tag { tag: own, .. } => own == tag,
            };
            let mut ones = work().filter(|action| sure::makes_one(content, action));
            if name == pass::FUEL || !ones.any(|action| action.inputs.iter().any(of_it)) {
                wrong(&format!("no recipe for a single thing is made of `{name}`"));
            }
        }
        let named = |input: &Input| matches!(input, Input::Item { item, .. } if *item == id);
        if work().any(|action| action.inputs.iter().any(named)) {
            wrong("no recipe can name it");
        }
        let mut tables = content
            .loot
            .iter()
            .flat_map(|(_, t)| t.entries.iter().chain(&t.always));
        let brought = work().any(|action| action.outputs.iter().any(|out| out.item == id))
            || tables.any(|row| row.item == id)
            || content.crops.iter().any(|(_, crop)| crop.item == id);
        if brought {
            wrong("no work, crop or table can give it, which would give a common one");
        }
    }
}

/// What a pure seam or an ancient tree brings by chance is a sure material: it can come with
/// a full bank, as rare units take no slot.
fn seams(content: &Content, raws: &Raws, cx: &mut Cx) {
    let trees = content.actions.iter().filter_map(|(_, a)| a.tree.as_ref());
    let clear: BTreeSet<_> = trees.filter_map(|t| t.clear).map(|(id, _)| id).collect();
    let lump = content.tuning.seams.item.map(|id| (id, "pure seams"));
    let all = clear
        .into_iter()
        .map(|id| (id, "ancient trees"))
        .chain(lump);
    for (id, from) in all.filter(|(id, _)| !sure::is_sure(content, *id)) {
        let at = &raws.items[usize::from(id.0)].at;
        let message = format!(
            "`{}` comes from {from}, and needs a `sure_for`",
            content.items.get(id).id
        );
        cx.error(at, Some("id"), message);
    }
}

/// Every input of a project's parts can be had.
fn parts(
    content: &Content,
    raws: &Raws,
    options: &BuildOptions,
    had: &BTreeSet<ItemId>,
    cx: &mut Cx,
) {
    for (id, project) in content.projects.iter() {
        let at = &raws.projects[usize::from(id.0)].at;
        for input in project.parts.iter().flat_map(|p| &p.inputs) {
            let (ok, name) = match input {
                Input::Item { item, .. } => (had.contains(item), &content.items.get(*item).id),
                Input::Tag { tag, .. } => {
                    let items = content.items_with_tag.get(tag);
                    let ok = items.is_some_and(|all| all.iter().any(|i| had.contains(i)));
                    (ok, &content.tags.name(*tag).to_owned())
                }
            };
            if !ok {
                let message = format!(
                    "project `{}` needs `{name}`, which nothing gives",
                    project.id
                );
                let quoted = format!("\"{name}\"");
                soft(cx, options, at, Some(&quoted), message);
            }
        }
    }
}

/// Every row's derived text key is in the text.
fn text_keys(content: &Content, raws: &Raws, cx: &mut Cx) {
    for (id, profile) in content.improve.iter() {
        for step in &profile.steps {
            let key = format!("step.{}", step.id);
            if !content.text.contains_key(&key) {
                let quoted = format!("\"{}\"", step.id);
                let at = &raws.improve[usize::from(id.0)].at;
                cx.error(at, Some(&quoted), format!("no text `{key}`"));
            }
        }
    }
    for (id, project) in content.projects.iter() {
        for part in &project.parts {
            let key = format!("part.{}", part.id);
            if !content.text.contains_key(&key) {
                let quoted = format!("\"{}\"", part.id);
                let at = &raws.projects[usize::from(id.0)].at;
                cx.error(at, Some(&quoted), format!("no text `{key}`"));
            }
        }
    }
    let mut need = |prefix: &str, rows: &mut dyn Iterator<Item = (&str, &Origin)>, suffix: &str| {
        for (id, at) in rows {
            let key = format!("{prefix}.{id}{suffix}");
            if !content.text.contains_key(&key) {
                let quoted = format!("\"{id}\"");
                cx.error(at, Some(&quoted), format!("no text `{key}`"));
            }
        }
    };
    macro_rules! keys {
        ($($prefix:literal $field:ident $($suffix:literal)?;)*) => {
            $(need(
                $prefix,
                &mut raws.$field.iter().map(|r| (r.raw.id.as_str(), &r.at)),
                concat!("" $(, $suffix)?),
            );)*
        };
    }
    keys! {
        "skill" skills;
        "item" items;
        "item" items ".about";
        "action" actions;
        "page" pages;
        "group" groups;
        "char" chars;
        "material" materials;
        "creature" creatures;
        "area" areas;
        "project" projects;
        "species" species;
        "trait" traits;
        "trait" traits ".about";
        "road" roads;
        "pet" pets;
        "pet" pets ".kind";
        "pet" pets ".about";
        "casket" caskets;
    }
}

/// `term` as it would appear in an id: lower case, `_` for anything else.
fn as_id(term: &str) -> String {
    term.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// No id or text holds a forbidden term (the title, a denied name).
fn deny(
    content: &Content,
    raws: &Raws,
    text_at: &BTreeMap<String, Origin>,
    options: &BuildOptions,
    cx: &mut Cx,
) {
    let terms: Vec<&str> = options
        .forbidden
        .iter()
        .map(String::as_str)
        .filter(|t| !t.trim().is_empty())
        .collect();
    for term in terms {
        let (in_id, in_text) = (as_id(term), term.to_lowercase());
        for (what, id, at) in raws.ids() {
            if id.contains(&in_id) {
                let quoted = format!("\"{id}\"");
                cx.error(
                    at,
                    Some(&quoted),
                    format!("{what} id `{id}` holds the denied name `{term}`"),
                );
            }
        }
        for (key, value) in &content.text {
            if key.to_lowercase().contains(&in_id) || value.to_lowercase().contains(&in_text) {
                let at = text_at.get(key).cloned().unwrap_or_default();
                cx.error(
                    &at,
                    None,
                    format!("text `{key}` holds the denied name `{term}`"),
                );
            }
        }
    }
}
