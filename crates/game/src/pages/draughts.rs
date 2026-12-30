//! Blood draughts and the wishbone in words (ticket 0395): what the bank asks
//! before one is drunk or used, the line on the banner of the skill a draught
//! helps, and the news of both.

use rules::away::AwayReport;
use rules::draughts::{DraughtCmd, DraughtEvent};
use rules::ids::{ItemId, SkillId};
use rules::mods::{Op, Target};
use rules::rarity::pass;
use rules::state::{Rarity, StackKey};
use rules::units::Pts;
use rules::{Command, Content, Event, Holding, Sim};
use serde::Serialize;

use super::item_in_line;
use crate::fmt::Fmt;
use crate::shell::asks;
use crate::shell::intent::{Intent, ModalOpen};
use crate::shell::modal::ConfirmOpen;
use crate::text::Text;

/// What is asked before something that can't be undone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct Sure {
    /// The title.
    pub title: String,
    /// The question.
    pub question: String,
    /// The answer that does it.
    pub yes: String,
    /// The answer that doesn't.
    pub no: String,
}

impl Sure {
    /// Asks it, and does `command` once told to.
    pub fn ask(self, command: Command) -> Intent {
        Intent::Modal(ModalOpen::Confirm(Box::new(ConfirmOpen {
            title: self.title,
            question: self.question,
            facts: Vec::new(),
            copper: None,
            yes: self.yes,
            no: self.no,
            then: Intent::Run(command),
        })))
    }
}

/// Whether `what` is a single thing a wishbone makes rarer, and one is held. A
/// locked one is told of too: its button is off.
pub fn can_be_raised(sim: &Sim, what: Holding) -> bool {
    let Holding::Instance(id) = what else {
        return false;
    };
    let rare = pass::REFUSED_RAISED;
    let as_rare = |why| matches!(why, rules::Refusal::Rule(key) if key == rare);
    pass::wishbone(&sim.content, &sim.world.bank).is_some()
        && !pass::raised(sim, id).is_err_and(as_rare)
}

/// What is asked before `item` is drunk or `what` is raised: a draught of
/// another kind loses what it has left, and a wishbone is used up.
// check-text: not player text, text keys
pub fn sure(
    sim: &Sim,
    (item, what): (ItemId, Holding),
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<Sure> {
    let content = &sim.content;
    let ctx = text.ctx();
    if content.items.get(item).draught.is_some() {
        let drink = DraughtCmd::Drink(StackKey::common(item));
        asks::loss(sim, &Command::Draught(drink))?;
        let now = sim.world.buffs.draught?;
        let left = fmt.duration_steps(now.left.remaining().into());
        let name = item_in_line(content, now.item, text);
        let words = [("item", &name as _), ("left", &left as _)];
        return Some(Sure {
            title: text.get("draught.sure_title"),
            question: ctx.text_with("draught.sure", &words),
            yes: text.get("bank.drink"),
            no: text.get("bank.eat_no"),
        });
    }
    let Holding::Instance(id) = what else {
        return None;
    };
    if !can_be_raised(sim, what) {
        return None;
    }
    let tier = match pass::raised(sim, id).ok()? {
        Rarity::Fantastic => "bank.rarity.fabled",
        Rarity::Supreme => "bank.rarity.masterwork",
        _ => "bank.rarity.rare",
    };
    let name = item_in_line(content, item, text);
    let tier = text.get(tier);
    let words = [("item", &name as _), ("tier", &tier as _)];
    Some(Sure {
        title: text.get("wishbone.sure_title"),
        question: ctx.text_with("wishbone.sure", &words),
        yes: text.get("bank.raise"),
        no: text.get("bank.eat_no"),
    })
}

/// The line on the banner of `skill`, for the draught at work that helps it:
/// what it adds and the work it has left.
pub fn banner(sim: &Sim, skill: SkillId, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let draught = sim.world.buffs.draught?;
    let def = sim.content.items.get(draught.item).draught.as_ref()?;
    if def.skill != skill {
        return None;
    }
    let more = def.mods.iter().find_map(|m| match (&m.target, m.op) {
        (Target::Effective(_), Op::Add(by)) => Some(by / i64::from(Pts::SCALE)),
        _ => None,
    })?;
    let left = fmt.duration_steps(draught.left.remaining().into());
    let words = [("more", &more as _), ("left", &left as _)];
    Some(text.ctx().text_with("draught.banner", &words))
}

/// Whether `item` coming in is news of its own: a wishbone.
pub fn is_find(content: &Content, item: ItemId) -> bool {
    pass::is_wishbone(content, item)
}

/// What `event` is in words, with its icon.
pub fn news(event: &Event, sim: &Sim, text: &Text<'_>) -> Option<(String, String)> {
    let content = &sim.content;
    let (key, item) = match event {
        Event::Draught(DraughtEvent::Drunk { item }) => ("toast.draught", *item),
        Event::Draught(DraughtEvent::Over { item }) => ("toast.draught_over", *item),
        Event::Got { key, .. } if is_find(content, key.item) => ("toast.wishbone", key.item),
        _ => return None,
    };
    let name = item_in_line(content, item, text);
    let words = text.ctx().text_with(key, &[("item", &name)]);
    Some((words, content.items.get(item).icon.clone()))
}

/// The away report's line on a wishbone found.
pub fn told(report: &AwayReport, sim: &Sim, text: &Text<'_>) -> Option<String> {
    let mut got = report.got.keys();
    let found = got.any(|key| is_find(&sim.content, key.item));
    found.then(|| text.get("toast.wishbone"))
}
