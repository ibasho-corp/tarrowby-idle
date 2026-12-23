# Skill roster and content scope

Status: the cuts, the merges and the three new skills are Nick's (2026-12-22, ticket 0222; his words are in [`skills.md`](skills.md)). The rest is proposed by the agent; Nick to confirm.

The game's title is held in one variable (`shuyi.ron`'s `app.name`). The skill data files are in `crates/game/files/content/tree/`, and follow this roster.

**84 skills and 7 characteristics**, on **31 sidebar pages** in **8 groups**. The list began as the 129 skills of the source MMO (ticket 0301). Ticket 0222 reworked it for this game: 14 cut (11 for good, 3 for a new skill each), 31 merged into the skill they belonged to, the 2 that were only parents taken away, and 3 new ones. Ticket 0231 took Repairing away: upgrading does its work, in the crafts' own skills ([`quality.md`](quality.md) §6).

## 1. Rules this roster follows

- **A skill is a kind of work, not a size of tool.** One skill for each group of weapons, one for shields, one for bows. What is made stays as varied as ever.
- **Families**: a parent is work a player does, and its children are branches of it (`skills.md` §5).
- **Two characteristics a skill**: one main (2% of a gain) and one second (1%), by what the work is like in this game.
- A page is only UI: child skills show as tabs on their host page, and each keeps its own 0-100 value, gain and Familiarity.
- **Every id ships in every build**; `phase` gates which actions exist.
- **Names** are plain English words. All display names live in the language file; ids are never shown.
- **Content renames inside actions**: no deity, spell, metal, unique or coined monster of the source MMO appears (`naming.md` §2).
- **Kinds**: gathering, production, improve (upkeep loops: Restoration), combat, support_tool (tool skills, knives, healing, thievery), passive (gains as a side effect or on a long clock: Prospecting, Climbing, Tracking, Traps, Meditation), religion. Every production skill also gets an **Upgrade** tab; that is a tab, not a kind.

## 2. Characteristics (renamed labels)

| Id | Wurm | Ours | Group (ours) | Wurm effect (wiki) | Idle effect (design) |
|---|---|---|---|---|---|
| `body_strength` | Body strength | **Might** | Brawn | Carry more, take less damage, deal more melee/archery damage (+1% archery dmg per point) | Max hit and damage cap; trip capacity for gathering; lower damage taken |
| `body_stamina` | Body stamina | **Endurance** | Brawn | Size of the stamina bar | How long away counts (`skills.md` §7) |
| `body_control` | Body control | **Finesse** | Craft | Evasion in fights; needed to ride (18) and steal (15); accuracy | Evasion and accuracy; small success bonus on fine work (jewelry, joinery, fletching) |
| `mind_logic` | Mind logic | **Reason** | Craft | Main stat of carpentry and smithing; action-queue length; boat command | Success bonus on crafting and improving; extra action-queue slots (work orders) |
| `mind_speed` | Mind speed | **Quickness** | Craft | Main stat of fighting | Combat swing speed; global action-time reduction (about 1% per 5 points over 20) |
| `soul_strength` | Soul strength | **Resolve** | Spirit | Resists hostile spells; dominate and rebirth casting | Enchant power; prayer success; spell resistance vs. caster creatures |
| `soul_depth` | Soul depth | **Attunement** | Spirit | Raised mainly by nature and cooking skills; rune attach chance | Favor pool and regen; channeling bonus; rare finds when foraging and herb picking |

Groups: Body -> **Brawn**, Mind -> **Craft**, Soul -> **Spirit**. Group values are derived (average), not trained. All start at 10 (our own number, ticket 0512) and rise far slower than skills. The sidebar footer shows them as a compact 3-group block with 3 decimals.

## 3. Sidebar: groups and pages

Our own group labels and order. A page appears once any skill it hosts has an unlocked action.

