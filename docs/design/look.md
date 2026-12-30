# The look: the workshop by lamplight

Status: Proposed by the agent, 2026-12-21; Nick to confirm

## Nick's words

> "I want it to look beautiful"

(2026-12-21, on the demo. Everything below is the agent's proposal.)

## The idea

The game is a craftsman's workshop at dusk, and **the lamp by the page's
name is lit while you work**. Start something and it warms the head of the
page, never the cards under it (Nick, 2026-12-21); stop, and it goes out. Every surface is a material that means
one thing, and light means one thing: *this one*. It runs, it is picked, or
(breathing) it is what the guide says to click next.

Three directions were drawn as real frames of the game, then judged side by
side:

| Direction | Verdict |
| --------- | ------- |
| **The workshop by lamplight** (leather, oak, copper, painted dusk scenes) | **Chosen (Nick, 2026-12-21).** The richest to look at, the warmest, and the only one whose every part (jobs, slots, reports) had a material of its own |
| Dusk on the claim (dark map sheets over a full-screen homestead) | Lovely land, small cards. **Kept from it:** a painted place for *every* page with the homestead as the default, "only one thing on screen burns", light that spills from the running card |
| The field book (pale paper, serif type, no frames) | The easiest to read, the least like a game. **Kept from it:** a real type scale, facts as *label at the left, value at the right*, a page's name as the biggest thing on it, two decimals but in the page's head, words instead of abbreviations |

It replaces `ui.md`'s §2 palette and frames (soot, bark and parchment
panels with iron frames). What `ui.md` says about *what* a page shows
stands.

## Rules

1. **Light means running or picked.** Flame yellow, glow and the molten bar
   are used for nothing else.
2. **Verdigris means gained**: skill, familiarity, a rising gain.
3. **Vellum is for reading**: a report, the picked item. Leather is for
   doing.
4. Words stand out 4.5 to 1 or more from what they are on. A test holds the
   palette to it (`skin::tests`).
5. Colour is never the only cue: quality has its number, rarity its word,
   a locked card its reason.
6. An art pixel is two console pixels, everywhere but in icons, which are
   drawn at whole zooms.

## Palette

`crates/game/files/palette.ron` holds the values, `skin::Ink` the roles.

| Group | Roles |
| ----- | ----- |
| Words on dark | cream `#f2e2c0` names and values · tan `#ceb08a` second values · faded `#b09474` labels · copper `#f0a868` headings · flame `#ffd07a` running, coins · verdigris `#8cc8ac` gains · rust `#f08a66` blocked |
| Materials | oak `#22160e` · hide `#1a110b` · leather `#331d13` · tag `#5a3622` · vellum `#dfc89e` |
| Words on vellum | ink `#2e1c10` · quiet `#5a3c22` · price `#6a3210` · wrong `#7a2410` |
| Work | `#fff0c0` tip, `#ffdf9a` `#f2a44a` `#d4742c` `#8e411c` |
| Kept | `#b6e0c8` `#6fae92` `#4b8a70` `#2c5a48` |
| Wounds | `#ffb08a` `#d8583a` `#a03420` `#5c1c12` |
| Quality | pewter `#b8b0a4` · verdigris `#8cc8a0` from 20 · blued steel `#92bce8` from 40 · amethyst `#c8a2e6` from 60 · copper `#f09a54` from 80 · gold `#f6d468` from 95 |

**Quality** is a struck hallmark, a small diamond, beside its number.
**Rarity** is the rim of the item's tray: plain, silver, brass, ember. The
two are read together and never share a signal.

## Letters

Two families under the SIL Open Font License, baked to hard-edged pixels.

| Face | Size | For |
| ---- | ---- | --- |
| Title | 88 | the game's name, on its title |
| Display | 44 | a page's name |
| Head | 30 | a modal's or a picked item's name, a whole level |
| Name | 22 | a card's name, what runs, a gain |
| Action | 18 | buttons, tabs |
| Body | 17 | every number and sentence |
| Note | 15 | labels, groups, hints |
| Small | 13 | the names on the bank's trays |

Terminus, the console's font, stays only for long tables. Words on dark
have a shade a pixel under them; words on a scene, an outline.

The display face's figures are ours: lining, all one width, drawn from the
body face's (`files-src/numerals.py`). Its own were old-style, and its 1 a small
capital I, which read as a letter beside a skill's name.

To bake one again: `cargo shuyi text-font files-src/display.ttf <folder>
--px 44`, then name its files `display_44*` in
`crates/game/files/fonts/`.

