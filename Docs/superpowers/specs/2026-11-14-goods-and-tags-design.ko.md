# 상품·태그·시설 목록

작성일: 2026-11-14. 상태: 2026-11-14 사용자 승인. 영어 원본: `2026-11-14-goods-and-tags-design.md`.

세 단계 가운데 두 번째입니다. 승인된 `2026-11-14-industry-structure-design.md`를 따르며, 목록을
확정합니다. 모든 상품의 키, 이름, 단계, 카테고리, 시대, 등급 구분(class), 태그와 모든 시설의 시대별
레시피, 노드 태그입니다. 이 문서는 엔진 코드와 데이터 파일을 바꾸지 않습니다. 지금 엔진은 새 열을 읽지
못하므로 CSV 파일은 3a단계에서 엔진과 함께 바꿉니다. 코딩은 이 문서가 승인된 뒤 작성하는 계획에 따라
Sonnet 에이전트가 맡습니다. **[사용자]**

**[사용자]**는 사용자가 정한 내용이고, **[제안]**은 플래너의 제안입니다. 영어 이름은 영어 원본에
있습니다.

## 1. 이름 짓기

- 생필품과 그 재료, 1·2시대의 기본 재료와 설비는 현실 이름을 씁니다(빵, 목재, 철, 수공구). 처음 보는
  플레이어가 바로 알아볼 수 있습니다. **[사용자]**
- 나머지는 판타지 이름을 씁니다. 동력, 3·4시대의 공업재와 소비재, 특산품입니다. **[사용자]**
- 판타지 이름은 뜻을 풀어 쓴 이름입니다(에테르 등, 룬강철). 21개 UI 언어로 번역할 수 있고 쓰임새가
  짐작됩니다. 특산 원재료 10개만 새로 지은 고유어이고, 언어마다 소리대로 적습니다. **[사용자]**
- **[제안]** 일반 계열의 1·2시대 상품은 사치품이어도 현실 이름을 유지합니다(거울, 고급 옷). 통조림은
  생필품이라 현실 이름을 씁니다.
- **[제안]** 특산 가공품은 원재료 이름을 따서 짓습니다(사프라 향수). 연결이 눈에 보입니다.
- 설계서에는 영어와 한국어 이름을 적습니다. 나머지 19개 언어는 구현자가 영어에서 번역하고, 고유어는
  소리대로 적습니다.

## 2. 상품 (98개)

열: 키; 이름; 카테고리; 시대; class; 태그. 가계가 사지 않는 상품은 class가 비어 있습니다. 단계는 각
표의 제목입니다.

**[사용자, 2026-11-16]** `cut_stone`(다듬은 돌)과 `brick`(벽돌)은 가계도 삽니다(집을 짓고 고치는 데 씀).
class `semi`, 태그 `capital, consumer`(경제 흐름 8d번 작업, DEC-138).

### 2.1 일반 기초재 (11)

| 키 | 이름 | 카테고리 | 시대 | class | 태그 | 지형 |
|---|---|---|---|---|---|---|
| `grain` | 곡물 | crops | 1 | | | 평원 |
| `produce` | 채소·과일 | crops | 1 | necessity | consumer | 평원 |
| `livestock` | 가축 | animal | 1 | | | 목초지 |
| `fish` | 생선 | fish | 1 | | | 해안 |
| `fibre` | 섬유 | textile | 1 | | | 평원, 목초지 |
| `timber` | 원목 | wood | 1 | | | 숲 |
| `stone` | 석재 | mineral | 1 | | | 구릉 |
| `clay` | 점토 | mineral | 1 | | | 구릉 |
| `ore` | 광석 | metal | 1 | | | 산 |
| `salt` | 소금 | mineral | 1 | necessity | consumer | 해안 |
| `aether_stone` | 에테르석 | power | 3 | | | 에테르 광맥 |

### 2.2 가공재 (23)

