# 조사 자료 색인 · 2026년 12월 15일

[종합 보고서](2026-12-15-ui-design-baseline.ko.md)와 함께 읽는다. 12월 15일 조사 당시 아래 네 표의 마크다운은 총 162개다. 기본 작업 폴더에서 140개(GDD 43, 사양 21, 계획 62, 조사 14), `d32552d`에서 22개(사양 10, 계획 12)를 가져왔다. 이 조사 시리즈와 후속 검토서는 제외했다. 제목은 탐색용이며 승인 여부를 뜻하지 않는다.

[명령 39개 대조표](2026-12-15-ui-command-audit.ko.md) · [정산·복구 검증안](2026-12-15-ui-order-recovery.ko.md)

## 판본과 한영 차이

각 쌍의 행 수와 언어 태그가 있는 코드 블록 수는 영문/한국어 순이다. 들여쓴 시작 구분자도 포함했다. 근거 위치는 영문 색인에서는 영문판, 한국어 색인에서는 한국어판을 가리키며 단일본은 양쪽에서 같은 파일을 참조한다. 분량 차이만으로 내용이 충돌한다고 판단할 수 없다. GDD 단일본에는 한국어도 포함된다.

- 주문 게시판 개선 계획의 영문 “Findings that start this plan”에 초기 측정값이 있다. 한글판은 52%·30%를 유지하지만 원건수 29,998·17,488과 측정 파일 경로를 생략했다. 따라서 수치를 인용할 때 영문의 데이터셋과 시드를 함께 보존한다.
- 11월 22일 대량 거래 제안은 기본 폴더에 한국어 사양만 있다. 동명의 양언어 계획서는 별도 문서다. 월드맵 두 판은 A/B와 선택 시 자동 이동 금지에 일치한다. 도트 설계 §2·7의 팔레트 B와 시세 경과 주차도 일치한다.
- 초기 구현 지시의 구체적인 코드는 영문 예제와 대조한다. 이 색인은 구조상 생략을 집계했으며 모든 문장의 번역 동등성은 확인하지 못했다.

## Docs/GDD (43)

