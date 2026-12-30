# Open questions for Nick

Status: Proposed by the agent, 2026-12-19; Nick to confirm

Each question gives 2-4 options taken from real games, and the agent's
default (the option the work uses until Nick answers). Answer with a letter,
a mix ("A but with C's ..."), or your own idea. Per the `ask-nick` skill,
these go to Nick **at most three at a time**, in the order below; each
answer is recorded in the matching design file with Nick's words.

Questions D01-D08 are filed as tickets 0002-0009 (work proceeds on their
defaults); the rest are new and get `00xx` tickets as their systems come up.

---

## Ask first

### Q1 (D07, ticket 0008). Which art family do we buy for icons and windows?

**Decided** (Nick, 2026-12-21): A. He bought it, and it is in the game (ticket
0502). The options are kept as they were asked.

**A. Raven Fantasy Icons, Full Collection: like Melvor's own icon set, one
artist, one palette.**
How it works: 47 packs, 8,000+ icons (ores, ingots, logs, planks, leather,
cloth, fish, crops, herbs, food, tools, weapons, armour, monster parts, skill
icons) plus two UI kits, for $35.50 instead of $170.
How it would feel here: every Wurm material in one look, matching the 18
Raven Fantasy tilesets you already own for area pictures.

**B. ByteWright Pixel Loot Megapack + Parchment UI (owned): like a polished
indie RPG's inventory.**
How it works: 858 animated 16×16 icons and a parchment window kit with 4
colourways.
How it would feel here: lovely and free, but far fewer materials; logs,
planks and ores would run out fast and need mixing with other packs.

**C. ELV item icon packs (owned): like Stardew Valley's cute look.**
How it works: thousands of 16×16 icons, rounder and brighter.
How it would feel here: friendly, but softer than Wurm's rough,
handmade world.

**D. No bought art yet: the glyph look only, like a classic roguelike.**
How it would feel here: cheap and clear, but less inviting.

**My recommendation:** A, because it covers nearly every skill's materials in
one palette, and it matches tilesets you own.

**Or describe your own.**

### Q2. How does a skill go up?

**A. Wurm's decimals: like Wurm Online.**
How it works in Wurm: a skill is 0-100 with decimals (43.271654); every
attempt adds a little, most at a 50% success chance, less as it nears 100.
How it would feel here: always-moving numbers, a "sweet spot" puzzle when
choosing what to train, and a look nothing like Melvor.

**B. Levels and XP: like Melvor Idle and RuneScape.**
How it works in Melvor: actions give XP; 1-99 levels on a doubling curve.
How it would feel here: instantly familiar, but it erases the Wurm feel and
looks like Melvor.

**C. Whole levels 1-100 with a % bar: like Final Fantasy XIV's crafters.**
How it works: whole levels, XP shown as a percentage of the next.
How it would feel here: simpler to read than decimals, but the 50% sweet
spot gets harder to show.

**My recommendation:** A. It is the most Wurm thing about Wurm, and it sets
the game apart from Melvor at first glance (`skills.md`).

**Or describe your own.**

### Q3. How long should one skill take to max?

**A. Fast: like Melvor Idle.** A skill to 99 in about 150 hours of play; the
game's whole skill list in months.
How it would feel here: quick wins, but 63 skills run out of headroom fast.

**B. Medium (two to three months for one skill to 99).**
How it works: to 30 in a day, 50 in three days, 70 in a week, 90 in a month,
99 in about 800 hours of the best training (about 7 weeks of twice-a-day
check-ins), 100 a trophy.
How it would feel here: early skills fly; late ones are long goals helped by
Rested, Talents and parents.

**C. Wurm-slow: like Wurm Online, where 90+ takes a year or more.**
How it would feel here: true to the source, but very slow for an idle game.

**My recommendation:** B (the table in `skills.md` §2). The bots tune the
curve to whichever targets you pick.

**Or describe your own.**

---

## Ask soon

