# 그림 작업 목록 (확정된 설계만)

날짜: 2026-11-16. 영어 원본: `asset-worklist.md`.

## 1. 범위와 근거

이 목록은 승인된 결정만 근거로 한다. 산업 구조 설계(시대 4개, 마법 동력, 스팀펑크 판타지; 업그레이드와 기술 트리는 연결점만), 상품·태그 목록(상품 98개, 시설 81개, 노드 태그, 이름 규칙; 2026-11-16 변경으로 `cut_stone`, `brick`은 가계 상품), 경제 흐름 설계와 12절(의뢰 게시판 화면, 보증금, 귀족 가문의 마을 의뢰), 살아 있는 시작 설계와 7a(연대기, 로딩 화면, 역사 사건 4종, 시대 표)다. `data/free/*.csv`(상품 98개, 시설 81개, 설계와 같음), `data/scenarios/*.ron`, 옛 `Docs/assets/art-list.md`와 `sound-list.md`, 계획 `2026-11-11-ui-assets.md`와 `2026-11-11-hires-asset-loader.md`(승인됨, 아직 안 만듦), `web/public/assets/**`, `web/src`와 비교했다. 확정된 설계가 요구하지 않는 것은 그림으로 올리지 않았다. 열린 질문은 4.2절에 있다.

가장 중요한 결과: **지금 그림 파일은 하나도 없다.** `web/public/assets/`에는 `.gitkeep`, `README.md`, `present.json`(`[]`)뿐이다. UI는 코드로 그린 대체물을 쓴다(상품은 글자 칩, 지형은 색, 플레이어는 금색 마름모). 파일 규약(`README.md`, `web/src/assets/manifest.json`)은 이미 새 상품 키 98개와 `trade_crate`, `regional_specialty`를 쓴다.

## 2. 상태 표시

- **EXISTS**: `web/public/assets/`에 파일이 있고 확정 항목과 맞음.
- **OBSOLETE**: 없어졌거나 이름이 바뀐 항목의 파일 또는 목록 항목이 남아 있음.
- **MISSING**: 확정된 설계가 필요로 하지만 파일 없음.
- **MISSING (conditional)**: UI가 아이콘으로 보여 줄 때만 필요. 지금은 그런 확정 UI도 파일 규약도 없음.
- **DECISION**: 확정된 그림 요구가 없음. 열린 질문은 4.2절.

현재 제작 규격(`Docs/assets/art-list.md`, ui-assets 계획의 "승인 후 결정"): PNG RGBA, 그림 안에 글자·숫자·등급 넣지 않음, 상품 그림은 양피지 칩 위에 표시. 승인된 고해상도 규약(7E 계획, 2026-11-16 이후 Codex에 맡김)은 파일을 4배로 만든다: 상품 96x96(표시 24), 마을·상단 128x128(표시 32), 플레이어 표식 64x64(표시 16), 테두리 128x128(테두리 16px), 지형 육각 112x128(표시 28x32). `README.md`, `manifest.json`, `art-list.md`는 7E가 끝날 때까지 옛 크기를 보여 준다. 도구: 로컬 FLUX.2 klein 4B, `web/scripts/pixel-fit.mjs --hires`로 맞춤. 시설 아이콘의 제작 규격은 없다.

## 3. 그림 표

### 3.1 상품 아이콘 (상품 98 + 대체 2 = 100)

경로 `goods/<키>.png`, 파일 96x96, 표시 24x24(7E 계획; 옛 규약은 24x24 원본). 매니페스트 id는 `good-<키>`. 파일이 없으면 UI는 글자 칩을 보여 준다(`web/src/assets/goods.ts`). 시대별 상품 수는 53 / 16 / 13 / 16이다. 100개 모두: EXISTS 0, MISSING 100, OBSOLETE 0. 12개는 옛 목록과 키가 같아 저장소 밖에 미완성 후보가 있다. 나머지 86개는 후보도 프롬프트도 없다.

#### 공통 원료 (11; 시대 1/2/3/4 = 10/0/1/0)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 | 비고 |
|---|---|---|---|---|---|
| `good-clay` | 점토 (Clay), 분류 mineral | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-fibre` | 섬유 (Fibre), 분류 textile | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-fish` | 생선 (Fish), 분류 fish | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-grain` | 곡물 (Grain), 분류 crops | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-livestock` | 가축 (Livestock), 분류 animal | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-ore` | 광석 (Ore), 분류 metal | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-produce` | 채소·과일 (Produce), 분류 crops, 가계 등급 necessity | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-salt` | 소금 (Salt), 분류 mineral, 가계 등급 necessity | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-stone` | 석재 (Stone), 분류 mineral | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-timber` | 원목 (Timber), 분류 wood | 1 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-aether_stone` | 에테르석 (Aether stone), 분류 power | 3 | MISSING | goods 2.1 | 후보 없음; art-list.md에 프롬프트 없음 |

