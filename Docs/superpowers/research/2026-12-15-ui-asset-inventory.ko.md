# UI 자산 인벤토리 (2026-12-15)

범위: `D:/Fantasy Economic Simulator` 현재 체크아웃을 읽기 전용으로 조사했다. 파일 수는 `web/src/assets/manifest.json`의 경로와 `web/public/assets/`의 파일을 대조해 산출했고, 이미지 크기는 PNG 헤더에서 읽었다. 저장소 밖의 파일은 검증하지 않았다.

## 요약

- 매니페스트 항목은 231개다. 참조 파일 151개가 있고 80개가 없다. 존재하는 PNG는 선언된 크기와 모두 일치했다. 크기 불일치는 없었다.
- 웹 자산 이미지 파일은 151개(150 PNG + 1 WebP)다. 폴더별: `badges/` 4, `facilities/` 53, `goods/` 53, `grades/` 3, `heraldry/charges/` 12, `heraldry/shields/` 4, `history/` 4, `map/caravans/` 2, `map/markers/` 1, `map/terrain/` 8, `map/towns/` 5, `ui/` 2. UI 2개에 `ui/loading_key.webp`가 포함된다. `web/tests/fixtures/`에도 별도 테스트 이미지가 있으나 제품 자산 수에 포함하지 않았다.
- Unity `Assets/`에는 PNG, JPG, JPEG, WebP 그림 파일이 없다. 코드와 프로젝트 설정이 있으며, 웹 이미지가 Unity에서 로드된다는 근거는 확인되지 않았다.

## 매니페스트와 실제 파일

매니페스트는 `web/src/assets/manifest.json`이고 런타임 자산 로더 소스는 `web/src/assets/` 아래에 있다. `path`, `size`, `display` 값은 웹 파일의 경로와 선언 크기, 표시 크기를 나타낸다. 대조 결과 231개 중 151개 경로가 존재했다. 현재 존재하는 PNG의 헤더 크기는 모두 매니페스트 `size`와 일치했다. 이 검사는 시각 품질, 실행 중 로드 여부, WebP 크기까지 검증하지 않는다.

자산 묶음과 대표 경로:

- 상품: `web/public/assets/goods/*.png` (53개 존재, 매니페스트는 상품 경로 99개). 예: `web/public/assets/goods/grain.png`.
- 시설: `web/public/assets/facilities/*.png` (53개 존재).
- 지도: `web/public/assets/map/terrain/*.png` (8), `towns/*.png` (5), `caravans/*.png` (2), `markers/*.png` (1).
- UI 및 연혁: `web/public/assets/ui/frame.png`, `web/public/assets/ui/loading_key.webp`, `web/public/assets/history/*.png` (4).
- 문장·등급·배지: `web/public/assets/heraldry/charges/*.png` (12), `heraldry/shields/*.png` (4), `grades/*.png` (3), `badges/*` (4).

로더 매니페스트는 계약 문서이며 모든 항목이 모든 화면에서 로드된다는 증거는 아니다. 추가 인벤토리·계약 파일은 `web/public/assets/present.json`, `web/public/assets/README.md`다. 의도한 배포 절차는 해당 파일을 확인한다.

## 목업과 개념 문서

- 도트 UI 메뉴 목업: `.superpowers/mockups/tile-ui/` (`index.html`, `menu.html`, `menu-home.png`, `menu-new-game.png`, `menu-saves.png`, `menu-settings.png`, `menu-mobile.png`, `menu-mobile-choices.png` 등). 게임 자산 묶음이 아닌 디자인 목업이다.
- Windows 씬 거래 검증: `.superpowers/mockups/windows-scene/trade-ux-validation.ko.md`.
- 기존 상인 UI 개념: `Docs/GDD/07_Merchant_UI_Concept.ko.md` (와이어프레임과 상호작용 의도).
- 도트 UI 참고: `Docs/superpowers/research/2026-12-14-pixel-ui-references.ko.md` 및 영문 동반 문서. UX 조사: `.../2026-12-14-pixel-ui-ux-research.ko.md` 및 영문 동반 문서.