| 출처 | 판본 | 행 수 | 코드 블록 | 근거 위치 |
|---|---|---|---|---|
| `00_Architecture.md` | [단일본](../../GDD/00_Architecture.md) | 203 | 0 | L12 Goals |
| `01_Extension_Guide.md` | [단일본](../../GDD/01_Extension_Guide.md) | 112 | 2 | L12 Add a system |
| `01_Overview.md` | [단일본](../../GDD/01_Overview.md) | 55 | 0 | L11 Pitch |
| `02_Data_Formats.md` | [단일본](../../GDD/02_Data_Formats.md) | 246 | 0 | L16 goods.csv (required) |
| `03_Decisions.md` | [단일본](../../GDD/03_Decisions.md) | 1663 | 0 | L515 DEC-133 The player sells short under a licence; the markets' screens |
| `04_Roadmap.md` | [단일본](../../GDD/04_Roadmap.md) | 244 | 1 | L73 Remaining work by priority (2026-11-04) |
| `05_Refactoring_Standards.md` | [단일본](../../GDD/05_Refactoring_Standards.md) | 95 | 0 | L15 What counts as a refactoring |
| `06_Design_Additions.md` | [EN](../../GDD/06_Design_Additions.md) / [KO](../../GDD/06_Design_Additions.ko.md) | 58/58 | 0/0 | L44 5. 후속 결정 순서 |
| `07_Merchant_UI_Concept.md` | [EN](../../GDD/07_Merchant_UI_Concept.md) / [KO](../../GDD/07_Merchant_UI_Concept.ko.md) | 49/49 | 0/0 | L5 한 화면에서 어떤 결정을 내려야 하는가 |
| `08_Windows_Direction.md` | [EN](../../GDD/08_Windows_Direction.md) / [KO](../../GDD/08_Windows_Direction.ko.md) | 21/21 | 0/0 | L5 사용자가 정한 방향 |
| `CHANGELOG.md` | [단일본](../../GDD/CHANGELOG.md) | 277 | 0 | L3 2026-12-08 |
| `INDEX.md` | [단일본](../../GDD/INDEX.md) | 67 | 0 | L14 At a glance |
| `references/CHROMA_AWARDS_S2.md` | [단일본](../../GDD/references/CHROMA_AWARDS_S2.md) | 77 | 0 | L14 Dates |
| `references/EconomySystemSpecification.md` | [단일본](../../GDD/references/EconomySystemSpecification.md) | 94 | 0 | L15 1. 아키텍처 핵심 요약 (Executive Summary) |
| `reviews/ECONOMIC_ACTORS_2026-12-08.md` | [EN](../../GDD/reviews/ECONOMIC_ACTORS_2026-12-08.md) / [KO](../../GDD/reviews/ECONOMIC_ACTORS_2026-12-08.ko.md) | 110/196 | 0/0 | L71 4. 결정이 필요한 것 |
| `reviews/META_2026-11-02.md` | [EN](../../GDD/reviews/META_2026-11-02.md) / [KO](../../GDD/reviews/META_2026-11-02.ko.md) | 262/231 | 0/0 | L109 소유자 결정 사항 |
| `reviews/POINT_AND_CLICK_APPEAL_2026-12-04.md` | [EN](../../GDD/reviews/POINT_AND_CLICK_APPEAL_2026-12-04.md) / [KO](../../GDD/reviews/POINT_AND_CLICK_APPEAL_2026-12-04.ko.md) | 33/33 | 0/0 | L7 알아차리는 순간까지 이야기에 참여한다 |
| `reviews/SYSTEM_UI_REFERENCES_2026-12-04.md` | [EN](../../GDD/reviews/SYSTEM_UI_REFERENCES_2026-12-04.md) / [KO](../../GDD/reviews/SYSTEM_UI_REFERENCES_2026-12-04.ko.md) | 22/22 | 0/0 | L5 공식 자료에서 확인한 사례 |
| `reviews/TRADE_GAME_APPEAL_2026-12-04.md` | [EN](../../GDD/reviews/TRADE_GAME_APPEAL_2026-12-04.md) / [KO](../../GDD/reviews/TRADE_GAME_APPEAL_2026-12-04.ko.md) | 51/51 | 0/0 | L5 결론 |
| `reviews/TRADE_SYSTEM_DESIGN_2026-12-05.md` | [EN](../../GDD/reviews/TRADE_SYSTEM_DESIGN_2026-12-05.md) / [KO](../../GDD/reviews/TRADE_SYSTEM_DESIGN_2026-12-05.ko.md) | 29/29 | 0/0 | L5 같은 화물로 다른 장사를 한다 |
| `systems/SYS_AUTOMATION.md` | [단일본](../../GDD/systems/SYS_AUTOMATION.md) | 39 | 0 | L11 Purpose |
| `systems/SYS_BANKING.md` | [단일본](../../GDD/systems/SYS_BANKING.md) | 268 | 1 | L11 Purpose |
| `systems/SYS_INFRASTRUCTURE.md` | [단일본](../../GDD/systems/SYS_INFRASTRUCTURE.md) | 54 | 0 | L11 Purpose |
| `systems/SYS_INTEREST_GROUPS.md` | [단일본](../../GDD/systems/SYS_INTEREST_GROUPS.md) | 162 | 1 | L11 Purpose |
| `systems/SYS_INVENTORY.md` | [단일본](../../GDD/systems/SYS_INVENTORY.md) | 64 | 0 | L11 Purpose |
| `systems/SYS_LICENSES.md` | [단일본](../../GDD/systems/SYS_LICENSES.md) | 50 | 0 | L11 Purpose |
| `systems/SYS_MARKETS.md` | [단일본](../../GDD/systems/SYS_MARKETS.md) | 146 | 0 | L11 Purpose |
| `systems/SYS_MERCHANTS.md` | [단일본](../../GDD/systems/SYS_MERCHANTS.md) | 162 | 1 | L11 Purpose |
| `systems/SYS_PLAYER_START.md` | [단일본](../../GDD/systems/SYS_PLAYER_START.md) | 28 | 0 | L11 Purpose |
| `systems/SYS_PRODUCTION.md` | [단일본](../../GDD/systems/SYS_PRODUCTION.md) | 128 | 0 | L11 Purpose |
| `systems/SYS_PROGRESSION.md` | [단일본](../../GDD/systems/SYS_PROGRESSION.md) | 35 | 0 | L11 Purpose |
| `systems/SYS_ROUTE_HAZARDS.md` | [단일본](../../GDD/systems/SYS_ROUTE_HAZARDS.md) | 72 | 0 | L11 Purpose |
| `systems/SYS_STATE_ECONOMY.md` | [단일본](../../GDD/systems/SYS_STATE_ECONOMY.md) | 91 | 1 | L14 Money flow |
| `systems/SYS_TRAVEL_COSTS.md` | [단일본](../../GDD/systems/SYS_TRAVEL_COSTS.md) | 59 | 0 | L11 Purpose |