#### 특산 원료 (10; 시대 1/2/3/4 = 10/0/0/0)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 | 비고 |
|---|---|---|---|---|---|
| `good-argen` | 아르젠 (Argen): a silver-like metal | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-dravine` | 드라빈 (Dravine): an amber-like resin stone that carries aether | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-elowen` | 엘로웬 (Elowen): a healing moss | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-keshite` | 케시트 (Keshite): a gem crystal | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-luneth` | 루네스 (Luneth): a silk cocoon | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-mirel` | 미렐 (Mirel): a tea leaf | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-mythar` | 미타르 (Mythar): a star metal | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-saffra` | 사프라 (Saffra): a spice | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-solith` | 솔리스 (Solith): a gold-like metal | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-varn` | 바른 (Varn): a dye root | 1 | MISSING | goods 2.5 | 후보 없음; art-list.md에 프롬프트 없음 |

#### 재료(중간재) (23; 시대 1/2/3/4 = 12/3/3/5)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 | 비고 |
|---|---|---|---|---|---|
| `good-brick` | 벽돌 (Brick), 분류 mineral, 가계 등급 semi | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-charcoal` | 숯 (Charcoal), 분류 wood, 가계 등급 necessity | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-cloth` | 천 (Cloth), 분류 textile | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-cut_stone` | 다듬은 돌 (Cut stone), 분류 mineral, 가계 등급 semi | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-flour` | 밀가루 (Flour), 분류 food | 1 | MISSING | goods 2.2 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-hides` | 원피 (Hides), 분류 animal | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-iron` | 철 (Iron), 분류 metal | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-leather` | 가죽 (Leather), 분류 animal | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-lumber` | 목재 (Lumber), 분류 wood | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-malt` | 맥아 (Malt), 분류 drink | 1 | MISSING | goods 2.2 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-meat` | 고기 (Meat), 분류 animal, 가계 등급 necessity | 1 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-yarn` | 실 (Yarn), 분류 textile | 1 | MISSING | goods 2.2 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-copper` | 구리 (Copper), 분류 metal | 2 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-glass` | 유리 (Glass), 분류 mineral | 2 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-paper` | 종이 (Paper), 분류 wood | 2 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-aether_fuel` | 에테르 연료 (Aether fuel), 분류 power | 3 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-rune_gears` | 룬 톱니 (Rune gears), 분류 tools | 3 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-sunseed_oil` | 해씨 기름 (Sunseed oil), 분류 crops | 3 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-aether_cell` | 에테르 전지 (Aether cell), 분류 power | 4 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-alchemic_cement` | 연금 시멘트 (Alchemic cement), 분류 mineral | 4 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-alchemic_reagent` | 연금 시약 (Alchemic reagent), 분류 mineral | 4 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-mana_wire` | 마력선 (Mana wire), 분류 metal | 4 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-rune_steel` | 룬강철 (Rune steel), 분류 metal | 4 | MISSING | goods 2.2 | 후보 없음; art-list.md에 프롬프트 없음 |

#### 특산 가공품 (12; 시대 1/2/3/4 = 5/3/2/2)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 | 비고 |
|---|---|---|---|---|---|
| `good-argen_plate` | 아르젠 식기 (Argen plate), 분류 specialty, 가계 등급 luxury | 1 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-luneth_silk` | 루네스 비단 (Luneth silk), 분류 specialty, 가계 등급 luxury | 1 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-saffra_spice` | 사프라 향신료 (Saffra spice), 분류 specialty, 가계 등급 luxury | 1 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-solith_jewellery` | 솔리스 장신구 (Solith jewellery), 분류 specialty, 가계 등급 luxury | 1 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-varn_cloth` | 바른 염색 천 (Varn-dyed cloth), 분류 specialty, 가계 등급 luxury | 1 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-argen_fittings` | 아르젠 부속 (Argen fittings), 분류 specialty | 2 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-mirel_tea` | 미렐 차 (Mirel tea), 분류 specialty, 가계 등급 luxury | 2 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-saffra_perfume` | 사프라 향수 (Saffra perfume), 분류 specialty, 가계 등급 luxury | 2 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-elowen_elixir` | 엘로웬 영약 (Elowen elixir), 분류 specialty, 가계 등급 luxury | 3 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-keshite_bearings` | 케시트 베어링 (Keshite bearings), 분류 specialty | 3 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-dravine_filament` | 드라빈 필라멘트 (Dravine filament), 분류 specialty | 4 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-mythar_alloy` | 미타르 합금 (Mythar alloy), 분류 specialty | 4 | MISSING | goods 2.6 | 후보 없음; art-list.md에 프롬프트 없음 |

#### 소비재(최종) (30; 시대 1/2/3/4 = 13/7/5/5)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 | 비고 |
|---|---|---|---|---|---|
| `good-ale` | 에일 (Ale), 분류 drink, 가계 등급 semi | 1 | MISSING | goods 2.3 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-bread` | 빵 (Bread), 분류 food, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-candles` | 양초 (Candles), 분류 household, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-cheese` | 치즈 (Cheese), 분류 food, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-clothes` | 옷 (Clothes), 분류 textile, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-cookware` | 조리 도구 (Cookware), 분류 household, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-furniture` | 가구 (Furniture), 분류 household, 가계 등급 semi | 1 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-pickles` | 절임 (Pickles), 분류 food, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-porridge` | 죽 (Porridge), 분류 food, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-pottery` | 도기 (Pottery), 분류 household, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-salt_fish` | 절인 생선 (Salt fish), 분류 food, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-sausage` | 소시지 (Sausage), 분류 food, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-shoes` | 신발 (Shoes), 분류 textile, 가계 등급 necessity | 1 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-books` | 책 (Books), 분류 household, 가계 등급 semi | 2 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-fine_clothes` | 고급 옷 (Fine clothes), 분류 textile, 가계 등급 luxury | 2 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-glassware` | 유리 그릇 (Glassware), 분류 household, 가계 등급 semi | 2 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-mirrors` | 거울 (Mirrors), 분류 household, 가계 등급 luxury | 2 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-pastries` | 과자 (Pastries), 분류 food, 가계 등급 semi | 2 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-soap` | 비누 (Soap), 분류 household, 가계 등급 necessity | 2 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-spirits` | 증류주 (Spirits), 분류 drink, 가계 등급 semi | 2 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-aether_lamp` | 에테르 등 (Aether lamp), 분류 household, 가계 등급 semi | 3 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-aether_stove` | 에테르 난로 (Aether stove), 분류 household, 가계 등급 semi | 3 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-canned_food` | 통조림 (Canned food), 분류 food, 가계 등급 necessity | 3 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-herald_sheet` | 전령지 (Herald sheet), 분류 household, 가계 등급 semi | 3 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-rune_clock` | 룬 시계 (Rune clock), 분류 household, 가계 등급 luxury | 3 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-gear_cycle` | 톱니 자전거 (Gear cycle), 분류 vehicle, 가계 등급 luxury | 4 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-resonance_horn` | 공명 축음기 (Resonance horn), 분류 household, 가계 등급 luxury | 4 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-rune_cutlery` | 룬강철 식기 (Rune-steel cutlery), 분류 household, 가계 등급 luxury | 4 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-stitching_engine` | 재봉 기관 (Stitching engine), 분류 household, 가계 등급 luxury | 4 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-vigor_tonic` | 활력 강장제 (Vigor tonic), 분류 drink, 가계 등급 luxury | 4 | MISSING | goods 2.3 | 후보 없음; art-list.md에 프롬프트 없음 |

#### 자본재(최종) (12; 시대 1/2/3/4 = 3/3/2/4)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 | 비고 |
|---|---|---|---|---|---|
| `good-barrels` | 통 (Barrels), 분류 tools | 1 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-cart` | 수레 (Cart), 분류 vehicle | 1 | MISSING | goods 2.4 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-hand_tools` | 수공구 (Hand tools), 분류 tools | 1 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-mill_gear` | 방아 톱니 (Mill gear), 분류 tools | 2 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-millstone` | 맷돌 (Millstone), 분류 tools | 2 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-wagon` | 짐마차 (Wagon), 분류 vehicle | 2 | MISSING | goods 2.4 | 후보 6장이 D:\AI\pixelgen\hires에 있음(저장소 밖, 미납품) |
| `good-aether_conduit` | 에테르 도관 (Aether conduit), 분류 tools | 3 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-aether_engine` | 에테르 기관 (Aether engine), 분류 tools | 3 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-aether_dynamo` | 에테르 발전기 (Aether dynamo), 분류 tools | 4 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-precision_runetools` | 정밀 룬공구 (Precision rune tools), 분류 tools | 4 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-rune_frame` | 룬강철 골조 (Rune-steel frame), 분류 tools | 4 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |
| `good-rune_lathe` | 룬 선반 (Rune lathe), 분류 tools | 4 | MISSING | goods 2.4 | 후보 없음; art-list.md에 프롬프트 없음 |

