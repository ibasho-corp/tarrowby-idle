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
use super::need::{self, NeedView, Want};
use super::tool_pick::skill_name;
use super::{refusal_text, running};
use crate::fmt::Fmt;
use crate::pages::almanac::links;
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
    /// Every ore, the easiest first: one that waits for a level has a padlock.
    pub ores: Vec<OreRow>,
    /// How long ago the vein mined now was uncovered, in steps, while its
    /// first ore is still in it.
    pub fresh: Option<u32>,
}

/// What a card says of pure seams (ticket 0782).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tools", derive(schemars::JsonSchema))]
pub struct PureView {
    /// The chance of one, the level from which they come, or what the last ore of this
    /// one brings.
    pub text: String,
    /// What a pure seam brings, with its book once one may come.
    pub icon: IconRef,
    /// The mark of an open pure seam; empty on a search.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// What the last ore of an open one brings, and where more is had, while it is mined:
    /// only then is its card shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lump: Option<NeedView>,
}

/// What the card of `action` says of pure seams: that of a search for metal, and that of
/// an open vein that is one.
// check-text: not a data name, text keys
pub fn pure(sim: &Sim, action: ActionId, text: &Text<'_>, fmt: &Fmt) -> Option<PureView> {
    let content = &sim.content;
    let lump = content.tuning.seams.item?;
    let icon = links::item_icon(sim, lump);
    let ctx = text.ctx();
    if veins::at(&sim.world, action).is_some_and(|vein| vein.pure) {
        let lump = need::plain(sim, Want::Item(lump), false, text);
        return Some(PureView {
            text: ctx.text_with("rock.pure_last", &[("item", &lump.name)]),
            icon,
            mark: text.get("rock.pure"),
            lump: running(sim)
                .is_some_and(|(a, _)| a == action)
                .then_some(lump),
        });
    }
    let def = content.actions.get(action);
    let mine = def.seeks.filter(|&mine| veins::has_seams(content, mine))?;
    let Some(odds) = veins::seam_odds(content, &sim.world, mine) else {
        // The page has Mining's work too, so it says whose level. There is no room for more.
        let skill = skill_name(content, def.skill, text);
        let level = content.tuning.seams.from;
        let words = [("skill", &skill as _), ("level", &level as _)];
        return Some(PureView {
            text: ctx.text_with("rock.pure_from", &words),
            icon: IconRef { book: None, ..icon },
            ..PureView::default()
        });
    };
    Some(PureView {
        text: ctx.text_with("rock.pure_chance", &[("chance", &fmt.chance(odds.0))]),
        icon,
        ..PureView::default()
    })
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
    let (def, world) = (content.actions.get(face), &sim.world);
    let tool = def.tool.as_ref();
    let tool = tool
        .and_then(|t| gear::best_tool(content, world, &world.bank, (t.kind, gear::Work::At(face))));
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
            (_, _, None) if look => {
                // An ore never found yet, which comes before all others.
                let first = odds.rows.first().map(|&(ore, _)| content.actions.get(ore));
                let ore = first.map_or_default(|def| ore_name(sim, def, text));
                ctx.text_with("rock.after_first", &[("ore", &ore)])
            }
            _ => text.get("rock.not_looked"),
        };
        let found = sim.world.veins.found.get(&id).copied().unwrap_or(0);
        let active = cards[card].active;
        Some(OreRow {
            id: id.0,
            card,
            name: match ore_name(sim, def, text) {
                ore if vein.is_some_and(|v| v.pure) => {
                    ctx.text_with("rock.pure_ore", &[("ore", &ore)])
                }
                ore => ore,
            },
            icon: links::work_icon(sim, id),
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
    let ores: Vec<OreRow> = veins::ores(content, face)
        .into_iter()
        .filter_map(row)
        .collect();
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

#[cfg(test)]
mod tests {
    use rules::units::Pts;

    use super::*;

    /// The card of `name` in a world of the game's own content at `level` of Prospecting,
    /// with a pure seam of gold open or not.
    fn pure_on(name: &str, level: u32, open: bool) -> Option<PureView> {
        let game = crate::game();
        let content = game.data().unwrap_or_else(|e| panic!("{e:?}")).own;
        let mut sim = Sim::new(content, 1);
        let find = |name: &str| sim.content.actions.find(name).map(|(id, _)| id);
        let (action, gold) = (find(name).unwrap(), find("mine_gold").unwrap());
        for name in ["mining", "prospecting"] {
            let (skill, _) = sim.content.skills.find(name).unwrap();
            sim.world.skills[usize::from(skill.0)] = Pts::points(level);
        }
        if open {
            let vein = veins::Vein {
                cap: Ql(60 * Ql::SCALE),
                left: 7,
                size: 30,
                pure: true,
            };
            sim.world.veins.open.insert(gold, vein);
            let (pickaxe, _) = sim.content.items.find("pickaxe").unwrap();
            let content = sim.content.clone();
            sim.world.grant(&content, pickaxe, 1, Ql(50 * Ql::SCALE));
            let mine = Command::Start {
                action: gold,
                target: None,
                until: rules::state::Until::Forever,
            };
            sim.apply_to(&mine, &mut rules::event::Discard).unwrap();
        }
        let ctx = game.ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let text = Text::over(&ctx, &sim.content.text);
        let fmt = Fmt::of(text.ctx());
        super::super::cards::card(&sim, action, &text, &fmt)?.pure
    }

    #[test]
    fn the_cards_say_what_there_is_to_know_of_pure_seams() {
        // This needs the private files' things.
        if !crate::has_private_files() {
            return;
        }
        let low = pure_on("prospect_gold", 91, false).unwrap();
        assert_eq!(low.text, "Pure seam: Prospecting 92");
        assert!(low.icon.book.is_none() && low.lump.is_none());

        let high = pure_on("prospect_gold", 92, false).unwrap();
        assert!(high.text.starts_with("Pure seam ") && high.text.ends_with('%'));
        assert!(high.icon.book.is_some() && high.mark.is_empty());

        let seam = pure_on("mine_gold", 92, true).unwrap();
        assert_eq!(seam.mark, "Pure seam");
        let lump = seam.lump.unwrap();
        assert!(seam.text.contains(&lump.name) && lump.want == "item.pure_lump");
        // The link leads to the searches.
        let from = lump.source.unwrap();
        assert!(from.action.starts_with("prospect_"), "{from:?}");

        // No other card says any of it.
        for (name, level) in [
            ("mine_gold", 99),
            ("prospect_marble", 99),
            ("prospect_pit_coal", 99),
        ] {
            assert_eq!(pure_on(name, level, false), None, "{name}");
        }
    }
}