| Group | Page | Phase | Hosts (tabs) | Loop |
|---|---|---|---|---|
| Gathering | **Woodcutting** | slice | Woodcutting, Forestry | Twelve woods to fell; Woodland tab for what trees give without felling, Grove tab for planted ones (Forestry), `wood.md`. Tabs: Fell / Woodland / Grove |
| Gathering | **Mining** | slice | Mining, Prospecting | The rock face, which uncovers veins to mine; Prospect searches for one ore. Tabs: Veins / Prospect |
| Gathering | **Digging** | p2 | Digging | Dig dirt, clay, sand, tar, peat, moss from terrain nodes; now and then a treasure casket. Tabs: Dig / Treasure |
| Gathering | **Fishing** | p2 | Fishing | Waters (pond, river, lake, coast, deep sea) with fish tables; rod/net/line QL matters. Tabs: Waters |
| Gathering | **Foraging** | slice | Foraging, Herb picking | Places searched for food or for herbs. Tabs: Forage / Herbs |
| Gathering | **Archaeology** | p3 | Archaeology, Restoration | Investigate old sites for fragments; restore fragments into finished relics. Tabs: Investigate / Restore |
| Gathering | **Wayfaring** | p3 | Climbing, Tracking, Mapmaking | Exploration utilities: climb to reach areas, track creatures, survey and draw maps that reveal nodes. Tabs: Climb / Track / Survey & Maps |
| Gathering | **Roadbuilding** | next | Roadbuilding | Lay roads from home to each gathering place; each finished stretch helps there for good (ticket 0227) |
| Refining | **Firemaking** | slice | Firemaking, Charcoal burning | Light and fuel the homestead's fires (forge, oven, kiln, smelter); build charcoal piles. Tabs: Fires / Charcoal  |
| Refining | **Masonry** | p2 | Masonry, Stone cutting | Shards to bricks and slabs; build stone stations (forge, oven, kiln). Tabs: Stations / Masonry / Stone cutting |
| Refining | **Pottery** | p2 | Pottery | Shape clay, fire it in a kiln: bowls, jars, lamps, tiles, porcelain. Tabs: Shape / Fire / Upgrade |
| Refining | **Ropemaking** | p2 | Ropemaking | Plant fibre into rope and string |
| Crafting | **Carpentry** | slice | Carpentry, Joinery, Boatbuilding | Logs to planks, shafts, handles; furniture, carts, barrels; boats as Projects. Tabs: Carpentry / Joinery / Boatbuilding / Upgrade |
| Crafting | **Bowcraft** | p3 | Bowyery, Fletching | Bows and arrows for Archery (`wood.md` §6). Tabs: Bowyery / Fletching / Upgrade |
| Crafting | **Smithing** | slice | Smithing, Metallurgy, Blacksmithing, Weaponsmithing, Armoursmithing, Jewelry making, Locksmithing | Smelt and alloy, then make and upgrade metal goods. Tabs: Smelt / Blacksmithing / Weapons / Armour / Jewelry / Locks / Upgrade |
| Crafting | **Tailoring** | p2 | Tailoring, Cloth tailoring, Leatherworking | Spin, weave, sew cloth; tan and stitch leather; saddlery. Tabs: Cloth tailoring / Leatherworking |
| Crafting | **Apothecary** | p2 | Remedies, Dyes and salves, Healing, First aid | Herbs into healing covers, dyes, lye and tonics; First aid applies them (auto-heal rules). Tabs: Remedies / First aid |
| Kitchen | **Cooking** | slice | Cooking, Hot food cooking, Baking, Beverages, Dairy, Milling | Recipe discovery with containers and heat; hot food, baking, drinks, dairy; Mill tab grinds flour and salt. Tabs: Hot food / Baking / Beverages / Dairy / Mill (Milling) |
| Kitchen | **Butchery** | p2 | Butchering | Corpse queue from combat and husbandry; butcher for meat, hide, fat, bone. Tabs: Corpse queue |
| Husbandry | **Farming** | p2 | Farming, Gardening | Field plots on real-time growth; sow, tend, harvest; Garden tab for bushes, trellises, flowers. Tabs: Fields / Garden (Gardening) |
| Husbandry | **Ranch** | p2 | Livestock, Milking, Taming | Pens of animal instances: groom, feed, breed for traits, shear, milk; tame wild beasts. Tabs: Pens / Breeding / Milking / Taming |
| Combat | **Combat** | slice | Fighting, Onslaught, Footwork, Guard, Bare hands, Shield blows | Areas and creatures; auto-fight with fight mode (style), focus, stance; corpses to Butchery. Tabs: Areas / Fight styles / Specials |
| Combat | **Gear** | next | none | The character with its slots: what is worn and held, what is owned for each, what it all comes to. Shown once something for the body, the neck or a finger is owned (`smithing.md` §6) |
| Combat | **Arms** | slice | Swords, Axes, Hammers, Polearms, Knives, Shields | One sheet of every weapon and shield skill, with what is in hand |
| Combat | **Archery** | p3 | Archery | Target practice and ranged hunting; arrows used up. Tabs: Targets / Hunt |
| Combat | **Ghost Hunting** | next | Ghost hunting | Prepare candles, salt, bells and herbs against the ghosts of a haunted place (ticket 0228) |
| Combat | **Thievery** | p3 | Thievery, Lockpicking, Stealing, Traps | Pick locks on found chests, set traps on paths, lift purses at fairs. Tabs: Locks / Traps / Stealing |
| Faith | **Shrine** | p2 | Devotion, Prayer, Channeling | Pray (daily diminishing faith), ordain, enchant with favor. Tabs: Prayer / Channeling |
| Faith | **Meditation** | p2 | Meditation | Long, offline-friendly meditation action; original path ladders on real-time cooldowns. Tabs: Meditate / Path |
| Character | **Character** | slice | the 7 characteristics | Characteristics, the full skill tree, Talents, path, deity. It hosts no skill of its own. Tabs: Characteristics / Skill tree / Talents |
| Character | **Tools** | slice | Hammer, Pickaxe, Saw, Carving knife, Skinning knife, Shovel, Rake, Scythe, Sickle, Stone chisel | Tool skills (gain whenever a tool is used), and the switch that keeps gear up |
| Character | **Storytelling** | next | Storytelling | Gather a crowd by the fire and tell the tales found while playing (ticket 0229) |