## Space

4, 8, 16, 24. A page's margin 16, between cards 12, inside a patch 22 (past
the stitches). A button is 32 tall, a line of facts 24, a bar of work 18, a
meter 12. Click targets are 28 or more tall, but the sidebar's rows: 24, so
many skills show at once (Nick, 2026-12-21).

## The kit

`crates/game/src/skin/mod.rs` lists every primitive in a line each; a page
is painted with those and adds none of its own. `bash scripts/gallery.sh
<folder> kit` draws them all on one picture.

## The shell

- **Sidebar**: a strap of dark hide, stitched down its edge. The page shown
  is on a leather tag; a stud glows where something runs.
- **Strap** across the top: what runs with its molten bar and time left;
  meters, coins, bank, Menu. The same on every page.
- **Head**: the lamp, the page's name and its painted place. Where something
  is done it is tall and has the page's skill; over tables and slots it is a
  low room, half as tall, with the name alone.
- **Page**: cards lie on the bench; everything else is on one sheet of
  leather.
- **Modals**: a question is a leather patch, a report a sheet of vellum.
- **Toasts**: tags with a picture and a copper edge, two at most and the rest
  waiting, over the painted place at the top right, where no page has anything
  to read. None shows over the away report, which has the same news.
- **Stop**: beside what runs, on every page.
- **Coins**: each count beside its own coin and in its tint, never a letter.
  They differ in shape and mark as well as colour: copper small and red-brown,
  with a square hole; silver larger, with a bar; gold largest, with a cross.
  The pointer on the purse or on a price names them ("27 silver, 30 copper")
  and says how many make the next (ticket 0384).
- **Links** (ticket 0383): words that are a click have no box and no line. They
  are in the ink of the words round them with a small arrow after them, the
  whole row is the click, and it lights a little under the pointer. What is
  missing has a red tab with a bar and a dot on its tray and says so in words
  (*Missing*, *Only 2*), never only a colour.
- **Next level** (ticket 0381): over the bar of the page's skill while the work
  under way teaches it: "Level 38 in 2h 10m".
- **Meters** are good when full, and turn from verdigris to ember to rust as
  they run down. One that nothing in the content can fill is not shown.

- **Title**: the workshop by its lake at dusk, whole and moving: clouds
  drift, smoke climbs, the fire and the lamp flicker, fireflies come and go.
  The name is copper struck over the sky; the menu's rows are boards on a
  lamplit post in the grass.
- **Guide**: a small slip of vellum pinned to the sidebar, over the
  characteristics, so it never lies on a page. It points at a sidebar row with
  an ember arrow inside the row, at anything else with a line round it. While
  its recipe is locked it asks for what raises the skill. A goal met glints.
- **Away report**: the lamp first, lit if the work still goes on and out if
  it stopped; then what is on the bench and what is in your hands, a tray to
  each.

Painted places so far: woods, mine, carpenter's bench, forge, wilds (combat),
the trader's cart; the storeroom (bank and pantry), the parlour (character), the tool
wall, the rack of arms, the writing desk (log), the lamp bench (settings);
and the homestead for every page still to come. The Homestead page has its yard instead.

## The skill pages

- **A card** is a place in a copper window with what it gives in a tray at
  its corner. Under it the chance, the quality and the time stand large, side
  by side; then, quieter, what an hour brings; the familiarity, or the molten
  bar; and at its foot the button that starts or stops it.
  Up to four cards stand tall in one row; more go in two rows of low ones.
- **The running card** is the one that burns: an ember rim, bright corners,
  light behind. The others keep their stitches alone, and their Start is
  copper gone dim until it stops. It is worked: its tool swings in the picture, a blow
  throws chips and shakes the place, embers rise off the bar's hot end.
- **A locked card** is quiet: its place by night, a small iron lock in its
  corner, what it would give in full colour and in a sentence, then what it
  needs just over a verdigris bar for how far the skill is toward it. No
  figures it can't use.
- **The workbench**: the recipes in a list on the leather, the picked one
  on a sheet of vellum, its pattern, and a patch of leather under it to do
  it on. Under a short list, what the thing made goes into, a click away. A
  long one has low rows of one line, its filters on straps over it, the one
  that is on lit, and a menu of them on leather. The
  pattern says what sets the quality, and marks it on a rule
  from nothing to a hundred in the bands' colours.
