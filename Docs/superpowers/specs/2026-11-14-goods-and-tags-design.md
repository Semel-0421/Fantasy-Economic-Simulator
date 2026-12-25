# Goods, tags and facilities catalogue

Date: 2026-11-14. Status: approved by the user on 2026-11-14. Korean copy: `2026-11-14-goods-and-tags-design.ko.md`.

Step 2 of three. It follows `2026-11-14-industry-structure-design.md` (approved) and fixes the catalogue:
every good with its key, names, stage, category, era, class and tags; every facility with its recipes by
era; node tags. It changes no engine code and no data file. The CSV files change in step 3a together with
the engine, because today's engine cannot read the new columns. The coding is done by Sonnet agents from a
plan written after this document is approved. **[User]**

**[User]** marks the user's decisions; **[Call]** marks the planner's proposals.

## 1. Naming

- Necessities and their materials, and the basic materials and equipment of eras 1 and 2, carry real-world
  names (bread, lumber, iron, hand tools), so a new player reads them at once. **[User]**
- Everything else carries fantasy names: power, the industrial goods and consumer goods of eras 3 and 4,
  specialties. **[User]**
- Fantasy names are descriptive (aether lamp, rune steel), so they translate into all 21 UI languages and
  hint at their use. Only the ten specialty raws are coined words, written by sound in each language.
  **[User]**
- **[Call]** Common-lane goods of eras 1 and 2 keep real names even when they are luxuries (mirrors, fine
  clothes). Canned food keeps a real name because it is a necessity.
- **[Call]** A processed specialty is named after its raw (saffra perfume), so the link is visible.
- The spec gives English and Korean names. The other 19 languages are translated from English by the
  builder; coined words are written by sound.

## 2. Goods (98)

Columns: key; English; Korean; category; era; class; tags. `class` is empty for goods households never buy.
Stage is the table's heading.

**[User, 2026-11-16]** `cut_stone` and `brick` are bought by households too (building and repairing homes):
class `semi`, tags `capital, consumer` (economy-flow Task 8d; DEC-138).

### 2.1 Common raw (11)

| Key | English | Korean | Category | Era | Class | Tags | Terrain |
|---|---|---|---|---|---|---|---|
| `grain` | Grain | 곡물 | crops | 1 | | | plains |
| `produce` | Produce | 채소·과일 | crops | 1 | necessity | consumer | plains |
| `livestock` | Livestock | 가축 | animal | 1 | | | pasture |
| `fish` | Fish | 생선 | fish | 1 | | | coast |
| `fibre` | Fibre | 섬유 | textile | 1 | | | plains, pasture |
| `timber` | Timber | 원목 | wood | 1 | | | forest |
| `stone` | Stone | 석재 | mineral | 1 | | | hills |
| `clay` | Clay | 점토 | mineral | 1 | | | hills |
| `ore` | Ore | 광석 | metal | 1 | | | mountain |
| `salt` | Salt | 소금 | mineral | 1 | necessity | consumer | coast |
| `aether_stone` | Aether stone | 에테르석 | power | 3 | | | aether_vein |

### 2.2 Material (23)

| Key | English | Korean | Category | Era | Class | Tags |
|---|---|---|---|---|---|---|
| `flour` | Flour | 밀가루 | food | 1 | | |
| `malt` | Malt | 맥아 | drink | 1 | | |
| `meat` | Meat | 고기 | animal | 1 | necessity | consumer |
| `hides` | Hides | 원피 | animal | 1 | | |
| `leather` | Leather | 가죽 | animal | 1 | | |
| `yarn` | Yarn | 실 | textile | 1 | | |
| `cloth` | Cloth | 천 | textile | 1 | | |
| `lumber` | Lumber | 목재 | wood | 1 | | |
| `charcoal` | Charcoal | 숯 | wood | 1 | necessity | consumer |
| `cut_stone` | Cut stone | 다듬은 돌 | mineral | 1 | semi | capital, consumer |
| `brick` | Brick | 벽돌 | mineral | 1 | semi | capital, consumer |
| `iron` | Iron | 철 | metal | 1 | | |
| `copper` | Copper | 구리 | metal | 2 | | |
| `paper` | Paper | 종이 | wood | 2 | | |
| `glass` | Glass | 유리 | mineral | 2 | | |
| `aether_fuel` | Aether fuel | 에테르 연료 | power | 3 | | power |
| `rune_gears` | Rune gears | 룬 톱니 | tools | 3 | | capital |
| `sunseed_oil` | Sunseed oil | 해씨 기름 | crops | 3 | | |
| `rune_steel` | Rune steel | 룬강철 | metal | 4 | | |
| `alchemic_reagent` | Alchemic reagent | 연금 시약 | mineral | 4 | | |
| `mana_wire` | Mana wire | 마력선 | metal | 4 | | |
| `alchemic_cement` | Alchemic cement | 연금 시멘트 | mineral | 4 | | capital |
| `aether_cell` | Aether cell | 에테르 전지 | power | 4 | | power |

