# Repairs from the blind review (2026-12-26)

Gemini read seven areas of the engine whole and was told only the least about the game (pull requests 61 to 67; quotes and lines are in the comments). 40 findings. The lead read the code for those marked **read**; the others are taken on the reviewer's quote and the builder checks them first. Lines are of `19be1a2c`, paths under `engine/fes-sim/src/`. The banks, contract store and tax (pull request 60) are ordered apart, to the Seasons session.

Rules for every item: one commit per item; the smallest change; Opus or cheaper; no golden records, no bench; approved rules and values stay. Items of part B change no result at all. Items of part A change results: first a test that fails, then the repair. If no test can be made to fail, change nothing and say why.

## A. Wrong results and crashes (order W1)

| # | Place | What | Lead |
|---|---|---|---|
| A1 | `agents/asset_markets.rs` 826 to 834, 848 | A land market of a town without a nation keeps `lender = -1`; `burst` casts it to `usize` and indexes with it: a crash. Show whether such a market can reach the bust | read, reach open |
| A2 | `agents/demand_forecast.rs` 318, 331 to 378, 146 to 149 | A closed facility (level 0) is still listed as a maker with 0 runs. Its plan falls to the least plan and, written last, replaces the plan of the living makers at the same cell | read |
| A3 | same, 146 to 149 | Makers with different recipes at one cell overwrite each other's plan, and a cell with no maker left keeps the old plan. If the right rule is not plain, report instead of choosing | read |
| A4 | `economy/markets/lots/queries.rs` 67 | `titled_to` = free units + reserved + pledged. The code says that a reservation and a pledge may overlap, so units are counted twice. Four callers use it as the old stock | read |
| A5 | `economy/markets/lots/reservations.rs` 255 | `available_to` takes a buyer's own foreign lot off the total although the total never held it: too few units, even below 0. `offered_by` has the same fault, so the `testing` comparison agrees | read |
| A6 | `agents/merchants/flow_job.rs` 488 to 502 | `flow` returns when the cell has no home-owned goods, before the branch for imports, which counts goods of every owner. Imports from a cell with only foreign-owned goods never start. Find out first whether that is meant | read, intent open |
| A7 | `agents/facilities/closing.rs` 185 to 220 | `can_close` is asked, then the year's tax is taken, then the cash must be 0 (`assert_eq`). If the heir cannot pay the new debt, the game stops | read, reach open |
| A8 | `economy/markets` `move_storage_debts` (255) and `StorageBook::read` | A storage debt moved to the market's own operator may make a save that does not load | half read |
| A9 | `economy/markets` storage balances | Rests under one coin stay for ever for ended agencies, and for a seller whose account is closed (`remove_market_fee_account` matches the payer only) | not read |
| A10 | `agents/demand_forecast.rs` `size` | Compares lengths only; stale if a town changes its nation | not read |

## B. Repeated work, no result may change (order W2)

