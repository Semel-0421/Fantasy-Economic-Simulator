# Frontend design work beside the M3 client fit: what to read, where to work

2026-12-27 · Planner (Claude) · [한국어](2026-12-27-frontend-design-handoff.ko.md)

For the Codex session that does the frontend design work (look, layout, art assets). The user runs it apart from the Codex worker that fits the client to the M3 engine. This note decides nothing about the design. It says whether the two can run side by side, lists what there is to read and which document wins when two disagree, and names the user's decisions that no document holds yet.

## 1. Can it run beside the fit? Yes, on these terms

| | Fit worker (running) | Design session (new) |
|---|---|---|
| Branch | `codex/v44-m3-fit`, local only | its own branch, cut from the tip of `codex/v44-m3-fit` |
| Folder | its own worktree | another worktree, never the fit worker's |
| Owns | under `Tools/v44/`: the Rust shell `native/src/**`, every `.js`, `.cjs`, `.ts`, `.json` and `.csv` (logic, adapters, tests, fixtures), `index.html`; and `reports/tests/` | under `Tools/v44/`: every `.css` (also `native/*.css`), the images (`assets/**`, `art/`, `native/locals/**`, `native/advisors/`, `native/icons/`); new mockups, design documents |

**One writer per file.** The markup of the screens sits in the script files (most of it in `native/atlas.js`, `native/desk.js` and `native/counter.js`). They stay with the fit worker until its branch is reviewed and its two open engine hand-offs (section 4) are in. A markup change the design needs there is written down (file, element, what changes) and done afterwards, or asked of the fit worker.

Why this split is enough: the fit worker's 21 commits that wait for review change 16 `.js`, 17 test and 14 Rust files, 9 lines in three style sheets and no image.

Rules for both:

- The client is on no remote. `origin` is the public repository and holds no client file; client source never goes there, so the design branch is not pushed to `origin`. The private repository's remote is not set up in these worktrees; that is the user's call.
- The fit branch is the base until it lands: when it moves, rebase the design branch onto it.
- Orca worktrees land on C:, which is nearly full: build output and caches go to D: (`CARGO_TARGET_DIR`, the npm cache).
- While the fit worker runs its long chapter checks, do not start a Rust build of the shell in the same target folder.
- Commit by explicit path. Never `git add -A`; never stage `Packages/`, `ProjectSettings/`, build output or a file over 5 MB.
- Art assets are made by Codex only (user, 2026-12-22).

## 2. What to read: the newer one wins

The documents are on `origin/rust-port`, not in the client branch's tree: `git fetch origin`, then `git show origin/rust-port:<path>`, or a second checkout of `rust-port`. Paths below are under `Docs/superpowers/`; each has a Korean copy `.ko.md`.

1. The user's decisions in section 3.
2. `plans/2026-12-20-v44-client-migration.md`: the client moved to the current engine, command by command. Its split of owners is replaced: since 2026-12-20 Codex does the whole native client (shell and screens), Claude the engine.
3. `plans/2026-12-17-v44-native.md`: the V44 presentation and controls are kept; Rust owns state and outcomes.
4. `plans/2026-12-16-steam-only-decision.md`: Steam PC only.
5. `plans/2026-12-15-ui-masterplan.md` (revision 4) with `-ui-m0`, `-ui-m0-handoff`, `-ui-m1`, `-ui-delivery`, `-ui-player-journeys` and `-ui-art-direction`. Start from `research/2026-12-15-ui-document-index.md`; the approved baseline is `research/2026-12-15-ui-design-baseline.md`, the open points `research/2026-12-15-ui-open-decisions.md`, the map choice `specs/2026-12-15-world-map-decision.md`. It was written for the earlier `web/` client (Svelte, PixiJS): its file paths and technology do not describe the V44 client. Which of its stages and art choices still bind the V44 client is written down nowhere: where it and the V44 look disagree, ask the user.
6. `specs/2026-12-14-pixel-ui-design.md` and `plans/2026-12-14-pixel-ui.md`: one pixel-art look. A draft; the user's answers are in its section 2.1.
7. Bank screens: `specs/2026-12-13-finance-ui-design.md`, `plans/2026-12-13-finance-ui.md`, `specs/2026-12-13-finance-ui-mockup.html` (approved as a draft layout).
8. The systems a screen shows, under `specs/`: banks, coinage, credibility and metals `2026-12-13-finance-4a` to `-4m`; seasons `2026-12-15-seasons-manor-patronage-design.md`; share market `2026-12-20-unified-stock-market-design.md`; statistics `2026-12-22-statistics-and-forecast-formulas-design.md`; state bonds `2026-12-22-state-bond-tax-anticipation-design.md`; tile map and movement `2026-12-25-tile-territory-and-movement-design.md`; late debts `2026-12-26-overdue-interest-design.md`. Later decisions: `research/2026-12-23-decisions-and-patch-log.md`.

Not on `rust-port`: the mockup images, `Docs/superpowers/mockups/` (26 MB with archives). They are on the branch `origin/backup/2026-12-23-main` and on disk in the main checkout.

## 3. The user's decisions that the documents do not all hold

| Date | Decision |
|---|---|
| 12-13 | Bank screens are ordered by counter: national bank, postal bank, trade bank, village post office. |
| 12-14 | One pixel-art look for everything; the mood is a cheerful fantasy town where trade happens. Palette B "Market day": dark top bar, light warm wood page, lighter sea, teal and red accents. |
| 12-14 | Another town shows only the last quote seen there and its age: no stock, demand or profit estimate. |
| 12-14 | Game quality comes first; the first-trade guide is a normal feature of the game (scenario 1 and free mode). |
| 12-16 | Steam PC only. The bank, coinage and credibility screens belong to stage UI-M4. |
| 12-19 | Languages: the top 20 of the Steam survey of November 2026. |
| 12-24 | Looks of people: a scenario uses a fixed mix; free mode with a random seed lets the player choose random looks or one fixed species. There is no global default look. In no client plan yet. |
| 12-25 | Map: nodes are administrative only; territory and movement are on tiles; movement is weekly; a way is ranked by cost, then time, then safety, and the player can change that order. |
| 12-26 | 1 gold = 100 silver; the engine counts silver. The player's cash always reads "n골드 m실버" (gold and silver, both parts). |
| 12-26 | At the balancing the whole price level is set again so that necessities cost silver. Planner's advice: do not size a layout to today's amounts. |

## 4. Engine changes on their way that screens will show

- **Share sale that fills partly** (user, 12-27): the owning group buys what it can pay, the households of the nation the rest, the unsold shares stay with the player. The sale screen needs a result "sold n of m". In work.
- **View fields the fit worker listed as missing**: fee and weekly limit of a hoard order; margin, call deadline and largest borrow of a short position; rows of listed ventures; release week of each report; the week's movement allowance and queued steps; per tile the roads to its neighbours and its body of water, per route its path of tiles. Ordered 12-27; the exact names come with the engine's report.
- **Seasonal screens**: the engine has the seasons; no screen is connected yet.