#### 대체 그림 (2)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 | 비고 |
|---|---|---|---|---|---|
| `good-trade-crate` | 밧줄로 묶은 평범한 나무 상자. 그림이 없는 키의 대체 | 전체 | MISSING | goods 6절 | 후보가 D:\AI\pixelgen\hires에 있음(저장소 밖) |
| `good-regional-specialty` | 금색 별 도장이 찍힌 청록 소포 | 전체 | MISSING | goods 6절 | 후보는 저장소 밖. 옛 용도(합성 상품 `g19_0` 대체)는 사라짐, D-12 참고 |

### 3.2 시설 아이콘 또는 그림 (81)

지금 UI는 시설을 아이콘으로 보여 주지 않는다. `web/src/ui/finance.ts`와 `requests.ts`는 시설을 산출 상품과 마을 이름 글자로만 표시한다. 상품·태그 설계 3절 "정정"에 "시설 아이콘과 이름도 함께 늘어난다"는 문장이 있어 아이콘이 예상되었지만, 크기·형식·시설마다 하나인지 등급마다 하나인지는 어느 설계에도 없다. 그래서 81개 모두 **시설 UI가 아이콘을 보여 줄 때 필요**로 적는다. id `facility-<키>`는 제안이며 매니페스트에 없다. 처음 나오는 시대별 시설 수: 53 / 7 / 10 / 11. 81개 모두: EXISTS 0, MISSING (conditional) 81, OBSOLETE 0. D-1, D-11 참고.

#### 원료 시설(12, 1차)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 |
|---|---|---|---|---|
| `facility-grain_farm` | 곡물 농장 (Grain farm), 지형 plains | 1 | MISSING (conditional) | goods 3.2 |
| `facility-produce_farm` | 채소 농장 (Produce farm), 지형 plains | 1 | MISSING (conditional) | goods 3.2 |
| `facility-ranch` | 목장 (Ranch), 지형 pasture | 1 | MISSING (conditional) | goods 3.2 |
| `facility-hunting_lodge` | 사냥막 (Hunting lodge), 지형 forest | 1 | MISSING (conditional) | goods 3.2 |
| `facility-fishery` | 어장 (Fishery), 지형 coast | 1 | MISSING (conditional) | goods 3.2 |
| `facility-fibre_farm` | 섬유 농장 (Fibre farm), 지형 plains, pasture | 1 | MISSING (conditional) | goods 3.2 |
| `facility-logging_camp` | 벌목장 (Logging camp), 지형 forest | 1 | MISSING (conditional) | goods 3.2 |
| `facility-quarry` | 채석장 (Quarry), 지형 hills | 1 | MISSING (conditional) | goods 3.2 |
| `facility-clay_pit` | 점토 채취장 (Clay pit), 지형 hills | 1 | MISSING (conditional) | goods 3.2 |
| `facility-mine` | 광산 (Mine), 지형 mountain | 1 | MISSING (conditional) | goods 3.2 |
| `facility-salt_works` | 염전 (Salt works), 지형 coast | 1 | MISSING (conditional) | goods 3.2 |
| `facility-aether_mine` | 에테르 광산 (Aether mine), 지형 aether_vein | 3 | MISSING (conditional) | goods 3.2 |

#### 특산 원료 시설(10, 1차)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 |
|---|---|---|---|---|
| `facility-saffra_garden` | 사프라 재배지 (Saffra garden), 지형 sp_saffra | 1 | MISSING (conditional) | goods 3.6 |
| `facility-mirel_terrace` | 미렐 다원 (Mirel terrace), 지형 sp_mirel | 1 | MISSING (conditional) | goods 3.6 |
| `facility-luneth_grove` | 루네스 숲 (Luneth grove), 지형 sp_luneth | 1 | MISSING (conditional) | goods 3.6 |
| `facility-varn_field` | 바른 밭 (Varn field), 지형 sp_varn | 1 | MISSING (conditional) | goods 3.6 |
| `facility-elowen_bog` | 엘로웬 습지 (Elowen bog), 지형 sp_elowen | 1 | MISSING (conditional) | goods 3.6 |
| `facility-solith_mine` | 솔리스 광산 (Solith mine), 지형 sp_solith | 1 | MISSING (conditional) | goods 3.6 |
| `facility-argen_mine` | 아르젠 광산 (Argen mine), 지형 sp_argen | 1 | MISSING (conditional) | goods 3.6 |
| `facility-keshite_dig` | 케시트 채굴장 (Keshite dig), 지형 sp_keshite | 1 | MISSING (conditional) | goods 3.6 |
| `facility-dravine_pit` | 드라빈 채취장 (Dravine pit), 지형 sp_dravine | 1 | MISSING (conditional) | goods 3.6 |
| `facility-mythar_mine` | 미타르 광산 (Mythar mine), 지형 sp_mythar | 1 | MISSING (conditional) | goods 3.6 |