### 2.3 Consumer product (30)

| Key | English | Korean | Category | Era | Class | Tags |
|---|---|---|---|---|---|---|
| `bread` | Bread | 빵 | food | 1 | necessity | consumer |
| `porridge` | Porridge | 죽 | food | 1 | necessity | consumer |
| `cheese` | Cheese | 치즈 | food | 1 | necessity | consumer |
| `salt_fish` | Salt fish | 절인 생선 | food | 1 | necessity | consumer |
| `sausage` | Sausage | 소시지 | food | 1 | necessity | consumer |
| `pickles` | Pickles | 절임 | food | 1 | necessity | consumer |
| `ale` | Ale | 에일 | drink | 1 | semi | consumer |
| `clothes` | Clothes | 옷 | textile | 1 | necessity | consumer |
| `shoes` | Shoes | 신발 | textile | 1 | necessity | consumer |
| `pottery` | Pottery | 도기 | household | 1 | necessity | consumer |
| `cookware` | Cookware | 조리 도구 | household | 1 | necessity | consumer |
| `candles` | Candles | 양초 | household | 1 | necessity | consumer |
| `furniture` | Furniture | 가구 | household | 1 | semi | consumer, made_to_order |
| `pastries` | Pastries | 과자 | food | 2 | semi | consumer |
| `spirits` | Spirits | 증류주 | drink | 2 | semi | consumer, licensed |
| `fine_clothes` | Fine clothes | 고급 옷 | textile | 2 | luxury | consumer |
| `soap` | Soap | 비누 | household | 2 | necessity | consumer |
| `books` | Books | 책 | household | 2 | semi | consumer |
| `glassware` | Glassware | 유리 그릇 | household | 2 | semi | consumer |
| `mirrors` | Mirrors | 거울 | household | 2 | luxury | consumer |
| `canned_food` | Canned food | 통조림 | food | 3 | necessity | consumer |
| `aether_stove` | Aether stove | 에테르 난로 | household | 3 | semi | consumer |
| `aether_lamp` | Aether lamp | 에테르 등 | household | 3 | semi | consumer |
| `herald_sheet` | Herald sheet | 전령지 | household | 3 | semi | consumer |
| `rune_clock` | Rune clock | 룬 시계 | household | 3 | luxury | consumer |
| `rune_cutlery` | Rune-steel cutlery | 룬강철 식기 | household | 4 | luxury | consumer |
| `resonance_horn` | Resonance horn | 공명 축음기 | household | 4 | luxury | consumer |
| `stitching_engine` | Stitching engine | 재봉 기관 | household | 4 | luxury | consumer |
| `gear_cycle` | Gear cycle | 톱니 자전거 | vehicle | 4 | luxury | consumer |
| `vigor_tonic` | Vigor tonic | 활력 강장제 | drink | 4 | luxury | consumer, licensed |

### 2.4 Capital product (12)

| Key | English | Korean | Category | Era | Class | Tags |
|---|---|---|---|---|---|---|
| `hand_tools` | Hand tools | 수공구 | tools | 1 | | capital, licensed |
| `barrels` | Barrels | 통 | tools | 1 | | capital |
| `cart` | Cart | 수레 | vehicle | 1 | | capital, made_to_order |
| `mill_gear` | Mill gear | 방아 톱니 | tools | 2 | | capital |
| `millstone` | Millstone | 맷돌 | tools | 2 | | capital |
| `wagon` | Wagon | 짐마차 | vehicle | 2 | | capital, made_to_order |
| `aether_engine` | Aether engine | 에테르 기관 | tools | 3 | | capital |
| `aether_conduit` | Aether conduit | 에테르 도관 | tools | 3 | | capital |
| `rune_lathe` | Rune lathe | 룬 선반 | tools | 4 | | capital |
| `precision_runetools` | Precision rune tools | 정밀 룬공구 | tools | 4 | | capital |
| `aether_dynamo` | Aether dynamo | 에테르 발전기 | tools | 4 | | capital |
| `rune_frame` | Rune-steel frame | 룬강철 골조 | tools | 4 | | capital |

