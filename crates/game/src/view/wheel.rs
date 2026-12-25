//! A row with room for a few of many things: it shows some, says how many more
//! there are, and a click on that brings the next ones in, round and round. A
//! list that scrolls has [`ScrollView`](super::scroll::ScrollView); one that does
//! neither leaves something out that the player can't get at
//! (`docs/design/ui.md`, *Lists*).

/// The `room` of `all` to show, `from` clicks on: the first `kept` always (those
/// the player picked), then the others in turn. Gives with them how many are not
/// shown.
pub fn shown<T>(mut all: Vec<T>, kept: usize, room: usize, from: usize) -> (Vec<T>, usize) {
    let kept = kept.min(all.len());
    let others = all.len() - kept;
    let places = room.saturating_sub(kept).max(1);
    let hidden = others.saturating_sub(places);
    if hidden > 0 {
        all[kept..].rotate_left(from.saturating_mul(places) % others);
    }
    all.truncate(kept + others - hidden);
    (all, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thing_comes_round_and_what_is_picked_stays() {
        for (len, kept, room) in [(9, 0, 4), (9, 2, 4), (5, 4, 4), (12, 1, 7), (3, 0, 4)] {
            let all: Vec<usize> = (0..len).collect();
            let mut seen = vec![false; len];
            for from in 0..len {
                let (some, hidden) = shown(all.clone(), kept, room, from);
                assert_eq!(some.len() + hidden, len);
                assert!(some.len() <= room.max(kept + 1));
                assert_eq!(some[..kept], all[..kept]);
                for &n in &some {
                    seen[n] = true;
                }
            }
            assert!(seen.iter().all(|s| *s), "{len} {kept} {room}: {seen:?}");
        }
    }
}