#### 재료 시설(22, 2차)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 |
|---|---|---|---|---|
| `facility-mill` | 제분소 (Mill), 산출 flour | 1 | MISSING (conditional) | goods 3.3 |
| `facility-malthouse` | 맥아 제조소 (Malthouse), 산출 malt | 1 | MISSING (conditional) | goods 3.3 |
| `facility-butchery` | 도축장 (Butchery), 산출 meat, hides | 1 | MISSING (conditional) | goods 3.3 |
| `facility-tannery` | 무두질 공방 (Tannery), 산출 leather | 1 | MISSING (conditional) | goods 3.3 |
| `facility-spinnery` | 방적소 (Spinnery), 산출 yarn | 1 | MISSING (conditional) | goods 3.3 |
| `facility-weavery` | 직조소 (Weavery), 산출 cloth | 1 | MISSING (conditional) | goods 3.3 |
| `facility-sawmill` | 제재소 (Sawmill), 산출 lumber | 1 | MISSING (conditional) | goods 3.3 |
| `facility-charcoal_kiln` | 숯가마 (Charcoal kiln), 산출 charcoal | 1 | MISSING (conditional) | goods 3.3 |
| `facility-stoneyard` | 석공소 (Stoneyard), 산출 cut_stone | 1 | MISSING (conditional) | goods 3.3 |
| `facility-brickworks` | 벽돌 공장 (Brickworks), 산출 brick | 1 | MISSING (conditional) | goods 3.3 |
| `facility-iron_smelter` | 철 제련소 (Iron smelter), 산출 iron | 1 | MISSING (conditional) | goods 3.3 |
| `facility-copper_smelter` | 구리 제련소 (Copper smelter), 산출 copper | 2 | MISSING (conditional) | goods 3.3 |
| `facility-paper_mill` | 제지소 (Paper mill), 산출 paper | 2 | MISSING (conditional) | goods 3.3 |
| `facility-glassworks` | 유리 공장 (Glassworks), 산출 glass | 2 | MISSING (conditional) | goods 3.3 |
| `facility-aether_refinery` | 에테르 정제소 (Aether refinery), 산출 aether_fuel, 병렬 공장 | 3 | MISSING (conditional) | goods 3.3 |
| `facility-gear_foundry` | 톱니 주조소 (Gear foundry), 산출 rune_gears, 병렬 공장 | 3 | MISSING (conditional) | goods 3.3 |
| `facility-oil_press` | 착유소 (Oil press), 산출 sunseed_oil | 3 | MISSING (conditional) | goods 3.3 |
| `facility-reagent_works` | 시약 공장 (Reagent works), 산출 alchemic_reagent, 병렬 공장 | 4 | MISSING (conditional) | goods 3.3 |
| `facility-steelworks` | 제강소 (Steelworks), 산출 rune_steel, 병렬 공장 | 4 | MISSING (conditional) | goods 3.3 |
| `facility-wire_works` | 전선 공장 (Wire works), 산출 mana_wire, 병렬 공장 | 4 | MISSING (conditional) | goods 3.3 |
| `facility-cement_kiln` | 시멘트 가마 (Cement kiln), 산출 alchemic_cement | 4 | MISSING (conditional) | goods 3.3 |
| `facility-cell_works` | 전지 공장 (Cell works), 산출 aether_cell, 병렬 공장 | 4 | MISSING (conditional) | goods 3.3 |

#### 소비재 시설(20, 3차)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 |
|---|---|---|---|---|
| `facility-bakery` | 제빵소 (Bakery), 산출 bread | 1 | MISSING (conditional) | goods 3.4 |
| `facility-porridge_kitchen` | 죽 가게 (Porridge kitchen), 산출 porridge | 1 | MISSING (conditional) | goods 3.4 |
| `facility-brewery` | 양조장 (Brewery), 산출 ale | 1 | MISSING (conditional) | goods 3.4 |
| `facility-dairy` | 낙농장 (Dairy), 산출 cheese | 1 | MISSING (conditional) | goods 3.4 |
| `facility-fish_salter` | 생선 절임소 (Fish salter), 산출 salt_fish | 1 | MISSING (conditional) | goods 3.4 |
| `facility-pickler` | 절임 공방 (Pickler), 산출 pickles | 1 | MISSING (conditional) | goods 3.4 |
| `facility-sausage_maker` | 소시지 공방 (Sausage maker), 산출 sausage | 1 | MISSING (conditional) | goods 3.4 |
| `facility-tailor` | 재단소 (Tailor), 산출 clothes | 1 | MISSING (conditional) | goods 3.4 |
| `facility-cobbler` | 제화점 (Cobbler), 산출 shoes | 1 | MISSING (conditional) | goods 3.4 |
| `facility-potter` | 도공방 (Potter), 산출 pottery | 1 | MISSING (conditional) | goods 3.4 |
| `facility-ironmonger` | 철물 공방 (Ironmonger), 산출 cookware | 1 | MISSING (conditional) | goods 3.4 |
| `facility-joinery` | 가구 공방 (Joinery), 산출 furniture | 1 | MISSING (conditional) | goods 3.4 |
| `facility-chandlery` | 양초 공방 (Chandlery), 산출 candles | 1 | MISSING (conditional) | goods 3.4 |
| `facility-printing_house` | 인쇄소 (Printing house), 산출 books | 2 | MISSING (conditional) | goods 3.4 |
| `facility-glassblower` | 유리 세공소 (Glassblower), 산출 glassware, mirrors | 2 | MISSING (conditional) | goods 3.4 |
| `facility-cannery` | 통조림 공장 (Cannery), 산출 canned_food, 병렬 공장 | 3 | MISSING (conditional) | goods 3.4 |
| `facility-lampworks` | 등 공방 (Lampworks), 산출 aether_lamp | 3 | MISSING (conditional) | goods 3.4 |
| `facility-clockmaker` | 시계 공방 (Clockmaker), 산출 rune_clock | 3 | MISSING (conditional) | goods 3.4 |
| `facility-artifice_works` | 기교 공장 (Artifice works), 산출 stitching_engine, gear_cycle, 병렬 공장 | 4 | MISSING (conditional) | goods 3.4 |
| `facility-apothecary` | 약제소 (Apothecary), 산출 vigor_tonic | 4 | MISSING (conditional) | goods 3.4 |

