# Plan 4 UI design: bank counters and the money card

Status: draft layout approved by the user, 2026-12-13; this document awaits the user's review. Korean copy: `2026-12-13-finance-ui-design.ko.md`.
Draft layout: `2026-12-13-finance-ui-mockup.html` (open in a browser). Engine designs: `2026-12-13-finance-4a-banking-design.md`, `-4b-coinage-design.md`, `-4c-credibility-design.md`.

Marks: **[User]** decided by the user. **[Proposal]** the Planner's call, open to correction. **[Builder]** left to the builder (Codex).

## 1. Intent

Plans 4a, 4b and 4c give the player new things to do at banks and new facts about money. Today the web game has no bank screen: deposits and loans show only as totals in the purse, and the finance tab holds exchange, bonds, licences, shares, the newspaper and reports. This design gives the player a place to use each bank and one card that tells the state of the continent's money.

## 2. Goals, non-goals, anti-goals

Goals
- Every player command of 4a and 4c can be given from a screen, with its cost shown before it is sent and the reason shown when it is refused.
- The player can compare the two private banks without opening both.
- The player can see, on one card, why money is losing value: who debased, who is at war, how far supply is over the path.
- Each stage ships alone, after the engine plan it belongs to.

Non-goals
- Charts of history, map overlays, new guide chapters. Later work.
- Any rule. The screens show what the engine's views give and send the engine's commands; they compute nothing but text.
- A change of the game's colours or type. The existing tokens are used as they are.

Anti-goals
- A promise in the wording that the rules do not make: a time deposit's rate shown as fixed, a fund shown as safe.
- A screen that offers a counter the player cannot use here without saying why.
- Text that exists in only some of the 21 languages (English and 20 others).

## 3. Decisions

- **[User]** Counters, not products. A bank screen lists the counters at the player's node; the player opens one and sees only what that counter sells. (The alternative, tabs by product with a bank chooser inside, was shown and not chosen: products that only one bank has would sit awkwardly.)
- **[User]** The mockup is the draft layout. Codex builds from it and may change spacing, order inside a section and wording where the build shows a better way; it may not drop an element this document lists. The user looks at captured screens at the end of each stage (section 7).
- **[User]** Codex builds the UI.
- **[Proposal]** Where the mockup splits a purchase into price and fee, the screen shows the total from the engine's preview and the rates from the view. The split would be a calculation in the screen.
- **[Proposal]** A new tab `bank` sits after `finance`. On phones it is reached through "more", as `finance` and `log` are today.
- **[Proposal]** The money card and the newspaper filter live in the finance tab beside the reports, because they are read, not acted on.

## 4. Screens

### 4.1 Counter list (tab `bank`)

- B1 Heading: the node's name. Under it one line: coins in hand, deposits in total, loans in total.
- B2 One row per counter at this node, in this order: national bank, postal bank, trade bank. Each row names the counter and shows what a player compares:
  - national bank: custody deposit held; when the player has no company, the row is shown closed with the line "open after you found a company" (4a O5);
  - postal bank and trade bank: the advertised 52-week time-deposit rate, the loan rate, the player's deposits there; the trade bank also the standard coin's premium (from 4c); the player's main bank carries a mark.
- B3 At a village the list has one row, the post office (4a N2). At a node with no branch and no post office the screen says so and still shows B1.
- B4 A row is a button. It opens the counter (4.2) in place; a back control returns to the list.

### 4.2 A counter

Sections are the game's folding cards. A section the counter does not sell is absent, not greyed.

| Section | National bank | Postal bank | Trade bank | Post office (village) |
|---|---|---|---|---|
| Deposits (demand; custody at the national bank) | yes | yes | yes | no |
| Time deposits | no | yes | yes | no |
| Loans | policy loan | yes | yes | no |
| Fund | no | yes | yes | no |
| Money order | no | yes | no | yes |
| Coin hoard | no | no | yes (4c) | no |
| Bank shares | no | yes (at most half) | yes | no |
| Policy (controlling holder) | no | no | yes | no |
| Main bank choice | no | yes | yes | no |

