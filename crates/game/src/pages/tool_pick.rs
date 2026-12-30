//! Which tool is used, as the player picks it (tickets 0667 and 0668): the
//! window that lists the tools held of a kind, opened by the tool at the head of
//! a page or from the Tools page. It is the list of what may be used
//! ([`super::allow`]) with one of its rows lit: a click on a row picks it. The
//! rule is `rules::gear::pick`.
//!
//! A pick is an item ("Steel hatchet"): the best of it is used, so each item has
//! one row, whatever the number held. The first row gives the choice back to the
//! game.

use std::collections::BTreeMap;

use rules::content::Content;
use rules::gear::{self, ToolPick, Work, best_tool, tool_rank};
use rules::ids::{ActionId, InstanceId, ItemId, SkillId, ToolKind};
use rules::in_use::{self, Role, Thing, works_with};
use rules::settings::SettingCmd;
use rules::{Command, Holding, Ql, Sim};

use super::need::{self, Want};
use super::{best, gear_facts, kit_list, tool_name};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::finds;
use crate::shell::intent::{Intent, ModalOpen, SelectRef};
use crate::skin::ql_band;
use crate::text::Text;
use crate::view::overlay::{AllowRow, AllowView, ModalBody, ModalView};
use crate::view::{ButtonView, IconRef, ScrollView};

/// The window open: which kind of tool, and for whose work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolOpen {
    /// The kind.
    pub kind: ToolKind,
    /// The skill whose work it was opened from, which the window has a button for;
    /// none from the row for all.
    pub skill: Option<SkillId>,
    /// Whether what is picked holds for that skill alone.
    pub own: bool,
    /// The work it was opened from, at the head of its page: then it has the way
    /// to the Tools page.
    pub at: Option<ActionId>,
}

impl ToolOpen {
    /// The skill what is picked holds for; none for all work.
    fn scope(self) -> Option<SkillId> {
        self.skill.filter(|_| self.own)
    }

    /// The work it looks for the best tool for: that it was opened from, or all
    /// that a pick is for.
    fn work(self) -> Work {
        let at = self.at.filter(|_| self.scope().is_some());
        at.map_or_else(|| self.scope().into(), Work::At)
    }
}

/// The name of `skill`.
pub fn skill_name(content: &Content, skill: SkillId, text: &Text<'_>) -> String {
    text.get(&format!("skill.{}", content.skills.get(skill).id))
}

/// The items held that are tools of `kind`: the best of each and how many there
/// are, the best first, as the game ranks them for `work`.
pub fn held(sim: &Sim, kind: ToolKind, work: Work) -> Vec<(ItemId, InstanceId, u64)> {
    let bank = &sim.world.bank.instances;
    let count = |item| bank.of_with(item).map(|(.., n)| n).sum();
    let all = bests(sim, kind, work).into_iter();
    all.map(|(item, id)| (item, id, count(item))).collect()
}

/// Whether a tool of `kind` is held.
pub fn holds(sim: &Sim, kind: ToolKind) -> bool {
    let items = sim.content.uses.tools.get(&kind).map_or(&[][..], |all| all);
    !sim.world.bank.instances.of_items(items).is_empty()
}

/// [`held`] without how many there are: never copy by copy, as each slot of the bank asks
/// in each frame.
fn bests(sim: &Sim, kind: ToolKind, work: Work) -> Vec<(ItemId, InstanceId)> {
    let content = &sim.content;
    let items = content.uses.tools.get(&kind).map_or(&[][..], |all| all);
    let mut all: BTreeMap<ItemId, (Ql, InstanceId)> = BTreeMap::new();
    for (id, held) in sim.world.bank.instances.of_items(items) {
        let rank = tool_rank(content, held, work);
        let own = all.entry(held.item).or_insert((rank, id));
        // The one found first of those as good, as the game picks.
        if rank > own.0 {
            *own = (rank, id);
        }
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|&(_, (rank, id))| (std::cmp::Reverse(rank), id));
    all.into_iter().map(|(item, (_, id))| (item, id)).collect()
}