| 키 | 이름 | 카테고리 | 시대 | class | 태그 |
|---|---|---|---|---|---|
| `flour` | 밀가루 | food | 1 | | |
| `malt` | 맥아 | drink | 1 | | |
| `meat` | 고기 | animal | 1 | necessity | consumer |
| `hides` | 원피 | animal | 1 | | |
| `leather` | 가죽 | animal | 1 | | |
| `yarn` | 실 | textile | 1 | | |
| `cloth` | 천 | textile | 1 | | |
| `lumber` | 목재 | wood | 1 | | |
| `charcoal` | 숯 | wood | 1 | necessity | consumer |
| `cut_stone` | 다듬은 돌 | mineral | 1 | semi | capital, consumer |
| `brick` | 벽돌 | mineral | 1 | semi | capital, consumer |
| `iron` | 철 | metal | 1 | | |
| `copper` | 구리 | metal | 2 | | |
| `paper` | 종이 | wood | 2 | | |
| `glass` | 유리 | mineral | 2 | | |
| `aether_fuel` | 에테르 연료 | power | 3 | | power |
| `rune_gears` | 룬 톱니 | tools | 3 | | capital |
| `sunseed_oil` | 해씨 기름 | crops | 3 | | |
| `rune_steel` | 룬강철 | metal | 4 | | |
| `alchemic_reagent` | 연금 시약 | mineral | 4 | | |
| `mana_wire` | 마력선 | metal | 4 | | |
| `alchemic_cement` | 연금 시멘트 | mineral | 4 | | capital |
| `aether_cell` | 에테르 전지 | power | 4 | | power |

### 2.3 소비재 (30)

| 키 | 이름 | 카테고리 | 시대 | class | 태그 |
|---|---|---|---|---|---|
| `bread` | 빵 | food | 1 | necessity | consumer |
| `porridge` | 죽 | food | 1 | necessity | consumer |
| `cheese` | 치즈 | food | 1 | necessity | consumer |
| `salt_fish` | 절인 생선 | food | 1 | necessity | consumer |
| `sausage` | 소시지 | food | 1 | necessity | consumer |
| `pickles` | 절임 | food | 1 | necessity | consumer |
| `ale` | 에일 | drink | 1 | semi | consumer |
| `clothes` | 옷 | textile | 1 | necessity | consumer |
| `shoes` | 신발 | textile | 1 | necessity | consumer |
| `pottery` | 도기 | household | 1 | necessity | consumer |
| `cookware` | 조리 도구 | household | 1 | necessity | consumer |
| `candles` | 양초 | household | 1 | necessity | consumer |
| `furniture` | 가구 | household | 1 | semi | consumer, made_to_order |
| `pastries` | 과자 | food | 2 | semi | consumer |
| `spirits` | 증류주 | drink | 2 | semi | consumer, licensed |
| `fine_clothes` | 고급 옷 | textile | 2 | luxury | consumer |
| `soap` | 비누 | household | 2 | necessity | consumer |
| `books` | 책 | household | 2 | semi | consumer |
| `glassware` | 유리 그릇 | household | 2 | semi | consumer |
| `mirrors` | 거울 | household | 2 | luxury | consumer |
| `canned_food` | 통조림 | food | 3 | necessity | consumer |
| `aether_stove` | 에테르 난로 | household | 3 | semi | consumer |
| `aether_lamp` | 에테르 등 | household | 3 | semi | consumer |
| `herald_sheet` | 전령지 | household | 3 | semi | consumer |
| `rune_clock` | 룬 시계 | household | 3 | luxury | consumer |
| `rune_cutlery` | 룬강철 식기 | household | 4 | luxury | consumer |
| `resonance_horn` | 공명 축음기 | household | 4 | luxury | consumer |
| `stitching_engine` | 재봉 기관 | household | 4 | luxury | consumer |
| `gear_cycle` | 톱니 자전거 | vehicle | 4 | luxury | consumer |
| `vigor_tonic` | 활력 강장제 | drink | 4 | luxury | consumer, licensed |

### 2.4 설비재 (12)

