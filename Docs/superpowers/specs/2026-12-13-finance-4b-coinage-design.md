# Plan 4b: National Coins, the k% Path and the Bullion Reserve — Design

Status: approved by the user, 2026-12-13. Amended the same day by Plan 4m (`2026-12-13-finance-4m-precious-metals-design.md`): the metal of coins is solith and argen from the mines, not a deposit kept as a number. The amended rules are M1–M5, C1–C4 and section 6.
Base decision: DEC-144 items 3 and 4. Comes after Plan 4a (`2026-12-13-finance-4a-banking-design.md`) and before Plan 4m, which comes before 4c.

Marks: **[User]** decided by the user in the 2026-12-13 dialogue. **[Proposal]** the Planner's rule, which the user may change. **[Builder]** left to the builder. **[Draft]** a number that changes only with the user's approval after measurement.

## 1. Intent

Today each continent digs 3% of its remaining gold and silver every year and turns all of it into coins. In the first year the coin supply grows about 12%, then less each year, and interest groups can push the rate up or down. Money growth follows geology and politics.

4b makes money growth a rule. Each continent's coin supply follows a fixed path of k% a year. Nations hold the minting right and the metal; metal that the path has no room for waits in a bullion reserve. 4b also starts the ledger of coins by issuer and fineness, so that 4c (credibility, debasement, recoinage) has something to stand on. The metal is solith and argen, the goods the mines dig (Plan 4m).

## 2. Goals, non-goals, anti-goals

Goals
- A continent's coin supply never exceeds its path. It falls short only when the continent's nations hold too little bullion.
- Every coin in circulation is on the books of one issuing nation at one fineness.
- Metal is accounted for: a nation's bullion changes only by metal it receives and metal it strikes into coins (M4).
- Nobody, the player included, can move k or the path.

Non-goals
- Credibility, different coin values, debasement, Gresham's law, recoinage, newspapers on money: 4c. In 4b every nation mints at the same standard fineness, so all coins of a continent are worth the same.
- How a nation gets its metal: mining rights, pre-emption, purchases on the market, treasure and alchemy are Plan 4m. **[User]** (2026-12-13, replacing the earlier non-goal that kept metal as a number) The metal of coins is solith and argen, the goods the mines dig. 4b builds the bullion reserve, its start stock and the one function through which metal enters it; 4m builds what calls that function.
- Coins tagged by issuer in wallets. DEC-144: the engine tracks only the continent's composition.
- Exchange between continents and the international bank's rules: unchanged.
- Web screens: a later UI plan, together with 4a's.

Anti-goals
- A rule that lets coin supply jump over the path "just this once" (events, state need, rounding).
- Coins created anywhere but the yearly mint.

## 3. Constraints

- Built on finished 4a code. The national wallet is `Account::BankReserve(nation)`.
- Only minting creates coins (DEC-061). Minting is a journal transfer `Genesis → BankReserve(nation)`, `TransferKind::Mint`.
- Prices, ledgers and statistics stay in the continental unit (DEC-144 item 3). `node_currency` keeps returning the continent.
- Saves from before 4b do not load (same rule as 4a M1).
- Golden-hash equality is no gate; fixtures are re-recorded at the end.
- Plan 2's baseline failures are not repaired here.

## 4. Approaches