## Docs/superpowers/specs (31)

| 출처 | 판본 | 행 수 | 코드 블록 | 근거 위치 |
|---|---|---|---|---|
| `2026-11-04-rust-web-port-design.md` | [EN](../specs/2026-11-04-rust-web-port-design.md) / [KO](../specs/2026-11-04-rust-web-port-design.ko.md) | 286/273 | 0/0 | L14 1. 의도 |
| `2026-11-14-goods-and-tags-design.md` | [EN](../specs/2026-11-14-goods-and-tags-design.md) / [KO](../specs/2026-11-14-goods-and-tags-design.ko.md) | 435/438 | 0/0 | L14 1. 이름 짓기 |
| `2026-11-14-industry-structure-design.md` | [EN](../specs/2026-11-14-industry-structure-design.md) / [KO](../specs/2026-11-14-industry-structure-design.ko.md) | 398/417 | 0/0 | L12 1. 의도 |
| `2026-11-15-economy-flow-design.md` | [EN](../specs/2026-11-15-economy-flow-design.md) / [KO](../specs/2026-11-15-economy-flow-design.ko.md) | 331/331 | 0/0 | L114 6.4 의뢰 받기 (NPC 상인) [사용자: 상인 판단 규칙이 결정] |
| `2026-11-16-living-start-design.md` | [EN](../specs/2026-11-16-living-start-design.md) / [KO](../specs/2026-11-16-living-start-design.ko.md) | 159/148 | 0/0 | L98 5.6 결정성과 예산 |
| `2026-11-22-bulk-trade-proposal.ko.md` | [KO](../specs/2026-11-22-bulk-trade-proposal.ko.md) | 90 | 0 | L66 제안 C: 측정 기준 보정 (마지막 수단, 사용자 결정 필요) |
| `2026-12-08-statistics-office-design.md` | [EN](../specs/2026-12-08-statistics-office-design.md) / [KO](../specs/2026-12-08-statistics-office-design.ko.md) | 329/292 | 0/0 | L15 1. 의도 |
| `2026-12-09-wholesaler-design.md` | [EN](../specs/2026-12-09-wholesaler-design.md) / [KO](../specs/2026-12-09-wholesaler-design.ko.md) | 98/98 | 0/0 | L89 9. 결정 상태 |
| `2026-12-11-intragroup-accounting.md` | [EN](../specs/2026-12-11-intragroup-accounting.md) / [KO](../specs/2026-12-11-intragroup-accounting.ko.md) | 18/22 | 0/0 | L5 회계 처리 |
| `2026-12-13-finance-4a-banking-design.md` | EN@d32552d / KO@d32552d | 299/299 | 0/0 | L8 1. 의도 |
| `2026-12-13-finance-4b-coinage-design.md` | EN@d32552d / KO@d32552d | 137/137 | 0/0 | L99 6. 통계와 화면 |
| `2026-12-13-finance-4c-credibility-design.md` | EN@d32552d / KO@d32552d | 175/175 | 0/0 | L8 1. 의도 |
| `2026-12-13-finance-4m-precious-metals-design.md` | EN@d32552d / KO@d32552d | 130/130 | 0/0 | L113 6. 통계와 화면 |
| `2026-12-13-finance-ui-design.md` | EN@d32552d / KO@d32552d | 119/119 | 0/0 | L30 3. 결정 |
| `2026-12-14-pixel-ui-design.md` | [EN](../specs/2026-12-14-pixel-ui-design.md) / [KO](../specs/2026-12-14-pixel-ui-design.ko.md) | 152/152 | 0/0 | L12 2. 결정 |
| `2026-12-15-world-map-decision.md` | [EN](../specs/2026-12-15-world-map-decision.md) / [KO](../specs/2026-12-15-world-map-decision.ko.md) | 17/17 | 0/0 | L13 시안 해석 |

