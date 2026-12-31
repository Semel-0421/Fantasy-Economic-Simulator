# The renewal fee of a mining right on what the mine dug

Order of 2026-12-27 (decision log, `02ea9978`; the user's words: "실제 채굴량 기준"). Branch `claude/mining-fee-on-output`, cut from `rust-port` at `02ea9978`.

## Result

- A renewal now costs 10 % of the pre-emption value of what the mine dug in the last whole calendar year. A mine that dug nothing in it renews for nothing. The first right is still paid by the share.
- In both small runs every fee equals the units of the last year times the fee of a unit (800 for solith, 640 for argen). No right lapsed and no mine stands without one.
- **The default suite is green after the rework.** One test failed on the first build, by an older fault that is still there and needs a repair outside this order: see "The failed test".
- **The small runs do not show the repair of the lapses.** On `02ea9978` without this change they lose no right either: the two mines the flat start lost before are kept since `1498bb46`. What they show is the fee: 84 % lower on the flat start, 78 % lower on the living start. The return of a lapsed mine is shown by a test only.
- **The review's findings are repaired** (`a9b9f042`): see "The rework after the review". The two small runs were repeated on the joined code: see "Checks of 12-27" at the end.

## The rework after the review

Commit `a9b9f042`, after the review of `bc110ce7` was blocked by one finding.

**R1. The year is closed at the end of its last week.** `close_year` is now the last thing the year's last step does (`pipeline::finish_turn`, beside the fiscal year's end). `MiningRightsSystem` no longer moves the counts. Between two steps and in the next one, a command, its preview, an NPC's renewal, `fee_savings` and a save all see the year that just ended as last year. No new saved field.

It is not closed in `close_metal_week`, as the reviewer proposed: the yearly statistics read `dug` later in the same step, so every published year would have shown 0 units dug.

What each reader of `rights.dug` reads:

| Reader | When | What it reads |
|---|---|---|
| `views/metals.rs`, `current_metals`, called by `close_metal_year` (`stats/office/metal_year.rs`) | in the last week's step, before the closing | the whole year, as before |
| `current_metals`, called by `views::metals` | only until the first year is published | the first year so far, as before; from the end of week 51 on the published year is shown |
| `fee_savings` (new) | after the week's digging is counted, before the closing | this year with the current week |
| `examples/metals_report.rs`, `read_mine_weeks` | after each step | this year; after the last week's step it now reads `dug_last_year` |
| Saves | between steps | from a year's end on: 0, with the ended year in `dug_last_year` |

The client and `web/` only use the view. `raw/mining-fee-on-output/run.rs` read `dug` between two years; to use it again, it must read `dug_last_year` there.

**R2. The saving follows the larger count.** `fee_savings` takes the larger of last year's fee and the fee of this year's units so far, for the part it saves and for the cash that an early renewal holds back. `quote` and what a renewal costs are unchanged. The last week leaves no gap: its digging is counted before `fee_savings` runs, and the dividends come after that.

**R3.** `record_dug` takes a negative count as none.

**Saves.**

- Version 1 did not move its counts at a year's end. A version 1 save from between two years therefore holds the ended year in `dug`; it is moved to last year's on loading. Every other version 1 save pays on its share until its year turns, as before.
- Version 2 as written by `7db6a384` to `a442e337` from exactly between two years would count two years as one. That version was only on this branch, so nothing reads it specially.

| Test (`tests/metals_rights.rs`) | Failed before the rework |
|---|---|
| `a_new_years_first_command_pays_by_the_year_that_ended`: (year before, ended year) = (0, 1000), (1000, 100), (1000, 0); the preview refuses a coin short, the offer, the queued command and an NPC mine in the same step all ask the same | yes |
| `a_mine_whose_output_grows_holds_the_fee_on_the_day_it_is_asked`: a year of real weeks; the crown buys the last week's metal; no dividend is taken from the fee and the right is kept | yes, a dividend of 38,253 was paid from it |
| `a_negative_output_is_not_counted` | yes |
| `an_older_save_from_between_two_years_pays_by_the_year_that_ended` | yes |
| `a_save_between_two_years_goes_on_as_the_world_that_went_on` | no, it guards the save |
| `quota_counts_every_grade`: now also that the published year shows the units dug | no, it guards the statistics |
| `last_years_count_is_saved_and_loaded`: now also refuses a version 2 save whose last year alone has the wrong length | no |
| `the_counts_of_another_metal_are_not_read` | no |
| `a_renewal_for_nothing_is_not_repeated` (`TooEarly`) | no |

