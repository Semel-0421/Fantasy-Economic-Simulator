# Source register · 15 December 2026

Read alongside the [baseline](2026-12-15-ui-design-baseline.md). The four tables cover 162 Markdown files at the 15 December snapshot. The local checkout supplied 140 (43 GDD, 21 specs, 62 plans, 14 research). Commit `d32552d` supplied 22 (10 specs, 12 plans). Counts exclude this series and its follow-up review. Headings locate evidence and convey no approval.

[39 commands](2026-12-15-ui-command-audit.md) · [Settlement and recovery](2026-12-15-ui-order-recovery.md)

## Editions and discrepancies

Paired counts show lines and language-tagged code blocks in English/Korean order, including indented opening fences. Entry points refer to the English edition in the English register and the Korean edition in the Korean register. Both use the same file for single editions. A count difference alone cannot establish a contradiction. Single GDD editions may contain Korean.

- The English request-board plan gives the starting measurements under “Findings that start this plan”. The Korean companion retains 52% and 30% but omits raw counts 29,998 and 17,488 and the probe path. Retain the original dataset and seed when citing it.
- The Korean bulk-trade proposal dated 22 Nov has no matching English spec in the main tree. The bilingual plan is a different document. The world-map editions agree on A, B and no automatic travel. Pixel UI §2 and §7 agree on palette B and quote age.
- Compare the older implementation instructions using the English code examples. The register measures omissions structurally. Full sentence-level translation equivalence remains unverified.

## Docs/GDD (43)