### Q4 (D01, ticket 0002). What happens to time away?

Partly decided 2026-12-22 (0224): Rested gives +50% for up to 8 hours. Open:
the 12 hour cap, how fast Rested is earned, and whether it needs a bed.

**A. 12 hours simulated, the rest becomes Rested: like World of Warcraft's
rested XP plus AFK Arena's 12-hour cap.**
How it works here: up to 12 hours away plays out exactly; beyond that, with
a bed, up to 1 minute of Rested (+50% skill gain) per 6 minutes away, 8 hours
at most.
How it would feel: you never lose a night, and long breaks still pay.

**B. 24 hours simulated: like Melvor Idle.**
How it would feel: a full day covered; no Rested needed, less reason to
build a bed.

**C. No cap: like Cookie Clicker's offline production.**
How it would feel: generous, but checking in barely matters and the catch-up
gets slow after long breaks.

**D. Nothing while away except Rested: like Wurm Online's sleep bonus.**
How it would feel: true to Wurm, wrong for an idle game.

**My recommendation:** A (`actions-and-time.md` §7).

**Or describe your own.**

### Q5 (D03, ticket 0004). Can a priest improve items?

**A. No, as in Wurm Online.** At faith 30 you choose: ordain (enchants) or
stay a layperson (improving). Renouncing drops faith to 20 and waits 7 days.
How it would feel: a real fork you plan around.

**B. A helper casts for you: like a hired follower in Skyrim.** Stay a
layperson; later buy an Acolyte who casts your enchants at lower power.
How it would feel: no fork, a softer version of both.

**C. A vow you switch: like changing covenants in World of Warcraft:
Shadowlands, with a cooldown.** Take or drop the vow; 3-day cooldown.
How it would feel: you can do both, in seasons.

**D. No restriction: like Melvor, where Prayer has no trade-off.**
How it would feel: simplest; the Wurm flavour is gone.

**My recommendation:** A, with B as the first thing to try if playtests find
it too harsh (`spirit.md` §3).

**Or describe your own.**

### Q6 (D04, ticket 0005). What does dying in combat cost?

**A. Gear damage only: like Diablo III's durability loss.** Every worn item
takes 10 damage; nothing is lost.
How it would feel: a nudge toward repair and armour, never a disaster while
away.
*(Since ticket 0231 there is no damage: dying wears gear as an hour of use
does.)*

**B. Lose one random equipped item: like Melvor Idle (Standard mode).**
How it would feel: scary, and painful when it happens offline.

**C. Permadeath as an optional mode: like Melvor's Hardcore.**
How it would feel: a challenge mode for some players, on top of A.

**D. No cost.**

**My recommendation:** A now, C as an optional mode later (`combat.md` §8).

**Or describe your own.**

### Q7. How should cooking recipes be found?

**Answered 2026-12-22: A.** Source: Nick, in chat. Asked "Should I build the
separate pantry and recipe finding the way I've described?", described as "I'd
start players with about 10 dishes and let them find the rest by trying
ingredients, with free hints": "Ok sure". Recorded in `food-and-cooking.md` §5.

**A. Basics known, the rest discovered with hints: like Wurm Online's
cookbook with its "lore" hints.** About 10 known; the rest found by tasting
combinations in the Kitchen, with clues.
How it would feel: a discovery game inside Cooking, without guessing blind.

**B. All discovered: like Doodle God or early Minecraft.**
How it would feel: rewarding, but people will look recipes up.

**C. All listed: like Melvor Idle and Stardew Valley's recipe list.**
How it would feel: easy; loses the personal Talent hunt.

**My recommendation:** A (`food-and-cooking.md` §5).

**Or describe your own.**

### Q8. How much does food matter outside combat?

**A. Hunger, Nourishment and the larder, never blocking: like Valheim's food
buffs, eaten for you.** Meals give a small bonus to every skill, four food
values with their own perks, and Talents.
How it would feel: Cooking feeds every skill; forgetting food costs a
little, never stops you.