| 키 | 이름 | 카테고리 | 시대 | class | 태그 |
|---|---|---|---|---|---|
| `hand_tools` | 수공구 | tools | 1 | | capital, licensed |
| `barrels` | 통 | tools | 1 | | capital |
| `cart` | 수레 | vehicle | 1 | | capital, made_to_order |
| `mill_gear` | 방아 톱니 | tools | 2 | | capital |
| `millstone` | 맷돌 | tools | 2 | | capital |
| `wagon` | 짐마차 | vehicle | 2 | | capital, made_to_order |
| `aether_engine` | 에테르 기관 | tools | 3 | | capital |
| `aether_conduit` | 에테르 도관 | tools | 3 | | capital |
| `rune_lathe` | 룬 선반 | tools | 4 | | capital |
| `precision_runetools` | 정밀 룬공구 | tools | 4 | | capital |
| `aether_dynamo` | 에테르 발전기 | tools | 4 | | capital |
| `rune_frame` | 룬강철 골조 | tools | 4 | | capital |

`cart`와 `wagon`은 지금처럼 상인의 운송 수단입니다. `hand_tools`는 지금 `iron_tools`가 가진 판매
허가를 이어받습니다.

### 2.5 특산 원재료 (10)

모두 1시대, 카테고리 `specialty`, class `luxury`이고, 태그는 `consumer`와 갈래 태그입니다. 각각 자기
태그(`sp_<키>`)가 있는 노드에서만 납니다.

| 키 | 이름 | 갈래 | 무엇인가 |
|---|---|---|---|
| `saffra` | 사프라 | 작물 | 향신료 |
| `mirel` | 미렐 | 작물 | 찻잎 |
| `luneth` | 루네스 | 작물 | 비단 고치 |
| `varn` | 바른 | 작물 | 염료 뿌리 |
| `elowen` | 엘로웬 | 작물 | 치유 이끼 |
| `solith` | 솔리스 | 귀금속 | 금 같은 금속 |
| `argen` | 아르젠 | 귀금속 | 은 같은 금속 |
| `keshite` | 케시트 | 귀금속 | 보석 결정 |
| `dravine` | 드라빈 | 귀금속 | 에테르가 통하는 호박 같은 수지석 |
| `mythar` | 미타르 | 귀금속 | 별의 금속 |

### 2.6 특산 가공품 (12)

모두 카테고리 `specialty`입니다.

| 키 | 이름 | 시대 | class | 태그 |
|---|---|---|---|---|
| `saffra_spice` | 사프라 향신료 | 1 | luxury | consumer, crop |
| `luneth_silk` | 루네스 비단 | 1 | luxury | consumer, crop |
| `varn_cloth` | 바른 염색 천 | 1 | luxury | consumer, crop |
| `solith_jewellery` | 솔리스 장신구 | 1 | luxury | consumer, precious, licensed |
| `argen_plate` | 아르젠 식기 | 1 | luxury | consumer, precious |
| `mirel_tea` | 미렐 차 | 2 | luxury | consumer, crop |
| `saffra_perfume` | 사프라 향수 | 2 | luxury | consumer, crop |
| `argen_fittings` | 아르젠 부속 | 2 | | precious, capital, upgrade_part |
| `elowen_elixir` | 엘로웬 영약 | 3 | luxury | consumer, crop, licensed |
| `keshite_bearings` | 케시트 베어링 | 3 | | precious, capital, upgrade_part |
| `mythar_alloy` | 미타르 합금 | 4 | | precious, capital, upgrade_part |
| `dravine_filament` | 드라빈 필라멘트 | 4 | | precious, capital, upgrade_part |

### 2.7 개수

| 단계 | 개수 | E1 / E2 / E3 / E4 |
|---|---|---|
| 일반 기초재 | 11 | 10 / 0 / 1 / 0 |
| 가공재 | 23 | 12 / 3 / 3 / 5 |
| 소비재 | 30 | 13 / 7 / 5 / 5 |
| 설비재 | 12 | 3 / 3 / 2 / 4 |
| 특산 원재료 | 10 | 10 / 0 / 0 / 0 |
| 특산 가공품 | 12 | 5 / 3 / 2 / 2 |
| **합계** | **98** | **53 / 16 / 13 / 16** |

