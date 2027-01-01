//! A save as large as one gets: its plain size is judged here, by the rules' tests, and
//! what is stored of it, packed, by the game's (`crates/game/tests/it/saving.rs`), which
//! reads this file too.

use std::collections::BTreeMap;

use rules::content::fixtures;
use rules::save::dto::{
    BankDto, CopiesDto, HeldDto, InstanceDto, PassDto, SavePart, StackDto, WorldDto, lots,
    qualities,
};
use rules::save::{SAVE_VERSION, SaveFile};
use rules::state::{Lot, Stack};
use rules::units::Fine;
use rules::{Ql, World};

use super::Made;

/// A record of every item of a late game.
fn many_records() -> rules::records::RecordsDto {
    // A quarter of them can be upgraded.
    let had = |i: u32| rules::records::HadDto {
        count: u64::MAX / 1_000_000,
        best: 1_000_000,
        upgraded: if i < 470 { 1_000_000 } else { 0 },
    };
    let things = (0..1_800).map(|i| (format!("item_{i:04}_lump_of_silver"), had(i)));
    rules::records::RecordsDto {
        things: things.collect(),
        opened: (0..25)
            .map(|i| (format!("casket_{i:02}_of_a_camp"), u32::MAX))
            .collect(),
        trails: (0..25)
            .map(|i| (format!("casket_{i:02}_of_a_camp"), u32::MAX))
            .collect(),
        ..rules::records::RecordsDto::default()
    }
}

/// 500 plain copies of one kind, spread over all qualities.
fn five_hundred_copies(i: usize) -> CopiesDto {
    let mut seed = u32::try_from(i).unwrap_or(0) + 1;
    let mut any = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        Ql((100 + (seed >> 8) % 9_900) * Ql::HUNDREDTH)
    };
    let mut all: BTreeMap<Ql, u64> = BTreeMap::new();
    for _ in 0..500 {
        *all.entry(any()).or_default() += 1;
    }
    CopiesDto {
        item: format!("steel_large_maul_head_{i:03}"),
        rarity: String::new(),
        of: qualities(all.into_iter()),
    }
}

/// The `i`th stack of a maxed save, with units in every fine band from 1 up.
fn maxed_stack(i: usize) -> StackDto {
    let mut seed = u32::try_from(i).unwrap_or(0) + 1;
    let mut stack = Stack::default();
    let bands = Ql(Ql::SCALE).fine().0..Ql::MAX.fine().0;
    let each = 600_000_000 / u64::from(bands.end - bands.start);
    for band in bands {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let ql = band * Fine::STEP + (seed >> 8) % Fine::STEP;
        stack.put_lot(Lot {
            count: each,
            ql_sum: u64::from(ql) * each + each / 3,
        });
    }
    StackDto {
        item: format!("item_{:03}_lump_of_silver", i / 4),
        rarity: ["common", "rare", "supreme", "fantastic"][i % 4].to_owned(),
        tier: 1,
        locked: true,
        lots: lots(&stack),
        ..StackDto::default()
    }
}

/// The first `n` of them, side by side.
fn maxed_stacks(n: usize) -> HeldDto {
    let mut held = HeldDto::default();
    for i in 0..n {
        held.push(&maxed_stack(i));
    }
    held
}

/// Every recipe whose goods sell (there are 1,404 in 0.6.3) with a mark, and fourteen of
/// each that wait, more than it takes for a sale of most: of half of them units of
/// fourteen qualities, of the others things.
fn many_marks() -> Vec<String> {
    let mark = |i: usize| {
        let mut seed = u32::try_from(i).unwrap_or(0) + 1;
        let mut any = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Ql((100 + (seed >> 8) % 9_900) * Ql::HUNDREDTH)
        };
        let head = format!("action_{i:04}_forge_large_maul_head:1000000!");
        let item = format!("item_{i:04}_lump_of_silver");
        if i.is_multiple_of(2) {
            let mut stack = Stack::default();
            (0..14).for_each(|_| stack.put(1, any()));
            return format!("{head} {item}={}", lots(&stack));
        }
        let mut all: BTreeMap<Ql, u64> = BTreeMap::new();
        (0..14).for_each(|_| *all.entry(any()).or_default() += 1);
        format!("{head} {item}/{}", qualities(all.into_iter()))
    };
    (0..1_500).map(mark).collect()
}

