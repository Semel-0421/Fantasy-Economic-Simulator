# Merchant exits: employed-row capital, bankruptcy that completes, loans that end

Status: draft for the user's approval (2026-12-23). Korean copy: `2026-12-23-merchant-exits-design.ko.md`.
Marks: **[User]** decided by the user; **[Doc]** already stated in an approved document and not yet in code; **[Lead]** the lead's call, reported; **[Verify]** a fact the plan must check in code before it fixes the task.

## 1. Why

Measured on data/free, 86 weeks, seeds 1 and 2 (`.superpowers/sdd/merchant-demand/report.md`, "Cloud run 7", branch `claude/merchant-facility-demand`): 90 of 128 merchant rows (76 in seed 2) end at 0 coins and stay there. Three structures keep them there whatever the values are:

1. An employed row whose own coins are gone does nothing: `try_start_trip` returns at `cash <= 0` (`merchants/job_search.rs:95`), although its employer has coins and pays its costs.
2. Bankruptcy blocks itself: the first attempt lists the row's cart, that week's unpaid upkeep is financed by a recourse bill on the cart, nobody buys the cart, and an open bill refuses bankruptcy. 923 attempts, 0 completed.
3. A bank loan on cargo with no bid never ends, and an open loan refuses both bankruptcy and a second loan.

Present rules, with file and line: `Docs/superpowers/research/2026-12-23-merchant-insolvency-present-rules.md` (a code study by reading, not re-checked).

## 2. Goals and limits

- Every merchant row can leave the state "0 coins" by a rule: work, be dismissed, or go bankrupt and start again.
- A private failure is allowed and its loss falls on the creditors. No rescue, no new credit path, no money created.
- **Not here:** the values that make coins run out in the first place (tolls and route fees, starting coins, upkeep, the surplus levy) are for the last balancing pass **[User 12-22]**. Consignment or credit for a row without coins is dropped: it would not reach employed rows and would add a claim to rows already blocked.

## 3. Part E: an employed row trades on its employer's capital

**[User 12-23]** The employer keeps the row in working cash, and takes a share of the profit above it; the share is a term of the contract between the two. Three additions approved with it: the employer's capital comes back before anything is shared; the capital put in has a limit, and a row past it is dismissed; the share is a contract term now and bargaining comes in a later stage.

### 3.1 Two figures per employment
- `advanced` (A): the employer's coins that stand in the row. Every coin the employer puts into the row counts: the weekly top-up below and the shortfall funding that `pay_funded_outlay` already does.
- `own` (K): the row's own capital: its coins at the moment it was hired, plus its part of every profit shared since.

