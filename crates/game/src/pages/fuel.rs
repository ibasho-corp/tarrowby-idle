//! The fuel of a station no work is done at without a fire (ticket 0730): its
//! line among what a recipe needs, and the window that chooses it. What burns
//! is said by the rules (`rules::fires`): any log, or first what was picked.

use rules::allow::{self, Taker};
use rules::content::kinds::action::ActionDef;
use rules::fires;
use rules::projects::ProjectCmd;
use rules::refusal::Refusal;
use rules::state::{Pick, Rarity, StackKey};
use rules::units::Mult;
use rules::work::Plan;
use rules::{Command, ItemId, ProjectId, Ql, Sim};

use super::need::{self, Want};
use super::workbench::InputLine;
use super::{food, item_name, plainest};
use crate::fmt::Fmt;
use crate::pages::almanac::Entry;
use crate::shell::intent::Intent;
use crate::skin::ql_band;
use crate::text::Text;
use crate::view::overlay::{AllowRow, AllowView, ModalBody, ModalView};
use crate::view::{ButtonView, IconRef, ScrollView, StackChip};

/// A fuel, and what the bank has of it for a fire.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    /// The fuel.
    pub item: ItemId,
    /// The most it makes work faster by.
    pub heat: Mult,
    /// How many there are, none of them locked or rare.
    pub count: u64,
    /// Their quality.
    pub ql: Ql,
}

/// Every fuel a fire can take from the bank, and the one `picked` with none left
/// too, the hottest first.
pub fn held(sim: &Sim, picked: Option<ItemId>) -> Vec<Held> {
    let heat = |item| fires::fuel(&sim.content, item).map(|(heat, _)| heat);
    let mut held: Vec<Held> = Vec::new();
    for (key, stack) in &sim.world.bank.stacks {
        let usable = key.rarity == Rarity::Common && !stack.locked;
        let Some(heat) = heat(key.item).filter(|_| usable) else {
            continue;
        };
        match held.iter_mut().find(|own| own.item == key.item) {
            Some(own) => own.count += stack.count,
            None => held.push(Held {
                item: key.item,
                heat,
                count: stack.count,
                ql: stack.ql(),
            }),
        }
    }
    if let Some(item) = picked.filter(|f| held.iter().all(|own| own.item != *f)) {
        held.push(none_of(item, heat(item).unwrap_or(Mult::ZERO)));
    }
    held.sort_by_key(|own| (std::cmp::Reverse(own.heat), own.item));
    held
}

/// `item` with none held.
const fn none_of(item: ItemId, heat: Mult) -> Held {
    Held {
        item,
        heat,
        count: 0,
        ql: Ql(50 * Ql::SCALE),
    }
}

/// The logs a fire burns unasked, as one: the one it takes first, how many of all
/// there are, and why there is none.
fn any_log(sim: &Sim) -> (Held, Option<Refusal>) {
    let (content, world) = (&sim.content, &sim.world);
    let feeds = fires::any_log(content, world);
    let may = fires::logs(content, world).filter(|(_, off)| off.is_none());
    let may: Vec<ItemId> = may.map(|(log, _)| log).collect();
    let count = may
        .iter()
        .map(|&log| allow::free(&world.bank, log, Pick::Worst))
        .sum();
    let ql = |key: &StackKey| world.bank.stacks.get(key).map(rules::state::Stack::ql);
    let next = feeds.as_ref().ok().map(|fuel| fuel.key);
    let ql = next.as_ref().and_then(ql).unwrap_or(Ql(50 * Ql::SCALE));
    let all = || {
        let log = fires::basic(content);
        plainest(content, log.map_or(&[], |log| allow::fits(content, log)))
    };
    let item = next.map(|key| key.item).or_else(|| plainest(content, &may));
    let item = item.or_else(all).unwrap_or(ItemId(0));
    let heat = fires::fuel(content, item).map_or(Mult::ZERO, |(heat, _)| heat);
    let held = Held {
        item,
        heat,
        count,
        ql,
    };
    (held, feeds.err())
}

