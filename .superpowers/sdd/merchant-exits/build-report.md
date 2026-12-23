# Merchant exits: build report

Branch `claude/merchant-exits-build`, cut from `claude/plan4a-impl` at `2a1840d1` with `claude/merchant-exits-plan` (`cdd16e21`) merged (`97f71a0`). Paths are under `engine/fes-sim/src/agents/` unless they say otherwise.

## Open questions for the lead

Each with the call used meanwhile.

1. **A payment to a former partner is left out of a group's own statement.** The plan classes `PartnerDistribution` as internal, like `InternalFunding`. A capital debt is paid with this kind to a row that may by then belong to another group, and F15 repays a company with `InternalFunding` from outside. In both cases coins cross a group boundary and the statement of that group does not show them. *Used:* the plan's text. Sector and national figures are not affected, because only the group view skips internal kinds.

## Task 0: the base

**Result: no task is unbuildable as written.** The plan's tree (`d864b8a`) is an ancestor of the base, so every anchor was mapped through the diff `d864b8a..HEAD` by script. 234 distinct places: 222 are on the same line with the same text, 10 moved, and 2 are of the builds that were then in flight and are found (below).

| Anchor in the plan | Now | Changed inside |
|---|---|---|
| `credit_system.rs:152-187` | `:300-335` | no |
| `intermediation/arrears.rs:104-128` | same lines | a group's toll arrears are paid as `RoadToll`, not `Tax` |
| `intermediation/state.rs:241-300`, `:257-300`, `:851-880` | `:245-304`, `:261-304`, `:855-884` | no (account tags 23 and 24 added above) |
| `../pipeline.rs:282-346`, `:326` | `:282-348`, `:329` | `finish:fiscal_week` (`fiscal::close_week`) stands at `:328`, before `finish:stats` |
| `../stats/aggregate.rs:478` | `:510` | no |
| `../stats/save.rs:910-921` | `:952-964` | kinds 47 and 48 |
| `../world/mod.rs:307` | `:308` | no |
| `economy/fiscal.rs:340` `receipt_class` | `../economy/fiscal.rs:340` | no wildcard, as the plan says |
| `../stats/macro_accounts/lines.rs:77` `boundary_line` | same | no wildcard, as the plan says |

**Callers of the draw** (`InternalFunding`, `fund_group_cash`, `pay_from_unit`, `pay_from_unit_with`, `fund_carriage_row`, `pay_funded_outlay`): the list of Task 8 is complete. New since the plan are only `../economy/fiscal.rs:465`, `:474`, `:484` (wallet and debt fund of a nation); they are no movement between a company and a member.

**Tags and versions.** Transfer kinds 49 to 51 are free (48 `RoadToll` is the last). Debt kinds 11 and 12 and group kind 11 are free. `agents.contracts` is at 13 and goes to 14. The statistics section stays at its version: no saved table is indexed by kind (cash tables are maps by kind code, and a new code is additive).

**Where the joined statistics must see this package**

| Place | What it needs |
|---|---|
| `../stats/journal.rs` `TransferKind`, `../stats/save.rs:952` | Kinds 49, 50, 51 with their codes |
| `../stats/cash_tables.rs` `LINES` | One line for each kind; `every_transfer_kind_has_one_cash_line` checks it |
| `../stats/aggregate.rs:510` group statement | `ProfitShare` and `PartnerDistribution` are internal like `InternalFunding`; `EstateRecovery` is not |
| `../stats/macro_accounts/lines.rs:77` | All three `None` (no production, no income) |
| `../economy/fiscal.rs:340` | `EstateRecovery` to a wallet is `Return`, so it is no tax of the week; the other two are `Unexpected` |
| `../stats/aggregate/reconciliation.rs:66` | A payment across currencies needs both legs with the same kind and a link. Conversion goes through `ExchangeBudget::convert_and_pay`, which writes both |
| `../stats/disclosure.rs:523` `add_native_cash` | `EstateRecovery` falls in operating cash, as other receipts do |
| `../stats/save/validation.rs` accrual rule | A write-off is an accrual with an amount above 0 and valid accounts; no write-off of 0 may be booked |
| `../stats/production_accounts/carriage.rs:41` | Reads `RouteFee`, `Upkeep`, `EscortFee`, `StorageFee`, `Premium`, `FxFee` of carriage by link; funding posted for a carriage keeps its links |
| `../stats/inventory.rs` `group_inventory` | Goods in an estate's record count as stock of the estate's group |
| `income` by wage kinds (`../stats/office.rs:76`) | `SurplusLevy` keeps its kind, and moves to the end of the week but before `finish:stats` |
| An own toll debt | Paid as `RoadToll`, as at the gate |

**Base tests:** `cargo nextest run -p fes-sim --all-features -E 'test(merchant) | test(intermediation) | test(contracts)'`: 314 run, 314 passed.

## Tasks

### Task 1: config keys and transfer kinds

Built: 14 keys (`fes-data/src/config/merchant_exits.rs`), kinds 49 to 51 with their classes.

- Before: compile failure only (the kinds and the struct did not exist). After: `test(config)` in fes-data 3 passed; `test(kind) | test(cash_tables)` in fes-sim 14 passed.
- Departure: `config/parity.rs` is not touched. It mirrors the C# config, and keys newer than C# (credibility, fiscal, private banks) are not in it either.
- A key at its default is left out of the effective values, as `aid.*` and `news.*` do. Otherwise the new defaults would move the data hash, which the plan excludes.

## Balancing list

None yet.

## For the client, after M3

- Names for three transfer kinds: `ProfitShare`, `PartnerDistribution`, `EstateRecovery`.

## Fixtures to record at M3

- The golden runs.

## Not checked

- The full default suite, the long gate and the bench (not ordered).
