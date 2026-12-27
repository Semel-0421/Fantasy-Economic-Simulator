# Pixel UI design: one pixel-art look, readable trade screens, and a guided first trade

Status: draft for the user's review, 2026-12-14. Korean copy: `2026-12-14-pixel-ui-design.ko.md`.
Plan: `Docs/superpowers/plans/2026-12-14-pixel-ui.md`. Research: `Docs/superpowers/research/2026-12-14-pixel-ui-ux-research.md` (Codex, written without running the game; its **unverified** items are not treated as facts here).

Marks: **[User]** decided by the user. **[Proposal]** the Planner's call, open to correction. **[Builder]** left to Codex. **[Engine]** needs engine support; not built by this plan.

## 1. Intent

The web game works, but it does not yet look like one pixel-art game, and the trade loop asks the player to know too much. This design gives the whole screen one pixel look, set in a cheerful fantasy town full of trade. It makes text and controls readable and states clear. It fits the layout to short and narrow frames, guides the first buy, travel, sale and receipt, and lets the player compare a town's prices with the last prices seen elsewhere. The engine is not changed.

## 2. Decisions

### 2.1 The user's answers, 2026-12-14

- **[User] Game quality first, not a judging path.** There is no special entry scenario and no flow tuned for judges. The first-trade guide is a game feature that works in scenario 1 and in free mode. The Chroma deadline (2027-01-07 23:45 PT) still sets the schedule, not the design.
- **[User] One pixel-art look.** Every picture and every piece of chrome is drawn in one pixel style. The mood is a cheerful fantasy town where people trade.
- **[User] Market information: the last price seen and its age.** For other towns the screen shows the prices the player last saw there and how many weeks ago. It shows no stock, demand or estimated profit for other towns.

### 2.2 Earlier decisions this design keeps

- Plan 7B (2026-11-09): wood frame and parchment cards, gold for coins and the one primary action, tabular numbers, 4 px spacing, 0/2 px corners, 44 px touch targets, reduced motion honoured, no runtime network calls.
- Plan 7E and the asset plan (2026-11-11, 2026-11-16): pictures are 4× files from the local image model, drawn at logical size with linear filtering and mipmaps; `ui/frame.png` is drawn by script; the sizes in the manifest stay.
- Plan 7D and the font profiles: Korean display text in Galmuri11, Korean body text in the system face (Malgun Gothic / Apple SD Gothic Neo); English headings in Pixelify Sans, body in the Atkinson stack.
- GDD 07: week, location, cash and cargo always visible; reasons beside unavailable offers; observation week shown for remote quotes.
- Plan 4 UI (2026-12-13): bank counters are their own tab and stages. This design changes only shared tokens and states they inherit, and adds nothing to the bank screens.
- Tag tiles (2026-11-22): the terrain vocabulary and specialty markers stay.

## 3. Goals, non-goals, anti-goals

Goals
- One look: chrome and pictures share a pixel grid, a palette and a light direction.
- Every essential text at 16 CSS px or more; every text pair at 4.5:1 or more (3:1 for large text and control edges).
- Week, location, coins, cargo and Next week reachable in every frame size listed in section 4.3.
- A new player completes buy, travel, sell and finds the receipt with only the hint card's help.
- The player sees the last price seen in a chosen town, with its week and age, beside the local price.

Non-goals
- Any change under `engine/` or `data/`. Needed engine support is listed in section 5 and planned elsewhere.
- New scenarios, new rules, sound work, the bank screens (Plan 4 UI), the Windows/WPF prototype.

Anti-goals
- Projected profit in another town, a quote presented as guaranteed profit, a "best route", or a price without its observation week.
- Decoration that pushes data out of a short frame.
- Text in only some of the 21 languages.

## 4. Design

### 4.1 Type and control states (research item 4)