Tests that read `dug` right after a year's end now read `dug_last_year`; the values they expect are the same. The helper `run_rights` runs the end of the week too.

**Wrong on purpose:** with the year closed before the statistics `quota_counts_every_grade` fails; with a version 1 save from between two years read like any other `an_older_save_from_between_two_years_pays_by_the_year_that_ended` fails.

**Checks:** `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` are clean. The full default suite ran once on `a9b9f042`: `3483 tests run: 3483 passed (4 slow), 97 skipped`. The test that failed on the first build passes here, but **the fault behind it is still in the code**: neither file on its path was touched. The rework moves the coins of that eight-year scene again, so it no longer meets the case. The repair in `take_over` is still needed.

**Not covered:** no run of the large set on the reworked code, and no test of a save written by a build between `7db6a384` and `a442e337`.

## What was built

| Commit | What |
|---|---|
| `7db6a384` | The rule, last year's count, its save, the tests |
| `6ece3e21` | G3 of the 4m design (English and Korean), DEC-147, the config and section tables of `02_Data_Formats.md`, the changelog |

- **The fee:** `quote` counts on `dug_last_year` for a mine that has a row for its metal. `quote_first` counts on the share; `first_fee` and `grant_first` use it, so founding and conversion are unchanged. The player's command goes through `quote`.
- **Saving for the fee:** `early_renewal_cash`, `can_spare_fee` and `renew_or_lapse` are unchanged and follow the new fee; `fee_savings` too, until the rework. `upkeep.rs` is untouched.
- **`right_fee`** in `metals_math.rs` only has its first parameter renamed, from the share to units.

## One point where the order and the code did not meet

The order says that the count is moved over in `open_year`. The renewals of a new year's first week run before `open_year`, and the rights of the world start all end in such a week (turn 260), so they would have been paid by the year before the last. The first build moved the count at the start of that week. The review showed that a player's command and its preview come even earlier; since the rework the year is closed at the end of its last week.

## Older saves

The section `economy.mining_rights` is now version 2. Version 1 is read. It has no count of last year, so each mine's share of the running year stands in its place.

- **Fee until the save's next new year:** the old one, on the share, which is what its mines saved for. A count of 0 would have let every mine in its last year renew for nothing.
- **From the next new year on:** the save's own count of the running year, which version 1 already kept.
- A mine that had lapsed before the running year has a share of 0, so it renews for nothing at once.

## Tests

| Test (`tests/metals_rights.rs`) | Failed before |
|---|---|
| `a_renewal_costs_what_the_mine_dug_last_year`: five outputs, both metals, a coin short is refused, this year's count and the share do not matter | yes |
| `a_right_that_ends_with_the_year_is_paid_by_that_year`: a real year of digging, the count moves, the new year starts at nothing | yes |
| `a_mine_that_dug_nothing_renews_for_nothing` | yes |
| `a_lapsed_mine_comes_back_after_an_idle_year`: also digs again | yes |
| `a_player_renews_by_what_the_mine_dug`: also with no coins | yes |
| `an_older_save_counts_its_fees_on_the_share_until_its_year_turns`: a whole save with the section at version 1 | yes |
| `a_mine_with_no_right_before_pays_for_its_share` | no, it guards the first right |
| `last_years_count_is_saved_and_loaded` | no, the count was stored before the rule was changed |

"Before" is the tree with the count stored but the fee still on the share.

- **Rewritten to the rule:** `a_mine_renews_across_a_year_that_changes_its_fee`, `a_mine_keeps_all_that_the_renewal_asks_only_in_its_last_year` (now at two outputs), `savings_for_the_largest_fee_stay_in_range`, `two_rights_granted_in_one_year_get_the_same_ratio`. All four failed before.
- **Setup only:** `end_right` gives the mine a full year of digging, and `quota_is_clamped_when_capacity_fell_and_no_price_was_seen` gives the lapsed mine one unit. Without it the mine would come back for nothing at the new year.
- **Wrong on purpose:** with the count moved in `open_year` three of these tests fail; with `grant_first` on the renewal's fee `a_mine_refused_a_first_right_keeps_the_one_it_holds` fails.

**Checks of the first build:** `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` are clean. The full default suite ran once on `6ece3e21`: `3476 tests run: 3475 passed (2 slow), 1 failed, 96 skipped`.

## The failed test: an older fault in the refill of a bankrupt facility