/// Every item found in every tier, many times.
fn many_finds() -> BTreeMap<String, Vec<u32>> {
    (0..1_800)
        .map(|i| (format!("item_{i:04}_lump_of_silver"), vec![999, 99, 9]))
        .collect()
}

/// A late save (architecture §12): 130 skills, 500 stacks, 100 single things, 300
/// familiarity rows, with ids as long as real ones.
pub fn save(made: Made) -> SaveFile {
    let world = WorldDto {
        records: many_records(),
        kitchen: rules::save::dto::KitchenDto::default(),
        back: None,
        next_foe: u64::MAX,
        finds: many_finds(),
        seed: u64::MAX,
        rng: rules::luck::Rngs::new(u64::MAX),
        now: u64::MAX / 3,
        skills: (0..130)
            .map(|i| (format!("skill_{i:03}_weaponsmithing"), 99_999_999))
            .collect(),
        chars: (0..12)
            .map(|i| (format!("char_{i:02}_soul_depth"), 99_999_999))
            .collect(),
        familiarity: (0..300)
            .map(|i| (format!("action_{i:03}_forge_large_maul_head"), u32::MAX))
            .collect(),
        bank: BankDto {
            held: maxed_stacks(500),
            stacks: Vec::new(),
            copies: (0..200).map(five_hundred_copies).collect(),
            instances: (0..100)
                .map(|i| InstanceDto {
                    id: u32::MAX - i,
                    item: format!("item_{i:03}_large_maul_of_glimmer"),
                    ql: 1_000_000,
                    best: Some(1_000_000),
                    used: u32::MAX,
                    rarity: "fantastic".to_owned(),
                    enchants: (0..3)
                        .map(|e| (format!("enchant_{e}_blessing_of_storms"), 2_000_000))
                        .collect(),
                    locked: true,
                    pass: Some(PassDto {
                        at: 4,
                        missed: true,
                        gained: 40_000,
                    }),
                })
                .collect(),
            splits: (0..125)
                .map(|i| (format!("item_{i:03}_lump_of_silver"), 500_000))
                .collect(),
            slots: u16::MAX,
            // Of two stacks in five.
            bundled: HeldDto {
                sizes: vec![1 << 20; 200],
                ..maxed_stacks(200)
            },
            bundles: Vec::new(),
            hold: maxed_stacks(10),
        },
        equipped: (0..16)
            .map(|i| (format!("slot_{i:02}_left_hand"), u32::MAX - i))
            .collect(),
        coins: u64::MAX,
        activity: rules::save::dto::ActivityDto {
            kind: "working".to_owned(),
            ..Default::default()
        },
        settings: rules::save::dto::SettingsDto::default(),
        stats: rules::save::dto::StatsDto::default(),
        upgrades: (0..50)
            .map(|i| format!("upgrade_{i:02}_bank_slots"))
            .collect(),
        shops: BTreeMap::from([(
            "trader".to_owned(),
            BTreeMap::from([(0, u32::MAX), (1, u32::MAX)]),
        )]),
        next_instance: u32::MAX,
        buffs: rules::save::dto::BuffsDto {
            rested: u64::MAX,
            keep_rested: true,
            kept: Some(false),
            draught: None,
        },
        body: rules::save::dto::BodyDto::default(),
        away: Some(rules::save::dto::AwayDto::default()),
        autosell: many_marks(),
        ..World::new(0).to_dto(&fixtures::tiny())
    };
    SaveFile {
        version: SAVE_VERSION,
        made,
        saved_at_ms: u64::MAX,
        newest_wall_ms: u64::MAX,
        hash: u64::MAX,
        world,
        orphans: (0..100)
            .map(|i| format!("stack:item_{i:03}_old:common:0"))
            .map(|key| (key, "(item:\"x\")".to_owned()))
            .collect(),
        opened: String::new(),
        guide: String::new(),
    }
}
