# Asset work list (confirmed designs only)

Date: 2026-11-16. Korean copy: `asset-worklist.ko.md`.

## 1. Scope and sources

This list is built only from approved decisions: the industry structure spec (four eras, magic power, steampunk fantasy; upgrades and tech tree only as hooks), the goods and tags catalogue (98 goods, 81 facilities, node tags, naming rules, with the 2026-11-16 change that `cut_stone` and `brick` are household goods), the economy-flow spec with its section 12 (request board screen, bonds, town requests by noble houses), and the living-start spec with 7a (chronicle, loading screen, four history events, eras table). It was compared with `data/free/*.csv` (98 goods and 81 facilities, equal to the specs), `data/scenarios/*.ron`, the older `Docs/assets/art-list.md` and `sound-list.md`, the plans `2026-11-11-ui-assets.md` and `2026-11-11-hires-asset-loader.md` (approved, not yet built), `web/public/assets/**` and `web/src`. Anything no confirmed design requires is not listed as an asset; open questions are in section 4.2.

Main finding: **no asset file exists today.** `web/public/assets/` holds only `.gitkeep` files, `README.md` and `present.json` (`[]`). The UI draws code fallbacks (letter chips for goods, colours for terrain, a gold diamond for the player). The file contract (`README.md`, `web/src/assets/manifest.json`) already uses the new 98 goods keys plus `trade_crate` and `regional_specialty`.

## 2. Status legend

- **EXISTS**: file present in `web/public/assets/` and matches a confirmed item.
- **OBSOLETE**: present (file or list entry) for a removed or renamed item.
- **MISSING**: needed by a confirmed design, no file.
- **MISSING (conditional)**: needed only if the UI shows the item as an icon; no confirmed UI does today and no file contract exists.
- **DECISION**: no confirmed art requirement; the open question is in section 4.2.

Production spec in force (`Docs/assets/art-list.md` and the ui-assets plan, section "Decisions after approval"): PNG RGBA, no text, numbers or grades inside images, goods icons shown on a parchment chip. The approved hi-res contract (Plan 7E, to be dispatched on or after 2026-11-16) makes files 4x: goods 96x96 (display 24), towns and caravans 128x128 (display 32), player marker 64x64 (display 16), frame 128x128 with 16 px border, terrain hex 112x128 (display 28x32). `README.md`, `manifest.json` and `art-list.md` still show the native sizes until Plan 7E lands. Tool: local FLUX.2 klein 4B, fitted with `web/scripts/pixel-fit.mjs --hires`. There is no production spec for facility icons.

## 3. Asset tables

### 3.1 Goods icons (98 goods + 2 fallbacks = 100)

Path `goods/<key>.png`, 96x96 file, 24x24 display (Plan 7E; 24x24 native in the old contract). Manifest id `good-<key>`. Until a file exists the UI shows a letter chip (`web/src/assets/goods.ts`). By era the 98 goods are 53 / 16 / 13 / 16. Status of all 100: 0 EXISTS, 100 MISSING, 0 OBSOLETE. Twelve goods keep a key from the old list and have unfinished candidates outside the repo; the other 86 have no candidate and no prompt.

#### Common raw (11; era 1/2/3/4 = 10/0/1/0)

