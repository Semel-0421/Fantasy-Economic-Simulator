Base commit: 49ee4eed (branch `claude/plan4c-c1`, cut from `claude/plan4a-impl`: lanes A and B, aid Task 2 and the unified stock market joined). The brief names this commit and branch; no `claude/plan4c-impl` branch is created.

# Plan 4c baseline (Task 0)

## Step 2: names checked at 49ee4eed

All present:

- `agents/credit_system.rs`: `state_room` (reads `coin_supply`; factored in Task 0 into `state_debt_limit` + `state_debt`, no change of behaviour), `service_bond` (`rate.mul_int(face) / 52` per row), `state_behind` (private scratch, rebuilt every week by `service_bonds`).
- `agents/money_ledger.rs`: `state_excess` (target = `state_reserve_target` × `bank_initial_reserve_share` × supply / nations, from `coin_supply`).
- The bill floor of 4m (`metal_purchases::need`, `mint_wallet_floor_permille` of `wallet − excess`) reads the target through `state_excess`, so T1 reaches it through that one function.
- `economy/currency.rs` `GoldStandardCurrencyModel::update_rates(state)`; trait `CurrencyModel::update_rates` in `currency_system.rs`.
- `agents/finance_system.rs` `MoneyTotals::recompute`; `bond_keep_weeks` (`bond_desk.rs`, `asset_markets.rs`).
- `stats/news.rs`: `Article`, `ArticleKind`.
- 4b: `Coinage`, `CoinageSystem`, `coin_value(issuer, fineness) -> Fx` (one caller: `tests/coinage_ledger.rs` `every_coin_is_worth_one_unit`).
- 4m: `offer_bullion_lots`, `withdraw_bullion_lots` (`metal_purchases.rs`), `consign_sovereign`, `quote_open_where` (`markets/lots/sovereign.rs`), `Coinage::sale_proceeds`, `treasure::offer`, `treasure::take_back`, `purchases_suspended` (returns false), `settle_sovereign_sales`, `nation_sale_paid` (`sovereign_sales.rs`), `pin_production` and `stage_output` (`tests/common/metals.rs`), the mirror rule of `Coinage::offered`.
- Task 1A: `BankState::validate_custody` (refuses custody != `player_deposit`), `BankState` section versions 4/5/6 (6 = custody column, written when any custody coin is held); `depositors` (`pub(crate)`) and `group_buys` (private) in `bond_desk.rs`; `npc_deposits` (private, early return without 52-week deposits), `lose`, `advertised_rate`, `best_bank`, `TermDeposits::held` in `private_banks/term.rs`; `LoanTable` (`banks.rs`), `NpcLoanTable` (`loans.rs`), `LenderId::national`; `service_npc_into`, `reduce_loan`, `NpcRepaid`; deposit and custody evidence in `stats/bond_evidence.rs` (`player_deposit` added to DEPOSITS and CUSTODY); `assert_full_reserve` in `tests/common/banks.rs` (custody == `player_deposit`).
- The player's custody after the stock market package: `MAIN_NATIONAL` (-2) in `private_banks/deposits.rs`. With a company the player's income goes by `pay_into_deposit` into `NationalCustody(nation)` and `player_deposit` together; `free_in` / `spendable_in` read `player_deposit_in` less the reservation, and the short margin of a national custody account is 0. So the player can never spend a group's claim, and "custody = player_deposit + group claims" holds as long as every group move books its claim with the coins.

## Step 3: the example

`examples/coinage_report.rs` now prints per nation, after the existing wallet and excess: the debt ratio (state bonds ÷ limit, permille, 0 with no limit) and the deficit years in a row (counted in the example from the excess at each year's last week), then `0/0/0/0/0` for coin credibility, fiscal credit, fineness, extra pieces and hoards, and two continent columns (standard coin, quality) printing 0. Task 6 fills them.

Not run, by the brief: no 30-year report here. The baseline numbers are those of the M2 report run on the merged tree. The count of deficit years and of nation-years meeting D1 before any 4c rule is therefore not given here.

## Baseline failures

The last full result on a joined base: M2, signed 2026-12-22 on `480d61a4` of `claude/plan4a-impl`, default suite 1,773 tests, none failed. `Docs/superpowers/testing.md` keeps its known list (`scenario_contract_text` 3 tests; two crate unit tests) for the parity and replay set outside the default suite. The suite is not run again here (execution file section 1; the lead runs it in the cloud).
