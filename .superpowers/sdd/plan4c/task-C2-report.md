# Plan 4c package C2: report

Plan: `Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md`, Tasks 2A and 3, amended by package C1b (`2026-12-22-state-bond-tax-anticipation.md`). Branch `claude/plan4c-c2`, cut from `claude/plan4a-impl` at `742ff2fc`.

## C1's four low points

Source: `fable5-review.md`, "Low" 1 to 4; decision log, "Plan 4c C1".

| # | Point | Where now | Built in |
|---|---|---|---|
| L1 | `finish_turn` dispatches with a bare `ctx.dispatch_events()`, not `dispatch_phase` | `src/pipeline.rs:331` | Task 2A |
| L2 | `a_turn_that_adds_a_group_beside_a_claim_replays` replays with no ported system, so `run_system` is never run | `tests/credibility_custody.rs:849`, `src/replay.rs:365` | Task 2A |
| L3 | the `is_err()` of `a_claim_past_the_group_table_is_kept_and_refused` does not say why the load is refused | `tests/credibility_custody.rs:832` | Task 2A |
| L4 | test helpers call `System::execute` and `dispatch_events` directly and so bypass `run_step` | `tests/common/credibility.rs` `served_interest`, `tests/systems_banks.rs` `run` | Task 2A |

## Anchors of Tasks 2A and 3 on the present tree

The two tasks name files and functions, almost no line numbers. Paths are under `engine/fes-sim/src/`.

| The plan names | Now |
|---|---|
| `economy/emergency.rs`, `economy/debasement.rs` | do not exist |
| yearly order of D0 | `economy/coinage_system.rs:69` `execute`; the place of the draw is the comment at `:81` |
| `purchases_suspended` (stub, false) | `economy/metal_purchases.rs:63`, read in `open_metal_week` `:207` |
| `offer_bullion_lots`, `withdraw_bullion_lots` | `economy/metal_purchases.rs:289`, `:312` |
| `treasure::offer`, `take_back` | `economy/treasure.rs:187` (returns 0 for `Holder::Crown`), `:250` |
| `sell_state_bonds` | `agents/credit_system.rs:600`; the room is `desk_room` `:180` and `state_room` `:159`; the switch `state_bonds_on` `:72` |
| `raise` | `agents/bond_desk.rs:469` |
| `transfer_to_nation_town_wages` | `agents/money_ledger/households.rs:42` (was in `money_ledger.rs`) |
| `agents/state_spending.rs` order | `ORDER` `:12`, `LATE + 5`: already after the coinage system, no change needed |
| credit system `LATE + 28` | `agents/credit_system.rs:32`; it no longer serves state bonds (see 1 below) |
| mint's bids | `economy/metal_purchases.rs:341`, `DEFAULT + 2` |
| `plan_mint`, `strike`, `book`, `circulating` | `economy/coinage.rs:293`, `:326`, `:205`, `:231` |
| `metal_for` | `economy/coinage_split.rs:55` |
| `step_coin_base` | `economy/credibility_math.rs:21`, falling branch without a production caller until Task 3 |
| year-end snapshot | `economy/fiscal_year.rs`, called at `pipeline.rs:340` |
| `nothing_is_offered_in_this_plan` | never written; its assertion is in `tests/money_long.rs` |
| config keys | none of the eleven exists; `fes-data/src/config/credibility.rs` reads the group |

## Where C1b changes what the tasks say

1. **Order of the week (A5, SC5).** State bonds are served in the Commands phase before everything else, not in the credit system. `behind_now` is this week's flag. The bill's bond part reads this week's flag, so `arrears_block_the_bond_part_from_the_next_week` becomes "from the same week", and `blocked_sale_sends_the_bill_to_the_wallet` cannot hold for arrears (point 2); it is tested with a credit crunch.
2. **The hold (A6, SC4).** A nation behind spends nothing. X4 says its bill goes "straight to the wallet below its target". The amendment wins: a held nation's bill is dropped whole, and the purse gives nothing to it.
3. **Room (A3, A8).** "Room under the debt limit" is `desk_room`: service due against the pledged part of expected tax, 0 in the first 13 weeks and 0 while behind. C2 carries A8's test, that a bill sells no bond beyond the room.
4. **Debt ratio (A7).** Year-end ratio = service due over the pledge. "Debt at 600‰ of the limit" in fixtures is made through expected tax.
5. **"A debt limit of 0" (SC6)** in D1 is the switch `credit.state_debt_permille` at 0.
6. **The purse (8a).** `close_week` fills a wallet under its target from the crown purse before the snapshot. A deficit year needs an empty purse too, so fixtures drain it.
7. **The seller's account is paid (8b).** The crown's pieces are sold for `CrownPurse`, the state's metal and pieces for the wallet. C2 adds the `CrownPurse` lot. `crown_pieces_sold_reach_the_wallet_once` becomes "reach the purse once"; the coins are crown income and not tax.
8. **SC11.** In an emergency the purse gives the bill what the wallet's excess does not cover, as a `CrownGrant`, before bonds are sold.
9. **The mint's gain (8a, SC10)** goes to the purse. The extra pieces of a remint stay wallet money (C1b plan, Task 7a, rule 1).
10. **The pledge (A4).** Tax pledged to the debt fund is no source of a bill.
11. **After the offer** only the week's ordinary spending can take the coins it counted on; debt service comes first in the next week, before the bill.

## Open questions for the lead

None stops the build; each is built as said here.

- **Q1.** Point 2: a held nation's bill is dropped and not paid from the wallet below its target. It still makes its weekly offer.
- **Q2.** The offer is measured on the wallet's excess alone, as X3a says. A purse that could cover the bill (SC11) does not reduce it, so metal is sold although the purse has coins.
- **Q3.** At a debased mint the gain (coins less the metal's cost) includes what the lower fineness adds. By 8a all of it goes to the purse, while the extra pieces of a remint go to the wallet.
- **Q4.** When pieces are needed, the state's own stock is offered before the crown's. The documents do not give the order; the state's stock is empty today.