| id | Depicts | Era | Status | Spec | Note |
|---|---|---|---|---|---|
| `good-clay` | Clay; mineral good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-fibre` | Fibre; textile good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-fish` | Fish; fish good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-grain` | Grain; crops good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-livestock` | Livestock; animal good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-ore` | Ore; metal good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-produce` | Produce; crops good, household class necessity | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-salt` | Salt; mineral good, household class necessity | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-stone` | Stone; mineral good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-timber` | Timber; wood good | 1 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |
| `good-aether_stone` | Aether stone; power good; fantasy item, magic or aether motif | 3 | MISSING | goods 2.1 | no candidate; no prompt in art-list.md |

#### Specialty raw (10; era 1/2/3/4 = 10/0/0/0)

| id | Depicts | Era | Status | Spec | Note |
|---|---|---|---|---|---|
| `good-argen` | Argen: a silver-like metal (precious family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-dravine` | Dravine: an amber-like resin stone that carries aether (precious family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-elowen` | Elowen: a healing moss (crop family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-keshite` | Keshite: a gem crystal (precious family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-luneth` | Luneth: a silk cocoon (crop family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-mirel` | Mirel: a tea leaf (crop family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-mythar` | Mythar: a star metal (precious family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-saffra` | Saffra: a spice (crop family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-solith` | Solith: a gold-like metal (precious family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |
| `good-varn` | Varn: a dye root (crop family; coined name) | 1 | MISSING | goods 2.5 | no candidate; no prompt in art-list.md |

#### Material (intermediate) (23; era 1/2/3/4 = 12/3/3/5)

| id | Depicts | Era | Status | Spec | Note |
|---|---|---|---|---|---|
| `good-brick` | Brick; mineral good, household class semi | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-charcoal` | Charcoal; wood good, household class necessity | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-cloth` | Cloth; textile good | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-cut_stone` | Cut stone; mineral good, household class semi | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-flour` | Flour; food good | 1 | MISSING | goods 2.2 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-hides` | Hides; animal good | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-iron` | Iron; metal good | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-leather` | Leather; animal good | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-lumber` | Lumber; wood good | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-malt` | Malt; drink good | 1 | MISSING | goods 2.2 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-meat` | Meat; animal good, household class necessity | 1 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-yarn` | Yarn; textile good | 1 | MISSING | goods 2.2 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-copper` | Copper; metal good | 2 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-glass` | Glass; mineral good | 2 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-paper` | Paper; wood good | 2 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-aether_fuel` | Aether fuel; power good; fantasy item, magic or aether motif | 3 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-rune_gears` | Rune gears; tools good; fantasy item, magic or aether motif | 3 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-sunseed_oil` | Sunseed oil; crops good; fantasy item, magic or aether motif | 3 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-aether_cell` | Aether cell; power good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-alchemic_cement` | Alchemic cement; mineral good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-alchemic_reagent` | Alchemic reagent; mineral good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-mana_wire` | Mana wire; metal good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |
| `good-rune_steel` | Rune steel; metal good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.2 | no candidate; no prompt in art-list.md |

#### Specialty processed (12; era 1/2/3/4 = 5/3/2/2)

| id | Depicts | Era | Status | Spec | Note |
|---|---|---|---|---|---|
| `good-argen_plate` | Argen plate; specialty good, processed from its raw, household class luxury | 1 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-luneth_silk` | Luneth silk; specialty good, processed from its raw, household class luxury | 1 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-saffra_spice` | Saffra spice; specialty good, processed from its raw, household class luxury | 1 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-solith_jewellery` | Solith jewellery; specialty good, processed from its raw, household class luxury | 1 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-varn_cloth` | Varn-dyed cloth; specialty good, processed from its raw, household class luxury | 1 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-argen_fittings` | Argen fittings; specialty good, processed from its raw | 2 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-mirel_tea` | Mirel tea; specialty good, processed from its raw, household class luxury | 2 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-saffra_perfume` | Saffra perfume; specialty good, processed from its raw, household class luxury | 2 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-elowen_elixir` | Elowen elixir; specialty good, processed from its raw, household class luxury | 3 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-keshite_bearings` | Keshite bearings; specialty good, processed from its raw | 3 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-dravine_filament` | Dravine filament; specialty good, processed from its raw | 4 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |
| `good-mythar_alloy` | Mythar alloy; specialty good, processed from its raw | 4 | MISSING | goods 2.6 | no candidate; no prompt in art-list.md |

#### Consumer product (final) (30; era 1/2/3/4 = 13/7/5/5)

| id | Depicts | Era | Status | Spec | Note |
|---|---|---|---|---|---|
| `good-ale` | Ale; drink good, household class semi | 1 | MISSING | goods 2.3 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-bread` | Bread; food good, household class necessity | 1 | MISSING | goods 2.3 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-candles` | Candles; household good, household class necessity | 1 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-cheese` | Cheese; food good, household class necessity | 1 | MISSING | goods 2.3 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-clothes` | Clothes; textile good, household class necessity | 1 | MISSING | goods 2.3 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-cookware` | Cookware; household good, household class necessity | 1 | MISSING | goods 2.3 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-furniture` | Furniture; household good, household class semi | 1 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-pickles` | Pickles; food good, household class necessity | 1 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-porridge` | Porridge; food good, household class necessity | 1 | MISSING | goods 2.3 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-pottery` | Pottery; household good, household class necessity | 1 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-salt_fish` | Salt fish; food good, household class necessity | 1 | MISSING | goods 2.3 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-sausage` | Sausage; food good, household class necessity | 1 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-shoes` | Shoes; textile good, household class necessity | 1 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-books` | Books; household good, household class semi | 2 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-fine_clothes` | Fine clothes; textile good, household class luxury | 2 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-glassware` | Glassware; household good, household class semi | 2 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-mirrors` | Mirrors; household good, household class luxury | 2 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-pastries` | Pastries; food good, household class semi | 2 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-soap` | Soap; household good, household class necessity | 2 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-spirits` | Spirits; drink good, household class semi | 2 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-aether_lamp` | Aether lamp; household good, household class semi; fantasy item, magic or aether motif | 3 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-aether_stove` | Aether stove; household good, household class semi; fantasy item, magic or aether motif | 3 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-canned_food` | Canned food; food good, household class necessity | 3 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-herald_sheet` | Herald sheet; household good, household class semi; fantasy item, magic or aether motif | 3 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-rune_clock` | Rune clock; household good, household class luxury; fantasy item, magic or aether motif | 3 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-gear_cycle` | Gear cycle; vehicle good, household class luxury; fantasy item, magic or aether motif | 4 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-resonance_horn` | Resonance horn; household good, household class luxury; fantasy item, magic or aether motif | 4 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-rune_cutlery` | Rune-steel cutlery; household good, household class luxury; fantasy item, magic or aether motif | 4 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-stitching_engine` | Stitching engine; household good, household class luxury; fantasy item, magic or aether motif | 4 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |
| `good-vigor_tonic` | Vigor tonic; drink good, household class luxury; fantasy item, magic or aether motif | 4 | MISSING | goods 2.3 | no candidate; no prompt in art-list.md |

#### Capital product (final) (12; era 1/2/3/4 = 3/3/2/4)

| id | Depicts | Era | Status | Spec | Note |
|---|---|---|---|---|---|
| `good-barrels` | Barrels; tools good | 1 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-cart` | Cart; vehicle good | 1 | MISSING | goods 2.4 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-hand_tools` | Hand tools; tools good | 1 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-mill_gear` | Mill gear; tools good | 2 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-millstone` | Millstone; tools good | 2 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-wagon` | Wagon; vehicle good | 2 | MISSING | goods 2.4 | candidate set (6 PNG) in D:\AI\pixelgen\hires, outside repo, not delivered |
| `good-aether_conduit` | Aether conduit; tools good; fantasy item, magic or aether motif | 3 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-aether_engine` | Aether engine; tools good; fantasy item, magic or aether motif | 3 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-aether_dynamo` | Aether dynamo; tools good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-precision_runetools` | Precision rune tools; tools good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-rune_frame` | Rune-steel frame; tools good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |
| `good-rune_lathe` | Rune lathe; tools good; fantasy item, magic or aether motif | 4 | MISSING | goods 2.4 | no candidate; no prompt in art-list.md |

#### Fallbacks (2)

| id | Depicts | Era | Status | Spec | Note |
|---|---|---|---|---|---|
| `good-trade-crate` | neutral closed wooden crate with a rope tie; fallback for a key without art | all | MISSING | goods section 6 | candidate in D:\AI\pixelgen\hires (outside repo) |
| `good-regional-specialty` | sealed teal parcel with a gold star seal | all | MISSING | goods section 6 | candidate outside repo; its old use (override for synthetic good `g19_0`) is gone, see D-12 |

### 3.2 Facility icons or illustrations (81)

No UI shows a facility by icon today: `web/src/ui/finance.ts` and `requests.ts` name a facility by its output good and town, in text. The goods spec (section 3, "Correction") says "Facility icons and names scale with it", so icons were expected, but no spec fixes their size, format, or whether one icon covers one facility or one tier. All 81 rows are therefore **needed when the facility UI shows icons**. The id `facility-<key>` is a proposal and is not in the manifest. Facilities by first era: 53 / 7 / 10 / 11. Status of all 81: 0 EXISTS, 81 MISSING (conditional), 0 OBSOLETE. See D-1 and D-11.

#### Raw facilities (12, Primary)

| id | Depicts | Era | Status | Spec |
|---|---|---|---|---|
| `facility-grain_farm` | Grain farm building on plains terrain; makes grain | 1 | MISSING (conditional) | goods 3.2 |
| `facility-produce_farm` | Produce farm building on plains terrain; makes produce | 1 | MISSING (conditional) | goods 3.2 |
| `facility-ranch` | Ranch building on pasture terrain; makes livestock | 1 | MISSING (conditional) | goods 3.2 |
| `facility-hunting_lodge` | Hunting lodge building on forest terrain; makes meat, hides | 1 | MISSING (conditional) | goods 3.2 |
| `facility-fishery` | Fishery building on coast terrain; makes fish | 1 | MISSING (conditional) | goods 3.2 |
| `facility-fibre_farm` | Fibre farm building on plains, pasture terrain; makes fibre | 1 | MISSING (conditional) | goods 3.2 |
| `facility-logging_camp` | Logging camp building on forest terrain; makes timber | 1 | MISSING (conditional) | goods 3.2 |
| `facility-quarry` | Quarry building on hills terrain; makes stone | 1 | MISSING (conditional) | goods 3.2 |
| `facility-clay_pit` | Clay pit building on hills terrain; makes clay | 1 | MISSING (conditional) | goods 3.2 |
| `facility-mine` | Mine building on mountain terrain; makes ore | 1 | MISSING (conditional) | goods 3.2 |
| `facility-salt_works` | Salt works building on coast terrain; makes salt | 1 | MISSING (conditional) | goods 3.2 |
| `facility-aether_mine` | Aether mine building on aether_vein terrain; makes aether_stone | 3 | MISSING (conditional) | goods 3.2 |

#### Specialty raw facilities (10, Primary)

| id | Depicts | Era | Status | Spec |
|---|---|---|---|---|
| `facility-saffra_garden` | Saffra garden site, stands only on a node tagged sp_saffra; makes saffra | 1 | MISSING (conditional) | goods 3.6 |
| `facility-mirel_terrace` | Mirel terrace site, stands only on a node tagged sp_mirel; makes mirel | 1 | MISSING (conditional) | goods 3.6 |
| `facility-luneth_grove` | Luneth grove site, stands only on a node tagged sp_luneth; makes luneth | 1 | MISSING (conditional) | goods 3.6 |
| `facility-varn_field` | Varn field site, stands only on a node tagged sp_varn; makes varn | 1 | MISSING (conditional) | goods 3.6 |
| `facility-elowen_bog` | Elowen bog site, stands only on a node tagged sp_elowen; makes elowen | 1 | MISSING (conditional) | goods 3.6 |
| `facility-solith_mine` | Solith mine site, stands only on a node tagged sp_solith; makes solith | 1 | MISSING (conditional) | goods 3.6 |
| `facility-argen_mine` | Argen mine site, stands only on a node tagged sp_argen; makes argen | 1 | MISSING (conditional) | goods 3.6 |
| `facility-keshite_dig` | Keshite dig site, stands only on a node tagged sp_keshite; makes keshite | 1 | MISSING (conditional) | goods 3.6 |
| `facility-dravine_pit` | Dravine pit site, stands only on a node tagged sp_dravine; makes dravine | 1 | MISSING (conditional) | goods 3.6 |
| `facility-mythar_mine` | Mythar mine site, stands only on a node tagged sp_mythar; makes mythar | 1 | MISSING (conditional) | goods 3.6 |

#### Material facilities (22, Secondary)

| id | Depicts | Era | Status | Spec |
|---|---|---|---|---|
| `facility-mill` | Mill building; makes flour | 1 | MISSING (conditional) | goods 3.3 |
| `facility-malthouse` | Malthouse building; makes malt | 1 | MISSING (conditional) | goods 3.3 |
| `facility-butchery` | Butchery building; makes meat, hides | 1 | MISSING (conditional) | goods 3.3 |
| `facility-tannery` | Tannery building; makes leather | 1 | MISSING (conditional) | goods 3.3 |
| `facility-spinnery` | Spinnery building; makes yarn | 1 | MISSING (conditional) | goods 3.3 |
| `facility-weavery` | Weavery building; makes cloth | 1 | MISSING (conditional) | goods 3.3 |
| `facility-sawmill` | Sawmill building; makes lumber | 1 | MISSING (conditional) | goods 3.3 |
| `facility-charcoal_kiln` | Charcoal kiln building; makes charcoal | 1 | MISSING (conditional) | goods 3.3 |
| `facility-stoneyard` | Stoneyard building; makes cut_stone | 1 | MISSING (conditional) | goods 3.3 |
| `facility-brickworks` | Brickworks building; makes brick | 1 | MISSING (conditional) | goods 3.3 |
| `facility-iron_smelter` | Iron smelter building; makes iron | 1 | MISSING (conditional) | goods 3.3 |
| `facility-copper_smelter` | Copper smelter building; makes copper | 2 | MISSING (conditional) | goods 3.3 |
| `facility-paper_mill` | Paper mill building; makes paper | 2 | MISSING (conditional) | goods 3.3 |
| `facility-glassworks` | Glassworks building; makes glass | 2 | MISSING (conditional) | goods 3.3 |
| `facility-aether_refinery` | Aether refinery building; makes aether_fuel; parallel factory, a separate type beside an older one | 3 | MISSING (conditional) | goods 3.3 |
| `facility-gear_foundry` | Gear foundry building; makes rune_gears; parallel factory, a separate type beside an older one | 3 | MISSING (conditional) | goods 3.3 |
| `facility-oil_press` | Oil press building; makes sunseed_oil | 3 | MISSING (conditional) | goods 3.3 |
| `facility-reagent_works` | Reagent works building; makes alchemic_reagent; parallel factory, a separate type beside an older one | 4 | MISSING (conditional) | goods 3.3 |
| `facility-steelworks` | Steelworks building; makes rune_steel; parallel factory, a separate type beside an older one | 4 | MISSING (conditional) | goods 3.3 |
| `facility-wire_works` | Wire works building; makes mana_wire; parallel factory, a separate type beside an older one | 4 | MISSING (conditional) | goods 3.3 |
| `facility-cement_kiln` | Cement kiln building; makes alchemic_cement | 4 | MISSING (conditional) | goods 3.3 |
| `facility-cell_works` | Cell works building; makes aether_cell; parallel factory, a separate type beside an older one | 4 | MISSING (conditional) | goods 3.3 |

#### Consumer facilities (20, Tertiary)

| id | Depicts | Era | Status | Spec |
|---|---|---|---|---|
| `facility-bakery` | Bakery building; makes bread | 1 | MISSING (conditional) | goods 3.4 |
| `facility-porridge_kitchen` | Porridge kitchen building; makes porridge | 1 | MISSING (conditional) | goods 3.4 |
| `facility-brewery` | Brewery building; makes ale | 1 | MISSING (conditional) | goods 3.4 |
| `facility-dairy` | Dairy building; makes cheese | 1 | MISSING (conditional) | goods 3.4 |
| `facility-fish_salter` | Fish salter building; makes salt_fish | 1 | MISSING (conditional) | goods 3.4 |
| `facility-pickler` | Pickler building; makes pickles | 1 | MISSING (conditional) | goods 3.4 |
| `facility-sausage_maker` | Sausage maker building; makes sausage | 1 | MISSING (conditional) | goods 3.4 |
| `facility-tailor` | Tailor building; makes clothes | 1 | MISSING (conditional) | goods 3.4 |
| `facility-cobbler` | Cobbler building; makes shoes | 1 | MISSING (conditional) | goods 3.4 |
| `facility-potter` | Potter building; makes pottery | 1 | MISSING (conditional) | goods 3.4 |
| `facility-ironmonger` | Ironmonger building; makes cookware | 1 | MISSING (conditional) | goods 3.4 |
| `facility-joinery` | Joinery building; makes furniture | 1 | MISSING (conditional) | goods 3.4 |
| `facility-chandlery` | Chandlery building; makes candles | 1 | MISSING (conditional) | goods 3.4 |
| `facility-printing_house` | Printing house building; makes books | 2 | MISSING (conditional) | goods 3.4 |
| `facility-glassblower` | Glassblower building; makes glassware, mirrors | 2 | MISSING (conditional) | goods 3.4 |
| `facility-cannery` | Cannery building; makes canned_food; parallel factory, a separate type beside an older one | 3 | MISSING (conditional) | goods 3.4 |
| `facility-lampworks` | Lampworks building; makes aether_lamp | 3 | MISSING (conditional) | goods 3.4 |
| `facility-clockmaker` | Clockmaker building; makes rune_clock | 3 | MISSING (conditional) | goods 3.4 |
| `facility-artifice_works` | Artifice works building; makes stitching_engine, gear_cycle; parallel factory, a separate type beside an older one | 4 | MISSING (conditional) | goods 3.4 |
| `facility-apothecary` | Apothecary building; makes vigor_tonic | 4 | MISSING (conditional) | goods 3.4 |

#### Capital facilities (6, Tertiary, core only, strategic)

| id | Depicts | Era | Status | Spec |
|---|---|---|---|---|
| `facility-toolsmith` | Toolsmith building; makes hand_tools | 1 | MISSING (conditional) | goods 3.5 |
| `facility-cooperage` | Cooperage building; makes barrels | 1 | MISSING (conditional) | goods 3.5 |
| `facility-cartwright` | Cartwright building; makes cart | 1 | MISSING (conditional) | goods 3.5 |
| `facility-engine_works` | Engine works building; makes aether_engine, aether_conduit; parallel factory, a separate type beside an older one | 3 | MISSING (conditional) | goods 3.5 |
| `facility-lathe_works` | Lathe works building; makes rune_lathe, precision_runetools; parallel factory, a separate type beside an older one | 4 | MISSING (conditional) | goods 3.5 |
| `facility-heavy_works` | Heavy works building; makes aether_dynamo, rune_frame; parallel factory, a separate type beside an older one | 4 | MISSING (conditional) | goods 3.5 |

#### Specialty processing facilities (11, Tertiary, core only)

| id | Depicts | Era | Status | Spec |
|---|---|---|---|---|
| `facility-spice_house` | Spice house building; makes saffra_spice | 1 | MISSING (conditional) | goods 3.7 |
| `facility-silk_mill` | Silk mill building; makes luneth_silk | 1 | MISSING (conditional) | goods 3.7 |
| `facility-dye_works` | Dye works building; makes varn_cloth | 1 | MISSING (conditional) | goods 3.7 |
| `facility-goldsmith` | Goldsmith building; makes solith_jewellery | 1 | MISSING (conditional) | goods 3.7 |
| `facility-silversmith` | Silversmith building; makes argen_plate | 1 | MISSING (conditional) | goods 3.7 |
| `facility-tea_house` | Tea house building; makes mirel_tea | 2 | MISSING (conditional) | goods 3.7 |
| `facility-perfumery` | Perfumery building; makes saffra_perfume | 2 | MISSING (conditional) | goods 3.7 |
| `facility-lapidary` | Lapidary building; makes keshite_bearings | 3 | MISSING (conditional) | goods 3.7 |
| `facility-elixir_house` | Elixir house building; makes elowen_elixir | 3 | MISSING (conditional) | goods 3.7 |
| `facility-mythar_forge` | Mythar forge building; makes mythar_alloy | 4 | MISSING (conditional) | goods 3.7 |
| `facility-filament_works` | Filament works building; makes dravine_filament | 4 | MISSING (conditional) | goods 3.7 |

### 3.3 Terrain and node-tag tiles (8 in the manifest)

The map is a seeded hex world whose generator makes seven biomes (`web/src/map/gen/climate.ts`: plains, forest, hills, mountain, water, desert, snow). Hex art is decorative; routes keep the engine rules. The catalogue (section 5) fixes six terrain tags (`plains`, `pasture`, `forest`, `hills`, `mountain`, `coast`), `aether_vein` and ten `sp_*` tags, but fixes no map art for them. Today in `data/free/map_nodes.csv`: plains 8, pasture 7, hills 7, forest 6, mountain 5, coast 5, aether_vein 4, and each specialty tag once. Status of the 8 tiles: 0 EXISTS, 8 MISSING (5 required, 3 optional), 0 OBSOLETE. Tags without a tile or symbol: see D-8.

| id | Path | Depicts | Size (Plan 7E) | Need | Status | Spec |
|---|---|---|---|---|---|---|
| `terrain-plains` | `map/terrain/plains.png` | plains (node tag plains) | 112x128 pointy-top hex, display 28x32 | required | MISSING | art-list.md; Plan 7C |
| `terrain-forest` | `map/terrain/forest.png` | forest (node tag forest) | 112x128 pointy-top hex, display 28x32 | required | MISSING | art-list.md; Plan 7C |
| `terrain-hills` | `map/terrain/hills.png` | hills (node tag hills) | 112x128 pointy-top hex, display 28x32 | required | MISSING | art-list.md; Plan 7C |
| `terrain-mountain` | `map/terrain/mountain.png` | mountain (node tag mountain) | 112x128 pointy-top hex, display 28x32 | required | MISSING | art-list.md; Plan 7C |
| `terrain-water` | `map/terrain/water.png` | water, sea (coastline for node tag coast) | 112x128 pointy-top hex, display 28x32 | required | MISSING | art-list.md; Plan 7C |
| `terrain-desert` | `map/terrain/desert.png` | desert (generated biome, no node tag) | 112x128 pointy-top hex, display 28x32 | optional | MISSING | art-list.md; Plan 7C |
| `terrain-snow` | `map/terrain/snow.png` | snow (generated biome, no node tag) | 112x128 pointy-top hex, display 28x32 | optional | MISSING | art-list.md; Plan 7C |
| `terrain-road-overlay` | `map/terrain/road_overlay.png` | road overlay on a tile | 112x128 pointy-top hex, display 28x32 | optional | MISSING | art-list.md; Plan 7C |
| (node tag `pasture`) | none | pasture, grazing land | none | not confirmed | DECISION | goods section 5; D-8 |
| (node tag `aether_vein`) | none | aether vein marker | none | not confirmed | DECISION | industry 6.1; D-8 |
| (node tags `sp_saffra` to `sp_mythar`, 10) | none | specialty site marker (10) | none | not confirmed | DECISION | goods section 5; D-8 |

### 3.4 Map symbols and shared frame (9)

Status: 0 EXISTS, 9 MISSING, 0 OBSOLETE. Candidates for all nine are in `D:\AI\pixelgen\hires` (outside the repo, not delivered). Roads are the road overlay tile in 3.3.

| id | Path | Depicts | Size (Plan 7E) | Status | Spec |
|---|---|---|---|---|---|
| `town-village` | `map/towns/village.png` | Village level symbol | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-city` | `map/towns/city.png` | City level symbol | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-region` | `map/towns/region.png` | Region level symbol | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-nation` | `map/towns/nation.png` | Nation level symbol | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-continent` | `map/towns/continent.png` | Continent level symbol | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `caravan-cart` | `map/caravans/cart.png` | Land caravan (cart) | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `caravan-boat` | `map/caravans/boat.png` | Water caravan (boat) | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `player-marker` | `map/markers/player.png` | Player marker | 64x64 (display 16) | MISSING | art-list.md; ui-assets plan |
| `ui-frame` | `ui/frame.png` | Shared panel frame, nine-slice, empty centre | 128x128, border 16 px (shown 4 px) | MISSING | art-list.md; ui-assets plan |

### 3.5 Screens and panels added by confirmed designs

None of these has a confirmed art requirement. They are text screens in the existing UI style and reuse the goods icons (3.1), the frame (3.4) and the letter-chip fallback.

| Screen or panel | Confirmed in | Art it needs now | Status |
|---|---|---|---|
| Request board (requests within road reach with reward, lot, deadline, distance; Take button; facility posting switch) | economy-flow 6.6; built as text in `web/src/ui/requests.ts` | goods icon per request row (3.1, reused); frame | no new asset; look "left to the builder" (economy-flow 10) |
| Bond and lot display (held lot, bond amount) | economy-flow 6.4, 6.6 | none (text line) | no new asset |
| Town requests by noble houses | economy-flow 6.2 | none; house emblems are not specified | DECISION D-6 |
| Chronicle panel (one text line per history event, 21 languages) | living-start 5.3 | none; placement "left to the builder" (living-start 8) | no new asset; icons D-4 |
| Loading screen during the prehistory | living-start 5.4 | none specified | DECISION D-5 |
| Era indicator | industry 6.1 (four eras); living-start 5.5 (eras table, only era 1 used now) | none specified; no era UI is confirmed | DECISION D-3 |
| History-event icons (crop failure, worked-out mine, new road, boom) | living-start 5.3 (effect and mark are text) | 4 icons only if wanted | DECISION D-4 |
| Tech tree and facility upgrade UI | industry non-goals (separate specs, not written) | none | not confirmed, D-7 |

### 3.6 Era visual identity

Not decided. The industry spec names four eras with motif and power (E1 Craft, muscle; E2 Mill, flow; E3 Engine, aether fuel; E4 Works, aether cells) and the setting "steampunk fantasy, magic as the power source". It gives no palette, tile variants or UI theme per era. Goods icons carry the era feel only through their fantasy names (aether, rune). See D-2.

### 3.7 Audio

No confirmed design adds audio. The six items already planned in `Docs/assets/sound-list.md` and the manifest stay (0 EXISTS, 6 MISSING, 0 OBSOLETE). None of the four specs asks for a new sound (no request-board or chronicle sound is specified).

| id | Path | Depicts | Status | Spec |
|---|---|---|---|---|
| `music-menu` | `audio/music/menu_loop.ogg` | Menu music loop, 60 s | MISSING | sound-list.md |
| `music-game` | `audio/music/game_loop.ogg` | In-game music loop, 96 s | MISSING | sound-list.md |
| `sfx-coin` | `audio/sfx/coin.ogg` | Coin confirmation, 0.30 s | MISSING | sound-list.md |
| `sfx-button` | `audio/sfx/button.ogg` | Button confirmation, 0.08 s | MISSING | sound-list.md |
| `sfx-event` | `audio/sfx/event_alert.ogg` | Event alert chime, 0.80 s | MISSING | sound-list.md |
| `sfx-results` | `audio/sfx/results_fanfare.ogg` | Results fanfare, 3.0 s | MISSING | sound-list.md |

### 3.8 Totals

| Group | Items | EXISTS | MISSING | OBSOLETE | DECISION |
|---|---|---|---|---|---|
| Goods icons (98 + 2 fallbacks) | 100 | 0 | 100 | 0 | D-12 for `regional_specialty` |
| Facility icons | 81 | 0 | 81 (conditional) | 0 | D-1, D-11 |
| Terrain tiles | 8 | 0 | 8 | 0 | 12 tag marks (pasture, aether_vein, 10 specialty) |
| Map symbols and frame | 9 | 0 | 9 | 0 | none |
| Screens and panels | 8 | 0 | 0 | 0 | 8 rows, no art confirmed |
| Audio | 6 | 0 | 6 | 0 | none |
| Old art-list entries | 17 old goods | 0 | 0 | 17 | none |

## 4. Work list

### 4.1 Batches in order

The user's PC makes an image in 30-40 s, with six candidates per asset: about 4 minutes of GPU time per asset, and the user judges review sheets. Efforts are rough.

| Batch | Content | Count | Why this order | Rough effort |
|---|---|---|---|---|
| 0 | Land Plan 7E (hi-res loader, manifest sizes, README, art-list sizes); rewrite `art-list.md` for the 98 goods and drop the old goods and the synthetic mapping | 1 plan, 2 docs | Nothing can be delivered before the contract lands; the art list still describes 29 old goods | 1 Codex task, 1 doc pass |
| 1 | Map symbols and frame: 5 towns, 2 caravans, player marker, frame | 9 | Candidates already exist; every screen uses them; the style sample gate comes first | fit and review, about half a day |
| 2 | Fallbacks `trade_crate` and, if kept (D-12), `regional_specialty` | 1-2 | Used whenever a key has no art; candidates exist | small |
| 3 | Era-1 goods: 10 raw, 10 specialty raw, 12 material, 5 specialty processed, 13 consumer, 3 capital (53). Twelve already have candidates | 53 | Era 1 is the only era the game runs now (living-start 5.5); the markets and the request board show these goods | 41 new prompts, about 41 x 6 images (about 4 h GPU), 3 review sheets |
| 4 | Terrain: plains first as the seam test, then forest, hills, mountain, water; optional road overlay, desert, snow | 5 (+3) | Waits for Plan 7C Task 2/2b approval (ui-assets plan, Task 5); decorative only | one seam test, then 4 tiles |
| 5 | Era-2 goods | 16 | First era after era 1 (step 3b: start era choice) | about 1.5 h GPU, 1-2 sheets |
| 6 | Era-3 goods (aether fuel, rune gears, lamps, engines) | 13 | Needs a fixed aether look first (D-2) | about 1.2 h GPU, 1 sheet |
| 7 | Era-4 goods | 16 | Last era | about 1.5 h GPU, 1-2 sheets |
| 8 | Facility icons: era 1 first (53), then eras 2-4 (28) | 81 | Only after D-1 and D-11 are decided | the largest batch, about the size of all goods again |
| 9 | Audio: 2 music loops, 4 effects | 6 | Independent of art; the user generates in ElevenLabs | user time; 6 prompts exist |

Batches 3, 5, 6, 7 cover all 98 goods (53 + 16 + 13 + 16).

### 4.2 Needs decision (not confirmed; not invented as assets)

- **D-1 Facility icons.** Does the UI show facilities by icon? If yes: one icon per facility (81), one per tier, or the output good's icon on a building frame? One image for all eras, or one per era (a facility changes recipe by era)?
- **D-2 Era visual identity.** Palette, tile variants or UI theme per era; how aether (E3) and aether cells (E4) look. The 12-colour palette was dropped by the hi-res decision, so no shared palette rule exists now.
- **D-3 Era indicator.** Is there an era badge, where, and with art? The eras table has numbers only; choosing a start era is step 3b.
- **D-4 Chronicle and history events.** Where does the chronicle appear, and do the four event kinds get icons? The spec says one text line each.
- **D-5 Loading screen.** Plain progress text, or an illustration with tips? The spec only says a loading screen shows.
- **D-6 Request board look.** Icons for poster kinds (facility, town) or noble-house emblems? The spec leaves the look to the builder.
- **D-7 Tech tree and upgrade UI.** The research and upgrade specs are not written. Icons for the two upgrade tracks (output, quality), tech nodes and upgrade-part display wait for them.
- **D-8 Node-tag marks and tile set.** Does the map mark `pasture`, `aether_vein` and the ten specialty sites with a symbol? The generator makes biomes (desert and snow have no tag; pasture and coast are no biome). Decide whether tiles follow biomes or tags, and keep or drop desert and snow.
- **D-9 Tag badges.** Do `licensed`, `made_to_order`, `capital`, `upgrade_part` and the class (necessity, semi, luxury) get badges? Today they are text.
- **D-10 Grade display.** Grades stay text, as the specs and art-list say; please confirm.
- **D-11 Facility icon size contract.** Needed with D-1 before batch 8 (manifest, loader and `check-assets` need new entries).
- **D-12 `regional_specialty`.** The synthetic goods it was made for are removed (goods section 6), but the catalogue still counts it. Keep it as a general specialty mark, or drop it.

## 5. Obsolete files to remove or rename

No file in `web/public/assets/` is obsolete (there are none). These items are obsolete:

1. `Docs/assets/art-list.md` and `art-list.ko.md`:
   - The "Complete goods coverage" section (29 base goods, 1,000 synthetic goods, the `g1_0`, `g6_0`, `g19_0` mapping): remove; synthetic goods are gone.
   - The 17 prompt entries for removed keys: `wheat` (now `grain`), `barley` (`grain`), `iron_ore` and `copper_ore` (`ore`), `wool` and `linen` (`fibre`, `yarn`, `cloth`), `iron_tools` (`hand_tools`), `iron_bar` (`iron`), `copper_bar` (`copper`), `beans`, `vegetables`, `dried_beans`, `pickled_vegetables` (`produce`, `pickles`), `spice` (`saffra`), `silk` (`luneth`), `amber` (`dravine`), `fur` (removed; hunting gives hides).
   - The count "45 required PNG" (now 9 map symbols and frame, 100 goods, terrain 5 + 3).
   - Keep and reuse the prompts of the 12 kept keys: bread, flour, malt, yarn, clothes, ale, cookware, cart, wagon, porridge, cheese, salt_fish.
2. `Docs/assets/asset-log.md`: 17 planned rows for removed goods (`good-wheat`, `good-barley`, `good-iron_ore`, `good-copper_ore`, `good-wool`, `good-linen`, `good-iron_tools`, `good-beans`, `good-vegetables`, `good-spice`, `good-silk`, `good-fur`, `good-amber`, `good-iron_bar`, `good-copper_bar`, `good-pickled_vegetables`, `good-dried_beans`); add rows for the new goods when they are made.
3. `D:\AI\pixelgen\hires\good-<old key>_0..5.png` for the same 17 keys (102 candidate files, outside the repo): do not fit or deliver; delete when convenient. The `klein` and `klein-r2` folders hold the raw versions.
4. `web/public/assets/README.md` and `web/src/assets/manifest.json`: sizes stay native until Plan 7E; the goods keys already match the 98.

## 6. Decisions made by the user (2026-11-16)

These settle section 4.2. They override the "Needs decision" entries above.

| Id | Decision | What it adds or removes |
|---|---|---|
| D-1 | **A unique picture for every facility** (81). | Batch 8 is 81 bespoke facility icons. |
| D-11 | Size contract (planner's call, following D-1): the same hi-res contract as goods icons (Plan 7E). | Manifest/loader/`check-assets` get a `facilities` group. |
| D-2 | **Per-era variants of tiles and icons.** | Each era gets its own variant set of terrain tiles and of goods/facility icons. Era 1 is drawn first; era 2-4 variants are made with step 3b (eras in play). |
| D-3 | **Era indicator deferred to step 3b.** | No asset now. |
| D-4 | **Four history-event icons** (crop failure, worked-out mine, new road, boom), used in the chronicle and as map marks. | +4 icons. |
| D-5 | **Loading screen: one key illustration + tips.** | +1 large illustration (reusable on the title screen); tip strings in 21 languages. |
| D-6 | **Noble-house heraldry on the request board.** | One emblem per noble house. Planner's note: build emblems from parts (shield shape x tincture x charge) so full scale needs no hand-drawn emblem per house; the parts list is the asset. |
| D-7 | **Tech/upgrade UI art deferred** until the research and upgrade specs exist. | No asset now. |
| D-8 | **Tiles follow node tags.** | One tile per terrain tag plus `aether_vein` and the 10 specialty tags; desert and snow tiles dropped. Needs an engine/map-generator change so every hex carries a tag-based biome (to be planned in the engine sessions). |
| D-9 | **Four small tag badges** (`licensed`, `made_to_order`, `capital`, `upgrade_part`). | +4 badges. |
| D-10 | **Quality grades as star/pip icons.** | +3 grade icons. |
| D-12 | **Drop `regional_specialty`.** | Goods icons: 98 + `trade_crate` = 99. |