`cart` and `wagon` stay the merchants' vehicles as today. `hand_tools` keeps the licence that `iron_tools`
has today.

### 2.5 Specialty raw (10)

All era 1, category `specialty`, class `luxury`, tags `consumer` plus the family tag. Each grows or is dug
only at nodes with its own tag (`sp_<key>`).

| Key | English | Korean | Family | What it is |
|---|---|---|---|---|
| `saffra` | Saffra | 사프라 | crop | a spice |
| `mirel` | Mirel | 미렐 | crop | a tea leaf |
| `luneth` | Luneth | 루네스 | crop | a silk cocoon |
| `varn` | Varn | 바른 | crop | a dye root |
| `elowen` | Elowen | 엘로웬 | crop | a healing moss |
| `solith` | Solith | 솔리스 | precious | a gold-like metal |
| `argen` | Argen | 아르젠 | precious | a silver-like metal |
| `keshite` | Keshite | 케시트 | precious | a gem crystal |
| `dravine` | Dravine | 드라빈 | precious | an amber-like resin stone that carries aether |
| `mythar` | Mythar | 미타르 | precious | a star metal |

### 2.6 Specialty processed (12)

All category `specialty`.

| Key | English | Korean | Era | Class | Tags |
|---|---|---|---|---|---|
| `saffra_spice` | Saffra spice | 사프라 향신료 | 1 | luxury | consumer, crop |
| `luneth_silk` | Luneth silk | 루네스 비단 | 1 | luxury | consumer, crop |
| `varn_cloth` | Varn-dyed cloth | 바른 염색 천 | 1 | luxury | consumer, crop |
| `solith_jewellery` | Solith jewellery | 솔리스 장신구 | 1 | luxury | consumer, precious, licensed |
| `argen_plate` | Argen plate | 아르젠 식기 | 1 | luxury | consumer, precious |
| `mirel_tea` | Mirel tea | 미렐 차 | 2 | luxury | consumer, crop |
| `saffra_perfume` | Saffra perfume | 사프라 향수 | 2 | luxury | consumer, crop |
| `argen_fittings` | Argen fittings | 아르젠 부속 | 2 | | precious, capital, upgrade_part |
| `elowen_elixir` | Elowen elixir | 엘로웬 영약 | 3 | luxury | consumer, crop, licensed |
| `keshite_bearings` | Keshite bearings | 케시트 베어링 | 3 | | precious, capital, upgrade_part |
| `mythar_alloy` | Mythar alloy | 미타르 합금 | 4 | | precious, capital, upgrade_part |
| `dravine_filament` | Dravine filament | 드라빈 필라멘트 | 4 | | precious, capital, upgrade_part |

### 2.7 Counts

| Stage | Count | E1 / E2 / E3 / E4 |
|---|---|---|
| Common raw | 11 | 10 / 0 / 1 / 0 |
| Material | 23 | 12 / 3 / 3 / 5 |
| Consumer product | 30 | 13 / 7 / 5 / 5 |
| Capital product | 12 | 3 / 3 / 2 / 4 |
| Specialty raw | 10 | 10 / 0 / 0 / 0 |
| Specialty processed | 12 | 5 / 3 / 2 / 2 |
| **Total** | **98** | **53 / 16 / 13 / 16** |

### 2.8 Animal goods **[User]**

Meat and hides come from two sources, ranching and hunting, and both have several uses.

```
ranch (pasture) ──► livestock ──► butchery ──► meat + hides
                         ├──► dairy (cheese)
                         └──► chandlery (candles)
hunting lodge (forest) ─────────────────────► meat + hides   (no livestock step)

meat  ──► households, sausage maker, cannery (E3)
hides ──► tannery (+ salt) ──► leather
leather ──► cobbler (shoes), tailor (clothes, fine clothes), joinery (furniture),
            printing house (books), cartwright (wagon, E2), artifice works (E4)
```

