# Stage 3 of the time-growth repair: the five-year health run (G8)

Model: Opus. Order of 12-28 (user's date). Run on 2026-12-27 (UTC) at commit `58060cbf`, code as of `5df91d7b`. No code was changed.

**In short**

- **No check failed in 260 weeks of the large set, seed 1.** Nothing panicked. So there is no week and no figure to list.
- The coins of every continent equal its supply in every week.
- The save of each year reads back to the same world hash.
- **The five year-end hashes are those of the ten-year run** (`stage3-gates-2.md`): the checking build with three workers and the game build with one worker make the same world.
- With seed 2 of the same report, which shows no growth that seed 1 does not, **G8 is passed**.

## How it was run

- `data/fullscale`, seed 1, 260 weeks (turns 20 to 279), release build with `testing` and `scenario`, debug assertions and overflow checks on, `FES_WORKERS=3`: the build of the first health run (`health-5y.md` of `6783be1c`).
- After the timed runs, not beside them. During the first 13 minutes (weeks 1 to 34) the evaluation of the ten-year run and short replays shared the machine, so the seconds of those weeks are too high.
- The tool is `long_run_report.rs` from `6783be1c`, kept outside the branch (`tool.patch`). Changed for this run:
  - the workaround for the bond offers is out, because the engine has that repair now;
  - every failure is printed, not only the first of each check;
  - the save is written each quarter and read back each year (before: each year, and each ten years).
- The first health run used another tool, which also counted late debts by kind and reasons of dismissals. Those tables are not repeated here.
- One piece, no restart: 4,117 s, of these 224 s for the start.

## The checks

| Check | How often | Failed |
|---|---|---:|
| Coins of each continent equal its supply (`conserved`) | every week | 0 |
| Ledger rows of each continent add up to its supply (`ledger`) | every week | 0 |
| Hoarded coins of each ledger row are those the holders keep (`hoards`) | every week | 0 |
| Banks hold full reserve (`full_reserve`) | every week | 0 |
| Supply equals start, standard coins minted and extra pieces (`supply`) | every quarter | 0 |
| Metal bought, melted, sold and struck gives the stock, each nation and metal (`metal`) | every quarter | 0 |
| Physical balance of the metals (`physical`) | every year | 0 |
| Checks inside the engine: each shortcut against its full search, rows screened out have no room, the opening's checkpoint section by section, debug assertions, overflow | every week, where they apply | 0 |
| Save read back, same hash | every year | 0 |

A failure inside the engine would have stopped the run; it did not stop.

| End of year | Turn | World hash | Same as the ten-year run | Peak memory so far, MiB |
|---|---:|---|---|---:|
| 1 | 72 | 1433451817622945732 | yes | 2,763 |
| 2 | 124 | 12027270582277286584 | yes | 3,028 |
| 3 | 176 | 9630434508771905457 | yes | 3,132 |
| 4 | 228 | 17497887933246046172 | yes | 3,190 |
| 5 | 280 | 17601908640859441951 | yes | 3,289 |

## What the run went through

Events by year, those that lead through the repaired paths and the rare ones:

| Event | Y1 | Y2 | Y3 | Y4 | Y5 |
|---|---:|---:|---:|---:|---:|
| `MerchantBankrupt` | 1,439 | 1,618 | 1,738 | 1,792 | 1,754 |
| `FacilityBankrupt` | 256 | 533 | 524 | 514 | 410 |
| `AuctionClosed` | 480 | 1,005 | 1,007 | 897 | 937 |
| `LoanWrittenOff` | 623 | 602 | 613 | 632 | 701 |
| `NpcLoanDefaulted` | 821 | 1,220 | 1,222 | 1,210 | 1,152 |
| `BondDefaulted` | 48 | 152 | 168 | 149 | 176 |
| `SupplyContractBroken` | 19 | 81 | 106 | 133 | 68 |
| `MiningRightGranted` | 0 | 0 | 0 | 162 | 218 |
| `MiningRightLapsed` | 0 | 0 | 0 | 0 | 94 |
| `EmergencyStarted` | 2 | 2 | 0 | 2 | 1 |
| `Debased` | 0 | 0 | 2 | 4 | 4 |

- The opening that ran twice at turn 221 (company tax) lies in this run. Its way back from the checkpoint passed the comparison.
- 94 mining rights lapsed in year 5, against 420 in the first health run.
- No nation is held for its debts at the end.

## Seconds of the checking build

For information only; the checks cost far more than the game.

| Year | Total s | Ordinary week, mean | Quarter close, worst | Quarter opening, mean / worst |
|---|---:|---:|---:|---|
| 1 | 697 | 4.4 | 12.9 | 114 / 189 (week 20) |
| 2 | 647 | 7.1 | 15.7 | 69 / 132 (week 85) |
| 3 | 806 | 9.1 | 20.0 | 84 / 106 (week 137) |
| 4 | 900 | 9.5 | 18.6 | 103 / 141 (week 189) |
| 5 | 799 | 8.5 | 17.0 | 91 / 110 (week 241) |

The first health run took about 2 h 45 min for the same weeks, with ordinary weeks of 28.8 s in year 5.

## Not covered and not checked

- Whether a seat moved, a company closed without an heir, or a carriage held a late liability: this tool does not count them. None came up in the first health run.
- Years 6 to 10 with the checks on, seed 2 with the checks on, the 30-year run.
- Openings that ran twice at turns 325 and 403: they lie after the end of this run.

## Files

In `health-5y-2/`: `run.csv`, the output of the run (the kinds of line are described at the head of the tool), and `tool.patch`, the tool against `58060cbf`.