/// Whether there is anything to pick for a tool of `kind`: two items to pick
/// from, or something picked already.
pub fn choice(sim: &Sim, kind: ToolKind) -> bool {
    let picks = &sim.world.settings.tools;
    let picked = picks.for_all(kind).is_some() || picks.skills(kind).next().is_some();
    picked || bests(sim, kind, Work::All).len() > 1
}

/// The piece of work that stands for that at a page's head: the `nth` way the
/// metals help the work of a skill with a tool of a kind.
pub fn action_of(
    content: &Content,
    (kind, skill, nth): (ToolKind, SkillId, u8),
) -> Option<ActionId> {
    let all = gear::sampled(content, kind, Work::Of(skill));
    let own = || {
        let mut all = content.actions_of_skill.get(&skill)?.iter().copied();
        all.find(|&action| works_with(content, action, kind))
    };
    all.get(usize::from(nth)).copied().or_else(own)
}

/// The window a click on the tool of a skill's work at the head of its page
/// opens: for that skill alone, but where the tool does no other's work.
pub fn at_head(sim: &Sim, of: (ToolKind, SkillId, u8)) -> Option<ToolOpen> {
    let (kind, skill, _) = of;
    // Work of one skill alone is all work, unless a pick is its own.
    let picked = sim.world.settings.tools.own(kind, skill).is_some();
    let own = picked || in_use::works(&sim.content, &Role::Tool(kind)).len() > 1;
    Some(ToolOpen {
        kind,
        skill: own.then_some(skill),
        own,
        at: Some(action_of(&sim.content, of)?),
    })
}

/// What the metal of `item` gives at the work of `open`: at all of what is picked
/// for, and beside it that the work the window was opened from has none of it.
// check-text: not a data name, text keys
fn bonus(content: &Content, item: ItemId, open: ToolOpen, text: &Text<'_>, fmt: &Fmt) -> String {
    let scope = open.scope().into();
    let Some(line) = gear_facts::metal_line(content, item, scope, text, fmt) else {
        return text.get("tools.none");
    };
    let not_here =
        gear::helps_at(content, item, scope) && !gear::helps_at(content, item, open.work());
    if not_here {
        text.ctx().text_with("tools.not_here", &[("line", &line)])
    } else {
        line
    }
}

/// What picking the tool `item` for all work does: the pick, or with a skill that
/// has its own, which it would clear, the window that says so.
pub fn for_all(sim: &Sim, kind: ToolKind, item: ItemId) -> Intent {
    if sim.world.settings.tools.skills(kind).next().is_some() {
        return Intent::Modal(ModalOpen::Tool(ToolOpen {
            kind,
            skill: None,
            own: false,
            at: None,
        }));
    }
    let pick = SettingCmd::Tool {
        kind,
        skill: None,
        pick: Some(ToolPick::Item(item)),
    };
    Intent::Run(Command::Setting(pick))
}

/// The kind of the tool `what` and its item, where all work uses one of another
/// item and picking this one would use it.
pub fn other(sim: &Sim, what: Holding) -> Option<(ToolKind, ItemId)> {
    let Holding::Instance(id) = what else {
        return None;
    };
    let (content, world) = (&sim.content, &sim.world);
    let own = world.bank.instances.get(&id)?.item;
    let kind = content.items.get(own).tool.as_ref()?.kind;
    if in_use::works(content, &Role::Tool(kind)).is_empty() {
        return None;
    }
    let (used, _) = best_tool(content, world, &world.bank, (kind, None))?;
    let used = world.bank.instances.get(&used)?.item;
    let best = bests(sim, kind, Work::All)
        .iter()
        .any(|&(_, best)| best == id);
    (used != own && best).then_some((kind, own))
}

/// `id` by its name and its quality.
fn named(sim: &Sim, id: InstanceId, text: &Text<'_>, fmt: &Fmt) -> String {
    let there = Thing::of(&sim.world, Holding::Instance(id));
    there.map_or_default(|there| super::in_use::thing(sim, &there, text, fmt))
}