/// The logs the fire of `p` burns unasked, by the one it takes first; none where
/// it needs no fire.
pub fn unasked(sim: &Sim, p: ProjectId) -> Option<Held> {
    fires::needs(&sim.content, p).then(|| any_log(sim).0)
}

/// What the fire of `p` is out of, where no work goes on without one.
pub fn lacks(sim: &Sim, p: ProjectId) -> Option<Refusal> {
    let needs = fires::needs(&sim.content, p);
    needs.then(|| fires::feeding(&sim.content, &sim.world, p).err())?
}

/// What an attempt of `def` burns at the station it is done at, as a line of what
/// it takes; none where it needs no fire, or its recipe has the fuel.
pub fn line(
    sim: &Sim,
    def: &ActionDef,
    plan: &Plan,
    text: &Text<'_>,
    fmt: &Fmt,
) -> Option<InputLine> {
    let (content, world, ctx) = (&sim.content, &sim.world, text.ctx());
    let p = fires::needed(content, world, def)?;
    let fire = world.projects.fires.get(&p);
    let burns = fire.and_then(|f| f.burning).map(|b| b.item);
    let next = fires::feeding(content, world, p).ok().map(|f| f.key.item);
    let picked = fire.and_then(|f| f.feed);
    let picked = picked.filter(|&item| next.or(burns) == Some(item));
    let why = plan
        .missing
        .iter()
        .find(|r| matches!(r, Refusal::NoFuel(..)));
    let of = match picked {
        Some(item) => held(sim, picked).into_iter().find(|own| own.item == item)?,
        None => any_log(sim).0,
    };
    let name = picked.map_or_else(
        || fires::basic(content).map_or_default(|log| super::any_of(content, log, text)),
        |item| item_name(content, item, text),
    );
    // Something else would burn: which, is a click away. The line that says why it
    // can't start leads to where a log is had.
    let other = || held(sim, None).iter().any(|own| own.count > 0);
    let want = match why {
        Some(Refusal::NoFuel(_, None)) if other() => Want::Fuel(p),
        Some(why) => Want::of(why)?,
        None => Want::Fuel(p),
    };
    let need = need::plain(sim, want, why.is_some(), text);
    let count = fmt.count(i64::try_from(of.count).unwrap_or(i64::MAX));
    let off = match why {
        Some(Refusal::NoFuel(tag, Some(off))) => {
            super::allow::fuel_off(content, (*tag, *off), text)
        }
        _ => None,
    };
    let held_text = match why {
        Some(_) if want == Want::Fuel(p) => text.get("bench.fuel_other"),
        Some(_) => off.unwrap_or_else(|| need.full.clone()),
        None => {
            let words = [
                ("held", &count as _),
                ("room", &room(sim, of.item, text) as _),
                ("lasts", &lasts(sim, of, fmt) as _),
            ];
            ctx.text_with("bench.fuel_held", &words)
        }
    };
    let icon = content.items.get(of.item).icon.clone();
    Some(InputLine {
        item: StackChip {
            icon: IconRef::new(icon),
            name: ctx.text_with("bench.fuel", &[("fuel", &name)]),
            ..StackChip::default()
        },
        band: 0,
        held: count,
        held_text,
        missing: why.is_some(),
        need,
    })
}

/// Where `item` is kept, in a line.
// check-text: not a data name, text keys
fn room(sim: &Sim, item: ItemId, text: &Text<'_>) -> String {
    text.get(if sim.content.in_pantry(item) {
        "bench.room.pantry"
    } else {
        "bench.room.bank"
    })
}

/// How long one of `of` burns.
fn lasts(sim: &Sim, of: Held, fmt: &Fmt) -> String {
    let lasts = fires::lasts(&sim.content, &sim.world, of.item, of.ql);
    fmt.duration_steps(lasts.unwrap_or(0).into())
}

