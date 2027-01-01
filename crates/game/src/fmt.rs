//! Numbers as the player reads them: counts (`1.2K`), skill (`43.271654`),
//! quality (`71.38`), chances (`62%`), coins (`1g 20s 5c`) and durations
//! (`1h 05m`, `6.0s`), from the rules' raw scaled integers (architecture
//! §5, §13.5). No float is involved: each value is cut, never rounded up,
//! so a shown number is never more than the true one (a 99.996 quality
//! shows `99.99`, a 99.99% chance `99%`).
//!
//! The decimal mark and every suffix are text keys of `files/en.ron`
//! (`fmt.*`), read once into a [`Fmt`]: a language pack changes them. The
//! engine's messages write plain digits only (engine#4129); a screen
//! hands these strings to its text as values.

use shuyi::prelude::Ctx;

use crate::Data;

/// What stands for a gold, a silver and a copper coin in a text: characters no font has
/// and nobody types. The letters' painter puts the coin there.
pub const COIN_MARKS: [char; 3] = ['\u{E0C1}', '\u{E0C2}', '\u{E0C3}'];

/// Engine steps in a second: the rules' clock (architecture §4.1).
pub const STEPS_PER_SECOND: u64 = 60;
/// Raw skill points in one point (`Pts`: millionths).
pub const SKILL_SCALE: i64 = 1_000_000;
/// Raw quality in one quality level (`Ql`: ten-thousandths).
pub const QL_SCALE: u32 = 10_000;
/// A certain chance (`Chance`: parts per billion).
pub const CHANCE_SCALE: u32 = 1_000_000_000;
/// Copper coins in a silver, silver in a gold.
pub const COIN_STEP: u64 = 100;

/// The decimal mark and the suffixes, in the player's language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fmt {
    decimal: String,
    thousand: String,
    million: String,
    billion: String,
    trillion: String,
    percent: String,
    days: String,
    hours: String,
    minutes: String,
    seconds: String,
    gold: String,
    silver: String,
    copper: String,
}

