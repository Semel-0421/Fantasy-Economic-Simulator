# 정적 자산 폴더와 후속 UI 파일명 계약

아래는 앞으로 생성·검수한 파일을 둘 **예약 경로**다. 현재 PNG/OGG는 없으며 기존 UI가 이 파일을 로드한다고 주장하지 않는다. 이번 커밋은 문서와 폴더만 추가한다. 후속 UI 작업은 아래 철자·대소문자·확장자를 그대로 사용한다.

```
assets/
  map/terrain/    # 지도 바탕과 경로 질감 5개
  map/towns/      # WorldLevel 5단계 기호
  map/caravans/   # 육상·수상 상단 2개
  map/markers/    # 플레이어 표식 1개
  facilities/     # 81 icons
  badges/         # 4 tags
  grades/         # 3 grades
  heraldry/shields/ # 4 shapes
  heraldry/charges/ # 12 charges
  goods/          # 상품 그림 99개
  ui/             # 공용 테두리 1개
  audio/music/   # 반복 음악 2개
  audio/sfx/     # 짧은 효과음 4개
```

배포 URL은 문서 기준 상대 경로 `assets/<아래 경로>`로 만든다. 예: `new URL('assets/goods/wheat.png', document.baseURI)`. 앞에 `/`를 붙여 하위 폴더 배포 경로를 잃지 않는다. PNG는 개별 파일이며 별도 아틀라스·메타데이터·애니메이션 시트는 요구하지 않는다. UI frame의 9분할 테두리는 사방 4픽셀이다. 상품 등급과 수량은 이미지에 넣지 않고 텍스트로 남긴다.

## UI가 후속 작업에서 사용할 정확한 파일명

