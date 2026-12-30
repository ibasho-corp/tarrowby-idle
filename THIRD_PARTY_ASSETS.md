# Third-party assets

Every non-crate third-party item shipped with the game (fonts, images,
icons, audio, vendored files) is listed here (AGENTS.md rule 6). Rust
crates are checked by `cargo deny` (`deny.toml`) and their notices go into
every package's `NOTICES.txt` by `cargo shuyi export`.

Only permissive licenses are allowed: no copyleft, no non-commercial,
nothing that costs money per copy. **Bought art** is allowed under its
store license and is listed here too, with the seller, the pack, the
license as the store states it, the date bought, and whether it is
AI-assisted; its files and license text live only in the private
repository (`private/library/`, `private/files/`, `private/music/`), never in this public
one. For every other item the license text is committed next to the item,
and named in `shuyi.ron`'s `notices` when a package ships it.

A new row comes with its credit in the same PR (the `work-ticket` skill).
Nothing from Wurmpedia, the MMO it documents, or Melvor Idle is ever an
asset of this game (AGENTS.md rules 13–15).

## Shipped

| Item | Where | Author / source | License | License text |
| ---- | ----- | --------------- | ------- | ------------ |
| Terminus Font 4.49.1 (`ter-u16n`), as the font atlas | `crates/game/files/font/`, from `files-src/ter-u16n.bdf` | Dimitar Toshkov Zhekov, <https://terminus-font.sourceforge.net/> | SIL Open Font License 1.1 | [`crates/game/files/font/Terminus-LICENSE.txt`](crates/game/files/font/Terminus-LICENSE.txt) |
| Almendra Bold 1.004, modified (fewer characters, an arrow added, its figures redrawn from Lora's by `files-src/numerals.py`, its reserved name taken out), baked at 88, 44, 30, 22 and 18 pixels | `crates/game/files/fonts/display_*`, from `files-src/display.ttf` | Ana Sanfelippo, <https://fonts.google.com/specimen/Almendra> | SIL Open Font License 1.1 | [`crates/game/files/fonts/Almendra-LICENSE.txt`](crates/game/files/fonts/Almendra-LICENSE.txt) |
| Lora Bold 1.014, modified the same way, baked at 17, 15 and 13 pixels | `crates/game/files/fonts/body_*`, from `files-src/body.ttf` | Cyreal (Olga Karpushina, Alexei Vanyashin), <http://cyreal.org/> | SIL Open Font License 1.1 | [`crates/game/files/fonts/Lora-LICENSE.txt`](crates/game/files/fonts/Lora-LICENSE.txt) |
| *Snowland Town*, a music loop | `music/work_snowland.ogg` (private) | Matthew Pablo, <www.matthewpablo.com>, <https://opengameart.org/content/snowland-town> | CC BY 3.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Pleasant Creek*, a music loop | `music/work_pleasant_creek.ogg` (private) | Matthew Pablo, <www.matthewpablo.com>, <https://opengameart.org/content/pleasant-creek> | CC BY 3.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Epic Departure [v2]*, a music loop | `music/fight_epic_departure.ogg` (private) | Of Far Different Nature, <https://fardifferent.carrd.co/>, <https://opengameart.org/content/essentials-pack-for-fantasy-games-loop-box-3-orchestral-soundtracks-for-rpgs-and-adventures> | CC BY 4.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Medieval: The Old Tower Inn*, a music loop | `music/work_old_tower_inn.ogg` (private) | RandomMind, <https://opengameart.org/content/medieval-the-old-tower-inn> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Medieval: King's Feast*, a music loop | `music/home_kings_feast.ogg` (private) | RandomMind, <https://opengameart.org/content/medieval-kings-feast> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Medieval: Minstrel Dance*, a music loop | `music/home_minstrel_dance.ogg` (private) | RandomMind, <https://opengameart.org/content/medieval-minstrel-dance> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Determined Pursuit (epic orchestra loop)*, a music loop | `music/fight_determined_pursuit.ogg` (private) | Emma_MA, <https://opengameart.org/content/determined-pursuit-epic-orchestra-loop> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Medieval: Market Day*, a music track | `music/work_market_day.ogg` (private) | RandomMind, <https://opengameart.org/content/medieval-market-day> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Medieval: Rejoicing*, a music track | `music/home_rejoicing.ogg` (private) | RandomMind, <https://opengameart.org/content/medieval-rejoicing> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Medieval: Battle*, a music track | `music/fight_battle.ogg` (private) | RandomMind, <https://opengameart.org/content/medieval-battle> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Battle Theme A*, a music track | `music/fight_battle_theme.ogg` (private) | cynicmusic (The Cynic Project), <https://opengameart.org/content/battle-theme-a> | CC0 1.0 | [`files-src/music/CREDITS.txt`](files-src/music/CREDITS.txt) |
| *Impact Sounds* and *RPG Audio*, parts of them cut and mixed by `files-src/sfx/make.py` | `crates/game/files/sfx/*.ogg` (all but `splash_*`, `bellows_*`, `file_*`, `hiss_*` and `rub_*`, which are ours) | Kenney, <https://kenney.nl/assets/impact-sounds>, <https://kenney.nl/assets/rpg-audio> | CC0 1.0 | [`files-src/sfx/LICENSE.txt`](files-src/sfx/LICENSE.txt) |

The music is modified: each loop was brought to one loudness with the others
and saved as Ogg Vorbis (*The Old Tower Inn* and *Epic Departure* also fade
for 4 ms at each end, where the loop clicked). Each licence was read on its
page on 2026-12-19; the private repository's `library/<creator>/licences/`
has the notes. The credit each asks for is on the game's credits screen, from
`crates/game/files/audio.ron`, and in every package's `NOTICES.txt`.

The two letter faces were made from copies already on the development machine, whose own
name tables state the version, the authors and the license above. Before a
release, compare them with the authors' own downloads (ticket 0112).

The look's materials, frames, marks, scenes, cards' pictures and fighters
(`skin/kit.png`, `skin/scenes.png`, `skin/cards.png`, `skin/portraits.png`,
`skin/props.png`, private), all but 48 figures on `skin/portraits.png` (below),
and 1,392 of the 2,001 icons (dishes and the pantry, fish, plants, ores, logs, boards,
bows, furniture, necklaces, banded armor, the crude tools and more) are the
game's own: scripts draw them, some from a Raven shape in other colors.

The program's icon (`files-src/icon.png`, `crates/game/icon/`) is the game's own:
`files-src/icon.py` draws every pixel.

The `.sfx.ron` sounds in `crates/game/files/sfx/` are the game's own, each a
few numbers in a text file (`credit: Own` in `audio.ron`), not third-party.

## Bought art (files private)

| Pack | Seller | Store license | Bought | AI-assisted | Used for |
| ---- | ------ | ------------- | ------ | ----------- | -------- |
| *Raven Fantasy Icons - Full Collection*, the itch.io sale <https://itch.io/s/87674/raven-fantasy-icons-full-collection> (47 products: the icon packs and the two UI kits, *Raven Fantasy - PixelArt Menu, GUI, HUD - Classic* and *Raven Fantasy - PixelArt Menu, GUI, HUD and UI Kit - Starter Set*) | Clockwork Raven (Caio Carlos), <https://clockworkraven.itch.io/> | Clockwork Raven General Licence v1.2: commercial use in any number of products; attribution not required (credited as "Clockwork Raven - Additional Art Assets" in `crates/game/files/credits.ron`); modification allowed; the files may not be redistributed, sold or shared as assets; no NFTs; no training AI on them | 2026-12-19 | Not stated by the store | The picture skin (tickets 0502, 0511, 0532, 0310, 0332, 0334, 0395 and 0666): 623 icons, 16 × 16, cut into the private `files/skin/icons.png`, and the four frame kinds' nine-slices into `files/skin/frames.png`. Modified: 37 item icons are a tool or a sword with its handle cut away (the heads of hatchets, pickaxes and hammers, the blades of carving knives, saws and scythes, a shortsword's blade), `item.nails` is a spike drawn twice, and 332 (36 of those heads and blades among them) are one shape in a color of our own for each metal, stone, cloth, leather or clay; the rest are as bought |
| *Tiny Tales* battler packs from the *2025 Bundle Sale* (37 products): *Battler Pack Vol.1: Monstrous Uprising*, *Vol.2: Elemental Forces*, *Vol.3: Wild Beasts*, *Vol.4: Magitek Dynasty*, *Battler RPG Pack: Epic Monsters* and *Battler RPG Pack: Gods and Gallants* | Megatiles (artists: Lunatic Red, Inazuma, Aekashics), <https://megatiles.itch.io/> | Each pack's `License.txt`: free and commercial games; modification allowed; the files, or derivatives as they are, may not be redistributed or resold; no claim of ownership; attribution not required (credited in `crates/game/files/credits.ron`) | 2026-10-02 | Not stated by the store | 48 figures in the private `files/skin/portraits.png` (tickets 0530, 0531, 0332 and 0334). Ten creatures: the red deer, web weaver, fen adder, crag eagle, ember newt, glass spider, split stag, stonehusk, backward knight and sunder king; `files/skin/figures.ron` says which are shown. And 32 goblins, each a pose of Vol.1 in the colors of its camp, with ears, crowns and fire pots of our own; and three dragons of *Epic Monsters*, each grown and, made smaller, young. Modified: turned to face left, made narrower where the window needs it, colored and lit for the game |

The private repository also holds packs the game doesn't use yet (Cyangmou's
food icons, ByteWright's, Barely Games', unTied Games' and ELV Games' packs, the
rest of Megatiles' packs, and more free music): each gets its row and its credit in the PR
that first ships one of its files.
