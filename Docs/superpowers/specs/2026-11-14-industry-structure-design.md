# Industry structure design

Date: 2026-11-14. Status: approved by the user on 2026-11-14. Korean copy: `2026-11-14-industry-structure-design.ko.md`.

This is the first of three steps the user ordered: **(1) industry structure (this document)**, (2) one goods
list with names and tags, (3) the simulation change. It decides the shape of the economy before any good is
named. It changes no engine code and no data file.

Lines marked **[User]** are the user's decisions. Lines marked **[Call]** are the planner's proposals, open to
change in review.

## 1. Intent

Today the game has two unrelated goods worlds: 29 hand-made goods in free mode, and 1,000 synthetic goods
(`g0_0`..`g19_49`, "qualifier + same noun" names) in the three teaching scenarios, of which only 55 appear in a
recipe. Specialties are a bonus on ordinary goods, not goods of their own.

The user wants one economy with a real industrial shape: few shared raw goods, a different processing path
for each final product, specialties that are goods of their own, traits carried by tags, and a world that
moves through technology eras up to the motif of the second industrial revolution, in a steampunk fantasy
setting where magic is the power source.

## 2. Goals, non-goals, anti-goals

**Goals**
- One goods list (about 100 goods) used by free mode and by the three teaching scenarios. **[User]**
- Raw goods compressed into as few shared goods as possible; any raw good may feed several processing paths. **[User]**
- Every final product has its own processing path. High-value products are hard because they need several
  different raw and processed goods at once (composite inputs), not because of low yield. **[User]**
- Specialties are distinct goods produced only in some regions, in two families: special crops and precious
  metals. **[User]**
- The specialty category holds both raw and processed specialty goods. **[User]**
- Four eras, entered in order, ending at the second-industrial-revolution motif; all four playable in the
  judged build of 2026-12-24. **[User]**
- Item traits are tags on each good, and every tag is read by at least one rule.

**Non-goals (separate specs, after this one)**
- The research tech tree (shared by everyone in a scenario, with an advantage for the first developer) and
  the free-mode era setting. **[User]** decided they exist; this document only fixes what they hook into.
- The facility upgrade rules (separate quality and output upgrades). **[User]** decided the two tracks; this
  document only fixes which goods upgrades consume.
- Final good names, display names in each language, icons, prices and balance numbers.

**Anti-goals**
- A specialty that is an ordinary good with a region name in front of it.
- Goods that appear in no recipe and no household demand (the 945 filler goods).
- Tags that no rule reads.
- Parity with the frozen C# simulation. It is dropped (Appendix B). **[User]**

## 3. Constraints

- Judged build due 2026-12-24 (Chroma Awards S2): about six weeks for data, engine rules, UI and icons.
- Turn budget: one second a turn on the web build. Fewer goods (100 instead of 1,000 on the scenario world)
  helps; more recipe lines per facility costs a little.
- The engine already has: recipes with `in` / `aid` / `out` lines, all-or-nothing inputs (DEC-004), four
  quality grades per good, facility tiers and levels, terrain tags on nodes, a specialty toll surcharge, and
  a `class` column (necessity / semi / luxury) that household demand reads.
- `category` is read today by four rules: guilds (one per city and category), market profiles (what a
  village market carries), the specialty surcharge, and event supply/demand multipliers.
- Icons are being generated per good; the goods count decides that workload.

## 4. What the research found

Real industry (sources in Appendix C):
- Input-output economics models each industry as one product with fixed input ratios, branching from shared
  raw goods. This is the recipe model the engine already has.
- Capital goods differ from intermediate goods: they last. Medieval mill accounts show millstones as the
  costliest single item, ironwork as a running cost, and repairs matching the first cost in about ten years.
  This supports upgrades that consume goods, and optional goods upkeep at high levels.
- Yields differ by step: a bloomery turns about 15-20% of ore weight into iron; 4.5-8 kg of cocoons give
  1 kg of raw silk; bread weighs about 1.24 times its flour.
- Tolls made only luxuries worth carrying far, which supports specialties as the long-distance trade goods.