- **The roads**: the land at dusk in a copper window, seen from above: the
  house with its windows lit, the forest, the rock face with the mine, the
  meadow, the lake, the pits, the trader's stall. A worn track shows where a
  road will go. The stretches lie on it in their own surface: pale sand with
  two ruts, speckled gravel, set stones. Light falls where one is being laid,
  and the work goes on in a small window at the corner. A place that waits for
  a level is gray, under a lock. On the sheet each stretch is a stud: the one
  to lay next has a lit rim and fills from its foot as its yards are laid.
- **The yard** (0625): the head of the Homestead page, the whole width and 224
  pixels tall: the valley at dusk, the lake at the left with the boats on it, the
  house with its front open and its lamp lit, the stations before it on worn earth,
  the shed, the store, the fields and the pens behind. Everything stands on its
  own foot with a shadow under it, lit from the left where the sun went down, with a
  dark line round it so it reads on the grass; what is nearer is painted later.
  A better grade is another material, and larger: clay, field stone, brick, pale
  firebrick with copper. Fires are the only things that throw light.
- **Discover**: trays on the leather, the six slots and the dish on vellum. The
  dish's tray is dark with nothing in, and burns once the ingredients make
  something new. Lit round a tray means "click this next".

## The fight, the log, the sheets

- **A fighter** stands whole, in a copper window, before the wood: the
  character in a hooded cloak with a lamp and what is in hand (a sword, an axe
  or a knife, a shield), each creature as itself. Ten creatures have two figures, a bought one and our own
  (0530); one line each in the private `skin/figures.ron` says which is shown. Both
  face the character, stand in our places and take the same dusk light on their
  right side. The goblins of the camps
  (0332) have a bought figure alone: a role is a pose, a people a skin, a cloth and a metal, and their camp
  is a place of its own, with stakes, a tent and a watchtower. A grown dragon (0334) is larger than the
  window, which shows its head, neck and forelegs; a young one stands in it whole. A blow leans in; what it hits goes white for a tenth of a second
  under a bright cut, is knocked back, and its wounds rise. The same figure,
  at home by the shelves, is the character's portrait.
- **The log** has a line to each thing that happened: its picture, its words
  in its kind's colour, a gain's hallmark in a column of its own, how long
  ago; tabs by kind; and what the visit came to on vellum beside it.
- **Sheets and the tree** show the skills something in the game raises, two
  to a row, each with where it rises; beside them a sheet of vellum on the one
  picked, with what is held for it large and a button to each page it rises
  on; and under them the next few that haven't begun, dim, under a lock.
- **The list of foes** has their faces, cut from the same figures that fight,
  with what each leaves. Until the first fight a sheet says how one goes, where
  its spoils and blows will be.
- **A slot of the bank** says each thing once: the count on a dark plate at the
  top right, the quality's number in tan beside its mark, the rarity on the rim;
  a green corner turned down is new, never on more than half of them.
- **A sale** is never the lit button. A rare thing, or the only tool of its
  kind, is asked about first, and the answer lit is the one that keeps it.

## States

| State | How it looks |
| ----- | ------------ |
| Over | a wash of light; a card or a slot gets a line of flame too |
| Held | a button's bevel turns over and its words go down two pixels |
| Chosen | a lit tag, or a lit tray |
| Running | bright corners, lit stitches; no light behind |
| Locked | grey stitches, dim words, the reason in rust; a card's place by night |

## Motion

From the clock alone, so any moment can be drawn and tested: the lamp
flickers about five times a second between nine tenths and full; a gain
rises 32 pixels, fast then slow; a toast slides in over 12 ticks; a
fantastic item's rim breathes; a hatchet or a pickaxe falls every 54 ticks,
raised slowly and brought down in six.

**Each work moves like itself** (0516, 0658). What runs shows its work as a
small scene of 1 to 2 seconds: in a card's picture, or in a recipe's tray in
place of what it makes. `Motion::of` (`view/work.rs`) picks it from the action's
tab, tool and station, and `Motion::own` for a job done otherwise than the rest
of its kind; `skin/glyph/work` moves it. Work that fits none swings.

What a scene keeps to:

- **The right tool, on its work.** A tool's working end meets what it works on,
  within three pixels: the hatchet's edge in the side of the trunk, the brush on
  the back, the spout over the cup. A card's picture says where that is (its
  mark, in `skin/cards.ron`), and the scene stands there at every size.
- **The right size.** A hand beside an animal is a small one. Where the work is
  too small to show, the running card shows it from close by, as a hoof. A
  card's picture may have a second one for that, `<action>.work`, and one
  without what the scene draws itself, so no tool is seen twice.