**B. Only in combat: like Melvor Idle.**
How it would feel: simple, and Cooking matters much less.

**C. Full survival: like Wurm Online or Don't Starve.** Hunger and thirst,
starving hurts.
How it would feel: true to Wurm, too much upkeep for an idle game.

**My recommendation:** A (`food-and-cooking.md` §1-4).

**Or describe your own.**

**Decided, 2026-12-21:** none of them. Food only gives a bonus: no hunger, no
thirst, no stamina (`food-and-cooking.md`, `actions-and-time.md` §5).

### Q9. How does health work in a fight?

**A. Wounds, first aid and a retreat line: Wurm-shaped.** Damage comes as
wounds by kind (slash, crush, bite...), healing covers heal, you step back
at 70% wounds and return.
How it would feel: safe idle fighting; Alchemy matters.

**B. Hit points and eating to heal: like Melvor Idle and RuneScape.**
How it would feel: familiar; food becomes mostly combat fuel.

**C. Hit points, but armour by damage kind: a mix.**

**My recommendation:** A (`combat.md` §7).

**Or describe your own.**

### Q10 (D05, ticket 0006). One character or several?

**A. One character per save: like Melvor Idle.**

**B. A household of up to 3 later: like Legends of IdleOn, where each
character idles a different skill.** It would make "one priest, one
improver" natural, as Wurm players do with alts.

**C. One character, several save slots.**

**My recommendation:** A for now; B as a possible later feature (it affects
the save format, so decide before the save is frozen).

**Or describe your own.**

### Q11. How many things can run at once?

**A. One main action, plus passive tracks and work orders: like Melvor Idle
plus Wurm's action queue.**

**B. Two main actions at once: like Melvor's later upgrades for some skills.**

**C. Hired hands: like the workers in Kingdom Two Crowns.** Pay coins for a
helper who runs a second skill at half speed.

**My recommendation:** A (`actions-and-time.md` §4).

**Or describe your own.**

---

## Can wait

### Q12. How does the bank grow?

**A. Slots: start with 32, buy more, build storage: like Melvor Idle plus
Wurm's buildings.**
**B. Unlimited: like Old School RuneScape's huge bank.**
**C. Weight: like Wurm's containers or Skyrim's carry weight.**

**My recommendation:** A (`economy.md` §3).

### Q13. Meditation path levels: fixed, chosen, or tested?

**A. Fixed perks; the path's questions are flavour.**
**B. Choose 1 of 2 perks each level: like Path of Exile's Ascendancy or
World of Warcraft's talents.**
**C. Wurm Online's questions: a wrong answer restarts the wait.**

**My recommendation:** A (`spirit.md` §7); B if you want more build choices.

### Q14. What are the rarity tiers called?