| id | assets/ 아래 경로 | 크기 또는 길이 | 형식 |
| --- | --- | --- | --- |
| `terrain-plains` | `map/terrain/plains.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-forest` | `map/terrain/forest.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-hills` | `map/terrain/hills.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-mountain` | `map/terrain/mountain.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-water` | `map/terrain/water.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-pasture` | `map/terrain/pasture.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-coast` | `map/terrain/coast.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-road-overlay` | `map/terrain/road_overlay.png` | 112x128 / 28x32 | PNG RGBA |
| `town-village` | `map/towns/village.png` | 128x128 / 32x32 | PNG RGBA |
| `town-city` | `map/towns/city.png` | 128x128 / 32x32 | PNG RGBA |
| `town-region` | `map/towns/region.png` | 128x128 / 32x32 | PNG RGBA |
| `town-nation` | `map/towns/nation.png` | 128x128 / 32x32 | PNG RGBA |
| `town-continent` | `map/towns/continent.png` | 128x128 / 32x32 | PNG RGBA |
| `caravan-cart` | `map/caravans/cart.png` | 128x128 / 32x32 | PNG RGBA |
| `caravan-boat` | `map/caravans/boat.png` | 128x128 / 32x32 | PNG RGBA |
| `player-marker` | `map/markers/player.png` | 64x64 / 16x16 | PNG RGBA |
| `ui-frame` | `ui/frame.png` | 128x128 / 32x32 | PNG RGBA |
| `good-grain` | `goods/grain.png` | 96x96 / 24x24 | PNG RGBA |
| `good-produce` | `goods/produce.png` | 96x96 / 24x24 | PNG RGBA |
| `good-livestock` | `goods/livestock.png` | 96x96 / 24x24 | PNG RGBA |
| `good-fish` | `goods/fish.png` | 96x96 / 24x24 | PNG RGBA |
| `good-fibre` | `goods/fibre.png` | 96x96 / 24x24 | PNG RGBA |
| `good-timber` | `goods/timber.png` | 96x96 / 24x24 | PNG RGBA |
| `good-stone` | `goods/stone.png` | 96x96 / 24x24 | PNG RGBA |
| `good-clay` | `goods/clay.png` | 96x96 / 24x24 | PNG RGBA |
| `good-ore` | `goods/ore.png` | 96x96 / 24x24 | PNG RGBA |
| `good-salt` | `goods/salt.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_stone` | `goods/aether_stone.png` | 96x96 / 24x24 | PNG RGBA |
| `good-flour` | `goods/flour.png` | 96x96 / 24x24 | PNG RGBA |
| `good-malt` | `goods/malt.png` | 96x96 / 24x24 | PNG RGBA |
| `good-meat` | `goods/meat.png` | 96x96 / 24x24 | PNG RGBA |
| `good-hides` | `goods/hides.png` | 96x96 / 24x24 | PNG RGBA |
| `good-leather` | `goods/leather.png` | 96x96 / 24x24 | PNG RGBA |
| `good-yarn` | `goods/yarn.png` | 96x96 / 24x24 | PNG RGBA |
| `good-cloth` | `goods/cloth.png` | 96x96 / 24x24 | PNG RGBA |
| `good-lumber` | `goods/lumber.png` | 96x96 / 24x24 | PNG RGBA |
| `good-charcoal` | `goods/charcoal.png` | 96x96 / 24x24 | PNG RGBA |
| `good-cut_stone` | `goods/cut_stone.png` | 96x96 / 24x24 | PNG RGBA |
| `good-brick` | `goods/brick.png` | 96x96 / 24x24 | PNG RGBA |
| `good-iron` | `goods/iron.png` | 96x96 / 24x24 | PNG RGBA |
| `good-copper` | `goods/copper.png` | 96x96 / 24x24 | PNG RGBA |
| `good-paper` | `goods/paper.png` | 96x96 / 24x24 | PNG RGBA |
| `good-glass` | `goods/glass.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_fuel` | `goods/aether_fuel.png` | 96x96 / 24x24 | PNG RGBA |
| `good-rune_gears` | `goods/rune_gears.png` | 96x96 / 24x24 | PNG RGBA |
| `good-sunseed_oil` | `goods/sunseed_oil.png` | 96x96 / 24x24 | PNG RGBA |
| `good-rune_steel` | `goods/rune_steel.png` | 96x96 / 24x24 | PNG RGBA |
| `good-alchemic_reagent` | `goods/alchemic_reagent.png` | 96x96 / 24x24 | PNG RGBA |
| `good-mana_wire` | `goods/mana_wire.png` | 96x96 / 24x24 | PNG RGBA |
| `good-alchemic_cement` | `goods/alchemic_cement.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_cell` | `goods/aether_cell.png` | 96x96 / 24x24 | PNG RGBA |
| `good-bread` | `goods/bread.png` | 96x96 / 24x24 | PNG RGBA |
| `good-porridge` | `goods/porridge.png` | 96x96 / 24x24 | PNG RGBA |
| `good-cheese` | `goods/cheese.png` | 96x96 / 24x24 | PNG RGBA |
| `good-salt_fish` | `goods/salt_fish.png` | 96x96 / 24x24 | PNG RGBA |
| `good-sausage` | `goods/sausage.png` | 96x96 / 24x24 | PNG RGBA |
| `good-pickles` | `goods/pickles.png` | 96x96 / 24x24 | PNG RGBA |
| `good-ale` | `goods/ale.png` | 96x96 / 24x24 | PNG RGBA |
| `good-clothes` | `goods/clothes.png` | 96x96 / 24x24 | PNG RGBA |
| `good-shoes` | `goods/shoes.png` | 96x96 / 24x24 | PNG RGBA |
| `good-pottery` | `goods/pottery.png` | 96x96 / 24x24 | PNG RGBA |
| `good-cookware` | `goods/cookware.png` | 96x96 / 24x24 | PNG RGBA |
| `good-candles` | `goods/candles.png` | 96x96 / 24x24 | PNG RGBA |
| `good-furniture` | `goods/furniture.png` | 96x96 / 24x24 | PNG RGBA |
| `good-pastries` | `goods/pastries.png` | 96x96 / 24x24 | PNG RGBA |
| `good-spirits` | `goods/spirits.png` | 96x96 / 24x24 | PNG RGBA |
| `good-fine_clothes` | `goods/fine_clothes.png` | 96x96 / 24x24 | PNG RGBA |
| `good-soap` | `goods/soap.png` | 96x96 / 24x24 | PNG RGBA |
| `good-books` | `goods/books.png` | 96x96 / 24x24 | PNG RGBA |
| `good-glassware` | `goods/glassware.png` | 96x96 / 24x24 | PNG RGBA |
| `good-mirrors` | `goods/mirrors.png` | 96x96 / 24x24 | PNG RGBA |
| `good-canned_food` | `goods/canned_food.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_stove` | `goods/aether_stove.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_lamp` | `goods/aether_lamp.png` | 96x96 / 24x24 | PNG RGBA |
| `good-herald_sheet` | `goods/herald_sheet.png` | 96x96 / 24x24 | PNG RGBA |
| `good-rune_clock` | `goods/rune_clock.png` | 96x96 / 24x24 | PNG RGBA |
| `good-rune_cutlery` | `goods/rune_cutlery.png` | 96x96 / 24x24 | PNG RGBA |
| `good-resonance_horn` | `goods/resonance_horn.png` | 96x96 / 24x24 | PNG RGBA |
| `good-stitching_engine` | `goods/stitching_engine.png` | 96x96 / 24x24 | PNG RGBA |
| `good-gear_cycle` | `goods/gear_cycle.png` | 96x96 / 24x24 | PNG RGBA |
| `good-vigor_tonic` | `goods/vigor_tonic.png` | 96x96 / 24x24 | PNG RGBA |
| `good-hand_tools` | `goods/hand_tools.png` | 96x96 / 24x24 | PNG RGBA |
| `good-barrels` | `goods/barrels.png` | 96x96 / 24x24 | PNG RGBA |
| `good-cart` | `goods/cart.png` | 96x96 / 24x24 | PNG RGBA |
| `good-mill_gear` | `goods/mill_gear.png` | 96x96 / 24x24 | PNG RGBA |
| `good-millstone` | `goods/millstone.png` | 96x96 / 24x24 | PNG RGBA |
| `good-wagon` | `goods/wagon.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_engine` | `goods/aether_engine.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_conduit` | `goods/aether_conduit.png` | 96x96 / 24x24 | PNG RGBA |
| `good-rune_lathe` | `goods/rune_lathe.png` | 96x96 / 24x24 | PNG RGBA |
| `good-precision_runetools` | `goods/precision_runetools.png` | 96x96 / 24x24 | PNG RGBA |
| `good-aether_dynamo` | `goods/aether_dynamo.png` | 96x96 / 24x24 | PNG RGBA |
| `good-rune_frame` | `goods/rune_frame.png` | 96x96 / 24x24 | PNG RGBA |
| `good-saffra` | `goods/saffra.png` | 96x96 / 24x24 | PNG RGBA |
| `good-mirel` | `goods/mirel.png` | 96x96 / 24x24 | PNG RGBA |
| `good-luneth` | `goods/luneth.png` | 96x96 / 24x24 | PNG RGBA |
| `good-varn` | `goods/varn.png` | 96x96 / 24x24 | PNG RGBA |
| `good-elowen` | `goods/elowen.png` | 96x96 / 24x24 | PNG RGBA |
| `good-solith` | `goods/solith.png` | 96x96 / 24x24 | PNG RGBA |
| `good-argen` | `goods/argen.png` | 96x96 / 24x24 | PNG RGBA |
| `good-keshite` | `goods/keshite.png` | 96x96 / 24x24 | PNG RGBA |
| `good-dravine` | `goods/dravine.png` | 96x96 / 24x24 | PNG RGBA |
| `good-mythar` | `goods/mythar.png` | 96x96 / 24x24 | PNG RGBA |
| `good-saffra_spice` | `goods/saffra_spice.png` | 96x96 / 24x24 | PNG RGBA |
| `good-luneth_silk` | `goods/luneth_silk.png` | 96x96 / 24x24 | PNG RGBA |
| `good-varn_cloth` | `goods/varn_cloth.png` | 96x96 / 24x24 | PNG RGBA |
| `good-solith_jewellery` | `goods/solith_jewellery.png` | 96x96 / 24x24 | PNG RGBA |
| `good-argen_plate` | `goods/argen_plate.png` | 96x96 / 24x24 | PNG RGBA |
| `good-mirel_tea` | `goods/mirel_tea.png` | 96x96 / 24x24 | PNG RGBA |
| `good-saffra_perfume` | `goods/saffra_perfume.png` | 96x96 / 24x24 | PNG RGBA |
| `good-argen_fittings` | `goods/argen_fittings.png` | 96x96 / 24x24 | PNG RGBA |
| `good-elowen_elixir` | `goods/elowen_elixir.png` | 96x96 / 24x24 | PNG RGBA |
| `good-keshite_bearings` | `goods/keshite_bearings.png` | 96x96 / 24x24 | PNG RGBA |
| `good-mythar_alloy` | `goods/mythar_alloy.png` | 96x96 / 24x24 | PNG RGBA |
| `good-dravine_filament` | `goods/dravine_filament.png` | 96x96 / 24x24 | PNG RGBA |
| `good-trade-crate` | `goods/trade_crate.png` | 96x96 / 24x24 | PNG RGBA |
| `music-menu` | `audio/music/menu_loop.ogg` | 60 s | Ogg Vorbis, 48 kHz |
| `music-game` | `audio/music/game_loop.ogg` | 96 s | Ogg Vorbis, 48 kHz |
| `sfx-coin` | `audio/sfx/coin.ogg` | 0.30 s | Ogg Vorbis, 48 kHz |
| `sfx-button` | `audio/sfx/button.ogg` | 0.08 s | Ogg Vorbis, 48 kHz |
| `sfx-event` | `audio/sfx/event_alert.ogg` | 0.80 s | Ogg Vorbis, 48 kHz |
| `sfx-results` | `audio/sfx/results_fanfare.ogg` | 3.0 s | Ogg Vorbis, 48 kHz |
| `history-crop-failure` | `history/crop_failure.png` | 96x96 / 24x24 | Optional RGBA PNG; built-in fallback until delivered |
| `history-worked-out-mine` | `history/worked_out_mine.png` | 96x96 / 24x24 | Optional RGBA PNG; built-in fallback until delivered |
| `history-new-road` | `history/new_road.png` | 96x96 / 24x24 | Optional RGBA PNG; built-in fallback until delivered |
| `history-boom` | `history/boom.png` | 96x96 / 24x24 | Optional RGBA PNG; built-in fallback until delivered |
| `loading-key` | `ui/loading_key.webp` | 1920x1080 / 960x540 | WebP (400 KB) |
| `facility-grain_farm` | `facilities/grain_farm.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-produce_farm` | `facilities/produce_farm.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-ranch` | `facilities/ranch.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-hunting_lodge` | `facilities/hunting_lodge.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-fishery` | `facilities/fishery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-fibre_farm` | `facilities/fibre_farm.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-logging_camp` | `facilities/logging_camp.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-quarry` | `facilities/quarry.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-clay_pit` | `facilities/clay_pit.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-mine` | `facilities/mine.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-salt_works` | `facilities/salt_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-aether_mine` | `facilities/aether_mine.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-mill` | `facilities/mill.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-malthouse` | `facilities/malthouse.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-butchery` | `facilities/butchery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-tannery` | `facilities/tannery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-spinnery` | `facilities/spinnery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-weavery` | `facilities/weavery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-sawmill` | `facilities/sawmill.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-charcoal_kiln` | `facilities/charcoal_kiln.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-stoneyard` | `facilities/stoneyard.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-brickworks` | `facilities/brickworks.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-iron_smelter` | `facilities/iron_smelter.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-copper_smelter` | `facilities/copper_smelter.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-paper_mill` | `facilities/paper_mill.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-glassworks` | `facilities/glassworks.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-aether_refinery` | `facilities/aether_refinery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-gear_foundry` | `facilities/gear_foundry.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-oil_press` | `facilities/oil_press.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-reagent_works` | `facilities/reagent_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-steelworks` | `facilities/steelworks.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-wire_works` | `facilities/wire_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-cement_kiln` | `facilities/cement_kiln.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-cell_works` | `facilities/cell_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-bakery` | `facilities/bakery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-porridge_kitchen` | `facilities/porridge_kitchen.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-brewery` | `facilities/brewery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-dairy` | `facilities/dairy.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-fish_salter` | `facilities/fish_salter.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-pickler` | `facilities/pickler.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-sausage_maker` | `facilities/sausage_maker.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-tailor` | `facilities/tailor.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-cobbler` | `facilities/cobbler.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-potter` | `facilities/potter.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-ironmonger` | `facilities/ironmonger.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-joinery` | `facilities/joinery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-chandlery` | `facilities/chandlery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-printing_house` | `facilities/printing_house.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-glassblower` | `facilities/glassblower.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-cannery` | `facilities/cannery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-lampworks` | `facilities/lampworks.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-clockmaker` | `facilities/clockmaker.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-artifice_works` | `facilities/artifice_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-apothecary` | `facilities/apothecary.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-toolsmith` | `facilities/toolsmith.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-cooperage` | `facilities/cooperage.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-cartwright` | `facilities/cartwright.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-engine_works` | `facilities/engine_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-lathe_works` | `facilities/lathe_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-heavy_works` | `facilities/heavy_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-saffra_garden` | `facilities/saffra_garden.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-mirel_terrace` | `facilities/mirel_terrace.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-luneth_grove` | `facilities/luneth_grove.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-varn_field` | `facilities/varn_field.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-elowen_bog` | `facilities/elowen_bog.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-solith_mine` | `facilities/solith_mine.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-argen_mine` | `facilities/argen_mine.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-keshite_dig` | `facilities/keshite_dig.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-dravine_pit` | `facilities/dravine_pit.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-mythar_mine` | `facilities/mythar_mine.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-spice_house` | `facilities/spice_house.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-silk_mill` | `facilities/silk_mill.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-dye_works` | `facilities/dye_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-goldsmith` | `facilities/goldsmith.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-silversmith` | `facilities/silversmith.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-tea_house` | `facilities/tea_house.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-perfumery` | `facilities/perfumery.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-lapidary` | `facilities/lapidary.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-elixir_house` | `facilities/elixir_house.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-mythar_forge` | `facilities/mythar_forge.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-filament_works` | `facilities/filament_works.png` | 96x96 / 24x24 | PNG RGBA |
| `facility-transmutation_works` | `facilities/transmutation_works.png` | 96x96 / 24x24 | PNG RGBA |
| `badge-licensed` | `badges/licensed.png` | 64x64 / 16x16 | PNG RGBA |
| `badge-made_to_order` | `badges/made_to_order.png` | 64x64 / 16x16 | PNG RGBA |
| `badge-capital` | `badges/capital.png` | 64x64 / 16x16 | PNG RGBA |
| `badge-upgrade_part` | `badges/upgrade_part.png` | 64x64 / 16x16 | PNG RGBA |
| `grade-1` | `grades/1.png` | 64x64 / 16x16 | PNG RGBA |
| `grade-2` | `grades/2.png` | 64x64 / 16x16 | PNG RGBA |
| `grade-3` | `grades/3.png` | 64x64 / 16x16 | PNG RGBA |
| `heraldry-shield-1` | `heraldry/shields/1.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-shield-2` | `heraldry/shields/2.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-shield-3` | `heraldry/shields/3.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-shield-4` | `heraldry/shields/4.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-1` | `heraldry/charges/1.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-2` | `heraldry/charges/2.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-3` | `heraldry/charges/3.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-4` | `heraldry/charges/4.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-5` | `heraldry/charges/5.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-6` | `heraldry/charges/6.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-7` | `heraldry/charges/7.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-8` | `heraldry/charges/8.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-9` | `heraldry/charges/9.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-10` | `heraldry/charges/10.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-11` | `heraldry/charges/11.png` | 128x128 / 32x32 | PNG RGBA |
| `heraldry-charge-12` | `heraldry/charges/12.png` | 128x128 / 32x32 | PNG RGBA |