/// The window that chooses what station `p` burns: any log, what is held, and
/// what burns better than a log and is not held, where it is had.
pub fn view(
    sim: &Sim,
    p: ProjectId,
    close: Option<String>,
    text: &Text<'_>,
    fmt: &Fmt,
) -> ModalView {
    let (content, world, ctx) = (&sim.content, &sim.world, text.ctx());
    let most = fires::hearth(content, world, p).unwrap_or(Mult::ZERO);
    let picked = world.projects.fires.get(&p).and_then(|f| f.feed);
    let (log, _) = any_log(sim);
    let next = fires::feeding(content, world, p).ok().map(|f| f.key.item);
    let row = |of: Held, want: Want, name: String, (lit, used): (bool, bool)| {
        // check-text: not a data name, text keys
        let count = if of.count == 0 {
            text.get("allow.none_held")
        } else {
            let count = fmt.count(i64::try_from(of.count).unwrap_or(i64::MAX));
            let words = [
                ("held", &count as _),
                ("room", &room(sim, of.item, text) as _),
            ];
            ctx.text_with("bench.held", &words)
        };
        let words = [
            ("held", &count as _),
            ("share", &food::share(of.heat.min(most), fmt) as _),
            ("lasts", &lasts(sim, of, fmt) as _),
        ];
        let words = ctx.text_with("fuel.row", &words);
        let need = need::plain(sim, want, false, text);
        AllowRow {
            icon: IconRef::new(content.items.get(of.item).icon.clone()),
            name,
            need: need::NeedView {
                count: words,
                ..need
            },
            ql: (of.count > 0).then(|| (fmt.ql(of.ql.0), ql_band(of.ql.0))),
            // check-text: not a data name, text keys
            switch: ButtonView {
                label: text.get(if lit { "tools.picked" } else { "tools.pick" }),
                enabled: true,
                lit,
            },
            used,
            bright: of.count > 0,
            ..AllowRow::default()
        }
    };
    let any = fires::basic(content);
    let name = any.map_or_default(|log| Want::Tag(log, Taker::Any).name(content, text));
    let any = any.map_or(Want::Item(log.item), |log| Want::Tag(log, Taker::Any));
    let used = next.is_some() && next != picked;
    let mut first = row(log, any, name, (picked.is_none(), used));
    // Its logs are of many qualities.
    first.ql = None;
    let feed = |fuel| Command::Project(ProjectCmd::Feed { station: p, fuel });
    let (mut rows, mut acts) = (vec![first], vec![feed(None)]);
    let mut all = held(sim, picked);
    let fuels = content.tags.get(&content.tuning.fires.tag);
    let known = fuels.map_or_default(|tag| super::allow::told(sim, tag));
    let more = known.into_iter().filter_map(|item| {
        let (heat, _) = fires::fuel(content, item)?;
        (heat.min(most) > log.heat).then(|| none_of(item, heat))
    });
    let more: Vec<Held> = more
        .filter(|of| all.iter().all(|own| own.item != of.item))
        .collect();
    all.extend(more);
    all.sort_by_key(|own| (own.count == 0, std::cmp::Reverse(own.heat), own.item));
    for of in all {
        let lit = picked == Some(of.item);
        let name = item_name(content, of.item, text);
        let used = lit && next == picked;
        rows.push(row(of, Want::Item(of.item), name, (lit, used)));
        acts.push(feed(Some(of.item)));
    }
    ModalView {
        title: text.get("need.fuel"),
        close,
        buttons: vec![ButtonView {
            label: text.get("modal.cancel"),
            enabled: true,
            lit: true,
        }],
        scroll: ScrollView::default(),
        body: ModalBody::Allow(AllowView {
            book: fires::basic(content).map(Entry::Kind),
            about: text.get("fuel.about"),
            rows,
            acts,
            presses: Vec::<Vec<Intent>>::new(),
            ..AllowView::default()
        }),
    }
}