/// That a pick for all work clears every skill's own, naming them; none where no
/// skill has one.
// check-text: not a data name, text keys
fn over(sim: &Sim, kind: ToolKind, text: &Text<'_>) -> Option<String> {
    let own = sim.world.settings.tools.skills(kind);
    let own: Vec<String> = own.map(|s| skill_name(&sim.content, s, text)).collect();
    let skills = super::in_use::listed(&own, SKILLS, text);
    let words = [("skills", &skills as _)];
    (!own.is_empty()).then(|| text.ctx().text_with("tools.for_all_over", &words))
}

/// The most skills a line of the window names before it says how many more.
const SKILLS: usize = 2;

/// The buttons on top, whose work a pick is for, the one that holds lit, and what
/// each opens: the skill's the window was opened from, if there is one, and all.
// check-text: not a data name, text keys
fn scopes(sim: &Sim, open: ToolOpen, text: &Text<'_>) -> (Vec<ButtonView>, Vec<Intent>) {
    let content = &sim.content;
    let all = in_use::works(content, &Role::Tool(open.kind));
    let all: Vec<String> = all.iter().map(|&s| skill_name(content, s, text)).collect();
    // Of more than two only the first: with a second the button has no room for how
    // many more there are.
    let most = if all.len() > SKILLS { 1 } else { SKILLS };
    let all = super::in_use::listed(&all, most, text);
    let one = open.skill.map(|skill| {
        let skill = skill_name(content, skill, text);
        let label = text.ctx().text_with("tools.for_one", &[("skill", &skill)]);
        (label, true)
    });
    let all = text.ctx().text_with("tools.for_all", &[("skills", &all)]);
    let both = one.into_iter().chain([(all, false)]);
    let both = both.map(|(label, own)| {
        let button = ButtonView {
            label,
            enabled: true,
            lit: own == open.scope().is_some(),
        };
        (
            button,
            Intent::Modal(ModalOpen::Tool(ToolOpen { own, ..open })),
        )
    });
    both.unzip()
}

/// A row that gives the choice back, by the text `key`, with the tool `id` it comes
/// to.
// check-text: not a data name, text keys
fn back(
    sim: &Sim,
    key: &str,
    id: Option<InstanceId>,
    switch: ButtonView,
    text: &Text<'_>,
    fmt: &Fmt,
) -> AllowRow {
    let there = id.and_then(|id| sim.world.bank.instances.get(&id));
    let icon = there.map(|i| sim.content.items.get(i.item).icon.clone());
    let words = id.map_or_else(
        || text.get("allow.none_held"),
        |id| named(sim, id, text, fmt),
    );
    AllowRow {
        icon: icon.map_or_default(IconRef::new),
        name: text.get(key),
        need: need::NeedView {
            count: words,
            ..need::NeedView::default()
        },
        switch,
        bright: true,
        ..AllowRow::default()
    }
}