| Source | Edition | Lines | Code blocks | Entry point |
|---|---|---|---|---|
| `00_Architecture.md` | [single](../../GDD/00_Architecture.md) | 203 | 0 | L12 Goals |
| `01_Extension_Guide.md` | [single](../../GDD/01_Extension_Guide.md) | 112 | 2 | L12 Add a system |
| `01_Overview.md` | [single](../../GDD/01_Overview.md) | 55 | 0 | L11 Pitch |
| `02_Data_Formats.md` | [single](../../GDD/02_Data_Formats.md) | 246 | 0 | L16 goods.csv (required) |
| `03_Decisions.md` | [single](../../GDD/03_Decisions.md) | 1663 | 0 | L515 DEC-133 The player sells short under a licence; the markets' screens |
| `04_Roadmap.md` | [single](../../GDD/04_Roadmap.md) | 244 | 1 | L73 Remaining work by priority (2026-11-04) |
| `05_Refactoring_Standards.md` | [single](../../GDD/05_Refactoring_Standards.md) | 95 | 0 | L15 What counts as a refactoring |
| `06_Design_Additions.md` | [EN](../../GDD/06_Design_Additions.md) / [KO](../../GDD/06_Design_Additions.ko.md) | 58/58 | 0/0 | L38 4. Existing interface and modes |
| `07_Merchant_UI_Concept.md` | [EN](../../GDD/07_Merchant_UI_Concept.md) / [KO](../../GDD/07_Merchant_UI_Concept.ko.md) | 49/49 | 0/0 | L5 Decisions by screen |
| `08_Windows_Direction.md` | [EN](../../GDD/08_Windows_Direction.md) / [KO](../../GDD/08_Windows_Direction.ko.md) | 21/21 | 0/0 | L5 Confirmed direction |
| `CHANGELOG.md` | [single](../../GDD/CHANGELOG.md) | 277 | 0 | L3 2026-12-08 |
| `INDEX.md` | [single](../../GDD/INDEX.md) | 67 | 0 | L14 At a glance |
| `references/CHROMA_AWARDS_S2.md` | [single](../../GDD/references/CHROMA_AWARDS_S2.md) | 77 | 0 | L14 Dates |
| `references/EconomySystemSpecification.md` | [single](../../GDD/references/EconomySystemSpecification.md) | 94 | 0 | L15 1. 아키텍처 핵심 요약 (Executive Summary) |
| `reviews/ECONOMIC_ACTORS_2026-12-08.md` | [EN](../../GDD/reviews/ECONOMIC_ACTORS_2026-12-08.md) / [KO](../../GDD/reviews/ECONOMIC_ACTORS_2026-12-08.ko.md) | 110/196 | 0/0 | L8 1. Real economic actors |
| `reviews/META_2026-11-02.md` | [EN](../../GDD/reviews/META_2026-11-02.md) / [KO](../../GDD/reviews/META_2026-11-02.ko.md) | 262/231 | 0/0 | L11 Summary |
| `reviews/POINT_AND_CLICK_APPEAL_2026-12-04.md` | [EN](../../GDD/reviews/POINT_AND_CLICK_APPEAL_2026-12-04.md) / [KO](../../GDD/reviews/POINT_AND_CLICK_APPEAL_2026-12-04.ko.md) | 33/33 | 0/0 | L7 The player discovers the story by acting |
| `reviews/SYSTEM_UI_REFERENCES_2026-12-04.md` | [EN](../../GDD/reviews/SYSTEM_UI_REFERENCES_2026-12-04.md) / [KO](../../GDD/reviews/SYSTEM_UI_REFERENCES_2026-12-04.ko.md) | 22/22 | 0/0 | L5 Examples documented by publishers and developers |
| `reviews/TRADE_GAME_APPEAL_2026-12-04.md` | [EN](../../GDD/reviews/TRADE_GAME_APPEAL_2026-12-04.md) / [KO](../../GDD/reviews/TRADE_GAME_APPEAL_2026-12-04.ko.md) | 51/51 | 0/0 | L5 Conclusion |
| `reviews/TRADE_SYSTEM_DESIGN_2026-12-05.md` | [EN](../../GDD/reviews/TRADE_SYSTEM_DESIGN_2026-12-05.md) / [KO](../../GDD/reviews/TRADE_SYSTEM_DESIGN_2026-12-05.ko.md) | 29/29 | 0/0 | L5 Several uses for the same cargo |
| `systems/SYS_AUTOMATION.md` | [single](../../GDD/systems/SYS_AUTOMATION.md) | 39 | 0 | L11 Purpose |
| `systems/SYS_BANKING.md` | [single](../../GDD/systems/SYS_BANKING.md) | 268 | 1 | L11 Purpose |
| `systems/SYS_INFRASTRUCTURE.md` | [single](../../GDD/systems/SYS_INFRASTRUCTURE.md) | 54 | 0 | L11 Purpose |
| `systems/SYS_INTEREST_GROUPS.md` | [single](../../GDD/systems/SYS_INTEREST_GROUPS.md) | 162 | 1 | L11 Purpose |
| `systems/SYS_INVENTORY.md` | [single](../../GDD/systems/SYS_INVENTORY.md) | 64 | 0 | L11 Purpose |
| `systems/SYS_LICENSES.md` | [single](../../GDD/systems/SYS_LICENSES.md) | 50 | 0 | L11 Purpose |
| `systems/SYS_MARKETS.md` | [single](../../GDD/systems/SYS_MARKETS.md) | 146 | 0 | L11 Purpose |
| `systems/SYS_MERCHANTS.md` | [single](../../GDD/systems/SYS_MERCHANTS.md) | 162 | 1 | L11 Purpose |
| `systems/SYS_PLAYER_START.md` | [single](../../GDD/systems/SYS_PLAYER_START.md) | 28 | 0 | L11 Purpose |
| `systems/SYS_PRODUCTION.md` | [single](../../GDD/systems/SYS_PRODUCTION.md) | 128 | 0 | L11 Purpose |
| `systems/SYS_PROGRESSION.md` | [single](../../GDD/systems/SYS_PROGRESSION.md) | 35 | 0 | L11 Purpose |
| `systems/SYS_ROUTE_HAZARDS.md` | [single](../../GDD/systems/SYS_ROUTE_HAZARDS.md) | 72 | 0 | L11 Purpose |
| `systems/SYS_STATE_ECONOMY.md` | [single](../../GDD/systems/SYS_STATE_ECONOMY.md) | 91 | 1 | L14 Money flow |
| `systems/SYS_TRAVEL_COSTS.md` | [single](../../GDD/systems/SYS_TRAVEL_COSTS.md) | 59 | 0 | L11 Purpose |