`credibility_debasement::no_debasement_below_the_floor_and_supply_passes_the_path_only_by_extra_pieces` passes on `02ea9978`, failed on the first build each time, and passes again after the rework:

```
fes-sim/src/agents/share_capital/companies.rs:894: the group has the refill
  left: 36906   right: 100000
```

**Cause.** `take_over` (`agents/production/bankruptcy.rs`) checks that the group holds the refill. `refill_as_paid_issue` then regroups the shares first, and a consolidation pays its remainders from the same group. A print at that place showed turn 184, facility 79: the group held 110,531 and passed the check for 100,000, the consolidation from 129 to 11 shares took 73,625, and 36,906 were left.

**Not made by this change.** No file on that path is touched. The first build moved the coins of this eight-year scene, and so it met the case. On `02ea9978` itself this scratch test in `tests/share_capital.rs` fails with the same message (left 0, right 126,230):

```rust
let mut sim = world();
let f = company(&sim);
hand(&mut sim, f, households(), 25);
let g = group_of(&sim, f);
let price = fundamental(&sim, f);
let coins = 5 * price;
group_cash(&mut sim, g, coins);
sim.context_mut().world.get_mut::<ShareCapital>().facility_reference[f] = price * 10;
desk(&mut sim, |d| d.refill_as_paid_issue(f, g, coins));
```

**It is an `assert_eq!`, so a release build stops too.** A player's game can meet it.

**Not repaired here.** The two files are outside this order, and the Hex trails session changes `take_over` in S2-C part 3 (`91b70e15`: a group that cannot fill the cash loses the facility to the auction). A repair that fits that rule: regroup first, then check what the group still holds. The test was left as it is, and Hex trails makes the repair in S2-C part 3. Until it is in, any change that moves coins can turn this test red again.

## Two small runs, seed 1, 265 weeks

Release build with `testing`, debug assertions and overflow checks on, on the first build (before the rework). "Before" is `02ea9978`. No run of the large set was made.

| Year's end | Flat: granted / lapsed / without a right | Fees before | Fees now | Living: granted / lapsed / without a right | Fees before | Fees now |
|---|--:|--:|--:|--:|--:|--:|
| Years 1 to 4, each | 0 / 0 / 0 | 0 | 0 | 0 / 0 / 0 | 0 | 0 |
| Year 5 (turn 260) | 5 / 0 / 0 | 9,568,000 | 1,530,560 | 9 / 0 / 0 | 17,056,000 | 3,745,760 |
| Rest of the run | 1 / 0 / 0 | 1,664,000 | 236,160 | 0 / 0 / 0 | 0 | 0 |

- The number of rights granted and lapsed is the same before and now. The living start has 26 weeks of prehistory, so its week 265 is turn 291.
- Coin gap 0 on every continent in every week. No self-check failed. The save of each year's end loads and is written again as the same bytes.
- The flat mines dug 14 to 18 % of their share in the year that was counted, the living mines 18 to 24 %.

**The large set, estimated only.** From the mines of the health run in week 156 (`health-5y`, an older engine), with their 20 weeks of digging stretched to a year: 401 of 457 mines then held the new fee; 14 held the old one. The others would lapse at the end of year 5 and return a year later.

## What still leaves a mine without a right

- **For good:** I found no case for an NPC mine that lies in a nation. A mine that lapses comes back at the latest at the second new year after it: the year it lapsed in still counts, the next one is idle.
- A mine of the player stays without a right until the player buys it, for nothing after an idle year.
- A mine outside every nation gets no right (G6), and a closed mine loses its row, as before.

## Known limits

