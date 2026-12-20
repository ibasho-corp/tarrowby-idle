//! The shell's cheat channels (architecture §13.4), in tools builds only:
//! `play.ron`'s `debug` step, `cargo shuyi run --debug` and the debug menu
//! turn one on by its id (never `all`), the shell runs it once and turns it
//! off. They pass time without frames (`play.ron` can't yet: engine 3469,
//! `engine-notes.md`) and give a world what a scenario needs.

use rules::cheat::CheatCmd;
use rules::content::kinds::action::Input;
use rules::units::{Pts, Ql};
use rules::{Command, Sim};

use crate::session::Session;

/// An hour away: one `Away` of 3,600 seconds, caught up over the next
/// frames.
// check-text: not player text, a debug channel's id
pub const AWAY_1H: &str = "cheat_away_1h";
/// The slice's kit: one of every tool, and a stock of every item an
/// action takes.
// check-text: not player text, a debug channel's id
pub const KIT_SLICE: &str = "cheat_kit_slice";
/// Every skill at 50.
// check-text: not player text, a debug channel's id
pub const SKILL_50: &str = "cheat_skill_50";

/// A click on the page's first card, or on a workbench's Start: the
/// shell gives it the intents that click gives (`play.ron` has no
/// pointer step until engine 3472; ADR-0011).
// check-text: not player text, a debug channel's id
pub const CLICK_FIRST: &str = "cheat_click_first";

/// Every cheat channel's id.
pub const ALL: [&str; 4] = [AWAY_1H, KIT_SLICE, SKILL_50, CLICK_FIRST];

/// How many of each input the kit gives per one an action takes.
const KIT_STOCK: u32 = 20;
/// The quality of what the kit gives.
const KIT_QL: Ql = Ql(20 * Ql::SCALE);

/// The commands of cheat `id` on `sim`'s world (none for an id that is no
/// cheat).
pub fn commands(sim: &Sim, id: &str) -> Vec<Command> {
    let content = &sim.content;
    match id {
        AWAY_1H => vec![Command::Away { seconds: 3_600 }],
        SKILL_50 => content
            .skills
            .iter()
            .map(|(skill, _)| {
                Command::Cheat(CheatCmd::SetSkill {
                    skill,
                    to: Pts::points(50),
                })
            })
            .collect(),
        KIT_SLICE => {
            let mut grants: Vec<(rules::ids::ItemId, u32)> = content
                .items
                .iter()
                .filter(|(item, def)| def.tool.is_some() && !sim.world.bank.owns(*item))
                .map(|(item, _)| (item, 1))
                .collect();
            for (_, action) in content.actions.iter() {
                for input in &action.inputs {
                    let wanted = match input {
                        Input::Item { item, count, .. } => Some((*item, *count)),
                        Input::Tag { tag, count, .. } => content
                            .items_with_tag
                            .get(tag)
                            .and_then(|items| items.first())
                            .map(|&item| (item, *count)),
                    };
                    if let Some((item, count)) = wanted
                        && !grants.iter().any(|(i, _)| *i == item)
                    {
                        grants.push((item, count.saturating_mul(KIT_STOCK)));
                    }
                }
            }
            grants
                .into_iter()
                .map(|(item, count)| {
                    Command::Cheat(CheatCmd::Grant {
                        item,
                        count,
                        ql: KIT_QL,
                    })
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

/// Runs cheat `id` on `session`'s world: each command that is refused (a
/// full bank, an away run already open) is left out.
pub fn run(session: &mut Session, id: &str) {
    for command in commands(&session.sim, id) {
        let _ = session.apply(&command);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;

    #[test]
    fn each_cheat_does_what_its_id_says() {
        let mut session = Session::new_game(fixtures::tiny(), 5);
        run(&mut session, SKILL_50);
        assert!(
            session
                .sim
                .world
                .skills
                .iter()
                .all(|&p| p == Pts::points(50))
        );
        let before = session.sim.world.bank.used();
        run(&mut session, KIT_SLICE);
        assert!(session.sim.world.bank.used() > before);
        run(&mut session, AWAY_1H);
        assert!(session.sim.world.away.is_some());
        assert_eq!(commands(&session.sim, "all").len(), 0);
    }
}