## Docs/superpowers/specs (31)

| Source | Edition | Lines | Code blocks | Entry point |
|---|---|---|---|---|
| `2026-11-04-rust-web-port-design.md` | [EN](../specs/2026-11-04-rust-web-port-design.md) / [KO](../specs/2026-11-04-rust-web-port-design.ko.md) | 286/273 | 0/0 | L212 7.2 The simulation interface |
| `2026-11-14-goods-and-tags-design.md` | [EN](../specs/2026-11-14-goods-and-tags-design.md) / [KO](../specs/2026-11-14-goods-and-tags-design.ko.md) | 435/438 | 0/0 | L13 1. Naming |
| `2026-11-14-industry-structure-design.md` | [EN](../specs/2026-11-14-industry-structure-design.md) / [KO](../specs/2026-11-14-industry-structure-design.ko.md) | 398/417 | 0/0 | L12 1. Intent |
| `2026-11-15-economy-flow-design.md` | [EN](../specs/2026-11-15-economy-flow-design.md) / [KO](../specs/2026-11-15-economy-flow-design.ko.md) | 331/331 | 0/0 | L7 1. Intent |
| `2026-11-16-living-start-design.md` | [EN](../specs/2026-11-16-living-start-design.md) / [KO](../specs/2026-11-16-living-start-design.ko.md) | 159/148 | 0/0 | L7 1. Intent |
| `2026-11-22-bulk-trade-proposal.ko.md` | [KO](../specs/2026-11-22-bulk-trade-proposal.ko.md) | 90 | 0 | L66 제안 C: 측정 기준 보정 (마지막 수단, 사용자 결정 필요) |
| `2026-12-08-statistics-office-design.md` | [EN](../specs/2026-12-08-statistics-office-design.md) / [KO](../specs/2026-12-08-statistics-office-design.ko.md) | 329/292 | 0/0 | L12 1. Intent |
| `2026-12-09-wholesaler-design.md` | [EN](../specs/2026-12-09-wholesaler-design.md) / [KO](../specs/2026-12-09-wholesaler-design.ko.md) | 98/98 | 0/0 | L5 1. Change in economic behaviour |
| `2026-12-11-intragroup-accounting.md` | [EN](../specs/2026-12-11-intragroup-accounting.md) / [KO](../specs/2026-12-11-intragroup-accounting.ko.md) | 18/22 | 0/0 | L1 |
| `2026-12-13-finance-4a-banking-design.md` | EN@d32552d / KO@d32552d | 299/299 | 0/0 | L8 1. Intent |
| `2026-12-13-finance-4b-coinage-design.md` | EN@d32552d / KO@d32552d | 137/137 | 0/0 | L8 1. Intent |
| `2026-12-13-finance-4c-credibility-design.md` | EN@d32552d / KO@d32552d | 175/175 | 0/0 | L8 1. Intent |
| `2026-12-13-finance-4m-precious-metals-design.md` | EN@d32552d / KO@d32552d | 130/130 | 0/0 | L8 1. Intent |
| `2026-12-13-finance-ui-design.md` | EN@d32552d / KO@d32552d | 119/119 | 0/0 | L39 4. Screens |
| `2026-12-14-pixel-ui-design.md` | [EN](../specs/2026-12-14-pixel-ui-design.md) / [KO](../specs/2026-12-14-pixel-ui-design.ko.md) | 152/152 | 0/0 | L67 4.2 One pixel look (research item 5, user decision 2) |
| `2026-12-15-world-map-decision.md` | [EN](../specs/2026-12-15-world-map-decision.md) / [KO](../specs/2026-12-15-world-map-decision.ko.md) | 17/17 | 0/0 | L13 Reading the mockups |