Page count by group: Gathering 8, Refining 4, Crafting 5, Kitchen 2, Husbandry 2, Combat 5, Faith 2, Character 3.

## 4. Phases

### 4.1 First playable slice (8 active skills)

| Skill | Page | Why it is in the slice |
|---|---|---|
| Woodcutting | woodcutting | Logs: the root of carpentry, fuel and handles |
| Mining | mining | Ore and rock shards: the root of smithing |
| Foraging | foraging | Berries, mushrooms, cotton: food and bandage inputs with no farm yet |
| Firemaking | firemaking | Keeps the forge and campfire hot: a hot forge to smith at, and a use for logs |
| Carpentry | carpentry | Planks, shafts, handles: tool assembly and the first Projects (crate, stool) |
| Blacksmithing | smithing | Tool heads and nails; the first upgrading (heat, file, quench, temper, polish) |
| Hot food cooking | cooking | Meals: nutrition multiplier and timed personal affinity for every skill |
| Fighting | combat | 3-4 creatures (barn rat, acorn boar, cinder wolf, moss bear), Normal mode, fixed raw drops |

Also gaining without their own action cards: Smithing, Cooking, Footwork, Swords, Axes, Shields, Knives, Carving knife, Hammer, Pickaxe, Saw, and all 7 characteristics.

Slice stations are given, not built: the homestead starts with a campfire, and a starter forge and anvil, so Masonry (p2) is not needed to smith or cook. Smelting ore into lumps is a Smithing-page action (trains Smithing in the slice; [verify]). Weapons in the slice: the shortsword a new player holds, the hatchet and the carving knife (tools and weapons), and a wooden buckler to block with (ticket 0219); armour is none or cloth from a vendor.

Slice pages (9 sidebar rows): Woodcutting, Mining, Foraging, Firemaking, Carpentry, Smithing, Cooking, Combat, Character (plus Arms and Tools as read-only sheets).

### 4.2 Next: 3 skills

Roadbuilding, Ghost hunting, Storytelling: after upgrading, more smithing and more combat areas, in the order Roadbuilding, Ghost Hunting, Storytelling (tickets 0227 to 0229).

### 4.3 Homestead (early-access core): 38 skills