## Docs/superpowers/plans (74)

| 출처 | 판본 | 행 수 | 코드 블록 | 근거 위치 |
|---|---|---|---|---|
| `2026-11-04-plan1-engine-foundation.md` | [EN](../plans/2026-11-04-plan1-engine-foundation.md) / [KO](../plans/2026-11-04-plan1-engine-foundation.ko.md) | 279/85 | 0/0 | L18 전체 제약 |
| `2026-11-04-rust-port-roadmap.md` | [EN](../plans/2026-11-04-rust-port-roadmap.md) / [KO](../plans/2026-11-04-rust-port-roadmap.ko.md) | 21/22 | 0/0 | L1 |
| `2026-11-07-plan2-world-build-pipeline.md` | [EN](../plans/2026-11-07-plan2-world-build-pipeline.md) / [KO](../plans/2026-11-07-plan2-world-build-pipeline.ko.md) | 250/85 | 0/0 | L22 전체 제약 |
| `2026-11-07-plan3-economy-systems.md` | [EN](../plans/2026-11-07-plan3-economy-systems.md) / [KO](../plans/2026-11-07-plan3-economy-systems.ko.md) | 178/60 | 0/0 | L17 전체 제약 |
| `2026-11-08-plan4-agents-finance.md` | [EN](../plans/2026-11-08-plan4-agents-finance.md) / [KO](../plans/2026-11-08-plan4-agents-finance.ko.md) | 149/65 | 0/0 | L49 작업 8: 플레이어 명령과 화면용 조회 |
| `2026-11-09-plan5-web-shell.md` | [EN](../plans/2026-11-09-plan5-web-shell.md) / [KO](../plans/2026-11-09-plan5-web-shell.ko.md) | 162/81 | 0/0 | L67 작업 7: 거래 화면 |
| `2026-11-09-plan7b-ui.md` | [EN](../plans/2026-11-09-plan7b-ui.md) / [KO](../plans/2026-11-09-plan7b-ui.ko.md) | 126/126 | 0/0 | L9 결정 사항 (사용자, 2026-11-09) |
| `2026-11-09-plan7c-release.md` | [EN](../plans/2026-11-09-plan7c-release.md) / [KO](../plans/2026-11-09-plan7c-release.ko.md) | 94/94 | 0/0 | L30 작업 2: 육각 타일 지도 (Codex, gpt-6.1-sol, high) — 사용자 결정 2026-11-09 |
| `2026-11-10-plan6-scenarios.md` | [EN](../plans/2026-11-10-plan6-scenarios.md) / [KO](../plans/2026-11-10-plan6-scenarios.ko.md) | 135/79 | 0/0 | L69 작업 7: 웹 — 시나리오 HUD, 대화창, 결과 화면 |
| `2026-11-10-plan7d-korean.md` | [EN](../plans/2026-11-10-plan7d-korean.md) / [KO](../plans/2026-11-10-plan7d-korean.ko.md) | 93/93 | 0/0 | L9 언어 (영어 포함 21개) |
| `2026-11-10-plan8-refactor.md` | [EN](../plans/2026-11-10-plan8-refactor.md) / [KO](../plans/2026-11-10-plan8-refactor.ko.md) | 45/54 | 0/0 | L13 전체 제약 |
| `2026-11-11-hires-asset-loader.md` | [EN](../plans/2026-11-11-hires-asset-loader.md) / [KO](../plans/2026-11-11-hires-asset-loader.ko.md) | 33/33 | 0/0 | L9 규격 (요청대로 채택) |
| `2026-11-11-plan7a-non-ui.md` | [EN](../plans/2026-11-11-plan7a-non-ui.md) / [KO](../plans/2026-11-11-plan7a-non-ui.ko.md) | 43/45 | 0/0 | L11 전체 제약 |
| `2026-11-11-ui-assets.md` | [EN](../plans/2026-11-11-ui-assets.md) / [KO](../plans/2026-11-11-ui-assets.ko.md) | 114/114 | 0/0 | L77 작업 3: 스타일 샘플과 사용자 승인 (Claude, 사용자 승인) |
| `2026-11-15-economy-flow.md` | [EN](../plans/2026-11-15-economy-flow.md) / [KO](../plans/2026-11-15-economy-flow.ko.md) | 321/159 | 0/0 | L134 보완 작업 (설계서 12절, 2026-11-16 승인) |
| `2026-11-15-economy-step3a.md` | [EN](../plans/2026-11-15-economy-step3a.md) / [KO](../plans/2026-11-15-economy-step3a.ko.md) | 306/198 | 0/0 | L26 전체 제약 |
| `2026-11-16-living-start.md` | [EN](../plans/2026-11-16-living-start.md) / [KO](../plans/2026-11-16-living-start.ko.md) | 238/121 | 0/0 | L87 7번 작업: 연대기와 불러오는 화면 |
| `2026-11-19-forecast-output-market.md` | [EN](../plans/2026-11-19-forecast-output-market.md) / [KO](../plans/2026-11-19-forecast-output-market.ko.md) | 183/103 | 1/0 | L33 지켜야 할 조건 |
| `2026-11-22-bulk-trade.md` | [EN](../plans/2026-11-22-bulk-trade.md) / [KO](../plans/2026-11-22-bulk-trade.ko.md) | 190/77 | 0/0 | L7 구조 |
| `2026-11-22-hex-joins.md` | [EN](../plans/2026-11-22-hex-joins.md) / [KO](../plans/2026-11-22-hex-joins.ko.md) | 303/126 | 0/0 | L25 결정 사항 |
| `2026-11-22-stock-decay.md` | [EN](../plans/2026-11-22-stock-decay.md) / [KO](../plans/2026-11-22-stock-decay.ko.md) | 174/102 | 0/0 | L36 공통 제약 |
| `2026-11-22-tag-tiles.md` | [EN](../plans/2026-11-22-tag-tiles.md) / [KO](../plans/2026-11-22-tag-tiles.ko.md) | 185/185 | 0/0 | L27 판정 |
| `2026-11-23-hex-joins-fixes.md` | [EN](../plans/2026-11-23-hex-joins-fixes.md) / [KO](../plans/2026-11-23-hex-joins-fixes.ko.md) | 255/130 | 0/0 | L33 결정 사항 |
| `2026-12-06-merchant-algorithm.md` | [EN](../plans/2026-12-06-merchant-algorithm.md) / [KO](../plans/2026-12-06-merchant-algorithm.ko.md) | 267/269 | 0/0 | L254 결정 사항 (사용자, 2026-12-06) |
| `2026-12-06-vehicle-capacity-spread.md` | [EN](../plans/2026-12-06-vehicle-capacity-spread.md) / [KO](../plans/2026-12-06-vehicle-capacity-spread.ko.md) | 48/67 | 0/0 | L5 목표 |
| `2026-12-08-statistics-office.md` | [EN](../plans/2026-12-08-statistics-office.md) / [KO](../plans/2026-12-08-statistics-office.ko.md) | 463/125 | 0/0 | L7 이 작업이 존재하는 이유 (영문판에 같은 내용이 있으며, Codex가 읽는다) |
| `2026-12-09-wholesaler.md` | [EN](../plans/2026-12-09-wholesaler.md) / [KO](../plans/2026-12-09-wholesaler.ko.md) | 85/85 | 0/0 | L13 실행 순서와 결정 사항 |
| `2026-12-11-intermediation-and-transport.md` | [EN](../plans/2026-12-11-intermediation-and-transport.md) / [KO](../plans/2026-12-11-intermediation-and-transport.ko.md) | 23/33 | 0/0 | L5 회사와 운송 방식 |
| `2026-12-12-ledger-pipeline-refactor.md` | [EN](../plans/2026-12-12-ledger-pipeline-refactor.md) / [KO](../plans/2026-12-12-ledger-pipeline-refactor.ko.md) | 26/51 | 0/1 | L5 무엇이 실제로 느린가 |
| `2026-12-13-finance-4a-banking.md` | EN@d32552d / KO@d32552d | 847/849 | 22/22 | L15 전역 제약 |
| `2026-12-13-finance-4b-coinage.md` | EN@d32552d / KO@d32552d | 317/319 | 8/8 | L15 전역 제약 |
| `2026-12-13-finance-4c-credibility.md` | EN@d32552d / KO@d32552d | 621/623 | 15/15 | L15 전역 제약 |
| `2026-12-13-finance-4m-precious-metals.md` | EN@d32552d / KO@d32552d | 727/729 | 16/16 | L665 작업 6: 통계와 화면 |
| `2026-12-13-finance-ui.md` | EN@d32552d / KO@d32552d | 325/327 | 2/2 | L15 전역 제약 |
| `2026-12-14-pixel-ui.md` | [EN](../plans/2026-12-14-pixel-ui.md) / [KO](../plans/2026-12-14-pixel-ui.ko.md) | 167/167 | 0/0 | L22 화면 크기 확인 (작업 1, 3, 10에서 사용) |
| `2026-12-14-plan4-execution.md` | EN@d32552d / KO@d32552d | 151/151 | 0/0 | L7 1. 관문 |
| `2026-12-15-request-board-repair.md` | [EN](../plans/2026-12-15-request-board-repair.md) / [KO](../plans/2026-12-15-request-board-repair.ko.md) | 146/125 | 0/0 | L99 4단계: 조건별 측정 후 사용자 결정 (여기서 멈춤) |