impl Fmt {
    /// Reads them through `text`, which gives a text key's words.
    pub fn from_text(text: impl Fn(&'static str) -> String) -> Self {
        Self {
            decimal: text("fmt.decimal"),
            thousand: text("fmt.thousand"),
            million: text("fmt.million"),
            billion: text("fmt.billion"),
            trillion: text("fmt.trillion"),
            percent: text("fmt.percent"),
            days: text("fmt.days"),
            hours: text("fmt.hours"),
            minutes: text("fmt.minutes"),
            seconds: text("fmt.seconds"),
            gold: text("fmt.gold"),
            silver: text("fmt.silver"),
            copper: text("fmt.copper"),
        }
    }

    /// Reads them from the game's text in the player's language.
    pub fn of(ctx: &Ctx<Data>) -> Self {
        Self::from_text(|key| ctx.text(key).to_owned())
    }

    /// The decimal mark (`.`).
    pub fn decimal(&self) -> &str {
        &self.decimal
    }

    /// A count, short: up to 999 whole, then a tenth while under 100 of
    /// the unit (`1.2K`, `45.6M`), then whole units (`123K`, `4567T`). A
    /// tenth of zero is left out (`1K`).
    pub fn count(&self, n: i64) -> String {
        let sign = if n < 0 { "-" } else { "" };
        let abs = n.unsigned_abs();
        let units = [
            (1_000_000_000_000, &self.trillion),
            (1_000_000_000, &self.billion),
            (1_000_000, &self.million),
            (1_000, &self.thousand),
        ];
        let Some(&(unit, suffix)) = units.iter().find(|(unit, _)| abs >= *unit) else {
            return format!("{sign}{abs}");
        };
        let whole = abs / unit;
        let tenth = (abs % unit) * 10 / unit;
        if whole < 100 && tenth > 0 {
            let mark = &self.decimal;
            format!("{sign}{whole}{mark}{tenth}{suffix}")
        } else {
            format!("{sign}{whole}{suffix}")
        }
    }

    /// A skill from raw points: the whole points and six decimals
    /// (`43.271654`).
    pub fn skill(&self, raw: i64) -> String {
        let (whole, decimals) = self.skill_parts(raw);
        format!("{whole}{decimals}")
    }

    /// A skill's whole points (`43`) and its mark and six decimals
    /// (`.271654`), for a skin that dims the decimals.
    pub fn skill_parts(&self, raw: i64) -> (String, String) {
        let sign = if raw < 0 { "-" } else { "" };
        let abs = raw.unsigned_abs();
        let scale = SKILL_SCALE.unsigned_abs();
        let (whole, micro) = (abs / scale, abs % scale);
        let mark = &self.decimal;
        (format!("{sign}{whole}"), format!("{mark}{micro:06}"))
    }

    /// A skill gain from raw points, signed (`+0.022230`).
    pub fn gain(&self, raw: i64) -> String {
        let sign = if raw < 0 { "" } else { "+" };
        format!("{sign}{}", self.skill(raw))
    }

    /// A skill gain from raw points, signed, its decimals cut to two
    /// (`+0.14`): for a list, where the page's head has all six. One too small
    /// for them is `<0.01`, not none.
    pub fn gain_short(&self, raw: i64) -> String {
        if (1..SKILL_SCALE / 100).contains(&raw) {
            return format!("<0{}01", self.decimal);
        }
        let whole = self.gain(raw);
        whole[..whole.len() - 4].to_owned()
    }

    /// The same with four decimals (`+0.0222`): a gain as it rises.
    pub fn gain_small(&self, raw: i64) -> String {
        let whole = self.gain(raw);
        whole[..whole.len() - 2].to_owned()
    }

    /// A quality from raw ten-thousandths: two decimals (`71.38`).
    pub fn ql(&self, raw: u32) -> String {
        let whole = raw / QL_SCALE;
        let hundredths = raw % QL_SCALE / 100;
        let mark = &self.decimal;
        format!("{whole}{mark}{hundredths:02}")
    }

    /// A chance from parts per billion: whole percent from 10% (`62%`),
    /// one decimal under it (`4.5%`), `<0.1%` for any chance under that
    /// but none, `0%` for none. Above certain reads as certain.
    pub fn chance(&self, ppb: u32) -> String {
        let ppb = ppb.min(CHANCE_SCALE);
        let tenths = ppb / (CHANCE_SCALE / 1_000);
        let (mark, pct) = (&self.decimal, &self.percent);
        if ppb == 0 {
            format!("0{pct}")
        } else if tenths == 0 {
            format!("<0{mark}1{pct}")
        } else if tenths < 100 {
            format!("{}{mark}{}{pct}", tenths / 10, tenths % 10)
        } else {
            format!("{}{pct}", tenths / 10)
        }
    }

    /// [`chance`](Self::chance) with a second decimal under 10% where there is one
    /// (`0.35%`): for what grows by less than a tenth of a percent.
    pub fn chance_fine(&self, ppb: u32) -> String {
        let hundredths = ppb / (CHANCE_SCALE / 10_000);
        if hundredths.is_multiple_of(10) || hundredths >= 1_000 {
            return self.chance(ppb);
        }
        let (mark, pct) = (&self.decimal, &self.percent);
        format!("{}{mark}{:02}{pct}", hundredths / 100, hundredths % 100)
    }

    /// A chance to the nearest tenth of a percent (`96.6%`): for some that make up
    /// certainty together.
    pub fn chance_of_all(&self, ppb: u32) -> String {
        let tenth = CHANCE_SCALE / 1_000;
        let tenths = (ppb.min(CHANCE_SCALE) + tenth / 2) / tenth;
        format!(
            "{}{}{}{}",
            tenths / 10,
            self.decimal,
            tenths % 10,
            self.percent
        )
    }

    /// What is made in an hour, from thousandths: whole numbers, and two decimals
    /// under one (`0.42`), `<0.01` for less than that but some.
    pub fn an_hour(&self, milli: u64) -> String {
        match milli {
            0 | 1_000.. => self.count(i64::try_from(milli / 1_000).unwrap_or(i64::MAX)),
            1..10 => format!("<0{}01", self.decimal),
            _ => format!("0{}{:02}", self.decimal, milli / 10),
        }
    }

    /// Shares from hundredths of a percent, each whole and all with as many decimals
    /// as the one that needs most (`10.00%`, `0.35%`): parts to be put together.
    pub fn shares(&self, hundredths: &[u64]) -> Vec<String> {
        let all = |by: u64| hundredths.iter().all(|n| n.is_multiple_of(by));
        let (mark, pct) = (&self.decimal, &self.percent);
        let say = |&n: &u64| match (all(100), all(10)) {
            (true, _) => format!("{}{pct}", n / 100),
            (_, true) => format!("{}{mark}{}{pct}", n / 100, n % 100 / 10),
            _ => format!("{}{mark}{:02}{pct}", n / 100, n % 100),
        };
        hundredths.iter().map(say).collect()
    }

    /// Coins from copper coins: each kind that isn't zero, largest first
    /// (`1g 20s 5c`); none is `0c`. For a view that has the number beside it, which its
    /// painter shows as coins; what goes into other words is a [`purse`](Self::purse).
    pub fn coins(&self, copper: u64) -> String {
        Self::kinds(copper, [&self.gold, &self.silver, &self.copper])
    }

    /// The same for the middle of a text: after each count the mark of its coin
    /// ([`COIN_MARKS`]), which the painter draws as its picture. The player never reads a
    /// coin as a letter.
    pub fn purse(copper: u64) -> String {
        let marks = COIN_MARKS.map(String::from);
        Self::kinds(copper, marks.each_ref())
    }

    /// Each kind of coin that isn't zero with its sign after it.
    fn kinds(copper: u64, [gold, silver, small]: [&String; 3]) -> String {
        let parts = [
            (copper / (COIN_STEP * COIN_STEP), gold),
            (copper / COIN_STEP % COIN_STEP, silver),
            (copper % COIN_STEP, small),
        ];
        let shown: Vec<String> = parts
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, suffix)| format!("{n}{suffix}"))
            .collect();
        if shown.is_empty() {
            format!("0{small}")
        } else {
            shown.join(" ")
        }
    }

    /// A duration from engine steps ([`duration_tenths`](Self::duration_tenths)).
    pub fn duration_steps(&self, steps: u64) -> String {
        self.duration_tenths(steps.saturating_mul(10) / STEPS_PER_SECOND)
    }

    /// The same without a second unit that is empty: `12m`, not `12m 00s`.
    pub fn brief_steps(&self, steps: u64) -> String {
        let whole = self.duration_steps(steps);
        match whole.split_once(' ') {
            Some((first, rest)) if rest.starts_with("00") => first.to_owned(),
            _ => whole,
        }
    }

    /// A duration from whole seconds ([`duration_tenths`](Self::duration_tenths)).
    pub fn duration_secs(&self, secs: u64) -> String {
        self.duration_tenths(secs.saturating_mul(10))
    }

    /// A duration from tenths of a second, in its two largest units:
    /// `6.0s` under a minute, `3m 20s` under an hour, `1h 05m` under a
    /// day, then `2d 03h`.
    pub fn duration_tenths(&self, tenths: u64) -> String {
        let (d, h, m, s) = (&self.days, &self.hours, &self.minutes, &self.seconds);
        let secs = tenths / 10;
        if secs < 60 {
            let mark = &self.decimal;
            format!("{secs}{mark}{}{s}", tenths % 10)
        } else if secs < 3_600 {
            format!("{}{m} {:02}{s}", secs / 60, secs % 60)
        } else if secs < 86_400 {
            format!("{}{h} {:02}{m}", secs / 3_600, secs % 3_600 / 60)
        } else {
            format!("{}{d} {:02}{h}", secs / 86_400, secs % 86_400 / 3_600)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The English suffixes, from the game's own `en.ron`.
    fn en() -> Fmt {
        let ctx = crate::game().ctx().unwrap_or_else(|e| panic!("{e:?}"));
        Fmt::of(&ctx)
    }

    #[test]
    fn counts_are_short_and_cut() {
        let f = en();
        let cases: [(i64, &str); 16] = [
            (0, "0"),
            (7, "7"),
            (999, "999"),
            (1_000, "1K"),
            (1_099, "1K"),
            (1_234, "1.2K"),
            (1_299, "1.2K"),
            (99_999, "99.9K"),
            (100_000, "100K"),
            (999_999, "999K"),
            (1_250_000, "1.2M"),
            (45_600_000_000, "45.6B"),
            (7_000_000_000_000, "7T"),
            (-1_234, "-1.2K"),
            (-5, "-5"),
            (i64::MAX, "9223372T"),
        ];
        for (n, want) in cases {
            assert_eq!(f.count(n), want, "{n}");
        }
        assert_eq!(f.count(i64::MIN), "-9223372T");
    }

    #[test]
    fn skill_has_six_decimals_and_gains_a_sign() {
        let f = en();
        assert_eq!(f.skill(43_271_654), "43.271654");
        assert_eq!(f.skill(0), "0.000000");
        assert_eq!(f.skill(100 * SKILL_SCALE), "100.000000");
        assert_eq!(f.skill(5), "0.000005");
        assert_eq!(f.skill(-1_500_000), "-1.500000");
        assert_eq!(
            f.skill_parts(43_271_654),
            ("43".to_owned(), ".271654".to_owned())
        );
        assert_eq!(f.gain(22_230), "+0.022230");
        assert_eq!(f.gain(0), "+0.000000");
        assert_eq!(f.gain(-22_230), "-0.022230");
        assert_eq!(f.gain_short(13_748_498), "+13.74");
        assert_eq!(f.gain_short(-22_230), "-0.02");
        assert_eq!(
            (&*f.gain_short(9_999), &*f.gain_short(1)),
            ("<0.01", "<0.01")
        );
        assert_eq!(
            (&*f.gain_short(10_000), &*f.gain_short(0)),
            ("+0.01", "+0.00")
        );
        assert_eq!(f.gain_small(22_230), "+0.0222");
        assert_eq!(f.skill(i64::MAX), "9223372036854.775807");
    }

    #[test]
    fn quality_has_two_decimals_cut() {
        let f = en();
        assert_eq!(f.ql(713_800), "71.38");
        assert_eq!(f.ql(713_899), "71.38");
        assert_eq!(f.ql(999_960), "99.99");
        assert_eq!(f.ql(1_000_000), "100.00");
        assert_eq!(f.ql(10_000), "1.00");
        assert_eq!(f.ql(500), "0.05");
        assert_eq!(f.ql(0), "0.00");
        assert_eq!(f.ql(u32::MAX), "429496.72");
    }

    #[test]
    fn chances_are_whole_percent_from_ten() {
        let f = en();
        let cases: [(u32, &str); 11] = [
            (0, "0%"),
            (1, "<0.1%"),
            (999_999, "<0.1%"),
            (1_000_000, "0.1%"),
            (45_000_000, "4.5%"),
            (99_999_999, "9.9%"),
            (100_000_000, "10%"),
            (620_000_000, "62%"),
            (999_999_999, "99%"),
            (CHANCE_SCALE, "100%"),
            (u32::MAX, "100%"),
        ];
        for (ppb, want) in cases {
            assert_eq!(f.chance(ppb), want, "{ppb}");
        }
        // A second decimal only where there is one.
        let fine: [(u32, &str); 6] = [
            (0, "0%"),
            (500_000, "0.05%"),
            (3_500_000, "0.35%"),
            (3_000_000, "0.3%"),
            (45_000_000, "4.5%"),
            (123_400_000, "12%"),
        ];
        for (ppb, want) in fine {
            assert_eq!(f.chance_fine(ppb), want, "{ppb}");
        }
        // Less than one an hour is some.
        let hours = [(0, "0"), (9, "<0.01"), (10, "0.01"), (999, "0.99")];
        for (milli, want) in hours.into_iter().chain([(1_000, "1"), (12_900, "12")]) {
            assert_eq!(f.an_hour(milli), want, "{milli}");
        }
        assert_eq!(f.shares(&[1_000, 200]), ["10%", "2%"]);
        assert_eq!(f.shares(&[1_050, 200]), ["10.5%", "2.0%"]);
        assert_eq!(f.shares(&[1_000, 35]), ["10.00%", "0.35%"]);
    }

    #[test]
    fn coins_show_each_kind_that_isnt_zero() {
        let f = en();
        assert_eq!(f.coins(0), "0c");
        assert_eq!(f.coins(5), "5c");
        assert_eq!(f.coins(100), "1s");
        assert_eq!(f.coins(12_005), "1g 20s 5c");
        assert_eq!(f.coins(10_000), "1g");
        assert_eq!(f.coins(3_010_000), "301g");
        assert_eq!(f.coins(u64::MAX), "1844674407370955g 16s 15c");
    }

    #[test]
    fn durations_keep_their_two_largest_units() {
        let f = en();
        assert_eq!(f.duration_tenths(0), "0.0s");
        assert_eq!(f.duration_tenths(42), "4.2s");
        assert_eq!(f.duration_steps(360), "6.0s");
        assert_eq!(f.duration_steps(359), "5.9s");
        assert_eq!(f.duration_steps(5), "0.0s");
        assert_eq!(f.duration_secs(59), "59.0s");
        assert_eq!(f.duration_secs(60), "1m 00s");
        assert_eq!(f.duration_secs(200), "3m 20s");
        assert_eq!(f.duration_secs(3_599), "59m 59s");
        assert_eq!(f.duration_secs(3_600), "1h 00m");
        assert_eq!(f.duration_secs(3_900), "1h 05m");
        assert_eq!(f.duration_secs(86_399), "23h 59m");
        assert_eq!(f.duration_secs(86_400 * 2 + 3 * 3_600 + 59), "2d 03h");
        assert_eq!(f.duration_secs(u64::MAX), "21350398233460d 03h");
        assert_eq!(f.duration_steps(u64::MAX), "355839970557d 16h");
    }

    #[test]
    fn coins_in_a_text_are_marks_and_no_letters() {
        let [gold, silver, copper] = COIN_MARKS;
        assert_eq!(Fmt::purse(0), format!("0{copper}"));
        let all = format!("1{gold} 20{silver} 5{copper}");
        assert_eq!(Fmt::purse(12_005), all);
        assert!(!all.contains(char::is_alphabetic));
    }

    #[test]
    fn every_mark_and_suffix_comes_from_the_text() {
        let f = Fmt::from_text(|key| format!("<{key}>"));
        assert_eq!(f.count(1_234), "1<fmt.decimal>2<fmt.thousand>");
        assert_eq!(f.chance(620_000_000), "62<fmt.percent>");
        assert_eq!(f.coins(12_005), "1<fmt.gold> 20<fmt.silver> 5<fmt.copper>");
        assert_eq!(f.duration_secs(3_900), "1<fmt.hours> 05<fmt.minutes>");
        assert_eq!(f.duration_secs(86_400), "1<fmt.days> 00<fmt.hours>");
        assert_eq!(f.duration_secs(1), "1<fmt.decimal>0<fmt.seconds>");
        assert_eq!(f.coins(10_000), "1<fmt.gold>");
        assert_eq!(f.count(2_000_000), "2<fmt.million>");
        assert_eq!(f.count(3_000_000_000), "3<fmt.billion>");
        assert_eq!(f.count(4_000_000_000_000), "4<fmt.trillion>");
        assert_eq!(f.skill(1), "0<fmt.decimal>000001");
        assert_eq!(f.ql(10_000), "1<fmt.decimal>00");
    }
}