Stations as Projects, food chain, cloth and leather, the ranch, faith and meditation. Forestry, Prospecting, Digging, Fishing, Herb picking, Charcoal burning, Masonry, Stone cutting, Pottery, Ropemaking, Joinery, Metallurgy, Weaponsmithing, Tailoring, Cloth tailoring, Leatherworking, Remedies, Dyes and salves, Healing, First aid, Baking, Milling, Butchering, Farming, Gardening, Livestock, Milking, Onslaught, Guard, Skinning knife, Devotion, Prayer, Meditation, Shovel, Rake, Scythe, Sickle, Stone chisel.

### 4.4 Breadth: 24 skills

Armour and jewelry, bows, taming, priesthood, boats, exploration, archaeology, thievery, the rest of the weapons. Archaeology, Restoration, Climbing, Tracking, Mapmaking, Boatbuilding, Bowyery, Fletching, Armoursmithing, Jewelry making, Locksmithing, Beverages, Dairy, Taming, Bare hands, Shield blows, Hammers, Polearms, Archery, Thievery, Lockpicking, Stealing, Traps, Channeling.

Phase totals: slice 19, next 3, p2 38, p3 24. Digging, Fishing, Herb picking and the kitchen's skills came forward (tickets 0304 to 0307), whatever their phase says.

## 5. Full roster

Columns: id, name shown, parent, kind, page, the main characteristic (2% of a gain) and the second (1%), phase, typical actions ([verify] where from memory). The characteristics are in §2.

### Gathering

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `woodcutting` | Woodcutting | - | gathering | woodcutting | Might, Quickness | slice (active) | Fell birch tree; Fell pine tree; Fell oak tree; Fell willow tree; Fell cedar tree; Fell maple tree; Chop up felled tree into logs; Cut down bushes (lavender, rose). *Note: Tree age (young..overaged) sets log QL cap; hatchet/axe use also trains the axe skill [verify]* |
| `forestry` | Forestry | Woodcutting | gathering | woodcutting | Attunement, Endurance | p2 | Plant a sprout; Pick sprouts (sickle); Prune a tree; Harvest apples; Harvest olives; Harvest walnuts; Tap maple sap; Plant a hedge |
| `mining` | Mining | - | gathering | mining | Endurance, Might | slice (active) | Mine rock (rock shards); Mine iron ore; Mine copper ore; Mine tin ore; Mine zinc ore; Mine lead ore; Mine silver ore; Mine gold ore. |
| `prospecting` | Prospecting | Mining | passive | mining | Attunement, Reason | p2 | Search for a vein of one ore, stone or coal; Pan the brook; Split geodes; Sift river sand. |
| `digging` | Digging | - | gathering | digging | Endurance, Resolve | p2 | Dig dirt; Dig clay; Dig sand; Dig tar; Dig peat; Dig moss; Level ground (homestead plot) |
| `fishing` | Fishing | - | gathering | fishing | Resolve, Quickness | p2 | Catch roach; Catch perch; Catch trout; Catch pike; Catch carp; Catch catfish; Catch herring (coast); Catch tuna (deep sea, boat). *Note: Needs fishing rod/pole + line + hook, bait optional [verify]* |
| `foraging` | Foraging | - | gathering | foraging | Endurance, Attunement | slice (active) | Forage blueberries; Forage lingonberries; Forage raspberries; Forage mushrooms; Forage cotton; Forage worms (bait); Forage rock (small stones). *Note: Slice: supplies vegetables/berries for cooking and cotton for bandages [verify]* |
| `herb_picking` | Herb picking | Foraging | gathering | foraging | Attunement, Finesse | p2 | Botanize mint; Botanize nettles; Botanize parsley; Botanize sage; Botanize belladonna; Botanize woad; Botanize seeds; Botanize thyme. |
| `archaeology` | Archaeology | - | gathering | archaeology | Reason, Endurance | p3 | Investigate ground with trowel; Investigate with shovel (20+); Read settlement markers; Fill a site report in the journal; Identify a fragment. |
| `restoration` | Restoration | Archaeology | improve | archaeology | Finesse, Resolve | p3 | Identify fragment; Combine fragments; Restore an old tool; Restore a statuette; Restore a weapon or armour piece |
| `climbing` | Climbing | - | passive | wayfaring | Endurance, Quickness | p3 | Climb a steep slope (unlock highland nodes); Scale a cliff route (shorter travel to an area); Hold on while carrying a load. *Note: Idle: passive that cuts travel time to mountain areas and unlocks high nodes* |
| `tracking` | Tracking | - | passive | wayfaring | Attunement, Quickness | p3 | Find tracks of a creature; Follow tracks to a rare spawn; Read how old a trail is; Locate a bounty target |
| `mapmaking` | Mapmaking | - | production | wayfaring | Reason, Finesse | p3 | Start a survey (range pole, dioptra, sheet of cloth); Continue survey at a survey point; Paint a map at the cartography table; Stamp a map; Bind an atlas. |
| `roadbuilding` | Roadbuilding | - | production | roadbuilding | Endurance, Might | next | Lay stretches of road from home to each place with stone, gravel and sand (ticket 0227) |