- An owner can dig less in the year before a renewal to lower the fee (the lead's note (d)).
- An early renewal still asks for the dividend buffer, even at a fee of nothing, because the rule of 12-26 stays as it is. Such a mine renews on its last day instead.
- With `mining.right_years` at 1 (it is 5) a new mine's first renewal would be free, because it has no whole year behind it.
- `fes-golden check` was not run: it is suspended since 2026-12-25.

## Files

`raw/mining-fee-on-output/`: `years.csv`, `rights.csv` (every right granted, with its fee), `mines.csv` (every mine at each year's end), `run.rs` (the program of the runs).

## Checks of 12-27

Two checks the lead ordered after the join. Neither shows a fault. No code of any package was changed: the prints and tests named here were only in scratch trees that were not pushed.

### 1. The reworked fee, two small runs

`rust-port` at `832d528e` (join `d7d4520a`), seed 1, 265 weeks, release build with `testing`, debug assertions and overflow checks on. "Flat" is `data/free` without the sized start and the prehistory, "living" is `data/free` as it is; its week 265 is turn 291.

| Check | Flat | Living |
|---|---|---|
| Coin gap, each continent, at the start and after each of the 265 weeks | 0 in all 532 readings | 0 in all 532 readings |
| Coins, coin ledger, hoards, full reserve: each week | 0 of 266 failed, each | 0 of 266 failed, each |
| Supply accounts, metal identity: each quarter | 0 of 21 failed, each | 0 of 21 failed, each |
| Physical balance of the metals: each year | 0 of 6 failed | 0 of 6 failed |
| The engine's own checks under `testing` | none stopped the run | none stopped the run |
| Saves of the 5 year-ends and of the last week | same bytes and same world hash after loading | same bytes and same world hash after loading |

The rule at work. "Asked" counts each week in which an NPC mine in the last year of its right weighs the renewal.

| Year (turns) | Set | Mines that asked | Asked | Not yet, the mine keeps its right | Paid | Refused | Lapsed | Fees |
|---|---|--:|--:|--:|--:|--:|--:|--:|
| 1 to 4 (0 to 207) | both | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| 5 (208 to 259) | flat | 6 | 78 | 73 | 5 | 0 | 0 | 1,530,560 |
| 6 (260 on) | flat | 1 | 1 | 0 | 1 | 0 | 0 | 236,160 |
| 5 (208 to 259) | living | 9 | 41 | 32 | 9 | 0 | 0 | 3,329,120 |
| 6 (260 on) | living | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

- All 15 fees are the units of the last whole year times 800 (solith) or 640 (argen). Every mine held a right at every year's end.
- "Not yet" is the rule for an early renewal: the mine wants its dividend buffer besides the fee. 6 of the 73 flat cases and 4 of the 32 living ones had less than the fee itself.
- Five flat mines renewed 3 to 7 weeks into the year, the living ones 2 to 5. Flat mine 194 held about 1.16 to 1.19 million for most of the year and never reached fee and buffer together. It paid on its last day, in the first step of year 6, by the year that had just ended (369 units, 236,160).
- Against the first build the flat fees are the same; the living ones are 11 % lower (3,745,760 before), because the mines dug less in year 4. The two builds differ only in the rework, so its saving moved the coins.
- No refusal and no lapse came up, so these runs do not show either. Only the tests do.

The counts come from a print in `renew_or_lapse`. The runs without it end in the same world hash and print the same lines.

### 2. The refill of a bankrupt facility after A.9

A.9 is `678e7e05` on `claude/m3-view-fields`, merged into `rust-port` at `832d528e` in a scratch tree.

**The eight-year scene does not reach the case by itself any more.** A.9 also changes who loses a facility to the auction, so the scene goes another way from turn 8 on. It runs through, with the reworked fee and with the first build's. Therefore the case was met in three ways:

| What was run | Without A.9 | With A.9 |
|---|---|---|
| The scene from its start, first build's fee | panic at turn 184, facility 79 (left 36,906, right 100,000) | runs through, 8 years |
| **The world of turn 184, saved right before that panic, and the rest of the scene** | panic in the next step (the run that wrote the save) | **runs through to turn 417**, with either fee |
| The scratch test of "The failed test" (a group with exactly the refill) | panic (left 0, right 126,230) | the refill answers `false`, nothing is paid in |

**Facility 79 in turn 184 is auctioned, not refilled:**

- Its group 71 holds 110,531, and 100,000 are needed. The consolidation from 129 to 11 shares takes 73,625, which leaves 36,906. The refill answers `false` and the bank takes the facility.
- The auction opens at 400,002. In turn 187 group 85 buys it at that price, and it starts again with 100,000 coins and 100 shares.
- No coin is lost: the coins are conserved in every week from turn 184 to 207 and at each later year's end, and all other assertions of the scene hold.

**One thing to know, not a fault:** the consolidation stays when the refill fails, as the comment of `refill_as_paid_issue` says. Group 71 paid 73,625 to the small holders and lost the facility in the same week.

**How the saved world was loaded:** A.9 adds three config rows, so its data hash differs and it refuses the save. The scratch loader put A.9's hash into the header; the sections were loaded as they are.

**Not checked:** the default suite on the merged tree, and the large set. Review 107 blocked A.9 on another point while these checks ran (the player's arrears), so its next commit is not covered.
