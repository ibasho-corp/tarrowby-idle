//! The rock face of the Mining page (ticket 0385): beside the card of what is
//! worked now, the chance that the next turn at the rock uncovers a vein, the
//! switch that mines each as it is found, and a row for every ore: its level,
//! or its part of the chance, or what is left of its open vein. It is a part of
//! the Cards body ([`super::cards::CardsView::rock`]): the rows start and stop
//! their work as cards do.

use rules::content::kinds::action::ActionDef;
use rules::settings::SettingCmd;
use rules::state::Activity;
use rules::{ActionId, Chance, Command, Ql, Sim, gear, veins};
use serde::Serialize;

use super::cards::CardView;
use super::{action_icon, refusal_text};
use crate::fmt::Fmt;
use crate::shell::intent::Intent;
use crate::text::Text;
use crate::view::{ButtonView, IconRef};

/// The `BUTTON` items of the rock face.
pub mod item {
    /// The switch that mines veins as they are found.
    pub const MINE: u32 = 90;
    /// The first ore's switch, the others after it.
    pub const LOOK: u32 = 100;
}

/// A chance that is certain, in parts per billion.
const PPB: u64 = 1_000_000_000;
/// How many ores show that the player can't mine yet.
const NEXT: usize = 3;

/// An ore's row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct OreRow {
    /// The action's dense id, for its intents (not shown).
    #[serde(skip)]
    pub id: u16,
    /// Its place among the page's cards, whose click it shares.
    pub card: usize,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: IconRef,
    /// The level it needs, if the player hasn't it.
    pub locked: Option<String>,
    /// The ore left in its open vein and what it had.
    pub open: Option<(u32, u32)>,
    /// The same in words, or its part of the chance, or why it has none.
    pub text: String,
    /// How many were found, in words; empty for none.
    pub found: String,
    /// Whether it is looked for, and that in a word.
    pub look: (bool, String),
    /// Mine or Stop, while its vein is open.
    pub button: Option<ButtonView>,
    /// Whether it is mined now.
    pub active: bool,
}

/// The rock face.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct RockView {
    /// The card shown beside it: the vein being mined, else the rock.
    pub shown: usize,
    /// What the large figure is of.
    pub title: String,
    /// The chance of a vein, large.
    pub chance: String,
    /// What changes it, or what comes after the vein.
    pub note: String,
    /// The ore left in the vein mined now and what it had.
    pub left: Option<(u32, u32)>,
    /// The switch: its words, its state, and whether it is on.
    pub mine: (String, String, bool),
    /// The heads of the rows' columns: the ore, its vein, looked for.
    pub heads: [String; 3],
    /// The ores that can be found and the next few, the easiest first.
    pub ores: Vec<OreRow>,
    /// How many more there are, in words; empty for none.
    pub more: String,
    /// How long ago the vein mined now was uncovered, in steps, while its
    /// first ore is still in it.
    pub fresh: Option<u32>,
}

/// The steps since the vein of `action` was uncovered, while nothing was taken
/// from it yet.
fn fresh(sim: &Sim, action: ActionId) -> Option<u32> {
    let vein = veins::at(&sim.world, action)?;
    let Activity::Working(work) = &sim.world.activity else {
        return None;
    };
    let new = work.action == action && work.done == 0 && vein.left == vein.size;
    new.then(|| work.timer.elapsed())
}

/// What `def` mines, by its material's name alone where it has one.
fn ore_name(sim: &Sim, def: &ActionDef, text: &Text<'_>) -> String {
    let content = &sim.content;
    let item = def.outputs.first().map(|out| content.items.get(out.item));
    item.map_or_default(|item| match item.material {
        Some(m) => text.get(&format!("material.{}", content.materials.get(m).id)),
        None => text.get(&format!("item.{}", item.id)),
    })
}

/// The text key of what comes after the vein mined now: a search that found it
/// goes on, else the rock.
// check-text: not player text, text keys
fn after(sim: &Sim) -> &'static str {
    let back = sim.world.back.action();
    let searches = back.is_some_and(|a| sim.content.actions.get(a).seeks.is_some());
    if searches {
        "rock.then_search"
    } else {
        "rock.then"
    }
}

/// The chance a turn at the `rock` has, whose success has `odds`: one that fails
/// uncovers nothing.
fn of_a_turn(rock: &CardView, odds: Chance) -> u32 {
    let chance = u64::from(odds.0) * u64::from(rock.plan.chance_ppb) / PPB;
    u32::try_from(chance).unwrap_or(u32::MAX)
}