### Refining

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `firemaking` | Firemaking | - | production | firemaking | Resolve, Quickness | slice (active) | Make kindling from a log; Light a campfire; Light the forge; Light the oven; Light the kiln; Fuel a fire with logs; Bank the forge (keep glowing). |
| `charcoal_burning` | Charcoal burning | Firemaking | production | firemaking | Resolve, Endurance | p2 | Build a charcoal pile (logs + dirt); Light the charcoal pile; Collect charcoal; Collect tar; Collect ash. *Note: Charcoal fuels hotter forges and makes steel; ash feeds lye* |
| `masonry` | Masonry | - | production | masonry | Might, Finesse | p2 | Make stone brick (shards + chisel); Build stone forge; Build stone oven; Build kiln; Build smelter; Build stone wall; Make grindstone [verify]. *Note: Stations are Projects that unlock other skills' actions* |
| `stone_cutting` | Stone cutting | Masonry | production | masonry | Finesse, Might | p2 | Cut stone slab; Cut marble brick; Cut slate shingle; Cut sandstone brick; Carve stone keystone; Cut marble slab. *Note: [verify]* |
| `pottery` | Pottery | - | production | pottery | Finesse, Resolve | p2 | Shape pottery bowl; Shape pottery jar; Shape pottery flask; Shape amphora; Shape flowerpot; Shape clay shingle; Fire pottery in the kiln |
| `ropemaking` | Ropemaking | - | production | ropemaking | Quickness, Finesse | p2 | Make rope (rope tool + hemp fibre); Make thick rope; Make mooring rope; Make string; Make bowstring; Make fishing line [verify] |