참고 문서는 이미지를 내려받거나 모델 입력으로 사용하지 않았으며 베끼지 말라고 명시한다. 이 조사에서는 스크린샷을 열어 보지 않았고, 일부 페이지는 미확인으로 표시돼 있다. Lospec 라이선스 정보는 기록되지 않았다. 따라서 이 링크들은 영감 참고용이며 사용 허가를 받은 원본 자산으로 볼 수 없다.

## 아트 원본과 고해상도 자산

자산 기록은 `Docs/assets/asset-log.md`, 사양·작업 계획은 `Docs/assets/asset-worklist.md`, `Docs/assets/style-guide.md`, `Docs/superpowers/plans/2026-11-11-hires-asset-loader.md`에 있다. 작업 목록에는 4배 크기 목표 계약이 기록돼 있다(상품 96x96 / 표시 24x24, 마을·마차 128x128 / 표시 32x32, 플레이어 64x64 / 표시 16x16, 프레임 128x128, 지형 112x128 / 표시 28x32). 선언된 원본 크기는 화면 표시 크기와 다르다. 이번 대조는 실제 파일이 있는 항목의 크기만 확인했다.

일부 아트는 생성 또는 편집되었고 `Docs/assets/asset-log.md`에 기록돼 있으며, `Docs/assets/evidence/...` 같은 증거 경로가 연결돼 있다. 항목에는 도구·모델, 프롬프트, 편집, 날짜, 해시가 포함된다. 기록만으로 제3자 라이선스가 부여되는 것은 아니다. 모든 외부 도구·모델·원본에 대한 법률 검토는 이 조사 범위가 아니다.

## 재사용 공백과 한계

- 매니페스트 경로 80개가 없어 목업 이미지가 빈 자리를 채운다고 볼 수 없다. 누락 경로 전체는 매니페스트 `path`와 `web/public/assets/`를 대조하면 얻을 수 있다.
- `Assets/`에 비트맵 아트가 없어 Unity에서의 로드·재사용 여부는 확인되지 않았다. 별도 통합 경로 검증이 필요하다.
- 목업은 배치와 상호작용 참고에 쓸 수 있다. 목업 안의 이미지는 재사용 권리를 개별 검토하지 않았다.
- D: 외부 폴더와 다운로드는 조사하지 않았다. 이 보고서는 그 출처의 라이선스 증거를 확립하지 않는다.
- 읽기 전용 인벤토리이며 빌드, 테스트, 실행 검증은 하지 않았다.
## 장면 참고 캡처

이 체크아웃에서 확인한 추가 장면 참고 자료의 정확한 경로: `.superpowers/mockups/tile-ui/tile-ui-harbor.png`, `.superpowers/mockups/windows-desktop/proof-plan2-final-full/` (파일 5개), `web/test-results/harbor-pilot/` (파일 6개). 이는 목업·검증 캡처이며 원본 아트 자산은 아니다. 이 인벤토리는 존재만 기록하며 캡처에 포함된 그림의 재사용 허가를 확립하지 않는다.
## 마을 원화와 재사용 판단