## Docs/superpowers/research (14)

| 출처 | 판본 | 행 수 | 코드 블록 | 근거 위치 |
|---|---|---|---|---|
| `2026-12-14-engine-optimization-research.md` | [EN](2026-12-14-engine-optimization-research.md) / [KO](2026-12-14-engine-optimization-research.ko.md) | 331/433 | 0/0 | L10 1. 요약 |
| `2026-12-14-merchant-game-ux-sources.md` | [EN](2026-12-14-merchant-game-ux-sources.md) / [KO](2026-12-14-merchant-game-ux-sources.ko.md) | 86/86 | 0/0 | L54 공식 화면 12장 · 게임 7종 |
| `2026-12-14-merchant-game-ux.md` | [EN](2026-12-14-merchant-game-ux.md) / [KO](2026-12-14-merchant-game-ux.ko.md) | 136/136 | 0/0 | L35 화면과 데이터에서 확인한 제약 |
| `2026-12-14-pixel-ui-references.md` | [EN](2026-12-14-pixel-ui-references.md) / [KO](2026-12-14-pixel-ui-references.ko.md) | 84/84 | 0/0 | L5 쓰는 법 |
| `2026-12-14-pixel-ui-ux-research.md` | [EN](2026-12-14-pixel-ui-ux-research.md) / [KO](2026-12-14-pixel-ui-ux-research.ko.md) | 88/88 | 0/0 | L67 6. 사용자 결정이 필요한 선택 |
| `2026-12-15-godot-vs-tauri.md` | [EN](2026-12-15-godot-vs-tauri.md) / [KO](2026-12-15-godot-vs-tauri.ko.md) | 166/166 | 0/0 | L35 2.1 거점 수, 지형 수, 화면 크기 |
| `2026-12-15-steam-client-evidence.md` | [EN](2026-12-15-steam-client-evidence.md) / [KO](2026-12-15-steam-client-evidence.ko.md) | 31/27 | 0/0 | L7 오버레이와 화면 출력 |

