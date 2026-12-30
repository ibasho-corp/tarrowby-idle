//! How a save is stored (ADR-0020): its text deflated, and written as text
//! again, as the engine's storage takes nothing else.
//!
//! ```text
//! packed1:<check, 10 characters><body>
//! ```
//!
//! - `packed1:` tells it from a plain save, which starts with `(`. The `1` is
//!   the kind: a new way to pack is a new one, and this one stays readable.
//! - The check is the FNV-1a of the kind and the body: a file cut short or
//!   changed anywhere is refused before anything is unpacked.
//! - The body is raw deflate. It and the check are in base 85 (Z85's
//!   characters: none that a browser, a file or a line of code needs escaped).
//!
//! A save that isn't packed is given back as it is, so every older one opens,
//! and so does one edited by hand: `cargo run -p tarrowby-idle --example
//! unpack -- <file>` writes a stored save out plain.

use std::borrow::Cow;

use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};
use rules::save::{SAVE_VERSION, SaveError};

/// What every packed save starts with, before its kind and a `:`.
// check-text: not player text, the mark of a packed save
const MARK: &str = "packed";
/// The kind this build writes.
const KIND: u8 = b'1';
/// How hard deflate looks: harder gains nothing on a save (ADR-0020).
const LEVEL: u8 = 6;
/// The same for a text longer than [`LONG`]: a tenth of the time, so that a frame has
/// room for it (ADR-0021).
const LEVEL_LONG: u8 = 1;
/// The longest text, in bytes, that is packed as hard as it goes. A week's save is
/// about 40,000.
const LONG: usize = 96 << 10;
/// The longest text packed or unpacked, in bytes: sixteen times the most a save
/// may be. No file makes the game ask for more memory than this.
pub const MOST: usize = 8 << 20;
/// The characters of the check.
const CHECK: usize = 10;
/// Why a save is refused that is cut short or changed.
// check-text: not player text, for a log
const DAMAGED: &str = "a packed save that is damaged";
/// Why one is refused that is whole, but unpacks to too much or to no text.
// check-text: not player text, for a log
const NO_SAVE: &str = "a packed save that holds none";

/// `text` as it is stored.
pub fn pack(text: &str) -> String {
    if text.len() > MOST {
        // It would be refused when read: better plain than lost.
        return text.to_owned();
    }
    let level = if text.len() > LONG { LEVEL_LONG } else { LEVEL };
    let body = to_85(&compress_to_vec(text.as_bytes(), level));
    let check = check(KIND, &body);
    format!("{MARK}{}:{check}{body}", char::from(KIND))
}

/// The text of a stored save, packed or plain.
pub fn unpack(stored: &str) -> Result<Cow<'_, str>, SaveError> {
    let Some(rest) = stored.strip_prefix(MARK) else {
        return Ok(Cow::Borrowed(stored));
    };
    let damaged = || SaveError::Unreadable(DAMAGED.to_owned());
    // An editor may end the file with a new line.
    let rest = rest.trim_ascii_end();
    let kind = *rest.as_bytes().first().ok_or_else(damaged)?;
    let packed = rest.get(1..).and_then(|r| r.strip_prefix(':'));
    let (said, body) = packed
        .and_then(|p| p.split_at_checked(CHECK))
        .ok_or_else(damaged)?;
    if said != check(kind, body) {
        return Err(damaged());
    }
    if kind != KIND {
        // Whole, and of a kind a later build made up.
        let version = SAVE_VERSION + 1;
        return Err(SaveError::Newer { version });
    }
    let bytes = from_85(body).ok_or_else(damaged)?;
    let text = decompress_to_vec_with_limit(&bytes, MOST).ok();
    text.and_then(|text| String::from_utf8(text).ok())
        .map(Cow::Owned)
        .ok_or_else(|| SaveError::Unreadable(NO_SAVE.to_owned()))
}

/// The check of a body of `kind`. Written out here, as it may never change.
fn check(kind: u8, body: &str) -> String {
    let hash = std::iter::once(kind)
        .chain(body.bytes())
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    to_85(&hash.to_be_bytes())
}

/// Z85's digits.
// check-text: not player text, an alphabet
const DIGITS: &[u8; 85] =
    b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#";