- **[Call]** Hunting is a raw facility that gives meat and hides straight away, at about a third of a
  ranch's volume, on forest nodes. It needs no livestock, so forest regions without pasture still make
  leather. Hunted meat comes out at mixed grades (Low to High), ranch meat mostly Mid.
- **[Call]** `hides` is a new material (98 goods). It keeps tanning a step of its own and lets two
  sources feed one tannery. Fur stays out: no rule would tell it apart from hides.

Categories (13): crops, animal, fish, wood, mineral, metal, textile, food, drink, household, tools, vehicle,
power, plus specialty (14 with it).

Tags in use: `consumer`, `capital`, `power`, `crop`, `precious`, `upgrade_part`, `licensed`,
`made_to_order`. Each has a rule in the structure spec, section 6.7.

## 3. Facilities (81)

**Correction to the structure spec. [Call]** It estimated about 45 facility types. The engine runs one
recipe per facility, and the user's rule is one processing path per final product, so nearly every good
needs its own facility type. The catalogue lands at 81 (today: 28 facilities for 29 goods). Facility icons
and names scale with it.

### 3.1 The standard ladder

Unless a row says otherwise, a facility's recipe changes by era like this. **[Call]**

| Era | Inputs (`in`) | Output | Upkeep goods (`aid`) |
|---|---|---|---|
| E1 | as listed | x1 | `hand_tools` |
| E2 | as listed | x1.5 | `hand_tools`, `mill_gear` |
| E3 | as listed + `aether_fuel` | x2.5 | `rune_gears` |
| E4 | as listed + `aether_cell` (not fuel) | x4 | `precision_runetools` |

- A facility that first exists in a later era starts on that era's rung; if its listed inputs already
  include a power good, the ladder adds none.
- `aid` keeps today's meaning (DEC-081): bought when it can be, and without it output falls. This is the
  goods upkeep of real industry (ironwork as a running cost).
- Farms keep their own seed as `aid` (grain farm: grain; produce farm: produce), as today.
- A row's "Changes" column lists what a later era adds beyond the ladder (a new output, an extra input).

### 3.2 Raw facilities (12, tier Primary)

| Key | English | Korean | Terrain | Era | Output |
|---|---|---|---|---|---|
| `grain_farm` | Grain farm | 곡물 농장 | plains | 1 | grain |
| `produce_farm` | Produce farm | 채소 농장 | plains | 1 | produce |
| `ranch` | Ranch | 목장 | pasture | 1 | livestock |
| `hunting_lodge` | Hunting lodge | 사냥막 | forest | 1 | meat, hides |
| `fishery` | Fishery | 어장 | coast | 1 | fish |
| `fibre_farm` | Fibre farm | 섬유 농장 | plains, pasture | 1 | fibre |
| `logging_camp` | Logging camp | 벌목장 | forest | 1 | timber |
| `quarry` | Quarry | 채석장 | hills | 1 | stone |
| `clay_pit` | Clay pit | 점토 채취장 | hills | 1 | clay |
| `mine` | Mine | 광산 | mountain | 1 | ore |
| `salt_works` | Salt works | 염전 | coast | 1 | salt |
| `aether_mine` | Aether mine | 에테르 광산 | aether_vein | 3 | aether_stone |

`mine` and `aether_mine` are state-owned and strategic, as the two mines are today.

### 3.3 Material facilities (22, tier Secondary)

"P" marks a parallel factory (structure spec 6.4): a separate type that runs beside an older one.