### Crafting

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `carpentry` | Carpentry | - | production | carpentry | Finesse, Might | slice (active) | Saw planks from a log; Carve shafts; Carve wooden handles; Make pegs; Make a mallet; Make a wooden beam; Make a small crate; Make a stool. *Note: upgrading wood: trim, patch, pin, sand, oil (`quality.md` §5)* |
| `joinery` | Joinery | Carpentry | production | carpentry | Finesse, Resolve | p2 | Make a barrel; Make a small barrel; Make a spinning wheel; Make a loom; Make a cart (wheels, axles); Make a bed; Make a wardrobe |
| `boatbuilding` | Boatbuilding | Carpentry | production | carpentry | Might, Reason | p3 | Build rowing boat; Build sailboat; Build cog; Build corbita; Build knarr; Build caravel; Add hull planks / deck boards (assembly part). *Note: Ships are multi-part Projects; boats unlock coast and deep-sea fishing areas* |
| `bowyery` | Bowyery | - | production | bowcraft | Finesse, Attunement | p3 | Make unstrung short bow; Make unstrung long bow; Make unstrung reflex bow; String a bow |
| `fletching` | Fletching | Bowyery | production | bowcraft | Quickness, Finesse | p3 | Carve arrow shafts; Attach fletching (feathers); Make hunting arrow; Make war arrow; Make quiver [verify]. |
| `smithing` | Smithing | - | production | smithing | Resolve, Might | slice (passive) | Trained through its four children; Smelt ore into lumps [verify]. *Note: Parent node; its level shows in the Smithing page header* |
| `blacksmithing` | Blacksmithing | Smithing | production | smithing | Might, Resolve | slice (active) | Smith iron nails; Smith iron ribbon; Smith pickaxe blade; Smith shovel blade; Smith saw blade; Smith hammer head; Smith needle; Smith frying pan. *Note: upgrading metal: heat, file, quench, temper, polish (`quality.md` §5)* |
| `metallurgy` | Metallurgy | - | production | smithing | Reason, Resolve | p2 | Alloy bronze (copper + tin); Alloy brass (copper + zinc); Alloy steel (iron + charcoal); Combine lumps; Temper a lump [verify] |
| `weaponsmithing` | Weaponsmithing | Smithing | production | smithing | Might, Quickness | p2 | Smith sword, sickle and scythe blades, axe, hammer and spear heads and arrowheads; Assemble weapons |
| `armoursmithing` | Armoursmithing | Smithing | production | smithing | Might, Endurance | p3 | Smith chain and plate armour and metal shields |
| `jewelry_making` | Jewelry making | Metallurgy | production | smithing | Finesse, Reason | p3 | Smith gold ring; Smith silver ring; Smith bracelet; Smith necklace; Set a gem; Smith silver mirror; Smith a deity statuette (our own deities). |
| `locksmithing` | Locksmithing | Smithing | production | smithing | Finesse, Reason | p3 | Smith small padlock; Smith large padlock; Smith door lock; Smith key; Smith lock picks |
| `tailoring` | Tailoring | - | production | tailoring | Finesse, Quickness | p2 | Trained through Cloth tailoring and Leatherworking |
| `cloth_tailoring` | Cloth tailoring | Tailoring | production | tailoring | Quickness, Finesse | p2 | Spin wool into yarn (spindle / spinning wheel); Weave cloth on the loom; Cut square piece of cloth; Make string of cloth; Sew cloth shirt; Sew cloth hood; Sew cloth gloves; Sew a sack [verify]. *Note: upgrading cloth: steam, darn, brush, press (`quality.md` §5)* |
| `leatherworking` | Leatherworking | Tailoring | production | tailoring | Might, Finesse | p2 | Tan hide into leather; Make leather gloves; Make leather boots; Make leather cap; Make leather jacket; Make a saddle; Make a bridle; Make a backpack [verify] |
| `remedies` | Remedies | - | production | apothecary | Reason, Attunement | p2 | Trained through Dyes and salves, Healing and First aid |
| `dyes_and_salves` | Dyes and salves | Remedies | production | apothecary | Attunement, Reason | p2 | Mix healing cover from herbs; Make blue dye from woad; Make red dye [verify]; Make lye from ash; Make tannin [verify]; Brew a salve [verify]. |
| `healing` | Healing | Remedies | support_tool | apothecary | Resolve, Reason | p2 | Apply a healing cover to a wound; Treat a deep wound; Tend a pet's wound [verify]. |
| `first_aid` | First aid | Remedies | support_tool | apothecary | Quickness, Resolve | p2 | Bandage with cotton; Bind a bleeding wound [verify]. *Note: Idle: auto-heal rule during combat (wounds replace HP-food)* |

### Kitchen

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `cooking` | Cooking | - | production | cooking | Reason, Quickness | slice (passive) | Trained through its five children; Discover a recipe (container + heat + ingredient groups) |
| `hot_food` | Hot food | Cooking | production | cooking | Quickness, Reason | slice (active) | Fry meat in a frying pan; Fry fish; Cook meat stew in a cooking pot; Make vegetable soup; Roast vegetables; Make a casserole; Make an omelette [verify]. *Note: Slice: meat from fixed combat drops, veg/berries from Foraging; each meal gives a timed personal affinity* |
| `baking` | Baking | Cooking | production | cooking | Resolve, Finesse | p2 | Bake bread; Bake a pie; Bake a cake; Bake muffins; Bake cookies; Bake a pizza; Bake a pastry [verify] |
| `beverages` | Beverages | Cooking | production | cooking | Attunement, Reason | p3 | Press fruit juice (fruit press); Brew tea; Roast coffee beans; Ferment beer; Ferment cider; Ferment wine (wine barrel); Distil whisky (still); Press oil. |
| `dairy` | Dairy | Cooking | production | cooking | Endurance, Quickness | p3 | Churn butter; Make cheese; Make feta cheese; Make cream; Make bison cheese [verify] |
| `milling` | Milling | Cooking | production | cooking | Endurance, Might | p2 | Grind wheat into flour; Grind barley flour; Grind rye flour; Grind oat flour; Grind corn flour; Grind rock salt into salt. |
| `butchering` | Butchering | - | production | butchery | Finesse, Might | p2 | Butcher a corpse for meat; Take the hide/pelt; Take fat; Take bones; Take horns and teeth; Fillet fish; Fillet meat. *Note: Slice uses fixed raw drops; p2 adds the corpse queue + auto-butcher toggle* |