/// The rock face over `cards`, one of which is of the action with a face.
// check-text: not a data name, the cards' words in the player's language
pub fn build(sim: &Sim, cards: &[CardView], text: &Text<'_>, fmt: &Fmt) -> Option<RockView> {
    let content = &sim.content;
    let is_face = |c: &&CardView| content.actions.get(ActionId(c.id)).face.is_some();
    let rock = cards.iter().position(|c| is_face(&c))?;
    let face = ActionId(cards[rock].id);
    let ctx = text.ctx();
    let tool = content.actions.get(face).tool.as_ref();
    let tool = tool.and_then(|t| gear::best_tool(content, &sim.world.bank, t.kind));
    let odds = veins::odds(sim, face, tool.map_or(Ql::ZERO, |(_, ql)| ql));
    let turn = |odds: Chance| fmt.chance(of_a_turn(&cards[rock], odds));
    let on_off = |on: bool| text.get(if on { "rock.on" } else { "rock.off" });
    let left_of =
        |(left, size): (u32, u32)| ctx.text_with("rock.left", &[("left", &left), ("size", &size)]);

    let row = |id: ActionId| {
        let def = content.actions.get(id);
        let card = cards.iter().position(|c| c.id == id.0)?;
        let vein = veins::at(&sim.world, id);
        let open = vein.map(|v| (v.left, v.size));
        let locked = sim
            .first_unmet(&def.requires)
            .map(|req| refusal_text(sim, &rules::refusal::Refusal::Locked(req.clone()), text));
        let part = odds.rows.iter().find(|(ore, _)| *ore == id);
        let look = veins::looked_for(&sim.world, id);
        let words = match (&locked, open, part) {
            (Some(why), None, _) => why.clone(),
            (_, Some(open), _) => left_of(open),
            (_, _, Some((_, chance))) => turn(*chance),
            (_, _, None) if look => text.get("rock.after_first"),
            _ => text.get("rock.not_looked"),
        };
        let found = sim.world.veins.found.get(&id).copied().unwrap_or(0);
        let active = cards[card].active;
        Some(OreRow {
            id: id.0,
            card,
            name: ore_name(sim, def, text),
            icon: action_icon(content, def),
            text: words,
            found: if found > 0 {
                ctx.text_with("rock.found", &[("n", &found)])
            } else {
                String::new()
            },
            look: (look, on_off(look)),
            button: open.map(|_| ButtonView {
                label: text.get(if active { "pages.stop" } else { "rock.mine" }),
                enabled: active || cards[card].locked.is_none(),
                lit: !active,
            }),
            locked,
            open,
            active,
        })
    };
    let mut ores: Vec<OreRow> = veins::ores(content, face)
        .into_iter()
        .filter_map(row)
        .collect();
    // Of those still locked, the next few.
    let shut = |o: &OreRow| o.locked.is_some() && o.open.is_none();
    let open = ores.iter().rposition(|o| !shut(o)).map_or(0, |n| n + 1);
    let more = ores.len().saturating_sub(open + NEXT);
    ores.truncate(open + NEXT);
    let mined = ores.iter().find(|o| o.active);
    let mine = !sim.world.veins.leave;
    let (title, note) = match mined {
        Some(ore) => (cards[ore.card].name.clone(), text.get(after(sim))),
        None => (
            text.get("rock.chance"),
            text.get(match () {
                () if odds.rows.is_empty() => "rock.none",
                () if sim.world.veins.found.is_empty() => "rock.first",
                () => "rock.better",
            }),
        ),
    };
    Some(RockView {
        shown: mined.map_or(rock, |o| o.card),
        title,
        chance: match mined.and_then(|o| o.open) {
            Some(open) => left_of(open),
            None => turn(odds.chance),
        },
        note,
        left: mined.and_then(|o| o.open),
        more: if more > 0 {
            ctx.text_with("rock.more", &[("n", &more)])
        } else {
            String::new()
        },
        mine: (text.get("rock.switch"), on_off(mine), mine),
        heads: [
            text.get("rock.head_ore"),
            text.get("rock.head_vein"),
            text.get("rock.head_look"),
        ],
        fresh: mined.and_then(|o| fresh(sim, ActionId(o.id))),
        ores,
    })
}

/// What a click on the `BUTTON` item `n` asks.
pub fn pressed(view: &RockView, n: u32) -> Option<Intent> {
    let setting = if n == item::MINE {
        SettingCmd::MineVeins(!view.mine.2)
    } else {
        let row = usize::try_from(n.checked_sub(item::LOOK)?).ok()?;
        let ore = view.ores.get(row)?;
        SettingCmd::Look {
            action: ActionId(ore.id),
            on: !ore.look.0,
        }
    };
    Some(Intent::Run(Command::Setting(setting)))
}

/// The action to click for `action`: the rock face, for ore with no open vein.
pub fn starts_at(sim: &Sim, action: ActionId) -> ActionId {
    let vein = sim.content.actions.get(action).vein.as_ref();
    let shut = vein.filter(|_| veins::at(&sim.world, action).is_none());
    shut.map_or(action, |v| v.of)
}