| Key | English | Korean | Era | Inputs | Output | Changes |
|---|---|---|---|---|---|---|
| `mill` | Mill | 제분소 | 1 | grain | flour | |
| `malthouse` | Malthouse | 맥아 제조소 | 1 | grain | malt | |
| `butchery` | Butchery | 도축장 | 1 | livestock | meat, hides | |
| `tannery` | Tannery | 무두질 공방 | 1 | hides, salt | leather | |
| `spinnery` | Spinnery | 방적소 | 1 | fibre | yarn | |
| `weavery` | Weavery | 직조소 | 1 | yarn | cloth | |
| `sawmill` | Sawmill | 제재소 | 1 | timber | lumber | |
| `charcoal_kiln` | Charcoal kiln | 숯가마 | 1 | timber | charcoal | |
| `stoneyard` | Stoneyard | 석공소 | 1 | stone | cut_stone | E2+: + iron in, + millstone out |
| `brickworks` | Brickworks | 벽돌 공장 | 1 | clay, charcoal | brick | |
| `iron_smelter` | Iron smelter | 철 제련소 | 1 | ore, charcoal | iron | |
| `copper_smelter` | Copper smelter | 구리 제련소 | 2 | ore, charcoal | copper | |
| `paper_mill` | Paper mill | 제지소 | 2 | fibre, timber | paper | |
| `glassworks` | Glassworks | 유리 공장 | 2 | stone, charcoal | glass | |
| `aether_refinery` P | Aether refinery | 에테르 정제소 | 3 | aether_stone, charcoal | aether_fuel | no power line |
| `gear_foundry` P | Gear foundry | 톱니 주조소 | 3 | iron, copper, aether_fuel | rune_gears | |
| `oil_press` | Oil press | 착유소 | 3 | produce, aether_fuel | sunseed_oil | |
| `reagent_works` P | Reagent works | 시약 공장 | 4 | salt, stone, aether_fuel | alchemic_reagent | no cell line |
| `steelworks` P | Steelworks | 제강소 | 4 | iron, alchemic_reagent, aether_fuel | rune_steel | no cell line |
| `wire_works` P | Wire works | 전선 공장 | 4 | copper, cloth, aether_fuel | mana_wire | no cell line |
| `cement_kiln` | Cement kiln | 시멘트 가마 | 4 | stone, clay, aether_fuel | alchemic_cement | no cell line |
| `cell_works` P | Cell works | 전지 공장 | 4 | aether_stone, copper, alchemic_reagent | aether_cell | no cell line |

The iron and copper smelters and the steelworks are strategic, as the smelters are today.

### 3.4 Consumer facilities (20, tier Tertiary)

| Key | English | Korean | Era | Inputs | Output | Changes |
|---|---|---|---|---|---|---|
| `bakery` | Bakery | 제빵소 | 1 | flour | bread | E2+: + produce in, + pastries out |
| `porridge_kitchen` | Porridge kitchen | 죽 가게 | 1 | grain | porridge | |
| `brewery` | Brewery | 양조장 | 1 | malt | ale | E2+: + charcoal in, + spirits out; aid barrels |
| `dairy` | Dairy | 낙농장 | 1 | livestock, salt | cheese | |
| `fish_salter` | Fish salter | 생선 절임소 | 1 | fish, salt | salt_fish | aid barrels |
| `pickler` | Pickler | 절임 공방 | 1 | produce, salt | pickles | aid barrels |
| `sausage_maker` | Sausage maker | 소시지 공방 | 1 | meat, salt | sausage | |
| `tailor` | Tailor | 재단소 | 1 | cloth, leather | clothes | E2+: + fine_clothes out |
| `cobbler` | Cobbler | 제화점 | 1 | leather | shoes | |
| `potter` | Potter | 도공방 | 1 | clay, charcoal | pottery | |
| `ironmonger` | Ironmonger | 철물 공방 | 1 | iron | cookware | E3+: + aether_stove out; E4: + rune_steel in, + rune_cutlery out |
| `joinery` | Joinery | 가구 공방 | 1 | lumber, leather, cloth | furniture | |
| `chandlery` | Chandlery | 양초 공방 | 1 | livestock, fibre | candles | E2+: + salt in, + soap out |
| `printing_house` | Printing house | 인쇄소 | 2 | paper, leather | books | E3+: + sunseed_oil in, + herald_sheet out |
| `glassblower` | Glassblower | 유리 세공소 | 2 | glass, copper, charcoal | glassware, mirrors | |
| `cannery` P | Cannery | 통조림 공장 | 3 | meat, produce, iron, aether_fuel | canned_food | beside the pickler and sausage maker |
| `lampworks` | Lampworks | 등 공방 | 3 | glass, copper, aether_fuel | aether_lamp | E4: mana_wire in place of copper |
| `clockmaker` | Clockmaker | 시계 공방 | 3 | rune_gears, copper, glass | rune_clock | E4: + mana_wire in, + resonance_horn out |
| `artifice_works` P | Artifice works | 기교 공장 | 4 | rune_steel, rune_gears, leather, aether_cell | stitching_engine, gear_cycle | |
| `apothecary` | Apothecary | 약제소 | 4 | produce, alchemic_reagent, glass | vigor_tonic | |