### 2.8 동물 상품 **[사용자]**

고기와 원피는 목축과 사냥 두 곳에서 나오고, 둘 다 쓰임새가 여럿입니다.

```
목장 (목초지) ──► 가축 ──► 도축장 ──► 고기 + 원피
                    ├──► 낙농장 (치즈)
                    └──► 양초 공방 (양초)
사냥막 (숲) ───────────────────────► 고기 + 원피   (가축 단계 없음)

고기  ──► 가계, 소시지 공방, 통조림 공장 (E3)
원피  ──► 무두질 공방 (+ 소금) ──► 가죽
가죽  ──► 제화점 (신발), 재단소 (옷, 고급 옷), 가구 공방 (가구),
          인쇄소 (책), 수레 공방 (짐마차, E2), 기교 공장 (E4)
```

- **[제안]** 사냥은 고기와 원피를 바로 내는 기초재 시설입니다. 숲 노드에 서고, 산출은 목장의 약 3분의
  1입니다. 가축이 필요 없어서, 목초지가 없는 숲 지역도 가죽을 만들 수 있습니다. 사냥한 고기는 하급부터
  상급까지 섞여 나오고, 목장 고기는 대부분 중급입니다.
- **[제안]** `hides`(원피)는 새 가공재입니다(상품 98개). 무두질을 독립된 단계로 남기고, 두 공급원이
  무두질 공방 하나를 함께 채우게 합니다. 모피는 넣지 않습니다. 원피와 구별해 읽을 규칙이 없기
  때문입니다.

카테고리(13개): crops(농산), animal(축산), fish(수산), wood(목재), mineral(광물), metal(금속),
textile(섬유), food(식품), drink(음료), household(생활용품), tools(공구·기계), vehicle(운송 수단),
power(동력). specialty(특산)를 더하면 14개입니다.

쓰는 태그: `consumer`, `capital`, `power`, `crop`, `precious`, `upgrade_part`, `licensed`,
`made_to_order`. 각 태그를 읽는 규칙은 구조 설계서 6.7절에 있습니다.

## 3. 시설 (81종)

**구조 설계서의 수치 정정. [제안]** 구조 설계서는 시설 종류를 약 45개로 추정했습니다. 그런데 엔진은
시설 하나에 레시피 하나를 돌리고, 사용자의 규칙은 최종 제품마다 가공 경로가 따로 있는 것이어서, 거의
모든 상품에 전용 시설 종류가 필요합니다. 목록은 81종이 됩니다(지금은 상품 29개에 시설 28종). 시설
아이콘과 이름도 그만큼 늘어납니다.

### 3.1 표준 사다리

행에 따로 적지 않으면, 시설의 레시피는 시대에 따라 다음과 같이 바뀝니다. **[제안]**

| 시대 | 투입재 (`in`) | 산출 | 유지 상품 (`aid`) |
|---|---|---|---|
| E1 | 표에 적힌 대로 | 1배 | `hand_tools` |
| E2 | 표에 적힌 대로 | 1.5배 | `hand_tools`, `mill_gear` |
| E3 | 표에 적힌 것 + `aether_fuel` | 2.5배 | `rune_gears` |
| E4 | 표에 적힌 것 + `aether_cell` (연료 대신) | 4배 | `precision_runetools` |

- 뒤 시대에 처음 생기는 시설은 그 시대의 단에서 시작합니다. 표에 적힌 투입재에 이미 동력 상품이
  있으면 사다리는 동력을 더하지 않습니다.
- `aid`의 뜻은 지금과 같습니다(DEC-081). 살 수 있으면 사고, 없으면 산출이 줄어듭니다. 실제 산업에서
  계속 드는 철물 비용 같은 상품 유지비에 해당합니다.
- 농장은 지금처럼 자기 씨앗을 `aid`로 씁니다(곡물 농장은 곡물, 채소 농장은 채소).
- "변화" 열에는 뒤 시대가 사다리 밖에서 더하는 것(새 산출물, 추가 투입재)을 적습니다.

### 3.2 기초재 시설 (12종, 1차)