| # | Place | What | Lead |
|---|---|---|---|
| B1 | `agents/contract_system/carriage_plan/outside_costs.rs` 174, 255 to 294 | Per supply contract and week: all merchants, all contracts per candidate row, and `company_returns` built anew though the week has it | read |
| B2 | `agents/intermediation/carriage.rs` 49, `carriage/dispatch.rs` 600 to 627 | The commitments of every row are summed to read one row | read |
| B3 | `agents/intermediation/carriage/utilisation.rs` 28, 47, 124 | All merchants per call; `entrant_utilisation` is kept nowhere | not read |
| B4 | `agents/contract_system.rs` 456 to 463 | After each signed contract the rows, the calendar and all pair plans are built anew. The code says why the plans go; keep that rule | read |
| B5 | `agents/contract_system/supply_week.rs` 163 to 186 | A search by position per contract; returns built anew per ended contract | not read |
| B6 | `agents/intermediation/hiring.rs` 480 to 543 | `rows_cash` walks all merchants though the pay pass has an index of rows by employer | read |
| B7 | `agents/intermediation/hiring.rs` 278 to 307 | All running carriages per employed row, every week | read |
| B8 | `agents/intermediation/custody/payment.rs` 483 | The whole claim list is copied for each paid claim | read |
| B9 | `agents/merchants/job_freight.rs` 66 to 110 | All running carriages per merchant row | read |
| B10 | `agents/facilities/remote_sale.rs` 112 to 131, `quotes.rs` 827 | Assignments times lots, and a walk over all markets per match | read |
| B11 | `agents/facilities` closing checks | The basis lots of all cargo up to three times per facility | not read |
| B12 | `economy/markets/lots` `Holds`, `drop_sold_out`; `WholesaleBids`; `retitled_sales` | Linear searches per lot; owners looked up who cannot have sold out; all cells walked with nothing moved | `Holds` read |
| B13 | `agents/merchants/exits/estate.rs` 662, 795 | Ended estates stay in the map and every sale searches them; `liquidation.rs` 86 walks all cells per bankrupt row | removal read |
| B14 | `agents/merchants/aggregate/carriage.rs` 353, 428; `job_freight/intake.rs` 337 | The cargo table is searched per loading and per storing | not read |
| B15 | `agents/bank_system.rs` 186 to 196; `agents/credit/liens.rs` 79; `agents/credit_system.rs` 127 | All titles built anew after each closed auction; bills and holders searched one by one | first read |

Take the items in the order of the calls they save; leave out any that costs more code than it wins and say so. Counts of rows visited before and after are enough.

Growth, small: `intermediation.regime_boundaries` keeps every change of a group's tax kind (goes with the write-offs of the Seasons order).

## C. Third round (pull requests 68 to 74), checked by the lead

35 findings: 12 taken (11 rows), 2 already repaired, 21 turned down. The reviewer read only a part of these files whole; the rest is with it again.