### 3.5 Capital facilities (6, tier Tertiary, `core_only`, strategic)

| Key | English | Korean | Era | Inputs | Output | Changes |
|---|---|---|---|---|---|---|
| `toolsmith` | Toolsmith | 공구 대장간 | 1 | iron, lumber | hand_tools | E2+: + charcoal in, + mill_gear out |
| `cooperage` | Cooperage | 통 공방 | 1 | lumber, iron | barrels | |
| `cartwright` | Cartwright | 수레 공방 | 1 | lumber, iron | cart | E2+: + leather in, + wagon out |
| `engine_works` P | Engine works | 기관 공장 | 3 | iron, copper, rune_gears, aether_fuel | aether_engine, aether_conduit | beside the toolsmith |
| `lathe_works` P | Lathe works | 선반 공장 | 4 | rune_steel, rune_gears, mana_wire, aether_cell | rune_lathe, precision_runetools | beside the toolsmith |
| `heavy_works` P | Heavy works | 중공업 공장 | 4 | rune_steel, mana_wire, rune_gears, aether_cell | aether_dynamo, rune_frame | |

### 3.6 Specialty raw facilities (10, tier Primary)

One per specialty raw, era 1, standing only on a node with the tag `sp_<key>`. Ladder as in 3.1.

| Key | English | Korean | Output |
|---|---|---|---|
| `saffra_garden` | Saffra garden | 사프라 재배지 | saffra |
| `mirel_terrace` | Mirel terrace | 미렐 다원 | mirel |
| `luneth_grove` | Luneth grove | 루네스 숲 | luneth |
| `varn_field` | Varn field | 바른 밭 | varn |
| `elowen_bog` | Elowen bog | 엘로웬 습지 | elowen |
| `solith_mine` | Solith mine | 솔리스 광산 | solith |
| `argen_mine` | Argen mine | 아르젠 광산 | argen |
| `keshite_dig` | Keshite dig | 케시트 채굴장 | keshite |
| `dravine_pit` | Dravine pit | 드라빈 채취장 | dravine |
| `mythar_mine` | Mythar mine | 미타르 광산 | mythar |

### 3.7 Specialty processing facilities (11, tier Tertiary, `core_only`)

Each takes one specialty raw as its main input and common goods beside it. May stand in any city.

| Key | English | Korean | Era | Inputs | Output | Changes |
|---|---|---|---|---|---|---|
| `spice_house` | Spice house | 향신료 공방 | 1 | saffra, salt | saffra_spice | |
| `silk_mill` | Silk mill | 비단 공방 | 1 | luneth, charcoal | luneth_silk | |
| `dye_works` | Dye works | 염색 공방 | 1 | varn, cloth, salt | varn_cloth | |
| `goldsmith` | Goldsmith | 금세공소 | 1 | solith, keshite, charcoal | solith_jewellery | two specialties |
| `silversmith` | Silversmith | 은세공소 | 1 | argen, charcoal | argen_plate | E2+: + copper in, + argen_fittings out |
| `tea_house` | Tea house | 제다소 | 2 | mirel, charcoal, paper | mirel_tea | |
| `perfumery` | Perfumery | 향수 공방 | 2 | saffra, spirits, glass | saffra_perfume | |
| `lapidary` | Lapidary | 보석 세공소 | 3 | keshite, rune_gears, aether_fuel | keshite_bearings | |
| `elixir_house` | Elixir house | 영약 공방 | 3 | elowen, spirits, glass, aether_fuel | elowen_elixir | |
| `mythar_forge` | Mythar forge | 미타르 대장간 | 4 | mythar, rune_steel, alchemic_reagent, aether_cell | mythar_alloy | |
| `filament_works` | Filament works | 필라멘트 공장 | 4 | dravine, mana_wire, aether_cell | dravine_filament | |

## 4. Numbers: rules for the builder **[Call]**