| 키 | 이름 | 지형 | 시대 | 산출 |
|---|---|---|---|---|
| `grain_farm` | 곡물 농장 | 평원 | 1 | grain |
| `produce_farm` | 채소 농장 | 평원 | 1 | produce |
| `ranch` | 목장 | 목초지 | 1 | livestock |
| `hunting_lodge` | 사냥막 | 숲 | 1 | meat, hides |
| `fishery` | 어장 | 해안 | 1 | fish |
| `fibre_farm` | 섬유 농장 | 평원, 목초지 | 1 | fibre |
| `logging_camp` | 벌목장 | 숲 | 1 | timber |
| `quarry` | 채석장 | 구릉 | 1 | stone |
| `clay_pit` | 점토 채취장 | 구릉 | 1 | clay |
| `mine` | 광산 | 산 | 1 | ore |
| `salt_works` | 염전 | 해안 | 1 | salt |
| `aether_mine` | 에테르 광산 | 에테르 광맥 | 3 | aether_stone |

`mine`과 `aether_mine`은 지금의 두 광산처럼 국유이며 전략 시설입니다.

### 3.3 가공재 시설 (22종, 2차)

"P"는 병렬 공장(구조 설계서 6.4절)입니다. 옛 시설 옆에서 따로 돌아가는 별개 종류입니다.

| 키 | 이름 | 시대 | 투입재 | 산출 | 변화 |
|---|---|---|---|---|---|
| `mill` | 제분소 | 1 | grain | flour | |
| `malthouse` | 맥아 제조소 | 1 | grain | malt | |
| `butchery` | 도축장 | 1 | livestock | meat, hides | |
| `tannery` | 무두질 공방 | 1 | hides, salt | leather | |
| `spinnery` | 방적소 | 1 | fibre | yarn | |
| `weavery` | 직조소 | 1 | yarn | cloth | |
| `sawmill` | 제재소 | 1 | timber | lumber | |
| `charcoal_kiln` | 숯가마 | 1 | timber | charcoal | |
| `stoneyard` | 석공소 | 1 | stone | cut_stone | E2부터: 투입 + iron, 산출 + millstone |
| `brickworks` | 벽돌 공장 | 1 | clay, charcoal | brick | |
| `iron_smelter` | 철 제련소 | 1 | ore, charcoal | iron | |
| `copper_smelter` | 구리 제련소 | 2 | ore, charcoal | copper | |
| `paper_mill` | 제지소 | 2 | fibre, timber | paper | |
| `glassworks` | 유리 공장 | 2 | stone, charcoal | glass | |
| `aether_refinery` P | 에테르 정제소 | 3 | aether_stone, charcoal | aether_fuel | 동력 줄 없음 |
| `gear_foundry` P | 톱니 주조소 | 3 | iron, copper, aether_fuel | rune_gears | |
| `oil_press` | 착유소 | 3 | produce, aether_fuel | sunseed_oil | |
| `reagent_works` P | 시약 공장 | 4 | salt, stone, aether_fuel | alchemic_reagent | 전지 줄 없음 |
| `steelworks` P | 제강소 | 4 | iron, alchemic_reagent, aether_fuel | rune_steel | 전지 줄 없음 |
| `wire_works` P | 전선 공장 | 4 | copper, cloth, aether_fuel | mana_wire | 전지 줄 없음 |
| `cement_kiln` | 시멘트 가마 | 4 | stone, clay, aether_fuel | alchemic_cement | 전지 줄 없음 |
| `cell_works` P | 전지 공장 | 4 | aether_stone, copper, alchemic_reagent | aether_cell | 전지 줄 없음 |

철 제련소, 구리 제련소, 제강소는 지금의 제련소처럼 전략 시설입니다.

### 3.4 소비재 시설 (20종, 3차)

