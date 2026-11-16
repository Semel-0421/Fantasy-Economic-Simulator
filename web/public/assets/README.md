# 정적 자산 폴더와 후속 UI 파일명 계약

아래는 앞으로 생성·검수한 파일을 둘 **예약 경로**다. 현재 PNG/OGG는 없으며 기존 UI가 이 파일을 로드한다고 주장하지 않는다. 이번 커밋은 문서와 폴더만 추가한다. 후속 UI 작업은 아래 철자·대소문자·확장자를 그대로 사용한다.

```
assets/
  map/terrain/    # 지도 바탕과 경로 질감 5개
  map/towns/      # WorldLevel 5단계 기호
  map/caravans/   # 육상·수상 상단 2개
  map/markers/    # 플레이어 표식 1개
  goods/          # 상품 그림 100개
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
| `terrain-desert` | `map/terrain/desert.png` | 112x128 / 28x32 | PNG RGBA |
| `terrain-snow` | `map/terrain/snow.png` | 112x128 / 28x32 | PNG RGBA |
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
| `good-regional-specialty` | `goods/regional_specialty.png` | 96x96 / 24x24 | PNG RGBA |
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
| `loading-key` | `ui/loading_key.png` | 960x540 / 960x540 | Optional RGBA PNG; built-in fallback until delivered |

## 상품 키 연결 규칙

상품 카탈로그의 기본 키 98개는 각각 `goods/<기본 키>.png`와 정확히 대응한다. 예: `iron` → `goods/iron.png`. 키 목록은 `data/free/goods.csv`와 `data/fullscale/goods.csv`(두 파일의 키 98개는 같다)이며, 이름은 [상품·태그 설계](../../../Docs/superpowers/specs/2026-11-14-goods-and-tags-design.ko.md)에 있다.

`goods/trade_crate.png`는 파일이 없거나 목록에 없는 키의 대체 그림이고, `goods/regional_specialty.png`는 지역 특산품 표시용으로 예약한다. `@low`, `@mid`, `@high`, `@best` 등급 접미어가 있으면 기본 키로 그림을 찾고 등급 텍스트는 유지한다. 그림 파일이 아직 없으면 UI는 글자 칩으로 대신한다. 새 키를 추가하면 이 문서와 그림 목록·원장을 함께 갱신한다.

## 제작 자료와 적용 전 검사

[한국어 그림 목록](../../../Docs/assets/art-list.ko.md), [한국어 소리 목록](../../../Docs/assets/sound-list.ko.md), [자산 원장](../../../Docs/assets/asset-log.md)을 사용한다. 생성 후 규격과 음량·루프 경계를 검수하고 실제 도구·날짜·증거를 기록한다. `.gitkeep`은 폴더 유지용이며 자산 파일이나 로딩 대상이 아니다. WAV 원본과 도구 스크린샷은 public 폴더에 넣지 않는다. 파일이 실제 준비되고 UI에 연결된 뒤 이미지 표시·오디오 재생·용량을 별도로 검증해야 한다.

## ?? ?? ?? (Plan 7C)

?? 5?? 28?32 RGBA ??? ?? ????? ??? ?? ????. `road_overlay.png`? ?? ??? ?? ????. ?? ???? ground/road/river/sea ??? ???? ???. ??????????? ?? ??? ???? ?? ??? ?? ??? ??? ???.

## ?? ??? ??

`web/`?? `npm run check:assets`? ????. ?? ??? ???? ?? ?? ?? ??? ??? ???. ?????? ?? ?????, 200,000??? ??, PNG? ??? ??/RGBA ??/CRC/1?? ?? ??? ??, ?? ?? ?? ??? ??? ??? ?? ?? ?? 1? ????. PNG 8/16??? Adam7? ????. Ogg? Vorbis ?????? CRC?48kHz???? ?? ?10%? ????. ?? ?? ????? ?? ??? ???. `.gitkeep`, ? README? ??? `present.json`? ?? ?? ??? ???.

`npm run assets:log`? ??? ?? ??? ?????? ??SHA-256 ?? ????. Planner? ?? ?? ??? ??? ??? ? ?? ??? ????. ?? ? ?? ? ??/?? ?? ?? ? ??/?? ?? ? ? ?? ?? ? ??? ?? ??? ????, ?? ?? ?? ?? ???? ??? ??? ???.