Similar games:
- **Victoria 3**: a building's production method sets its inputs and outputs; later methods add industrial
  goods for more output; a refining method trades common output for luxury output.
- **Anno 1800**: island fertility limits which crops grow where; chains need several inputs; needs split into
  basic and luxury; trade between regions is required.
- **Endless Legend**: region-bound strategic resources feed upgrades, luxury resources give boosts. This is
  nearly the user's split of precious metals and special crops.
- **Patrician IV**: each town makes only a few goods well, so raw goods must travel.

## 5. Approaches

| | Approach | Trade-off |
|---|---|---|
| A | One facility type, one recipe per era. Upgrading in a new era switches the recipe; later recipes give more output and add inputs (power, parts). | About 100 goods, 35-40 facility types, least icon and UI work. The recipe table grows to facilities x eras. |
| B | One recipe per facility; an era only adds a multiplier and one power line from config. | Fastest to build. Eras feel alike; weak fit for composite inputs. |
| C | A new facility type per era, running beside the old one. | Strongest era feel. About four times the facilities and icons; overlaps today's level, ownership and share rules; highest deadline risk. |

**Picked: A, with part of C. [User]** Most facilities keep one type and change recipe by era. Where an era
changes an industry too much, the new way is a separate factory that runs beside the old one within the era,
so the switch happens slowly.

## 6. Design

### 6.1 Eras

Four eras, entered in order. Names are working names.

| Era | Motif | Power | New in this era |
|---|---|---|---|
| E1 Craft | pre-industrial handwork | muscle | the base economy |
| E2 Mill | water and wind mills | flow (no power good) | geared mills, paper, glass, soap |
| E3 Engine | first industrial revolution | **aether fuel** (magic in place of coal and steam) | engines, machine parts, canning, lamps |
| E4 Works | second industrial revolution | **aether cells** (magic in place of electricity) | steel, reagents, wire, machine tools |

- Magic replaces every real power source. **[User]** **[Call]** It enters as goods: one raw good (raw aether,
  found only at nodes with an aether-vein tag), refined into aether fuel (E3) and aether cells (E4). From E3
  on, power is a consumed `in` line of a recipe, so a factory without fuel stops.
- Every good, recipe and facility carries the first era in which it exists. What a world may build and trade
  is everything up to the world's current era.
- How an era is reached (research) and how free mode picks its starting era belong to the research spec.
  **[Call]** If research slips past the deadline, the era stays a setting of the world and the scenario.

### 6.2 Stages

Three stages in the common lane and a specialty lane beside it.

```
common lane      raw  ──►  material  ──►  product ──► households (consumer goods)
                  │           │              └──────► facilities (capital goods: upgrades, upkeep)
                  │           └── several materials and raws combine per product
specialty lane   specialty raw ──► specialty processed ──► households (luxuries)
                  │   └─► households (own demand)       └─► facilities (high-level upgrade parts)
                  └── its processing also needs common materials, tools or power
```

- **Raw**: comes out of the land with no `in` line (tools as `aid`). Few and shared. **[User]**
- **Material**: made from one or two raws or materials. Never bought by households unless it also has a
  household use (salt, charcoal).
- **Product**: made from two to four different inputs. A product is a **consumer good** (households buy it)
  or a **capital good** (facilities buy it for upgrades and upkeep), or both.
- **Specialty raw / specialty processed**: section 6.5.

### 6.3 Size of the goods list

About **100 goods** (plus or minus 10). **[Call]** The task's starting point was 80; eras, power and capital
goods add about 20. Each good keeps four quality grades.

| Stage | Count | First era E1 / E2 / E3 / E4 |
|---|---|---|
| Common raw | 11 | 10 / 0 / 1 / 0 |
| Material | 22 | 11 / 3 / 3 / 5 |
| Consumer product | 32 | 14 / 7 / 6 / 5 |
| Capital product | 13 | 3 / 3 / 3 / 4 |
| Specialty raw | 10 | 10 (five crops, five precious) |
| Specialty processed | 12 | 5 / 3 / 2 / 2 |
| **Total** | **100** | **53 / 16 / 15 / 16** |

