# The sound: a workshop you can leave on

Status: Proposed by the agent, 2026-12-21; Nick to confirm

## Nick's words

> "I want it to look beautiful"

(2026-12-21, on the demo.)

> "mute game in bg by default"

(2026-12-22: rule 6. The rest below is the agent's proposal.)

## The idea

The game runs for hours, so its sound is a room you can
stay in: soft music with no words, wood and steel close by, and a bell when
something is worth looking up for.

## Rules

1. **The louder it is, the rarer it is.** A stroke of work is quiet; a whole
   level is four bells.
2. **Work sounds like its tool.** What is seen is heard: the hatchet bites twice, the pickaxe
   rings on stone, the saw goes and comes, the knife follows the grain, the
   anvil rings on. Three takes of each, never the same one twice running.
3. **A sound is never the only cue.** Every one goes with something seen, so
   the game plays the same in silence.
4. **Everything can be turned down alone**: music, effects, and among them
   the work, the fights and the clicks.
5. **Nothing is lifted.** The effects are a few numbers each, written for
   this game. The music is under open licences, credited in the game.
6. **Silent behind other windows.** The work goes on, the sound stops until
   the game is in front again. **Decided** (Nick). A switch for players who
   want it on comes with settings of the game's own (engine ticket 4162).

## The music

| Mood | Where | Tracks |
| ---- | ----- | ------ |
| Work | every page where something is made or gathered | Snowland Town · Pleasant Creek · The Old Tower Inn · Market Day |
| Home | the title, bank, shop, tools and arms, character, log, settings | King's Feast · Minstrel Dance · Rejoicing |
| Fight | the combat page with its great beasts and camps | Determined Pursuit · Epic Departure · Battle · Battle Theme A |

A fight's music starts once you have been on its page a second and a half, and
begins to fade half a second after you leave it (Nick, 2026-12-24: a battle song went
on in the smithy; ticket 0622). Between the other pages the music follows after twenty seconds, so a visit to the bank or
the shop leaves the tune playing. One tune fades into the other over two
seconds.

There is no silence between tunes (**decided**, Nick, 2026-12-27; ticket 0728). A tune
goes round for three and a half minutes or a little more, three times at most for one
under a minute. Then the next of its mood fades in while it fades out over four
seconds. The next comes in within the first two of them, so the loudness stays within
1 dB. *Battle* and *Battle Theme A* die away at their end: they play once, and the
next one is there before the quiet. The lengths and those two endings are in
`crates/game/files/tunes.ron`, measured with `files-src/music/loudness.py`.

A tune that isn't heard within a few seconds is left for the next, and the old one
goes on meanwhile. It is passed over for ten minutes, then has its turn again. When none
of a mood's tunes loads, what was playing goes on, and one is tried every half minute.
Where nothing plays yet, as on a slow web page, a tune has a quarter of a minute to load,
and the last one asked for begins whenever it can.

## The effects

| When | What is heard |
| ---- | ------------- |
| A click · a page or tab · closing · can't be done | a peg knocked home · the same with a breath of vellum · the peg drawn · a dull double knock |
| Work starts · you stop it, or it did all you asked | flint and a rising fifth, as the lamp is lit · the fifth coming down |
| Work stops by itself: out of a material, no room, a flight | a note that steps down, twice: louder than the work, since it needs you |
| An attempt succeeds · fails | its tool's stroke · a dull scrape |
| An upgrade's step · a pass that made it better | bellows and crackling, a rasp's three strokes, a splash and a hiss, a cloth's three strokes, or the tool's own · a soft note |
| A whole level | four bells going up, after the stroke that brought it |
| The report of the time away opens | two of those bells |
| A Rare find · a Masterwork · a Fabled one | two glints · the glints over a low bell · four bells going up through glints |
| A great beast turns up · an elixir is drunk | a long low call and a bell · three gulps |
| Coins move · spoils of a fight | two coins on the counter · leather and a note |
| In a fight | your blow, a telling blow, your miss, the foe's blow, the foe's miss, the foe's fall, yours. When both strike in the same moment, the foe's is heard a fifth of a second after yours |

## Each place keeps its own sounds

The page shown decides, not what goes on (ticket 0622). A fight that goes on while you
look at the smithy is not heard there: no music, no blow. Work is heard on every page
but a fight's, so the workshop goes on under a visit to the bank, a tree felled in
the grove included. **News is heard
everywhere**: work that stopped, a level, a rare find, a fall, a great beast. A new
page says which of the three moods it has, and a new event where it is heard, or the
game doesn't build.

## Volumes

Settings has a bar of ten for *Master*, *Music*, *Effects*, and under
effects *Work*, *Fights* and *Clicks*, each with a switch that silences it and brings
it back as it was. A new player starts with the music, the work and the
clicks a step down.