| 키 | 이름 | 시대 | 투입재 | 산출 | 변화 |
|---|---|---|---|---|---|
| `bakery` | 제빵소 | 1 | flour | bread | E2부터: 투입 + produce, 산출 + pastries |
| `porridge_kitchen` | 죽 가게 | 1 | grain | porridge | |
| `brewery` | 양조장 | 1 | malt | ale | E2부터: 투입 + charcoal, 산출 + spirits; aid barrels |
| `dairy` | 낙농장 | 1 | livestock, salt | cheese | |
| `fish_salter` | 생선 절임소 | 1 | fish, salt | salt_fish | aid barrels |
| `pickler` | 절임 공방 | 1 | produce, salt | pickles | aid barrels |
| `sausage_maker` | 소시지 공방 | 1 | meat, salt | sausage | |
| `tailor` | 재단소 | 1 | cloth, leather | clothes | E2부터: 산출 + fine_clothes |
| `cobbler` | 제화점 | 1 | leather | shoes | |
| `potter` | 도공방 | 1 | clay, charcoal | pottery | |
| `ironmonger` | 철물 공방 | 1 | iron | cookware | E3부터: 산출 + aether_stove; E4: 투입 + rune_steel, 산출 + rune_cutlery |
| `joinery` | 가구 공방 | 1 | lumber, leather, cloth | furniture | |
| `chandlery` | 양초 공방 | 1 | livestock, fibre | candles | E2부터: 투입 + salt, 산출 + soap |
| `printing_house` | 인쇄소 | 2 | paper, leather | books | E3부터: 투입 + sunseed_oil, 산출 + herald_sheet |
| `glassblower` | 유리 세공소 | 2 | glass, copper, charcoal | glassware, mirrors | |
| `cannery` P | 통조림 공장 | 3 | meat, produce, iron, aether_fuel | canned_food | 절임 공방, 소시지 공방 옆 |
| `lampworks` | 등 공방 | 3 | glass, copper, aether_fuel | aether_lamp | E4: copper 대신 mana_wire |
| `clockmaker` | 시계 공방 | 3 | rune_gears, copper, glass | rune_clock | E4: 투입 + mana_wire, 산출 + resonance_horn |
| `artifice_works` P | 기교 공장 | 4 | rune_steel, rune_gears, leather, aether_cell | stitching_engine, gear_cycle | |
| `apothecary` | 약제소 | 4 | produce, alchemic_reagent, glass | vigor_tonic | |

### 3.5 설비재 시설 (6종, 3차, 중심 도시 전용, 전략 시설)

| 키 | 이름 | 시대 | 투입재 | 산출 | 변화 |
|---|---|---|---|---|---|
| `toolsmith` | 공구 대장간 | 1 | iron, lumber | hand_tools | E2부터: 투입 + charcoal, 산출 + mill_gear |
| `cooperage` | 통 공방 | 1 | lumber, iron | barrels | |
| `cartwright` | 수레 공방 | 1 | lumber, iron | cart | E2부터: 투입 + leather, 산출 + wagon |
| `engine_works` P | 기관 공장 | 3 | iron, copper, rune_gears, aether_fuel | aether_engine, aether_conduit | 공구 대장간 옆 |
| `lathe_works` P | 선반 공장 | 4 | rune_steel, rune_gears, mana_wire, aether_cell | rune_lathe, precision_runetools | 공구 대장간 옆 |
| `heavy_works` P | 중공업 공장 | 4 | rune_steel, mana_wire, rune_gears, aether_cell | aether_dynamo, rune_frame | |

### 3.6 특산 원재료 시설 (10종, 1차)

특산 원재료마다 하나씩이고, 1시대이며, `sp_<키>` 태그가 있는 노드에만 섭니다. 사다리는 3.1절과
같습니다.

| 키 | 이름 | 산출 |
|---|---|---|
| `saffra_garden` | 사프라 재배지 | saffra |
| `mirel_terrace` | 미렐 다원 | mirel |
| `luneth_grove` | 루네스 숲 | luneth |
| `varn_field` | 바른 밭 | varn |
| `elowen_bog` | 엘로웬 습지 | elowen |
| `solith_mine` | 솔리스 광산 | solith |
| `argen_mine` | 아르젠 광산 | argen |
| `keshite_dig` | 케시트 채굴장 | keshite |
| `dravine_pit` | 드라빈 채취장 | dravine |
| `mythar_mine` | 미타르 광산 | mythar |

