# G/K2 Task 3: measurement (plan 2026-12-20)

**Command.** Run in `engine/`, once per tree, each in its own worktree with the study patch `05395a0` applied:

```
FES_STUDY_YEARS=5 FES_STUDY_SEEDS=1,2,3,4,5 cargo test --release -p fes-sim --all-features --test integration request_flow:: -- --ignored --nocapture
```

Free data, release build. Figures are **means of 5 seeds**. Per-seed rows are in `task3-rows.tsv`.

| Tree | Commit |
|---|---|
| base | `72388d8` (lane B join merged into `claude/request-board`) |
| G | `d049cba` (Task 1) |
| G+K2 | `4d57de6` (Task 2) |

## Results

| Tree | Town offered | Town delivered | Town % | Facility offered | Facility delivered | Facility % | NoSource | Gap pass % | Bankrupt y1 / worst % | Start facilities | House purses y5 | Town escrow y5 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| base | 11,787 | 1,507 | 12.5 | 69,139 | 21,661 | 31.4 | 26,929 | 71.0 | 0 / 0 | 339.8 | 13,025 | 6,700 |
| G | 29,746 | 5,490 | 18.6 | 69,791 | 19,348 | 27.7 | 28,789 | 71.7 | 0 / 0 | 339.8 | 2,076 | 10,097 |
| G+K2 | 29,704 | 5,684 | 19.7 | 71,347 | 21,659 | 30.3 | 30,324 | 71.4 | 0 / 0 | 355.8 | 872 | 10,496 |

**Per-seed facility units delivered**

| Tree | Seed 1 | Seed 2 | Seed 3 | Seed 4 | Seed 5 |
|---|---:|---:|---:|---:|---:|
| base | 19,257 | 28,226 | 18,668 | 20,499 | 21,654 |
| G | 18,696 | 21,095 | 15,053 | 18,326 | 23,572 |
| G+K2 | 21,665 | 26,962 | 18,992 | 24,681 | 15,995 |

**House purses at each year end** (mean of seeds; town escrow in brackets)

| Tree | Year 1 | Year 2 | Year 3 | Year 4 | Year 5 |
|---|---:|---:|---:|---:|---:|
| base | 376,117 (7,174) | 128,178 (8,532) | 50,066 (6,052) | 23,218 (6,462) | 13,025 (6,700) |
| G | 270,866 (72,915) | 60,997 (28,309) | 14,435 (15,893) | 3,264 (12,460) | 2,075 (10,097) |
| G+K2 | 269,123 (72,142) | 59,896 (22,809) | 10,542 (13,525) | 1,755 (12,238) | 872 (10,495) |

## Acceptance (plan Task 3 Step 4)

**G vs base**

| Line | Result | |
|---|---|---|
| Town delivered ≥ 2× base | 3.64× | pass |
| Facility delivered ≥ 90% of base | 89.3% | **miss** (by 0.7 points) |
| Price-gap pass within 2 points | +0.7 | pass |
| Bankruptcies within the `economy_health` limits | 0% | pass |
| House purses at year 5 ≥ 75% of base | 16% | **miss** |

**G+K2 vs G**

| Line | Result | |
|---|---|---|
| Facility delivered ≥ 95% of G | 112% | pass |
| Price-gap pass within 1 point | −0.3 | pass |
| Start facilities ≤ +7% | +4.7% | pass |

## Reading

- **G does what it is for.** Town units delivered rise 3.6×, and the town share goes from 12.5% to 18.6%.
  - The G prototype (no input cap) gave 3.4× on 3 seeds, so the input cap did not weaken the effect.
- **K2 passes every line.** Measured on the G tree, it brings facility deliveries back to the base level (21,659 vs 21,661) and adds 16 start facilities (+4.7%, cooperages and the recovered small demand).
  - The prototype's −12% does not reappear. On this base it was seed noise: seed 5 is the low one here, seed 3 was before.
  - By the plan, K2 stays and K1 is not needed.
- **Facility deliveries under G alone: −10.7%.**
  - Town requests now compete with facility requests for the same merchants and stock.
  - With K2 added, the combined tree is back at the base.
- **House purses.** They drain in every tree, the base too: 376k → 13k a seed over 5 years. G speeds this up, because towns now post requests that can be filled and the houses pay rewards out of escrow.
  - By year 4 the purses are near empty in G and G+K2. The town rule then caps posting ("a house with no money posts nothing"), so later years limit G's effect.
  - This is a money-flow balance question: house income against reward cost. The user's decision puts balancing after all implementation, so nothing is tuned here.
- Bankruptcies stay at 0% and price gaps stay at 71–72% in every tree.

## Stop

Two G lines miss:
- **facility delivered 89.3% vs 90%**, which G+K2 recovers
- **house purses at year 5**, which drain in the base too and are a balancing item

The plan says to report them, not fix them. Task 4 (fixture re-record) waits for the user's decision.
