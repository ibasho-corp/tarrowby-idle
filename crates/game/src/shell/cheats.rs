//! The shell's cheat channels (architecture §13.4), in tools builds only:
//! `play.ron`'s `debug` step, `cargo shuyi run --debug` and the debug menu
//! turn one on by its id (never `all`), the shell runs it once and turns it
//! off. They pass time without frames (`play.ron` can't yet: engine 3469,
//! `engine-notes.md`) and give a world what a scenario needs.

use std::collections::BTreeMap;
use std::sync::Arc;

use rules::away::AwayReport;
use rules::bank_cmd::{self, BankCmd};
use rules::cheat::CheatCmd;
use rules::content::Content;
use rules::content::kinds::action::{ActionDef, ActionKind, Input, Req};
use rules::draughts::DraughtCmd;
use rules::event::{Discard, Sink};
use rules::event::{Event, StopReason};
use rules::farm::{self, FarmCmd};
use rules::grove::{self, Fell, GroveCmd};
use rules::hunt::uniques::BeastEvent;
use rules::ids::{ItemId, Table};
use rules::in_use::{InUse, Role, Thing};
use rules::projects::ProjectCmd;
use rules::state::{ImproveStep, Lot, Rarity, Stack, StackKey, Until};
use rules::units::{Mult, Pts, Ql};
use rules::{Command, Holding, InstanceId, Sim};

use shuyi::core::timer::Countdown;
use shuyi::prelude::Rect;
use shuyi::ui::frame::{Hit, WidgetKey};
use shuyi::ui::input::PointerInput;

use crate::pages::almanac::Row;
use crate::pages::collection;
use crate::session::Session;
use crate::skin::widget;
use crate::text::Text;
use crate::view::sidebar::RowKind;
use crate::view::{HoverRef, PageView, ShellView};

use super::intent::{Intent, ModalOpen};
use super::modal::{ConfirmOpen, QuantityFor, QuantityOpen};
use super::state::UiState;
use super::toasts::{self, Part, stop_icon};

/// An hour away: one `Away` of 3,600 seconds, caught up over the next
/// frames.
// check-text: not player text, a debug channel's id
pub const AWAY_1H: &str = "cheat_away_1h";
/// Three days away: far past the most that counts.
// check-text: not player text, a debug channel's id
pub const AWAY_3D: &str = "cheat_away_3d";
/// The slice's kit: one of every tool, and a stock of every item an
/// action takes.
// check-text: not player text, a debug channel's id
pub const KIT_SLICE: &str = "cheat_kit_slice";
/// Every skill at 50.
// check-text: not player text, a debug channel's id
pub const SKILL_50: &str = "cheat_skill_50";
/// Every skill at 99, where every trail is open.
// check-text: not player text, a debug channel's id
pub const SKILL_99: &str = "cheat_skill_99";

/// What a click channel's id starts with (`play.ron` and `frame-png` have
/// no pointer step until engine 3472; ADR-0011). After it, one or more
/// clicks parted by `__`, played one a frame, each a widget's name and the
/// item's number: `click_card_0`, `click_sidebar_bank__slot_0`. A sidebar row is named by
/// its page's id, a skill page's tab by its own (`tab_improve`), the header's button is `header_1`, and `right_` before
/// the widget is a right-click (`click_right_slot_0`). `type_onion` types
/// into the search box of the page shown, or into the number that is open.
// check-text: not player text, a debug channel's id
pub const CLICK: &str = "click_";

/// What a channel that opens something over the page starts with, for a
/// picture of it (`scripts/gallery.sh`), playing nothing: [`show`].
// check-text: not player text, a debug channel's id
pub const SHOW: &str = "show_";

/// What a channel that changes only the picture starts with, on while it
/// is on: `look_kit` paints the kit's specimen over the frame
/// ([`crate::skin::glyph::specimen`]); `look_over_card_0` and
/// `look_held_header_1` paint a widget as if the pointer were over it, or
/// held it down.
// check-text: not player text, a debug channel's id
pub const LOOK: &str = "look_";
/// The kit's specimen.
// check-text: not player text, a debug channel's id
pub const LOOK_KIT: &str = "look_kit";

/// The work's motions, all at once: a page of them, 0 to 4.
// check-text: not player text, a debug channel's id
pub const LOOK_WORK: &str = "look_work_";

/// The page of motions the channel `id` shows.
pub fn motions(id: &str) -> Option<usize> {
    id.strip_prefix(LOOK_WORK)?.parse().ok()
}

/// The pointer the look channel `id` pretends: what it is over, and
/// whether it holds it down.
// check-text: not player text, debug channels' ids
pub fn pretended(id: &str) -> Option<(HoverRef, bool)> {
    let (how, what) = id.strip_prefix(LOOK)?.split_once('_')?;
    let held = match how {
        "over" => false,
        "held" => true,
        _ => return None,
    };
    let (name, item) = what.split_once('_')?;
    let (_, widget) = WIDGETS.iter().find(|(n, _)| *n == name)?;
    let item = item.parse().ok()?;
    let widget = widget.0;
    Some((HoverRef { widget, item }, held))
}

/// A bank to look at: every item, in every quality band and rarity, one
/// tool in four worn.
// check-text: not player text, a debug channel's id
pub const HOARD: &str = "cheat_hoard";

/// Sells every tool: what the shop gives a player with none.
// check-text: not player text, a debug channel's id
pub const SELL_TOOLS: &str = "cheat_sell_tools";

/// Takes away what is worn: a save from before there was any.
// check-text: not player text, a debug channel's id
pub const DISARM: &str = "cheat_disarm";

/// Puts traps of every kind in the bank (ticket 0737).
// check-text: not player text, a debug channel's id
pub const TRAPS: &str = "cheat_traps";

/// Twelve of the food with the most in it.
// check-text: not player text, a debug channel's id
pub const FEAST: &str = "cheat_feast";

/// Two hours of Rested.
// check-text: not player text, a debug channel's id
pub const RESTED: &str = "cheat_rested";
/// The job under way is the lucky one, and gives a Rare thing.
// check-text: not player text, a debug channel's id
pub const LUCKY: &str = "cheat_lucky";
/// The same with a Masterwork.
// check-text: not player text, a debug channel's id
pub const LUCKY_MASTERWORK: &str = "cheat_lucky_masterwork";
/// The same with a Fabled.
// check-text: not player text, a debug channel's id
pub const LUCKY_FABLED: &str = "cheat_lucky_fabled";
/// Whether cheat `id` is about the work under way, so the clicks asked for
/// with it are played first.
pub fn waits(id: &str) -> bool {
    [
        AWAY_1H,
        AWAY_3D,
        LUCKY,
        LUCKY_MASTERWORK,
        LUCKY_FABLED,
        CAMP,
    ]
    .contains(&id)
}
/// Rare and Masterwork materials, and plain ones beside them.
// check-text: not player text, a debug channel's id
pub const RARES: &str = "cheat_rares";
/// One of each sure material, and the trail to a prime hide a sign from its end.
// check-text: not player text, a debug channel's id
pub const SURES: &str = "cheat_sures";
/// Plenty of what upgrades take.
// check-text: not player text, a debug channel's id
pub const GOODS: &str = "cheat_goods";
/// Skill for the first upgrades, and too little of what they take.
// check-text: not player text, a debug channel's id
pub const LOW: &str = "cheat_low";
/// Worn things to bring back to their best and upgrade.
// check-text: not player text, a debug channel's id
pub const WORN: &str = "cheat_worn";

/// Things to wear: a few for each slot, good and poor.
// check-text: not player text, a debug channel's id
pub const GEAR: &str = "cheat_gear";

/// A grove with trees of every age, and something to do in it.
// check-text: not player text, a debug channel's id
pub const GROVE: &str = "cheat_grove";
/// The same at the level of ancient trees (ticket 0791): every other place waits for one,
/// and thirty hours have passed, so that the first stands there.
pub const GROVE_ANCIENT: &str = "cheat_grove_ancient";

/// A farm at Farming 30 with crops of every age, and something to do in it.
// check-text: not player text, a debug channel's id
pub const FARM: &str = "cheat_farm";

/// After [`FARM`]: the longest rotation given to every field, and no seed left for
/// it: the most a field's sheet has to say.
// check-text: not player text, a debug channel's id
pub const FARM_SHORT: &str = "cheat_farm_short";

/// The time to the first day of a season of the farm's year.
// check-text: not player text, the debug channels' ids
pub const SEASONS: [&str; 3] = ["cheat_summer", "cheat_fall", "cheat_winter"];

/// The longest list of recipes the game will have: [`long_list`].
// check-text: not player text, a debug channel's id
pub const LONG_LIST: &str = "cheat_long_list";

/// Every recipe found.
// check-text: not player text, a debug channel's id
pub const FIND_ALL: &str = "cheat_find_all";

/// Twenty of everything that goes in a recipe to find, and room for it.
// check-text: not player text, a debug channel's id
pub const INGREDIENTS: &str = "cheat_ingredients";

/// The Roadbuilding page opened, and sand for its first stretches.
// check-text: not player text, a debug channel's id
pub const ROADS: &str = "cheat_roads";
/// The roads some way on, and something of all that they take.
// check-text: not player text, a debug channel's id
pub const ROADS_HALF: &str = "cheat_roads_half";
/// Every road laid to its end.
// check-text: not player text, a debug channel's id
pub const ROADS_ALL: &str = "cheat_roads_all";
/// All that lays roads sold.
// check-text: not player text, a debug channel's id
pub const NO_SAND: &str = "cheat_roads_none";

/// Woodcutting's pet, come already.
// check-text: not player text, a debug channel's id
pub const PET: &str = "cheat_pet";
/// Woodcutting's pet two seconds of felling away.
// check-text: not player text, a debug channel's id
pub const PET_SOON: &str = "cheat_pet_soon";
/// Hours worked in every skill, and a pet from one in three.
// check-text: not player text, a debug channel's id
pub const PETS_SOME: &str = "cheat_pets_some";
/// Every pet.
// check-text: not player text, a debug channel's id
pub const PETS_ALL: &str = "cheat_pets_all";
/// Eight things that came rare or better, for the Collection's finds.
// check-text: not player text, a debug channel's id
pub const FINDS: &str = "cheat_finds";

/// Common things that stack in several qualities each, up to six.
// check-text: not player text, a debug channel's id
pub const MIXED: &str = "cheat_mixed";

/// Many alike of every tool, weapon and piece of gear, in six quality bands.
// check-text: not player text, a debug channel's id
pub const SPARES: &str = "cheat_spares";

/// Opens veins, partly mined.
// check-text: not player text, a debug channel's id
pub const VEINS: &str = "cheat_veins";
/// Trails followed a part of their way, and one to its end before.
// check-text: not player text, a debug channel's id
pub const TRAILS: &str = "cheat_trails";
/// Caskets to open, and a trail to follow.
// check-text: not player text, a debug channel's id
pub const TREASURE: &str = "cheat_treasure";