/// Each byte's value as a digit; 85 for one that isn't.
const VALUES: [u8; 256] = {
    let mut values = [85; 256];
    let mut value = 0;
    while value < 85 {
        values[DIGITS[value as usize] as usize] = value;
        value += 1;
    }
    values
};

/// `bytes` in base 85: five characters for each four, and one more than its
/// bytes for what is left.
fn to_85(bytes: &[u8]) -> String {
    let mut out = Vec::with_capacity(bytes.len().div_ceil(4) * 5);
    for four in bytes.chunks(4) {
        let mut whole = [0; 4];
        whole[..four.len()].copy_from_slice(four);
        let mut whole = u32::from_be_bytes(whole);
        let mut digits = [0; 5];
        for digit in digits.iter_mut().rev() {
            *digit = DIGITS[(whole % 85) as usize];
            whole /= 85;
        }
        out.extend_from_slice(&digits[..=four.len()]);
    }
    // The digits are plain characters.
    String::from_utf8(out).unwrap_or_default()
}

/// The bytes of `text` in base 85, if it is that.
fn from_85(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len().div_ceil(5) * 4);
    let (fives, rest) = text.as_bytes().as_chunks::<5>();
    for five in fives {
        let values = five.map(|c| VALUES[usize::from(c)]);
        if values.contains(&85) {
            return None;
        }
        let whole = values.iter().fold(0, |sum, &v| sum * 85 + u64::from(v));
        out.extend_from_slice(&u32::try_from(whole).ok()?.to_be_bytes());
    }
    for five in rest.chunks(5) {
        let mut whole = 0_u64;
        for at in 0..5 {
            // What isn't there counts as the highest digit, to round up.
            let value = five.get(at).map_or(84, |&c| VALUES[usize::from(c)]);
            if value == 85 {
                return None;
            }
            whole = whole * 85 + u64::from(value);
        }
        let bytes = u32::try_from(whole).ok()?.to_be_bytes();
        // One character alone holds no byte.
        let len = five.len().checked_sub(1).filter(|&n| n > 0)?;
        out.extend_from_slice(&bytes[..len]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use rules::content::fixtures;
    use rules::save::SaveFile;
    use rules::units::{Pts, Ql};

    use super::*;
    use crate::session::Session;

    /// A text of kind 1, packed by another program (zlib), and the text: it opens
    /// in every later build. Never change it.
    const FIRST: (&str, &str) = (
        "packed1:qwo<G=Iicz^<N<vd:Dn:VOH8XpaP4jV5gD?.3TWf0r",
        "(version:3,saved:[1,1,1,1,1,1,1,1,1,1,1,1])",
    );

    /// `body` with the mark and the right check of `kind`.
    fn marked(kind: u8, body: &str) -> String {
        let check = check(kind, body);
        format!("{MARK}{}:{check}{body}", char::from(kind))
    }

    /// The save of a game a little way in.
    fn save() -> String {
        let mut session = Session::new_game(fixtures::tiny(), 7);
        session.frame(600, None);
        session.save_text(None)
    }

    #[test]
    fn a_save_packs_smaller_into_plain_characters_and_back() {
        let text = save();
        let packed = pack(&text);
        // Even a new game's, with little in it but numbers.
        assert!(packed.len() < text.len());
        let stack = |n| format!("(item:\"log_{n}\",rarity:\"common\",count:{n}),");
        let bank: String = (0..200).map(stack).collect();
        assert!(pack(&bank).len() * 5 < bank.len());
        assert!(packed.starts_with("packed1:"));
        assert!(packed.bytes().all(|b| b.is_ascii_graphic()));
        assert!(!packed.contains(['"', '\\', '\'', '`']));
        assert_eq!(unpack(&packed).unwrap(), text);
        // An editor's last line.
        assert_eq!(unpack(&format!("{packed}\r\n")).unwrap(), text);
    }

    #[test]
    fn what_was_packed_once_opens_for_good() {
        let (packed, text) = FIRST;
        assert_eq!(unpack(packed).unwrap(), text);
        assert_eq!(unpack(&pack(text)).unwrap(), text);
    }

    #[test]
    fn a_plain_save_is_given_back_as_it_is() {
        for plain in [save().as_str(), "(version:1", "", "not a save", "pack"] {
            assert!(matches!(unpack(plain), Ok(Cow::Borrowed(t)) if t == plain));
        }
    }

    #[test]
    fn a_packed_save_cut_anywhere_is_refused() {
        let packed = pack(&save());
        let read = |text: &str| unpack(text).and_then(|t| SaveFile::read(&t));
        assert!(read(&packed).is_ok());
        for len in 0..packed.len() {
            let cut = read(&packed[..len]);
            assert!(matches!(cut, Err(SaveError::Unreadable(_))), "at {len}");
        }
    }

    #[test]
    fn a_packed_save_with_any_bit_flipped_is_refused() {
        let packed = pack(&save());
        for at in 0..packed.len() {
            for bit in 0..8 {
                let mut bytes = packed.clone().into_bytes();
                bytes[at] ^= 1 << bit;
                // The storage gives no text that isn't UTF-8.
                let Ok(flipped) = String::from_utf8(bytes) else {
                    continue;
                };
                let read = unpack(&flipped).and_then(|t| SaveFile::read(&t));
                let refused = matches!(read, Err(SaveError::Unreadable(_)));
                assert!(refused, "bit {bit} at {at}");
            }
        }
    }

    #[test]
    fn a_save_that_unpacks_to_too_much_is_refused_and_never_written() {
        let huge = " ".repeat(MOST + 1);
        let bomb = marked(KIND, &to_85(&compress_to_vec(huge.as_bytes(), LEVEL)));
        assert!(bomb.len() < 100_000);
        assert!(matches!(unpack(&bomb), Err(SaveError::Unreadable(_))));
        // One that long stays plain, so it is never lost.
        assert_eq!(pack(&huge), huge);
        let most = &huge[1..];
        assert_eq!(unpack(&pack(most)).unwrap(), most);
    }

    #[test]
    fn a_right_check_on_nonsense_is_refused() {
        let not_text = to_85(&compress_to_vec(b"\xff\xfe", LEVEL));
        for body in ["", "0", "00000", "#####", "\"\"", "é", &not_text] {
            let read = unpack(&marked(KIND, body)).map(Cow::into_owned);
            assert!(matches!(read, Err(SaveError::Unreadable(_))), "{body}");
        }
    }

    #[test]
    fn a_later_kind_is_a_newer_save_only_when_it_is_whole() {
        let later = marked(b'2', "whatever it holds");
        assert!(matches!(unpack(&later), Err(SaveError::Newer { .. })));
        let cut = unpack(&later[..later.len() - 1]).map(Cow::into_owned);
        assert!(matches!(cut, Err(SaveError::Unreadable(_))));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn any_world_packs_and_unpacks_to_the_same_text(
            seed: u64,
            ticks in 0_u32..5_000,
            points in prop::collection::vec(1_u32..100, 1..8),
            // How many of each item, and their quality.
            got in prop::collection::vec((0_u32..100_000, 1_u32..100), 0..12),
        ) {
            let mut session = Session::new_game(fixtures::tiny(), seed);
            session.frame(ticks, None);
            let content = session.sim.content.clone();
            let world = &mut session.sim.world;
            for (skill, points) in world.skills.iter_mut().zip(points) {
                *skill = Pts::points(points);
            }
            for ((item, def), (n, ql)) in content.items.iter().zip(got) {
                let n = if def.stack { n } else { n % 3 };
                if n > 0 {
                    world.grant(&content, item, n, Ql(ql * Ql::SCALE));
                }
            }
            let text = session.save_text(None);
            let packed = pack(&text);
            prop_assert_eq!(&*unpack(&packed).unwrap(), &text);
            let (back, _) = Session::load(content, &packed, None).unwrap();
            prop_assert_eq!(back.sim.hash(), session.sim.hash());
        }

        #[test]
        fn any_text_packs_and_unpacks_to_itself(text in "\\PC*|[a-z(){}:,\n0-9]{0,2000}") {
            let packed = pack(&text);
            prop_assert_eq!(&*unpack(&packed).unwrap(), &text);
        }

        #[test]
        fn any_bytes_go_through_base_85(bytes: Vec<u8>) {
            prop_assert_eq!(from_85(&to_85(&bytes)), Some(bytes));
        }

        #[test]
        fn no_text_after_the_mark_ends_the_game(text in ".{0,200}", right: bool) {
            let stored = if right { marked(KIND, &text) } else { format!("{MARK}{text}") };
            let _ = unpack(&stored);
        }
    }
}
