# Blind review repairs, part C (W3)

On top of `62ccdaa3`. Order of the lead, 2026-12-26. Model: Opus, no subagents.

| Item | Outcome | Commit |
|---|---|---|
| D1 loans read per group | repaired | `308a0c29` |
| `regime_boundaries` | repaired | `7dd3187a` |
| D2 storage fees owed | repaired; one choice for the lead below | `79e6b93a` |
| D3 steps after `finish:bond_evidence` | no fault, nothing changed | none |
| B15, C13, D4 | too few, left out | none |

## Counts, small set, year 1 and year 5 of the living start

| Item | Year 1 | Year 5 | Decision |
|---|---|---|---|
| D1, NPC loan rows read | 82,845 → 789 | 293,475 → 2,795 | one pass, about the same amount of code |
| D1, readings of the player's loans | 312 → 156 | 208 → 104 | read once per nation |
| B15, title lists built | 23 | 53 | one a week is needed for the waiting auctions; one to three a year are extra after year 1 |
| B15, bill payments / bill rows | 2 / 2 | 7 / 11 | left out |
| B15, `StateSchedule::with` calls / holder rows compared | 149 / 0 | 68 / 0 | left out |
| C13, consolidations tried / refused | 149 / 0 | 552 / 535 | about 10 refused a week, 7,800 share rows a week in all; left out |
| D4, `merchant_loan` calls / rows | 6,603 / 66,245 | 3,400 / 181,422 | 127 calls a week over 10 rows, later 65 over 53; left out |

C13 grows (0, 0, 26, 320, 535 refused a year). If it matters later, the second plan can reuse the first when no fund has to sell; that halves the rows. `find_npc_loan`, not in the order, makes 2,300 calls a week over the same table, far more than `merchant_loan`.

## D2

The design does not mean storage debts to be left out. Section 13 item 1 names "bonds, loans, insurance claims due" as liabilities and does not mention storage; storage rates belong to the later project of section 12. The code books the receivable of the creditor, so one side was missing. The new test failed first.

The fees now stand in `loans`, not in `claims_due`. `claims_due` is carried from statement to statement, so fees in it would add up each quarter, and the reserve fraud could hide them. **For the lead:** a line of its own would be clearer to read, but needs a new saved field, a statistics version and the web client. Unpaid insurance claims add up as before. The shipped storage rate is 0, so no filing of the shipped game changes.

## D3

Read: `accrue_storage`, `agency_finish_week`, `retained_companies`, `company_tax`, `operating_arrears`, `surplus_levy`, `merchant_week`, `fiscal_week`, `stats`, `dispatch`, `news`, `utilisation_quarter`, `clear_agreements`, `fiscal_year_end`. None reaches a recorder of `bond_evidence`: loans, deposits, claims and bonds change only in the bank, credit, exit and command code. A counter on all four recorders after the close stayed at 0 in both five-year runs.

## `regime_boundaries`

The quarter close keeps, for each group, the last change at or before the first week of the closing quarter, and all later ones. Every reader asks for this week, last week or a later one. Rows at the end of year 5: 41 → 34 (living), 41 → 33 (plain). One row stays for each group that ever changed, because it answers for the group today. The new test failed first.

## Checks

- fmt and clippy with `-D warnings`: clean. Touched modules: 98 passed.
- Five years, both starts, against `62ccdaa3`: events and filings equal every week. All state sections equal at every quarter end but `agents.contracts`, which is equal once `regime_boundaries` is taken out. So the world hash differs from week 65 (plain) and week 169 (living), only because of `7dd3187a`. D2 changes nothing in these runs.
- Full default suite once: 3,294 passed, 0 failed, 95 skipped (ignored by default).