/// A homestead to look at: the first grade of every station and a hearth,
/// half a stone forge, and plenty of all that stations take, burn and fire.
// check-text: not player text, a debug channel's id
pub const HOMESTEAD: &str = "cheat_homestead";
/// The levels that open the homestead, and no more.
// check-text: not player text, a debug channel's id
pub const HOMESTEAD_NEW: &str = "cheat_homestead_new";
/// The last grade of every station.
// check-text: not player text, a debug channel's id
pub const HOMESTEAD_TOP: &str = "cheat_homestead_top";
/// The same with every project built, all that helps at home, a farm, a ranch
/// and pets.
// check-text: not player text, a debug channel's id
pub const HOMESTEAD_ALL: &str = "cheat_homestead_all";
/// One of each thing that gives something at home, Rare, Masterwork and Fabled in
/// turn.
// check-text: not player text, a debug channel's id
pub const HOMESTEAD_RARE: &str = "cheat_homestead_rare";
/// Fires picked for every hearth and loads in every other station, and work
/// begun at the first.
// check-text: not player text, a debug channel's id
pub const HOMESTEAD_LIT: &str = "cheat_homestead_lit";
/// No slot free in the bank.
// check-text: not player text, a debug channel's id
pub const FULL_BANK: &str = "cheat_no_room";
/// The hold full, of kinds the bank has none of.
// check-text: not player text, a debug channel's id
pub const HOLD: &str = "cheat_hold";
/// No log left in the bank: the forge's fire has nothing it burns unasked.
// check-text: not player text, a debug channel's id
pub const NO_LOGS: &str = "cheat_no_logs";

/// A seasoned fighter, with every kind of corpse to butcher.
// check-text: not player text, a debug channel's id
pub const HUNTER: &str = "cheat_hunter";
/// Blood, draughts of it and wishbones, one of the draughts drunk.
// check-text: not player text, a debug channel's id
pub const DRAUGHTS: &str = "cheat_draughts";
/// The first great beast turns up, by the level each does from, or the one whose
/// creature's id comes after it.
// check-text: not player text, debug channels' ids
pub const BEAST: &str = "cheat_beast";
/// The last of the great beasts.
// check-text: not player text, a debug channel's id
pub const KING: &str = "cheat_beast_sunder_king";
/// A young dragon and the three grown ones.
// check-text: not player text, debug channels' ids
pub const DRAGONS: [&str; 4] = [
    "cheat_beast_hollow_whelp",
    "cheat_beast_cinder_dragon",
    "cheat_beast_hollow_dragon",
    "cheat_beast_rime_dragon",
];

/// Skill for cloth, leather and alchemy, and things to look at on their
/// pages.
// check-text: not player text, a debug channel's id
pub const CLOTH: &str = "cheat_cloth";

/// Foraging at 5, which opens the first page a new world lacks.
// check-text: not player text, a debug channel's id
pub const OPENS: &str = "cheat_opens";

/// Every skill far enough for lessons, and the coins for some.
// check-text: not player text, a debug channel's id
pub const LESSONS: &str = "cheat_lessons";
/// Every skill's last lesson to learn, and too few coins for it.
// check-text: not player text, a debug channel's id
pub const LESSONS_LAST: &str = "cheat_lessons_last";
/// Every lesson learned.
// check-text: not player text, a debug channel's id
pub const LESSONS_ALL: &str = "cheat_lessons_all";

/// The level that opens the ranch, and what its first pen takes.
// check-text: not player text, a debug channel's id
pub const RANCH_NEW: &str = "cheat_ranch_new";
/// A ranch of a few weeks: pens, animals of every age, a den.
// check-text: not player text, a debug channel's id
pub const RANCH: &str = "cheat_ranch";
/// A ranch with every pen built, wide and full.
// check-text: not player text, a debug channel's id
pub const RANCH_FULL: &str = "cheat_ranch_full";

/// Coats of every kind: none of the last, all four of the first.
// check-text: not player text, a debug channel's id
pub const COATS: &str = "cheat_coats";

/// A goblin camp where the character fights, else in the last place open.
// check-text: not player text, a debug channel's id
pub const CAMP: &str = "cheat_camp";
/// A seasoned fighter and the strongest camp of the last place.
// check-text: not player text, a debug channel's id
pub const CAMP_STRONG: &str = "cheat_camp_strong";
/// One of each chest of that place's camp.
// check-text: not player text, a debug channel's id
pub const CAMP_CHESTS: &str = "cheat_camp_chests";
/// Tools of two metals beside the first ones: something to pick from.
// check-text: not player text, a debug channel's id
pub const METAL: &str = "cheat_metal";
/// Some of each ware, and some goods and tools of the work they help.
// check-text: not player text, a debug channel's id
pub const WARES: &str = "cheat_wares";
/// One of every tool there is, and the slots for them.
// check-text: not player text, a debug channel's id
pub const ALL_TOOLS: &str = "cheat_all_tools";

/// Every cheat channel's id.
pub const ALL: [&str; 76] = [
    LESSONS,
    LESSONS_LAST,
    LESSONS_ALL,
    COATS,
    RANCH_NEW,
    RANCH,
    RANCH_FULL,
    ROADS,
    ROADS_HALF,
    ROADS_ALL,
    NO_SAND,
    FINDS,
    OPENS,
    MIXED,
    SPARES,
    VEINS,
    TRAILS,
    TREASURE,
    HUNTER,
    DRAUGHTS,
    BEAST,
    KING,
    DRAGONS[0],
    DRAGONS[1],
    DRAGONS[2],
    DRAGONS[3],
    CLOTH,
    LUCKY,
    LUCKY_MASTERWORK,
    LUCKY_FABLED,
    RARES,
    SURES,
    PET,
    PET_SOON,
    PETS_SOME,
    PETS_ALL,
    GOODS,
    WORN,
    LOW,
    AWAY_1H,
    AWAY_3D,
    KIT_SLICE,
    SKILL_50,
    SKILL_99,
    GROVE,
    GROVE_ANCIENT,
    SEASONS[0],
    SEASONS[1],
    SEASONS[2],
    FARM,
    FARM_SHORT,
    HOARD,
    SELL_TOOLS,
    DISARM,
    TRAPS,
    FEAST,
    RESTED,
    GEAR,
    LONG_LIST,
    FIND_ALL,
    INGREDIENTS,
    HOMESTEAD,
    HOMESTEAD_TOP,
    HOMESTEAD_NEW,
    HOMESTEAD_ALL,
    HOMESTEAD_RARE,
    HOMESTEAD_LIT,
    FULL_BANK,
    HOLD,
    NO_LOGS,
    // After the levels that open the places.
    CAMP,
    CAMP_STRONG,
    CAMP_CHESTS,
    METAL,
    WARES,
    ALL_TOOLS,
];

/// How many recipes [`long_list`] gives a tab.
pub const LONG_LIST_OF: usize = 350;

/// `content` with [`LONG_LIST_OF`] recipes on one tab: the one that makes
/// the most food, or in a content that cooks nothing the most of anything.
/// Each new recipe is one of the tab's with another's ingredients added,
/// at a level of its own.
pub fn long_list(content: &Content) -> Content {
    let feeds = |def: &ActionDef| {
        let mut made = def.outputs.iter();
        made.any(|o| content.items.get(o.item).food.is_some())
    };
    let mut tabs: BTreeMap<_, Vec<&ActionDef>> = BTreeMap::new();
    for (_, def) in content.actions.iter() {
        if def.kind == ActionKind::Make && !def.hidden {
            tabs.entry((def.skill, &def.tab)).or_default().push(def);
        }
    }
    let base = tabs.into_values().max_by_key(|defs| {
        let food = defs.iter().filter(|def| feeds(def)).count();
        (food, defs.len())
    });
    let base = base.unwrap_or_default();
    let mut long = content.clone();
    let named = |key: String| content.text.get(&key).cloned().unwrap_or_default();
    let mut made = Vec::new();
    for n in base.len()..LONG_LIST_OF {
        let (own, other) = (base[n % base.len()], base[(n * 5 + 3) % base.len()]);
        let level = u32::try_from(n * 7 % 95).unwrap_or(0);
        let mut def = own.clone();
        def.id = format!("{}_{n}", own.id);
        def.difficulty = Pts::points(level);
        def.requires = vec![Req::Skill(own.skill, Pts::points(level))];
        let added = other.inputs.iter().find(|i| !own.inputs.contains(i));
        let with = added.map_or_default(|input| match input {
            Input::Item { item, .. } => named(format!("item.{}", content.items.get(*item).id)),
            Input::Tag { tag, .. } => named(format!("tag.{}", content.tags.name(*tag))),
        });
        def.inputs.extend(added.cloned());
        let name = named(format!("action.{}", own.id));
        let name = match with.as_str() {
            "" => name,
            with => format!("{name}, {}", with.to_lowercase()),
        };
        long.text.insert(format!("action.{}", def.id), name);
        made.push((def.id.clone(), def));
    }
    let actions = content.actions.iter();
    let actions = actions.map(|(_, def)| (def.id.clone(), def.clone()));
    long.actions = Table::new(actions.chain(made));
    long.index();
    long
}

/// What [`HOARD`] puts in the bank: each item once, its quality, rarity,
/// count and wear going round lists of their own lengths.
fn hoard(sim: &Sim) -> Vec<Command> {
    use rules::state::Rarity::{Common, Fantastic, Rare, Supreme};
    const QL: [u32; 7] = [
        623_400, 184_200, 447_100, 912_500, 281_900, 968_800, 735_000,
    ];
    const RARITY: [rules::state::Rarity; 9] = [
        Common, Common, Rare, Common, Supreme, Common, Common, Fantastic, Common,
    ];
    const COUNT: [u32; 5] = [240, 18, 1_350, 64, 7];
    let items = sim.content.items.iter();
    items
        .enumerate()
        .map(|(n, (item, def))| {
            Command::Cheat(CheatCmd::Stock {
                item,
                rarity: RARITY[n % RARITY.len()],
                count: if def.stack { COUNT[n % COUNT.len()] } else { 1 },
                ql: Ql(QL[n % QL.len()]),
                best: Ql(QL[n % QL.len()] + if n % 4 == 0 { 30_000 } else { 0 }),
            })
        })
        .collect()
}

/// What [`TRAPS`] puts in the bank: some of each kind.
fn traps(sim: &Sim) -> Vec<Command> {
    let items = sim
        .content
        .items
        .iter()
        .filter(|(_, def)| def.trap.is_some());
    let grants = items.zip(0..).map(|((item, _), n)| {
        Command::Cheat(CheatCmd::Grant {
            item,
            count: 12 + 9 * n,
            ql: Ql((20 + 7 * n) * Ql::SCALE),
        })
    });
    grants.collect()
}

/// What [`MIXED`] puts in a bank with room for it: of each thing that stacks, two to six
/// quality bands.
fn mixed(sim: &Sim) -> Vec<Command> {
    let items = sim.content.items.iter().filter(|(_, def)| def.stack);
    let lots = items.enumerate().flat_map(|(n, (item, _))| {
        let some = LOTS.iter().take(2 + n % 5);
        some.map(move |&lot| lot_of(item, lot))
    });
    let room = Command::Cheat(CheatCmd::Slots(2_000));
    std::iter::once(room).chain(lots).collect()
}