## Docs/superpowers/plans (74)

| Source | Edition | Lines | Code blocks | Entry point |
|---|---|---|---|---|
| `2026-11-04-plan1-engine-foundation.md` | [EN](../plans/2026-11-04-plan1-engine-foundation.md) / [KO](../plans/2026-11-04-plan1-engine-foundation.ko.md) | 279/85 | 0/0 | L21 Global Constraints |
| `2026-11-04-rust-port-roadmap.md` | [EN](../plans/2026-11-04-rust-port-roadmap.md) / [KO](../plans/2026-11-04-rust-port-roadmap.ko.md) | 21/22 | 0/0 | L1 |
| `2026-11-07-plan2-world-build-pipeline.md` | [EN](../plans/2026-11-07-plan2-world-build-pipeline.md) / [KO](../plans/2026-11-07-plan2-world-build-pipeline.ko.md) | 250/85 | 0/0 | L21 Global Constraints |
| `2026-11-07-plan3-economy-systems.md` | [EN](../plans/2026-11-07-plan3-economy-systems.md) / [KO](../plans/2026-11-07-plan3-economy-systems.ko.md) | 178/60 | 0/0 | L20 Global Constraints |
| `2026-11-08-plan4-agents-finance.md` | [EN](../plans/2026-11-08-plan4-agents-finance.md) / [KO](../plans/2026-11-08-plan4-agents-finance.ko.md) | 149/65 | 0/0 | L21 Global Constraints |
| `2026-11-09-plan5-web-shell.md` | [EN](../plans/2026-11-09-plan5-web-shell.md) / [KO](../plans/2026-11-09-plan5-web-shell.ko.md) | 162/81 | 0/0 | L131 Task 7: Trading screens |
| `2026-11-09-plan7b-ui.md` | [EN](../plans/2026-11-09-plan7b-ui.md) / [KO](../plans/2026-11-09-plan7b-ui.ko.md) | 126/126 | 0/0 | L78 Task 6: Menu, dialogs and results screen (Codex, gpt-6.1-sol, medium) |
| `2026-11-09-plan7c-release.md` | [EN](../plans/2026-11-09-plan7c-release.md) / [KO](../plans/2026-11-09-plan7c-release.ko.md) | 94/94 | 0/0 | L30 Task 2: Hex tile map (Codex, gpt-6.1-sol, high) — user decision 2026-11-09 |
| `2026-11-10-plan6-scenarios.md` | [EN](../plans/2026-11-10-plan6-scenarios.md) / [KO](../plans/2026-11-10-plan6-scenarios.ko.md) | 135/79 | 0/0 | L113 Task 7: Web — scenario HUD, dialogs, results screen |
| `2026-11-10-plan7d-korean.md` | [EN](../plans/2026-11-10-plan7d-korean.md) / [KO](../plans/2026-11-10-plan7d-korean.ko.md) | 93/93 | 0/0 | L9 Languages (21 including English) |
| `2026-11-10-plan8-refactor.md` | [EN](../plans/2026-11-10-plan8-refactor.md) / [KO](../plans/2026-11-10-plan8-refactor.ko.md) | 45/54 | 0/0 | L9 Global Constraints |
| `2026-11-11-hires-asset-loader.md` | [EN](../plans/2026-11-11-hires-asset-loader.md) / [KO](../plans/2026-11-11-hires-asset-loader.ko.md) | 33/33 | 0/0 | L9 Contract (adopted as requested) |
| `2026-11-11-plan7a-non-ui.md` | [EN](../plans/2026-11-11-plan7a-non-ui.md) / [KO](../plans/2026-11-11-plan7a-non-ui.ko.md) | 43/45 | 0/0 | L9 Global Constraints |
| `2026-11-11-ui-assets.md` | [EN](../plans/2026-11-11-ui-assets.md) / [KO](../plans/2026-11-11-ui-assets.ko.md) | 114/114 | 0/0 | L11 Global constraints |
| `2026-11-15-economy-flow.md` | [EN](../plans/2026-11-15-economy-flow.md) / [KO](../plans/2026-11-15-economy-flow.ko.md) | 321/159 | 0/0 | L19 Global Constraints |
| `2026-11-15-economy-step3a.md` | [EN](../plans/2026-11-15-economy-step3a.md) / [KO](../plans/2026-11-15-economy-step3a.ko.md) | 306/198 | 0/0 | L22 Global Constraints |
| `2026-11-16-living-start.md` | [EN](../plans/2026-11-16-living-start.md) / [KO](../plans/2026-11-16-living-start.ko.md) | 238/121 | 0/0 | L183 Task 7: Chronicle and loading screen |
| `2026-11-19-forecast-output-market.md` | [EN](../plans/2026-11-19-forecast-output-market.md) / [KO](../plans/2026-11-19-forecast-output-market.ko.md) | 183/103 | 1/0 | L33 Global Constraints |
| `2026-11-22-bulk-trade.md` | [EN](../plans/2026-11-22-bulk-trade.md) / [KO](../plans/2026-11-22-bulk-trade.ko.md) | 190/77 | 0/0 | L44 Global Constraints |
| `2026-11-22-hex-joins.md` | [EN](../plans/2026-11-22-hex-joins.md) / [KO](../plans/2026-11-22-hex-joins.ko.md) | 303/126 | 0/0 | L49 Rulings |
| `2026-11-22-stock-decay.md` | [EN](../plans/2026-11-22-stock-decay.md) / [KO](../plans/2026-11-22-stock-decay.ko.md) | 174/102 | 0/0 | L45 Global Constraints |
| `2026-11-22-tag-tiles.md` | [EN](../plans/2026-11-22-tag-tiles.md) / [KO](../plans/2026-11-22-tag-tiles.ko.md) | 185/185 | 0/0 | L27 Rulings |
| `2026-11-23-hex-joins-fixes.md` | [EN](../plans/2026-11-23-hex-joins-fixes.md) / [KO](../plans/2026-11-23-hex-joins-fixes.ko.md) | 255/130 | 0/0 | L43 Rulings |
| `2026-12-06-merchant-algorithm.md` | [EN](../plans/2026-12-06-merchant-algorithm.md) / [KO](../plans/2026-12-06-merchant-algorithm.ko.md) | 267/269 | 0/0 | L5 Background |
| `2026-12-06-vehicle-capacity-spread.md` | [EN](../plans/2026-12-06-vehicle-capacity-spread.md) / [KO](../plans/2026-12-06-vehicle-capacity-spread.ko.md) | 48/67 | 0/0 | L5 Goal |
| `2026-12-08-statistics-office.md` | [EN](../plans/2026-12-08-statistics-office.md) / [KO](../plans/2026-12-08-statistics-office.ko.md) | 463/125 | 0/0 | L24 Why this work exists (read before any task) |
| `2026-12-09-wholesaler.md` | [EN](../plans/2026-12-09-wholesaler.md) / [KO](../plans/2026-12-09-wholesaler.ko.md) | 85/85 | 0/0 | L13 Execution and decision dependencies |
| `2026-12-11-intermediation-and-transport.md` | [EN](../plans/2026-12-11-intermediation-and-transport.md) / [KO](../plans/2026-12-11-intermediation-and-transport.ko.md) | 23/33 | 0/0 | L17 Proposed delivery sequence and checks |
| `2026-12-12-ledger-pipeline-refactor.md` | [EN](../plans/2026-12-12-ledger-pipeline-refactor.md) / [KO](../plans/2026-12-12-ledger-pipeline-refactor.ko.md) | 26/51 | 0/1 | L5 Evidence and priorities |
| `2026-12-13-finance-4a-banking.md` | EN@d32552d / KO@d32552d | 847/849 | 22/22 | L13 Global Constraints |
| `2026-12-13-finance-4b-coinage.md` | EN@d32552d / KO@d32552d | 317/319 | 8/8 | L13 Global Constraints |
| `2026-12-13-finance-4c-credibility.md` | EN@d32552d / KO@d32552d | 621/623 | 15/15 | L13 Global Constraints |
| `2026-12-13-finance-4m-precious-metals.md` | EN@d32552d / KO@d32552d | 727/729 | 16/16 | L13 Global Constraints |
| `2026-12-13-finance-ui.md` | EN@d32552d / KO@d32552d | 325/327 | 2/2 | L13 Global Constraints |
| `2026-12-14-pixel-ui.md` | [EN](../plans/2026-12-14-pixel-ui.md) / [KO](../plans/2026-12-14-pixel-ui.ko.md) | 167/167 | 0/0 | L80 Track A: screens (sequential, one Codex worker) |
| `2026-12-14-plan4-execution.md` | EN@d32552d / KO@d32552d | 151/151 | 0/0 | L7 1. Gates |
| `2026-12-15-request-board-repair.md` | [EN](../plans/2026-12-15-request-board-repair.md) / [KO](../plans/2026-12-15-request-board-repair.ko.md) | 146/125 | 0/0 | L13 Findings that start this plan |