#### 자본재 시설(6, 3차, 핵심 도시 전용, 전략)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 |
|---|---|---|---|---|
| `facility-toolsmith` | 공구 대장간 (Toolsmith), 산출 hand_tools | 1 | MISSING (conditional) | goods 3.5 |
| `facility-cooperage` | 통 공방 (Cooperage), 산출 barrels | 1 | MISSING (conditional) | goods 3.5 |
| `facility-cartwright` | 수레 공방 (Cartwright), 산출 cart | 1 | MISSING (conditional) | goods 3.5 |
| `facility-engine_works` | 기관 공장 (Engine works), 산출 aether_engine, aether_conduit, 병렬 공장 | 3 | MISSING (conditional) | goods 3.5 |
| `facility-lathe_works` | 선반 공장 (Lathe works), 산출 rune_lathe, precision_runetools, 병렬 공장 | 4 | MISSING (conditional) | goods 3.5 |
| `facility-heavy_works` | 중공업 공장 (Heavy works), 산출 aether_dynamo, rune_frame, 병렬 공장 | 4 | MISSING (conditional) | goods 3.5 |

#### 특산 가공 시설(11, 3차, 핵심 도시 전용)

| id | 그리는 것 | 시대 | 상태 | 요구 문서 |
|---|---|---|---|---|
| `facility-spice_house` | 향신료 공방 (Spice house), 산출 saffra_spice | 1 | MISSING (conditional) | goods 3.7 |
| `facility-silk_mill` | 비단 공방 (Silk mill), 산출 luneth_silk | 1 | MISSING (conditional) | goods 3.7 |
| `facility-dye_works` | 염색 공방 (Dye works), 산출 varn_cloth | 1 | MISSING (conditional) | goods 3.7 |
| `facility-goldsmith` | 금세공소 (Goldsmith), 산출 solith_jewellery | 1 | MISSING (conditional) | goods 3.7 |
| `facility-silversmith` | 은세공소 (Silversmith), 산출 argen_plate | 1 | MISSING (conditional) | goods 3.7 |
| `facility-tea_house` | 제다소 (Tea house), 산출 mirel_tea | 2 | MISSING (conditional) | goods 3.7 |
| `facility-perfumery` | 향수 공방 (Perfumery), 산출 saffra_perfume | 2 | MISSING (conditional) | goods 3.7 |
| `facility-lapidary` | 보석 세공소 (Lapidary), 산출 keshite_bearings | 3 | MISSING (conditional) | goods 3.7 |
| `facility-elixir_house` | 영약 공방 (Elixir house), 산출 elowen_elixir | 3 | MISSING (conditional) | goods 3.7 |
| `facility-mythar_forge` | 미타르 대장간 (Mythar forge), 산출 mythar_alloy | 4 | MISSING (conditional) | goods 3.7 |
| `facility-filament_works` | 필라멘트 공장 (Filament works), 산출 dravine_filament | 4 | MISSING (conditional) | goods 3.7 |

### 3.3 지형과 노드 태그 타일 (매니페스트 8개)

지도는 시드로 만드는 육각 세계이며 생성기가 지형 7종을 만든다(`web/src/map/gen/climate.ts`: 평지, 숲, 구릉, 산, 바다, 사막, 설원). 육각 그림은 장식이고 길은 엔진 규칙을 따른다. 상품·태그 설계 5절은 지형 태그 6개(`plains`, `pasture`, `forest`, `hills`, `mountain`, `coast`), `aether_vein`, `sp_*` 태그 10개를 정하지만 지도 그림은 정하지 않는다. 지금 `data/free/map_nodes.csv`: plains 8, pasture 7, hills 7, forest 6, mountain 5, coast 5, aether_vein 4, 특산 태그는 각 1개. 타일 8개: EXISTS 0, MISSING 8(필수 5, 선택 3), OBSOLETE 0. 타일이나 기호가 없는 태그는 D-8 참고.