- C1 Counter heading: bank and branch; one line with the bank's capital, for the trade bank the money held for guarantees, and the player's shares.
- C2 Deposits: balance; an amount field; put in and take out.
- C3 Time deposits: a table of terms with the advertised rate; one line with the share of the bank's time deposits now out on loan; a term chooser, an amount and "open"; the player's open deposits with their maturity week. Fixed wording beside it: no withdrawal before maturity; the rate is an estimate; loan losses are shared by depositors.
- C4 Loans: the rate, how much the player's collateral allows, the balance owed with the weekly instalment; borrow and repay. A lender in a credit crunch or under its capital floor says so in place of the borrow button.
- C5 Fund: unit value, yearly fee, units held and their value; buy by coins, redeem by units. Fixed wording: value moves; nothing is guaranteed.
- C6 Money order: destination (a post office of the same nation), amount, the fee; orders waiting for the player with where to collect them.
- C7 Coin hoard: the standard coin with its issuer and fineness, the premium, the risk mark-up when it applies (in the warning colour, with the word that a debasement is near), the fee; a coin count with the total the purchase takes from the purse, read from the engine's preview; the player's hoard by row with this year's selling value; sell. Fixed wording: a hoard earns nothing.
- C8 Bank shares: the price of a share, the shares outstanding, the shares held and the player's part in percent, the last dividend (the bank's and the player's part of it); buy and sell; a sale that was only partly filled says how many were sold. When the share count changed this year, one line says how: a paid issue (the player's part is smaller), a bonus issue (unchanged), a consolidation (unchanged), a buy-back (larger) or a write-off (4a O6–O9). When a paid issue has given the player a right, a line says how many new shares may be bought, at what price and until when, with a button that takes them up (4a K4a).
- C9 Policy: shown only to a holder of more than half of the shares; the four settings of 4a O4 with their allowed ranges.
- C10 Main bank: a control that makes this bank the player's main bank in this nation (4a D4).
- C11 Every action shows, before it is sent, what it will cost or pay: the change in the player's coins and deposits between the purse now and the engine's preview of the queued order (the path the market already uses). A refusal shows the engine's reason in words.

### 4.3 Money card (finance tab)

- M1 For the continent the player is on: the standard coin, quality, trust. (4c; absent until then.)
- M2 Supply against the path: a bar with the path target marked, the two figures, and a line when supply is over the path and standard minting is stopped. (4b)
- M3 A table of the continent's nations: fineness, coin credibility, fiscal credit (4c), bullion, coins minted at the last yearly mint (4b). Figures under 1.0 in the warning colour; a clean-record bonus in the good colour.
- M4 "Happening now": emergencies with their kind and year, debasements of this year, recoinages under way. (4c)
- M5 The card is read-only.

### 4.4 Elsewhere

- E1 Purse: deposits by bank, time deposits, fund units at value, hoard at this year's value, loans by lender. Totals stay.
- E2 Market: "pay from deposit" names the bank the payment comes from (4a D5) and is absent where that bank has no branch.
- E3 Newspaper: a filter for money news, covering the six kinds of 4c.
- E4 Exchange (the finance tab's list of facility and venture shares): each holding also shows the shares outstanding and the player's part in percent, and the same line as C8 when the company's share count changed this year (4a 6.14). A write-off in a bankruptcy is told in the log, with what the player was paid, or for a short sale what the player paid to close it. A right from a paid issue is shown and taken up as in C8.
- E5 Company filings: a table of the quarter's changes of share counts, and for a write-off the proceeds, the residual, the holders' loss, the short seller's gain and the realised gain; the balance shows the outside holders' part beside equity (4a K11).

## 5. Rules for every screen

- R1 All text comes from the catalogue, in all 21 languages, in the stage that adds it. No text is built by joining fragments.
- R2 Numbers use the game's number format. Rates are shown per year.
- R3 Controls are at least 44 px high on phones, reachable by keyboard, and labelled for screen readers; the folding cards are the game's `details`.
- R4 Colour never carries meaning alone: a warning figure also has a word or a mark.
- R5 The screens use the existing tokens. One known shortfall is recorded, not fixed here: dark text on the gold primary button measures 4.1:1 against the 4.5:1 guideline.
- R6 The screens read only the views the engine plans define (`PrivateBanksView`, `CoinageView`, `CredibilityView`, the purse, the shares view) and send only their commands. A figure a screen needs and a view lacks is added to the view on the engine side, not worked out in the screen. Each stage begins by carrying its view across to the web: the view's name in the wasm layer, its schema in `web/src/sim/types.ts`, and a sample written by `engine/fes-sim/tests/web_fixtures.rs`.

## 6. Stages

1. **UI-4a**, after 4a is finished: the `bank` tab, the counter list, all sections but the coin hoard, E1, E2.
2. **UI-4b**, after 4b: the money card with M2 and the 4b columns of M3.
3. **UI-4c**, after 4c: the coin hoard (C7), the premium in B2, M1, the 4c columns of M3, M4, E3.

## 7. What done looks like

- Per stage: the web checks pass (`npm run lint`, `typecheck`, `test`, `test:ui`, `build`, `deadcode`, `dup` in `web/`); a test for each section's text and each command sent; the language test passes with the new keys in all 21 languages.
- Per stage: captured screens of each new screen, desktop and phone width, in Korean and English, handed to the Planner. **[User]** The user looks at them and the layout is final only then.
- An end-to-end test per stage plays one path: 4a deposit, time deposit, loan and repay; 4c buy and sell a hoard.

## 8. Left to the builder

- File and function names, the split of `ui/` files under the project's length limits, the DOM inside a section.
- How the counter list and a counter share one panel (in place, or a dialog on phones).
- Wording in the catalogue beyond the fixed warnings of 4.2, which must keep their meaning.