| # | Kind | Place | What | Lead | Order |
|---|---|---|---|---|---|
| C1 | growth | `agents/receipts.rs` 126 to 217, `receipts/window.rs` | Every trade receipt and request of the player stays for ever, in memory and in the save, and `open()` walks them all. Find out how long a view or a repeated request can ask for a closed one; drop it after that | read | W1 |
| C2 | growth | `agents/intermediation/relocation/saved.rs` 81 to 170 | Wallets and the location history of moved companies are never removed. The history serves archived quarters; only the last one is kept now | read | W1 |
| C3 | repeated | `partnership/marks.rs` 68, `week.rs` 20 to 40 | `plan_top_ups` runs twice a week. Share it only if the marks change nothing that it reads | read | W2 |
| C4 | repeated | `partnership/week.rs` 51, `assets.rs` 434 to 477 | `AssetReader` walks debts, claims and contracts per row | not read | W2 |
| C5 | repeated | `relocation.rs` 152 to 190, `relocation/schedule.rs` 253 | All merchants walked per moving group, every week | not read | W1 |
| C6 | repeated | `agency/offer.rs` 204 to 440 | All merchants per negotiation; markets times outside carriers; `screen_agency_leg` asked twice | not read | W2 |
| C7 | repeated | `tax_books/postings.rs` 270, 451 | The freight and commissions of the whole quarter walked each week for the rows of one week | read | W2 |
| C8 | repeated | `production/upkeep.rs` 237 to 282 | All share rows per facility that pays a dividend | not read | W2 |
| C9 | repeated | `production/job.rs` 549 | Output tried unit by unit; the function rises, so halving works | not read | W2 |
| C10 | repeated | `cargo.rs` 974 (`collect_holders`), 828 (`drop_taken`) | Holders looked up in a list per cargo row; the whole index rebuilt per removed row. Order must stay | first read | W2 |
| C11 | repeated | `requests/mod.rs` 204 | `find_id` walks all requests though the index by poster exists | not read | W2 |
| C12 | repeated | `agents/intermediation/expected_profit.rs` 276 (`marginal_bid`) | The profit of every alternative is worked out again at each step of the halving; it does not depend on the bid. `economy/markets.rs` asks this per bid | read | W2 |
| C13 | repeated | `agents/share_capital/companies.rs` 541 to 646, 800 | A company whose shares should be merged but cannot be is tried again every week, and each try walks all share rows twice. Count such companies first; leave it if they are few | read | W3 |
| D1 | repeated | `economy/national_credibility.rs` 68 to 77, 250 to 273 (`group_debt`, `count_entrusted`) | Every week each group reads all NPC loans again, and the player's loans are read twice per nation. One pass over the loans by group and nation, as `GroupDeposits` does for the deposits | read | W3 |
| D2 | wrong result | `stats/disclosure.rs` 231, 334, 564 (`add_storage_claims`, `statement_from_balance`) | Storage fees owed are added to the debtor's `claims_due` in the balance; the statement then sets `claims_due` to the prior statement's value plus the unpaid insurance claims, so the storage debt is gone from the debtor's statement while the creditor keeps the receivable. Found by the lead while checking 83 F1. Failing test first; the statistics office design decides whether it is meant | read | W3 |
| D3 | to check | `pipeline.rs` 294 to 345 (`finish_turn`), `stats/bond_evidence.rs` (`close`) | `finish:bond_evidence` closes before nine later `finish:` steps. If one of them records a bond, deposit or loan flow, the flow misses its quarter. Read the steps; change nothing if none does | not read | W3 |
| D4 | repeated | `agents/loans.rs` 76 (`NpcLoanTable::find`), `agents/balance_sheet.rs` 54 (`merchant_loan`) | The loan of a merchant is searched from the end of the whole table at each call. Count the calls a week first; leave it if they are few | not read | W3 |
| D5 | rule, user 12-26 | `agents/merchants/job_trip.rs` 467 to 469, `commands/travel.rs` 638 to 660 (`settle_trip_claim`), `agents/intermediation/arrears.rs` (`collect_arrears`), `stats/disclosure.rs` 564 | **[User 2026-12-26: paid later]** The part of an insurance claim that the insurer cannot pay becomes a debt of the insurer to the insured, in the existing debt table. The weekly collection of arrears pays it in cash, oldest first, as far as the insurer's cash goes; while it is open it carries the agreed interest of its contract (user 12-26: one rule for every kind of debt, a contract without interest is rate 0; an insurance claim names no rate, so it carries the statutory rate of its kind (the government's base rate times the kind's share, user 12-26), which order W8 builds for the whole debt table; W5 builds no interest code; `Docs/superpowers/specs/2026-12-26-overdue-interest-design.md`). It ends when it is paid, or with the insurer, written off like its other debts. `claims_due` is then the sum of the open claim debts and falls as they are paid | read | W5, after W3 |

Already repaired: tax periods of settled quarters (pull request 76), old journal quarters (pull request 75).