/// The window of `open`.
// check-text: not a data name, text keys
pub fn view(
    sim: &Sim,
    open: ToolOpen,
    close: Option<String>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> ModalView {
    let (content, world) = (&sim.content, &sim.world);
    let (kind, scope) = (open.kind, open.scope());
    let picks = &world.settings.tools;
    let for_all = picks.for_all(kind);
    let own = scope.and_then(|skill| picks.own(kind, skill));
    let used = |skill| {
        let picked = (kind, picks.item(kind, skill));
        gear::tool_of(content, &world.bank, picked, open.work()).map(|(id, _)| id)
    };
    let now = used(scope);
    let switch = |lit| switch(lit, text);
    let held = held(sim, kind, open.work());
    let (mut rows, mut acts) = (Vec::new(), Vec::new());
    let mut add = |row: AllowRow, pick: Option<ToolPick>| {
        rows.push(row);
        acts.push(Command::Setting(SettingCmd::Tool {
            kind,
            skill: scope,
            pick,
        }));
    };
    // The ways back come first.
    let back = |key, id, lit| back(sim, key, id, switch(lit), text, fmt);
    if scope.is_some() && for_all.is_some() {
        add(back("tools.as_all", used(None), own.is_none()), None);
    }
    let first = held.first().map(|&(_, id, _)| id);
    let (pick, lit) = match (scope, for_all) {
        (Some(_), None) => (None, !matches!(own, Some(ToolPick::Item(_)))),
        (Some(_), Some(_)) => (Some(ToolPick::Best), own == Some(ToolPick::Best)),
        (None, _) => (Some(ToolPick::Best), for_all.is_none()),
    };
    add(back("tools.best", first, lit), pick);
    let picked = match own {
        Some(ToolPick::Item(item)) => Some(item),
        Some(ToolPick::Best) => None,
        None => for_all.filter(|_| scope.is_none()),
    };
    for &(item, id, n) in &held {
        let Some(there) = world.bank.instances.get(&id) else {
            continue;
        };
        let count = (n > 1).then(|| text.ctx().text_with("tools.held", &[("n", &n)]));
        let words = [Some(bonus(content, item, open, text, fmt)), count];
        let words = words.into_iter().flatten().chain(best(there, text, fmt));
        let row = AllowRow {
            icon: IconRef::new(content.items.get(item).icon.clone()),
            name: finds::name(sim, item, there.rarity, text),
            need: need::NeedView {
                count: words.collect::<Vec<_>>().join(" · "),
                ..need::NeedView::default()
            },
            ql: Some((fmt.ql(there.ql.0), ql_band(there.ql.0))),
            switch: switch(picked == Some(item)),
            used: now == Some(id),
            bright: true,
            ..AllowRow::default()
        };
        add(row, Some(ToolPick::Item(item)));
    }
    // One picked that is gone stays picked: it says that there is none, and
    // where it is had.
    if let Some(item) = picked.filter(|item| held.iter().all(|(own, ..)| own != item)) {
        add(
            gone(sim, item, switch(true), text),
            Some(ToolPick::Item(item)),
        );
    }
    let (buttons, presses) = foot(sim, open, text);
    let (scopes, scope_opens) = scopes(sim, open, text);
    ModalView {
        title: tool_name(content, kind, text),
        close,
        buttons,
        scroll: ScrollView::default(),
        body: ModalBody::Allow(AllowView {
            book: Some(Entry::Tool(kind)),
            about: String::new(),
            warn: over(sim, kind, text).filter(|_| scope.is_none()),
            head: String::new(),
            scopes,
            scope_opens,
            rows,
            acts,
            onlys: Vec::new(),
            presses,
        }),
    }
}

/// The switch of a row, `lit` on the one picked.
// check-text: not a data name, text keys
fn switch(lit: bool, text: &Text<'_>) -> ButtonView {
    ButtonView {
        label: text.get(if lit { "tools.picked" } else { "tools.pick" }),
        enabled: true,
        lit,
    }
}

/// The row of an `item` picked of which none is left.
// check-text: not a data name, text keys
fn gone(sim: &Sim, item: ItemId, switch: ButtonView, text: &Text<'_>) -> AllowRow {
    let need = need::plain(sim, Want::Item(item), false, text);
    AllowRow {
        icon: IconRef::new(sim.content.items.get(item).icon.clone()),
        name: super::item_name(&sim.content, item, text),
        need: need.said(text.get("allow.none_held"), text),
        switch,
        ..AllowRow::default()
    }
}

/// The buttons under the list of `open`, and what each does: the Tools page, and
/// out.
// check-text: not a data name, text keys
fn foot(sim: &Sim, open: ToolOpen, text: &Text<'_>) -> (Vec<ButtonView>, Vec<Vec<Intent>>) {
    let button = |label: String, lit| ButtonView {
        label,
        enabled: true,
        lit,
    };
    let (mut buttons, mut presses) = (Vec::new(), Vec::new());
    // To the kind's row, not to the thing's: a hatchet in hand is told of on Arms.
    let row = kit_list::row_of_kind(sim, open.kind);
    if let Some((page, row)) = row.filter(|_| open.at.is_some()) {
        buttons.push(button(text.get("tools.page"), false));
        presses.push(vec![
            Intent::Close,
            Intent::Open(page),
            Intent::Tab(0),
            Intent::Select(SelectRef::Body(row)),
        ]);
    }
    buttons.push(button(text.get("modal.cancel"), true));
    (buttons, presses)
}