## 목업과 캡처

Docs/superpowers/mockups 하위 파일을 포함한다. [에셋 인벤토리](2026-12-15-ui-asset-inventory.ko.md)에서 용도를 확인한다.

- `2026-12-14-market-day` (19) `artboards.ko.html`, `coast.png`, `compact-01-compare.png`, `compact-02-order.png`, `compact-02b-queued.png`, `compact-03-receipt.png`, `index.html`, `market-day-hex.png`, `market-day-preview.zip`, `mobile-01-compare.png`, `mobile-02-order.png`, `mobile-02b-queued.png`, `mobile-03-receipt.png`, `pc-01-compare.png`, `pc-02-order.png`, `pc-02b-queued.png`, `pc-03-receipt.png`, `stall.png`, `trade-hex.png`
- `2026-12-15-antigravity` (4) `a-mobile.html`, `a-pc.html`, `b-mobile.html`, `b-pc.html`
- `2026-12-15-hex-tiles` (59) `antigravity/1x/coast.png`, `antigravity/1x/forest.png`, `antigravity/1x/hills.png`, `antigravity/1x/mountain.png`, `antigravity/1x/pasture.png`, `antigravity/1x/plains.png`, `antigravity/1x/water.png`, `antigravity/4x/coast.png`, `antigravity/4x/forest.png`, `antigravity/4x/hills.png`, `antigravity/4x/mountain.png`, `antigravity/4x/pasture.png`, `antigravity/4x/plains.png`, `antigravity/4x/water.png`, `antigravity/coast.svg`, `antigravity/forest.svg`, `antigravity/hills.svg`, `antigravity/landscape.png`, `antigravity/mountain.svg`, `antigravity/pasture.svg`, `antigravity/plains.svg`, `antigravity/preview.png`, `antigravity/route.png`, `antigravity/terrain-1x.png`, `antigravity/terrain-4x.png`, `antigravity/water.svg`, `codex/1x/coast.png`, `codex/1x/forest.png`, `codex/1x/hills.png`, `codex/1x/mountain.png`, `codex/1x/pasture.png`, `codex/1x/plains.png`, `codex/1x/water.png`, `codex/4x/coast.png`, `codex/4x/forest.png`, `codex/4x/hills.png`, `codex/4x/mountain.png`, `codex/4x/pasture.png`, `codex/4x/plains.png`, `codex/4x/water.png`, `codex/coast.svg`, `codex/forest.svg`, `codex/hills.svg`, `codex/landscape.png`, `codex/mountain.svg`, `codex/pasture.svg`, `codex/plains.svg`, `codex/preview.png`, `codex/route.png`, `codex/terrain-1x.png`, `codex/terrain-4x.png`, `codex/water.svg`, `comparison.png`, `hex-tiles.zip`, `index.html`, `markers.png`, `recommended.png`, `viewer-1280.png`, `viewer-390.png`
- `2026-12-15-world-map-review` (10) `a-mobile.png`, `a-pc.png`, `b-mobile.png`, `b-pc.png`, `comparison-mobile.png`, `comparison-pc.png`, `index.html`, `original-mobile.png`, `original-pc.png`, `world-map-review.zip`