The catalogue fixes what connects to what. Quantities and prices are generated from these rules, then tuned.

**Raw base prices (mid grade, coins):** grain 10, produce 6, livestock 30, fish 12, fibre 14, timber 12,
stone 10, clay 8, ore 20, salt 12, aether_stone 40. Specialty raws: crops 40-60, precious 60-120
(mythar highest).

**Yield (units out per unit of main input):**

| Step | Yield |
|---|---|
| Smelting, refining (ore, aether stone) | 0.5 |
| Milling, sawing, spinning, weaving, cutting | 0.8-1.2 |
| Baking, brewing, cooking | 1.2-1.8 |
| Assembly (products with 3+ inputs) | 0.3-0.5 of the main input |
| Specialty processing | 0.5 |

**Scale:** an E1 material or consumer facility takes about 30 units of its main input a week, a raw
facility gives 40-120 a week (as today's farms and mines do), a capital facility makes 3-8 units a week.

**Price of a made good:** the value of its inputs per unit of output, times a markup: material 1.3,
everyday product 1.5, high-value product and capital good 2.0, specialty processed 2.5; rounded to a whole
coin.

**Grades:** food, drink and specialty outputs spread over grades as bread and ale do today; others give
Mid.

**Demand:** `base_demand` of consumer goods follows today's scale (necessities 8-25, semi 5-12, luxury
3-6); specialty raws 2-4.

A test checks the generated data: every `in` good is produced by some facility of the same or an earlier
era; input counts stay within the budget of structure spec 6.4; every facility earns more than its inputs
and upkeep cost at base prices; no good is without a use.

## 5. Node tags

Terrain tags (6): `plains`, `pasture`, `forest`, `hills`, `mountain`, `coast`. Power: `aether_vein`.
Specialty: ten tags `sp_saffra` .. `sp_mythar`. The old `smithing` tag goes (it becomes nothing: tools are
no longer a specialty).

**Free-mode world (36 nodes).** **[Call]**
- Every village and hamlet (20) carries one or two terrain tags; each terrain tag appears on both continents. **[amended 2026-12-25, approved by the user]** From the tile map on terrain tags are read from tiles here as well, and the rules on both continents and on `coast` (below) become checks of the map tool (tile design, 7.1).
- Each specialty tag is on exactly one village or hamlet: five on Aurelia (saffra, mirel, luneth, varn,
  solith) and five on Borealis (elowen, argen, keshite, dravine, mythar). `goldsmith` needs solith and
  keshite, so jewellery needs trade across the sea.
- `aether_vein` is on two villages per continent.
- `coast` only on nodes that have a port or are villages of a port city.

**Full-scale world (1,580 nodes).** Tags are assigned by a fixed rule from the node key (no randomness at
load): terrain tags on every village; each specialty tag on about 1.5% of villages, grouped inside one or
two regions; `aether_vein` on about 3% of villages. The builder writes the rule and its test (every tag
present, no nation holding all ten specialties). **[amended 2026-12-25, approved by the user]** From the tile map on the fixed rule from the node key holds only for the specialties and `aether_vein`; terrain tags are read from tiles (tile design, 7.1).

## 6. What this replaces

| Today | Becomes |
|---|---|
| wheat, barley | grain |
| iron_ore, copper_ore | ore |
| wool, linen | fibre, yarn, cloth |
| iron_bar, copper_bar | iron, copper |
| iron_tools | hand_tools |
| beans, vegetables, dried_beans, pickled_vegetables | produce, pickles |
| spice, silk, fur, amber (category `exotic`) | saffra, luneth, dravine; fur goes (hunting gives hides) |
| bread, flour, malt, yarn, clothes, ale, cookware, cart, wagon, porridge, cheese, salt_fish | kept under the same key |
| `g*` synthetic goods and their name generator | removed |

Icons: of the 29 current goods icons, 12 keep their key; the rest are new or renamed. With `trade_crate`
and `regional_specialty`, the icon list is 98 goods plus those two.

## 7. Left to the builder

- The generated quantities, prices and demand numbers within section 4.
- Names in the 19 other languages.
- The exact node-tag layout within section 5.
- Which nodes hold which facilities at the start of a world (today's world-building rule, applied to the
  new facility list, with only era-1 facilities and those of the world's start era).
