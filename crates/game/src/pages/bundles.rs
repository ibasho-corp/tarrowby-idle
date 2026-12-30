//! The bank's bundles as the player meets them (ticket 0719; `rules::bundle` makes
//! and sells them): the sheet of a slot of bundles, the question of how many to make,
//! sell or break up with its live numbers, and the note of what a sale left behind.
//!
//! Goods worth less than a copper apiece sell only so. A slot of bundles lies beside
//! the loose ones of its kind, and is there without any too.

use rules::bank_cmd::{self, BankCmd};
use rules::state::{Bank, Pick, StackKey};
use rules::{Command, Holding, Sim, bundle};

use super::bank::Fact;
use crate::fmt::Fmt;
use crate::text::Text;

/// What is done with a number of bundles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    /// Makes them of the loose ones: of all, or of one quality band.
    Make(Holding, Pick),
    /// Sells them.
    Sell(StackKey),
    /// Breaks them up.
    BreakUp(StackKey),
}

impl Deal {
    /// The command for `count` of them.
    pub fn command(self, count: u64) -> Command {
        Command::Bank(match self {
            Deal::Make(Holding::Stack(key), pick @ Pick::Only(_)) => {
                BankCmd::BundleOf { key, pick, count }
            }
            Deal::Make(what, _) => BankCmd::Bundle { what, count },
            Deal::Sell(key) => BankCmd::SellBundles { key, count },
            Deal::BreakUp(key) => BankCmd::BreakUp { key, count },
        })
    }

    /// The text key of the answer that does it.
    // check-text: not player text, text keys
    pub fn yes(self) -> &'static str {
        match self {
            Deal::Make(..) => "bundle.make_yes",
            Deal::Sell(_) => "bank.sell_yes",
            Deal::BreakUp(_) => "bank.break_up",
        }
    }

    /// The most there can be now.
    pub fn most(self, sim: &Sim) -> u32 {
        let most = match self {
            Deal::Make(what, pick) => {
                bundle::offer_of(sim, what, pick).map_or(0, |offer| offer.most())
            }
            Deal::Sell(key) | Deal::BreakUp(key) => sim.world.bank.bundled(key).0,
        };
        u32::try_from(most).unwrap_or(u32::MAX)
    }

    /// What `count` of them come to.
    pub fn facts(self, sim: &Sim, count: u32, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
        let count = u64::from(count);
        let line = |key: &str, n: u64| Fact::new(text.get(key), many(fmt, n));
        let pays = |copper: u64| {
            let label = text.get("bundle.pays");
            Fact::price(label, fmt.coins(copper), copper)
        };
        match self {
            Deal::Make(what, pick) => {
                let Some(offer) = bundle::offer_of(sim, what, pick) else {
                    return Vec::new();
                };
                let used = count.min(offer.most()) * offer.size;
                vec![
                    line("bundle.each", offer.size),
                    line("bundle.used", used),
                    line("bundle.left", offer.loose - used),
                    pays(offer.pays(sim, count).0),
                ]
            }
            Deal::Sell(key) => {
                let sale = bundle::sale(sim, key, count);
                vec![
                    line("bundle.items", sale.count),
                    line("bundle.kept", sim.world.bank.bundled(key).0 - count),
                    pays(sale.pays.0),
                ]
            }
            Deal::BreakUp(key) => {
                let sale = bundle::sale(sim, key, count);
                vec![
                    line("bundle.back", sale.count),
                    line("bundle.kept", sim.world.bank.bundled(key).0 - count),
                ]
            }
        }
    }
}

/// `n` as the sheets write a count.
pub fn many(fmt: &Fmt, n: u64) -> String {
    fmt.count(i64::try_from(n).unwrap_or(i64::MAX))
}

/// How many are in each bundle of `key`: one number, or the least and the most.
pub fn each(bank: &Bank, key: StackKey, text: &Text<'_>, fmt: &Fmt) -> String {
    let sizes = || bank.bundles.get(&key).into_iter().flatten().map(|p| p.size);
    let (least, most) = (sizes().min().unwrap_or(0), sizes().max().unwrap_or(0));
    if least == most {
        return many(fmt, most);
    }
    let words = [
        ("least", &many(fmt, least) as _),
        ("most", &many(fmt, most) as _),
    ];
    text.ctx().text_with("bundle.sizes", &words)
}

/// What the sheet of the bundles of `key` says under their quality.
pub fn facts(sim: &Sim, key: StackKey, text: &Text<'_>, fmt: &Fmt) -> Vec<Fact> {
    let bank = &sim.world.bank;
    let (bundles, units) = bank.bundled(key);
    let line = |key: &str, value: String| Fact::new(text.get(key), value);
    let mut out = vec![
        line("bundle.held", many(fmt, bundles)),
        line("bundle.each", each(bank, key, text, fmt)),
        line("bundle.items", many(fmt, units)),
    ];
    // Things that don't stack keep the slot each of them had.
    let piles = bank.bundles.get(&key).into_iter().flatten();
    let slots: usize = piles.map(|pile| pile.singles.len()).sum();
    if slots > 0 && !sim.content.in_pantry(key.item) {
        out.push(line("bundle.slots", slots.to_string()));
    }
    let price = |label: String, n: u64| {
        let copper = bundle::sale(sim, key, n).pays.0;
        Fact::price(label, fmt.coins(copper), copper)
    };
    if bundles > 1 {
        out.push(price(text.get("bundle.price_one"), 1));
        let count = many(fmt, bundles);
        let all = text
            .ctx()
            .text_with("bundle.price_all", &[("count", &count)]);
        out.push(price(all, bundles));
    } else {
        out.push(price(text.get("bank.fact.each"), 1));
    }
    out
}

/// What to say once `command` sold all of a stack that goes one by one, if some
/// stayed because they sell only in bundles.
pub fn stayed(sim: &Sim, command: &Command, text: &Text<'_>, fmt: &Fmt) -> Option<String> {
    let (key, pick) = match command {
        Command::Bank(BankCmd::Sell {
            what: Holding::Stack(key),
            count: u64::MAX,
        }) => (*key, Pick::Worst),
        Command::Bank(BankCmd::SellOf {
            key,
            pick,
            count: u64::MAX,
        }) => (*key, *pick),
        _ => return None,
    };
    let left = bank_cmd::loose_of(sim, key, pick);
    let words = || {
        let count = many(fmt, left);
        text.ctx().text_with("bundle.stayed", &[("count", &count)])
    };
    (left > 0).then(words)
}