## 상품 키 연결 규칙

상품 카탈로그의 기본 키 98개는 각각 `goods/<기본 키>.png`와 정확히 대응한다. 예: `iron` → `goods/iron.png`. 키 목록은 `data/free/goods.csv`와 `data/fullscale/goods.csv`(두 파일의 키 98개는 같다)이며, 이름은 [상품·태그 설계](../../../Docs/superpowers/specs/2026-11-14-goods-and-tags-design.ko.md)에 있다.

`goods/trade_crate.png`는 파일이 없거나 목록에 없는 키의 대체 그림이다. `@low`, `@mid`, `@high`, `@best` 등급 접미어가 있으면 기본 키로 그림을 찾고 등급 텍스트는 유지한다. 그림 파일이 아직 없으면 UI는 글자 칩으로 대신한다. 새 키를 추가하면 이 문서와 그림 목록·원장을 함께 갱신한다.

## 제작 자료와 적용 전 검사

[한국어 그림 목록](../../../Docs/assets/art-list.ko.md), [한국어 소리 목록](../../../Docs/assets/sound-list.ko.md), [자산 원장](../../../Docs/assets/asset-log.md)을 사용한다. 생성 후 규격과 음량·루프 경계를 검수하고 실제 도구·날짜·증거를 기록한다. `.gitkeep`은 폴더 유지용이며 자산 파일이나 로딩 대상이 아니다. WAV 원본과 도구 스크린샷은 public 폴더에 넣지 않는다. 파일이 실제 준비되고 UI에 연결된 뒤 이미지 표시·오디오 재생·용량을 별도로 검증해야 한다.