Turned down: 68 F5 (both callers of `call_members` pass the company's own coin), 68 F6 (coins times a raw rate is the scale of `TaxAmount`), 68 F4 and F8, 69 F4 to F6, 70 F1 and F4 (sums the game cannot reach), 71 F3, F4, F7 and F8, 72 F1 (old maps without ground only), 72 F2 to F5 (yearly, short or bounded lists), 74 F1 to F3 (undo only, or no fault today).

Fourth round (pull requests 77 to 80: the parts not read before, statistics series, scenarios, the player's commands): 25 findings, 2 taken (C12, C13), 23 turned down. The heavy ones do not hold: a bank has one fund (77 F1), a seller has one short row per company (77 F2), share prices have a floor (77 F4), goods records take the household account of the city core themselves (78 F1), a dialog carries coins only together with a continent (78 F2), sale costs are validated in `stats/save/validation.rs` (79 F2). The rest are small or rare.

Fifth round (pull requests 81 to 86: the files never given before, money side of the economy, journal and statistics office, the remaining actors): 31 findings. Taken: 82 F1 and F2 (D1), 85 F3 (D4, count first), 83 F2 with 84 F4 (D3, to check); D2 is the lead's own. Checked in the code and turned down: 84 F1 (decided: the statistics office design lets only groups with shares or bonds outstanding publish, and detection stays certain on bankruptcy or seizure), 85 F1 (the index is not saved and keeps one empty list per holder), 85 F2 (the count of defaults is the credit record of a group), 86 F1 (deposits reserved by open purchases are settled in the opening of the turn, before the roads), 83 F6, 85 F4, 86 F2 and 86 F3 (states the game cannot reach, or a validated save). Not checked in the code and left: 81 F1 (bullion offered against the cap), 86 F4 (share income tax of a year that cannot be paid). The other 15 are small, bounded or yearly and were judged from the reports only. All 17 are with Antigravity for a check in the code (12-26). Its result is section E.

Nothing is open for the user. Decided 12-26: 83 F1, unpaid insurance claims are paid later (row D5, order W5); and the mining rights that lapsed for good at turn 260 (`.superpowers/sdd/m3-after/long-runs.md` on `claude/relaxed-rubin-2zlkts`): plan 4m is amended, the mine saves the fee and renews in its last year (order W4).

## E. Light findings of the fifth round, checked in the code by Antigravity (Gemini Neon, 12-26)

Of the 17, 14 hold and 3 do not (81 F2, 82 F4, 83 F7). Nine of the 14 need no repair: 83 F3, 83 F4, 83 F5, 84 F3, 84 F5, 85 F6 and 86 F5 by Antigravity's own reading (bounded, per query of the player, or no effect); 83 F8 by the lead (the extra quarter lives inside one turn and is pruned before the turn ends, `stats/freight.rs` 53 to 62); 85 F5 by the lead (one small list every four weeks). Five small repairs, order W6:

| # | Kind | Place | What | Read | Order |
|---|---|---|---|---|---|
| E1 | wrong result | `economy/emergency.rs` (`offer_metal`) | The returns of `offer_bullion_lots` are ignored and `lacking` is worked out from the caps, so bullion that found no cell or no room is not made up with pieces. Use what was really offered. Not reached with the default data (every nation has a cell with room) | read by the lead | W6 |
| E2 | save reading | `economy/modifiers.rs` (`MarketModifierTable::read`) | A negative count reads as an empty table. Refuse it, and a count larger than the bytes left | Antigravity | W6 |
| E3 | save reading | `agents/player.rs` (`PlayerState::read_journey`) | The same for the tiles of a journey | Antigravity | W6 |
| E4 | save reading | `stats/production_accounts/carriage.rs` (`record_carriage_week`), `validate_records` | The weekly reading stops at the first accrual of another week, and a save is not checked for the order of the weeks. Check at load that the accrual weeks do not fall and are not after the clock | Antigravity | W6 |
| E5 | save reading | `agents/share_income.rs` 83 (`ShareIncome::closed`) | A missing row is inserted on a partial close. Look the row up without inserting; share 0 when it is absent | Antigravity | W6 |

E2 to E5 need a damaged or hand-made save. The builder writes the failing test first; a finding whose test cannot be made to fail is dropped and named in the report. Antigravity's answer is kept at `D:/FES-work/briefs/light-findings-check.out.md` on the lead's machine.

## Turned down by the lead

- 63 F6, price at the source not converted: contracts are signed inside one nation, and a nation has one continent and one coin.
- 65 F5, a helper that can return -1: its only caller asks first.
- 66 F1, insurer cache kept over a load: a load builds a new simulation with empty caches.
- 66 F5, overflow of the cover: the product stays far under the limit at any sum the game can reach.
- 67 F5, zero rows of custody: at most one per group.

## Checks

Part A: the failing test, then green; five years on the small set, both starts, with a list of what changed and from which week. Part B: the same run with events and every saved section equal. Both: fmt, clippy with -D warnings, the touched modules, then the full default suite once. Independent review before the join.

**Status, 12-26 late evening.** W1 and W3 are joined (`7b0ae8d0`, reviewed by Antigravity, no fault). W5 is held back: the review blocked it (a rest that cannot be converted is never paid; the fee bearer differs from the payment at once), repairs ordered. W6: E1 is dropped, because `offer_metal` follows the user's rule of 12-13 and the finding was wrong; E2 to E5 are built and in review together with W4 (mining rights). Order F (a cell whose last maker closed keeps its old plan) is with the Hex trails session. W2 has not arrived.