/// What [`SPARES`] puts in a bank: of each thing that is kept one by one, all six bands.
fn spares(sim: &Sim) -> Vec<Command> {
    let items = sim.content.items.iter().filter(|(_, def)| !def.stack);
    let lots = items.flat_map(|(item, _)| LOTS.map(|lot| lot_of(item, lot)));
    lots.collect()
}

/// A quality of each band, and how many there are of it.
const LOTS: [(u32, u32); 6] = [
    (274_000, 340),
    (461_200, 85),
    (125_000, 12),
    (683_300, 1_240),
    (881_000, 26),
    (972_500, 4),
];

/// Puts `count` common units of `item`, of quality `ql`, in the bank.
fn lot_of(item: ItemId, (ql, count): (u32, u32)) -> Command {
    Command::Cheat(CheatCmd::Stock {
        item,
        rarity: rules::state::Rarity::Common,
        count,
        ql: Ql(ql),
        best: Ql(ql),
    })
}

/// What [`HOLD`] does: two in three of the kinds it puts there are of quite another
/// amount and quality.
fn hold(sim: &mut Sim) {
    let content = &sim.content;
    let bank = &mut sim.world.bank;
    let kinds = content.items.iter().filter(|(item, def)| {
        let plain = def.stack && !content.in_pantry(*item);
        plain && bank_cmd::sold(content, *item) && bank.plain(*item) == 0
    });
    // Far from one another in the list: not ten kinds of the same.
    let kinds = kinds.step_by(9).zip(LOTS.into_iter().cycle());
    let kinds = kinds.map(|((item, _), (ql, count))| {
        let lot = Lot::of(count.into(), Ql(ql));
        let units = Stack::of_lots(lot, &[lot], Ql(ql));
        (StackKey::common(item), units)
    });
    let most = usize::from(content.tuning.start.hold_kinds);
    let kinds: Vec<_> = kinds.take(most).collect();
    bank.hold = kinds;
}

/// What [`FARM_SHORT`] does.
fn farm_short(sim: &mut Sim) {
    let plots = (0..).zip(&sim.world.farm.plots);
    let longest = plots.max_by_key(|(_, plot)| plot.steps().len());
    if let Some((plot, _)) = longest {
        let given = FarmCmd::RotateAll { plot };
        let _ = sim.apply_to(&Command::Farm(given), &mut Discard);
    }
    let crops = sim.content.crops.iter();
    let seed: Vec<ItemId> = crops.map(|(_, crop)| crop.plant).collect();
    let stacks = &mut sim.world.bank.stacks;
    stacks.retain(|key, _| !seed.contains(&key.item));
}

/// The widgets a click channel names.
// check-text: not player text, the click channels' names of widgets
const WIDGETS: [(&str, WidgetKey); 24] = [
    ("ranch", widget::RANCH),
    ("pet", widget::PET),
    ("find", widget::FIND),
    ("sidebar", widget::SIDEBAR),
    ("grove", widget::GROVE),
    ("tab", widget::TAB),
    ("card", widget::CARD),
    ("recipe", widget::RECIPE),
    ("slot", widget::SLOT),
    ("button", widget::BUTTON),
    ("offer", widget::OFFER),
    ("modal", widget::MODAL),
    ("toast", widget::TOAST),
    ("creature", widget::CREATURE),
    ("place", widget::PLACE),
    ("header", widget::HEADER),
    ("scroll", widget::SCROLL),
    ("road", widget::ROAD),
    ("home", widget::HOMESTEAD),
    ("yard", widget::YARD),
    ("cloth", widget::CLOTH),
    ("need", widget::NEED),
    ("almanac", widget::ALMANAC),
    ("guide", widget::GUIDE),
];

/// A click of a click channel, not yet played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Click {
    /// What it lands on.
    widget: WidgetKey,
    /// Which: a number, a sidebar row's id, a tab's or the tag of a recipe's need.
    item: String,
    /// Whether it is a right-click.
    right: bool,
    /// Whether `item` is typed in the page's search box instead.
    typed: bool,
}

impl Click {
    /// What it types, if it does.
    pub fn typed(&self) -> Option<&str> {
        self.typed.then_some(self.item.as_str())
    }

    /// The pointer of the click on `view`, and whether it is another
    /// button's; none for a sidebar row that isn't there.
    pub fn pointer(&self, view: &ShellView) -> Option<(PointerInput, bool)> {
        let item = self.item.parse().ok().or_else(|| {
            if self.widget == widget::TAB {
                let mut tabs = view.page.tabs().iter();
                return u32::try_from(tabs.position(|t| t.id == self.item)?).ok();
            }
            if let (widget::ALMANAC, PageView::Almanac(book)) = (self.widget, &view.page) {
                // The first thing named so, whatever its number is.
                let mut links = book.links();
                // check-text: not a data name, the view's words
                let named = |row: &&Row| row.name.to_lowercase().replace(' ', "_") == self.item;
                return Some(links.find(named)?.leads.hit(0));
            }
            if self.widget == widget::ALMANAC {
                // The book at the page's head, or on the sheet of what is picked.
                let head = view.header.skill.as_ref().filter(|_| self.item == HEAD);
                let sheet = match &view.page {
                    PageView::Workbench(bench) => bench.detail.as_ref().map(|d| &d.icon),
                    PageView::Bank(bank) => bank.detail.as_ref().map(|d| &d.icon),
                    _ => None,
                };
                let sheet = sheet.filter(|_| self.item == SHEET).and_then(|i| i.book);
                return Some(head.and_then(|skill| skill.book).or(sheet)?.hit(0));
            }
            if self.widget == widget::NEED {
                // The tool at the page's head, by its kind.
                let tool = view.header.tool.as_ref().map(|tool| &tool.need);
                let kind = format!("tool.{}", self.item);
                if let Some(tool) = tool.filter(|need| need.want == kind) {
                    return Some(tool.hit);
                }
                // Any of a kind a recipe takes, by its tag, or one thing by its id.
                let PageView::Workbench(bench) = &view.page else {
                    return None;
                };
                let detail = bench.detail.as_ref()?;
                // Or what it is better with.
                let ware = detail.ware.as_ref().map(|ware| &ware.need);
                if let Some(ware) = ware.filter(|_| self.item == WARE) {
                    return Some(ware.hit);
                }
                // The fuel of the station's fire.
                if let Some(fuel) = detail.fuel.as_ref().filter(|_| self.item == FIRE) {
                    return Some(fuel.need.hit);
                }
                let own = format!("tag.{}", self.item);
                let one = format!("item.{}", self.item);
                let mut inputs = detail.inputs.iter();
                let asked = inputs.find(|input| [&own, &one].contains(&&input.need.want));
                return Some(asked?.need.hit);
            }
            let mut rows = view.sidebar.rows.iter();
            let row = rows.position(|r| r.kind != RowKind::Group && r.id == self.item)?;
            u32::try_from(row).ok()
        })?;
        let hit = Hit::new(Rect::new(0, 0, 1, 1), self.widget, item);
        let mut pointer = PointerInput::at(0, 0);
        pointer.over = Some(hit);
        if !self.right {
            pointer.clicked = Some(hit);
            pointer.released = true;
        }
        Some((pointer, self.right))
    }
}

/// What a click on the ware of the open recipe names.
// check-text: not player text, the click channels' own word
const WARE: &str = "ware";
/// What a click on the fuel of the forge's fire names.
// check-text: not player text, the click channels' own word
const FIRE: &str = "fire";
/// The Almanac's book beside a page's name.
// check-text: not player text, the click channels' own word
const HEAD: &str = "head";
/// The one on the sheet of what is picked.
// check-text: not player text, the click channels' own word
const SHEET: &str = "sheet";
/// What a step that types is named.
// check-text: not player text, the click channels' own word
const TYPE: &str = "type";

/// The clicks of channel `id`, in order (one that names no widget is left
/// out).
pub fn clicks(id: &str) -> Vec<Click> {
    let steps = id.strip_prefix(CLICK).unwrap_or_default();
    steps
        .split("__")
        .filter_map(|step| {
            let plain = step.strip_prefix("right_");
            let (name, item) = plain.unwrap_or(step).split_once('_')?;
            let typed = name == TYPE;
            let found = WIDGETS.iter().find(|(n, _)| *n == name);
            let widget = found.map(|(_, widget)| *widget);
            Some(Click {
                widget: widget.or(typed.then_some(widget::BUTTON))?,
                item: item.to_owned(),
                right: plain.is_some(),
                typed,
            })
        })
        .collect()
}

/// How many of each input the kit gives per one an action takes.
const KIT_STOCK: u32 = 20;
/// The quality of what the kit gives.
const KIT_QL: Ql = Ql(20 * Ql::SCALE);

/// What [`GOODS`] gives: the first of each kind of thing upgrades take.
fn goods(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;
    let all = content.improve.iter().flat_map(|(_, profile)| {
        let steps = profile.steps.iter().filter_map(|s| match s.uses {
            ImproveStep::Material(tag) => Some(tag),
            ImproveStep::Tool(_) | ImproveStep::Inputs => None,
        });
        steps.chain([profile.restore])
    });
    let first = |tag| {
        let mut of = content.items_with_tag.get(&tag)?.iter().copied();
        of.find(|&item| !content.items.get(item).asked.contains(&tag))
    };
    let items: std::collections::BTreeSet<_> = all.filter_map(first).collect();
    let grant = |item| {
        let ql = Ql(40 * Ql::SCALE);
        Command::Cheat(CheatCmd::Grant {
            item,
            count: 400,
            ql,
        })
    };
    items.into_iter().map(grant).collect()
}

/// What [`LOW`] does.
// check-text: not player text, skills' and items' ids
fn low(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;

    let skill = |id: &str| content.skills.find(id).map(|(skill, _)| skill);
    let raised = ["smithing", "blacksmithing", "carpentry"]
        .into_iter()
        .filter_map(skill);
    let raised = raised.map(|skill| {
        let to = Pts::points(8);
        Command::Cheat(CheatCmd::SetSkill { skill, to })
    });
    let few = [("animal_fat", 3), ("rock_shard", 9)].into_iter();
    let few = few.filter_map(|(id, count)| {
        let (item, _) = content.items.find(id)?;
        let ql = KIT_QL;
        Some(Command::Cheat(CheatCmd::Grant { item, count, ql }))
    });
    raised.chain(few).collect()
}

