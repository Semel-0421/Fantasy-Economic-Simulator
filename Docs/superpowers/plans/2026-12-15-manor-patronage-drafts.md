# Manor and Patronage: draft tasks (stages 2 and 3)

Drafts moved out of `2026-12-15-seasons-manor-patronage.md` on 2026-12-15. **Not to be built.** Each stage gets its own plan, revised for Codex's findings 3, 4, 7-12, 17, 21, 22 and 27 (`.superpowers/sdd/seasons-manor-patronage/codex-plan-review.md`), and the user's go-ahead. Departures D1, D2, D5, D8 and D9 of the main plan apply. Parts of old Tasks 10 (standing and privilege views) and 11 (F13, F14, F15) belong here too.

---

## Task 7: The manor (stage 2)

**Files:**
- Create: `engine/fes-sim/src/agents/manor.rs`, `engine/fes-sim/src/agents/manor_tests.rs`
- Modify: `engine/fes-sim/src/agents/facilities.rs` (`OWNER_HOUSE`), `agents/production/upkeep.rs`, `production/mod.rs`, `agents/start/spawn.rs` (or `facilities.rs::spawn`), `seasons/offer.rs` (a house's offer), views that print an owner
- Test: `engine/fes-sim/tests/manor.rs` (new), `tests/coin_conservation.rs`

**Interfaces (produces):**
```rust
pub const OWNER_HOUSE: i32 = -3;   // operated by the house seated at the facility's node (`fief_purse`)
/// D1: permille of the full wage a house's facility pays, split as (corvée part, free part).
pub fn wage_mix(wage: i64, bound_permille: i64, corvee_permille: i64) -> (i64, i64);
/// M4: how many of a village's `primary` facilities its lord operates.
pub fn manor_count(primary: usize, bound_permille: i64) -> usize;
pub enum Habit { Calculating, Customary, OpenHanded }
pub fn habit(seed: u64, house: i32, config: &SimulationConfig) -> Habit;   // det_hash, stream "manor.habit"
/// M8: units of `stock` a house offers this week.
pub fn house_offer(habit: Habit, pressed: bool, stock: i64, kept: i64, later_beats_today: bool) -> i64;
```
- `wage_mix(50, 800, 250) = (10, 10)`; `wage_mix(50, 0, 250) = (0, 50)`; `wage_mix(50, 1000, 250) = (12, 0)`.
- `manor_count(n, b)` is `n × b ÷ 1000` rounded half up, at least 1 when `n > 0` and `b > 0`: `(3, 800) = 2`, `(2, 800) = 2`, `(1, 200) = 1`, `(4, 0) = 0`.
- `house_offer`: pressed or open-handed → `stock`; customary → `kept`; calculating → 0 when `later_beats_today`, else `stock`. `later_beats_today` is `PriceHistory::expected` for some later week before the next season, less storage and spoilage to that week, above today's price. A house is pressed when its purse is under `manor.pressed_weeks` times this week's wage bill of its facilities plus its weekly spending.
- In the wage path, for a facility with `OWNER_HOUSE`:
  1. Before wages, accrued wages of that facility are paid oldest first from its cash (M5 arrears).
  2. A shortfall for this week's wages is drawn from `Account::Noble(house)` as far as the purse goes.
  3. The wage is `wage_mix` of the bound share of its node; DEC-077's away share is taken from the free part only (M9).
  4. What is still unpaid accrues as today. The bankruptcy counter stays 0.
  5. Cash above the dividend buffer goes to `Account::Noble(house)` as `TransferKind::Dividend`.
- For a seasonal facility of any owner the dividend buffer is `max(dividend_buffer_weeks, 52)` weeks (D6).
- At world start, after facilities are placed and before balances: in each village, of its `IndustryTier::Primary` facilities that are NPC-owned, ungrouped and not `state_owned`, the first `manor_count` in facility order become `OWNER_HOUSE`.

- [ ] **Step 1: Write the failing tests:**
  - `manor_tests.rs`: the vectors above; `habits_follow_the_shares` (over 10,000 houses: 50 ± 2%, 30 ± 2%, 20 ± 2%); `house_offer` for each habit and for a pressed house.
  - `tests/manor.rs`: `a_lord_runs_most_of_a_bound_village` (free share 200‰: of 3 primary facilities 2 are the house's; in a city none); `a_house_farm_pays_the_corvee_mix` (the wage the households get is 40% of the same farm's in other hands, and none of the corvée part leaves for the towns); `a_freed_village_pays_in_full` (Review Focus 1); `the_purse_carries_the_lean_months` (a grain farm with no cash pays its wages from the purse for 40 weeks and is not bankrupt); `an_empty_purse_owes_arrears_and_harvest_pays_them_first` (Review Focus 5); `harvest_money_reaches_the_purse`; `a_house_farm_pays_tax_like_any_other` (M3); `a_pressed_house_sells_everything`; `a_calculating_house_waits_for_a_better_week`; `a_seasonal_farm_in_private_hands_keeps_a_year_of_costs`.
  - `tests/coin_conservation.rs`: the existing year-long conservation test passes with manors on.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.** Keep the corvée arithmetic in `manor.rs`; `upkeep.rs` calls it. The influence count of DEC-058 treats a house's facility as it treats an NPC's.
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test systems_production --test utilisation_wages --test start_spawn --test start_money`, commit.

---

## Task 8: Standing (stage 3)

**Files:**
- Create: `engine/fes-sim/src/agents/standing/mod.rs` (component and arithmetic), `standing/system.rs` (system `agents.standing`), `standing/money.rs` (gift, loan, sponsorship), `standing/tests.rs`
- Modify: `engine/fes-sim/src/agents/income_tax.rs` (note the tax), `agents/requests/settle.rs` (note a request met), `agents/module.rs`, `commands/player_command.rs`, `commands/mod.rs`, new `commands/patronage.rs`, `scenario/script.rs` (one action)
- Test: `engine/fes-sim/tests/standing.rs` (new), `tests/serde_roundtrip.rs`

**Interfaces (produces):**
```rust
/// `agents.standing`, version 1. A row per (house node, party) that ever gained.
pub struct StandingTable { /* BTreeMap<(i32, Account), Row>; per house: last year's tax receipts */ }
impl StandingTable {
    pub fn standing(&self, house: i32, party: Account) -> i32;          // 0..=1000
    pub fn average(&self, house: i32, party: Account) -> i32;           // mean of the last 52 weekly samples (P4)
    pub fn note_tax(&mut self, house: i32, party: Account, coins: i64); // before any relief
    pub fn note_job_weeks(&mut self, house: i32, party: Account, jobs: i64);
    pub fn note_request(&mut self, house: i32, party: Account);
    pub fn adjust(&mut self, house: i32, party: Account, delta: i32);   // gifts and the scenario action (P7)
}
pub fn party_of(world: &WorldState, account: Account) -> Option<Account>;   // D9
pub fn yearly_gain(tax: i64, job_weeks: i64, requests: i64, loan: i64, c: &SimulationConfig) -> i64;
pub fn after_a_year(standing: i64, gain: i64, keep_permille: i64) -> i64;
pub enum PlayerCommand { /* … */ Donate { house: i32, coins: i64 }, LendToHouse { house: i32, coins: i64 }, Sponsor { house: i32, privilege: PrivilegeKind }, EndSponsorship { house: i32, privilege: PrivilegeKind } }
```
- `yearly_gain = tax ÷ 100 + job_weeks ÷ 52 ÷ 10 + 20 × requests + loan ÷ 200`, each division rounded down; `after_a_year = (standing + gain) × 900 ÷ 1000`, kept in 0..=1000.
- Dominion: tax paid at a node counts in full for each house of that node's `tax_shares` (village lord, city holder, crown). Job-weeks are `level × policy.jobs_per_facility_level` of the party's facilities at nodes under the house, added each week. A request counts for the house that paid for it.
- `agents.standing`, phase `Finance`, after `agents.income_tax`: every week it stores one sample per row and adds job-weeks; at the new year it applies `after_a_year` and clears the year's notes, then pays loan interest and due principal.
- Gift: `transfer(Player → Noble(house))`, then `adjust(+coins ÷ patronage.gift_coins)`.
- Loan: at most the house's tax receipts of last year less what it already owes this way; `patronage.loan_years` years; interest each new year at half the base rate NPC facility loans pay; a house that cannot pay accrues the amount.
- Sponsorship: Task 9 prices and uses it; this task stores the pledge and collects it each new year, and ends it when it is not paid.

- [ ] **Step 1: Write the failing tests:**
  - `standing/tests.rs`: `yearly_gain(3333, 0, 0, 0) = 33`; `yearly_gain(0, 52 × 333, 0, 0) = 33`; `yearly_gain(0, 0, 2, 1000) = 45`; `after_a_year(0, 50) = 45`, `(45, 50) = 85`; fifty years at a gain of 50 end at 441; `after_a_year(990, 500) = 1000`; the 52-week average of a row that jumps from 0 to 520 is 10 a week later.
  - `tests/standing.rs`: `tax_counts_for_every_house_above_the_node` (a player facility in a village pays 1,000 of tax: the village lord, the city holder and the crown each note 1,000; a house elsewhere none); `jobs_count_by_level`; `a_met_request_counts_for_the_house_that_paid`; `a_gift_moves_coins_and_standing` (2,500 coins → +50, the purse +2,500, the player −2,500); `a_gift_does_not_win_a_privilege_at_once` (the average lags, P4); `a_loan_is_limited_and_repaid` (limit, yearly interest, principal after 5 years, +1 per 200 a year while it stands); `a_house_that_cannot_repay_owes_it`; `an_npc_group_earns_by_the_same_rules`; `a_lone_merchant_earns_none`; `the_scenario_action_moves_standing_and_free_play_never_does` (P7); `standing_is_saved_and_loaded`; `an_old_save_has_no_standing`.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build.**
- [ ] **Step 4: Run** the tests and `cargo test -p fes-sim --test player_commands --test scenario_script --test requests_town --test serde_roundtrip`, commit.

---

## Task 9: Privileges (stage 3)

**Files:**
- Create: `engine/fes-sim/src/agents/standing/privileges.rs`, `standing/privileges_tests.rs`
- Modify: `agents/standing/system.rs` (the yearly grant), `agents/production/upkeep.rs` (corvée grant), `agents/income_tax.rs` or where `collect_tax` splits the shares (tax relief), `economy/markets/commissions.rs`, `economy/markets/storage.rs`, `agents/intermediation/agency/offer.rs` (guild favour), `commands/licenses.rs` (licence price), the carriage dispatch order and Plan 4m's sale of mining rights (see Step 4)
- Test: `engine/fes-sim/tests/privileges.rs` (new)

**Interfaces (produces):**
```rust
pub enum PrivilegeKind { CorveeGrant, TaxRelief, GuildFavour, RoyalFavour, TradePriority }
pub struct Grant { pub house: i32, pub kind: PrivilegeKind, pub party: Account, pub sponsored: bool }
impl StandingTable {
    pub fn holds(&self, house: i32, kind: PrivilegeKind, party: Account) -> bool;
    pub fn grants(&self) -> impl Iterator<Item = &Grant>;
}
/// Which house grants a kind at a node: the village lord, the city holder or the crown (P5).
pub fn grantor(nobles: &NobleState, nodes: &NodeTable, node: i32, kind: PrivilegeKind) -> Option<i32>;
/// P3: what a sponsorship costs a year.
pub fn sponsor_price(world: &WorldState, house: i32, kind: PrivilegeKind, party: Account, c: &SimulationConfig) -> Option<i64>;
pub struct PrivilegeGranted { pub grant: Grant }   // event
pub struct PrivilegeLapsed { pub grant: Grant }    // event
```
- Yearly grant, after standing is updated: for each house and kind it can grant, the parties whose 52-week average is at the threshold, highest first (ties by `Account` order), up to `per_house`; a grant lasts until the next new year. A sponsored grant is beside that count, one per kind and house, only for the first three kinds.
- Effects:
  - **Corvée grant:** in a village whose lord granted it, the party's first facility in facility order pays `wage_mix` on one level's share of its wage bill (`1 ÷ level`), full wage on the rest.
  - **Tax relief:** the granting house's own share of the party's tax at its nodes is multiplied by `privilege.tax_relief_permille`; the rest of that share stays with the payer. `note_tax` gets the amount before relief.
  - **Guild favour:** in the granting city the party's commission and storage rates are multiplied by `1000 − privilege.guild_favour_permille`, in the projection and in the charge; its warehouse share limit is `storage.favoured_share_permille`.
  - **Royal favour:** the party pays `privilege.licence_permille` of the price of that nation's licences; it is served first when Plan 4m sells mining rights.
  - **Trade priority:** the same for international and intercontinental licences; when carriage across that nation's border is short, the party's loads are dispatched first.
- `sponsor_price` is `patronage.sponsor_multiple ×` last year's saving had the party held it: corvée grant, `52 ×` the corvée saving on one level's wage bill; tax relief, the relieved part of last year's tax; guild favour, the cut part of last year's commission and storage there. `None` for the two crown kinds.

- [ ] **Step 1: Write the failing tests:**
  - `privileges_tests.rs`: `the_highest_average_wins_the_last_place`; `ties_break_by_account_order`; `a_sponsored_grant_is_beside_the_count`; `the_crown_kinds_cannot_be_sponsored`; `grantor` for a village, a city and a nation node.
  - `tests/privileges.rs`: `a_corvee_grant_cuts_one_levels_wages` (a level-2 player farm in a village at 800‰ bound: wage bill 100 → 50 × 0.4 + 50 = 70); `tax_relief_halves_only_the_grantors_share` (tax 1,000, shares 100 each: the granting village lord gets 50, city and crown 100 each, the payer keeps 50, the standing note is 1,000); `guild_favour_cuts_fees_in_that_city_only`; `a_favoured_party_may_hold_forty_percent`; `royal_favour_halves_a_licence`; `trade_priority_halves_an_international_licence`; `a_grant_ends_when_the_average_falls` (`PrivilegeLapsed`); `a_sponsor_pays_three_years_of_saving_each_year`; `an_unpaid_sponsorship_ends`; `grants_are_saved_and_loaded`.
- [ ] **Step 2: Run** them; all fail.
- [ ] **Step 3: Build** the grant and the first four effects.
- [ ] **Step 4: The two hooks that depend on other plans.** If the base has a queue or an order in which mining rights are sold, put royal-favour holders first, with a test `a_favoured_party_is_first_for_a_mining_right`. If the carriage dispatch has an order among loads competing for capacity on a lane, put trade-priority holders first on lanes that cross the nation's border, with a test `a_priority_load_goes_first_when_carriage_is_short`. If either is absent, do not invent one: name the gap in the commit body and tell the Planner.
- [ ] **Step 5: Run** the tests and `cargo test -p fes-sim --test policy_commands --test supply_dispatch --test tax_books_sites`, commit.

---