Appendix A gives a working skeleton with provisional keys. The naming step (step 2) may move goods between
rows but keeps the stage counts within plus or minus 3 and the total within 90-110.

Facility types: about 45. **[Call]** About 38 that change recipe by era, plus about 7 parallel factories
(section 6.4).

### 6.4 Recipes and facilities

**One facility, one recipe per era.** A facility type names up to four recipes, one per era. A facility runs
the recipe of the era it has been upgraded to; a facility is never forced to change. A later recipe gives
more output per week and adds inputs.

**Composite inputs are the difficulty. [User]** Budget of distinct `in` goods per recipe:

| Recipe makes | E1 | E2 | E3 | E4 |
|---|---|---|---|---|
| Material | 1 | 1-2 | 2 (with power) | 2-3 |
| Everyday consumer product | 1-2 | 2 | 2-3 | 3 |
| High-value consumer product | 2-3 | 3 | 3-4 | 4 |
| Capital product | 2 | 2-3 | 3-4 | 4 |
| Specialty processed | 2-3 | 3 | 3-4 | 4 |

Because inputs are all-or-nothing (DEC-004), each extra input is one more supply line that can stop the
factory. High-value recipes also give up efficiency for their product: **[Call]** a high-value recipe yields
fewer units for the same input value than an everyday recipe, and its inputs come from at least two
different raw goods.