- **[Proposal]** Pixel faces only for display text, at sizes on their grid: Korean Galmuri11 at 24 or 36 CSS px (2× or 3× its 12 px design size); English Pixelify Sans at 24 or 32 px. Display text means page and card headings, the coin figure, the week and the Next week label. Tab labels, buttons, tables, forms and dialogs use the body face.
- **[Proposal]** Body, table, button and input text at 16 px or more, line height 1.5. Tables lose `0.9rem` and fractional padding; numbers right-aligned with `tabular-nums`; a currency label beside every coin figure that can be in another coin.
- **[Proposal]** Korean wraps with `word-break: keep-all` and `overflow-wrap: anywhere` as the fallback for long strings.
- **[Proposal]** The primary button uses `--gold-bright` (#F3C14A) with dark ink: 9.40:1 instead of 4.12:1. `--gold` (#B07716) stays for coin icons and edges, never under text.
- **[Proposal]** States by shape as well as colour:

| State | Look |
|---|---|
| Hover | border 2 px darker (wood) |
| Pressed | inset 2 px dark border, content moved 1 px down |
| Selected (tab, row, town) | persistent marker: a 4 px bar on the leading edge plus the dark fill already used for the active tab |
| Focus | a separate 2 px outline in `--focus` with 2 px offset, never replaced by hover |
| Disabled | flat fill, wood text (6.10:1), and a visible reason line under or beside it, tied with `aria-describedby` |

- **[Proposal]** Reasons come from what the screen already knows (cash, cargo room, travelling, not at a market) or from the engine's refusal text. The screen never works out a rule the engine has not stated.

### 4.2 One pixel look (research item 5, user decision 2)

- **[Proposal] The grid.** Every image is drawn on a 4× grid: one art pixel is a 4×4 block of the file. With linear filtering and mipmaps, as the loader does today, a 4× file shown at logical size is exact at DPR 1 and DPR 2 and only slightly soft at 1.25 and 1.5. No loader or manifest size changes.
- **[Proposal] Pictures from the image model become pixel art by a pixelize step.** Each generated 4× picture is reduced to its logical size by averaging, quantized to the art palette, given hard alpha (cut at 50%), then enlarged ×4 by nearest neighbour. The result fits the existing contract and is real pixel art. A family keeps its pre-pixelize file only if the review sheet shows the pixelized one unreadable at logical size (expected risk: 24 px goods), and that exception is listed in the asset log.
- **[Proposal] Chrome drawn by script** on the same grid and palette: the frame (already), button (normal, hover, pressed, disabled), tab, card heading ribbon, divider, and 16 px status icons (up, down, warning, clock, coin, cart, receipt, pin). Dark 1-art-pixel outline, light from the top left, 2-step shading.
- **[Proposal] Mood: a cheerful fantasy market town.** Rules for the image model and the review: warm daylight, awnings and banners in the accent colours, lanterns, crates and sacks, rounded friendly shapes, no grime, no gore, no dark-fantasy props. Faces, where any appear, are simple and smiling. These rules go into the generation rules file and the asset log.
- **[User] Palette "Market day" (D1 = B, 2026-12-14; section 7).** The top bar stays dark wood; the page behind map and panel becomes warm light wood; the map's sea lighter; teal and red awning accents join the palette. This replaces the "Guild night" page background of 2026-11-09 and keeps its top bar.
- **[User] Reference board.** Web references of similar pixel-art market towns, palettes and UI kits are collected as links with notes in `Docs/superpowers/research/2026-12-14-pixel-ui-references.md` (+ `.ko.md`). **[Proposal]** They guide principles only (palette warmth, light, outlines, frame habits). No reference image is downloaded into the repo or fed to the image model, and no character, logo, tile or layout of another game is copied: the Chroma rules require original work.
- **[Proposal]** CSS `image-rendering: pixelated` only for images drawn at an integer multiple of 1× (none today); `auto` for the 4× files, as now. Map labels stay in screen space; the map keeps linear sampling during smooth zoom.

### 4.3 Layout by frame size (research item 2)

The game runs in browser windows and in embedded frames (for example a gallery iframe), so the layout follows the frame's own width and height.

| Mode | When | Layout |
|---|---|---|
| Wide | width ≥ 900 and height ≥ 640 | today's desktop: top bar, map left, tabbed panel right |
| Short | width ≥ 720 and height < 640 | one 48 px top bar (coins, week, location, cargo, Next week); map left at 50%, no 560 px floor; panel right with its own scroll; the travel card folds to one line that opens over the map |
| Compact | otherwise (narrow) | today's phone sheet; at 640 px height the map keeps at least 35% of the height; Next week always visible |

- **[Proposal]** Only data tables scroll sideways, inside their card, with a sticky first column. The page never scrolls sideways down to 320 px.
- **[Proposal]** Rows with an input and a button (requests, market) use a grid whose button column never clips; the 2026-12-06 capture at 1280×800 shows "Take" cut off at the right edge.
- **[Proposal]** The route list stays usable when the map is hidden or folded.
- **[Builder]** The exact thresholds may move by up to 40 px if the captures show a better split; the plan's frame list (Plan section "Frame checks") must still pass.

### 4.4 First-trade guide (research item 1)

- **[Proposal]** A small "next step" card, anchored to the top of the right panel (sheet top in compact mode), reads the game state each week and shows one line and one button that goes there:

| State | Line (English draft) | Button |
|---|---|---|
| at a market, cargo empty | Buy something cheap here. | Open market |
| cargo held, no destination | Pick a town to sell in. Prices you saw are on the map card. | Choose town |
| destination chosen, not travelling | Set off for {town}. | Open travel |
| travelling | On the road. Arrives week {n}. | Next week |
| arrived with cargo | Sell your {good} here. | Open market |
| first sale settled | Your receipt is in the ledger. | Open receipt |

- **[Proposal]** It shows in scenario 1 and in free mode until the first receipt is opened or the player hides it; it never covers the control it points to and takes no focus. A setting brings it back. The existing four-step coach marks of Plan 7B stay as the first introduction.
- **[Proposal]** Storage as today (`localStorage` with try/catch); blocked storage still plays.
- Claude writes the English and Korean lines in the task brief; Codex does not invent copy.

### 4.5 Market comparison and order correction (research item 3, user decision 3)

- **[Proposal] Price notebook, kept by the screen.** At each week the player stands at a market, the screen records that market's quotes (good, buy price, sell price, stock) with the week. It keeps the last 8 observations per town. It records only what the market view showed the player; it computes nothing.
- **[Proposal]** The notebook is saved as a sidecar record of the save slot in `SaveStore` (beside the map seed), and lives in memory for an unsaved game. A load restores it. Old saves without it start empty.
- **[Proposal] Destination column.** When a town is selected on the map or in the travel card, the market table adds "Sells there" for each good: the last seen sell price and "week {n}, {k} weeks ago", or "not seen". No difference column and no profit figure (user decision). Sorting by good, by price here and by price seen there.
- **[Proposal] Order correction.** In the order preview the quantity stays editable; the preview refreshes through the engine's `preview_queued` after a short pause. Cancel returns focus to the good's row. Errors from the engine show in words beside the field.
- **[Engine]** Cancelling an order already queued for this week needs a command the engine lacks (E1). Until it exists the screen says "Queued orders run at Next week" under the queue.

#### 4.5.1 Compare purchase cost with the local shop bid on the Sell tab

**[User request · 2026-12-16]** Let players compare what they paid with what they could earn before selling held goods at the current market. Defer implementation until after refactoring. Never forecast profit from another town’s historical quotes.

- **Item rows** show the good, sellable quantity, my average purchase price, shop bid, gain or loss per unit and margin side by side. The bid is what the shop currently offers to pay the player. Use signs and profit, loss or break-even labels alongside color.
- **Comparison basis.** Group sellable holdings by good and grade. Divide the total purchase cost of the remaining units by their quantity for the weighted average. Unit gain = shop bid − average purchase price. Margin = unit gain ÷ shop bid × 100. The denominator is revenue, not cost.
- **Quantity selection.** Refresh projected units filled, proceeds, purchase cost of those units, total gain or loss and margin from the engine preview. Show requested quantity alongside a partial fill. Projected gain = proceeds − cost of the expected fills. Margin = projected gain ÷ proceeds × 100. Use the order preview when fills span multiple prices or the selected lots differ from the inventory average. Round only for display.
- **Limits.** Compare proceeds with purchase cost only. Do not imply net profit after separate freight or taxes, or a guaranteed fill. Preserve engine cost allocation and settlement rules. Show “Cost unknown” for an affected comparison if any required cost is missing, and “Cannot compare” for mixed currencies without an engine conversion basis. Never substitute zero for missing cost. Show “No fill expected” for zero projected units and “—” for margin on zero proceeds.
- **Acceptance example.** Buy two units of grain at 10 G and three of the same grade at 16 G. The average is 13.6 G. A 17 G bid gives +3.4 G per unit and +20% margin. A full five-unit preview must reconcile 85 G proceeds, 68 G cost and +17 G projected gain. Also verify a loss, break-even, partial fill and missing cost.

### 4.6 Weekly change, short history, alert links (research item 6)

- **[Proposal]** In the market table, each price shows its change since the previous observation in this town: "↑ +3", "↓ −2" or "=", with the week it is compared with when that is not the last week. Arrow and sign, not colour alone.
- **[Proposal]** Selecting a good opens a short history from the notebook: up to 8 lines "week {n}: buy {a} · sell {b}". Gaps are left as gaps. No chart.
- **[Proposal]** A log entry that names a place (a trade fill, a request, a contract, a raid, an arrival) gets a "Show" button that selects the place on the map and opens the tab that fits it. **[Builder]** maps event kinds to tabs from the event schema in `web/src/sim/types.ts`.
- **[Engine]** A full weekly price series for towns the player has not visited (E4) is not shown.

## 5. Engine support needed (not in this plan)

| Id | Need | Used by | Without it |
|---|---|---|---|
| E1 | Command to remove an order queued for this week | 4.5 | note "Queued orders run at Next week" |
| E2 | Route cost quote (fees, tolls) per destination in a view | future comparison | not shown; no profit estimate anyway (user decision) |
| E3 | Known quotes held in engine state and the save | 4.5 notebook | notebook kept as a save-store sidecar by the web |
| E4 | Weekly price history per market | 4.6 | history only from the notebook |

Each item is a separate engine plan after Plan 3, if the user asks for it.

## 6. Rules for every screen

- R1 All new text comes from the catalogue, in all 21 languages, in the stage that adds it. No text joined from fragments. Claude writes English and Korean; Codex adds the other 19 by the project's existing translation practice and the language test.
- R2 Colours only from tokens; no raw hex outside `tokens.css` and the Pixi colour module (existing test).
- R3 The screen shows what views give and sends what commands exist. The notebook only stores what was shown.
- R4 Controls at least 44 px high in compact mode and 24×24 px elsewhere; keyboard reachable; focus visible.
- R5 Reduced motion: state changes without movement; one 120–200 ms border or fill change otherwise.
- R6 Files under the project's length limits.

## 7. Palette decision (answered)

**D1 Palette for the cheerful town. The user chose B on 2026-12-14.**
- A. Keep "Guild night": dark wood frame, parchment cards. Cheerfulness comes from the art (awnings, banners, lanterns) and two accents. Nothing decided on 2026-11-09 changes.
- B. **Recommended:** "Market day". The top bar stays dark wood so coins and Next week stand out, but the page background behind the map and panel becomes warm light wood (`--wood-light` family), the map's sea lighter, and two awning accents (teal and red) join the palette for tags and badges. Every text pair is re-measured and must pass section 3. Reason: a cheerful daytime town reads better on light wood; the dark top bar keeps the strong frame of the current look.

## 8. What done looks like

Per stage, in the plan: the web gates pass; captures of every changed screen at every frame size of the plan, in English and Korean, are handed to the Planner; no axe serious or critical violation, colour contrast included; the user looks at the captures of the art stage before its assets are committed.