### 3.7 특산 가공 시설 (11종, 3차, 중심 도시 전용)

각각 특산 원재료 하나를 주 투입재로 쓰고, 일반 상품을 함께 씁니다. 어느 도시에나 세울 수 있습니다.

| 키 | 이름 | 시대 | 투입재 | 산출 | 변화 |
|---|---|---|---|---|---|
| `spice_house` | 향신료 공방 | 1 | saffra, salt | saffra_spice | |
| `silk_mill` | 비단 공방 | 1 | luneth, charcoal | luneth_silk | |
| `dye_works` | 염색 공방 | 1 | varn, cloth, salt | varn_cloth | |
| `goldsmith` | 금세공소 | 1 | solith, keshite, charcoal | solith_jewellery | 특산품 두 가지 필요 |
| `silversmith` | 은세공소 | 1 | argen, charcoal | argen_plate | E2부터: 투입 + copper, 산출 + argen_fittings |
| `tea_house` | 제다소 | 2 | mirel, charcoal, paper | mirel_tea | |
| `perfumery` | 향수 공방 | 2 | saffra, spirits, glass | saffra_perfume | |
| `lapidary` | 보석 세공소 | 3 | keshite, rune_gears, aether_fuel | keshite_bearings | |
| `elixir_house` | 영약 공방 | 3 | elowen, spirits, glass, aether_fuel | elowen_elixir | |
| `mythar_forge` | 미타르 대장간 | 4 | mythar, rune_steel, alchemic_reagent, aether_cell | mythar_alloy | |
| `filament_works` | 필라멘트 공장 | 4 | dravine, mana_wire, aether_cell | dravine_filament | |

## 4. 수치: 구현자를 위한 규칙 **[제안]**

목록은 무엇이 무엇과 이어지는지를 정합니다. 수량과 가격은 아래 규칙으로 만들어 낸 뒤 조정합니다.

**기초재 기준 가격(중급, 코인):** 곡물 10, 채소·과일 6, 가축 30, 생선 12, 섬유 14, 원목 12, 석재 10,
점토 8, 광석 20, 소금 12, 에테르석 40. 특산 원재료는 작물 40~60, 귀금속 60~120(미타르가 가장 높음).

**수율(주 투입재 1단위당 산출 단위):**

| 공정 | 수율 |
|---|---|
| 제련, 정제 (광석, 에테르석) | 0.5 |
| 제분, 제재, 방적, 직조, 석재 가공 | 0.8~1.2 |
| 제빵, 양조, 조리 | 1.2~1.8 |
| 조립 (투입재 3가지 이상인 완제품) | 주 투입재의 0.3~0.5 |
| 특산 가공 | 0.5 |

**규모:** E1의 가공재·소비재 시설은 주 투입재를 주당 약 30단위 쓰고, 기초재 시설은 주당 40~120단위를
내며(지금의 농장·광산과 같음), 설비재 시설은 주당 3~8단위를 만듭니다.

**만든 상품의 가격:** 산출 1단위에 들어간 투입재 가치에 가산율을 곱합니다. 가공재 1.3, 일상 완제품
1.5, 고부가 완제품과 설비재 2.0, 특산 가공품 2.5이고, 코인 단위로 반올림합니다.

**품질 등급:** 식품, 음료, 특산 산출물은 지금의 빵과 에일처럼 여러 등급으로 나뉘어 나옵니다. 나머지는
중급으로 나옵니다.

**수요:** 소비재의 `base_demand`는 지금의 규모를 따릅니다(필수품 8~25, 준필수품 5~12, 사치품 3~6).
특산 원재료는 2~4입니다.

만들어 낸 데이터는 테스트로 확인합니다.
- 모든 `in` 상품은 같은 시대나 앞 시대의 어떤 시설이 생산합니다.
- 투입재 수는 구조 설계서 6.4절의 기준 안에 있습니다.
- 모든 시설은 기준 가격에서 투입재와 유지비보다 많이 법니다.
- 쓰임새가 없는 상품이 없습니다.