Yields follow the real step where one exists (smelting loses most of the ore's weight; baking gains weight).
They are balance numbers, set in step 2.

**Parallel factories (the part of C). [User]** A new way of making something is a separate facility type,
not a new recipe of the old type, when either holds: **[Call]**
- its inputs share fewer than half of the old recipe's inputs, or
- it makes a different good that replaces the old one in use (steel in place of iron for capital goods).

Expected cases: steelworks beside the iron smelter, cannery beside the pickler, machine-tool works beside
the smithy, reagent works, wire works, aether refinery (E3) and cell works (E4).

The old facility keeps working and keeps its buyers. The switch is slow because the new factory needs
capital goods and power that are scarce at the start of an era, and the old one needs neither. No rule
closes old facilities; the existing rule that a facility losing money for two years closes (DEC-065,
switched off by DEC-120) is the intended pressure once it is switched on again.

**Terrain.** A raw facility may only stand on a node that carries the terrain tag of its good. **[Call]**
This is new: today terrain gives a bonus only. Material and product facilities may stand anywhere their tier
allows (`core_only` stays).

### 6.5 Specialties

- A specialty is a good of its own, produced only at nodes with its tag. **[User]** One tag, one specialty
  raw good.
- Two families. **[User]**
  - **Special crops** (five): spice, tea, silk and the like. Fantasy crops are welcome.
  - **Precious metals** (five): gold, silver, gems, and fantasy metals.
- Processing is separate. **[User]** Specialty raws never enter a common recipe as its main input. Each is
  processed in its own facility type, and that recipe also needs common materials, tools or power, so the
  specialty lane depends on the common economy. **[Call]**
- What processing is for. **[User]**
  - **Luxuries** for households (mostly from special crops; jewellery and plate from precious metals).
  - **Upgrade parts** for facilities (mostly from precious metals): the special material of high-level
    upgrades.
- Two demands, counted apart. **[User]** A specialty raw has its own household demand (`base_demand` above
  zero) and is also bought by its processing facilities. The market keeps and shows the two demands
  separately: household demand and industry demand. **[Call]** The engine already gets them from different
  rules (the demand column and the recipes); the change is to keep the two totals apart per good and week
  rather than only their sum.
- Where it is processed. **[Call]** Anywhere the facility's tier allows, not only at the source. The raw
  good therefore travels: buying at the source and carrying it to a processing city is the trade the player
  learns first. The user may instead tie processing to the source region; that would move the profit from
  hauling to owning land.
- The specialty category holds raw and processed specialty goods. **[User]** The `crop` and `precious` tags
  tell the families apart.
- What happens to DEC-016's four effects: **[Call]**
  - "The node's market always carries it" stays for specialty raws.
  - The specialty toll surcharge stays, read from the `specialty` category.
  - The production bonus and the higher-grade chance move to **terrain affinity** of common raws (plains for
    grain, and so on), since a specialty is now exclusive and needs no bonus.
  - "Lower local price" needs no rule: a good made only there is cheapest there.

### 6.6 Facility upgrades (the hooks only)

**[User]** Upgrades are two separate tracks, **output** and **quality**. Early levels cost raw goods and
money; higher levels need advanced tools and specialty precious parts, as real industry does.

What this document fixes: **[Call]**
- Output upgrades raise the recipe's quantities. Quality upgrades move the output's grade shares upward
  (the four grades already exist).
- The current era caps both tracks.
- Upgrade cost by band:

| Band | Cost |
|---|---|
| Low levels | money + common raws and materials (timber, stone, brick) |
| Middle levels | money + capital goods (tools, mill gear, machine parts) |
| High levels | money + advanced capital goods (machine tools) + specialty upgrade parts |

- The goods list must therefore contain capital goods for each era and at least three specialty upgrade
  parts. Appendix A does.
- Goods upkeep at high levels (ironwork as a running cost) is left to the upgrade spec.

### 6.7 Tags

**[User]** Traits are tags on each good. **[Call]** Single-valued traits are columns, so a good cannot carry
two values by mistake; multi-valued traits go in one `tags` column separated by `|`, as `map_nodes.csv`
already does. An unknown tag is a load error.

| Column / tag | Values | Read by |
|---|---|---|
| `stage` | `raw`, `material`, `product` | market profiles (villages carry raws and everyday products); the rule that a raw facility needs its terrain; UI grouping |
| `category` | about 14 families: grain-and-produce, animal, fish, wood, stone-and-clay, metal, fibre-and-cloth, food, drink, household, tools-and-machines, vehicle, power, **specialty** | guilds; market profiles; event multipliers; toll surcharge (`specialty`) |
| `class` | `necessity`, `semi`, `luxury` (unchanged) | household demand |
| `era` | 1-4 | whether the good, recipe or facility exists in the world's era |
| tag `consumer` | | household demand applies; without it only industry buys (replaces `base_demand` 0 as a signal) |
| tag `capital` | | may be an upgrade or upkeep cost; shown in the upgrade UI |
| tag `power` | | the power line of E3+ recipes; fuel shortage reporting |
| tag `crop`, `precious` | | the two specialty families: which processing facilities take it; separate demand display |
| tag `upgrade_part` | | specialty processed goods that high-level upgrades need |
| tag `licensed` | | selling needs a licence (replaces `requires_license`) |
| tag `made_to_order` | | made only against an order (replaces the column) |

`home_output` stays a number column. No tag is added without a rule that reads it; traits such as perishable
or fragile wait until a rule exists.

Node tags (`map_nodes.csv`): terrain tags for common raws (plains, pasture, forest, hills, mountain, coast,
river, and the like), one tag per specialty raw (ten), and `aether_vein`. Final list in step 2.

### 6.8 Data files

| File | Change |
|---|---|
| `goods.csv` | One list of about 100 goods. New columns `stage`, `era`, `tags`; `category` takes the new families; `requires_license` and `made_to_order` become tags. |
| `recipes.csv` | Same shape. About 150 recipes: one per facility and era, each line still `in` / `aid` / `out`. |
| `facilities.csv` | `recipe` becomes `recipe_e1`..`recipe_e4` (empty before the facility's first era; an empty later cell means the earlier recipe continues). New `terrain` column for raw facilities. `continent` is replaced by terrain tags. |
| `specialties.csv` | Becomes tag-to-good: `tag, good, kind` with `kind` = `exclusive` (specialty raw, aether) or `affinity` (bonus for a common raw). |
| `map_nodes.csv` | The wider tag list. Each specialty tag on a few nodes only, spread so no nation holds every specialty. |
| `market_profiles.csv` | Rewritten for the new categories and `stage`. |
| `config.csv` | Era of the world; numbers for terrain affinity; per-era values where a rule needs them. |
| `fullscale/` | Keeps its map (1,580 nodes) and takes the same goods, recipes and facilities as free mode; its nodes get tags by a fixed rule. The synthetic `g*` goods, `raw*` / `craft*` / `serve*` recipes and `producer*` facilities go. **[Call]** |
| `scenarios/*.ron` | Rewritten on the new keys; goals re-tuned (the 1.3x golden margin stays). **[User]** decided the scenarios move to the new goods. |
| `web/src/data/name-generator.ts`, `name-data/` | The synthetic name scheme goes; each good gets a written name per language (step 2). |

`Assets/StreamingAssets/Data/` (the Unity copy) is no longer kept in step with the web data once parity is
dropped (Appendix B).

### 6.9 What the simulation must learn (step 3 and the two later specs)

Listed so later plans can be cut from it; nothing here is built by this document.
1. Era of the world; goods, recipes and facilities filtered by era.
2. A facility picks its recipe by its own era level.
3. Raw facilities restricted to nodes with the terrain tag; specialty raws exclusive.
4. Household and industry demand kept apart per good.
5. Tags loaded and validated; rules switched from `requires_license` / `made_to_order` / `base_demand` 0 to
   tags; `category` rules moved to the new families.
6. Upgrades in two tracks that consume goods (upgrade spec).
7. Research and the free-mode era setting (research spec).
8. NPC groups founding the parallel factories of a new era, and old ones closing on losses (DEC-065 back on).

### 6.10 Order and deadline risk **[Call]**

1. Step 2: the goods list with names and tags, recipes, facilities, node tags (data and spec only).
2. Step 3a: engine reads the new data at one fixed era (E1), scenarios rewritten. The game is whole again here.
3. Step 3b: eras as a world setting, recipe by era, parallel factories. All four eras playable.
4. Upgrade spec and build: two tracks, goods costs.
5. Research spec and build.

If time runs short, 5 falls back to "the era is a setting" and 4 to "upgrades cost money and capital goods,
one track". The goal of playing the second-industrial-revolution era is met after item 3.

## 7. Left to the builder of step 2

- Final keys, names, prices, weights, sizes, demand and yields.
- The exact recipe for every facility and era within the input budget of 6.4.
- Which nodes get which tags, within the rule of 6.8.
- The exact category list (about 14) and which goods carry `licensed`.

## Appendix A. Working skeleton (provisional keys)

Keys are placeholders for counting and for checking that chains close. Step 2 names them.

**Common raw (11)**: grain, produce, livestock, fish, fibre, timber, stone, clay, ore, salt; raw_aether (E3).

**Material (22)**
- E1 (11): flour, malt, meat, leather, yarn, cloth, lumber, charcoal, cut_stone, brick, iron.
- E2 (3): paper, glass, copper.
- E3 (3): aether_fuel, machine_parts, tallow_oil.
- E4 (5): steel, reagent, wire, cement, aether_cell.

**Consumer product (32)**
- E1 (14): bread, porridge, ale, cheese, salt_fish, sausage, pickles, clothes, shoes, pottery, cookware,
  furniture, candles, blankets.
- E2 (7): spirits, soap, books, glassware, fine_clothes, pastries, mirrors.
- E3 (6): canned_food, aether_lamp, clock, stove, printed_cloth, newspapers.
- E4 (5): sewing_machine, bicycle, tonic, phonograph, steel_cutlery.

**Capital product (13)**
- E1 (3): hand_tools, cart, barrels.
- E2 (3): mill_gear, wagon, millstone.
- E3 (3): engine, boiler_pipes, rail_cart.
- E4 (4): machine_tools, precision_tools, dynamo, steel_frame.

**Specialty raw (10)**: five crops (spice, tea, cocoons, dye_root, one fantasy herb) and five precious
(gold, silver, gems, amber, one fantasy metal).

**Specialty processed (12)**
- E1 (5): spice_blend, silk_cloth, dyed_cloth, jewellery, silverware.
- E2 (3): fine_tea, perfume, gilded_fittings (upgrade part).
- E3 (2): jewel_bearings (upgrade part), elixir.
- E4 (2): fantasy_alloy (upgrade part), aether_filament (upgrade part).

Chain check: every material and product above has a path back to raws on this list; every raw feeds at
least two recipes; every good is an input or has household demand.

## Appendix B. What dropping C# parity touches (for a later plan; nothing edited yet)

The frozen C# reference (`4bf3804`) is no longer needed. **[User]** Replacing parity: the Rust engine's own
recorded hashes (same seed, same result), regenerated whenever a plan changes the rules.

| Place | What refers to parity |
|---|---|
| `AGENTS.md` | Planner row ("parity questions"); key rule "Free mode must equal the C# reference". |
| `Docs/superpowers/agent-rules.md` and `.ko.md` | Rule 13; the role lines that name parity work (Claude, Codex effort); rule 16's "full-scale world, hash after turn 11"; the pre-push gate's "parity commands of rule 13". |
| `.github/workflows/engine.yml` | The four `fes-parity` steps (lines 29-35). |
| `.github/workflows/release.yml` | The bench job and its stored ceiling. |
| `engine/fes-parity/` | The whole crate, and its entry in `engine/Cargo.toml` `members`. |
| `engine/fes-data/src/config/parity.rs` | Config export in C# field names. |
| `engine/fixtures/` | C# exports: `build`, `data`, `fullscale`, `primitives.json`, `runs`, `README.md`. About 25 test files in `fes-core`, `fes-save`, `fes-sim` and `fes-wasm` read them and need Rust-owned data and hashes instead. |
| `web/bench/` | `ceiling.json` (`worstMs` 3000), the turn-11 hash check in `run-bench.mjs`, `vite.config.mjs` serving `engine/fixtures/fullscale`. New baseline after the goods change. |
| `web/scripts/prepare.mjs` | Copies `engine/fixtures/fullscale` to `public/data/fullscale`. |
| `Docs/superpowers/port-notes.md` | Notes on matching C# behaviour and on the exporter. |
| Unity side | `Assets/StreamingAssets/Data/`, `GoldenRunTests`, `ParityFixtureExporter`: frozen; the plan decides whether they are archived or left. |
| Agent memory | Notes that mention the C# reference commit and golden hashes. |

Open for that plan: whether the turn budget gate (worst under 1 s, average under 0.7 s) keeps its numbers on
the new world.

## Appendix C. Sources

- Leontief input-output: https://www.uvm.edu/~wgibson/CYU/CYU_InputOutput.pdf ; https://openriskmanual.org/wiki/Input-Output_Model
- Bread and milling value added: https://willscommonplacebook.blogspot.com/2010/10/value-added-in-making-medieval-bread.html
- Bloomery yields: https://EXARC.net/sites/default/files/exarc-eurorea_6_2009-a_new_look_at_experimental_ironmaking.pdf ; https://www.warehamforge.ca/ironsmelting/iron2022/density/density.html
- Silk shell ratio: https://silks.csb.gov.in/aizawl/?p=23 (the 4.5-8 kg figure is derived from the shell ratio, not quoted)
- Medieval mills, costs: https://new.millsarchive.org/from-quern-to-computer-the-history-of-flour-milling/7 ; https://muse.jhu.edu/article/186647/pdf ; https://cistercians.shef.ac.uk/fountains/lands/lands30.php
- Trade and tolls: https://www.worldhistory.org/article/1301
- Smiling curve: https://en.wikipedia.org/wiki/Smiling_curve
- Victoria 3 production methods: https://forum.paradoxplaza.com/forum/threads/victoria-3-dev-diary-5-production-methods.1480760
- Anno 1800 fertility: https://anno-union.com/?p=9773 ; https://pcgamer.com/anno-1800-tips-guide
- Endless Legend resources: https://endlesslegend.wiki.gg/wiki/Luxury_Resources
- Patrician IV: https://www.hookedgamers.com/pc/patrician_iv/review/article-595-2.html