- **No hand over a head.** No hand or arm is ever over an animal's head.
- **Whole, or on its way** (0718). What works in the picture is in it whole. The
  edge cuts only what is coming in or going out, an arm, a long handle held from
  outside, a wall that goes on and the foot of a milk pail. A thread or a cord
  is one line, from what it is made of to what it runs to.
- **What is found lands in the middle** of its basket or of the card's tray.
- **Nothing that reads as rude.** Look at the bare outline of every frame. No
  round things at the foot of a long one, no fist that slides on a rod, no rod
  that goes in and out.
- **A new kind of work gets a motion chosen for it.** The tests hold the table
  of which motion serves which kind; one that isn't there fails.

The scenes:

- A hand in a blue sleeve picks one of the walk's own finds, a different one
  each time, tugs it out of the leaves and drops it in a basket; with a sickle,
  one hand holds the plant and the other cuts it. What hangs from a bough is
  plucked, and goes with the hand.
- **Panning** (0657): two hands hold a pan by its rim, from close above. It
  comes up out of the brook full of gravel and is swirled round; water and grit
  go over the far lip and off with the stream; at the end something glints on
  its floor and goes to the tray. It is one sweep in time with the job's bar. A
  sieve is shaken the same way, sand falling through.
- A hatchet swings into the trunk and a pickaxe into the rock, each round the
  foot of its handle. Sap drips into a cup; a blade takes a strip of bark down.
- A spade goes in blade first, is pushed again, levered back, and tosses what
  is dug. Bare hands take it out of the hole.
- A bobber dips and a fish comes up; a spear thrusts; a trap is hauled up; a
  cupped hand scoops. A bow is drawn and its arrow flies into the mark. What is
  hunted stands whole on its card, from the side, as fine as the trees.
- Birds peck at grain a hand throws them (0659); a brush goes along a back;
  shears go along a fleece; something to eat is held out before a mouth;
  milk falls in a pail under the animal; a hammer shoes a hoof and a knife
  pares one.
- A pan tosses, a pot is stirred, food on a grate is turned with a fork, a loaf
  on a stone with a peel; a pin rolls dough out, a knife slices, a jug pours, a
  churn is turned by its crank, a quern sifts flour, a spoon goes round in a
  bowl, a pestle in a mortar.
- A saw goes through a board, a knife draws shavings, a hammer drives nails or
  strikes sparks, ore melts in a crucible, parts are knocked together. A chisel
  stands on a squared block and splits it; stones are knocked level in a row; a
  shuttle goes to and fro in a loom; candles are dipped.
- A spindle turns under the fiber and sinks as the thread is drawn out, and the
  thread is wound on it, more each time (0718). A stick turned at the foot of two
  or three strands winds them into a string, a cord or a rope.
- A spade tips its load on a road and pats it flat; a stone is set and knocked
  level; in the yard a hammer breaks one, chips flying (0227).
- An upgrade's step (`Motion::of_step`, 0221) works on the thing itself: it lies
  in the coals, bellows blowing; a file or a knife goes over it; it goes
  down glowing into a tub of oil and comes up cold; a cloth goes round on it
  till it shines. A remedy is laid on what hurts, once: no arm or leg is ever
  rubbed. Cloth, needle and knife work alone: at this size a fist hides
  the work.

The tools that turn are drawn for the hand, a picture an angle, in iron and in
stone. Only a swing jolts the place. Nothing leaves its window. `bash
scripts/gallery.sh <folder> motions-kinds-0 motions-kinds-1 motions-kinds-2
motions-kinds-3 upgrade-steps` shows one of every kind, named.

To come with the pages: the lamp fading in and out, the level struck like a
stamp with sparks, a bar that cools when an attempt fails.

**Less movement**, a switch in Settings, stills all of it: the lights, the
tools at work, the embers and the title's place show one moment, a fight's
portraits stay where they are, and a notice is there at once. Bars and
numbers still move (`Look::still`, ticket 0422).

## Originality

Every material, frame, mark and scene, and every figure but eight creatures' and
the goblins' and the dragons', is drawn by the project's own scripts from noise and shapes. Those are Megatiles'
battlers, graded to the lamplight (0530, 0531, 0332, 0334). An item's icon is a bought one
(Clockwork Raven) where the packs have it and its set stays easy to tell apart,
in a color for each metal, cloth and clay (0532); dishes, herbs, ores, woods and
what the packs lack are ours. Nothing was traced. The sidebar of skills and the slot grid are the genre's;
the lamp, the hallmarks, the vellum and the boarded slots are ours.