## 5. 노드 태그

지형 태그(6개): `plains`(평원), `pasture`(목초지), `forest`(숲), `hills`(구릉), `mountain`(산),
`coast`(해안). 동력: `aether_vein`(에테르 광맥). 특산: `sp_saffra`부터 `sp_mythar`까지 10개. 기존
`smithing` 태그는 없앱니다. 공구가 더는 특산품이 아니기 때문입니다.

**자유 모드 세계 (노드 36개).** **[제안]**
- 마을과 작은 마을(20곳)은 모두 지형 태그를 하나나 둘 가집니다. 각 지형 태그는 두 대륙에 모두
  있습니다. **[2026-12-25 고침, 사용자 승인]** 타일 지도부터는 여기서도 지형 태그를 타일에서 읽으며, 두 대륙 규칙과 아래의 `coast` 규칙은 지도 도구의 검사가 됩니다 (타일 설계 7.1).
- 특산 태그는 각각 마을 한 곳에만 있습니다. 아우렐리아에 다섯(사프라, 미렐, 루네스, 바른, 솔리스),
  보레알리스에 다섯(엘로웬, 아르젠, 케시트, 드라빈, 미타르)입니다. 금세공소는 솔리스와 케시트가 모두
  필요하므로, 장신구를 만들려면 바다를 건너는 무역이 필요합니다.
- `aether_vein`은 대륙마다 마을 두 곳에 있습니다.
- `coast`는 항구가 있는 노드나 항구 도시에 딸린 마을에만 붙입니다.

**대규모 세계 (노드 1,580개).** 태그는 노드 키에서 정해진 규칙으로 붙입니다(로드할 때 무작위 없음).
모든 마을에 지형 태그를 붙입니다. 특산 태그는 각각 마을의 약 1.5%에, 한두 지역 안에 모아서 붙입니다.
`aether_vein`은 마을의 약 3%에 붙입니다. 구현자가 규칙과 테스트를 씁니다(모든 태그가 존재하고, 어느
나라도 특산품 10가지를 모두 갖지 않음). **[2026-12-25 고침, 사용자 승인]** 타일 지도부터는 노드 키에서 정하는 고정 규칙이 특산 태그와 `aether_vein`에만 적용되고, 지형 태그는 타일에서 읽습니다 (타일 설계 7.1).

## 6. 무엇을 대체하는가

| 지금 | 바뀐 뒤 |
|---|---|
| wheat(밀), barley(보리) | grain(곡물) |
| iron_ore(철광석), copper_ore(구리 광석) | ore(광석) |
| wool(양모), linen(아마포) | fibre, yarn, cloth |
| iron_bar(철괴), copper_bar(구리괴) | iron, copper |
| iron_tools(철제 도구) | hand_tools(수공구) |
| beans, vegetables, dried_beans, pickled_vegetables | produce, pickles |
| spice, silk, fur, amber (카테고리 `exotic`) | saffra, luneth, dravine. fur(모피)는 없앱니다(사냥은 원피를 냅니다). |
| bread, flour, malt, yarn, clothes, ale, cookware, cart, wagon, porridge, cheese, salt_fish | 같은 키로 유지 |
| 합성 상품 `g*`와 이름 생성기 | 삭제 |

아이콘: 지금의 상품 아이콘 29개 가운데 12개는 키가 그대로이고, 나머지는 새로 만들거나 이름이 바뀝니다.
`trade_crate`와 `regional_specialty`를 더하면 아이콘 목록은 상품 98개와 이 둘입니다.

## 7. 구현자에게 맡기는 것

- 4절의 규칙 안에서 만들어 내는 수량, 가격, 수요 수치.
- 나머지 19개 언어의 이름.
- 5절의 규칙 안에서 정확한 노드 태그 배치.
- 세계가 시작할 때 어느 노드에 어느 시설이 있는지(지금의 세계 구성 규칙을 새 시설 목록에 적용하고,
  1시대 시설과 세계 시작 시대까지의 시설만 둡니다).