### Husbandry

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `farming` | Farming | - | gathering | farming | Endurance, Attunement | p2 | Cultivate a plot (rake); Sow wheat; Sow barley; Sow potatoes; Sow cabbage; Sow hemp / cotton / reed; Tend a field; Harvest with scythe. *Note: Real-time growth stages; tending adds QL and yield; rot if left too long [verify]* |
| `gardening` | Gardening | Farming | gathering | farming | Attunement, Finesse | p2 | Plant a rose bush; Plant a lavender bush; Plant a grape trellis; Plant a hops trellis; Plant flowers in a flowerpot; Pick rose petals; Harvest grapes |
| `livestock` | Livestock | - | gathering | ranch | Attunement, Endurance | p2 | Groom a horse (grooming brush); Groom a cow; Shear a sheep (wool); Breed two horses; Feed the herd; Collect eggs; Inspect an animal's traits. |
| `milking` | Milking | Livestock | gathering | ranch | Quickness, Attunement | p2 | Milk a cow; Milk a sheep; Milk a bison |
| `taming` | Taming | Livestock | gathering | ranch | Attunement, Resolve | p3 | Tame a wild dog; Tame a black wolf; Tame a brown bear; Tame a mountain lion; Tame a crocodile; Lead a tamed beast to a pen. *Note: Tamed beasts fight alongside in Combat* |

### Combat

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `fighting` | Fighting | - | combat | combat | Quickness, Endurance | slice (active) | Fight a barn rat; Fight an acorn boar; Fight a cinder wolf; Fight a moss bear; Fight a goblin; Fight a troll; Fight a huge spider. *Note: Slice: 3-4 creatures, Normal mode only, fixed raw drops* |
| `onslaught` | Onslaught | Fighting | combat | combat | Might, Quickness | p2 | Fight in aggressive mode (more offence, less defence); Sweep special move [verify] |
| `footwork` | Footwork | Fighting | combat | combat | Quickness, Finesse | slice (passive) | Fight in normal mode |
| `guard` | Guard | Fighting | combat | combat | Endurance, Resolve | p2 | Fight in defensive mode (unlocks at Fighting 15); Parry focus [verify] |
| `bare_hands` | Bare hands | - | combat | combat | Quickness, Might | p3 | Fight bare-handed; Fight with gauntlets [verify] |
| `shield_blows` | Shield blows | Shields | combat | combat | Might, Endurance | p3 | Shield bash (stun proc); Bash to interrupt a caster creature. |
| `axes` | Axes | - | combat | arms | Might, Quickness | slice (passive) | Fight with any axe; Fell trees with a hatchet (woodcutting tool use) |
| `swords` | Swords | - | combat | arms | Quickness, Might | slice (passive) | Fight with any sword |
| `hammers` | Hammers | - | combat | arms | Might, Endurance | p3 | Fight with any hammer, maul or club |
| `polearms` | Polearms | - | combat | arms | Endurance, Finesse | p3 | Fight with any staff, spear or halberd |
| `knives` | Knives | - | support_tool | arms | Finesse, Quickness | slice (passive) | Fight with a knife made for it |
| `carving_knife` | Carving knife | Butchering | support_tool | tools | Finesse, Resolve | slice (passive) | Carve shafts and handles (carpentry tool use); Make kindling. |
| `skinning_knife` | Skinning knife | Butchering | support_tool | tools | Might, Finesse | p2 | Butcher corpses (tool use); Fillet fish and meat |
| `shields` | Shields | - | combat | arms | Endurance, Might | slice (passive) | Block with any shield |
| `archery` | Archery | - | combat | archery | Finesse, Resolve | p3 | Shoot an archery target; Hunt deer; Shoot creatures from range before melee, with any bow |
| `thievery` | Thievery | - | support_tool | thievery | Quickness, Finesse | p3 | Trained through Lockpicking, Stealing, Traps |
| `lockpicking` | Lockpicking | Thievery | support_tool | thievery | Finesse, Reason | p3 | Pick a found chest's lock; Pick a padlock; Pick a door lock. *Note: Gains only on success (wurm-to-idle.md)* |
| `stealing` | Stealing | Thievery | support_tool | thievery | Quickness, Resolve | p3 | Lift a purse at the fair; Steal from a merchant stall; Steal from a raider camp. *Note: Needs 15 Finesse* |
| `traps` | Traps | Thievery | passive | thievery | Reason, Finesse | p3 | Set a rope trap; Set a net trap; Set a spike trap; Check the trap line; Disarm a trap. *Note: Idle: passive trap line catches small game on a timer [verify]* |
| `ghost_hunting` | Ghost hunting | - | combat | ghost_hunting | Resolve, Reason | next | Hunt ghosts at night with candles, salt, bells and herbs (ticket 0228) |

