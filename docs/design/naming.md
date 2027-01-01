# Names: the title, the renames, our words

Status: the title is decided (2026-12-21, tickets 0007 and 0113); the rest is
proposed by the agent, 2026-12-19; Nick to confirm

## Nick's words

> "no it will not be the final title we can brainstorm other titles before
> launch keep it as a variable to easily change"

(Nick's answer when asked whether to keep the working title "Wurmvor Idle" as
the in-game title, 2026-12-19.)

> "we can use Tarrowby Idle and u can swap it all over incl repo name & readme
> etc"

(Nick, 2026-12-21, having bought `tarrowby.com`. The rest of this file is an
agent proposal.)

## 1. The title is one variable

- The title lives in **one place**: the game's settings file (`shuyi.ron`,
  `app.name`, with the web page title kept equal to it by a test).
- Every piece of player text writes **`{game}`** instead of the name, and the
  game fills it in. No art, file name, save or text hard-codes it.
- The title is **"Tarrowby Idle"**, a made-up village name plus the genre; the
  logo and the title screen's art may say just "Tarrowby". The app id
  (`com.ibasho.tarrowby`) and the save folder (`tarrowby`) are named after it.
- The old working title, "Wurmvor Idle", **does not ship** (AGENTS.md rule 14).
- The app id and the save folder never change from here: a change orphans
  players' saves (D06).

### The first list for the title brainstorm

Kept as a record; none was chosen.

| Title | Why |
|---|---|
| **Hearthwright** | home, fire and making; fits the homestead |
| **Kindling & Ore** | the two first resources; plain and warm |
| **The Long Improve** | the improve loop as the game's heart |
| **Ironbark** | wood and metal, the two main chains |
| **Tallow & Iron** | rough, handmade, old-world |
| **Homestead Ledger** | the parchment-ledger look |
| **Wildhold** | a clearing held against the wilds |
| **Lumps & Logs** | playful, for a lighter tone |

## 2. What never ships

### Wurm Online's proper nouns

Generic English words Wurm also uses are fine (iron, wolf, troll, axe,
prayer, the skill names). Wurm's **coined names** and **distinctive sets**
are not.