## ?? ?? ?? (Plan 7C)

?? 5?? 28?32 RGBA ??? ?? ????? ??? ?? ????. `road_overlay.png`? ?? ??? ?? ????. ?? ???? ground/road/river/sea ??? ???? ???. ??????????? ?? ??? ???? ?? ??? ?? ??? ??? ???.

## ?? ??? ??

`web/`?? `npm run check:assets`? ????. ?? ??? ???? ?? ?? ?? ??? ??? ???. ?????? ?? ?????, 200,000??? ??, PNG? ??? ??/RGBA ??/CRC/1?? ?? ??? ??, ?? ?? ?? ??? ??? ??? ?? ?? ?? 1? ????. PNG 8/16??? Adam7? ????. Ogg? Vorbis ?????? CRC?48kHz???? ?? ?10%? ????. ?? ?? ????? ?? ??? ???. `.gitkeep`, ? README? ??? `present.json`? ?? ?? ??? ???.

`npm run assets:log`? ??? ?? ??? ?????? ??SHA-256 ?? ????. Planner? ?? ?? ??? ??? ??? ? ?? ??? ????. ?? ? ?? ? ??/?? ?? ?? ? ??/?? ?? ? ? ?? ?? ? ??? ?? ??? ????, ?? ?? ?? ?? ???? ??? ??? ???.

Loading illustration: `loading-key` alone accepts static WebP at 1920x1080, shown at 960x540, up to 400,000 bytes. All other images remain PNG RGBA, up to 200,000 bytes.
