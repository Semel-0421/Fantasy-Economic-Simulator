# Order R2: two repairs to the first mining right

Based on `7c175379` (`origin/review/r-head`). Model: Opus, no subagents. Paths under `engine/fes-sim/src/`.

| Commit | What |
|---|---|
| `5977a285` | Repair 1: a mine cannot lose its right to a refusal |
| `c2d2c9b0` | Repair 2: the nation does not pay itself for a right |

Both findings held: the tests below failed on `7c175379` first.

## Repair 1

- **(a) Ask first, remove after.** `grant_first` prices the new right and checks the coins before it touches the old one. A refusal changes nothing. `grant` and `grant_first` now share `sell`, which cannot refuse.
- **(b) Choice taken: a fee of 0 is not refused for want of coins**, as `buy_seed` treats a seed of 0. The change of use then goes through and the mine has its right; its coins stay below nothing. With a fee above 0, `weigh_uses_of` still skips a facility with negative coins. No path is left where coins move and the right is not granted.
  - The rule sits in `offer`, so it holds for renewals and `BuyMiningRight` too: a mine with negative coins renews a right that costs 0. Before, it lapsed.
- **(c) The fee cannot change inside one `invest` call, so nothing is checked again.** It depends on the config, the node's specialties, the facility's efficiency at level one, and the year's opening quota and capacity. Those last two are written only when the year opens. Between weighing and founding only a bond is raised, which moves coins. Each further `invest` call weighs anew. The facility's coins do not fall in between either: a change of use only pays its request escrow back. The debug assert in `FirstCosts::buy` that the right costs its quote stays.

## Repair 2

`FirstCosts` now knows its founder (`Founder::Owner` or `Founder::Nation`). For the nation the fee is 0, in the quote and in the sale. The nation of the project and the nation that sells the right are always the same: both come from the node's nation on the map.

- The subsidy covers the start cash and the seed. There is no `MiningRight` record, and the week's tax does not hold the fee.
- Investors and the boom pay as before.
- Term, share and quota are equal to those of an investor's mine at the same place; a test compares the whole rights table. The first renewal is paid by the mine, as for any other.
- The event `MiningRightGranted` carries `fee: 0` for such a mine.

**Follows from it:**

- A nation no longer needs the fee in its reserve to open the mine. A mine has no seed, so a state project for one now opens like any type without seed: `opening_costs` does not check the reserve for it.
- Where no nation sells a right, or no quota is left, the state still opens no mine.

**Facility basis.** It never reads the fee. For an investor's mine it is the building's value. The two state paths record no basis for any facility, so a state-founded mine shows none (cost unknown), before and after this change.

**Report of R.** Its table now names the nation's reserve as payer in `open_producer`.

## Tests

New, in `agents/investment/right_tests.rs`:

- `a_facility_below_nothing_opens_as_a_mine_with_its_free_right` (both config values at 0): failed first
- `a_mine_refused_a_first_right_keeps_the_one_it_holds`: failed first
- `a_facility_below_nothing_is_no_site_for_a_right_with_a_fee`: a guard, passed before too

New, in `agents/state_projects_seed_tests.rs`: `a_mine_on_state_land_waits_while_no_right_is_left`, also a guard.

**Two tests of R were changed, because they asserted the round trip.** Both failed first in their new form:

- `a_mine_on_state_land_opens_with_its_right`: it waited for the fee and saw it come back.
- `a_subsidised_mine_opens_with_its_right`: the site needed the fee on top of its cost.

Both now check through `assert_founded_by_the_state`: the reserve falls by its real costs alone, `net_tax` does not change, there is no `MiningRight` record, the mine gets its start cash and digs, and coins are conserved. The other eight tests of R and the seed tests pass unchanged.

**Checks.** fmt and workspace clippy with `-D warnings`: clean. Lib tests of the ordered modules, the prehistory and the facility basis: 165 passed, 0 failed. Integration tests with "metals" in the name: 160 passed, 0 failed, 3 ignored. The full default suite was not run.

**Five years.** `data/free`, seed 1, 260 weeks, living and flat start: events and world hash of every week are equal to `7c175379`.