**A. Rare, Masterwork, Fabled (ours).**
**B. Rare, Supreme, Fantastic (Wurm's set).**
**C. Rare, Epic, Legendary: like World of Warcraft and Diablo.**

**My recommendation:** A (`naming.md` §2). The game shows A since ticket 0511,
so no build prints another game's set; saying otherwise changes a few lines of
text.

### Q15. Do ripe crops rot and does raw food spoil?

**A. No: like Melvor's farming, where a crop waits.**
**B. Yes: like Wurm Online's decay.**
**C. Only corpses, on a short timer.**

**My recommendation:** A (pillar 3: nothing is lost for being away).

### Q16. How many decimals on screen?

**A. Sidebar whole + 2 decimals; skill page and gain pop-ups all 6.**
**B. 6 everywhere: like Wurm's skill window.**
**C. Whole number and a % bar: like Melvor.**

**My recommendation:** A (`ui.md` §1).

### Q17 (D08, ticket 0009). A gentler start for low skills?

**A. Off: the normal curve.**
**B. On below 20: Wurm's "epic curve" (`2x − x²/100`) doubles low effective
skill.**
**C. A difficulty option at new game.**

**My recommendation:** A, with C if playtests find the first hour slow.

### Q18 (D02, ticket 0003). Screen size and sharpness

**A. 960×540, scaled by whole numbers (crisp 2× at 1080p, 4× at 4K): like
Celeste and most pixel games.**
**B. 1280×720, scaled to fit any window (softer at odd sizes).**

**My recommendation:** A, with B only if the 6×12 text cells prove too
small.

### Q19 (D06, ticket 0007). Title direction for the brainstorm

**A. Warm homestead (Hearthwright, Wildhold).**
**B. Plain materials (Kindling & Ore, Ironbark, Tallow & Iron).**
**C. Playful (Lumps & Logs).**

**Decided, 2026-12-21:** the title is "Tarrowby Idle" (`naming.md` §1).

### Q20. What are the arms and the ways of fighting called?

**A. A set of our own: Hand axe, Broadaxe, Greataxe; Bludgeon, Maul, Sledge;
Footwork, Onslaught, Guard.**
**B. Sizes: Small, Large and Huge axe; Small, Medium and Large maul (Wurm's
set).**
**C. By their steel or their maker, like Diablo's named arms.**

**Mostly answered, 2026-12-22** (ticket 0222): Nick merged the sizes, so there
is one skill for each group of weapons and one for shields. A's names stay for
the weapons themselves (`naming.md` §2), and Footwork, Onslaught and Guard are
still proposed. They name three ways to fight, no longer skills (ticket 0716).

### Q21. Where do the characteristics start?

**A. At 10, a number of our own.**
**B. At 19.5, Wurm's.**
**C. At 1, as every skill does.**

**My recommendation:** A. The game does it since ticket 0512, with the curves
moved by as much, so nothing is faster or slower than it was.

### Q22. Does a fire need fuel, or is it only better with it?

**A. Only better: work goes on without a fire, and a lit one makes it faster.**
**B. Needed: no smelting or cooking without a lit fire.**

**My recommendation:** A. The game does it since ticket 0336
([`stations.md`](stations.md) §3).

### Q23. Can a pot crack in the kiln?

**A. No. A bad firing comes out at half its quality.**
**B. Yes, some are lost.**

**My recommendation:** A. The game does it since ticket 0337.

### Q24. Do the kiln and the charcoal piles load themselves again?

**A. Yes, while there is something to load, with a switch to turn it off.**
**B. No, each load is put in by hand.**

**My recommendation:** A. The game does it since ticket 0336.

### Q25. When a station is finished, does the character go back to the work before?

**A. Yes.**
**B. No, it stops.**

**My recommendation:** A. The game does it since ticket 0335.

### Q26. When does the Homestead page show?

**A. Once there is something to build or to load.**
**B. From the start.**

**Answered** (Nick, 2026-12-24): nothing is hidden, a padlock instead. The page
is in the menu from the start and opens at A (ticket 0424).

### Q27. Do hours still count once a skill's pet has come?

**A. No: the page says which skills still have one to bring.** About 12 pets a
year at 12 hours a day for who moves on, 4 or 5 for who keeps to five skills.
**B. Yes: they count half for the other skills' pets.**
**C. A second, rarer animal for each skill after the first.**

**My recommendation:** A (`pets.md` §2).

### Q28. When does the Collection page appear?

**A. After the first hour of work, all shadows.**
**B. With the first pet.**
**C. From the start.**

**Answered** (Nick, 2026-12-24): in the menu from the start with a padlock, which
goes after the first hour of work (ticket 0424).

### Q29. The pets' animals and names

**A. As listed: an otter for Fishing, an owl for Woodcutting, a cat for
Smithing and so on, each with a name.**
**B. The same animals with no names until the player gives one.**

**My recommendation:** A.

### Q30. What does the pet do while nothing runs?

**A. It sleeps.**
**B. It stays awake, and only the lamp goes out.**

**My recommendation:** A.

**For every question: or describe your own.**