/// What [`CLOTH`] does.
// check-text: not player text, skills' and items' ids
fn cloth(sim: &Sim) -> Vec<Command> {
    const SKILLS: [(&str, u32); 6] = [
        ("foraging", 12),
        ("fighting", 12),
        ("cloth_tailoring", 26),
        ("leatherworking", 32),
        ("alchemy", 30),
        ("healing", 24),
    ];
    const THINGS: [(&str, u32, u32); 33] = [
        ("spindle", 1, 34),
        ("lap_loom", 1, 31),
        ("needle", 1, 36),
        ("flat_iron", 1, 28),
        ("mortar", 1, 30),
        ("nettles", 90, 31),
        ("string", 60, 33),
        ("cord", 24, 32),
        ("rope", 9, 30),
        ("cloth_nettle", 30, 35),
        ("thread_nettle", 40, 34),
        ("cloth_wool", 12, 29),
        ("thread_wool", 9, 28),
        ("wool", 30, 40),
        ("rawhide", 34, 33),
        ("log_oak", 50, 30),
        ("leather", 26, 31),
        ("laces", 40, 32),
        ("bandage", 210, 30),
        ("sage_dressing", 120, 28),
        ("honey_dressing", 412, 33),
        ("nettle_salve", 30, 30),
        ("chamomile_salve", 14, 27),
        ("mint_tonic", 6, 29),
        ("sage_tonic", 3, 31),
        ("mint", 40, 32),
        ("honey", 20, 34),
        ("sage", 60, 33),
        ("leather_jerkin", 1, 26),
        ("leather_boots", 1, 22),
        ("nettle_cap", 1, 24),
        ("kitchen_apron", 1, 27),
        ("net_bag", 1, 25),
    ];
    let content = &sim.content;
    let raised = SKILLS.into_iter().filter_map(|(id, to)| {
        let (skill, _) = content.skills.find(id)?;
        let to = Pts::points(to);
        Some(Command::Cheat(CheatCmd::SetSkill { skill, to }))
    });
    let given = THINGS.into_iter().filter_map(|(id, count, ql)| {
        let (item, _) = content.items.find(id)?;
        let ql = Ql(ql * Ql::SCALE);
        Some(Command::Cheat(CheatCmd::Grant { item, count, ql }))
    });
    raised.chain(given).collect()
}

/// What [`GROVE`] does, and [`GROVE_ANCIENT`] where `late`: each wood that is open at a place
/// of its own, planted and left for nine hours; then one more, just planted. Or for thirty.
fn trees(sim: &Sim, late: bool) -> Vec<Command> {
    let content = &sim.content;
    let Some(round) = grove::round(content) else {
        return Vec::new();
    };
    let skill = content.actions.get(round).skill;
    let to = Pts::points(if late { grove::ANCIENT_FROM.into() } else { 50 });
    let mut out = vec![Command::Cheat(CheatCmd::SetSkill { skill, to })];
    let woods = content.actions.iter();
    let woods = woods.filter(|(_, def)| def.tree.is_some() && level_of(def) <= to);
    let woods: Vec<_> = woods.map(|(id, _)| id).collect();
    let cuttings = woods.iter().filter_map(|&w| grove::cutting(content, w));
    out.extend(cuttings.map(|item| {
        let (count, ql) = (6, KIT_QL);
        Command::Cheat(CheatCmd::Grant { item, count, ql })
    }));
    let see_to = |minutes: u32| {
        let start = Command::Start {
            action: round,
            target: None,
            until: Until::Due,
        };
        let steps = minutes * 60 * 60;
        [start, Command::Advance { steps }]
    };
    for (place, &wood) in (0u8..).zip(woods.iter().take(7)) {
        let wood = Some(wood);
        out.push(Command::Grove(GroveCmd::Wish { place, wood }));
        let when = match (late, place % 2) {
            (true, 0) => Fell::Ancient,
            (false, 0) => Fell::Grown,
            _ => Fell::Old,
        };
        if when != Fell::Grown {
            out.push(Command::Grove(GroveCmd::Fell { place, when }));
        }
    }
    for _ in 0..if late { 3 } else { 0 } {
        out.extend(see_to(420));
    }
    out.extend(see_to(540));
    if late {
        // What is ready stands there still.
        return out;
    }
    let first = woods.first().copied();
    out.push(Command::Grove(GroveCmd::Wish {
        place: 7,
        wood: first,
    }));
    out.extend(see_to(1));
    out
}

/// What [`FARM`] does: seed of each crop, two more fields and a bed, then a
/// round of the first eight and five hours for them to grow.
// check-text: not player text, items' and crops' ids
fn crops(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;
    let Some(skill) = farm::skill_of(content, false) else {
        return Vec::new();
    };
    let to = Pts::points(30);
    let mut out = vec![Command::Cheat(CheatCmd::SetSkill { skill, to })];
    if let Some((skill, _)) = content.skills.find("foraging") {
        out.push(Command::Cheat(CheatCmd::SetSkill { skill, to }));
    }
    let give = |id: &str, count: u32| {
        let (item, _) = content.items.find(id)?;
        let ql = KIT_QL;
        Some(Command::Cheat(CheatCmd::Grant { item, count, ql }))
    };
    let seed = content.crops.iter().map(|(_, c)| c);
    let seed = seed.filter(|c| c.level <= to).map(|c| {
        let item = c.plant;
        let (count, ql) = (c.seed * 6, KIT_QL);
        Command::Cheat(CheatCmd::Grant { item, count, ql })
    });
    out.extend(seed);
    let made = [
        ("plank_oak", 90),
        ("nails", 200),
        ("moonstone", 120),
        ("turf", 40),
    ];
    out.extend(made.into_iter().filter_map(|(id, n)| give(id, n)));
    if let Some((stone, _)) = content.items.find("moonstone") {
        out.push(Command::Bank(BankCmd::Sell {
            what: rules::command::Holding::Stack(rules::state::StackKey::common(stone)),
            count: 120,
        }));
        for garden in [false, false, true] {
            out.push(Command::Farm(FarmCmd::Clear { garden }));
        }
    }
    let rows = [
        (0, "onion"),
        (1, "barley"),
        (2, "potato"),
        (3, "wheat"),
        (4, "sage"),
        (5, "blackberry"),
        (6, "flax"),
        (8, "hops"),
    ];
    for (plot, id) in rows {
        let crop = content.crops.find(id).map(|(id, _)| id);
        out.extend(crop.map(|crop| {
            let crop = Some(crop);
            Command::Farm(FarmCmd::Plan { plot, crop })
        }));
    }
    let first = farm::work_of(content, false);
    out.extend(first.map(|action| Command::Start {
        action,
        target: None,
        until: Until::Due,
    }));
    let steps = 5 * 60 * 60 * 60;
    out.push(Command::Advance { steps });
    out
}

/// The level of its own skill `def` asks for.
fn level_of(def: &ActionDef) -> Pts {
    let own = def.requires.iter().filter_map(|r| match r {
        Req::Skill(skill, at) if *skill == def.skill => Some(*at),
        _ => None,
    });
    own.max().unwrap_or(Pts::ZERO)
}

/// Leaves the trail that ends in a sure material a sign from its end.
fn near_the_end(sim: &mut Sim) {
    let content = &sim.content;
    let trails = content.actions.iter();
    let mut trails = trails.filter_map(|(id, def)| Some((id, def.trail?)));
    let sure = trails.find(|(_, (_, item, _))| rules::rarity::sure::is_sure(content, *item));
    if let Some((id, (of, ..))) = sure {
        sim.world.trails.signs.insert(id, of - 1);
    }
}

/// What [`SURES`] gives.
fn sures(sim: &Sim) -> Vec<Command> {
    let all = sim.content.items.iter();
    let all = all.filter(|(_, def)| !def.sure_for.is_empty());
    let ql = Ql(45 * Ql::SCALE);
    let stock = |(item, _)| CheatCmd::Stock {
        item,
        rarity: Rarity::Rare,
        count: 1,
        ql,
        best: ql,
    };
    all.map(stock).map(Command::Cheat).collect()
}

/// What [`RARES`] gives.
// check-text: not player text, items' ids
fn rares(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;
    let all = [
        ("log_birch", Rarity::Common, 40),
        ("log_birch", Rarity::Rare, 2),
        ("log_oak", Rarity::Supreme, 1),
        ("plank_birch", Rarity::Common, 40),
        ("plank_birch", Rarity::Rare, 2),
        ("plank_oak", Rarity::Supreme, 1),
        ("nails", Rarity::Common, 60),
        ("nails", Rarity::Rare, 200),
        ("handle", Rarity::Common, 6),
        ("hatchet", Rarity::Fantastic, 1),
    ];
    let stock = |(id, rarity, count): (&str, Rarity, u32)| {
        let (item, _) = content.items.find(id)?;
        let ql = Ql(32 * Ql::SCALE);
        Some(Command::Cheat(CheatCmd::Stock {
            item,
            rarity,
            count,
            ql,
            best: ql,
        }))
    };
    all.into_iter().filter_map(stock).collect()
}

/// What [`HOMESTEAD_RARE`] gives.
fn rare_home(sim: &Sim) -> Vec<Command> {
    let tiers = [Rarity::Rare, Rarity::Supreme, Rarity::Fantastic];
    let all = sim.content.items.iter();
    let all = all.filter(|(_, def)| def.home.as_ref().is_some_and(|h| !h.mods.is_empty()));
    let ql = Ql(64 * Ql::SCALE);
    all.zip(tiers.into_iter().cycle())
        .map(|((item, _), rarity)| {
            Command::Cheat(CheatCmd::Stock {
                item,
                rarity,
                count: 1,
                ql,
                best: ql,
            })
        })
        .collect()
}

/// What [`WORN`] gives: items by id, each with its quality and its best.
// check-text: not player text, items' ids
const WORN_TOOLS: [(&str, u32, u32); 3] = [
    ("pickaxe", 19, 31),
    ("hatchet", 24, 27),
    ("shortsword", 27, 33),
];
/// What [`METAL`] gives, in the same way.
// check-text: not player text, items' ids
const METAL_TOOLS: [(&str, u32, u32); 5] = [
    ("hatchet_bronze", 28, 28),
    ("hatchet_steel", 41, 44),
    ("pickaxe_bronze", 22, 22),
    ("hammer_steel", 38, 38),
    ("hammer_black_bronze", 35, 35),
];

/// What [`WARES`] gives.
// check-text: not player text, items' ids
fn wares(sim: &Sim) -> Vec<Command> {
    const GOODS: [(&str, u32, u32); 14] = [
        ("clay_bowl", 14, 31),
        ("clay_jar", 9, 44),
        ("clay_jug", 6, 38),
        ("crucible", 3, 52),
        ("cooking_pot", 1, 33),
        ("carrot", 400, 28),
        ("onion", 400, 26),
        ("sage", 400, 35),
        ("sloe", 60, 24),
        ("lump_iron", 60, 41),
        ("charcoal", 60, 37),
        ("nettles", 60, 31),
        ("mint", 60, 29),
        ("honey", 30, 34),
    ];
    let grant = |&(id, count, ql): &(&str, u32, u32)| {
        let (item, _) = sim.content.items.find(id)?;
        let ql = Ql(ql * Ql::SCALE);
        Some(Command::Cheat(CheatCmd::Grant { item, count, ql }))
    };
    GOODS.iter().filter_map(grant).collect()
}