- `.superpowers/mockups/windows-scene/handover.md`의 Pixel-art revision, Six category backgrounds, Replacement pixel-art review가 WPF 마을의 근거다. `Art/market-scene.png`와 ImageGen으로 편집한 `Art/market-scene-pixel.png`를 비교한다. `Art-v2/`에는 마을·좌판·수레·성문·길드·금융·장부 PNG 7장이 있다. 각 1672×941이며 12월 5일의 검토 후보로 기록됐다. `proof-final/town-scene.png`는 상호작용 배경이며 `proof-trade/`에는 캡처 17장이 있다. 출처와 배율 검토 전까지 조작 참고용으로 분류한다.
- `Docs/superpowers/mockups/`의 12월 14일 market-day는 비교·주문·대기·영수증을 세 크기로 보여준다. 15일 world-map-review/index.html은 A/B, hex-tiles/comparison.png는 두 계열의 SVG와 1x/4x 출력물 비교이며 antigravity는 대안 HTML이다. 작은 래스터 출력만으로 수작업 도트라고 판정할 수 없다. 전체 92개 경로는 문서 색인에 있다.
- `web/src/assets/loader.ts`에 선형 필터와 밉맵이 있다. 4배 그림은 축소형으로 분류한다. `Docs/assets/asset-log.md` 머리말의 샘플 14장과 타일 8장은 초기 기록이다. 실제 Delivered 표에는 FLUX.2 표기 150건과 코드로 그린 프레임(`ui-frame`) 1건으로 총 151건이 있다. 전체가 원본 도트라는 근거는 없다. 창틀·버튼·탭·표·툴팁 상태는 `web/src/ui/` CSS와 대조한다. 매니페스트에 초상화·NPC·하천·국경·애니메이션 시트 전용 분류가 없다. 도로 오버레이와 해안은 별도 파일이다. 도형·CSS 표현을 확인한 뒤 신규 제작 여부를 정한다.
- `web/src/ui/fonts.css`는 Pixelify Sans에서 숫자를 제외한다. 대체 숫자와 한글 글리프 범위를 함께 확인한다. `web/public/licenses/`에 Atkinson Hyperlegible·Galmuri·Pixelify Sans·Pixi 고지가 있다. 배포 버전과 고지 동봉을 확인한다. 개별 파일의 상업 이용 가능 여부는 확인 불가다. 참고 목록과 Chroma 공개 원장만으로 판단할 수 없다.

## 폴더별 미공급 파일

`web/public/assets/` 기준이다. 매니페스트와의 차이이며 후속 시대분은 의도적으로 보류됐을 수 있다.

- `goods/` (46) `aether_cell.png`, `aether_conduit.png`, `aether_dynamo.png`, `aether_engine.png`, `aether_fuel.png`, `aether_lamp.png`, `aether_stone.png`, `aether_stove.png`, `alchemic_cement.png`, `alchemic_reagent.png`, `argen_fittings.png`, `books.png`, `canned_food.png`, `copper.png`, `dravine_filament.png`, `elowen_elixir.png`, `fine_clothes.png`, `gear_cycle.png`, `glass.png`, `glassware.png`, `herald_sheet.png`, `keshite_bearings.png`, `mana_wire.png`, `mill_gear.png`, `millstone.png`, `mirel_tea.png`, `mirrors.png`, `mythar_alloy.png`, `paper.png`, `pastries.png`, `precision_runetools.png`, `resonance_horn.png`, `rune_clock.png`, `rune_cutlery.png`, `rune_frame.png`, `rune_gears.png`, `rune_lathe.png`, `rune_steel.png`, `saffra_perfume.png`, `soap.png`, `spirits.png`, `stitching_engine.png`, `sunseed_oil.png`, `trade_crate.png`, `vigor_tonic.png`, `wagon.png`

- `facilities/` (28) `aether_mine.png`, `aether_refinery.png`, `apothecary.png`, `artifice_works.png`, `cannery.png`, `cell_works.png`, `cement_kiln.png`, `clockmaker.png`, `copper_smelter.png`, `elixir_house.png`, `engine_works.png`, `filament_works.png`, `gear_foundry.png`, `glassblower.png`, `glassworks.png`, `heavy_works.png`, `lampworks.png`, `lapidary.png`, `lathe_works.png`, `mythar_forge.png`, `oil_press.png`, `paper_mill.png`, `perfumery.png`, `printing_house.png`, `reagent_works.png`, `steelworks.png`, `tea_house.png`, `wire_works.png`

- `audio/` (6) `music/game_loop.ogg`, `music/menu_loop.ogg`, `sfx/button.ogg`, `sfx/coin.ogg`, `sfx/event_alert.ogg`, `sfx/results_fanfare.ogg`