## Docs/superpowers/research (14)

| Source | Edition | Lines | Code blocks | Entry point |
|---|---|---|---|---|
| `2026-12-14-engine-optimization-research.md` | [EN](2026-12-14-engine-optimization-research.md) / [KO](2026-12-14-engine-optimization-research.ko.md) | 331/433 | 0/0 | L7 1. Summary |
| `2026-12-14-merchant-game-ux-sources.md` | [EN](2026-12-14-merchant-game-ux-sources.md) / [KO](2026-12-14-merchant-game-ux-sources.ko.md) | 86/86 | 0/0 | L54 Twelve official screenshots from seven games |
| `2026-12-14-merchant-game-ux.md` | [EN](2026-12-14-merchant-game-ux.md) / [KO](2026-12-14-merchant-game-ux.ko.md) | 136/136 | 0/0 | L35 Constraints found in the interface and data |
| `2026-12-14-pixel-ui-references.md` | [EN](2026-12-14-pixel-ui-references.md) / [KO](2026-12-14-pixel-ui-references.ko.md) | 84/84 | 0/0 | L5 How to use this board |
| `2026-12-14-pixel-ui-ux-research.md` | [EN](2026-12-14-pixel-ui-ux-research.md) / [KO](2026-12-14-pixel-ui-ux-research.ko.md) | 88/88 | 0/0 | L5 1. Summary |
| `2026-12-15-godot-vs-tauri.md` | [EN](2026-12-15-godot-vs-tauri.md) / [KO](2026-12-15-godot-vs-tauri.ko.md) | 166/166 | 0/0 | L68 3.1 Keeping the screen responsive during long turns |
| `2026-12-15-steam-client-evidence.md` | [EN](2026-12-15-steam-client-evidence.md) / [KO](2026-12-15-steam-client-evidence.ko.md) | 31/27 | 0/0 | L7 Overlay and renderer constraints |