### Faith

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `devotion` | Devotion | - | religion | shrine | Resolve, Reason | p2 | Trained through Prayer and Channeling |
| `prayer` | Prayer | Devotion | religion | shrine | Attunement, Endurance | p2 | Pray at an altar; Pray in the open; Sacrifice items at an altar; Bless a statuette [verify]. |
| `channeling` | Channeling | Devotion | religion | shrine | Attunement, Reason | p3 | Cast Quickhand or Lessonmark on a tool; Cast Kindled Blade on a weapon; Cast Hearthward on armour; Cast Larder's Grace on food; Link favor with another priest [verify]. |
| `meditation` | Meditation | - | passive | meditation | Attunement, Resolve | p2 | Meditate on a meditation rug; Meditate at a quiet spot; Answer a path question; Use a path ability. *Note: Five original paths replace Love/Hate/Knowledge/Power/Insanity* |

### Character

| Id | Shown as | Parent | Kind | Page | Main, second characteristic | Phase | Typical actions |
|---|---|---|---|---|---|---|---|
| `hammer` | Hammer | - | support_tool | tools | Might, Resolve | slice (passive) | Hammer metal on the anvil (smithing use); Pin wooden things as they are upgraded; Drive nails / pegs. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `pickaxe` | Pickaxe | - | support_tool | tools | Might, Endurance | slice (passive) | Mine rock and ore (mining use); Tunnel a new vein [verify]. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `saw` | Saw | - | support_tool | tools | Endurance, Might | slice (passive) | Saw planks (carpentry use); Saw beams. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `shovel` | Shovel | - | support_tool | tools | Endurance, Might | p2 | Dig (digging use); Investigate ground (archaeology 20+). *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `rake` | Rake | - | support_tool | tools | Endurance, Quickness | p2 | Cultivate a plot; Tend a field. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `scythe` | Scythe | - | support_tool | tools | Might, Endurance | p2 | Harvest grain; Mow grass for hay. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `sickle` | Sickle | - | support_tool | tools | Quickness, Endurance | p2 | Pick sprouts; Prune trees; Cut herbs. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `stone_chisel` | Stone chisel | - | support_tool | tools | Finesse, Resolve | p2 | Chisel stone bricks; Cut slabs; Upgrade stone items. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `storytelling` | Storytelling | - | production | storytelling | Reason, Quickness | next | Tell collected tales to a crowd by the fire (ticket 0229) |

## 6. Open points

- [verify] Which skill smelting trains (Smithing or none).
- [verify] What a training post teaches, and up to where (the Arms page).
- **Decided** (Nick, 2026-12-23, ticket 0382): Knives is a weapon group on Arms alone; the carving and the skinning knife are tools, on Tools, under Butchering.
- For Nick (ticket 0222): seven more skills could merge into their parents (Carving knife and Skinning knife into Butchering, Cloth tailoring into Tailoring, Dyes and salves into Remedies, Healing into First aid, Prayer into Devotion, Stealing into Thievery), which would leave 78. Kept until he says.
- Archaeology could become 'Delving' if the art direction wants more distance from other games.
