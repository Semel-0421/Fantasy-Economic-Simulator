# The renewal fee of a mining right on what the mine dug

Order of 2026-12-27 (decision log, `02ea9978`; the user's words: "실제 채굴량 기준"). Branch `claude/mining-fee-on-output`, cut from `rust-port` at `02ea9978`.

## Result

- A renewal now costs 10 % of the pre-emption value of what the mine dug in the last whole calendar year. A mine that dug nothing in it renews for nothing. The first right is still paid by the share.
- In both small runs every fee equals the units of the last year times the fee of a unit (800 for solith, 640 for argen). No right lapsed and no mine stands without one.
- **One test of the default suite fails**, by an older fault that this change only meets: see "The failed test". It needs a repair outside this order before the join.
- **The small runs do not show the repair of the lapses.** On `02ea9978` without this change they lose no right either: the two mines the flat start lost before are kept since `1498bb46`. What they show is the fee: 84 % lower on the flat start, 78 % lower on the living start. The return of a lapsed mine is shown by a test only.

## What was built

| Commit | What |
|---|---|
| `7db6a384` | The rule, last year's count, its save, the tests |
| `6ece3e21` | G3 of the 4m design (English and Korean), DEC-147, the config and section tables of `02_Data_Formats.md`, the changelog |

- **The fee:** `quote` counts on `dug_last_year` for a mine that has a row for its metal. `quote_first` counts on the share; `first_fee` and `grant_first` use it, so founding and conversion are unchanged. The player's command goes through `quote`.
- **Saving for the fee:** `fee_savings`, `early_renewal_cash`, `can_spare_fee` and `renew_or_lapse` are unchanged and follow the new fee. `upkeep.rs` is untouched.
- **`right_fee`** in `metals_math.rs` only has its first parameter renamed, from the share to units.

## One point where the order and the code did not meet

The order says that the count is moved over in `open_year`. The renewals of a new year's first week run before `open_year`, and the rights of the world start all end in such a week (turn 260). Moved there, they would have been paid by the year before the last. The rule says "the last whole year", so the count is moved at the start of that week, before the renewals (`close_year`). Because of this the first week's renewal and its dividend now ask the same fee; before, they differed for that week.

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

**Checks:** `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings` are clean. The full default suite ran once on `6ece3e21`: `3476 tests run: 3475 passed (2 slow), 1 failed, 96 skipped`.

## The failed test: an older fault in the refill of a bankrupt facility

`credibility_debasement::no_debasement_below_the_floor_and_supply_passes_the_path_only_by_extra_pieces` passes on `02ea9978` and fails here, each time:

```
fes-sim/src/agents/share_capital/companies.rs:894: the group has the refill
  left: 36906   right: 100000
```

**Cause.** `take_over` (`agents/production/bankruptcy.rs`) checks that the group holds the refill. `refill_as_paid_issue` then regroups the shares first, and a consolidation pays its remainders from the same group. A print at that place showed turn 184, facility 79: the group held 110,531 and passed the check for 100,000, the consolidation from 129 to 11 shares took 73,625, and 36,906 were left.

**Not made by this change.** No file on that path is touched. The new fee moves the coins of this eight-year scene, and so it meets the case. On `02ea9978` itself this scratch test in `tests/share_capital.rs` fails with the same message (left 0, right 126,230):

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

**Not repaired here.** The two files are outside this order, and the Hex trails session changes `take_over` in S2-C part 3 (`91b70e15`: a group that cannot fill the cash loses the facility to the auction). A repair that fits that rule: regroup first, then check what the group still holds. The test was left as it is, so **the default suite of this branch stays red by this one test until that repair is in.** The lead decides who makes it.

## Two small runs, seed 1, 265 weeks

Release build with `testing`, debug assertions and overflow checks on. "Before" is `02ea9978`. No run of the large set was made.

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