| id | 경로 | 그리는 것 | 크기(7E) | 필요 | 상태 | 요구 문서 |
|---|---|---|---|---|---|---|
| `terrain-plains` | `map/terrain/plains.png` | 평지(노드 태그 plains) | 112x128 뾰족 위 육각, 표시 28x32 | 필수 | MISSING | art-list.md; Plan 7C |
| `terrain-forest` | `map/terrain/forest.png` | 숲(노드 태그 forest) | 112x128 뾰족 위 육각, 표시 28x32 | 필수 | MISSING | art-list.md; Plan 7C |
| `terrain-hills` | `map/terrain/hills.png` | 구릉(노드 태그 hills) | 112x128 뾰족 위 육각, 표시 28x32 | 필수 | MISSING | art-list.md; Plan 7C |
| `terrain-mountain` | `map/terrain/mountain.png` | 산(노드 태그 mountain) | 112x128 뾰족 위 육각, 표시 28x32 | 필수 | MISSING | art-list.md; Plan 7C |
| `terrain-water` | `map/terrain/water.png` | 바다(노드 태그 coast의 해안선) | 112x128 뾰족 위 육각, 표시 28x32 | 필수 | MISSING | art-list.md; Plan 7C |
| `terrain-desert` | `map/terrain/desert.png` | 사막(생성된 지형, 노드 태그 없음) | 112x128 뾰족 위 육각, 표시 28x32 | 선택 | MISSING | art-list.md; Plan 7C |
| `terrain-snow` | `map/terrain/snow.png` | 설원(생성된 지형, 노드 태그 없음) | 112x128 뾰족 위 육각, 표시 28x32 | 선택 | MISSING | art-list.md; Plan 7C |
| `terrain-road-overlay` | `map/terrain/road_overlay.png` | 타일 위 도로 덮개 | 112x128 뾰족 위 육각, 표시 28x32 | 선택 | MISSING | art-list.md; Plan 7C |
| (노드 태그 `pasture`) | 없음 | 목초지 | 없음 | 미확정 | DECISION | goods 5절; D-8 |
| (노드 태그 `aether_vein`) | 없음 | 에테르 광맥 표시 | 없음 | 미확정 | DECISION | industry 6.1; D-8 |
| (노드 태그 `sp_saffra` ~ `sp_mythar`, 10개) | 없음 | 특산지 표시(10개) | 없음 | 미확정 | DECISION | goods 5절; D-8 |

### 3.4 지도 기호와 공용 테두리 (9)

상태: EXISTS 0, MISSING 9, OBSOLETE 0. 9개 모두 후보가 `D:\AI\pixelgen\hires`에 있다(저장소 밖, 미납품). 길은 3.3의 도로 덮개 타일이다.