| Category | Wurm's | Ours |
|---|---|---|
| Game and world | Wurm, Wurm Online, Wurm Unlimited, Wurmpedia | `{game}`; never named in the game |
| Characteristics (the set) | Body Strength, Body Stamina, Body Control, Mind Logic, Mind Speed, Soul Strength, Soul Depth | **Might, Endurance, Finesse, Reason, Quickness, Resolve, Attunement** |
| Their groups | Body, Mind, Soul | **Brawn, Craft, Spirit** (and our own sharing: Finesse is in Craft; ticket 0223) |
| Skill display names | Cartography, Meditating; Ship building, Coal-making, Alchemy, Natural substances, Animal husbandry, Milking, Animal taming, Religion, Jewelry smithing | **Mapmaking, Meditation; Boatbuilding, Ranching (all three), Devotion, Jewelry making** (the ones after the semicolon since ticket 0222; proposed, Nick to confirm). Alchemy is a plain word, kept by Nick (2026-12-23) for all that is boiled and steeped |
| The weapon, shield and fighting-style skills | a skill for each size of axe, sword, maul, spear, shield and bow; Normal, Aggressive, Defensive, Weaponless fighting; Shield bashing; Butchering knife | one skill for each group, **Swords, Axes, Hammers, Polearms, Knives, Shields, Archery** (Nick, 2026-12-22, ticket 0222), and **Bare hands** (ticket 0512; proposed). The styles are **Balanced, Aggressive, Defensive** (ticket 0776), and no skills (ticket 0716). Weapons and shields themselves, when they come: Hand axe, Broadaxe, Greataxe; Greatsword; Bludgeon, Maul, Sledge; Cudgel; Pike; Round shield, Tall shield, Iron buckler, Heater shield, Tower shield |
| The list of skills as a whole | its 129 skills, their tree and which characteristic each trains | **48 skills**, with the tree and the links changed for this game (ticket 0222; `skills.md` §5). Paving, exorcism and preaching became **Roadbuilding, Ghost Hunting, Storytelling** |
| Rarity moment | "Moment of inspiration" | a **lucky moment** (no marker, no name of its own; ticket 0232) |
| Sleep bonus | Sleep bonus | **Rested** |
| Affinities | Affinity | **Talent** |
| Nutrition and its four values | nutrition; calories, carbs, fats, proteins (CCFP) | **Nourishment; Carbs, Protein, Fat, Vitamins** (plain words, a set of our own; Nick, 2026-12-21) |
| Cooking hints | Lore | **Taste** |
| Achievements | Journal | **Ledger** |
| Settlement | Deed, settlement, village | **Homestead** |
| Rarity tiers (the set) | rare, supreme, fantastic | shown as **Rare, Masterwork, Fabled** since ticket 0511 (proposed; Nick to confirm, open question Q14); `supreme` and `fantastic` stay as ids in code and saves |
| Creature types | fierce, angry, raging, slow, greenish, lurking, sly, hardened, scared, diseased, champion... [verify] | **Young, Hardy, Wary, Frenzied, Sickly, Old, Alpha** |
| Deities | Fo, Magranon, Vynora, Libila, and the demigods and ascended | **Tavra, Sevrine, Oskeld, Vosk** (no one-to-one mapping: two light, one neutral, one dark) |
| Divine places and events | Valrei, Altar of Three, Bone Altar, Hunt of the Ancients | none |
| Kingdoms | Jenn-Kellon, Mol Rehan, Horde of the Summoned, Freedom Isles, and others | none (no kingdoms) |
| Servers | Independence, Deliverance, Exodus, Celebration, Pristine, Release, Xanadu, Chaos, Elevation, Defiance, Cadence, Harmony, Melody | areas named by landscape: **The treeline, Old Forest, Fen and Riverbank, Highland Crags, Deep Caves, the Sunderings** |
| Moon metals (the set) | Seryll, Glimmersteel, Adamantine | the **star metals**: **Skyiron, Dawnsilver, Hollowgold** (found in deep veins where stars fell; Mining 68 / 80 / 90) |
| Rifts and their creatures | rift, Rift Beast, Rift Ogre, Rift Caster, Rift Summoner, Rift Warmaster... [verify] | **the Sunderings**: sunder-hound, sunder-brute, sunder-caller, sunder-warlord; boss **the Sunder King** |
| Unique and coined creatures | Troll King, Goblin Leader, Forest Giant, Kyklops, the coloured dragons and drakes, Avatars, Hell hound, Lava fiend, Lava spider, Fog spider, Sea serpent | **the Mossback Chieftain**, **stone-eye** and **the Stone-eye Elder**, **ember spider**, **the Saltmaw**, **the Grey Matriarch**; dragons by what they breathe, never by a color: **Cinder, Hollow and Rime Dragon**, their young **whelps** (ticket 0334); no avatars or fiends |
| Spells (functions kept, names ours) | Wind of Ages, Circle of Cunning, Blessings of the Dark, Flaming Aura, Frostbrand, Life Transfer, Rotting Touch, Oakshell, Wild Growth / Humid Drizzle, Opulence | **Quickhand, Lessonmark, Hollow Bargain, Kindled Blade, Rimebite, Marrowdrink, Gnawing Blight, Barkhide, Green Tide, Larder's Grace** |
| Other spells | Bloodthirst, Nimbleness, Mind Stealer, Aura of Shared Pain, Web Armour, Venom, Courier, Dark Messenger, Lurker in the Woods/Deep/Dark, Mole Senses, Genesis, Light of Fo, Scorn of Libila, Holy Crop, Ritual of the Sun, Charm Animal, Rebirth, Fungus, Morning Fog, Strongwall, Tangleweave | none (our own list: `spirit.md` §5) |
| Rite spells | rites | **Rites** (generic word, our effect) |
| Meditation paths | Path of Love, Hate, Knowledge, Power, Insanity | **Stillwater, Embers, the Lantern, the Mountain, the Moth** |
| Path titles | Initiate, Eager, Explorer, Sheetfolder, Desertmind, Hierophant, Eidolon, Sovereign, Deva, Harbinger... | our own ladders (`spirit.md` §7) |
| Religion terms | Spirit Templar, "white light / black light" | none; "light" and "dark" only as plain words |
| Items | sorcery items, Valrei artifacts, strange bone, rift stone/crystal/wood, moon-metal items | none; **sunder-shards** as our late material |
| Training dummy | practice doll | **training post** |
| Coined plant | wemp (Wurm's rope fibre) | **hemp** |

### Melvor Idle's names and trade dress

Never: Melvor, Golbin, Golbin Raid, Township, Astrology, Agility (as a
skill), Slayer and Slayer Coins, Summoning tablets, Runecrafting, Herblore,
Mastery Pool, Mastery Token, Mastery Guilds, Skillcape, "Welcome Back!",
Ancient Relics, Throne of the Herald, Atlas of Discovery, Into the Abyss,
Abyssal levels, Corruption, Alt. Magic, Passive Pillars, Completion Log,
the Bronze-Iron-Steel-Mithril-Adamant-Rune-Dragon ladder, the
Normal-Oak-Willow-Teak-Maple-Mahogany-Yew-Magic-Redwood ladder, its pet
names, its icons, sounds, colours and card look. (`ui.md` §6 lists what we
do instead.)

Words Melvor and RuneScape also use but Wurm owns as plain English skills
stay: Woodcutting, Mining, Fishing, Firemaking, Cooking, Smithing,
Alchemy, Prayer, Archaeology, Farming. If the art direction wants more
distance, Archaeology could become **Delving**.

## 3. Our own words (glossary)

| Word | Meaning |
|---|---|
| **QL** | quality level, 0-100, on every item |
| **Lucky moment** | the job that brings something rare, about one in 6 hours of work |
| **Rested** | stored extra skill gain (+50%), earned while away past the cap |
| **Talent** | +10% gain to one skill: timed from meals, or permanent |
| **Nourishment** | how well fed you are; a small gain bonus to every skill |
| **Carbs, Protein, Fat, Vitamins** | the four food values |
| **Familiarity** | per-action skill from repetition, 0-100, never spent |
| **Work orders** | the action queue |
| **Homestead** | your base: projects, stations, storage, the notice board |
| **Project** | a multi-part build (forge, oven, bed, ship) |
| **Station** | a finished project that unlocks or improves actions |
| **Larder** | the food rules that eat for you |
| **Taste** | the free hint when experimenting in the Kitchen |
| **Trader** | the shop that buys and sells |
| **Travelling merchant** | a daily cart of special offers |
| **Notice board / contracts** | deliveries at a minimum QL for coins |
| **Retreat line** | the wound level at which you step back from a fight |
| **Great Beasts** | the bosses |
| **Goblin camps** | small camp, camp, stronghold; their goblins are named by place and role: thicket, poacher, mud, hill, cave, pale ("hill goblin chief") |
| **The Sunderings** | the late-game area of torn ground |
| **Star metals** | Skyiron, Dawnsilver, Hollowgold |
| **Ledger** | the completion tracker |
| **Almanac** | the in-game encyclopedia generated from the data |
| **While you were away** | the away summary card |

## 4. How the rule is kept

- A **deny list** of every Wurm and Melvor name above sits with the game's
  tests (`crates/game/tests/deny.ron`), never with its files: a test fails
  if any id or text holds one, or if any shipped file names either game,
  even in a comment (ticket 0223).
- Anything taken from Wurmpedia or player spreadsheets (recipe tables, item
  lists) goes **only to the private repository**, renamed. Structure may
  follow a sheet; every name, number and combination is our own.
- Generic Wurm items (whetstone, pelt, lump, shaft, plank) and generic
  animals keep their names.

## Where this came from

the agent's research notes on the source MMO (§16, the rename list) and on Melvor Idle's UX (§5) (the lists of
what not to copy), [`roster.md`](roster.md) §2 (the characteristic
labels). Every proposed name here is new and Nick may replace any of them.

## 4a. Places

Nick, 2026-12-23 (ticket 0382): a list of places must not repeat a word or a
pattern ("Old garden", "Old lane", "Old orchard"). Say what the place is, in
one or two plain words: Cottage garden, Country lane, Hop yard. No two places
of a skill, and no two fighting areas, start with the same word; a test holds
it (`it/names.rs`).

## 5. Item descriptions

> "for some of the item descriptions they are obviously AI written"

(Nick, 2026-12-21, after playing the first build. The rules are the agent's.)

- Say what the thing is for, first. A player reads it to decide whether to
  keep or sell it.
- Short, plain words, one or two sentences, about 60 characters at most.
- No jokes and no asides, above all not a short one tacked on as a second
  sentence. Nick, 2026-12-21, on "From a moss bear. Yours are shorter.":
  "this is a Claude-ism and I hate it".
- Not: objects with feelings ("waiting for a shaft"), "the stuff of", a wise
  closing line, two halves that balance, three things in a row for rhythm.
- The same goes for every other word in the game: the guide, the menus, the
  reports. A goal is what to do ("Mine iron ore"), its line where to do it.
  Nick, 2026-12-22, on "Into the hill": "this reads weird should just be mine
  iron ore or smth".
- **No sentence says what the heading over it says** (Nick, 2026-12-24, on "Any one of
  these opens it" under "Opens at Digging 5 or Mining 7"). "Mushrooms, fried." under
  "Fried mushrooms" is left out; a line with nothing to add is empty. A test
  (`crates/game/tests/links.rs`) reads every name with its description, and every
  heading of a question with its question.
- **American English** in all a player reads, but for proper nouns (Nick,
  2026-12-23): armor, color, gray, cookies, beets. Ids keep their spelling. A test
  (`crates/game/tests/it/names.rs`) keeps it.
- Use the word other idle games use where there is one ("Max offline
  progress", "Notifications", "Critical hit").
- A skill's cards count in its own word where there is a plain one: "Mined /
  hr", "Chopped / hr"; "Items / hr" for the rest. A new skill adds its word
  (`made.<skill>`).
- One word for one thing: **repair** (never restore, bring back or keep up), a
  **creature** (never a foe), the free tools by what they are of (**Stone**
  hatchet, **Wooden** loom; never basic or crude; Flint chisel, Rough quern and
  Rough buckler where a made one has the plain name; Nick, 2026-12-25), a
  **try** of an action. Item names are in lower case inside a line, and as they
  are after a colon or at its start.
- Why something can't be done is a short sentence with a capital: it stands
  alone in a notice and on a page. Why work stopped follows "Stopped: ", in
  lower case.
- One set, one pattern: four tool heads may say the same thing four times.
- Every fact is true in the game today: a use it doesn't have isn't promised.
- **No thing does what a person does** (Nick, 2026-12-25). A creature has a Skill / hr, a tool is 5% faster, a plot has no seed. Not:
  teaches, waits for you, waits for a better hand, hungry, its work is faster. A number other pages show is
  shown the same way here. A test (`crates/game/tests/it/names.rs`) reads every text for these.
- An animal has a **color**, never a coat (ticket 0672).
- Other games are read for how short and plain they are; no line is taken or
  reworded from one.

### The form for each place

A bad line points at something (it, one, this, these, how, by). A good line names it.
Read the line alone, with no picture and no heading: a new player can say what
happens, and to what (ticket 0776).

| Place | Form | Good | Not |
| ----- | ---- | ---- | --- |
| Heading, tab, column, label | A noun, or an adjective and a noun; 1 to 3 words | Metal Bonus, Sale Method | How..., What..., By..., a sentence |
| Button | A verb, and its object unless that is right beside it | Sell All, Bring to fights | Keep, Take along |
| Setting with a number | Verb, preposition, number, unit | Rest at 70 wounds | Rest at 70 |
| Hint | The verb first, then the named thing: Click to, verb, object | Click to use a rare lump | Click one to use it |
| Goal | Verb and object | Mine iron ore | Into the hill |
| Effect | A number and a comparative, or the exact stat | 5% faster, +5 accuracy | hits hard, works better |
| State | An -ing word, or a thing and a number | Resting, 80 in bank | is waiting for you |
| Why not | No, thing, left; or Needs, thing, number | No honey left, Needs Carpentry 15 | can't be done yet |
| What comes next | Say it outright | Then back to: Nettles | (left unsaid) |

- The present tense: no "will", "would" or "has been". Active, not passive: "Uses
  the best log", not "the highest quality is used".
- The player acts, and is left unsaid: Sell, Rest, Mine.
- It, one, this, these and that stand only where their noun is in the same line.
- Verb, object, then the condition: "Sell daggers below quality 30."
- One sentence, one fact. Where a number says it, show the number.
- Two choices side by side differ in the word that matters: This Recipe, All Recipes.
- The word a player of idle games knows: not old, British, poetic or a pun.
- What lasts is **permanent**: "Permanent +5% Mining skill gain", never "for good".

### One word for one thing

A test (`crates/game/tests/it/names.rs`) looks for the dropped words a machine can
tell.

| Say | For | Never |
| --- | --- | ----- |
| accuracy; hit chance | the stat; the percent | attack, aim |
| attack (Attack time, Attack speed) | one go at a creature | swing |
| hit | what lands | blow |
| killed | a creature (a great beast is beaten) | defeated |
| creature | what you fight | foe |
| great beast, or beast alone for one | the bosses | beast for a tamed animal |
| Drops | what a fight or work leaves | loot |
| chop | trees | fell, cut down |
| Trader | the shop | the lantern cart |
| Station | what you build and work at | building |
| casket; chest | what digging finds; what a goblin camp leaves | one for the other |
| Balanced, Aggressive, Defensive | the ways to fight | Footwork, Onslaught, Guard |
| Amount, Goods quality, Growth | an animal's numbers (a tamed creature has Strength alone) | Yield, Fineness, Vigor |
| automatically | what needs no click | by itself |
| load; Auto-load | a station; its switch | fill, put in; load again, fill again |
| skill gain | how fast a skill grows | skill rises faster, skill gained |
| chance of double items | | find double |
| fail | work (a miss is only in a fight) | miss |
| try | one go at work | job |
| common | the lowest rarity | ordinary |
| map piece | | part of a map |
| find | a vein | discover |
| unfired brick | | raw brick |
| notification | | notice |
| click | | press |
| smelt | ore | melt |
| offline progress | | offline time |
| sells for | | fetches |
| set free | a tamed creature | let go |

### Six checks for a new line

1. Alone, does it name its thing?
2. Is it the right form for its place?
3. Has each number its unit?
4. Does the heading or the page already say it?
5. Does the game already have a word for it?
6. Could it be shorter?
