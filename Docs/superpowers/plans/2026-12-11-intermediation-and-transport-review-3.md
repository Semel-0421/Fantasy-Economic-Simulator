# Plan 3 — third Planner review: the delivery steps against the baseline source

Reviewed: both plan files at 021790f (parent 4d81057). The rules of sections 1 to 4 and the five worked cases are confirmed. Section 5 was then checked against the source at ba1ca20. No tests were run. Paths are under `engine/fes-sim/src/`.

Verdict: **revise section 5 and the rules below before any step starts.** Three things the steps assume do not exist at baseline. Do not change code in this task.

The proposed relocation settings (fixed cost 10, 2 turns, caps 50/100/200) are **not approved**. A cart costs 163 coins and a merchant row holds about 1,000, so a one-row company would need 20 weeks. Keep the four values as config, and measure company cash and stock after the prehistory at the start of the relocation step before proposing values again.

## 1. User decisions (2026-12-11, third round)

1. **What a company is.** A trading company or carrier is one row of a new group kind, with several merchant-group rows as members. The taxpayer, the headquarters and the principal good belong to the group. A merchant row is an operating unit with its vehicle and working cash. Replace "tax regime per merchant row" with the regime of the owning group; a row follows its group.
   - Baseline: every merchant row already belongs to a company or to its node's private enterprise (`agents/groups.rs:128`, `:235`), and yearly tax is paid per row (`agents/income_tax.rs:207`). No group holds merchants only.
2. **Direct hire.** A row hired by a company carries cargo the company owns. The company pays its wage, vehicle upkeep and running costs, and keeps title and the sales result. At baseline membership is a label only: a row trades with its own cash for its own profit and receives no wage. Define hiring and dismissal as executed steps.
3. **Where shipper demand comes from: both.**
   - Each quarter a company that owns facilities compares selling its output locally with sending it to a dearer market, by the shared function. Sending uses direct hire or a carriage contract; selling there uses ordinary consignment or sales agency. Selling to a trading company enters the same comparison.
   - Supply-contract deliveries become carriage. Today the seller's units appear at the buyer's market each week with no transport (`agents/contract_system.rs:1`). Supply contracts are **on** in both data sets (`contract.per_nation,8` at `data/free/config.csv:103` and `data/fullscale/config.csv:103`), so this replaces a running path.
4. **Moving a row between groups.** The opening assignment is free: it is initial setup with no trade. After that, in a conversion, a hiring or a dismissal, the receiving group pays the former group the row's net asset value: cash, vehicle and stock less debt. State the valuation basis and turn.
   - Baseline: the group recapitalises a bankrupt row from its own cash (`agents/merchants/bankrupt.rs:50`), and member cash counts in the group's political worth (`agents/policy_system.rs:259`).
5. **The player is outside Plan 3.** Only NPC parties enter the new contracts, company tax and relocation. A player company keeps the existing rules and the yearly tax. Player commands and screens are a later plan. State this in section 1.
6. **Both detail modes are built**, as the plan says. Both data sets run `lod.mode,1`, so every node is detailed and the aggregate path never runs in the shipped game (`agents/lod_system.rs:34`). Aggregate behaviour can only be checked by tests that set `lod.mode`; say so in each affected step.

## 2. Rules to add

- **Which rows are independent.** State how the opening tells a directly hired row from an independent merchant, and that new groups are created for the two kinds.
- **Capital of a new group.** A group recapitalises a bankrupt row only when its cash covers the need (`agents/merchants/bankrupt.rs:53`). State where a new trading-company or carrier group's cash comes from at opening, without minting.
- **Bankruptcy gate.** Bankruptcy is deferred today while loans, bills or supply contracts remain (`agents/merchants/bankrupt.rs:116`). State whether open carriage and agency contracts also defer it, or are closed at once by return of goods and claims as section 2 of the plan says. The two must not both apply.
- **Spoilage in transit.** Spoilage happens only in market lots (`economy/pricing/reprice.rs:333`). State that Plan 3 adds no spoilage in transit, so the carrier's liability for spoilage applies only to goods it holds in a market lot.
- **Storage payer.** Storage is charged to the lot's owner (`economy/markets/storage.rs:54`). The agent pays under agency, so the charge needs a named payer.
- **Statistics.** The journal has no kind for freight, damages or penalties (`stats/journal.rs:13`). Classify freight as a purchase of services; damages and penalties as transfers. State the effect on value added of the transport industry.
- **Depreciation at entry and replacement.** A vehicle a row already holds when its group comes under company tax has book value 0, at opening too. When a vehicle is replaced, state whether the remaining book value is deducted that turn.
- **Forecast inputs at turn 0.** The opening assignment runs before any sale. State what the shared function reads then (anchor prices and base demand).
- Confirmed and needing no rule: the yearly merchant generation changes only trait and memory (`agents/merchant_generation.rs:67`); new group kinds fall into the corporate sector (`stats/account.rs:42`); the web code does not reference group kinds.

## 3. Section 5: files and structure

- Cargo rows have a holder and no owner (`agents/cargo.rs:10`). Cargo held for a shipper must count against vehicle capacity and raid loss: add `agents/cargo.rs`.
- A new account variant also changes the lot owner key (`economy/markets/lots.rs:63`) and the journal save (`stats/journal.rs`, `stats/save.rs`).
- A merchant's cash stays in its home currency (`stats/account.rs:54`). Cash at source, in transit and at destination during a move needs balances of its own.
- Files are limited to 1,000 lines (`engine/scripts/check_file_length.sh`). Make `intermediation` a directory module.
- The weekly accrued result with cost of sales per company does not exist. Statements are per group, per quarter, by cash posting kind (`stats/disclosure.rs:74`); cost basis is on the lot (`economy/markets/lots.rs:33`). Add this work and its files to the tax step.
- Ownership is assigned in `agents/module.rs:60`; the prehistory loop is at `builder.rs:178`. Add `agents/module.rs` to the opening step.
- Add `economy/markets/storage.rs`, `agents/contract_system.rs`, `agents/merchants/bankrupt.rs:116` and the files of the hiring path where they apply.

## 4. Section 5: split the steps

One commit per task. Split so that each step has one behaviour, its own failing test first and its own identity. Proposed order:

1. Group kinds, accounts and saved contract state.
2. Carriage contract, detailed mode.
3. Carriage contract, aggregate mode (tests set `lod.mode`).
4. Sales agency.
5. Bankruptcy with goods held for others.
6. Weekly accrued result per company, then the tax ledger.
7. Shared expected-profit function and the wholesale bid.
8. Freight quote and choice of carrier.
9. Direct hire: wage, company-owned cargo, hiring and dismissal with payment of net asset value.
10. Remote sale decision of facility-owning companies.
11. Supply-contract deliveries as carriage.
12. Quarterly entry and exit.
13. Opening assignment before the prehistory.
14. Relocation, cancellation and recovery, starting with the measurement for its settings.

Merge or reorder where the code requires it, and say why.

## 5. Done when

- Sections 1 to 4 of this request are in both plan files, and the Korean and English obligations match line for line.
- Each step lists files, the failing test and its identity. Add these identities: for a row moved after opening, payment by the receiving group = receipt of the former group = the row's net asset value; for direct hire, wages paid by the company = wages received by the row, and title of the cargo stays with the company from loading to sale.
- A simulation-level criterion exists: in a one-year run of the free data set, the number of carriage contracts, carriers' freight revenue and company tax received by treasuries are each above zero, and coins by currency are conserved.
- The plan states which existing results will change because supply contracts stop delivering instantly, and that golden hashes are not a criterion.