### 3.2 Every week: the top-up
Working cash W is the row's working cash as the engine already defines it for rows **[Verify: the figure the opening sweep uses, `seeding/opening.rs:114-121`]**.
If the row's coins are below W, the employer moves `min(W − coins, room under the limit, the group's coins)` to the row and A grows by it. The row pays its costs from its own coins as an own-account row does; the shortfall funding stays as a fallback and also grows A.

### 3.3 Every quarter opening: the settlement
1. Profit `P = coins − A − K`.
2. If `P > 0`: the employer receives `share × P`; K grows by the rest. If `P <= 0` nothing is shared and K is unchanged, so a loss is carried: no profit is shared again until the row is back above `A + K`.
3. Then the employer takes back capital the row no longer needs: `min(A, max(0, coins − W))`, and A falls by it. As K grows, the row funds itself and the employer's capital leaves.
- The wage of today stays; the share is on top of it **[Lead]**.
- The sweep at an opening (a row's coins above working cash go to the group) is replaced by this settlement; at hire the row's coins become K **[Lead]**. This changes who holds coins at the start; the values are for the balancing pass.

### 3.4 The limit
While `A > limit × W` the employer tops up no more and the row is marked for dismissal at the next quarter opening, as rows with wages unpaid over 13 weeks are today. `limit` is a config key (a balancing value).

### 3.5 At dismissal or the end of the employment
The employer's outstanding A is paid first from the row's coins; the rest is the row's **[Lead]**. What A is not covered is the employer's loss and is written off. The row keeps what is left and is on its own account.

### 3.6 The contract term
`profit_share` (permille) is stored with the employment. This package: the value comes from a config default by kind of employer; where the player is the employer, the hiring command carries it **[Verify: which command hires a row]**. Later stage, not here: employers post their share and rows choose; a row with capital of its own may leave.

### 3.7 A row at 0 coins may still take work that needs no purchase
The `cash <= 0` return moves behind the weighing of carriage requests whose goods the client provides. Rows of a carrier may not trade for themselves, so requests are their only work. **[Verify: who receives a carrier row's carriage income; the same settlement applies to it if it reaches the row.]**

### 3.8 Statistics
Top-up and return of capital are financial movements, not income. The employer's share is property income (a transfer kind of its own, outside GDP), like a dividend.

## 4. Part B: bankruptcy settles the debts and completes

For rows on their own account. An employed row does not go bankrupt; it is dismissed (3.4, 3.5) and from then on is on its own account.

- **B1 [Doc]** An open bank loan or an owed bill no longer refuses bankruptcy; they are settled by it. (`SYS_MERCHANTS.md`: a bankrupt leaves its loan unpaid. Merchant algorithm plan 4c: the proceeds repay the loan and the rest is written off. Finance 4a G4: the trade bank bears what it cannot recover.)
- **B2** Still deferred: a row that is travelling finishes its trip first; a pending dismissal or custody that was opened this turn, as today. A row on another continent is no longer refused: it is liquidated at the nearest market where it stands **[Lead]**.
- **B3 Liquidation.** Cargo, shelf lots under the row's title and the vehicle are offered to the dealer at the dealer price, as estate cargo and seized collateral are today. What no dealer takes passes in title to the row's owning group, which also pays the restart **[Lead]**; a lien on such a lot stays on the lot.
- **B4 Order of payment.** Proceeds of a pledged lot go to its bill first (the lien). Everything else, with the row's coins: wages, client claims, tax, operating debts (the custody order of today), then the bank loan, then what bills are still short.
- **B5 What is not paid is written off** as the creditor's loss: the loan through the existing loss booking of NPC loans; a bill's shortfall against the row ends (where a guarantor stands behind it, the guarantor pays the holder as at a missed payment today). A bill that still has pledged units on a shelf lives on as a claim on those units only and is written off by the existing rule when none are left, or at its due week **[Lead]**.
- **B6** A row that has a bankruptcy pending draws no new bill and no new loan **[Lead]**: the week's unpaid upkeep is a debt in the order above, not a new lien on the cart.
- **B7 Restart** as today: same row, starting capital from the owning group. **[Doc]** `SYS_BANKING.md` names the group and then households as the source; the code asks the group only and refuses when it is short (96 refusals in the run). The plan follows the document **[Verify: the mechanism facilities use for the households' part]**.
- **B8 [Doc]** Downsizing before bankruptcy (merchant algorithm plan 4b): a row in distress sells its cart a step down first. Approved and not built; built here as a task of its own.

## 5. Part C: a merchant's bank loan ends

- **C1** The bank seizes cargo wherever the row stands when it is not travelling, not only on the home continent **[Lead]**. It still sells only what a dealer bids for.
- **C2** A loan overdue for more than `merchant_loan_default_weeks` (config; a balancing value) with a balance left puts the row into bankruptcy (Part B), which pays what can be paid and writes off the rest **[Lead]**. So an open loan is never a permanent state.
- **C3** Collateral and limit rules are unchanged (cargo on board, 50%).

## 6. Check against the monetary rule

No rule here creates money or lets the state pay. Private credit stays on assets. Losses go to the lender (bank capital, a guild, the lending group, a guarantor) or to the employer. A failed row starts again only with coins that an owner puts in.

## 7. Acceptance

- Coins are conserved in every test and in a scratch run.
- Measured with the probe of run 7 on the same two seeds: bankruptcy completes when tried; no merchant loan or recourse bill of a row is older than its limit; an employed row whose employer has coins is not idle for lack of coins; the count of rows at 0 coins is reported before and after (no target value: that is balancing).
- Save and load at every point the game can save, with the new figures.

## 8. Approaches considered for Part E

1. The employer tops up working cash and takes a share of profit by contract (chosen, **[User 12-23]**).
2. The row trades on the employer's account directly, for a wage only: truest to "employed", but purchases, sales, liens and tax paths all change.
3. Only let a row at 0 coins take carriage requests: smallest, but a trading company's rows still cannot trade. Its content is kept as 3.7.

## 9. Left to the plan
The items marked **[Verify]**; names of config keys and their defaults (placeholders until balancing); save version steps; the broken-test table; how player-owned rows differ.