1. **Mint once a year (chosen) [User].** At the first week of the year the path gives the room, nations mint into it and the rest stays as bullion. It matches today's timing, the `CurrencyMinted` event and the yearly statistics, so the least changes. A year's coins reach the wallets at once; at k near 3% that is small. (No metal is dug as a number: it comes from Plan 4m's mines.)
2. Mint every week. The supply follows the path smoothly and state spending is not bunched at the new year, but minting, the ledger and the yearly tests and statistics would all move to a weekly clock. Not chosen.
3. Tag every wallet's coins by issuer. Ruled out by DEC-144.

## 5. Rules

### 5.1 Metal

- M1 **[User]** (4m U1, U2) The coin metals are the goods solith and argen, counted in fine units: a unit of the mid grade is one fine unit and the other grades count by their fine content (4m U2a). One fine unit of solith strikes `coinage.coins_per_solith` (100 **[Draft]**) standard coins and one fine unit of argen `coinage.coins_per_argen` (80 **[Draft]**); these pars are the goods' base prices. There are no deposits kept as numbers: `initial_gold_reserve`, `initial_silver_reserve`, their continent spread, `coins_per_gold_unit` and `coins_per_silver_unit` are removed.
- M2 (4m P4, P5) At world start each nation holds bullion worth one bullion target, half in each metal by coin value, in whole units rounded down. The bullion target is `mint.bullion_years_permille` (1500 **[Draft]**) of the nation's even share of the year's step of the path (k × the path target ÷ the continent's nations). After that, metal enters a nation's bullion only through one function; in 4b nothing calls it, and 4m's pre-emption and purchases do. Nothing is dug as a number: `currency.mint_rate_per_year` is removed.
- M3 Bullion is the nation's own. In 4b it is used only for minting. 4m builds the way to offer it on a market; 4c calls that in an emergency and uses bullion for recoinage.
- M4 Metal identity, tested every year (4m Y4): for each nation and metal, start bullion + metal received − metal sold − metal struck into coins = bullion. In 4b metal received and metal sold are 0. 4m splits metal received into metal bought and metal melted and adds bullion on offer to the right-hand side (4m Y4); the test helper is rewritten there, not doubled.
- M5 **[Proposal]** A continent with no nation has no minting right. It holds no bullion, its path target does not step, and its coin supply stays at the start level.

### 5.2 The path

- K1 **[User]** k is one data value, `currency.k_permille` (30 **[Draft]**), the same for every continent. No policy, lobby, event or command changes it.
- K2 Each continent has a path target. It starts at the start coin supply and each new year becomes target + k × target (rounded down). The start coin supply is the continent's coin-supply counter after the start money is seeded (`seed_money`), the same number as the baseline coin supply; it is not the config value.
- K3 Room for the year = max(target − coin supply, 0). Coin supply here and in the statistics is the counter that only minting raises, not the live money total.
- K4 Coin supply after the mint ≤ target, tested every year.

### 5.3 Minting

- C1 **[User]** (4m Y1) The year's room is split among the continent's nations by the coin value of the bullion each holds. A nation never gets more than its bullion is worth.
- C2 There is one split. If all bullion is used, the supply ends the year under the path; the path does not wait, so a later year may catch up.
- C2a The split works this way. Split the room by weight among the nations that are not yet at their cap; cap each; split the room this frees again among the rest; stop when no room is left or every nation is at its cap. A nation with weight 0 gets nothing. Coins left over by integer division go one by one to the nation with the largest weight that is still under its cap, lowest number on a tie; if there is none they are not minted.
- C3 (4m Y1) Metal is used in whole units at the pars of M1. A nation with a share of S coins strikes solith units = S × (coin value of its solith) ÷ (coin value of its bullion) ÷ par of solith, rounded down; then argen units = the rest ÷ par of argen, rounded down, never more than it holds; then whole solith units as long as they fit in what is left and it holds them.
- C4 What a nation cannot mint exactly (less than one unit's par) is not minted and not passed to another nation. So a continent may end a year a few coins under the path while bullion remains; K4 is an upper limit, not an equality.
- C5 **[Proposal]** A nation's new coins go straight into its own national wallet. The international bank no longer receives or hands out new coins. Its yearly balance with the nations (DEC-096) stays, with one change: a refill is taken from the continent's nations in proportion to what each wallet can spend, not in index order.
- C7 Minting runs in a system of its own with access to the world, right after the currency system, which keeps only the rates. Raising the coin supply, writing the ledger row and the journal transfer happen in one function, so the identities hold at every step.
- C6 Metal that got no room stays in the nation's bullion reserve (DEC-144 item 4).

### 5.4 The coin ledger

- L1 Each continent keeps a table: issuer nation, fineness (permille), coins. It changes only at the mint in 4b.
- L2 Sum of a continent's rows = its coin supply, tested every turn.
- L3 **[Proposal]** The start coin supply is booked evenly to the continent's nations at the standard fineness; the remainder to the lowest-numbered nation. In a continent with no nation it is booked to issuer −1.
- L4 The standard fineness is `currency.standard_fineness_permille` (1000). Every 4b coin has it.
- L5 One function gives a coin's value in the unit of account from issuer and fineness. In 4b it returns 1 for every row. 4c changes only this function and the rules that write the ledger.

### 5.5 What is removed

- R1 **[User]** Minting leaves the yearly policy review: the minting policy kind, its step, its votes (state enterprises for, others against with inflation), the player's lobbying on it, the `MintingPolicyChanged` event and its news entry. Tolls and licenses stay.
- R2 The mint-rate multiplier in the currency state is removed.
- R3 The even hand-out of new coins through the international bank (`distribute_minted`) and its counter `distributed_supply` are removed. The continent-level gold and silver reserves leave the currency state; the model's `mint_year` is removed. The yearly digging of a share of the deposits goes with them.
- R4 A lobby command that names the minting policy is refused as an unknown policy. The other policy kinds keep their numbers; number 3 stays unused.
- R5 Every save section whose layout changes (currency, banks, policy) gets a new version number.

### 5.6 Unchanged

- The price index follows the published money total (DEC-062); the rate between continents follows the price indices (DEC-030).
- Exchange only at an international bank (DEC-031), its fee and its reserve rule.
- 4a's rules. The state's wallet excess, which sets policy loans, now rises with the nation's own mint instead of an even share.
- **[Proposal]** The per-nation targets that use an even share of the coin supply (the wallet target behind the excess, the state debt limit, the bill floor) keep using it. A nation that mints less than its neighbours therefore has less excess. The measurement report shows how far nations drift apart; a change of these targets is a decision for after that report. (4c T1 moves them to the path target.)

## 6. Statistics and views

- Per continent, each year: path target, coin supply, gap to the path, coins by issuer and fineness (M0 by issuer, DEC-144).
- Per nation, each year: bullion held and its target, metal struck, coins minted, per metal. (4m adds metal bought, sold and melted.)
- The currency read model carries the same figures for the UI.
- The existing `CurrencyMinted` event stays; it gains the continent's minted total for the year. The amount per nation is a new event, `NationMinted`.

## 7. What done looks like

- 30-year runs on seeds 1, 2, 3: K4, L2 and M4 hold at every check; coin conservation holds every turn.
- A report beside 4a's measurement: per continent and year, the path, the supply, bullion by nation, and the first year in which a continent ends under its path; inflation and the state wallets before and after 4b; and, added by the design review of 2026-12-13 **[User]**, the yearly growth of real output (goods produced, valued at the first year's prices) beside k, since the k% rule is meant to match money growth to real growth. Observations, not pass marks.
- 4b alone has no source of metal after the start bullion, so its supply leaves the path after about a year and a half; the report says so. k, the pars and the bullion target are tuned only with the user's approval, after Plan 4m's measurement report.
- A new GDD decision records 4b and amends DEC-042 (mint distribution), DEC-058 and DEC-060 (minting lobby).

## 8. Where the code stands

On `codex/plan3-impl`; every symbol still exists at cc94211 (2026-12-19; to re-check on the 4a result):
- `economy/currency.rs`: `CurrencyState` (per continent: gold and silver reserve, coin supply, baselines, price index, exchange rate, mint-rate multiplier), `GoldStandardCurrencyModel::initialize`, `update_rates`.
- `economy/currency_system.rs`: `CurrencyModel::mint_year` (mines and mints everything), `CurrencyMinted`, the yearly call.
- `agents/bank_system.rs`: `distribute_minted`, `distribute`, `balance_international`.
- `agents/banks.rs`: `distributed_supply`, `set_up_reserves`.
- `agents/policy.rs`, `agents/policy_system.rs`: `POLICY_MINTING`, `mint_step`, `decide_minting`, `minting_opposition`, `MintingPolicyChanged`.
- `commands/licenses.rs` (lobby command), `event_record.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts`: users of the minting policy.
- Config defaults in `fes-data/src/config/defaults.rs`: `mint_rate_per_year`, `initial_gold_reserve`, `initial_silver_reserve`, `initial_coin_supply`, `coins_per_gold_unit`, `coins_per_silver_unit`, `currency_endowment_spread_permille`.

## 9. Order of work

Each step is one commit that passes the gates.

1. Metal by nation, the path and the mint together: the start bullion, target and room, the split of room, coins into the nation's wallet, the international bank's refill (M1–M5, K1–K4, C1–C7, R3).
2. The coin ledger and the value function (L1–L5).
3. Remove the minting policy (R1, R2, R4, R5).
4. Statistics, views, the measurement report, fixtures, GDD.

## 10. Left to the builder

- Layout of the new state. The Planner expects one new section for metal by nation, the path target and the coin ledger.
- How the removed policy column is dropped from the policy state and the web types.
- Tests that pin the old flow (`tests/systems_banks.rs` on distribution, `tests/start_money.rs`, `tests/systems_finance_c.rs` on the minting step, the web event fixture) are rewritten or deleted with the rule they pinned.