/// What [`ALL_TOOLS`] gives.
fn all_tools(sim: &Sim) -> Vec<Command> {
    let items = sim.content.items.iter();
    let tools = items.filter(|(_, def)| def.tool.is_some() && !def.stack);
    let tools = (0u32..).zip(tools).map(|(n, (item, _))| {
        let ql = Ql((30 + n * 17 % 25) * Ql::SCALE);
        Command::Cheat(CheatCmd::Stock {
            item,
            rarity: rules::state::Rarity::Common,
            count: 1,
            ql,
            best: ql,
        })
    });
    let slots = Command::Cheat(CheatCmd::Slots(400));
    std::iter::once(slots).chain(tools).collect()
}

/// Each of `all` in the bank.
fn stock(sim: &Sim, all: &[(&str, u32, u32)]) -> Vec<Command> {
    let stock = |&(id, ql, best): &(&str, u32, u32)| {
        let (item, _) = sim.content.items.find(id)?;
        Some(Command::Cheat(CheatCmd::Stock {
            item,
            rarity: rules::state::Rarity::Common,
            count: 1,
            ql: Ql(ql * Ql::SCALE),
            best: Ql(best * Ql::SCALE),
        }))
    };
    all.iter().filter_map(stock).collect()
}

/// What the cheat `id` of the pets does: hours worked, and pets that come.
// check-text: not player text, a skill's id
fn pets(sim: &Sim, id: &str) -> Vec<Command> {
    let worked = |skill, steps| Command::Cheat(CheatCmd::Worked { skill, steps });
    let comes = |skill| Command::Cheat(CheatCmd::Pet(skill));
    if id == PET || id == PET_SOON {
        let Some((skill, _)) = sim.content.skills.find("woodcutting") else {
            return Vec::new();
        };
        let due = sim.content.pets.get(&skill).map_or_default(|pet| {
            let tuning = &sim.content.tuning.pets;
            rules::pets::due(tuning, sim.world.seed, pet)
        });
        let had = sim.world.pets.worked(skill).0 + rules::Steps::secs(2).0;
        let hours = worked(skill, rules::Steps(due.0.saturating_sub(had)));
        return if id == PET {
            vec![hours, comes(skill)]
        } else {
            vec![hours]
        };
    }
    let all = (0u64..).zip(collection::skills(sim));
    let each = all.flat_map(|(n, skill)| {
        let hours = rules::Steps((n * 47 % 640 + 3) * rules::pets::HOUR);
        let came = id == PETS_ALL || n % 3 == 0;
        std::iter::once(worked(skill, hours)).chain(came.then(|| comes(skill)))
    });
    each.collect()
}

/// What [`GEAR`] gives: four of the things that go in each slot, from the
/// cheapest to the dearest, the cheaper ones better.
fn wardrobe(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;
    let of = |slot| {
        let items = content.items.iter();
        let fits = items.filter(|(_, d)| d.equip.as_ref().is_some_and(|e| e.slot == slot));
        let mut fits: Vec<_> = fits.map(|(item, d)| (d.value, item)).collect();
        fits.sort_unstable();
        let last = fits.len().saturating_sub(1);
        (1..=4).filter_map(move |n| {
            let (_, item) = fits.get(last * n / 4)?;
            let ql = Ql(u32::try_from(90 - n * 11).ok()? * Ql::SCALE);
            Some(Command::Cheat(CheatCmd::Stock {
                item: *item,
                rarity: rules::state::Rarity::Common,
                count: 1,
                ql,
                best: ql,
            }))
        })
    };
    content.slots.ids().flat_map(of).collect()
}

/// What [`HUNTER`] does.
fn hunter(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;
    let corpse = content.tags.get(rules::content::pantry::CORPSE);
    let corpses = corpse.and_then(|tag| content.items_with_tag.get(&tag));
    let grant = |(n, &item): (u32, _)| {
        Command::Cheat(CheatCmd::Grant {
            item,
            count: 3 + n * 7 % 40,
            ql: Ql(60 * Ql::SCALE),
        })
    };
    let corpses = (0..).zip(corpses.into_iter().flatten()).map(grant);
    let hunter = Command::Cheat(CheatCmd::Hunter);
    std::iter::once(hunter).chain(corpses).collect()
}

/// The box of the great beast that leaves the most, as if it was beaten now.
fn show_won(ui: &mut UiState, sim: &Sim) {
    use crate::pages::hunt::{Won, leaves};
    let content = &sim.content;
    let beasts = content.creatures.iter().map(|(id, _)| id);
    let beasts = beasts.filter(|&id| rules::hunt::uniques::home(content, id).is_some());
    let all = beasts.map(|beast| (beast, leaves(content, beast)));
    if let Some((beast, goods)) = all.max_by_key(|(_, goods)| goods.len()) {
        ui.open(ModalOpen::Won(Won {
            beast,
            coins: 98_76_54,
            goods: goods.into_iter().map(|item| (item, 12)).collect(),
        }));
    }
}

/// The toast of the great beast that is here, as if it came now.
fn show_beast(ui: &mut UiState, sim: &Sim, text: &Text<'_>) {
    let here = sim.world.hunt.uniques.here;
    let came = here.map(|h| BeastEvent::Came {
        beast: h.creature,
        area: h.area,
    });
    let came: Vec<_> = came.map(Event::Beast).into_iter().collect();
    for (part, icon) in toasts::parts(&came, sim, text) {
        ui.toasts.add_with(part, icon);
    }
}

/// What [`DRAUGHTS`] does.
fn draughts(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;
    let tagged = |id: &str| {
        let tag = content.tags.get(id);
        let items = tag.and_then(|tag| content.items_with_tag.get(&tag));
        items.cloned().unwrap_or_default()
    };
    // check-text: not player text, tags
    let all = ["blood", "draught", "wishbone"].map(tagged).concat();
    let grant = |&item: &rules::ids::ItemId| {
        Command::Cheat(CheatCmd::Grant {
            item,
            count: 2,
            ql: KIT_QL,
        })
    };
    // check-text: not player text, an item's id
    let first = content.items.names.get("draught_woodcutting");
    let drink = first.map(|item| {
        let tier = sim.world.bank.tier_of(item, KIT_QL);
        let rarity = Rarity::Common;
        Command::Draught(DraughtCmd::Drink(rules::state::StackKey {
            item,
            rarity,
            tier,
        }))
    });
    all.iter().map(grant).chain(drink).collect()
}

/// What [`BEAST`] and the channels that begin with it do.
fn beast(sim: &Sim, id: &str) -> Vec<Command> {
    let areas = sim.content.areas.iter();
    let all = areas.flat_map(|(_, def)| &def.beasts);
    let named = id
        .strip_prefix(BEAST)
        .and_then(|rest| rest.strip_prefix('_'));
    let which = match named {
        Some(creature) => sim.content.creatures.names.get(creature),
        None => all.min_by_key(|(_, from)| *from).map(|(c, _)| *c),
    };
    let turn_up = which.map(|c| Command::Cheat(CheatCmd::Beast(c)));
    turn_up.into_iter().collect()
}

/// What [`KIT_SLICE`] gives.
fn kit(sim: &Sim) -> Vec<Command> {
    let content = &sim.content;
    let mut grants: Vec<(rules::ids::ItemId, u32)> = content
        .items
        .iter()
        .filter(|(item, def)| def.tool.is_some() && !sim.world.bank.owns(*item))
        .map(|(item, _)| (item, 1))
        .collect();
    for (_, action) in content.actions.iter() {
        let parts = action.project.iter();
        let parts = parts.flat_map(|&p| &content.projects.get(p).parts);
        let parts = parts.flat_map(|part| &part.inputs);
        for input in action.inputs.iter().chain(parts) {
            let wanted = match input {
                Input::Item { item, count, .. } => Some((*item, *count)),
                Input::Tag { tag, count, .. } => content
                    .items_with_tag
                    .get(tag)
                    .and_then(|items| crate::pages::plainest(content, items))
                    .map(|item| (item, *count)),
            };
            if let Some((item, count)) = wanted
                && !grants.iter().any(|(i, _)| *i == item)
            {
                grants.push((item, count.saturating_mul(KIT_STOCK)));
            }
        }
    }
    let room = std::iter::once(Command::Cheat(CheatCmd::Slots(2_000)));
    let grants = grants.into_iter().map(|(item, count)| {
        Command::Cheat(CheatCmd::Grant {
            item,
            count,
            ql: KIT_QL,
        })
    });
    room.chain(grants).collect()
}

/// What the ranch's channels do. A content without animals stays as it is.
// check-text: not player text, skills', items' and animals' ids
fn ranch(sim: &mut Sim, id: &str) {
    use rules::ranch::{RanchCmd, breed, pens};
    let content = sim.content.clone();
    let t = &content.tuning.ranch;
    let Some((_, nails, _)) = t.built_of else {
        return;
    };
    let level = match id {
        RANCH_NEW => 0,
        RANCH => 50,
        _ => 90,
    };
    let mut set = |name: &str, to: u32| {
        if let Some((skill, _)) = content.skills.find(name) {
            sim.world.skills[usize::from(skill.0)] = Pts::points(to);
        }
    };
    set("carpentry", level.max(8));
    set("ranching", level.max(1));
    let many = if level == 0 { 40 } else { 9_000 };
    for name in ["plank_birch", "shaft", "hay"] {
        if let Some((item, _)) = content.items.find(name) {
            sim.world.grant(&content, item, many, KIT_QL);
        }
    }
    sim.world.grant(&content, nails, many, KIT_QL);
    if level == 0 {
        return;
    }
    let purse = std::mem::replace(&mut sim.world.coins, rules::Coins(900_000_000));
    let mut run = |command: Command| sim.apply_to(&command, &mut Discard).is_ok();
    while run(Command::Ranch(RanchCmd::BuildPen)) {}
    let kinds: &[&str] = if level < 90 {
        &["hen", "sheep", "cow", "goat"]
    } else {
        &[
            "hen", "goat", "goose", "sheep", "cow", "pig", "horse", "cow",
        ]
    };
    for (pen, name) in (0u8..).zip(kinds) {
        let Some((species, _)) = content.species.find(name) else {
            continue;
        };
        if level == 90 {
            run(Command::Ranch(RanchCmd::Widen { pen }));
        }
        for n in 0..if level == 90 { 6 } else { 3 - pen % 2 } {
            let female = n != 1;
            run(Command::Ranch(RanchCmd::Buy {
                pen,
                species,
                female,
            }));
        }
    }
    let animals = sim.world.ranch.animals.iter();
    let all: Vec<_> = animals.map(|(id, a)| (*id, a.female, a.home)).collect();
    for pen in pens(&sim.world) {
        let of = |female| all.iter().find(|(_, f, p)| (*f, *p) == (female, pen));
        if let (Some(mother), Some(father)) = (of(true), of(false)) {
            let (mother, father) = (mother.0, father.0);
            let pair = Command::Ranch(RanchCmd::Pair { mother, father });
            let _ = sim.apply_to(&pair, &mut Discard);
        }
    }
    for name in ["stray_dog", "black_wolf"] {
        if let Some((species, def)) = content.species.find(name) {
            sim.world.ranch.trust.insert(species, def.trust);
        }
    }
    let fed = Command::Ranch(RanchCmd::Feed { pen: None });
    for command in [fed, Command::Advance { steps: 9 * 216_000 }] {
        let _ = sim.apply_to(&command, &mut Discard);
    }
    if let Some((fox, _)) = content.species.find("fox") {
        sim.world.ranch.trust.insert(fox, 212);
        debug_assert!(breed::trust(&content, &sim.world, fox).0 > 0);
    }
    sim.world.coins = purse;
    if level == 90 {
        // One with all it can have, and every kind in the book.
        if let Some(ewe) = sim.world.ranch.animals.values_mut().nth(18) {
            ewe.traits = content.traits.names.ids().take(4).collect();
        }
        for species in content.species.names.ids() {
            sim.world.ranch.book.entry(species).or_default();
        }
    }
}

