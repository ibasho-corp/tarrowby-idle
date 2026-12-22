# Skill roster and content scope

Status: Proposed by the agent, 2026-12-19; Nick to confirm (through the skills design question, [`skills.md`](skills.md)).

The game's title is held in one variable (`shuyi.ron`'s `app.name`). The skill data files (ticket 0301, `crates/game/files/content/tree/`) are generated from this roster.

**129 skills + 10 characteristic nodes = 139 ids**, on **30 sidebar pages** in **8 groups**. Source: the Wurmpedia *Skills* tree table and the *Characteristics* skill-to-characteristic table (local dump), the skill pages in the dump, plus general knowledge marked **[verify]**. Skill pages missing from the dump were added to `wurmpedia/wanted.txt`.

## 1. Rules this roster follows

- **Every Wurm skill exists and gains separately.** A page is only UI: child skills show as tabs or filters on their host page, and each keeps its own 0-100 value, gain and Familiarity.
- **Ids are stable from day one.** All ids ship in data in the first build (save safety); `phase` gates which actions exist, not which ids exist.
- **Parents gain from children** (about 1/5 of the child's gain), never from tool bonuses (wiki rule). A parent that spans several pages (Nature, Tools) lives on the Character page's Skill tree tab and shows in each child page's header.
- **Characteristics** gain a small share of every linked skill's gain; `primary_char` gets the largest share. Links come from the wiki table where it has the row (`char_source: wiki`), else inferred.
- **Names**: skill names are generic English and kept (Woodcutting, Fletching and Prayer also exist in Melvor/RuneScape, but they are ordinary words and Wurm's own). Renamed: the 7 characteristics and Body/Mind/Soul (the whole Wurm set), *Miscellaneous items* -> Tools, *Cartography* -> Mapmaking (Melvor frames Cartography as an expansion skill), *Meditating* -> Meditation, *Dairy food making* -> Dairy. The weapon, shield and fighting-style skills keep their ids and take a set of our own (`naming.md` §2, ticket 0512). All display names live in the lang file.
- **Content renames inside actions**: no Wurm deities, spells, moon metals, uniques or Wurm-coined monsters appear. Enchants use the placeholder families from wurm-to-idle.md 10.2; the three high-tier metals are original.
- **Kinds**: gathering, production, improve (upkeep loops: Repairing, Restoration), combat, support_tool (tool skills, knives, healing, thievery), characteristic, passive (gains as a side effect or on a long clock: Prospecting, Climbing, Tracking, Traps, Meditation, Toys), religion. Every production skill also gets an **Improve** tab; that is a tab, not a kind.

## 2. Characteristics (renamed labels)

| Id | Wurm | Ours | Group (ours) | Wurm effect (wiki) | Idle effect (design) |
|---|---|---|---|---|---|
| `body_strength` | Body strength | **Might** | Brawn | Carry more, take less damage, deal more melee/archery damage (+1% archery dmg per point) | Max hit and damage cap; trip capacity for gathering; lower damage taken |
| `body_stamina` | Body stamina | **Endurance** | Brawn | Size of the stamina bar | How long away counts (`skills.md` §7) |
| `body_control` | Body control | **Finesse** | Craft | Evasion in fights; needed to ride (18) and steal (15); accuracy | Evasion and accuracy; small success bonus on fine work (jewelry, fine carpentry, fletching) |
| `mind_logic` | Mind logic | **Reason** | Craft | Main stat of carpentry and smithing; action-queue length; boat command | Success bonus on crafting and improving; extra action-queue slots (work orders) |
| `mind_speed` | Mind speed | **Quickness** | Craft | Main stat of fighting | Combat swing speed; global action-time reduction (about 1% per 5 points over 20) |
| `soul_strength` | Soul strength | **Resolve** | Spirit | Resists hostile spells; dominate and rebirth casting | Enchant power; prayer success; spell resistance vs. caster creatures |
| `soul_depth` | Soul depth | **Attunement** | Spirit | Raised mainly by nature and cooking skills; rune attach chance | Favor pool and regen; channeling bonus; nature yields (foraging/botanizing rare finds) |

Groups: Body -> **Brawn**, Mind -> **Craft**, Soul -> **Spirit**. Group values are derived (average), not trained. All start at 10 (our own number, ticket 0512) and rise far slower than skills. The sidebar footer shows them as a compact 3-group block with 3 decimals.

## 3. Sidebar: groups and pages

Our own group labels and order (not Melvor's Combat / Passive / Non-Combat / Minigame). A page appears once any skill it hosts has an unlocked action, so the first session shows about 9 rows.

| # | Group | Page | Phase | Hosts (tabs/filters) | Loop |
|---|---|---|---|---|---|
| 1 | Gathering | **Woodcutting** | slice | Woodcutting, Forestry | Node list of trees by species and age; fell, then chop to logs. Grove tab plants/prunes (Forestry). Tabs: Fell / Grove (Forestry) |
| 2 | Gathering | **Mining** | slice | Mining, Prospecting | Vein nodes with QL cap and quantity; Prospect tab reveals cap before you commit. Tabs: Veins / Prospect |
| 3 | Gathering | **Digging** | p2 | Digging | Dig dirt, clay, sand, tar, peat, moss from terrain nodes. Tabs: Dig |
| 4 | Gathering | **Fishing** | p2 | Fishing | Waters (pond, river, lake, coast, deep sea) with fish tables; rod/net/line QL matters. Tabs: Waters |
| 5 | Gathering | **Foraging** | slice | Foraging, Botanizing | Resource patches (wildflowers, briar, thicket...) searched by Foraging or Botanizing. Tabs: Forage / Botanize |
| 6 | Gathering | **Archaeology** | p3 | Archaeology, Restoration | Investigate old sites for fragments; restore fragments into finished relics. Tabs: Investigate / Restore |
| 7 | Gathering | **Wayfaring** | p3 | Climbing, Tracking, Mapmaking | Exploration utilities: climb to reach areas, track creatures, survey and draw maps that reveal nodes. Tabs: Climb / Track / Survey & Maps |
| 8 | Refining | **Firemaking** | slice | Firemaking, Coal-making | Light and fuel the homestead's fires (forge, oven, kiln, smelter); build charcoal piles. Tabs: Fires / Charcoal pile (Coal-making) |
| 9 | Refining | **Masonry** | p2 | Masonry, Stone cutting, Paving | Shards to bricks and slabs; build stone stations (forge, oven, kiln); pave paths. Tabs: Masonry / Stone cutting / Paving |
| 10 | Refining | **Pottery** | p2 | Pottery | Shape clay, fire it in a kiln: bowls, jars, flasks, shingles. Tabs: Shape / Fire |
| 11 | Refining | **Fibrecraft** | p2 | Ropemaking, Papyrusmaking, Thatching | Plant fibre into rope and string, reed into papyrus, straw/reed into thatch. Tabs: Rope / Papyrus / Thatch |
| 12 | Crafting | **Carpentry** | slice | Carpentry, Fine carpentry, Toy making, Ship building | Logs to planks, shafts, handles; furniture, carts, barrels; ships as Projects; toys. Tabs: Carpentry / Fine carpentry / Ship building / Toy making |
| 13 | Crafting | **Bowcraft** | p3 | Bowyery, Fletching | Bows and arrows for Archery. Tabs: Bowyery / Fletching |
| 14 | Crafting | **Smithing** | slice | Smithing, Blacksmithing, Metallurgy, Weapon smithing, Blades smithing, Weapon heads smithing, Armour smithing, Chain armour smithing, Plate armour smithing, Shield smithing, Jewelry smithing, Locksmithing | Forge page: smelt and alloy, then make and improve metal goods; two-level tabs by sub-tree. Tabs: Blacksmithing / Weapons (Blades, Heads) / Armour (Chain, Plate, Shields) / Jewelry / Locks / Metallurgy |
| 15 | Crafting | **Tailoring** | p2 | Tailoring, Cloth tailoring, Leatherworking | Spin, weave, sew cloth; tan and stitch leather; saddlery. Tabs: Cloth tailoring / Leatherworking |
| 16 | Crafting | **Apothecary** | p2 | Alchemy, Natural substances, Healing, First aid | Herbs into healing covers, dyes, lye and tonics; First aid applies them (auto-heal rules). Tabs: Natural substances / First aid |
| 17 | Kitchen | **Cooking** | slice | Cooking, Hot food cooking, Baking, Beverages, Dairy, Milling | Recipe discovery with containers and heat; hot food, baking, drinks, dairy; Mill tab grinds flour and salt. Tabs: Hot food / Baking / Beverages / Dairy / Mill (Milling) |
| 18 | Kitchen | **Butchery** | p2 | Butchering | Corpse queue from combat and husbandry; butcher for meat, hide, fat, bone. Tabs: Corpse queue |
| 19 | Husbandry | **Farming** | p2 | Farming, Gardening | Field plots on real-time growth; sow, tend, harvest; Garden tab for bushes, trellises, flowers. Tabs: Fields / Garden (Gardening) |
| 20 | Husbandry | **Ranch** | p2 | Animal husbandry, Milking, Animal taming | Pens of animal instances: groom, feed, breed for traits, shear, milk; tame wild beasts. Tabs: Pens / Breeding / Milking / Taming |
| 21 | Combat | **Combat** | slice | Fighting, Onslaught, Footwork, Guard, Bare hands, Shield blows, Goading | Areas and creatures; auto-fight with fight mode (style), focus, stance; corpses to Butchery. Tabs: Areas / Fight styles / Specials |
| 22 | Combat | **Arms** | slice | 31 skills: Axes, Hatchet, Hand axe, Broadaxe, Greataxe, Swords, Shortsword, Longsword, Greatsword, Mauls, Bludgeon, Maul, Sledge, Clubs, Cudgel, Hammers, Warhammer, Polearms, Staff, Pike, Halberd, Knives, Carving knife, Skinning knife, Shields, Wooden buckler, Round shield, Tall shield, Iron buckler, Heater shield, Tower shield | Weapon and shield skill sheet with filters per weapon group; training doll for low levels. Tabs: Axes / Swords / Mauls / Clubs / Hammers / Polearms / Knives / Shields |
| 23 | Combat | **Archery** | p3 | Archery, Short bow, Reflex bow, Long bow | Target practice and ranged hunting; arrows used up. Tabs: Targets / Hunt |
| 24 | Combat | **Thievery** | p3 | Thievery, Lockpicking, Stealing, Traps | Pick locks on found chests, set traps on paths, lift purses at fairs. Tabs: Locks / Traps / Stealing |
| 25 | Combat | **Siege** | p4 | War machines, Catapults, Trebuchet, Ballista | Late PvE siege-event track: crew war machines vs. raider camps. Tabs: Catapult / Trebuchet / Ballista |
| 26 | Faith | **Shrine** | p2 | Religion, Prayer, Channeling, Exorcism, Preaching | Pray (daily diminishing faith), sermon, ordain, enchant with favor, cleanse. Tabs: Prayer / Sermons / Channeling / Exorcism |
| 27 | Faith | **Meditation** | p2 | Meditation | Long, offline-friendly meditation action; original path ladders on real-time cooldowns. Tabs: Meditate / Path |
| 28 | Character | **Character** | slice | Brawn, Craft, Spirit, Might, Endurance, Finesse, Reason, Quickness, Resolve, Attunement, Nature | Characteristics, the full skill tree (incl. cross-page parents), affinities, path, deity. Tabs: Characteristics / Skill tree / Talents |
| 29 | Character | **Tools** | slice | Tools, Hammer, Pickaxe, Saw, Shovel, Rake, Scythe, Sickle, Stone chisel, Repairing | Tool skills (gain whenever a tool is used) and the Repair queue for damaged gear. Tabs: Tool skills / Repair |
| 30 | Character | **Pastimes** | p4 | Toys, Yoyo, Puppeteering | Toy play: a cheap filler action that builds Rested slowly. Tabs: Yoyo / Puppets |

Page count by group: Gathering 7, Refining 4, Crafting 5, Kitchen 2, Husbandry 2, Combat 5, Faith 2, Character 3.

## 4. Phases

### 4.1 First playable slice (8 active skills)

| Skill | Page | Why it is in the slice |
|---|---|---|
| Woodcutting | woodcutting | Logs: the root of carpentry, fuel and handles |
| Mining | mining | Ore and rock shards: the root of smithing |
| Foraging | foraging | Berries, mushrooms, cotton: food and bandage inputs with no farm yet |
| Firemaking | firemaking | Keeps the forge and campfire hot: the Wurm 'glowing hot' rule, fuel sink for logs |
| Carpentry | carpentry | Planks, shafts, handles: tool assembly and the first Projects (crate, stool) |
| Blacksmithing | smithing | Tool heads and nails; the first Improve loop (hammer, whetstone, pelt, water, lump) |
| Hot food cooking | cooking | Meals: nutrition multiplier and timed personal affinity for every skill |
| Fighting | combat | 3-4 creatures (large rat, wild boar, black wolf, brown bear), Normal mode, fixed raw drops |

Also gaining in the slice without their own action cards (they must exist and tick for saves and for the 'every number moves' feel): Smithing, Cooking, Nature, Footwork, Axes, Hatchet, Knives, Carving knife, Tools, Hammer, Pickaxe, Saw, and all 7 characteristics.

Slice stations are given, not built: the homestead starts with a campfire, a starter forge and anvil, and a cooking pot, so Masonry (p2) is not needed to smith or cook. Smelting ore into lumps is a Smithing-page action (trains Smithing in the slice; [verify] which skill Wurm trains). Weapons in the slice: the shortsword a new player holds, the hatchet and the carving knife (tools and weapons), and a wooden buckler to block with (ticket 0219, which brought Swords, Shortsword, Shields and Small wooden shield forward from the Homestead phase); armour is none or cloth from a vendor.

Slice pages (9 sidebar rows): Woodcutting, Mining, Foraging, Firemaking, Carpentry, Smithing, Cooking, Combat, Character (plus Arms and Tools as read-only sheets).

### 4.2 Homestead (early-access core): 49 skills

Stations as Projects, food chain, cloth and leather, the ranch, faith and meditation. Prospecting, Digging, Fishing, Botanizing, Coal-making, Masonry, Stone cutting, Pottery, Ropemaking, Fine carpentry, Metallurgy, Weapon smithing, Blades smithing, Weapon heads smithing, Tailoring, Cloth tailoring, Leatherworking, Alchemy, Natural substances, Healing, First aid, Baking, Milling, Butchering, Farming, Gardening, Forestry, Animal husbandry, Milking, Meditation, Religion, Prayer, Aggressive fighting, Defensive fighting, Small axe, Large axe, Swords, Shortsword, Longsword, Butchering knife, Shields, Small wooden shield, Medium wooden shield, Shovel, Rake, Scythe, Sickle, Stone chisel, Repairing.

### 4.3 Breadth: 52 skills

Armour and jewelry, bows, taming, priesthood, ships, exploration, archaeology, thievery, the rest of the weapons. Archaeology, Restoration, Climbing, Tracking, Mapmaking, Paving, Papyrusmaking, Thatching, Ship building, Bowyery, Fletching, Armour smithing, Chain armour smithing, Plate armour smithing, Shield smithing, Jewelry smithing, Locksmithing, Beverages, Dairy, Animal taming, Channeling, Exorcism, Preaching, Weaponless fighting, Shield bashing, Taunting, Huge axe, Two handed sword, Mauls, Small maul, Medium maul, Large maul, Clubs, Huge club, Hammers, Warhammer, Polearms, Staff, Long spear, Halberd, Large wooden shield, Small metal shield, Medium metal shield, Large metal shield, Archery, Short bow, Reflex bow, Long bow, Thievery, Lockpicking, Stealing, Traps.

### 4.4 Extras: 8 skills

War machines (siege events), toys and toy making. Toy making, War machines, Catapults, Trebuchet, Ballista, Toys, Yoyo, Puppeteering.

Phase totals: slice 30, p2 49, p3 52, p4 8 (ids incl. characteristic nodes).

## 5. Full roster

Columns: id, Wurm name, our display name, parent (Wurm tree), kind, page, linked characteristics (primary first; * = inferred), phase, typical actions (real Wurm items; [verify] where from memory).

### Gathering

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `woodcutting` | Woodcutting | Woodcutting | - | gathering | woodcutting | Might, Endurance | slice (active) | Fell birch tree; Fell pine tree; Fell oak tree; Fell willow tree; Fell cedar tree; Fell maple tree; Chop up felled tree into logs; Cut down bushes (lavender, rose). *Note: Tree age (young..overaged) sets log QL cap; hatchet/axe use also trains the axe skill [verify]* |
| `forestry` | Forestry | Forestry | nature | gathering | woodcutting | Reason, Attunement | p2 | Plant a sprout; Pick sprouts (sickle); Prune a tree; Harvest apples; Harvest olives; Harvest walnuts; Tap maple sap; Plant a hedge |
| `mining` | Mining | Mining | - | gathering | mining | Might, Endurance, Reason, Resolve | slice (active) | Mine rock (rock shards); Mine iron ore; Mine copper ore; Mine tin ore; Mine zinc ore; Mine lead ore; Mine silver ore; Mine gold ore. *Note: Later veins: marble, slate, sandstone, rock salt; three original star-metals replace Wurm's moon metals* |
| `prospecting` | Prospecting | Prospecting | - | passive | mining | Reason* | p2 | Prospect a vein (reveal ore type); Analyse vein QL cap; Estimate remaining quantity; Spot a hidden rich vein. *Note: Wiki table lists no characteristic; Mind logic assumed* |
| `digging` | Digging | Digging | - | gathering | digging | Might, Endurance, Reason | p2 | Dig dirt; Dig clay; Dig sand; Dig tar; Dig peat; Dig moss; Level ground (homestead plot) |
| `fishing` | Fishing | Fishing | nature | gathering | fishing | Attunement | p2 | Catch roach; Catch perch; Catch trout; Catch pike; Catch carp; Catch catfish; Catch herring (coast); Catch tuna (deep sea, boat). *Note: Needs fishing rod/pole + line + hook, bait optional [verify]* |
| `foraging` | Foraging | Foraging | nature | gathering | foraging | Attunement | slice (active) | Forage blueberries; Forage lingonberries; Forage raspberries; Forage mushrooms; Forage cotton; Forage worms (bait); Forage rock (small stones). *Note: Slice: supplies vegetables/berries for cooking and cotton for bandages [verify]* |
| `botanizing` | Botanizing | Botanizing | nature | gathering | foraging | Attunement | p2 | Botanize mint; Botanize nettles; Botanize parsley; Botanize sage; Botanize belladonna; Botanize woad; Botanize seeds; Botanize thyme. *Note: Patch types from wiki: wildflowers, briar patch, thicket, mints, nightshades, umbellifers, vines...* |
| `archaeology` | Archaeology | Archaeology | - | gathering | archaeology | Finesse, Reason | p3 | Investigate ground with trowel; Investigate with shovel (20+); Read settlement markers; Fill a site report in the journal; Identify a fragment. *Note: Melvor also has an Archaeology expansion skill; the word is generic and Wurm's own, keep* |
| `restoration` | Restoration | Restoration | archaeology | improve | archaeology | Finesse, Reason | p3 | Identify fragment; Combine fragments; Restore an old tool; Restore a statuette; Restore a weapon or armour piece |
| `climbing` | Climbing | Climbing | - | passive | wayfaring | Might, Finesse | p3 | Climb a steep slope (unlock highland nodes); Scale a cliff route (shorter travel to an area); Hold on while carrying a load. *Note: Idle: passive that cuts travel time to mountain areas and unlocks high nodes* |
| `tracking` | Tracking | Tracking | - | passive | wayfaring | Reason, Attunement | p3 | Find tracks of a creature; Follow tracks to a rare spawn; Read how old a trail is; Locate a bounty target |
| `cartography` | Cartography | **Mapmaking** | - | production | wayfaring | Reason* | p3 | Start a survey (range pole, dioptra, papyrus sheet); Continue survey at a survey point; Paint a map at the cartography table; Stamp a map; Bind an atlas. *Note: Renamed display: Melvor frames 'Cartography' as an expansion skill; Mapmaking keeps distance* |

### Refining

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `firemaking` | Firemaking | Firemaking | - | production | firemaking | Reason | slice (active) | Make kindling from a log; Light a campfire; Light the forge; Light the oven; Light the kiln; Fuel a fire with logs; Bank the forge (keep glowing). *Note: Idle: produces 'heat-time' on a station; forge must be hot to smith (Wurm rule)* |
| `coal_making` | Coal-making | Coal-making | - | production | firemaking | Reason, Resolve | p2 | Build a charcoal pile (logs + dirt); Light the charcoal pile; Collect charcoal; Collect tar; Collect ash. *Note: Charcoal fuels hotter forges and makes steel; ash feeds lye* |
| `masonry` | Masonry | Masonry | - | production | masonry | Might, Reason | p2 | Make stone brick (shards + chisel); Build stone forge; Build stone oven; Build kiln; Build smelter; Build stone wall; Make grindstone [verify]. *Note: Stations are Projects that unlock other skills' actions* |
| `stone_cutting` | Stone cutting | Stone cutting | masonry | production | masonry | Might, Reason | p2 | Cut stone slab; Cut marble brick; Cut slate shingle; Cut sandstone brick; Carve stone keystone; Cut marble slab. *Note: [verify]* |
| `paving` | Paving | Paving | - | production | masonry | Might, Resolve | p3 | Pave with cobblestones; Pave with stone slabs; Pave with gravel; Pave with marble bricks; Pave with slate; Pave with sandstone. *Note: Idle: paved paths cut travel time between homestead stations* |
| `pottery` | Pottery | Pottery | - | production | pottery | Reason, Attunement | p2 | Shape pottery bowl; Shape pottery jar; Shape pottery flask; Shape amphora; Shape flowerpot; Shape clay shingle; Fire pottery in the kiln |
| `ropemaking` | Ropemaking | Ropemaking | - | production | fibrecraft | Reason | p2 | Make rope (rope tool + wemp fibre); Make thick rope; Make mooring rope; Make string; Make bowstring; Make fishing line [verify] |
| `papyrusmaking` | Papyrusmaking | Papyrusmaking | nature | production | fibrecraft | Might, Attunement | p3 | Press papyrus sheet from reed; Make paper sheet [verify]; Make blank map sheet [verify] |
| `thatching` | Thatching | Thatching | - | production | fibrecraft | Finesse, Reason | p3 | Bundle thatch from reed; Bundle thatch from straw; Thatch a roof; Thatch a wall; Repair a thatched roof. *Note: [verify]* |

### Crafting

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `carpentry` | Carpentry | Carpentry | - | production | carpentry | Finesse, Reason | slice (active) | Saw planks from a log; Carve shafts; Carve wooden handles; Make pegs; Make a mallet; Make a wooden beam; Make a small crate; Make a stool. *Note: Improve tools: carving knife, file, mallet, log (wiki: Tools used)* |
| `fine_carpentry` | Fine carpentry | Fine carpentry | carpentry | production | carpentry | Finesse, Reason | p2 | Make a barrel; Make a small barrel; Make a spinning wheel; Make a loom; Make a cart (wheels, axles); Make a bed; Make a wardrobe; Make a small catapult. *Note: Small catapult is a fine carpentry item per wiki* |
| `toy_making` | Toy making | Toy making | carpentry | production | carpentry | Finesse, Reason* | p4 | Make a yoyo; Make a puppet; Make a toy rocking horse [verify]; Make a wooden toy figure [verify] |
| `ship_building` | Ship building | Ship building | carpentry | production | carpentry | Finesse | p3 | Build rowing boat; Build sailboat; Build cog; Build corbita; Build knarr; Build caravel; Add hull planks / deck boards (assembly part). *Note: Ships are multi-part Projects; boats unlock coast and deep-sea fishing areas* |
| `bowyery` | Bowyery | Bowyery | carpentry | production | bowcraft | Finesse, Reason | p3 | Make unstrung short bow; Make unstrung long bow; Make unstrung reflex bow; String a bow |
| `fletching` | Fletching | Fletching | carpentry | production | bowcraft | Finesse, Reason | p3 | Carve arrow shafts; Attach fletching (feathers); Make hunting arrow; Make war arrow; Make quiver [verify]. *Note: Also a RuneScape/Melvor skill name; generic English and Wurm's own, keep* |
| `smithing` | Smithing | Smithing | - | production | smithing | Might, Finesse | slice (passive) | Trained through all 11 smithing children; Smelt ore into lumps [verify]. *Note: Parent node; its level shows in the Smithing page header* |
| `blacksmithing` | Blacksmithing | Blacksmithing | smithing | production | smithing | Might | slice (active) | Smith iron nails; Smith iron ribbon; Smith pickaxe blade; Smith shovel blade; Smith saw blade; Smith hammer head; Smith needle; Smith frying pan. *Note: Improve cycle: hammer, whetstone, pelt, water, lump; item must be glowing hot (wiki)* |
| `metallurgy` | Metallurgy | Metallurgy | smithing | production | smithing | Might, Finesse | p2 | Alloy bronze (copper + tin); Alloy brass (copper + zinc); Alloy steel (iron + charcoal); Combine lumps; Temper a lump [verify] |
| `weapon_smithing` | Weapon smithing | Weapon smithing | smithing | production | smithing | Might, Finesse* | p2 | Trained through Blades and Weapon heads smithing; Assemble weapon (head + shaft) [verify] |
| `blades_smithing` | Blades smithing | Blades smithing | weapon_smithing | production | smithing | Might, Finesse* | p2 | Smith carving knife blade; Smith butchering knife blade; Smith shortsword blade; Smith longsword blade; Smith two-handed sword blade; Smith sickle blade; Smith scythe blade |
| `weapon_heads_smithing` | Weapon heads smithing | Weapon heads smithing | weapon_smithing | production | smithing | Might, Finesse* | p2 | Smith hatchet head; Smith small axe head; Smith large axe head; Smith huge axe head; Smith maul head; Smith long spear head; Smith halberd head; Smith arrowheads |
| `armour_smithing` | Armour smithing | Armour smithing | smithing | production | smithing | Might, Finesse* | p3 | Trained through Chain, Plate and Shield smithing |
| `chain_armour_smithing` | Chain armour smithing | Chain armour smithing | armour_smithing | production | smithing | Might, Finesse* | p3 | Smith chain coif; Smith chain jacket; Smith chain sleeve; Smith chain hose; Smith chain gauntlet; Smith chain boot |
| `plate_armour_smithing` | Plate armour smithing | Plate armour smithing | armour_smithing | production | smithing | Might, Finesse* | p3 | Smith plate breastplate; Smith plate sleeve; Smith plate leggings; Smith plate gauntlet; Smith plate boot; Smith great helm; Smith basinet helm |
| `shield_smithing` | Shield smithing | Shield smithing | armour_smithing | production | smithing | Might, Finesse* | p3 | Smith small metal shield; Smith medium metal shield; Smith large metal shield. *Note: Wiki: child of Armour smithing* |
| `jewelry_smithing` | Jewelry smithing | Jewelry smithing | smithing | production | smithing | Finesse* | p3 | Smith gold ring; Smith silver ring; Smith bracelet; Smith necklace; Set a gem; Smith silver mirror; Smith a deity statuette (our own deities). *Note: Wiki table lists no characteristic; Body control assumed for fine work* |
| `locksmithing` | Locksmithing | Locksmithing | smithing | production | smithing | Might, Finesse* | p3 | Smith small padlock; Smith large padlock; Smith door lock; Smith key; Smith lock picks |
| `tailoring` | Tailoring | Tailoring | - | production | tailoring | Finesse, Reason | p2 | Trained through Cloth tailoring and Leatherworking |
| `cloth_tailoring` | Cloth tailoring | Cloth tailoring | tailoring | production | tailoring | Finesse, Reason | p2 | Spin wool into yarn (spindle / spinning wheel); Weave cloth on the loom; Cut square piece of cloth; Make string of cloth; Sew cloth shirt; Sew cloth hood; Sew cloth gloves; Sew a sack [verify]. *Note: Improve tools: needle, scissors, string of cloth, water (wiki)* |
| `leatherworking` | Leatherworking | Leatherworking | tailoring | production | tailoring | Finesse, Reason | p2 | Tan hide into leather; Make leather gloves; Make leather boots; Make leather cap; Make leather jacket; Make a saddle; Make a bridle; Make a backpack [verify] |
| `alchemy` | Alchemy | Alchemy | - | production | apothecary | Reason | p2 | Trained through Natural substances |
| `natural_substances` | Natural substances | Natural substances | alchemy | production | apothecary | Reason | p2 | Mix healing cover from herbs; Make blue dye from woad; Make red dye [verify]; Make lye from ash; Make tannin [verify]; Brew a salve [verify]. *Note: Wurm's sorcery potions are skipped; potions here are original* |
| `healing` | Healing | Healing | - | support_tool | apothecary | Reason, Attunement* | p2 | Trained through First aid |
| `first_aid` | First aid | First aid | healing | support_tool | apothecary | Reason, Attunement | p2 | Bandage with cotton; Apply healing cover to a wound; Treat a deep wound; Tend a pet's wound [verify]. *Note: Idle: auto-heal rule during combat (wounds replace HP-food)* |

### Kitchen

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `cooking` | Cooking | Cooking | - | production | cooking | Reason, Attunement | slice (passive) | Trained through its five children; Discover a recipe (container + heat + ingredient groups) |
| `hot_food_cooking` | Hot food cooking | Hot food cooking | cooking | production | cooking | Reason, Attunement | slice (active) | Fry meat in a frying pan; Fry fish; Cook meat stew in a cooking pot; Make vegetable soup; Roast vegetables; Make a casserole; Make an omelette [verify]. *Note: Slice: meat from fixed combat drops, veg/berries from Foraging; each meal gives a timed personal affinity* |
| `baking` | Baking | Baking | cooking | production | cooking | Reason, Attunement | p2 | Bake bread; Bake a pie; Bake a cake; Bake muffins; Bake cookies; Bake a pizza; Bake a pastry [verify] |
| `beverages` | Beverages | Beverages | cooking | production | cooking | Reason, Attunement | p3 | Press fruit juice (fruit press); Brew tea; Roast coffee beans; Ferment beer; Ferment cider; Ferment wine (wine barrel); Distil whisky (still); Press oil. *Note: Alcohol restores stamina mid-action; caffeine slows Rested drain (wiki)* |
| `dairy_food_making` | Dairy food making | **Dairy** | cooking | production | cooking | Reason, Attunement* | p3 | Churn butter; Make cheese; Make feta cheese; Make cream; Make bison cheese [verify] |
| `milling` | Milling | Milling | - | production | cooking | Endurance, Resolve | p2 | Grind wheat into flour; Grind barley flour; Grind rye flour; Grind oat flour; Grind corn flour; Grind rock salt into salt. *Note: Wiki: a related standalone skill, not a Cooking child; hosted on the Cooking page's Mill tab* |
| `butchering` | Butchering | Butchering | cooking | production | butchery | Might, Reason, Attunement | p2 | Butcher a corpse for meat; Take the hide/pelt; Take fat; Take bones; Take horns and teeth; Fillet fish; Fillet meat. *Note: Slice uses fixed raw drops; p2 adds the corpse queue + auto-butcher toggle* |

### Husbandry

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `farming` | Farming | Farming | nature | gathering | farming | Might, Reason, Attunement | p2 | Cultivate a plot (rake); Sow wheat; Sow barley; Sow potatoes; Sow cabbage; Sow wemp / cotton / reed; Tend a field; Harvest with scythe. *Note: Real-time growth stages; tending adds QL and yield; rot if left too long [verify]* |
| `gardening` | Gardening | Gardening | nature | gathering | farming | Attunement | p2 | Plant a rose bush; Plant a lavender bush; Plant a grape trellis; Plant a hops trellis; Plant flowers in a flowerpot; Pick rose petals; Harvest grapes |
| `animal_husbandry` | Animal husbandry | Animal husbandry | nature | gathering | ranch | Resolve, Attunement | p2 | Groom a horse (grooming brush); Groom a cow; Shear a sheep (wool); Breed two horses; Feed the herd; Collect eggs; Inspect an animal's traits. *Note: Trait count and trait-point cap scale with this skill (wiki)* |
| `milking` | Milking | Milking | nature | gathering | ranch | Attunement | p2 | Milk a cow; Milk a sheep; Milk a bison |
| `animal_taming` | Animal taming | Animal taming | nature | gathering | ranch | Resolve, Attunement | p3 | Tame a wild dog; Tame a black wolf; Tame a brown bear; Tame a mountain lion; Tame a crocodile; Lead a tamed beast to a pen. *Note: Tamed beasts fight alongside in Combat* |

### Combat

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `fighting` | Fighting | Fighting | - | combat | combat | Finesse, Quickness | slice (active) | Fight a large rat; Fight a wild boar; Fight a black wolf; Fight a brown bear; Fight a goblin; Fight a troll; Fight a huge spider. *Note: Slice: 3-4 creatures, Normal mode only, fixed raw drops* |
| `aggressive_fighting` | Aggressive fighting | **Onslaught** | fighting | combat | combat | Finesse, Quickness* | p2 | Fight in aggressive mode (more offence, less defence); Sweep special move [verify] |
| `normal_fighting` | Normal fighting | **Footwork** | fighting | combat | combat | Finesse, Quickness* | slice (passive) | Fight in normal mode |
| `defensive_fighting` | Defensive fighting | **Guard** | fighting | combat | combat | Finesse, Quickness* | p2 | Fight in defensive mode (unlocks at Fighting 15); Parry focus [verify] |
| `weaponless_fighting` | Weaponless fighting | **Bare hands** | fighting | combat | combat | Might, Finesse* | p3 | Fight bare-handed; Fight with gauntlets [verify] |
| `shield_bashing` | Shield bashing | **Shield blows** | fighting | combat | combat | - | p3 | Shield bash (stun proc); Bash to interrupt a caster creature. *Note: Wiki table lists no characteristic* |
| `taunting` | Taunting | **Goading** | fighting | combat | combat | Quickness | p3 | Taunt a creature off your pet; Taunt a pack leader |
| `axes` | Axes | Axes | - | combat | arms | Might | slice (passive) | Trained by fighting with any weapon of this group; Spar with a training doll [verify]. *Note: Wiki: axes are the only tool that can chop up felled trees* |
| `hatchet` | Hatchet | Hatchet | axes | combat | arms | Might* | slice (passive) | Fight with a hatchet; Fell trees with a hatchet (woodcutting tool use) [verify]. *Note: Slice starter tool-weapon: trains on every tree felled and every swing* |
| `small_axe` | Small Axe | **Hand axe** | axes | combat | arms | Might* | p2 | Fight with a small axe |
| `large_axe` | Large axe | **Broadaxe** | axes | combat | arms | Might* | p2 | Fight with a large axe; Fell trees faster with a large axe [verify] |
| `huge_axe` | Huge axe | **Greataxe** | axes | combat | arms | Might* | p3 | Fight with a huge axe |
| `swords` | Swords | Swords | - | combat | arms | Finesse | slice (passive) | Trained by fighting with any weapon of this group; Spar with a training doll [verify] |
| `shortsword` | Shortsword | Shortsword | swords | combat | arms | Finesse* | slice (passive) | Fight with a shortsword |
| `longsword` | Longsword | Longsword | swords | combat | arms | Finesse* | p2 | Fight with a longsword |
| `two_handed_sword` | Two handed sword | **Greatsword** | swords | combat | arms | Finesse* | p3 | Fight with a two-handed sword |
| `mauls` | Mauls | Mauls | - | combat | arms | Might | p3 | Trained by fighting with any weapon of this group; Spar with a training doll [verify] |
| `small_maul` | Small maul | **Bludgeon** | mauls | combat | arms | Might* | p3 | Fight with a small maul |
| `medium_maul` | Medium maul | **Maul** | mauls | combat | arms | Might* | p3 | Fight with a medium maul |
| `large_maul` | Large maul | **Sledge** | mauls | combat | arms | Might* | p3 | Fight with a large maul; Crush rock shards to gravel [verify] |
| `clubs` | Clubs | Clubs | - | combat | arms | Might | p3 | Trained by fighting with any weapon of this group; Spar with a training doll [verify] |
| `huge_club` | Huge club | **Cudgel** | clubs | combat | arms | Might* | p3 | Fight with a huge club (giant-sized) |
| `hammers` | Hammers | Hammers | - | combat | arms | Might | p3 | Trained by fighting with any weapon of this group; Spar with a training doll [verify] |
| `warhammer` | Warhammer | Warhammer | hammers | combat | arms | Might* | p3 | Fight with a warhammer |
| `polearms` | Polearms | Polearms | - | combat | arms | Might | p3 | Trained by fighting with any weapon of this group; Spar with a training doll [verify] |
| `staff` | Staff | Staff | polearms | combat | arms | Might* | p3 | Fight with a staff |
| `long_spear` | Long spear | **Pike** | polearms | combat | arms | Might* | p3 | Fight with a long spear |
| `halberd` | Halberd | Halberd | polearms | combat | arms | Might* | p3 | Fight with a halberd |
| `knives` | Knives | Knives | - | support_tool | arms | Finesse, Reason | slice (passive) | Trained by using carving and butchering knives as tools or weapons |
| `carving_knife` | Carving knife | Carving knife | knives | support_tool | arms | Reason, Finesse | slice (passive) | Carve shafts and handles (carpentry tool use); Improve wooden items; Make kindling; Fight with a carving knife. *Note: Blade QL caps product QL (wiki)* |
| `butchering_knife` | Butchering knife | **Skinning knife** | knives | support_tool | arms | Might, Reason, Attunement | p2 | Butcher corpses (tool use); Fillet fish and meat; Fight with a butchering knife |
| `shields` | Shields | Shields | - | combat | arms | Finesse, Quickness | slice (passive) | Trained by blocking with any shield |
| `small_wooden_shield` | Small wooden shield | **Wooden buckler** | shields | combat | arms | Finesse, Quickness* | slice (passive) | Block with a small wooden shield; Bash with a small wooden shield |
| `medium_wooden_shield` | Medium wooden shield | **Round shield** | shields | combat | arms | Finesse, Quickness* | p2 | Block with a medium wooden shield; Bash with a medium wooden shield |
| `large_wooden_shield` | Large wooden shield | **Tall shield** | shields | combat | arms | Finesse, Quickness* | p3 | Block with a large wooden shield; Bash with a large wooden shield |
| `small_metal_shield` | Small metal shield | **Iron buckler** | shields | combat | arms | Finesse, Quickness* | p3 | Block with a small metal shield; Bash with a small metal shield |
| `medium_metal_shield` | Medium metal shield | **Heater shield** | shields | combat | arms | Finesse, Quickness* | p3 | Block with a medium metal shield; Bash with a medium metal shield |
| `large_metal_shield` | Large metal shield | **Tower shield** | shields | combat | arms | Finesse, Quickness* | p3 | Block with a large metal shield; Bash with a large metal shield |
| `archery` | Archery | Archery | - | combat | archery | Finesse | p3 | Shoot an archery target; Hunt deer; Shoot creatures from range before melee; Recover arrows [verify]. *Note: +1% damage per Body strength point (wiki)* |
| `short_bow` | Short bow | Short bow | archery | combat | archery | Finesse* | p3 | Shoot with a short bow; Practise on the archery target |
| `reflex_bow` | Reflex bow | Reflex bow | archery | combat | archery | Finesse* | p3 | Shoot with a reflex bow; Practise on the archery target. *Note: Reflex bow was 'Medium bow' in older versions* |
| `long_bow` | Long bow | Long bow | archery | combat | archery | Finesse* | p3 | Shoot with a long bow; Practise on the archery target |
| `thievery` | Thievery | Thievery | - | support_tool | thievery | Finesse, Reason* | p3 | Trained through Lockpicking, Stealing, Traps |
| `lockpicking` | Lockpicking | Lockpicking | thievery | support_tool | thievery | Finesse, Reason | p3 | Pick a found chest's lock; Pick a padlock; Pick a door lock. *Note: Gains only on success (wurm-to-idle.md)* |
| `stealing` | Stealing | Stealing | thievery | support_tool | thievery | Finesse, Reason* | p3 | Lift a purse at the fair; Steal from a merchant stall; Steal from a raider camp. *Note: Needs 15 Finesse here (theirs: 20.5 Body control, wiki); idle: risk of a fine/cooldown* |
| `traps` | Traps | Traps | thievery | passive | thievery | Finesse, Reason* | p3 | Set a rope trap; Set a net trap; Set a spike trap; Check the trap line; Disarm a trap. *Note: Idle: passive trap line catches small game on a timer [verify]* |
| `war_machines` | War machines | War machines | - | combat | siege | Reason | p4 | Trained through Catapults, Trebuchet, Ballista |
| `catapults` | Catapults | Catapults | war_machines | combat | siege | Reason* | p4 | Load a catapult; Winch a catapult; Fire at a palisade |
| `trebuchet` | Trebuchet | Trebuchet | war_machines | combat | siege | Reason* | p4 | Load a trebuchet; Fire at a stone wall |
| `ballista` | Ballista | Ballista | war_machines | combat | siege | Reason* | p4 | Load a ballista dart; Fire at a large creature. *Note: Not in the wiki skill table; remembered from later Wurm [verify]* |

### Faith

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `religion` | Religion | Religion | - | religion | shrine | Resolve, Attunement* | p2 | Trained through Prayer, Channeling, Exorcism, Preaching |
| `prayer` | Prayer | Prayer | religion | religion | shrine | Resolve, Attunement | p2 | Pray at an altar; Pray in the open; Sacrifice items at an altar; Bless a statuette [verify]. *Note: Wiki table names it 'Praying'* |
| `channeling` | Channeling | Channeling | religion | religion | shrine | Resolve, Attunement | p3 | Cast Haste on a tool; Cast Insight on a tool; Cast Edge on a weapon; Cast Ward on armour; Cast Plenty on food; Link favor with another priest [verify]. *Note: Enchant family names are our placeholders (wurm-to-idle.md 10.2); none are Wurm spell names* |
| `exorcism` | Exorcism | Exorcism | religion | religion | shrine | Resolve, Attunement | p3 | Dispel an enchantment [verify]; Cleanse tainted ground [verify]; Banish a restless spirit [verify]. *Note: Wurm's exact use is unclear in our sources* |
| `preaching` | Preaching | Preaching | religion | religion | shrine | Resolve* | p3 | Hold a sermon at an altar; Listen to a sermon (faith bonus) [verify]. *Note: Not in the wiki skill table; remembered from older Wurm [verify]* |
| `meditating` | Meditating | **Meditation** | nature | passive | meditation | Attunement | p2 | Meditate on a meditation rug; Meditate at a quiet spot; Answer a path question; Use a path ability. *Note: Five original paths replace Love/Hate/Knowledge/Power/Insanity* |

### Character

| Id | Wurm | Ours | Parent | Kind | Page | Chars | Phase | Typical actions |
|---|---|---|---|---|---|---|---|---|
| `body` | Body | **Brawn** | - | characteristic | character | - | slice (passive) | Derived: shown as the average of its three characteristics (no direct gain). *Note: Wurm lists Body/Mind/Soul as parent nodes; we derive, not train, them* |
| `mind` | Mind | **Craft** | - | characteristic | character | - | slice (passive) | Derived: average of Finesse, Reason and Quickness |
| `soul` | Soul | **Spirit** | - | characteristic | character | - | slice (passive) | Derived: average of Resolve and Attunement |
| `body_strength` | Body strength | **Might** | body | characteristic | character | Might | slice (passive) | Rises slowly (share of every linked skill's gain); starts at 10, our own number |
| `body_stamina` | Body stamina | **Endurance** | body | characteristic | character | Endurance | slice (passive) | Rises slowly (share of every linked skill's gain); starts at 10, our own number |
| `body_control` | Body control | **Finesse** | body | characteristic | character | Finesse | slice (passive) | Rises slowly (share of every linked skill's gain); starts at 10, our own number |
| `mind_logic` | Mind logic | **Reason** | mind | characteristic | character | Reason | slice (passive) | Rises slowly (share of every linked skill's gain); starts at 10, our own number |
| `mind_speed` | Mind speed | **Quickness** | mind | characteristic | character | Quickness | slice (passive) | Rises slowly (share of every linked skill's gain); starts at 10, our own number |
| `soul_strength` | Soul strength | **Resolve** | soul | characteristic | character | Resolve | slice (passive) | Rises slowly (share of every linked skill's gain); starts at 10, our own number |
| `soul_depth` | Soul depth | **Attunement** | soul | characteristic | character | Attunement | slice (passive) | Rises slowly (share of every linked skill's gain); starts at 10, our own number |
| `nature` | Nature | Nature | - | gathering | character | Attunement* | slice (passive) | Trained through its 11 children (farming, fishing, foraging, forestry, husbandry...). *Note: Parent spans many pages; lives in Character > Skill tree, shown in each child's header* |
| `misc_items` | Miscellaneous items | **Tools** | - | support_tool | tools | Reason* | slice (passive) | Trained by every tool skill below. *Note: Display renamed for clarity* |
| `hammer` | Hammer | Hammer | misc_items | support_tool | tools | Might* | slice (passive) | Hammer metal on the anvil (smithing use); Improve a hammered item; Drive nails / pegs. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `pickaxe` | Pickaxe | Pickaxe | misc_items | support_tool | tools | Might* | slice (passive) | Mine rock and ore (mining use); Tunnel a new vein [verify]. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `saw` | Saw | Saw | misc_items | support_tool | tools | Might* | slice (passive) | Saw planks (carpentry use); Saw beams. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `shovel` | Shovel | Shovel | misc_items | support_tool | tools | Might* | p2 | Dig (digging use); Investigate ground (archaeology 20+). *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `rake` | Rake | Rake | misc_items | support_tool | tools | Might* | p2 | Cultivate a plot; Tend a field. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `scythe` | Scythe | Scythe | misc_items | support_tool | tools | Might* | p2 | Harvest grain; Mow grass for hay. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `sickle` | Sickle | Sickle | misc_items | support_tool | tools | Might* | p2 | Pick sprouts; Prune trees; Cut herbs. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `stone_chisel` | Stone chisel | Stone chisel | misc_items | support_tool | tools | Might, Reason* | p2 | Chisel stone bricks; Cut slabs; Improve stone items. *Note: Tool skill: gains whenever the tool is used, adds to that action's effective skill* |
| `repairing` | Repairing | Repairing | misc_items | improve | tools | Reason | p2 | Repair a damaged tool; Repair weapon; Repair armour; Repair a station; Queue: repair all above X damage. *Note: Idle: free timed action that removes damage; small QL cost as a sink (design choice)* |
| `toys` | Toys | Toys | - | passive | pastimes | Finesse* | p4 | Trained through Yoyo and Puppeteering |
| `yoyo` | Yoyo | Yoyo | toys | passive | pastimes | Finesse* | p4 | Play with a yoyo; Do a yoyo trick |
| `puppeteering` | Puppeteering | Puppeteering | toys | passive | pastimes | Finesse, Quickness* | p4 | Put on a puppet show; Make a puppet speak |

## 6. Open points

- [verify] Preaching and Ballista are not in the wiki skill table (remembered from Wurm). Kept as ids; cut if Wurmpedia shows them removed.
- [verify] Which skill smelting trains (Smithing parent or none) and what Exorcism trains on.
- [verify] Wurm's practice-doll training cap for weapon skills (the Arms page's training doll).
- Tool skills Hammer/Saw/Pickaxe etc. have no wiki characteristic row; Body strength assumed.
- Knives is both a weapon group and the home of two tool skills; kept on Arms with kind support_tool.
- Product decision: Archaeology overlaps a Melvor expansion skill name; kept because it is Wurm's own and generic. Swap for 'Delving' if the art direction wants more distance.
