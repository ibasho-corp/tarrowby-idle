//! Frozen draws (`docs/architecture.md` §8, §14): the first 200 outputs of
//! each luck helper on three seeds. A change here changes every replay
//! and save: it is a save version change, never a golden to refresh.

use rules::Chance;
use rules::luck::{Rngs, pick_weighted, ppb_hit, span};

const SEEDS: [u64; 3] = [0, 1, 0x5EED_CAFE];
const N: usize = 200;

/// For one seed: `ppb_hit` at 30% on the work stream as `0`/`1`;
/// `span(x, 0, 9)` on the loot stream; `pick_weighted(x, [5, 0, 3, 2])` on
/// the combat stream; the sum of `span(x, 1000, 10^9)` on the world stream;
/// the first raw draw of each stream (work, rarity, loot, combat, world).
struct Golden {
    hits: &'static str,
    spans: &'static str,
    picks: &'static str,
    wide_sum: u64,
    firsts: [u32; 5],
}

const GOLDEN: [Golden; 3] = [
    Golden {
        hits: "00000000100101011011011010100000110101000010000000101000100010000000100000000010010111100010000011100101001101001100001001000000011110000110101101100001010000010100100000000100000000000110000000001100",
        spans: "71078491428937697223237937306883216676041405947968684198369418360494510823675762494092743858435723349490567969528550212340193189133422505875202769287576320503521731933245415939626794373020356918232276",
        picks: "02000330300020203002220232020220200200030200302003023000002022222330203032000222220002220300030002000320202232002000330303230002223203002002032223020322022022000302300300033020000002322020302202000223",
        wide_sum: 102_033_917_115,
        firsts: [
            3_549_780_370,
            3_281_855_304,
            3_350_166_474,
            871_312_540,
            1_976_097_773,
        ],
    },
    Golden {
        hits: "10101001100000011001000000000110000000010010000001011000100011011100001001010010000001000001000001001110111001000111010000000001000000100001011000001001000101100001100101100001010000001010001011001000",
        spans: "77681199913533855344780450692119081042154762356051463745284687237315698619316509521224122131397132347412188622401704587957193478647376386863924369341468472153573599809487145656563937614078724585189900",
        picks: "00320000303000200300022200302032000330032332202000222300002203000030303003020202030203220002000203002202333023202303020020002320032200000000020202332020300032023002203000003020300003000330200220023322",
        wide_sum: 97_025_606_758,
        firsts: [
            942_891_984,
            450_467_230,
            3_112_835_777,
            1_445_431_568,
            3_967_863_421,
        ],
    },
    Golden {
        hits: "01001110010100000001000000001010001011001001000101110000001000100001010100011011001010100010000001000000001011100000000010100000000000110000011000100101110010010000111110010111001001010101011100001000",
        spans: "17224111579394642146462510177924926899623185717545811421683061952918107618444402904039931157326925861897901419841339811278725842186248203173205144118503728388135201801511978513987607587138495097690583",
        picks: "20020000303030230230002322220200002000032000200303200023030003002202020030000032020002220020220220022032020023020202200220230200220222000020300300002020032002000020022300330032003230003030020020002203",
        wide_sum: 95_850_320_962,
        firsts: [
            1_568_246_153,
            1_960_325_442,
            702_983_513,
            2_985_727_076,
            448_508_950,
        ],
    },
];

fn digit(n: u64) -> char {
    char::from_digit(u32::try_from(n).unwrap_or(u32::MAX), 10).unwrap_or('?')
}

fn actual(seed: u64) -> (String, String, String, u64, [u32; 5]) {
    let fresh = Rngs::new(seed);
    let firsts = [
        fresh.work.clone().next_u32(),
        fresh.rarity.clone().next_u32(),
        fresh.loot.clone().next_u32(),
        fresh.combat.clone().next_u32(),
        fresh.world.clone().next_u32(),
    ];
    let mut r = fresh;
    let hits = (0..N)
        .map(|_| {
            if ppb_hit(r.work.next_u32(), Chance(300_000_000)) {
                '1'
            } else {
                '0'
            }
        })
        .collect();
    let spans = (0..N)
        .map(|_| digit(span(r.loot.next_u32(), 0, 9)))
        .collect();
    let picks = (0..N)
        .map(|_| {
            let i = pick_weighted(r.combat.next_u32(), &[5, 0, 3, 2]).unwrap_or(9);
            digit(u64::try_from(i).unwrap_or(9))
        })
        .collect();
    let wide_sum = (0..N)
        .map(|_| span(r.world.next_u32(), 1_000, 1_000_000_000))
        .sum();
    (hits, spans, picks, wide_sum, firsts)
}

#[test]
fn the_first_200_draws_of_each_helper_are_frozen() {
    for (seed, golden) in SEEDS.iter().zip(&GOLDEN) {
        let (hits, spans, picks, wide_sum, firsts) = actual(*seed);
        let got = format!(
            "    Golden {{\n        hits: \"{hits}\",\n        spans: \"{spans}\",\n        picks: \"{picks}\",\n        wide_sum: {wide_sum},\n        firsts: {firsts:?},\n    }},"
        );
        assert_eq!(hits, golden.hits, "seed {seed}:\n{got}");
        assert_eq!(spans, golden.spans, "seed {seed}:\n{got}");
        assert_eq!(picks, golden.picks, "seed {seed}:\n{got}");
        assert_eq!(wide_sum, golden.wide_sum, "seed {seed}:\n{got}");
        assert_eq!(firsts, golden.firsts, "seed {seed}:\n{got}");
    }
}

#[test]
fn the_goldens_look_like_their_chances() {
    for golden in &GOLDEN {
        let hits = golden.hits.bytes().filter(|&b| b == b'1').count();
        assert!((30..=90).contains(&hits), "30% of 200 hit {hits} times");
        assert!(!golden.picks.contains('1'), "a weight of 0 was picked");
    }
}