## Mockups and captures

Under Docs/superpowers/mockups, including nested files. See the [asset inventory](2026-12-15-ui-asset-inventory.md) for usage.

- `2026-12-14-market-day` (19) `artboards.ko.html`, `coast.png`, `compact-01-compare.png`, `compact-02-order.png`, `compact-02b-queued.png`, `compact-03-receipt.png`, `index.html`, `market-day-hex.png`, `market-day-preview.zip`, `mobile-01-compare.png`, `mobile-02-order.png`, `mobile-02b-queued.png`, `mobile-03-receipt.png`, `pc-01-compare.png`, `pc-02-order.png`, `pc-02b-queued.png`, `pc-03-receipt.png`, `stall.png`, `trade-hex.png`
- `2026-12-15-antigravity` (4) `a-mobile.html`, `a-pc.html`, `b-mobile.html`, `b-pc.html`
- `2026-12-15-hex-tiles` (59) `antigravity/1x/coast.png`, `antigravity/1x/forest.png`, `antigravity/1x/hills.png`, `antigravity/1x/mountain.png`, `antigravity/1x/pasture.png`, `antigravity/1x/plains.png`, `antigravity/1x/water.png`, `antigravity/4x/coast.png`, `antigravity/4x/forest.png`, `antigravity/4x/hills.png`, `antigravity/4x/mountain.png`, `antigravity/4x/pasture.png`, `antigravity/4x/plains.png`, `antigravity/4x/water.png`, `antigravity/coast.svg`, `antigravity/forest.svg`, `antigravity/hills.svg`, `antigravity/landscape.png`, `antigravity/mountain.svg`, `antigravity/pasture.svg`, `antigravity/plains.svg`, `antigravity/preview.png`, `antigravity/route.png`, `antigravity/terrain-1x.png`, `antigravity/terrain-4x.png`, `antigravity/water.svg`, `codex/1x/coast.png`, `codex/1x/forest.png`, `codex/1x/hills.png`, `codex/1x/mountain.png`, `codex/1x/pasture.png`, `codex/1x/plains.png`, `codex/1x/water.png`, `codex/4x/coast.png`, `codex/4x/forest.png`, `codex/4x/hills.png`, `codex/4x/mountain.png`, `codex/4x/pasture.png`, `codex/4x/plains.png`, `codex/4x/water.png`, `codex/coast.svg`, `codex/forest.svg`, `codex/hills.svg`, `codex/landscape.png`, `codex/mountain.svg`, `codex/pasture.svg`, `codex/plains.svg`, `codex/preview.png`, `codex/route.png`, `codex/terrain-1x.png`, `codex/terrain-4x.png`, `codex/water.svg`, `comparison.png`, `hex-tiles.zip`, `index.html`, `markers.png`, `recommended.png`, `viewer-1280.png`, `viewer-390.png`
- `2026-12-15-world-map-review` (10) `a-mobile.png`, `a-pc.png`, `b-mobile.png`, `b-pc.png`, `comparison-mobile.png`, `comparison-pc.png`, `index.html`, `original-mobile.png`, `original-pc.png`, `world-map-review.zip`