| id | 경로 | 그리는 것 | 크기(7E) | 상태 | 요구 문서 |
|---|---|---|---|---|---|
| `town-village` | `map/towns/village.png` | 마을 단계 기호 | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-city` | `map/towns/city.png` | 도시 단계 기호 | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-region` | `map/towns/region.png` | 지역 단계 기호 | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-nation` | `map/towns/nation.png` | 국가 단계 기호 | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `town-continent` | `map/towns/continent.png` | 대륙 단계 기호 | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `caravan-cart` | `map/caravans/cart.png` | 육상 상단(수레) | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `caravan-boat` | `map/caravans/boat.png` | 수상 상단(배) | 128x128 (display 32) | MISSING | art-list.md; ui-assets plan |
| `player-marker` | `map/markers/player.png` | 플레이어 표식 | 64x64 (display 16) | MISSING | art-list.md; ui-assets plan |
| `ui-frame` | `ui/frame.png` | 공용 패널 테두리(9분할, 가운데 비움) | 128x128, border 16 px (shown 4 px) | MISSING | art-list.md; ui-assets plan |

### 3.5 확정된 설계가 더한 화면과 패널

아래 항목 중 확정된 그림 요구가 있는 것은 없다. 모두 기존 UI 양식의 글자 화면이며 상품 아이콘(3.1), 테두리(3.4), 글자 칩 대체물을 다시 쓴다.

| 화면 또는 패널 | 확정 문서 | 지금 필요한 그림 | 상태 |
|---|---|---|---|
| 의뢰 게시판(도로로 닿는 의뢰, 보상·물량·기한·거리, 받기 버튼, 시설별 게시 스위치) | economy-flow 6.6; `web/src/ui/requests.ts`에 글자로 구현됨 | 의뢰 줄마다 상품 아이콘(3.1 재사용), 테두리 | 새 그림 없음. 모양은 "만드는 사람에게 맡김"(economy-flow 10) |
| 보증금과 물량 표시(받은 물량, 보증금) | economy-flow 6.4, 6.6 | 없음(글자 한 줄) | 새 그림 없음 |
| 귀족 가문의 마을 의뢰 | economy-flow 6.2 | 없음. 가문 문장은 정해지지 않음 | DECISION D-6 |
| 연대기 패널(역사 사건마다 한 줄, 21개 언어) | living-start 5.3 | 없음. 위치는 "만드는 사람에게 맡김"(living-start 8) | 새 그림 없음. 아이콘은 D-4 |
| 사전 역사 동안의 로딩 화면 | living-start 5.4 | 정해진 것 없음 | DECISION D-5 |
| 시대 표시 | industry 6.1(시대 4개); living-start 5.5(시대 표, 지금은 1시대만 사용) | 정해진 것 없음. 시대 UI 자체가 미확정 | DECISION D-3 |
| 역사 사건 아이콘(흉작, 고갈된 광산, 새 길, 호황) | living-start 5.3(효과와 흔적은 글자) | 원하면 4개 | DECISION D-4 |
| 기술 트리와 시설 업그레이드 UI | industry 비목표(별도 설계, 아직 없음) | 없음 | 미확정, D-7 |

### 3.6 시대별 시각 정체성

정해지지 않았다. 산업 구조 설계는 시대 4개의 모티브와 동력(E1 수공, 근력; E2 방앗간, 흐름; E3 기관, 에테르 연료; E4 공장, 에테르 전지)과 "스팀펑크 판타지, 마법이 동력"이라는 배경만 정한다. 시대별 색, 타일 변형, UI 테마는 없다. 상품 그림은 환상 이름(에테르, 룬)으로만 시대 느낌을 낸다. D-2 참고.

### 3.7 소리

확정된 설계가 새로 요구하는 소리는 없다. `Docs/assets/sound-list.md`와 매니페스트에 이미 있는 6개만 남는다(EXISTS 0, MISSING 6, OBSOLETE 0). 네 설계 어디에도 새 소리(의뢰 게시판, 연대기)는 없다.

| id | 경로 | 내용 | 상태 | 요구 문서 |
|---|---|---|---|---|
| `music-menu` | `audio/music/menu_loop.ogg` | 메뉴 음악 반복곡, 60초 | MISSING | sound-list.md |
| `music-game` | `audio/music/game_loop.ogg` | 게임 중 음악 반복곡, 96초 | MISSING | sound-list.md |
| `sfx-coin` | `audio/sfx/coin.ogg` | 동전 확인음, 0.30초 | MISSING | sound-list.md |
| `sfx-button` | `audio/sfx/button.ogg` | 버튼 확인음, 0.08초 | MISSING | sound-list.md |
| `sfx-event` | `audio/sfx/event_alert.ogg` | 사건 알림 차임, 0.80초 | MISSING | sound-list.md |
| `sfx-results` | `audio/sfx/results_fanfare.ogg` | 결과 팡파르, 3.0초 | MISSING | sound-list.md |

### 3.8 합계

| 묶음 | 항목 수 | EXISTS | MISSING | OBSOLETE | DECISION |
|---|---|---|---|---|---|
| 상품 아이콘(98 + 대체 2) | 100 | 0 | 100 | 0 | `regional_specialty`는 D-12 |
| 시설 아이콘 | 81 | 0 | 81(조건부) | 0 | D-1, D-11 |
| 지형 타일 | 8 | 0 | 8 | 0 | 태그 표시 12개(pasture, aether_vein, 특산 10) |
| 지도 기호와 테두리 | 9 | 0 | 9 | 0 | 없음 |
| 화면과 패널 | 8 | 0 | 0 | 0 | 8줄, 확정된 그림 없음 |
| 소리 | 6 | 0 | 6 | 0 | 없음 |
| 옛 art-list 항목 | 옛 상품 17 | 0 | 0 | 17 | 없음 |

## 4. 작업 목록

### 4.1 순서대로 묶은 작업

사용자 PC는 그림 한 장에 30~40초가 걸리고, 그림마다 후보 6장을 만든다. 그림 하나에 GPU 약 4분이며, 사용자가 검토 시트를 고른다. 노력 추정은 대략이다.

| 묶음 | 내용 | 개수 | 이 순서인 이유 | 대략 노력 |
|---|---|---|---|---|
| 0 | 7E 계획 반영(고해상도 로더, 매니페스트 크기, README, art-list 크기). 상품 98개 기준으로 `art-list.md` 다시 쓰기, 옛 상품과 합성 상품 표 삭제 | 계획 1, 문서 2 | 규약이 들어오기 전에는 납품 불가. art-list는 아직 옛 상품 29개를 적고 있음 | Codex 작업 1, 문서 정리 1 |
| 1 | 지도 기호와 테두리: 마을 5, 상단 2, 플레이어 표식, 테두리 | 9 | 후보가 이미 있음. 모든 화면이 씀. 양식 견본 승인이 먼저 | 맞춤과 검토, 반나절 정도 |
| 2 | 대체 그림 `trade_crate`, 남기기로 하면(D-12) `regional_specialty` | 1~2 | 그림이 없는 키마다 쓰임. 후보 있음 | 작음 |
| 3 | 1시대 상품: 원료 10, 특산 원료 10, 재료 12, 특산 가공품 5, 소비재 13, 자본재 3 (53). 12개는 후보 있음 | 53 | 지금 게임이 도는 시대는 1시대뿐(living-start 5.5). 시장과 의뢰 게시판이 이 상품을 보여 줌 | 새 프롬프트 41개, 약 41 x 6장(GPU 약 4시간), 검토 시트 3장 |
| 4 | 지형: 평지로 이음새 시험 먼저, 숲, 구릉, 산, 바다; 선택으로 도로 덮개, 사막, 설원 | 5 (+3) | 7C 작업 2/2b 승인 뒤(ui-assets 계획 5번 작업). 장식일 뿐 | 이음새 시험 1, 타일 4 |
| 5 | 2시대 상품 | 16 | 1시대 다음 시대(3b단계: 시작 시대 선택) | GPU 약 1.5시간, 시트 1~2장 |
| 6 | 3시대 상품(에테르 연료, 룬 톱니, 등, 기관) | 13 | 먼저 에테르 모양을 정해야 함(D-2) | GPU 약 1.2시간, 시트 1장 |
| 7 | 4시대 상품 | 16 | 마지막 시대 | GPU 약 1.5시간, 시트 1~2장 |
| 8 | 시설 아이콘: 1시대 먼저(53), 그다음 2~4시대(28) | 81 | D-1, D-11 결정 뒤에만 | 가장 큰 작업. 상품 전체와 비슷한 양 |
| 9 | 소리: 음악 2, 효과음 4 | 6 | 그림과 무관. 사용자가 ElevenLabs에서 생성 | 사용자 시간. 프롬프트 6개 있음 |

묶음 3, 5, 6, 7이 상품 98개 전부다(53 + 16 + 13 + 16).

### 4.2 결정이 필요한 것 (미확정이므로 그림으로 만들지 않음)

- **D-1 시설 아이콘.** UI가 시설을 아이콘으로 보여 주는가? 보여 준다면 시설마다 하나(81)인가, 등급마다 하나인가, 건물 틀 위에 산출 상품 아이콘인가? 시설은 시대마다 레시피가 바뀌는데, 그림은 시대마다 따로인가?
- **D-2 시대별 시각 정체성.** 시대별 색, 타일 변형, UI 테마. 에테르(3시대)와 에테르 전지(4시대)의 모양. 고해상도 결정으로 12색 제한이 없어져 지금은 공통 색 규칙이 없다.
- **D-3 시대 표시.** 시대 배지가 있는가, 어디에, 그림이 있는가? 시대 표는 숫자뿐이고 시작 시대 선택은 3b단계다.
- **D-4 연대기와 역사 사건.** 연대기는 어디에 나오는가, 사건 4종에 아이콘을 줄 것인가? 설계는 사건마다 글자 한 줄이다.
- **D-5 로딩 화면.** 진행 글자만인가, 그림과 팁인가? 설계는 로딩 화면이 보인다는 것까지만 말한다.
- **D-6 의뢰 게시판 모양.** 의뢰자 종류(시설, 마을) 아이콘이나 귀족 가문 문장을 쓸 것인가? 설계는 모양을 만드는 사람에게 맡겼다.
- **D-7 기술 트리와 업그레이드 UI.** 연구와 업그레이드 설계가 아직 없다. 업그레이드 두 갈래(산출, 품질) 아이콘, 기술 노드, 업그레이드 부품 표시는 그때까지 보류.
- **D-8 노드 태그 표시와 타일 구성.** 지도에 `pasture`, `aether_vein`, 특산지 10곳을 기호로 표시할 것인가? 생성기는 지형 7종을 만든다(사막, 설원은 태그가 없고, pasture와 coast는 지형이 아님). 타일이 지형을 따를지 태그를 따를지, 사막과 설원을 둘지 정해야 한다.
- **D-9 태그 배지.** `licensed`, `made_to_order`, `capital`, `upgrade_part`와 등급(필수, 준필수, 사치)에 배지를 줄 것인가? 지금은 글자다.
- **D-10 품질 등급 표시.** 등급은 글자로 둔다(설계와 art-list가 그렇게 말함). 확인 바란다.
- **D-11 시설 아이콘 크기 규약.** D-1과 함께 묶음 8 전에 필요(매니페스트, 로더, `check-assets`에 새 항목이 필요).
- **D-12 `regional_specialty`.** 이것을 만든 이유인 합성 상품은 없어졌다(goods 6절). 그래도 목록은 센다. 일반 특산 표시로 남길지, 뺄지.

## 5. 지우거나 이름을 바꿀 것

`web/public/assets/`에는 파일이 없으므로 지울 파일은 없다. 아래가 낡았다.

1. `Docs/assets/art-list.md`와 `art-list.ko.md`:
   - "상품 전체 범위" 절(기본 상품 29개, 합성 상품 1,000개, `g1_0`, `g6_0`, `g19_0` 대응): 삭제. 합성 상품은 없어졌다.
   - 없어진 키 17개의 프롬프트: `wheat`(이제 `grain`), `barley`(`grain`), `iron_ore`, `copper_ore`(`ore`), `wool`, `linen`(`fibre`, `yarn`, `cloth`), `iron_tools`(`hand_tools`), `iron_bar`(`iron`), `copper_bar`(`copper`), `beans`, `vegetables`, `dried_beans`, `pickled_vegetables`(`produce`, `pickles`), `spice`(`saffra`), `silk`(`luneth`), `amber`(`dravine`), `fur`(없어짐; 사냥이 원피를 줌).
   - "필수 PNG 45개"라는 개수(지금은 지도 기호와 테두리 9, 상품 100, 지형 5 + 3).
   - 남은 키 12개의 프롬프트는 유지하고 다시 쓴다: bread, flour, malt, yarn, clothes, ale, cookware, cart, wagon, porridge, cheese, salt_fish.
2. `Docs/assets/asset-log.md`: 없어진 상품의 예정 행 17개(`good-wheat`, `good-barley`, `good-iron_ore`, `good-copper_ore`, `good-wool`, `good-linen`, `good-iron_tools`, `good-beans`, `good-vegetables`, `good-spice`, `good-silk`, `good-fur`, `good-amber`, `good-iron_bar`, `good-copper_bar`, `good-pickled_vegetables`, `good-dried_beans`). 새 상품을 만들 때 행을 더한다.
3. 같은 17개 키의 `D:\AI\pixelgen\hires\good-<옛 키>_0..5.png`(후보 102개, 저장소 밖): 맞춤도 납품도 하지 말 것. 편할 때 지운다. `klein`, `klein-r2` 폴더에 원본이 있다.
4. `web/public/assets/README.md`, `web/src/assets/manifest.json`: 크기는 7E까지 옛 값 그대로. 상품 키는 이미 98개와 맞는다.

## 6. 사용자 결정 (2026-11-16)

4.2절을 정리한 결과입니다. 위의 "결정이 필요한 것"보다 이 표가 우선합니다.

| 번호 | 결정 | 더하거나 빼는 것 |
|---|---|---|
| D-1 | **시설마다 고유 그림** (81장). | 묶음 8은 시설 고유 아이콘 81장. |
| D-11 | 크기 규약(기획자 판단, D-1에 따름): 상품 아이콘과 같은 고해상도 규약(7E 계획). | 매니페스트·로더·`check-assets`에 `facilities` 묶음 추가. |
| D-2 | **시대별로 타일과 아이콘까지 변형.** | 시대마다 지형 타일과 상품·시설 아이콘 변형 세트. 1시대를 먼저 그리고, 2~4시대 변형은 3b 단계(게임 안 시대 적용)와 함께 만듦. |
| D-3 | **시대 표시는 3b 단계까지 보류.** | 지금 그림 없음. |
| D-4 | **역사 사건 아이콘 4종**(흉작, 광산 고갈, 새 길, 투자 붐). 연대기와 지도 표식에 씀. | 아이콘 +4. |
| D-5 | **불러오는 화면: 대표 그림 1장 + 팁.** | 큰 그림 +1(타이틀 화면에도 재사용), 팁 문구 21개 언어. |
| D-6 | **의뢰 게시판에 귀족 가문 문장.** | 가문마다 문장 하나. 기획자 메모: 방패 모양 × 색 × 문양을 조합해 만들면 대규모 세계도 가문마다 손으로 그릴 필요가 없음. 조합 부품 목록이 에셋. |
| D-7 | **기술 트리·업그레이드 화면 그림은 설계 뒤로 보류.** | 지금 그림 없음. |
| D-8 | **타일은 노드 태그를 따름.** | 지형 태그마다, 그리고 `aether_vein`과 특산 태그 10개마다 타일 하나. 사막·설원 타일은 뺌. 모든 칸이 태그 기준 지형을 갖도록 엔진·지도 생성기 수정이 필요(엔진 세션에서 계획). |
| D-9 | **작은 태그 배지 4개**(`licensed`, `made_to_order`, `capital`, `upgrade_part`). | 배지 +4. |
| D-10 | **품질 등급은 별·점 아이콘.** | 등급 아이콘 +3. |
| D-12 | **`regional_specialty`는 뺌.** | 상품 아이콘: 98 + `trade_crate` = 99. |