/// The commands of cheat `id` on `sim`'s world (none for an id that is no
/// cheat).
pub fn commands(sim: &Sim, id: &str) -> Vec<Command> {
    let content = &sim.content;
    match id {
        AWAY_1H => vec![Command::Away { seconds: 3_600 }],
        AWAY_3D => vec![Command::Away {
            seconds: 3 * 86_400,
        }],
        HOARD => hoard(sim),
        LUCKY => vec![Command::Cheat(CheatCmd::Lucky(Rarity::Rare))],
        LUCKY_MASTERWORK => vec![Command::Cheat(CheatCmd::Lucky(Rarity::Supreme))],
        LUCKY_FABLED => vec![Command::Cheat(CheatCmd::Lucky(Rarity::Fantastic))],
        RARES => rares(sim),
        SURES => sures(sim),
        HOMESTEAD_RARE => rare_home(sim),
        RESTED => vec![Command::Cheat(CheatCmd::Rested(rules::Steps::secs(7_200)))],
        FEAST => {
            let foods = content.items.iter().filter_map(|(item, def)| {
                let food = def.food.as_ref()?;
                Some((food.complexity, food.lasts, item))
            });
            let grant = |(_, _, item): (u8, u32, rules::ids::ItemId)| {
                Command::Cheat(CheatCmd::Grant {
                    item,
                    count: 12,
                    ql: KIT_QL,
                })
            };
            foods.max().map(grant).into_iter().collect()
        }
        PET | PET_SOON | PETS_SOME | PETS_ALL => pets(sim, id),
        GOODS => goods(sim),
        MIXED => mixed(sim),
        SPARES => spares(sim),
        LOW => low(sim),
        GROVE => trees(sim, false),
        GROVE_ANCIENT => trees(sim, true),
        FARM => crops(sim),
        id if let Some(to) = SEASONS.iter().position(|&s| s == id) => {
            let now = farm::season(&sim.content, &sim.world);
            let now = farm::Season::ALL.iter().position(|&s| s == now);
            let more = (to + 4 - now.unwrap_or(0)) % 4;
            let left = farm::seasons::season_left(&sim.content, &sim.world);
            let whole = sim.content.tuning.farm.season.0;
            let steps = left.0 + whole * u64::try_from(more).unwrap_or(0);
            let steps = u32::try_from(steps).unwrap_or(0);
            vec![Command::Advance { steps }]
        }
        WORN => stock(sim, &WORN_TOOLS),
        METAL => stock(sim, &METAL_TOOLS),
        WARES => wares(sim),
        ALL_TOOLS => all_tools(sim),
        VEINS => vec![Command::Cheat(CheatCmd::Veins)],
        TREASURE => vec![Command::Cheat(CheatCmd::Treasure)],
        CAMP => vec![Command::Cheat(CheatCmd::Camp(0))],
        CAMP_STRONG => [CheatCmd::Hunter, CheatCmd::Camp(2)]
            .map(Command::Cheat)
            .into(),
        CAMP_CHESTS => vec![Command::Cheat(CheatCmd::Camp(3))],
        GEAR => wardrobe(sim),
        HUNTER => hunter(sim),
        DRAUGHTS => draughts(sim),
        _ if id.starts_with(BEAST) => beast(sim, id),
        CLOTH => cloth(sim),
        OPENS => {
            // check-text: not player text, a skill's id
            let skill = content.skills.find("foraging");
            let to = Pts::points(5);
            let set = skill.map(|(skill, _)| CheatCmd::SetSkill { skill, to });
            set.map(Command::Cheat).into_iter().collect()
        }
        LESSONS => vec![Command::Cheat(CheatCmd::Lessons(0))],
        LESSONS_LAST => vec![Command::Cheat(CheatCmd::Lessons(9))],
        LESSONS_ALL => vec![Command::Cheat(CheatCmd::Lessons(10))],
        TRAPS => traps(sim),
        DISARM => vec![Command::Cheat(CheatCmd::Disarm)],
        SELL_TOOLS => {
            // One by one: "Sell lower" leaves those in use.
            let held = sim.world.bank.instances.iter();
            let tools = held.filter(|(_, i)| content.items.get(i.item).tool.is_some());
            let sell = |(id, _): (&InstanceId, _)| BankCmd::Sell {
                what: Holding::Instance(*id),
                count: 1,
            };
            tools.map(sell).map(Command::Bank).collect()
        }
        SKILL_50 | SKILL_99 => content
            .skills
            .iter()
            .map(|(skill, _)| {
                Command::Cheat(CheatCmd::SetSkill {
                    skill,
                    to: Pts::points(if id == SKILL_99 { 99 } else { 50 }),
                })
            })
            .collect(),
        KIT_SLICE => kit(sim),
        _ => Vec::new(),
    }
}

/// The notices of work that ran out of a material and of a tool.
// check-text: not player text, content ids
fn show_out(ui: &mut UiState, sim: &Sim, text: &Text<'_>) {
    let fmt = crate::fmt::Fmt::of(text.ctx());
    let tool = sim.content.tool_kinds.get("saw").map(StopReason::NoTool);
    let log = sim.content.items.find("log_birch");
    let log = log.map(|(item, _)| StopReason::OutOfInputs(item));
    for why in log.into_iter().chain(tool) {
        let events = [Event::Stopped { why }];
        ui.toasts.events(&events, false, sim, text, &fmt);
    }
}

/// A better hatchet than the one before it takes over, in `sim`'s world: what was
/// used, and what is.
// check-text: not player text, an item's id
fn taken_over(sim: &Sim) -> Option<(Role, Thing, Thing)> {
    let (hatchet, def) = sim.content.items.find("hatchet")?;
    let role = Role::Tool(def.tool.as_ref()?.kind);
    let best = *InUse::of(sim).filling(&role).first()?;
    let held = sim.world.bank.instances.iter();
    let other = held.map(|(id, i)| (Holding::Instance(*id), i.item));
    let mut other = other.filter(|&(what, item)| item == hatchet && what != best);
    let of = |what| Thing::of(&sim.world, what);
    Some((role, of(other.next()?.0)?, of(best)?))
}

/// Its notice, or the report of an hour `away` in which it came.
fn show_in_use(ui: &mut UiState, sim: &Sim, text: &Text<'_>, away: bool) {
    let Some((role, from, to)) = taken_over(sim) else {
        return;
    };
    let news = Event::TookOver { role, from, to };
    if !away {
        let fmt = crate::fmt::Fmt::of(text.ctx());
        ui.toasts.events(&[news], false, sim, text, &fmt);
        return;
    }
    let mut report = AwayReport {
        credited: rules::Steps::secs(3_600),
        ..AwayReport::default()
    };
    report.push(Event::Got {
        key: StackKey::common(to.item),
        count: 1,
        ql: to.ql,
    });
    report.push(news);
    ui.open(ModalOpen::Away(Box::new(report)));
}

/// The notice that work uses a clay jar for the first time.
// check-text: not player text, an item's id
fn show_ware_used(ui: &mut UiState, sim: &Sim, text: &Text<'_>) {
    let Some((item, _)) = sim.content.items.find("clay_jar") else {
        return;
    };
    let fmt = crate::fmt::Fmt::of(text.ctx());
    ui.toasts
        .events(&[Event::WareUsed { item }], false, sim, text, &fmt);
}

/// The report of three days away in which about everything happened: what the
/// character did by itself, a better hatchet, and more lines and rows than fit.
// check-text: not player text, items' and creatures' ids
fn show_away_full(ui: &mut UiState, sim: &Sim) {
    let content = &sim.content;
    let hour = rules::Steps::secs(3_600);
    let mut report = AwayReport {
        credited: rules::Steps(hour.0 * 14),
        beyond_cap: rules::Steps(hour.0 * 58),
        fighting_at_start: true,
        completions: 1_934,
        meal_over: Some(rules::Steps(hour.0 * 9)),
        season: Some(rules::farm::Season::Winter),
        deaths: 2,
        rests: 66,
        coins: 12_345,
        ..AwayReport::default()
    };
    if let Some((role, from, to)) = taken_over(sim) {
        report.push(Event::TookOver { role, from, to });
    }
    report.wares_used.extend(content.wares.first());
    for (n, (creature, _)) in (1..=7u32).zip(content.creatures.iter()) {
        report.kills.insert(creature, n * 23);
    }
    let cuts = content.actions.iter();
    let cuts = cuts.filter(|(_, def)| def.kind == ActionKind::Butcher);
    for (n, (action, def)) in (1..=6u32).zip(cuts) {
        let got = def.outputs.iter().map(|o| (o.item, u64::from(n) * 40));
        let cut = rules::away::Butchered {
            cut: n * 31,
            missed: n,
            got: got.collect(),
        };
        report.butchered.insert(action, cut);
    }
    for (n, (item, def)) in (1u64..).zip(content.items.iter()) {
        if report.sold.len() < 2 {
            report.sold.insert(item, (n * 1_240, n * 10_203));
        }
        if def.stack && report.got.len() < 14 {
            let sum = n * 7 * 312_000;
            report.got.insert(StackKey::common(item), (n * 7, sum));
        } else if def.improve.is_some() {
            // Four things want one kind, and others one each.
            let kinds = [
                "lump", "lump", "lump", "lump", "plank", "log", "shaft", "cloth",
            ];
            let tag = kinds.get(report.cant_restore.len());
            let tag = tag.and_then(|tag| content.tags.get(tag));
            report.cant_restore.extend(tag.map(|tag| (item, tag)));
        }
    }
    for (species, _) in content.species.iter().take(2) {
        report.coats.insert(species, 0b10);
    }
    for (skill, _) in content.skills.iter().take(9) {
        let points = (Pts::points(20), Pts::points(23));
        report.skills.insert(skill, points);
    }
    ui.open(ModalOpen::Away(Box::new(report)));
}