- `d32552d:Docs/superpowers/specs/2026-12-13-finance-ui-mockup.html`
- `.superpowers/mockups/tile-ui/{menu,index}.html` · `menu-ui-research.ko.md` · `trade-ui-research.ko.md`
- `.superpowers/mockups/windows-desktop/handover.md` · `web/test-results/harbor-pilot/`
- `.superpowers/mockups/windows-scene/` · [handover.md](../../../.superpowers/mockups/windows-scene/handover.md) · [Art-v2/](../../../.superpowers/mockups/windows-scene/Art-v2/) · [proof-trade/](../../../.superpowers/mockups/windows-scene/proof-trade/) · [trade-ux-validation.ko.md](../../../.superpowers/mockups/windows-scene/trade-ux-validation.ko.md)
- `D:/FES-transfer-lab/REPORT.ko.md` §§1–3 · `D:/FES-frame-lab/REPORT.ko.md` · `D:/FES-frame-lab/STACK.ko.md`

## 로컬 보고서와 인수인계

기본 작업 폴더의 마크다운을 폴더별로 집계했다. 오른쪽의 검토·인수인계·작업 보고서부터 확인한다. 게이트는 기재된 범위에만 유효하다.
 `.superpowers/sdd/` (485)

| 폴더 | 수량 | 근거 문서 |
|---|---:|---|
| 2026-11-09-plan5-web-shell | 18 | `progress.md`, `task-8-report.md` |
| 2026-11-09-plan7b-ui | 25 | `gate-report.md`, `progress.md`, `review.md`, `task-12-report.md` |
| 2026-11-09-plan7c-release | 54 | `gate-report.md`, `handover.md`, `progress.md`, `task-6-report.md` |
| 2026-11-10-plan6-scenarios | 17 | `progress.md`, `task-9-report.md` |
| 2026-11-10-plan7d-korean | 31 | `handover.md`, `progress.md`, `task-5b-report.md` |
| 2026-11-10-plan8-refactor | 5 | `handover.md`, `task-4-report.md` |
| 2026-11-11-hires-asset-loader | 35 | `handover.md`, `progress.md`, `task-9-report.md` |
| 2026-11-11-plan7a | 18 | `gate-report.md`, `handover.md`, `progress.md`, `task-4a-report.md` |
| 2026-11-15-economy-flow | 27 | `progress.md`, `task-8e-report.md` |
| 2026-11-16-living-start | 89 | `progress.md`, `task-12b-report.md` |
| 2026-11-19-forecast-output-market | 13 | `progress.md`, `task-3-report.md` |
| 2026-11-22-bulk-trade | 3 | `task-3-report.md` |
| 2026-11-22-hex-joins | 9 | `progress.md`, `task-4-report.md` |
| 2026-11-22-stock-decay | 7 | `progress.md`, `task-2-report.md` |
| 2026-11-22-tag-tiles | 10 | `progress.md`, `task-3-report.md` |
| 2026-11-23-hex-joins-fixes | 5 | `task-5-report.md` |
| 2026-12-04-harbor-pilot | 2 | `gate-report.md`, `task-1-report.md` |
| 2026-12-05-fullscale-audit | 1 | `fullscale-report.ko.md` |
| 2026-12-06-fleet-decline | 1 | `findings.md` |
| 2026-12-06-grok-plan-review | 2 | `report.md` |
| 2026-12-06-grok-review | 1 | `report.md` |
| 2026-12-06-merchant-algorithm | 6 | `probe-report.md` |
| 2026-12-06-merchant-review | 8 | `code_notes/requests_flow_vehicles.md`, `research_notes/Merchant fleet trade models/preindustrial_carriers.md` |
| 2026-12-06-seed-sweep | 1 | `summary.md` |
| 2026-12-06-vehicle-research | 2 | `report.md` |
| 2026-12-08-statistics-office | 37 | `gate-report.md`, `task-10-report.md` |
| 2026-12-09-wholesaler | 54 | `task-8-report.md` |
| 2026-12-12-archive-v18 | 2 | `task-1-report.md` |
| cleanup-2026-11-09 | 1 | `gate-report.md` |
| plan4m | 1 | `gate-report.md` |

## 다른 작업 폴더 확인

커밋과 폴더·파일명을 조합한다. 예시 `git show d32552d:Docs/superpowers/plans/2026-12-14-plan4-execution.ko.md`.

미커밋 변경과 Git 제외 보고서는 해당 작업 폴더에서 확인한다. 경로는 종합 보고서에 있다.
