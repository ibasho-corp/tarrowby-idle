//! What moves, from ticks alone (60 a second), so any moment of it can be
//! drawn and tested (`docs/design/look.md`, *Motion*). Whole numbers only.

/// `n` as a count of `u32`, `i32::MAX` at most.
fn px(n: u64) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// From 0 to `to` over `of` ticks, fast then slow: `to` from `of` on.
pub fn ease_out(age: u32, of: u32, to: i32) -> i32 {
    if age >= of {
        return to;
    }
    let (left, of) = (i64::from(of - age), i64::from(of));
    let to_go = i64::from(to) * left * left / (of * of);
    to.saturating_sub(i32::try_from(to_go).unwrap_or(to))
}

/// How far a gain of `age` has risen, of `height` over its `life`.
pub fn rise(age: u32, life: u32, height: i32) -> i32 {
    ease_out(age, life, height)
}

/// How solid a thing of `age` is: whole, then clear over the last `over`
/// ticks of its `life`.
pub fn fade(age: u32, life: u32, over: u32) -> u8 {
    let left = life.saturating_sub(age).min(over.max(1));
    u8::try_from(u64::from(left) * 255 / u64::from(over.max(1))).unwrap_or(u8::MAX)
}

/// The lamp's strength at `now`, a percent: it steps between a few close
/// ones a few times a second, never the same way twice running.
pub fn flicker(now: u64) -> u8 {
    const STEPS: [u8; 11] = [100, 94, 97, 90, 100, 96, 92, 98, 94, 100, 91];
    // Eleven steps of thirteen ticks: about five a second.
    let step = usize::try_from(now / 13 % 11).unwrap_or(0);
    STEPS[step]
}

/// Whether words `over` pixels too wide for their line stand still, over its sides: a slide
/// of a pixel or two looks like a fault.
pub const fn stands(over: i32) -> bool {
    over <= 3
}

/// How far to the left words `over` pixels too wide for their box stand at `now`: at
/// their start for a good while, slowly to their end, a rest there, and back.
pub fn slide(now: u64, over: i32) -> i32 {
    // Six seconds, two, and fifteen pixels a second.
    const START: u64 = 360;
    const END: u64 = 120;
    const EACH: u64 = 4;
    let way = u64::try_from(over.max(0)).unwrap_or(0) * EACH;
    let at = now % (START + END + 2 * way);
    let out = at.saturating_sub(START).min(way);
    let back = at.saturating_sub(START + way + END);
    px((out - back) / EACH)
}

/// From 0 up to `to` and back, once every `period` ticks.
pub fn pulse(now: u64, period: u64, to: i32) -> i32 {
    let half = (period / 2).max(1);
    let at = now % (half * 2);
    let up = if at < half { at } else { half * 2 - at };
    let to = u64::try_from(to.max(0)).unwrap_or(0);
    px(to * up / half)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_too_wide_slide_to_their_end_and_back() {
        // 40 pixels: 160 ticks each way, between a rest of 360 and one of 120.
        let at = [0, 359, 440, 520, 639, 720, 800].map(|now| slide(now, 40));
        assert_eq!(at, [0, 0, 20, 40, 40, 20, 0]);
        let all: Vec<i32> = (0..800).map(|now| slide(now, 40)).collect();
        assert!(all.windows(2).all(|w| (w[0] - w[1]).abs() <= 1), "{all:?}");
        assert!((0..800).all(|now| slide(now, 0) == 0 && slide(now, -3) == 0));
        assert_eq!(
            [-9, 0, 1, 3, 4, 40].map(stands),
            [true, true, true, true, false, false]
        );
    }

    #[test]
    fn what_eases_out_starts_fast_and_ends_there() {
        assert_eq!(ease_out(0, 10, 40), 0);
        assert_eq!(ease_out(10, 10, 40), 40);
        assert_eq!(ease_out(99, 10, 40), 40);
        let at: Vec<i32> = (0..=10).map(|t| ease_out(t, 10, 40)).collect();
        assert!(at.windows(2).all(|w| w[0] <= w[1]), "{at:?}");
        assert!(at[5] > 20, "past half way at half time: {at:?}");
        assert_eq!(rise(0, 0, 40), 40, "a life of nothing is over");
    }

    #[test]
    fn what_fades_is_whole_until_its_end() {
        assert_eq!(fade(0, 60, 20), 255);
        assert_eq!(fade(40, 60, 20), 255);
        assert_eq!(fade(50, 60, 20), 127);
        assert_eq!(fade(60, 60, 20), 0);
        assert_eq!(fade(600, 60, 0), 0);
    }

    #[test]
    fn light_moves_and_stays_in_its_bounds() {
        let lit: Vec<u8> = (0..600).map(flicker).collect();
        assert!(lit.iter().all(|&p| (90..=100).contains(&p)));
        assert!(lit.iter().any(|&p| p != lit[0]));
        assert_eq!(pulse(0, 60, 10), 0);
        assert_eq!(pulse(30, 60, 10), 10);
        assert_eq!(pulse(60, 60, 10), 0);
        assert_eq!(pulse(7, 0, 10), 10, "no period never divides by nothing");
    }
}