/// A visit's worth of log.
// check-text: not player text, skills' and items' ids
fn show_log(ui: &mut UiState, sim: &Sim, text: &Text<'_>) {
    let named = |id: &str| sim.content.items.find(id).map(|(_, def)| def);
    let item = |id: &str| text.get(&format!("item.{id}"));
    let icon = |id: &str| named(id).map_or_else(String::new, |def| def.icon.clone());
    let content = &sim.content;
    let got = |id: &str, count: u64, ql: u64| {
        let part = Part::Got {
            item: item(id),
            count,
            ql_sum: count * ql,
        };
        (part, icon(id))
    };
    let level = |id: &str, level| {
        let skill = content.skills.find(id);
        let icon = skill.map_or_else(String::new, |(_, def)| def.icon.clone());
        let skill = text.get(&format!("skill.{id}"));
        (
            Part::Level {
                skill,
                level,
                new: Vec::new(),
            },
            icon,
        )
    };
    for (part, icon) in [
        got("log_birch", 38, 61_200),
        level("woodcutting", 5),
        got("log_pine", 12, 184_000),
        (
            Part::Stopped(text.get("stop.bank_full")),
            stop_icon(&StopReason::BankFull).to_owned(),
        ),
        (Part::Coins(2_050), "coins".to_owned()),
        got("ore_iron", 21, 226_000),
        (Part::Rare(1, item("ore_iron")), icon("ore_iron")),
        level("mining", 6),
        got("ore_copper", 9, 412_000),
        got("lump_iron", 7, 238_000),
        level("smithing", 4),
        got("nails", 40, 305_000),
        (
            Part::Sold {
                item: item("nails"),
                count: 300,
                copper: 10_203,
            },
            icon("nails"),
        ),
        (Part::Restored(item("pickaxe"), 312_000), icon("pickaxe")),
        (Part::Coins(-150), "coins".to_owned()),
        got("plank_oak", 18, 648_000),
        (Part::Rare(2, item("small_crate")), icon("small_crate")),
        got("small_crate", 2, 702_000),
        level("carpentry", 7),
    ] {
        ui.toasts.tick(1_500);
        ui.toasts.add_with(part, icon);
    }
    ui.toasts.tick(700);
}

/// Opens over the page what the channel `id` names, on the first action of
/// the world: `show_confirm`, `show_quantity`, `show_full` (the bank-full
/// notice), `show_toasts` (one toast of each kind that fits), `show_out` (what
/// is out, and the page it is had on), `show_won` (the great beast that leaves
/// the most, beaten), `show_in_use` (a better hatchet that takes over; with
/// `_away` the report of it), `show_ware_used` (work uses a clay jar for the first time),
/// `show_away_full` (a report with more than fits) or `show_log` (a visit's worth of log).
// check-text: not player text, debug channels' ids and text keys
pub fn show(ui: &mut UiState, sim: &Sim, text: &Text<'_>, id: &str) {
    let Some((action, def)) = sim.content.actions.iter().next() else {
        return;
    };
    let named = |id: &str| sim.content.items.find(id).map(|(_, def)| def);
    let item = |id: &str| text.get(&format!("item.{id}"));
    let icon = |id: &str| named(id).map_or_else(String::new, |def| def.icon.clone());
    match id.strip_prefix(SHOW) {
        Some("confirm") => ui.open(ModalOpen::Confirm(Box::new(ConfirmOpen {
            title: text.get("title.new_game"),
            question: text.get("title.replace"),
            facts: Vec::new(),
            copper: None,
            yes: text.get("title.replace_yes"),
            no: text.get("title.replace_no"),
            then: Intent::Run(Command::Away { seconds: 0 }),
        }))),
        Some("quantity") => ui.open(ModalOpen::Quantity(QuantityOpen {
            title: text.get(&format!("action.{}", def.id)),
            count: 25,
            max: 100,
            then: QuantityFor::Start(action),
        })),
        Some("full") => ui.open(ModalOpen::StorageFull),
        Some("beast") => show_beast(ui, sim, text),
        Some("won") => show_won(ui, sim),
        Some("toasts") => {
            for (part, id) in [
                (Part::Rare(1, item("log_birch")), "log_birch"),
                (Part::Restored(item("hatchet"), 312_000), "hatchet"),
                (
                    Part::Got {
                        item: item("log_birch"),
                        count: 7,
                        ql_sum: 7 * 312_000,
                    },
                    "log_birch",
                ),
            ] {
                ui.toasts.add_with(part, icon(id));
            }
        }
        Some("out") => show_out(ui, sim, text),
        Some("in_use") => show_in_use(ui, sim, text, false),
        Some("in_use_away") => show_in_use(ui, sim, text, true),
        Some("ware_used") => show_ware_used(ui, sim, text),
        Some("away_full") => show_away_full(ui, sim),
        Some("log") => show_log(ui, sim, text),
        _ => {}
    }
}

/// What the roads' channels do.
// check-text: not player text, skills' and items' ids
fn roads(sim: &mut Sim, id: &str) {
    let content = sim.content.clone();
    let half = id == ROADS_HALF;
    let world = &mut sim.world;
    let mut skill = |skill: rules::SkillId, points: Pts| {
        let have = &mut world.skills[usize::from(skill.0)];
        *have = (*have).max(points);
    };
    let goods: &[(&str, u32)] = if half {
        for id in ["digging", "mining", "roadbuilding"] {
            if let Some((id, _)) = content.skills.find(id) {
                skill(id, Pts::points(57));
            }
        }
        &[
            ("sand", 460),
            ("gravel", 74),
            ("flagstone", 300),
            ("curbstone", 40),
            ("cobblestone", 90),
            ("rock_shard", 300),
        ]
    } else {
        &[]
    };
    // What the first road asks for, and a little of what it takes.
    let first = rules::roads::in_order(&content);
    let first = first.first().and_then(|(_, road)| road.grades.first());
    if let Some(def) = first.map(|grade| content.actions.get(grade.lay)) {
        for req in &def.requires {
            if let Req::Skill(id, points) = req {
                skill(*id, *points);
            }
        }
        for input in def.inputs.iter().filter(|_| !half) {
            if let Input::Item { item, .. } = input {
                world.grant(&content, *item, 56, KIT_QL);
            }
        }
    }
    let tools = ["shovel", "hammer"].map(|tool| (tool, 1));
    for (item, count) in goods.iter().copied().chain(tools) {
        if let Some((item, _)) = content.items.find(item) {
            world.grant(&content, item, count, KIT_QL);
        }
    }
    let roads = rules::roads::in_order(&content);
    for ((road, def), some) in roads.into_iter().zip([12, 7, 5, 3, 0, 0]) {
        let stretches = match id {
            ROADS => 0,
            ROADS_ALL => def.stretches(),
            _ => some,
        };
        let part = if stretches > 0 && stretches < def.stretches() {
            def.length * 2 / 5
        } else {
            0
        };
        if stretches > 0 {
            let laid = rules::roads::Laid { stretches, part };
            world.roads.laid.insert(road, laid);
        }
    }
}

/// What [`HOMESTEAD`] and [`HOMESTEAD_TOP`] (`top`) do.
fn homestead(sim: &mut Sim, top: bool) {
    let content = Arc::clone(&sim.content);
    let world = &mut sim.world;
    world.bank.slots = world.bank.slots.max(300);
    let built = Ql(40 * Ql::SCALE);
    let grades = |of| {
        let all = content.projects.iter();
        let grades = all.filter_map(move |(id, def)| Some((def.station.as_ref()?, id)));
        grades
            .filter(move |(s, id)| s.of == of && *id != of)
            .map(|(s, id)| (s.grade, id))
    };
    let mut items = std::collections::BTreeSet::new();
    let mut parts: Vec<&Input> = Vec::new();
    for (id, def) in content.projects.iter() {
        let picked = if top {
            grades(id).max()
        } else {
            // What stands from the start stays, but for the campfire.
            let given = content.tuning.start.stations.iter().position(|&p| p == id);
            grades(id).min().filter(|_| given.is_none_or(|n| n == 2))
        };
        if let Some((_, grade)) = picked {
            world.projects.built.insert(grade, built);
            // Who has the best grade has the skill that builds it, and so may upgrade it.
            let mut works = content.actions.iter().map(|(_, a)| a);
            let raise = works.find(|a| top && a.project == Some(grade));
            for req in raise.into_iter().flat_map(|a| &a.requires) {
                if let Req::Skill(skill, level) = req {
                    let own = &mut world.skills[usize::from(skill.0)];
                    *own = (*own).max(*level);
                }
            }
        }
        parts.extend(def.parts.iter().flat_map(|part| &part.inputs));
    }
    let burns = content
        .actions
        .iter()
        .filter(|(_, a)| a.kind == ActionKind::Burn);
    parts.extend(burns.flat_map(|(_, a)| &a.inputs));
    for input in parts {
        match input {
            Input::Item { item, .. } => items.insert(*item),
            Input::Tag { tag, .. } => {
                let of = content.items_with_tag.get(tag);
                of.and_then(|of| of.first())
                    .is_some_and(|&item| items.insert(item))
            }
        };
    }
    items.extend(
        content
            .items
            .iter()
            .filter(|(_, d)| d.fuel.is_some())
            .map(|(i, _)| i),
    );
    for item in items {
        world.grant(&content, item, 260, built);
    }
    let begun = grades_begun(&content);
    if let Some((id, pieces)) = begun.filter(|_| !top) {
        let done = pieces / 2;
        let ql_sum = u64::from(done) * u64::from(built.0);
        let going = rules::projects::Progress { done, ql_sum };
        world.projects.going.insert(id, going);
    }
}

/// What [`HOMESTEAD_ALL`] does.
fn homestead_all(sim: &mut Sim) {
    ranch(sim, RANCH_FULL);
    homestead(sim, true);
    let content = Arc::clone(&sim.content);
    let world = &mut sim.world;
    world.bank.slots = world.bank.slots.max(2_000);
    let good = Ql(60 * Ql::SCALE);
    for (id, def) in content.projects.iter() {
        if def.station.is_none() && !def.parts.is_empty() {
            world.projects.built.insert(id, good);
        }
    }
    let bed = content.tags.get(crate::pages::yard::BED);
    for (id, def) in content.items.iter() {
        let chest = def
            .home
            .as_ref()
            .is_some_and(|h| h.spot == rules::home::CHEST);
        if def.home.is_some() || bed.is_some_and(|bed| def.tags.contains(&bed)) {
            // As many chests as count.
            let count = if chest { rules::home::CHESTS } else { 1 };
            for _ in 0..count {
                world.grant(&content, id, 1, good);
            }
        }
    }
    let mut plots = rules::farm::plots(&content, world).into_owned();
    let crops: Vec<_> = content
        .crops
        .iter()
        .map(|(id, def)| (id, def.garden))
        .collect();
    let (now, most) = (
        world.now,
        [&content.tuning.farm.fields, &content.tuning.farm.beds],
    );
    for (garden, ground) in [false, true].into_iter().zip(most) {
        for _ in 0..ground.more.len() {
            let plot = rules::farm::Plot {
                garden,
                ..rules::farm::Plot::default()
            };
            plots.push(plot);
        }
        let own: Vec<_> = crops.iter().filter(|(_, g)| *g == garden).collect();
        let all = plots.iter_mut().filter(|p| p.garden == garden);
        for (n, plot) in all.enumerate().filter(|(n, _)| n % 4 != 3) {
            let Some((crop, _)) = own.get(n % own.len().max(1)) else {
                continue;
            };
            let left = if n % 3 == 1 { 0 } else { 900_000 };
            plot.grows = Some(rules::farm::Growing {
                crop: *crop,
                sown: now,
                ripe: now.plus(left),
                off: false,
                cared: 0,
                ql: good,
                picked: 0,
                told: true,
                step: None,
            });
        }
    }
    world.farm.plots = plots;
}