- `d32552d:Docs/superpowers/specs/2026-12-13-finance-ui-mockup.html`
- `.superpowers/mockups/tile-ui/{menu,index}.html` · `menu-ui-research.ko.md` · `trade-ui-research.ko.md`
- `.superpowers/mockups/windows-desktop/handover.md` · `web/test-results/harbor-pilot/`
- `.superpowers/mockups/windows-scene/` · [handover.md](../../../.superpowers/mockups/windows-scene/handover.md) · [Art-v2/](../../../.superpowers/mockups/windows-scene/Art-v2/) · [proof-trade/](../../../.superpowers/mockups/windows-scene/proof-trade/) · [trade-ux-validation.ko.md](../../../.superpowers/mockups/windows-scene/trade-ux-validation.ko.md)
- `D:/FES-transfer-lab/REPORT.ko.md` §§1–3 · `D:/FES-frame-lab/REPORT.ko.md` · `D:/FES-frame-lab/STACK.ko.md`

## Local reports and handovers

Main checkout, Markdown files grouped by folder. Start with the listed review, handover or final task. A gate applies only to its recorded range.
 `.superpowers/sdd/` (485)

| Folder | Count | Starting evidence |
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

## Reading other trees

Use the commit prefix with the indicated folder and filename, e.g. `git show d32552d:Docs/superpowers/plans/2026-12-14-plan4-execution.ko.md`.

Local changes and ignored reports require their own checkout. See the baseline for worktree locations.
