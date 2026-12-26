#!/usr/bin/env bash
# Draws every page and state of the game to a folder of pictures, to look
# at a change to the skin or a page all at once:
#
#   bash scripts/gallery.sh <folder> [name...]
#
# With names, only those pictures (`bank`, `combat-fighting`...). Each is
# one `cargo shuyi frame-png` from a new game: the title's Confirm, the
# tools' debug channels of `crates/game/src/shell/cheats.rs`, a wait.
#
# The pictures show the bought art, so they never go in this repository:
# the script refuses a folder inside it (AGENTS.md, The private files).
set -euo pipefail

if [ $# -lt 1 ]; then
    echo "usage: bash scripts/gallery.sh <folder outside the repository> [name...]" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/.." && pwd -P)
mkdir -p "$1"
out=$(cd "$1" && pwd -P)
shift
top=$(git -C "$out" rev-parse --show-toplevel 2>/dev/null || true)
if [ -n "$top" ] && [ "$(git -C "$out" config --get remote.origin.url)" = \
    "$(git -C "$root" config --get remote.origin.url)" ]; then
    echo "gallery: $out is in the public repository; pictures of the game never go there" >&2
    exit 2
fi
command -v cygpath >/dev/null && out=$(cygpath -m "$out")

# name | debug channels, comma-separated | seconds to wait (33 at most in
# one wait: more, parted by spaces)
shots='
title||2
guide||0.5
guide-done|click_card_0|1
guide-away|click_guide_1|0.5
settings-guide|click_guide_1__guide_0|0.5
woodcutting||0.2
woodcutting-running|click_card_0|9
kit|look_kit|0.5
motions-gathering|look_work_0|1
motions-more|look_work_1|1
motions-tall|look_work_2|1
motions-bench|look_work_3|1
motions-kinds-0|look_work_5|1
motions-kinds-1|look_work_6|1
motions-kinds-2|look_work_7|1
motions-kinds-3|look_work_8|1
hover-card|look_over_card_1|0.2
hover-row|look_over_sidebar_3|0.2
locked-roads|click_sidebar_roadbuilding|0.2
locked-masonry|click_sidebar_11__sidebar_masonry|0.2
locked-firemaking|click_sidebar_11__sidebar_firemaking|0.2
locked-tailoring|click_sidebar_tailoring|0.2
locked-bowcraft|click_sidebar_bowcraft,look_over_sidebar_14|0.2
locked-butchery|click_sidebar_butchery|0.2
locked-alchemy|click_sidebar_alchemy|0.2
locked-archery|click_sidebar_archery|0.2
locked-ranch|click_sidebar_21__sidebar_ranch|0.2
locked-farming|click_sidebar_21__sidebar_farming|0.2
locked-homestead|click_sidebar_homestead|0.2
locked-collection|click_card_0__sidebar_collection|3
locked-seed-stall|click_sidebar_shop__tab_2|0.2
sidebar-foot|click_sidebar_21__sidebar_11__scroll_1__scroll_1__scroll_1__scroll_1__scroll_1__scroll_1__scroll_1__scroll_1|0.2
sidebar-folded|cheat_farm,click_card_0__sidebar_12__sidebar_4|1
sidebar-late|cheat_ranch_full,cheat_roads_half,cheat_skill_50,cheat_pets_some,click_sidebar_ranch__sidebar_4|0.5
held-button|look_held_header_1|0.2
woodcutting-gain|click_card_0|5.6
woodcutting-new|cheat_kit_slice,cheat_skill_50,click_sidebar_woodcutting|0.2
woodcutting-new-low|cheat_kit_slice,cheat_skill_50,click_sidebar_woodcutting__scroll_4__scroll_4__scroll_4__scroll_4|0.2
woodland|cheat_skill_50,click_sidebar_woodcutting__tab_1|0.2
woodland-running|cheat_skill_50,click_sidebar_woodcutting__tab_1__card_1|3
grove-fresh|click_sidebar_woodcutting__tab_2|0.2
grove|cheat_grove,click_sidebar_woodcutting__tab_2|0.2
grove-running|cheat_grove,click_card_0__sidebar_woodcutting__tab_2__grove_200|3
grove-choosing|cheat_grove,click_sidebar_woodcutting__tab_2__grove_2|0.2
grove-choosing-fresh|click_sidebar_woodcutting__tab_2__grove_0|0.2
mining|click_sidebar_mining|0.2
ranch-widen|cheat_ranch,click_sidebar_ranch__ranch_100|0.2
farming-fresh|cheat_skill_50,click_sidebar_farming|0.2
farming|cheat_farm,click_sidebar_farming__slot_1|0.2
farming-ripe|cheat_farm,click_sidebar_farming__slot_0|0.2
farming-choosing|cheat_farm,click_sidebar_farming__slot_4__button_20|0.2
farming-rotation|cheat_farm,click_sidebar_farming__slot_5|0.2
farming-rotation-choosing|cheat_farm,click_sidebar_farming__slot_5__button_22|0.2
farming-all|cheat_farm,click_sidebar_farming__slot_5__button_20__recipe_3__button_3|0.2
farming-planned|cheat_farm,click_sidebar_farming__slot_1__button_9__button_3|0.2
farming-summer|cheat_summer,cheat_farm,click_sidebar_farming__slot_5|0.2
farming-fall|cheat_fall,cheat_farm,click_sidebar_farming__slot_5|0.2
farming-fall-choosing|cheat_fall,cheat_farm,click_sidebar_farming__slot_3__button_20|0.2
farming-winter|cheat_winter,cheat_farm,click_sidebar_farming__slot_3|0.2
farming-winter-garden|cheat_winter,cheat_farm,click_sidebar_farming__tab_1__slot_1|0.2
farming-running|cheat_farm,click_card_0__sidebar_farming__slot_0__button_0|3
farming-soil|cheat_farm,click_sidebar_farming__button_8__button_1|30 30 30 30 30
farming-short|cheat_farm,cheat_farm_short,click_sidebar_farming__slot_1|0.2
farming-short-ripe|cheat_farm,cheat_farm_short,click_sidebar_farming__slot_0|0.2
farming-new|cheat_farm,click_sidebar_farming__slot_6|0.2
farming-garden|cheat_farm,click_sidebar_farming__tab_1__slot_1|0.2
farming-garden-choosing|cheat_skill_50,click_sidebar_farming__tab_1__button_2|0.2
farming-away|cheat_farm,click_card_0,cheat_away_1h|0.8
farming-seed|cheat_skill_50,click_sidebar_farming__slot_1|0.2
farming-shop|cheat_farm,click_sidebar_shop__tab_2|0.2
mining-blow|click_sidebar_mining__card_0|2.45
mining-running|click_sidebar_mining__card_0|3
mining-veins|cheat_skill_50,cheat_veins,click_sidebar_mining|0.2
mining-vein|cheat_skill_50,cheat_veins,click_sidebar_mining__card_1|2
mining-off|cheat_skill_50,cheat_veins,click_sidebar_mining__button_90__button_103__card_0|2
mining-found|click_sidebar_mining__card_0|16.15
mining-away|cheat_skill_50,cheat_veins,click_sidebar_mining__card_0,cheat_away_1h|0.8
prospect|cheat_skill_50,cheat_veins,click_sidebar_mining__tab_1|0.2
prospect-fresh|click_sidebar_mining__tab_1|0.2
treasure|cheat_skill_50,cheat_treasure,click_sidebar_digging__tab_1|0.2
treasure-opened|cheat_skill_50,cheat_treasure,click_sidebar_digging__tab_1__button_12|0.6
treasure-empty|click_sidebar_digging__tab_1|0.2
foraging|click_sidebar_foraging|0.2
foraging-finds|cheat_skill_50,click_sidebar_foraging,look_over_card_1|0.2
foraging-plants|cheat_skill_50,click_sidebar_foraging__tab_1|0.2
foraging-running|click_sidebar_foraging__card_0|3
digging|click_sidebar_digging|0.2
digging-finds|cheat_skill_50,click_sidebar_digging,look_over_card_3|0.2
digging-running|click_sidebar_digging__card_0|3
fishing|click_sidebar_fishing|0.2
roads|cheat_roads,click_sidebar_roadbuilding|0.2
roads-running|cheat_roads,click_sidebar_roadbuilding__road_100|14
roads-far|cheat_roads,click_sidebar_roadbuilding__road_4|0.2
roads-empty|cheat_roads,cheat_roads_none,click_sidebar_roadbuilding|0.2
roads-half|cheat_roads_half,click_sidebar_roadbuilding|0.2
roads-half-running|cheat_roads_half,click_sidebar_roadbuilding__road_1__road_100|9
roads-all|cheat_roads_all,click_sidebar_roadbuilding|0.2
roads-trader|cheat_roads_half,click_sidebar_roadbuilding__road_5|0.2
roads-stone|cheat_roads_half,click_sidebar_roadbuilding__road_0|0.2
roads-pick|cheat_roads_half,click_sidebar_roadbuilding__road_1__button_90|0.2
roads-yard|cheat_roads_half,click_sidebar_roadbuilding__tab_1|0.2
roads-yard-running|cheat_roads_half,click_sidebar_roadbuilding__tab_1__button_0|3
roads-tag|cheat_roads_half|0.2
roads-tag-mine|cheat_roads_all,click_sidebar_mining|0.2
roads-tag-forage|cheat_roads_all,click_sidebar_foraging|0.2
roads-shop|cheat_roads_all,click_sidebar_shop|0.2
roads-away|cheat_roads_half,click_sidebar_roadbuilding__road_1__road_100,cheat_away_1h|3
roads-toast|cheat_roads_half,click_sidebar_roadbuilding__road_3__road_100|30 30 30 30 30 30 30 30 30 30
fishing-finds|cheat_skill_50,cheat_kit_slice,click_sidebar_fishing,look_over_card_3|0.2
fishing-boats|cheat_skill_50,click_sidebar_fishing__scroll_4__scroll_4__scroll_4__scroll_4|0.2
foraging-boats|cheat_skill_50,click_sidebar_foraging__scroll_4__scroll_4__scroll_4__scroll_4|0.2
fishing-running|click_sidebar_fishing__card_0|3
homestead-new|cheat_homestead_new,click_sidebar_homestead|1.5
homestead-fresh|cheat_skill_50,click_sidebar_homestead|1.5
homestead|cheat_skill_50,cheat_homestead,click_sidebar_homestead|1.5
homestead-rises|cheat_skill_50,cheat_homestead,click_sidebar_homestead|0.4
homestead-forge|cheat_skill_50,cheat_homestead,click_sidebar_homestead__recipe_1__home_12|1.5
homestead-building|cheat_skill_50,cheat_homestead,click_sidebar_homestead__recipe_1__home_0|6
homestead-kiln|cheat_skill_50,cheat_homestead,click_sidebar_pottery__tab_1__button_0__sidebar_homestead__recipe_5|2
homestead-away|cheat_skill_50,cheat_homestead,click_sidebar_pottery__tab_1__recipe_1__button_0,cheat_no_room,cheat_away_1h|3 1
homestead-all|cheat_skill_50,cheat_homestead_all,click_sidebar_homestead|1.5
homestead-lit|cheat_skill_50,cheat_homestead_all,cheat_homestead_lit,click_sidebar_homestead__recipe_1__home_3|2
homestead-loads|cheat_skill_50,cheat_homestead_all,cheat_homestead_lit,click_sidebar_homestead__recipe_2|1.5
homestead-winter|cheat_skill_50,cheat_homestead_all,cheat_homestead_lit,cheat_pets_some,cheat_winter,click_sidebar_homestead__recipe_2|7
homestead-over|cheat_skill_50,cheat_homestead_all,click_sidebar_homestead,look_over_yard_2|1.5
homestead-ranch|cheat_skill_50,cheat_ranch,click_sidebar_homestead|7
homestead-boats|cheat_skill_50,cheat_homestead,click_sidebar_homestead__yard_12|1.5
homestead-top|cheat_skill_50,cheat_homestead_top,click_sidebar_homestead__recipe_4|1.5
pottery-fresh|cheat_skill_50,click_sidebar_pottery|0.2
pottery|cheat_skill_50,cheat_kit_slice,cheat_homestead,click_sidebar_pottery__recipe_3__button_0|3
pottery-fire|cheat_skill_50,cheat_homestead,click_sidebar_pottery__tab_1|0.2
pottery-firing|cheat_skill_50,cheat_homestead,click_sidebar_pottery__tab_1__button_0|2
pottery-full|cheat_skill_50,cheat_homestead,click_sidebar_pottery__tab_1__button_0__recipe_3|2
masonry-stations|cheat_skill_50,cheat_homestead,click_sidebar_masonry|0.2
masonry|cheat_skill_50,cheat_homestead,click_sidebar_masonry__tab_1__recipe_1|0.2
stone-cutting|cheat_skill_50,cheat_homestead,cheat_kit_slice,click_sidebar_masonry__tab_2__button_0|2
firemaking|cheat_skill_50,cheat_kit_slice,cheat_homestead,click_sidebar_firemaking__button_0|2
charcoal|cheat_skill_50,cheat_kit_slice,cheat_homestead,click_sidebar_firemaking__tab_1__recipe_1|0.2
cooking|cheat_kit_slice,cheat_skill_50,click_sidebar_cooking__recipe_6|0.2
cooking-fresh|click_sidebar_cooking|0.2
cooking-drinks|cheat_kit_slice,cheat_skill_50,click_sidebar_cooking__tab_2__recipe_12|0.2
cooking-all|cheat_kit_slice,cheat_skill_50,cheat_hoard,click_sidebar_cooking|0.2
cooking-honey|cheat_kit_slice,cheat_skill_50,cheat_hoard,click_sidebar_cooking__type_honey|0.2
cooking-mill|cheat_kit_slice,cheat_skill_50,click_sidebar_cooking__tab_4|0.2
cooking-baking|cheat_kit_slice,cheat_skill_50,click_sidebar_cooking__tab_1__recipe_4|0.2
cooking-found|cheat_ingredients,cheat_skill_50,cheat_find_all,click_sidebar_cooking|0.2
discover-fresh|click_sidebar_cooking__tab_5|0.2
discover|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5|0.2
discover-hint|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__slot_10|0.2
discover-any|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_onion__slot_0|0.2
discover-new|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_trout__slot_0__button_11__button_12__button_13|0.2
discover-cooking|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_trout__slot_0__button_11__button_12__button_13__button_0|3
discover-learned|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_trout__slot_0__button_11__button_12__button_13__button_0|14
discover-hard|cheat_ingredients,click_sidebar_cooking__tab_5__type_saffron__slot_0__button_11__button_12__button_13__button_14|0.2
discover-lacks|click_sidebar_shop__offer_1__modal_4__sidebar_cooking__tab_5__slot_0|0.2
discover-known|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_meat__slot_0__button_22|0.2
discover-auto|cheat_ingredients,click_sidebar_cooking__tab_5__type_meat__slot_0|0.2
discover-back|cheat_ingredients,cheat_skill_50,click_card_0__sidebar_cooking__tab_5__type_trout__slot_0__button_11__button_12__button_13__button_0|3
discover-back-done|cheat_ingredients,cheat_skill_50,click_card_0__sidebar_cooking__tab_5__type_trout__slot_0__button_11__button_12__button_13__button_0|8
discover-short|click_sidebar_shop__offer_1__modal_4__sidebar_shop__offer_2__modal_4__sidebar_cooking__tab_5__slot_0|0.2
discover-no-pan|cheat_sell_tools,click_sidebar_cooking__tab_5|0.2
discover-long-name|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_heather__slot_1|0.2
discover-elsewhere|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_mussel__slot_0__button_23|0.2
discover-search|cheat_ingredients,cheat_skill_50,click_sidebar_cooking__tab_5__type_herb,look_over_slot_2|0.2
discover-all|cheat_ingredients,cheat_skill_50,cheat_find_all,click_sidebar_cooking__tab_5|0.2
long|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking|0.2
long-fresh|cheat_long_list,click_sidebar_cooking|0.2
long-many|cheat_long_list,cheat_skill_50,click_sidebar_cooking__type_feast__recipe_0|0.2
long-four|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__type_omelette__recipe_1|0.2
long-locked|cheat_long_list,click_sidebar_cooking__recipe_3|0.2
long-can-make|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_51|0.2
long-order|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_52|0.2
long-by-protein|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_52__modal_3|0.2
long-nourishing|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_52__modal_1|0.2
long-locked-protein|cheat_long_list,click_sidebar_cooking__button_52__modal_3|0.2
long-kinds|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_53|0.2
long-one-kind|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_53__modal_2|0.2
long-search|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__type_onion|0.2
long-hint|cheat_long_list,click_sidebar_cooking,look_over_recipe_7|0.2
long-typing|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_50|0.2
long-no-match|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__type_pizza|0.2
long-running|cheat_long_list,cheat_skill_50,cheat_hoard,click_sidebar_cooking__button_0|3
smithing-forge|click_sidebar_smithing__tab_1|0.2
smithing-metals|cheat_skill_50,cheat_hoard,click_sidebar_smithing__recipe_9|0.2
smithing-tools|cheat_skill_50,cheat_hoard,click_sidebar_smithing__tab_tools__recipe_6|0.2
smithing-tools-new|click_sidebar_smithing__tab_tools|0.2
smithing-tools-steel|cheat_skill_50,cheat_hoard,click_sidebar_smithing__tab_tools__type_steel__recipe_4|0.2
smithing-tools-long|cheat_skill_50,cheat_hoard,click_sidebar_smithing__tab_tools__type_black__recipe_3|0.2
smithing-weapons|cheat_skill_50,cheat_hoard,click_sidebar_smithing__tab_weapons__recipe_6|0.2
smithing-weapons-new|click_sidebar_smithing__tab_weapons|0.2
smithing-armour|cheat_skill_50,cheat_hoard,click_sidebar_smithing__tab_armour__recipe_4|0.2
smithing-jewelry|cheat_skill_50,cheat_hoard,click_sidebar_smithing__tab_jewelry__recipe_4|0.2
smithing-jewelry-running|cheat_skill_50,cheat_kit_slice,click_sidebar_smithing__tab_jewelry__recipe_1__button_0|3
upgrade-trades|cheat_goods,cheat_skill_50,cheat_gear,click_sidebar_smithing__tab_improve__recipe_4|0.2
gear|cheat_gear,click_sidebar_gear__slot_0__recipe_0__slot_1__recipe_0__slot_2__recipe_0__slot_3__recipe_0__slot_4__recipe_0__slot_5__recipe_0__slot_6__recipe_0__slot_7__recipe_0__slot_8__recipe_0__slot_11__recipe_0__slot_10__recipe_0|0.8
gear-empty|cheat_gear,click_sidebar_gear__slot_1|0.2
gear-shield|cheat_gear,click_sidebar_gear__slot_0__recipe_0__slot_1__recipe_0__slot_2__recipe_0__slot_3__recipe_0__slot_4__recipe_0__slot_5__recipe_0__slot_6__recipe_0__slot_7__recipe_0__slot_8__recipe_0__slot_11__recipe_0__slot_10__recipe_0__slot_11|0.8
gear-ring|cheat_gear,click_sidebar_gear__slot_0__recipe_0__slot_1__recipe_0__slot_2__recipe_0__slot_3__recipe_0__slot_4__recipe_0__slot_5__recipe_0__slot_6__recipe_0__slot_7__recipe_0__slot_8__recipe_0__slot_11__recipe_0__slot_10__recipe_0__slot_7|0.8
combat-dressed|cheat_skill_50,cheat_gear,click_sidebar_gear__slot_0__recipe_0__slot_1__recipe_0__slot_2__recipe_0__slot_3__recipe_0__slot_4__recipe_0__slot_5__recipe_0__slot_6__recipe_0__slot_7__recipe_0__slot_8__recipe_0__slot_11__recipe_0__slot_10__recipe_0__sidebar_combat__creature_0|7
bank-ring|cheat_gear,click_sidebar_bank__type_ring__slot_1|0.2
upgrade|cheat_goods,cheat_skill_50,cheat_worn,click_sidebar_smithing__tab_improve__recipe_5|0.2
upgrade-fresh|click_sidebar_smithing__tab_improve|0.2
upgrade-low|cheat_low,click_sidebar_smithing__tab_improve|0.2
upgrade-half|cheat_low,click_sidebar_smithing__tab_improve__button_0|30 30 30 30 30 30 30 30 30 30
upgrade-running|cheat_goods,cheat_skill_50,click_sidebar_smithing__tab_improve__button_0|24
upgrade-steps|cheat_goods,cheat_skill_50,look_work_4|0.5
upgrade-steps-later|cheat_goods,cheat_skill_50,look_work_4|1.05
upgrade-worn|cheat_goods,cheat_skill_50,cheat_worn,click_sidebar_smithing__tab_improve__recipe_6|0.2
upgrade-worn-new|cheat_goods,cheat_worn,click_sidebar_smithing__tab_improve__recipe_6|0.2
upgrade-restoring|cheat_goods,cheat_worn,click_sidebar_smithing__tab_improve__recipe_6__button_0|2
upgrade-crude|cheat_sell_tools,click_sidebar_shop__offer_0__modal_4__sidebar_smithing__tab_improve__recipe_0|0.2
upgrade-away|cheat_goods,cheat_skill_50,cheat_worn,click_sidebar_smithing__tab_improve__recipe_6__button_0,cheat_away_1h|0.8
upgrade-wood|cheat_goods,cheat_skill_50,click_sidebar_carpentry__tab_improve__button_10|0.2
tools-worn|cheat_goods,cheat_worn,click_sidebar_tools|0.2
tools-worn-pickaxe|cheat_goods,cheat_worn,click_sidebar_tools__recipe_1|0.2
bank-worn|cheat_worn,click_sidebar_bank__tab_2__slot_9|0.2
bank-worn-sword|cheat_goods,cheat_worn,click_sidebar_bank__tab_3__slot_1|0.2
pantry|cheat_kit_slice,click_sidebar_pantry|0.2
pantry-empty|click_sidebar_pantry|0.2
pantry-few|click_sidebar_foraging__card_0__sidebar_pantry|30
pantry-full|cheat_hoard,click_sidebar_pantry|0.2
pantry-dishes|cheat_hoard,click_sidebar_pantry__tab_1__slot_3|0.2
pantry-drinks|cheat_hoard,click_sidebar_pantry__tab_2__slot_3|0.2
pantry-ingredient|cheat_hoard,click_sidebar_pantry__tab_3__slot_3|0.2
pantry-search|cheat_hoard,click_sidebar_pantry__type_berry|0.2
pantry-no-match|cheat_hoard,click_sidebar_pantry__type_pizza|0.2
pantry-item-menu|cheat_hoard,click_sidebar_pantry__right_slot_2|0.2
pantry-feast|cheat_feast,click_sidebar_pantry__tab_1__slot_0|0.2
rested|cheat_feast,cheat_rested,click_sidebar_pantry__tab_1__slot_0__button_5__sidebar_mining__card_0,look_over_header_5|2
feasting|cheat_feast,click_sidebar_pantry__tab_1__slot_0__button_5__sidebar_woodcutting,look_over_header_4|0.4
eating|cheat_hoard,click_sidebar_pantry__tab_1__slot_3__button_5__sidebar_woodcutting__card_0,look_over_header_4|2
carpentry|cheat_kit_slice,click_sidebar_carpentry|0.2
carpentry-running|cheat_kit_slice,click_sidebar_carpentry__recipe_1__button_0|3
carpentry-stopped|click_sidebar_carpentry__recipe_0__button_0|30 30
carpentry-shed|cheat_kit_slice,cheat_skill_50,click_sidebar_carpentry__type_shed__recipe_0__button_0|30 30 30
carpentry-all|cheat_kit_slice,cheat_skill_50,click_sidebar_carpentry|0.2
joinery|cheat_kit_slice,cheat_skill_50,click_sidebar_carpentry__tab_1|0.2
furniture-upgrade|cheat_hoard,cheat_goods,cheat_skill_50,click_sidebar_carpentry__tab_3__recipe_2|0.2
joinery-chair|cheat_kit_slice,cheat_skill_50,click_sidebar_carpentry__tab_1__recipe_3|0.2
boatbuilding|cheat_kit_slice,cheat_skill_50,click_sidebar_carpentry__tab_2|0.2
boatbuilding-running|cheat_kit_slice,cheat_skill_50,click_sidebar_carpentry__tab_2__type_skiff__recipe_0__button_0|30 30
bowcraft|cheat_kit_slice,cheat_skill_50,click_sidebar_bowcraft|0.2
bowcraft-arrows|cheat_kit_slice,cheat_skill_50,click_sidebar_bowcraft__tab_1__recipe_1__button_0|3
bowcraft-upgrade|cheat_kit_slice,cheat_goods,cheat_skill_50,click_sidebar_bowcraft__tab_2|0.2
archery|cheat_kit_slice,cheat_skill_50,click_sidebar_archery__card_0|1
archery-hunt|cheat_kit_slice,cheat_skill_50,click_sidebar_archery__tab_1__card_0|3
combat-shooting|cheat_kit_slice,cheat_skill_50,click_sidebar_combat__place_0__creature_3|3.2
combat-shooting-hit|cheat_kit_slice,cheat_skill_50,click_sidebar_bowcraft__tab_1__recipe_1__button_0__sidebar_combat__creature_3|5.2
bank-chest|cheat_hoard,click_sidebar_bank__type_chest__slot_0|0.2
bank-bow|cheat_hoard,click_sidebar_bank__type_bow__slot_0|0.2
smithing|cheat_kit_slice,click_sidebar_smithing|0.2
smithing-locked|click_sidebar_smithing__recipe_2|0.2
smithing-second-tab|cheat_kit_slice,cheat_skill_50,click_sidebar_smithing__tab_1|0.2
bank|cheat_kit_slice,click_sidebar_bank|0.2
bank-item|cheat_kit_slice,click_sidebar_bank__slot_3|0.2
bank-sword|click_sidebar_bank__tab_3__slot_0|0.2
bank-shield|click_sidebar_bank__tab_3__slot_1|0.2
bank-search|cheat_hoard,click_sidebar_bank__button_0|0.2
bank-hoard|cheat_hoard,click_sidebar_bank|0.2
bank-hoard-item|cheat_hoard,click_sidebar_bank__slot_9|0.2
bank-hoard-tool|cheat_hoard,click_sidebar_bank__slot_19|0.2
bank-fresh|click_sidebar_bank__slot_1__button_4|0.2
bank-new|click_sidebar_mining__card_0__sidebar_bank|12
bank-empty-tab|cheat_sell_tools,click_sidebar_bank__tab_2|0.2
bank-over|cheat_hoard,click_sidebar_bank__slot_4,look_over_slot_10|0.2
bank-item-menu|cheat_kit_slice,click_sidebar_bank__right_slot_2|0.2
ranch-fresh|cheat_ranch_new,click_sidebar_ranch|0.2
ranch-built|cheat_ranch_new,click_sidebar_ranch__ranch_3|0.2
ranch|cheat_ranch,click_sidebar_ranch|0.2
ranch-animal|cheat_ranch,click_sidebar_ranch__ranch_204|0.2
ranch-hen|cheat_ranch,click_sidebar_ranch__ranch_200|0.2
ranch-pair|cheat_ranch,click_sidebar_ranch__ranch_202__ranch_10|0.2
ranch-pair-male|cheat_ranch,click_sidebar_ranch__ranch_201__ranch_10|0.2
ranch-pair-pen|cheat_ranch,click_sidebar_ranch__ranch_100__ranch_13|0.2
ranch-male|cheat_ranch,click_sidebar_ranch__ranch_201|0.2
ranch-pen-full|cheat_ranch_full,click_sidebar_ranch__ranch_100|0.2
ranch-one-sex|cheat_ranch_new,click_sidebar_ranch__ranch_3__ranch_10|0.2
guide-pair|cheat_ranch_new,click_sidebar_ranch__ranch_3__ranch_10__ranch_11|0.2
ranch-move|cheat_ranch,click_sidebar_ranch__ranch_202__ranch_11|0.2
ranch-sell|cheat_ranch,click_sidebar_ranch__ranch_204__ranch_13|0.2
ranch-sell-coat|cheat_ranch,click_sidebar_ranch__ranch_209__ranch_13|0.2
ranch-beast|cheat_ranch,click_sidebar_ranch__scroll_4__scroll_4__scroll_4__ranch_211|0.2
ranch-den|cheat_ranch,click_sidebar_ranch__scroll_4__scroll_4__scroll_4__ranch_106|0.2
ranch-empty-pen|cheat_ranch,click_sidebar_ranch__ranch_104|0.2
ranch-rounds|cheat_ranch,click_sidebar_ranch__ranch_0|3
ranch-full|cheat_ranch_full,click_sidebar_ranch|0.2
ranch-full-end|cheat_ranch_full,click_sidebar_ranch__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4|0.2
ranch-full-ewe|cheat_ranch_full,click_sidebar_ranch__ranch_218|0.2
ranch-herd|cheat_ranch,click_sidebar_ranch__tab_1|0.2
ranch-herd-fresh|cheat_ranch_new,click_sidebar_ranch__tab_1|0.2
ranch-hay|cheat_ranch_new,click_sidebar_ranch__tab_1__card_0|3
ranch-milking|cheat_ranch,click_sidebar_ranch__tab_2__card_0|3
ranch-taming|cheat_ranch,click_sidebar_ranch__tab_3__card_2|3
ranch-fight|cheat_ranch,click_sidebar_ranch__scroll_4__scroll_4__scroll_4__ranch_211__ranch_10__sidebar_combat__creature_1|9
ranch-away|cheat_ranch,click_sidebar_ranch,cheat_away_1h|0.8
bank-mixed|cheat_mixed,click_sidebar_bank__slot_4|0.2
bank-mixed-one|cheat_mixed,click_sidebar_bank__slot_3__button_201|0.2
bank-mixed-food|cheat_mixed,click_sidebar_pantry__tab_1__slot_4|0.2
quality|cheat_mixed,cheat_skill_50,click_sidebar_carpentry|0.2
quality-menu|cheat_mixed,cheat_skill_50,click_sidebar_carpentry__button_90|0.2
quality-only|cheat_mixed,cheat_skill_50,click_sidebar_carpentry__button_90__modal_3|0.2
quality-cooking|cheat_mixed,cheat_skill_50,click_sidebar_cooking__button_90|0.2
quality-upgrade|cheat_mixed,cheat_skill_50,click_sidebar_smithing__tab_improve__button_90|0.2
coins|look_over_header_3|0.2
coins-price|cheat_mixed,click_sidebar_bank__slot_4,look_over_header_2147483651|0.2
level-smithing|cheat_kit_slice,click_sidebar_smithing__button_0|3
level-upgrade|cheat_goods,cheat_skill_50,click_sidebar_smithing__tab_improve__button_0|3
link-source|click_sidebar_carpentry,look_over_button_1|0.2
link-many|cheat_long_list,cheat_skill_50,click_sidebar_cooking__type_feast__recipe_0,look_over_button_1|0.2
tools-knife|click_sidebar_tools__recipe_3|0.2
shop|click_sidebar_shop|0.2
shop-buying|click_sidebar_shop__offer_0|0.2
shop-free|cheat_sell_tools,cheat_disarm,click_sidebar_shop|0.2
shop-disarmed|cheat_disarm,click_sidebar_shop|0.2
shop-free-taking|cheat_sell_tools,click_sidebar_shop__offer_0|0.2
shop-over|click_sidebar_shop,look_over_offer_0|0.2
shop-broke|click_sidebar_shop__offer_0__modal_3__modal_4|6
combat|click_sidebar_combat|0.2
combat-fighting|cheat_skill_50,click_sidebar_combat__place_0__creature_0|7
combat-blocked|cheat_skill_50,click_sidebar_combat__place_0__creature_0|3.2
combat-king|cheat_hunter,cheat_beast_sunder_king,click_sidebar_combat__place_5__creature_1286|30
combat-hatchet|click_sidebar_arms__recipe_1__button_1000__sidebar_combat|0.2
combat-next-foe|cheat_skill_50,click_sidebar_combat__place_0__creature_1|32
combat-hit|cheat_skill_50,click_sidebar_combat__place_0__creature_3|3.2
combat-fled|click_sidebar_combat__creature_4|30 28
combat-forest|cheat_skill_50,click_sidebar_combat__place_1|0.2
combat-forest-fighting|cheat_skill_50,click_sidebar_combat__place_1__creature_256|7
combat-over|cheat_skill_50,click_sidebar_combat__place_2,look_over_creature_513|0.2
combat-closed|click_sidebar_combat__place_4|0.2
combat-disarmed|cheat_sell_tools,cheat_disarm,click_sidebar_combat|0.2
combat-rest|click_sidebar_combat__creature_4|33 33 20
combat-away|cheat_skill_50,click_sidebar_combat__place_1__creature_256,cheat_away_1h|2
combat-knight|cheat_hunter,click_sidebar_combat__place_5__creature_1285|5
foe-deer|cheat_hunter,click_sidebar_combat__place_1__creature_257|3
foe-spider|cheat_hunter,click_sidebar_combat__place_1__creature_260|3
foe-adder|cheat_hunter,click_sidebar_combat__place_2__creature_515|3
foe-eagle|cheat_hunter,click_sidebar_combat__place_3__creature_771|3
foe-newt|cheat_hunter,click_sidebar_combat__place_4__creature_1027|3
foe-glass|cheat_hunter,click_sidebar_combat__place_4__creature_1028|3
foe-stag|cheat_hunter,click_sidebar_combat__place_5__creature_1281|3
foe-husk|cheat_hunter,click_sidebar_combat__place_5__creature_1284|3
foe-king|cheat_hunter,cheat_beast_sunder_king,click_sidebar_combat__place_5__creature_1286|3
foe-hit|cheat_hunter,click_sidebar_combat__place_1__creature_257|2.45
foe-lunge|cheat_hunter,click_sidebar_combat__place_3__creature_771|2.23
foe-whelp|cheat_hunter,cheat_beast_hollow_whelp,click_sidebar_combat__place_3__creature_774|3
foe-dragon|cheat_hunter,cheat_beast_cinder_dragon,click_sidebar_combat__place_3__creature_774|3
foe-dragon-hollow|cheat_hunter,cheat_beast_hollow_dragon,click_sidebar_combat__place_4__creature_1030|3
foe-dragon-rime|cheat_hunter,cheat_beast_rime_dragon,click_sidebar_combat__place_5__creature_1286|3
beasts-dragon|cheat_hunter,cheat_beast_cinder_dragon,click_sidebar_combat__tab_1|0.2
combat-beast|cheat_hunter,click_sidebar_combat__place_2__creature_518|7
combat-fen|cheat_hunter,click_sidebar_combat__place_2|0.2
combat-crags|cheat_hunter,click_sidebar_combat__place_3|0.2
combat-caves|cheat_hunter,click_sidebar_combat__place_4|0.2
combat-sunderings|cheat_hunter,click_sidebar_combat__place_5|0.2
camp|cheat_skill_50,click_sidebar_combat__place_1,cheat_camp|0.4
camp-found|cheat_skill_50,click_sidebar_combat__place_1__creature_256,cheat_camp|0.8
camp-fighting|cheat_skill_50,click_sidebar_combat__place_0__creature_1,cheat_camp|33 33 33
camp-strong|cheat_camp_strong,click_sidebar_combat__place_5__button_40|33 33 10
camp-waits|cheat_skill_50,cheat_camp,click_sidebar_combat__place_3|0.4
camp-tab|cheat_skill_50,cheat_camp,click_sidebar_combat__tab_2|0.4
camp-tab-none|cheat_skill_50,click_sidebar_combat__tab_2|0.4
camp-tab-fighting|cheat_camp_strong,click_sidebar_combat__place_5__button_40__tab_2|33 33 33 33
camp-late|cheat_camp_strong,click_sidebar_combat__place_5__button_40|33 33 33 33 33 33 33 33 33 33 33 33 33 33 33 33 33 33
camp-chests|cheat_skill_50,cheat_camp_chests,click_sidebar_combat__place_1|0.4
camp-chests-tab|cheat_skill_50,cheat_camp_chests,click_sidebar_combat__tab_2|0.4
camp-opened|cheat_skill_50,cheat_camp_chests,click_sidebar_combat__tab_2__button_42|0.6
camp-away|cheat_skill_50,click_sidebar_combat__place_1__creature_256,cheat_camp,cheat_away_1h|2
beasts-closed|click_sidebar_combat__tab_1|0.2
beasts-none|cheat_skill_50,click_sidebar_combat__tab_1|0.2
draught|cheat_draughts,click_card_0|2
bank-draught|cheat_draughts,click_sidebar_bank__slot_11|0.2
bank-draught-sure|cheat_draughts,click_sidebar_bank__slot_11__button_5|0.2
bank-wishbone|cheat_draughts,click_sidebar_bank__tab_2__slot_0|0.2
bank-wishbone-sure|cheat_draughts,click_sidebar_bank__tab_2__slot_0__button_6|0.2
bank-raised|cheat_draughts,click_sidebar_bank__tab_2__slot_0__button_6__modal_0|0.6
beasts-came|cheat_skill_50,cheat_beast,show_beast|1
beasts-won|show_won|0.4
beasts|cheat_hunter,click_sidebar_combat__creature_1280__tab_1|3
beasts-fighting|cheat_hunter,click_sidebar_combat__place_2__creature_518__tab_1|3
butchery|cheat_hunter,click_sidebar_butchery|0.2
butchery-running|cheat_hunter,click_sidebar_butchery__button_59|3
arms|click_sidebar_arms|0.2
arms-shield|click_sidebar_arms__recipe_4|0.2
arms-change|click_sidebar_arms__recipe_1|0.2
arms-all|cheat_skill_50,click_sidebar_arms|0.2
tools|click_sidebar_tools|0.2
character|click_sidebar_character|0.2
character-luck|click_sidebar_character__recipe_11|0.2
character-skills|click_sidebar_character__tab_1|0.2
character-locked|click_sidebar_character__tab_1__recipe_0|0.2
character-skills-end|click_sidebar_character__tab_1__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4|0.2
string-running|cheat_cloth,click_sidebar_tailoring__type_string__recipe_0__button_0|2.5
tailoring|cheat_cloth,click_sidebar_tailoring|0.2
tailoring-running|cheat_cloth,click_sidebar_tailoring__recipe_4__button_0|3
tailoring-leather|cheat_cloth,click_sidebar_tailoring__tab_1__recipe_9|0.2
pits-empty|cheat_skill_50,click_sidebar_tailoring__tab_2|0.2
pits|cheat_cloth,click_sidebar_tailoring__tab_2|0.2
pits-running|cheat_cloth,click_sidebar_tailoring__tab_2__cloth_1__cloth_2|9
tailoring-upgrade|cheat_cloth,click_sidebar_tailoring__tab_3|0.2
tailoring-upgrading|cheat_cloth,click_sidebar_tailoring__tab_3__recipe_2__button_0|4
alchemy|cheat_cloth,click_sidebar_alchemy__recipe_5|0.2
alchemy-running|cheat_cloth,click_sidebar_alchemy__recipe_1__button_0|3
jars|cheat_cloth,click_sidebar_alchemy__tab_1__cloth_1__cloth_3|5
callers|cheat_cloth,click_sidebar_alchemy__tab_healing__recipe_1__button_0|4
bag-empty|cheat_skill_50,click_sidebar_alchemy__tab_bag|0.2
bag|cheat_cloth,click_sidebar_alchemy__tab_bag|0.2
bag-fighting|cheat_cloth,click_sidebar_alchemy__tab_bag__cloth_1__cloth_301__sidebar_combat__creature_2__sidebar_alchemy|30 15
combat-bag|cheat_cloth,click_sidebar_alchemy__tab_bag__cloth_1__cloth_301__sidebar_combat__creature_4|30 30 30
bank-dressing|cheat_cloth,click_sidebar_bank__tab_1__slot_5|0.2
bank-apron|cheat_cloth,click_sidebar_bank__tab_2__slot_8|0.2
bank-jerkin|cheat_cloth,click_sidebar_bank__tab_3__slot_1|0.2
upgrade-log|cheat_goods,cheat_worn,click_card_0__sidebar_log|14
collection|cheat_pet,click_sidebar_collection|0.4
collection-some|cheat_pets_some,click_sidebar_collection|0.4
collection-missing|cheat_pets_some,click_sidebar_collection__pet_2|0.4
collection-fighting|cheat_pets_some,click_sidebar_collection__pet_15|0.4
collection-all|cheat_pets_all,click_sidebar_collection|0.4
collection-put-away|cheat_pets_some,click_sidebar_collection__button_0|0.4
collection-over|cheat_pets_some,click_sidebar_collection,look_over_pet_4|0.4
collection-finds|cheat_pets_some,cheat_finds,click_sidebar_collection__tab_1__pet_2|0.4
herd-book|cheat_ranch,cheat_coats,click_sidebar_ranch__ranch_2|0.4
herd-book-end|cheat_ranch,cheat_coats,click_sidebar_ranch__ranch_2__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4|0.4
herd-book-late|cheat_ranch_full,cheat_coats,click_sidebar_ranch__ranch_2__scroll_4__scroll_4__scroll_4__scroll_4__scroll_4|0.4
collection-running|cheat_pet,click_card_0__sidebar_collection|1
pet-card|cheat_pet_soon,click_card_0|3.5
pet-away|cheat_pet_soon,click_card_0__sidebar_mining,cheat_away_1h|0.8
pet-away-card|cheat_pet_soon,click_card_0,cheat_away_1h,click_modal_0|1.5
pet-log|cheat_pet_soon,click_card_0__sidebar_log|3
pet-asleep|cheat_pet|0.4
pet-awake|cheat_pet,click_card_0|2
pet-mining|cheat_pets_some,click_sidebar_mining__card_0|2
pet-smithing|cheat_pet,click_sidebar_smithing|0.4
pet-combat|cheat_pet,cheat_skill_50,click_sidebar_combat__creature_0|7
pet-bank|cheat_pet,click_sidebar_bank,look_over_pet_0|0.4
pet-toasts|cheat_pet,show_toasts|0.4
log|show_log,click_sidebar_log|0.2
log-trouble|show_log,click_sidebar_log__tab_4|0.2
log-empty|click_sidebar_log|0.2
settings|click_sidebar_settings|0.2
settings-still|click_sidebar_settings__button_5__sidebar_woodcutting__card_0|3
settings-turned|click_sidebar_settings__button_71__button_80__button_102|0.2
credits|click_sidebar_settings__button_3|0.2
menu|click_header_1|0.2
catching-up|cheat_away_1h|0.02
away-report|click_card_0__sidebar_mining,cheat_away_1h|0.8
away-days|click_card_0,cheat_away_3d|6
away-idle|cheat_away_3d|2
away-fight|click_sidebar_combat__creature_1,cheat_away_1h|0.8
away-fled|click_sidebar_combat__creature_4,cheat_away_1h|0.8
away-full|cheat_worn,show_away_full|0.8
away-full-end|cheat_worn,show_away_full,click_scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7__scroll_7|0.8
away-ran-out|click_sidebar_carpentry__recipe_0__button_0,cheat_away_1h|0.8
log-last-away|click_card_0__sidebar_mining,cheat_away_1h,click_modal_0__sidebar_log|0.8
confirm|show_confirm|0.2
sell-ask|cheat_hoard,click_sidebar_bank__slot_5__button_1|0.2
sell-ask-all|cheat_hoard,click_sidebar_bank__slot_5__button_2|0.2
shop-free-more|cheat_sell_tools,cheat_disarm,click_sidebar_shop__scroll_4__scroll_4|0.2
quantity|show_quantity|0.2
storage-full|show_full|0.2
toasts|show_toasts|0.2
toasts-out|show_out|0.4
in-use|cheat_worn,show_in_use|0.4
in-use-running|cheat_worn,click_card_0,show_in_use|2
in-use-away|cheat_worn,show_in_use_away|0.8
in-use-spare|cheat_worn,click_sidebar_bank__tab_2__slot_6|0.2
in-use-none|cheat_sell_tools,click_sidebar_woodcutting|0.2
toasts-refused|click_sidebar_shop__offer_0__modal_3__modal_4__offer_0__modal_4|0.4
toasts-bought|click_sidebar_shop__offer_1__modal_4|0.4
toasts-level|click_card_0|22
news-skill|click_card_0|33 3
news-page|cheat_opens|1.5
news-many|cheat_skill_50|1.5
news-away|click_sidebar_foraging__card_0,cheat_away_3d|7
find-card|click_card_0,cheat_lucky|9
find-card-low|click_sidebar_carpentry__recipe_19__button_0,cheat_skill_50,cheat_rares,cheat_lucky|10
find-card-bank|click_card_0__sidebar_bank,cheat_lucky|9
find-card-fight|cheat_skill_50,click_sidebar_combat__place_0__creature_1,cheat_lucky|33
find-masterwork|click_card_0,cheat_lucky_masterwork|9
find-fabled|click_card_0,cheat_lucky_fabled|9
rare-bank|cheat_skill_50,cheat_rares,click_sidebar_bank__tab_1__slot_2|0.2
need-list|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_tin__recipe_0__need_fuel|8
need-list-meat|cheat_skill_50,cheat_mixed,cheat_find_all,click_sidebar_cooking__type_peppered__recipe_0__need_meat|8
need-list-everywhere|cheat_skill_50,cheat_mixed,cheat_find_all,click_sidebar_cooking__type_peppered__recipe_0__need_meat__modal_101__modal_0|8
need-list-none|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_tin__recipe_0__need_fuel__modal_0|8
need-only|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_tin__recipe_0__need_fuel__modal_1006,look_over_modal_1000|8
need-list-new|click_sidebar_smithing__recipe_1__need_fuel|0.2
need-closed|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_tin__recipe_0|8
need-chosen|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_tin__recipe_0__need_fuel__modal_100__modal_2|8
need-all-off|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_tin__recipe_0__need_fuel__modal_0__modal_2|8
need-stopped|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_tin__recipe_0__button_0__need_fuel__modal_0__modal_2|12
need-away|cheat_skill_50,cheat_mixed,click_sidebar_smithing__type_iron__recipe_0__need_fuel__modal_0__modal_107__modal_2__button_0,cheat_away_3d|4
need-home|cheat_skill_50,cheat_homestead,click_sidebar_smithing__type_tin__recipe_0__need_fuel__modal_0__modal_2__sidebar_homestead__recipe_1__home_13|9
rare-uses|cheat_skill_50,cheat_rares,click_sidebar_bank__tab_1__slot_2__button_5|0.2
rare-tool|cheat_rares,click_sidebar_bank__tab_2__slot_7|0.2
rare-strap|cheat_rares,click_sidebar_carpentry__recipe_0|0.2
rare-strap-chosen|cheat_rares,click_sidebar_carpentry__recipe_0__find_10|0.2
rare-strap-many|cheat_skill_50,cheat_rares,click_sidebar_carpentry__recipe_19__find_10__find_11|0.2
rare-strap-running|cheat_rares,click_sidebar_carpentry__recipe_0__find_10__button_0|2
rare-away|cheat_skill_50,cheat_rares,click_card_0,cheat_lucky,cheat_away_1h|1.5
'

cd "$root"
# The one build; then the program itself, without cargo's checks each time.
cargo build -q -p tarrowby-idle --example tools --features tools
tools=target/debug/examples/tools
known=0
while IFS='|' read -r name channels wait; do
    [ -n "$name" ] || continue
    if [ $# -gt 0 ]; then
        case " $* " in *" $name "*) ;; *) continue ;; esac
    fi
    args=("$out/$name.png" --scale 1)
    [ "$name" = title ] || args+=(--act Confirm)
    for seconds in $wait; do
        [ "$seconds" = 0 ] || args+=(--wait "$seconds")
    done
    [ -z "$channels" ] || args+=(--debug "$channels")
    "$tools" frame-png "${args[@]}"
    known=$((known + 1))
done <<<"$shots"
if [ "$known" -eq 0 ]; then
    echo "gallery: no picture named: $*" >&2
    exit 2
fi