/// What [`HOMESTEAD_LIT`] does: each command that is refused is left out.
fn homestead_lit(sim: &mut Sim) {
    let content = Arc::clone(&sim.content);
    let fuel = content.items.iter().filter(|(_, d)| d.fuel.is_some());
    let fuel: Vec<ItemId> = fuel.map(|(id, _)| id).collect();
    let mut all = Vec::new();
    for (station, _) in content.projects.iter() {
        if rules::fires::hearth(&content, &sim.world, station).is_some() {
            let fuel = fuel.first().copied();
            all.push(Command::Project(ProjectCmd::Feed { station, fuel }));
        }
    }
    for (action, def) in content.actions.iter() {
        if def.kind == ActionKind::Burn {
            all.push(Command::Project(ProjectCmd::Load { action, units: 0 }));
        }
    }
    for command in all {
        let _ = sim.apply_to(&command, &mut Discard);
    }
    // A piece burns in each, as while the character works there.
    if let Some(item) = fuel.first().copied() {
        let heat = rules::fires::fuel(&content, item).map_or(Mult::ZERO, |(heat, _)| heat);
        for fire in sim.world.projects.fires.values_mut() {
            let left = Countdown::new(200_000);
            fire.burning = Some(rules::fires::Burning { item, heat, left });
        }
    }
}

/// The second grade of the first station given with one, and its pieces.
fn grades_begun(content: &Content) -> Option<(rules::ProjectId, u32)> {
    let forge = *content.tuning.start.stations.first()?;
    let mut all = content.projects.iter();
    all.find_map(|(id, def)| {
        let station = def.station.as_ref()?;
        (station.of == forge && station.grade == 2).then(|| (id, def.pieces()))
    })
}

/// What [`FINDS`] notes as found: a thing in every few, of each tier.
fn finds(sim: &mut Sim) {
    let every = (sim.content.items.len() / 8).max(1);
    let items: Vec<_> = sim
        .content
        .items
        .names
        .ids()
        .step_by(usize::from(every))
        .take(8)
        .collect();
    for (n, item) in (0u32..).zip(items) {
        let best = u32::from(n % 3 == 0);
        let found = [n * 5 % 7 + 1, best * (n % 4), u32::from(n == 6)];
        sim.world.finds.insert(item, found);
    }
}

/// The signs [`TRAILS`] finds: of every other trail, the easiest first.
fn trails(sim: &mut Sim) {
    let all = sim.content.actions.iter();
    let mut all: Vec<_> = all
        .filter_map(|(id, def)| Some((def.difficulty, id, def.trail?.0)))
        .collect();
    all.sort_unstable();
    for ((_, id, of), part) in all.into_iter().step_by(2).zip([2, 5]) {
        sim.world.trails.signs.insert(id, of / part);
        sim.world.trails.found.insert(id, 5 - part);
        sim.world.familiarity.entry(id).or_insert(of);
    }
}

/// What [`COATS`] notes in the herd book: each kind has some of its coats, the
/// first all of them and the last none.
fn coats(sim: &mut Sim) {
    let kinds = crate::pages::coats::kinds(sim);
    let last = kinds.len().saturating_sub(1);
    let bits = [0b1111, 0b0111, 0b0011, 0b1111, 0b0001, 0, 0b1011];
    let some = kinds.into_iter().take(last);
    for (species, coats) in some.zip(bits.into_iter().cycle()) {
        if coats > 0 {
            sim.world.ranch.book.entry(species).or_default().coats = coats;
        }
    }
}

/// Takes out of the bank all that roads are laid with ([`NO_SAND`]) or every log.
fn without(sim: &mut Sim, id: &str) {
    let content = sim.content.clone();
    let laid = |item| {
        let mut all = content.actions.iter();
        all.any(|(a, def)| content.road_of(a).is_some() && def.uses_up(&content, item))
    };
    let logs = rules::fires::basic(&content);
    let logs = logs.map_or(&[][..], |log| rules::allow::fits(&content, log));
    let goes = |item| {
        if id == NO_SAND {
            laid(item)
        } else {
            logs.contains(&item)
        }
    };
    sim.world.bank.stacks.retain(|key, _| !goes(key.item));
}

/// Runs cheat `id` on `session`'s world: each command that is refused (a
/// full bank, an away run already open) is left out.
pub fn run(session: &mut Session, id: &str) {
    if id == LONG_LIST {
        // A world that doesn't move stays on its old content.
        let long = Arc::new(long_list(&session.sim.content));
        let _ = session.reload(long);
        return;
    }
    if let RANCH_NEW | RANCH | RANCH_FULL = id {
        ranch(&mut session.sim, id);
        return;
    }
    if id == SELL_TOOLS {
        // What sells only in bundles just goes: there may be too few for one.
        let sim = &mut session.sim;
        let cheap = |i: &rules::state::Instance| {
            sim.content.items.get(i.item).tool.is_some()
                && rules::trade::cheap(&sim.content, (i.item, i.rarity), i.ql)
        };
        let held = sim.world.bank.instances.iter();
        let gone = held.filter(|(id, i)| cheap(i) && !rules::bank_cmd::in_use(&sim.world, **id));
        let gone: Vec<InstanceId> = gone.map(|(id, _)| *id).collect();
        for id in gone {
            sim.world.bank.instances.remove(&id);
        }
    }
    if id == FIND_ALL {
        let hidden = session.sim.content.kitchen.hidden.iter().copied();
        session.sim.world.kitchen.learned = hidden.collect();
        return;
    }
    if [ROADS, ROADS_HALF, ROADS_ALL].contains(&id) {
        roads(&mut session.sim, id);
        return;
    }
    if id == FARM_SHORT {
        farm_short(&mut session.sim);
        return;
    }
    if id == NO_SAND || id == NO_LOGS {
        without(&mut session.sim, id);
        return;
    }
    if id == HOMESTEAD_NEW {
        let sim = &mut session.sim;
        // check-text: not player text, skills' ids
        for skill in ["digging", "mining"] {
            if let Some((skill, _)) = sim.content.skills.find(skill) {
                sim.world.skills[usize::from(skill.0)] = Pts::points(8);
            }
        }
        return;
    }
    if id == HOMESTEAD_ALL {
        homestead_all(&mut session.sim);
        return;
    }
    if id == HOMESTEAD_LIT {
        homestead_lit(&mut session.sim);
        return;
    }
    if id == HOMESTEAD || id == HOMESTEAD_TOP {
        homestead(&mut session.sim, id == HOMESTEAD_TOP);
        return;
    }
    if id == COATS {
        coats(&mut session.sim);
        return;
    }
    if id == TRAILS || id == FINDS {
        let mark = if id == TRAILS { trails } else { finds };
        mark(&mut session.sim);
        return;
    }
    if id == SURES {
        near_the_end(&mut session.sim);
    }
    if id == FULL_BANK {
        session.sim.world.bank.slots = session.sim.world.bank.used(&session.sim.content);
        return;
    }
    if id == HOLD {
        hold(&mut session.sim);
        return;
    }
    if id == INGREDIENTS {
        let content = session.sim.content.clone();
        let wanted = rules::kitchen::wanted_items(&session.sim);
        let world = &mut session.sim.world;
        world.bank.slots = world.bank.slots.max(500);
        for item in wanted {
            world.grant(&content, item, KIT_STOCK, KIT_QL);
        }
        for kind in content.kitchen.vessels.iter().filter_map(|v| v.tool) {
            let mut items = content.items.iter();
            let tool = items.find(|(_, d)| d.tool.as_ref().is_some_and(|t| t.kind == kind));
            if let Some((tool, _)) = tool {
                world.grant(&content, tool, 1, KIT_QL);
            }
        }
        return;
    }
    for command in commands(&session.sim, id) {
        let _ = session.apply(&command);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::content::fixtures;

    #[test]
    fn a_click_channel_reads_its_clicks_in_order() {
        let got: Vec<(WidgetKey, String, bool)> =
            clicks("click_sidebar_bank__right_slot_0__nothing_1__modal_1")
                .into_iter()
                .map(|c| (c.widget, c.item, c.right))
                .collect();
        assert_eq!(
            got,
            [
                (widget::SIDEBAR, "bank".to_owned(), false),
                (widget::SLOT, "0".to_owned(), true),
                (widget::MODAL, "1".to_owned(), false),
            ]
        );
        assert_eq!(clicks("cheat_away_1h"), []);
        let card = HoverRef {
            widget: widget::CARD.0,
            item: 2,
        };
        assert_eq!(pretended("look_over_card_2"), Some((card, false)));
        assert_eq!(pretended("look_held_card_2"), Some((card, true)));
        assert_eq!(pretended(LOOK_KIT), None);
    }

    #[test]
    fn a_show_channel_opens_what_it_names_and_changes_no_world() {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        let session = Session::new_game(ctx.game.own.clone(), 5);
        let (sim, before) = (&session.sim, session.sim.hash());
        let text = Text::over(&ctx, &sim.content.text);
        let mut ui = UiState::default();
        show(&mut ui, sim, &text, "show_toasts");
        assert_eq!(ui.toasts.shown.len(), super::super::toasts::MAX_TOASTS);
        assert!(ui.modal.is_none());
        show(&mut ui, sim, &text, "show_quantity");
        assert!(matches!(ui.modal, Some(ModalOpen::Quantity(_))));
        show(&mut ui, sim, &text, "show_confirm");
        assert!(matches!(ui.modal, Some(ModalOpen::Confirm(_))));
        show(&mut ui, sim, &text, "show_full");
        assert_eq!(ui.modal, Some(ModalOpen::StorageFull));
        assert_eq!(sim.hash(), before);
    }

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
        let before = session.sim.world.bank.used(&session.sim.content);
        run(&mut session, SELL_TOOLS);
        assert_eq!(session.sim.world.bank.instances.len(), 0);
        run(&mut session, KIT_SLICE);
        assert!(session.sim.world.bank.used(&session.sim.content) > before);
        let rare = |s: &Session| {
            let bank = &s.sim.world.bank;
            let stacks = bank.stacks.keys().map(|k| k.rarity);
            let mut all = stacks.chain(bank.instances.values().map(|i| i.rarity));
            all.any(|r| r != rules::state::Rarity::Common)
        };
        assert!(!rare(&session));
        run(&mut session, HOARD);
        assert!(rare(&session));
        run(&mut session, AWAY_1H);
        assert!(session.sim.world.away.is_some());
        assert_eq!(commands(&session.sim, "all").len(), 0);
    }
}
