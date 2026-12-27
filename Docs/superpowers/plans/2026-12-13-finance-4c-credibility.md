# Plan 4c: Credibility, Debasement, Hoarding and Recoinage — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first.

**Goal:** Give each nation a coin credibility and a separate fiscal credit, press nations with emergencies they must pay for, let a pressed nation debase and remint its coin for real gain at real cost, let households and the player hoard good coin, let a sound nation recoin, read a third figure, national credibility, from what private actors entrust to the national bank, and report all of it in the newspaper.

**Architecture:** A new component `Credibility` holds per-nation coin credibility, fiscal credit, fineness and fiscal history and per-continent standard coin, quality, trust and counters. The yearly steps run inside 4b's `CoinageSystem` in the fixed order of spec D0; a small year-end system takes the fiscal snapshot in the last week. Formulas are pure functions in one file, tested without a world. Hoards are two new account kinds plus a hoarded column in 4b's coin ledger.

**Tech Stack:** Rust (`engine/fes-sim`, `engine/fes-data`), fixed-point `Fx`, the journal in `stats/journal.rs`. No new dependency.

**Spec:** `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md` (Korean: `.ko.md`). Rule ids below (V3, D3, H5 ...) are the spec's. Amended by `Docs/superpowers/specs/2026-12-13-finance-4m-precious-metals-design.md` (rules C1–C4), which is built before this plan. Amended 2026-12-22 by the spec's section 5.1b (national credibility, rules E1–E9, approved by the user that day), built by Task 1A.

## Global Constraints

- **[User 12-14]** `2026-12-14-plan4-execution.md` governs the order of work, the grouping of tasks into packages, the gates, the long tests and what is cut or moved. Where a line of this plan differs, that file holds.
- Base: milestone M2 of the execution file, where Plans 4a, 4b and 4m are merged. Task 0 fixes it. Nothing starts before it.
- Only the mint creates coins (DEC-061). Extra pieces of a remint are `transfer(world, Account::Genesis, Account::BankReserve(nation), extra, TransferKind::Mint)`. Recoinage and hoard moves create none.
- Arithmetic: credibility, fiscal credit, scores, debt ratios, quality, trust, premiums and coin values are whole permille (`i64`, 1000 = 1.0) in state and in `credibility_math.rs`. A formula multiplies in `i128` and divides once, rounding down unless it says otherwise. They become `Fx` only in the views and where a price or a rate is multiplied, with no floor taken afterwards. The ratios written as 0.9 or 0.945 in test comments are 900 and 945 in code. An amount of coins (a hoard's value, a fee, a payout, an accrual) is computed in integers and only then shown: an `Fx` made for a view is never fed back into a formula (`Fx::from_permille(900)` times 1000 floors to 899).
- Bullion a nation has on offer (4m `Coinage::offered`) is not bullion: the mint, the recoinage and every `metal_for` call read `bullion` only.
- A test of 4b or 4m that assumes what a task here ends is scoped or rewritten in that task and listed in its report: 4b's two-argument `coin_value` test (Task 1, rewritten for the four-argument permille function); tests that assume every row is at standard fineness or that supply never passes the path (Task 3); 4m's `nothing_is_offered_in_this_plan` (Task 2A). Scoped means both doors are shut: `emergency.chance_permille` 0, and `coinage.debase_deficit_years` set above the number of years the test runs, so the ordinary rule D1 cannot fire either. With the chance at 0 alone a nation at a debt of 900‰ with two deficit years still debases, and its remint of 5,000 coins at fineness 900 adds 555 pieces over the path.
- Order within a week. As the week begins, before production, `in_emergency_this_week` is set per nation to `emergency_weeks_left > 0`; `purchases_suspended` returns that flag, and a bill is due in a week exactly when it is set. Nothing later in the week reads `emergency_weeks_left` for either. Then Production (4m's pre-emption), Agents, Markets (lots are bought; 4m's `settle_sovereign_sales` runs last), then Finance in this order: the currency rates; the coinage system with the yearly steps of D0 in the year's first week; the emergency step (unsold offers taken back, the bill paid, the offer for the next bill made); the mint's bids and the crown's purchases; ordinary state spending (`LATE + 5`); the credit system (`LATE + 28`, bonds are served once, `behind_now` written). The year-end snapshot (`snapshot_year_end`) is taken at the end of `finish_turn`, after the week's company tax, refunds and arrears are settled, so after the last wallet movement of week 51 and before the new year's mint **[lead, C1 rework 1, from V0]**. So for the bill and for the suspension of purchases a draw (weeks 0 → 156) changes nothing in its own week. It makes the first offer, which is set apart before that year's minting and so is not struck, and it does not switch that new year's debasement decision to D1a **[User 12-13e]**. Then the first bill is paid the week after, the last bill (weeks 1 → 0) is paid in a week whose purchases are still suspended, and they resume the week after it. An emergency whose last bill falls in a year's first week counts as running at that new year: no new one is drawn there.
- A function below that needs the node table, the bank tables, the bond offers, the events or the config takes the context (`&mut SimContext`) where its signature shows `world` and `config`: those are services, as in Plan 4m.
- **[User 12-13d]** Coins a nation receives for metal and pieces it sold are plain wallet money. There is no tag on them and no bill source called metal: they are in the wallet's excess, and ordinary spending and debt service may use them. What was received is shown as a statistic (4m `sale_proceeds`).
- **[User 12-13e]** Two decisions of 2026-12-13 after Codex's fourth review. The offer for a bill is worth the next bill less the wallet's excess taken with its sign, so a wallet under its target also offers its shortfall (X3a). The emergency rule of debasement (D1a) applies only to a nation whose emergency was already running when the week of the new year began (`in_emergency_this_week`); at the new year of the draw the nation decides by D1.
- **[User 12-13f]** Two decisions of 2026-12-13 after Codex's fifth review. The crown's pieces are offered only for what the capped bullion cannot cover; metal the market had no room for is not replaced by pieces and is not offered again that week (X3a). And a sovereign lot is sold in the first rank with the households' lots (Plan 4m), so a nation's offer is bought before a merchant's stock of the same metal.
- A scripted test asserts the state its rule reads before it asserts the outcome: the year-end snapshot (debt ratio, deficit years), the emergency flag and the metal cover. Bonds are served every week, so a debt set once does not stay. What a fixture puts in or takes out goes through journal transfers with the test's own account, so coins are conserved.
- Standard-fineness minting happens only into room on the path. Coin supply = start supply + standard coins minted + extra pieces, every year.
- No rule takes coins out of a wallet without a journal transfer its owner's rule asked for; a recoinage changes no wallet.
- State bond rules change only by spec T1 (targets and limits on the path target) and X3 (a sale for the emergency bill). The shipped `credit.state_debt_permille` (300) is not changed.
- No lobby or command on debasement or recoinage.
- Gates: the package gate of `2026-12-14-plan4-execution.md` section 1 before each package's commit; the full suite, the long tests at its milestones. Test failures are judged against the list in `Docs/superpowers/testing.md`; Clippy has no baseline list any more.
- Golden-hash equality is not a gate. Fixtures are re-recorded only at the milestones of the execution file. Byte-pinned tests are updated in the task that changes the bytes and listed in its report.
- Behaviour changes start from a failing focused test (agent rule 15). The bench is run only when the user asks (agent rule 16), also where a step below says "bench".
- Every config value below is [Draft]: it changes only in Task 7, with the user's approval.
- **[User 12-22]** National custody (spec 5.1b). The state never spends, lends or takes custody coins, and X3 has no custody source (4a F2, D1). Custody moves only by journal transfers its holder's rule asks for; no coin is created. Coin credibility and fiscal credit read nothing of custody. Debt to the national bank is netted for the count only (E5). The groups' custody moves and the week's count run inside 4a's `npc_deposits`, before it places time deposits, and read last week's `behind_now`.
- One commit per package, by path (`git commit -- <paths>`), with the co-author trailer. No push without Antigravity's review and the user's yes.
- Reports: `.superpowers/sdd/plan4c/task-N-report.md`. A question for the user goes to the Planner first.

## Review Focus

1. **A row that is wholly hoarded.** A remint calls in 20% of circulating coins; with 0 circulating it calls 0, pays 0 and no count goes negative. Test in Task 3 (`remint_skips_hoarded_coins`).
2. **The player holds a row that is recoined.** The holding moves one for one to the nation's standard row and can still be sold. Test in Task 5 (`players_hoard_follows_the_recoinage`).
3. **The bank cannot pay.** A hoard purchase or sale the trade bank cannot fund is refused whole: no coin moves either way. Test in Task 4 (`refused_trade_moves_nothing`).
4. **A nation at the lowest fineness, still pressed.** It does not debase again and nothing panics. Test in Task 3 (`no_debasement_below_the_floor`).
5. **A continent with no nation.** Quality 1.0, standard row issuer −1, no credibility rows read, no division by zero. Test in Task 2 (`nationless_continent_has_quality_one`).
6. **A nation with nothing counted.** No group may entrust there and the player holds no custody: entrusted share 0, national credibility 0, no division by zero, the spread as Task 1 gives it. Test in Task 1A (`player_alone_adds_nothing`).
7. **A claim left at another nation.** A group's node changes nation: the whole claim goes home and each nation's custody stays the sum of the claims held there. Test in Task 1A (`a_claim_at_another_nation_goes_home`).

---

## File map

| File | Responsibility |
|---|---|
| `engine/fes-sim/src/economy/credibility.rs` (new) | `Credibility` component and its save section |
| `engine/fes-sim/src/economy/credibility_math.rs` (new) | Pure formulas listed in Task 1 and later tasks |
| `engine/fes-sim/src/economy/fiscal_year.rs` (new) | `snapshot_year_end`: the year-end snapshot (V0, V2), called by `finish_turn` |
| `engine/fes-sim/src/economy/emergency.rs` (new) | Emergencies: start, weekly bill, sources of payment (X1–X6) |
| `engine/fes-sim/src/economy/debasement.rs` (new) | Decision (D1), minting at lower fineness (D2), reminting (D3) |
| `engine/fes-sim/src/economy/standard_coin.rs` (new) | Standard coin, quality, premiums (S1–S5) |
| `engine/fes-sim/src/economy/hoards.rs` (new) | Hoard accounts, households' rule, ledger moves (H1–H4, H7) |
| `engine/fes-sim/src/economy/recoinage.rs` (new) | R1–R7 |
| `engine/fes-sim/src/commands/hoard.rs` (new) | The player's two commands (H5) |
| `economy/coinage.rs`, `coinage_system.rs` | Hoarded column, counters, the yearly order D0 |
| `economy/currency.rs` | `update_rates` takes trust (S3b, S4) |
| `agents/credit_system.rs`, `agents/money_ledger.rs` | Bond spread (V5); targets and limits on the path target (T1); the emergency bond sale (X3) |
| `agents/finance_system.rs` | Hoards left out of the published money total (H1) |
| `engine/fes-sim/src/economy/national_credibility.rs` (new) | Groups' custody moves, the weekly count, the yearly figure (E2–E8) |
| `agents/banks.rs`, `agents/private_banks/term.rs`, `agents/bond_desk.rs`, `agents/bank_npc.rs`, `stats/bond_evidence.rs`, `tests/common/banks.rs` | Custody claims per holder and their check; the moves before T8; losses counted per nation (5.1b); the relief of the spread is in `agents/credit_system.rs` (E7) |
| `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs` | Two account kinds |
| `stats/news.rs`, `news_hook.rs`, `news_save.rs`, `web/src/sim/types.ts` | Six article kinds (N1, N2) |
| `views.rs`, `views/publications.rs` | Figures of spec section 6 |
| `engine/fes-sim/tests/credibility_*.rs`, `tests/common/credibility.rs` (new) | Tests named per task |

Config keys (all [Draft]):

| Key | Value | Rule |
|---|---|---|
| `coinage.deep_deficit_permille` | 500 | V0 |
| `credibility.rise_permille` | 20 | V3 |
| `credibility.fall_permille` | 200 | V3 |
| `credibility.bonus_step_permille` | 5 | V4 |
| `credibility.bond_spread_permille` | 100 | V5 |
| `coinage.standard_min_share_permille` | 50 | S1 |
| `coinage.standard_margin_permille` | 50 | S2 |
| `coinage.debase_step_permille` | 100 | D1 |
| `coinage.debase_deficit_years` | 2 | D1 |
| `coinage.min_fineness_permille` | 400 | D1 |
| `coinage.remint_share_permille` | 200 | D3 |
| `hoard.household_permille` | 500 | H2 |
| `hoard.release_years` | 2 | H4 |
| `hoard.fee_permille` | 10 | H5 |
| `hoard.bank_share_permille` | 100 | H5 |
| `hoard.risk_permille` | 100 | H5 |
| `hoard.risk_debt_permille` | 800 | H5 |
| `emergency.chance_permille` | 50 | X1 |
| `emergency.years` | 3 | X1 |
| `emergency.cost_permille` | 300 | X2 |
| `recoin.sound_years` | 2 | R1 |
| `recoin.min_cover_permille` | 250 | R1 |
| `recoin.restored_permille` | 700 | R5 |
| `credibility.debase_fall_permille` | 200 | V2 |
| `emergency.bullion_sale_permille` | 100 | X3a |
| `coinage.debase_emergency_debt_permille` | 500 | D1a |
| `coinage.remint_first_permille` | 500 | D3 |
| `credibility.coin_floor_permille` | 400 | V2 |
| `custody.full_yield_permille` | 80 | E3 |
| `custody.flight_permille` | 250 | E4 |
| `custody.spread_relief_permille` | 500 | E7 |

Shared names:

```rust
// economy/credibility.rs — component key "economy.credibility", version 1
pub struct Credibility {
    // per nation index
    pub base: Vec<i64>, pub bonus: Vec<i64>,   // coin credibility (V1)
    pub fiscal: Vec<i64>,                     // fiscal credit (V1)
    pub fineness: Vec<i32>,            // current minting fineness, permille
    pub deficit_years: Vec<i32>, pub sound_years: Vec<i32>, pub clean_years: Vec<i32>,
    pub recoining: Vec<u8>,
    pub emergency_kind: Vec<u8>,       // 0 none, 1 war, 2 disaster
    pub emergency_weeks_left: Vec<i32>, pub in_emergency_this_week: Vec<u8>,   // the flag is set as each week begins to weeks_left > 0 and holds for the whole week
    pub behind_now: Vec<u8>, pub behind_at_year_end: Vec<u8>,   // written by the credit system each week when it has served the bonds; the year-end copy (V2a)
    pub debased_this_year: Vec<u8>,    // set by `decide` at a new year, read and cleared by `update_credibility` at the next (V2)
    pub year_end_excess: Vec<i64>, pub year_end_target: Vec<i64>, pub year_end_debt_ratio: Vec<i64>, // the snapshot
    pub remint_gain: Vec<i64>, pub recoin_metal: Vec<i64>,   // cumulative, for statistics
    pub national: Vec<i64>, pub custody_share: Vec<i64>,     // 5.1b, Task 1A: national credibility (E5) and the year's custody share (E3)
    pub last_net_yield: Vec<i64>, pub last_loss_rate: Vec<i64>,   // what that custody share was fixed from (E3); Task 6 shows them
    pub entrusted_sum: Vec<i64>, pub entrusted_weeks: Vec<i32>, pub term_written_off: Vec<i64>, pub term_principal_sum: Vec<i64>,   // the year's sums, cleared at the new year; Task 1A adds the section 6 sums beside them
    // per continent
    pub standard_issuer: Vec<i32>, pub standard_fineness: Vec<i32>,
    pub quality: Vec<i64>,
    pub trust: Vec<i64>,                // S3b, for exchange rates
    pub risk_markup: Vec<u8>,          // H5, fixed for the year
    pub start_supply: Vec<i64>, pub standard_minted: Vec<i64>, pub extra_pieces: Vec<i64>,
}
impl Credibility { pub fn coin(&self, nation: usize) -> i64; /* base + bonus */ }

// stats/account.rs — wire tags 21 and 22, in this order
Account::HouseholdHoard(i32 /*node*/)
Account::PlayerHoard(i32 /*continent*/)
// both Sector::S14

// economy/coinage.rs
pub ledger_hoarded: Vec<i64>   // per ledger row; circulating = ledger_coins − ledger_hoarded. Added in Task 2 with every entry 0; Task 4 moves coins in and out
```

---

### Task 0: Fix the base and record the baseline

> **[User 12-14]** Package C1, with Tasks 1 and 2. Step 3 extends the example but runs nothing: the report run of milestone M2, on the merged tree, is the baseline.
>
> **[Planner 12-22; approved by the user 12-22]** Task 1A is built in this package too, after Task 1 (execution file, C1).

**Goal:** Know the exact commit this plan starts from and how each nation's money and budget stand there. Done when the base commit, the baseline failure list and the baseline report (with zero columns for what 4c adds) are written down.

**Files:**
- Create: `.superpowers/sdd/plan4c/baseline.md`, `engine/fes-sim/tests/common/credibility.rs`
- Modify: `engine/fes-sim/examples/coinage_report.rs`

**Interfaces:**
- Produces: `coinage_report` gains, per nation and year: wallet excess at the year's end, state bonds ÷ limit, deficit years in a row (computed in the example from existing state). Columns added in Task 6 print 0 for now.

- [ ] **Step 1:** Confirm with the Planner the commit where Plan 4m is finished. Create branch `claude/plan4c-impl` (`codex/` if Codex builds); write the commit id at the top of `baseline.md`.
- [ ] **Step 2:** Check against that commit and write into `baseline.md`: `state_room` and `service_bond` in `agents/credit_system.rs`; `state_excess` in `agents/money_ledger.rs`; `update_rates` in `economy/currency.rs`; `MoneyTotals::recompute` in `agents/finance_system.rs`; the households' keep-weeks rule (`bond_keep_weeks`); `Article` and `ArticleKind` in `stats/news.rs`; 4b's `Coinage`, `CoinageSystem`, `coin_value`; 4m's `offer_bullion_lots`, `withdraw_bullion_lots`, `consign_sovereign`, `Coinage::sale_proceeds`, `treasure::offer`, `treasure::take_back` and `purchases_suspended`. If one is gone, stop and report to the Planner. Also 4m's `quote_open_where`, `settle_sovereign_sales`, `nation_sale_paid`, `pin_production`, `stage_output` and the mirror rule of `Coinage::offered`. 4m's offer and withdrawal take the context (`&mut SimContext`), and its queue of sovereign fills is empty between turns and not saved. For Task 1A also: `BankState::validate_custody` and the section version of `BankState`; `depositors` and `group_buys` in `agents/bond_desk.rs`; `npc_deposits`, `lose`, `advertised_rate`, `best_bank` and `TermDeposits::held` in `agents/private_banks/term.rs`; `LoanTable` and `NpcLoanTable`; and how the stock market package left the player's custody (`MAIN_NATIONAL`). For Task 1A also: `group_buys` (private today) in `agents/bond_desk.rs`; the early return of `npc_deposits`; `validate_custody` and the version test of `write` in `agents/banks.rs`; `service_npc_into` in `agents/bank_npc.rs`; the deposit and custody evidence in `stats/bond_evidence.rs`; `assert_full_reserve` in `tests/common/banks.rs`.
- [ ] **Step 3:** Extend the example; run it on seeds 1, 2, 3 for 30 years and the gates; paste the tables into `baseline.md`. State how many nation-years are deficit years and how many meet D1's condition before any 4c rule exists.
- [ ] **Step 4:** Commit.

### Task 1: Credibility, the value function and the bond spread

**Goal:** Give each nation two reputations that move for different reasons: coin credibility from its fineness record, fiscal credit from debt, deficits and missed payments. Done when fiscal credit moves by yearly steps toward its target, coin credibility follows the debasement record, a coin is worth its metal (fineness ratio with the clean-record bonus), the bond spread comes from fiscal credit alone, and a nation's targets are measured on the path target.

Spec: V0–V6, V2a, T1.

**Files:**
- Create: `economy/credibility.rs`, `economy/credibility_math.rs`, `economy/fiscal_year.rs`
- Modify: `economy/mod.rs`, `economy/coinage.rs` (`coin_value`), `economy/coinage_system.rs`, `agents/credit_system.rs`, system registration, config files
- Test: `tests/credibility_math.rs`, `tests/credibility_state.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn fiscal_score(debt_ratio: i64, deficit_years: i32, behind: bool) -> i64;   // permille. 0 when behind (V2a); else 1000 − min(debt_ratio, 1000) / 2 − min(deficit_years, 4) × 125, the halving rounded down on its own (901 → 450)
pub fn step_coin_base(base: i64, debased: bool, rise: i64, fall: i64, floor: i64) -> i64; // spec V2: − fall after a debasement (not below floor), else + rise (not above 1000)
pub fn step_base(base: i64, target: i64, rise: i64, fall: i64) -> i64;         // fiscal credit only (V3): toward target, capped each way
pub fn bond_spread(fiscal: i64, spread: i64) -> i64;                         // (1000 − fiscal).max(0) × spread / 1000, permille of yearly rate
pub fn weekly_spread(face: i64, spread: i64) -> i64;                           // V5: face × spread / 52_000, multiplied in i128 and rounded down once
// coinage.rs — replaces 4b's constant
pub fn coin_value(credibility: &Credibility, issuer: i32, fineness: i32, standard: i32) -> i64; // permille: fineness × (1000 + the issuer's bonus) / standard; issuer −1 → fineness × 1000 / standard. The base is not in it. 4b's callers take the permille.
// fiscal_year.rs — called at the end of `finish_turn` in the year's last week, after the last wallet movement of the week
pub(crate) fn snapshot_year_end(ctx: &mut SimContext);
// credibility.rs
pub fn update_credibility(world: &mut WorldState, config: &SimulationConfig);   // V3, V4; the step of the yearly order D0 after the emergency draw
```

- The snapshot stores the wallet's excess and target and the debt ratio (face of the nation's state bonds ÷ its limit, 0 when the limit is 0). `update_credibility` raises `deficit_years` when `year_end_excess < 0`, else sets it to 0 and raises `sound_years`.
- T1: `state_excess` (wallet target), `state_room` (debt limit) and the bill floor read `Coinage::path_target[continent]` where they read `coin_supply[continent]` today. `state_behind` is private scratch of the credit system today, rebuilt every week: the credit system now also writes it to `Credibility::behind_now` when it has served the bonds. `snapshot_year_end` runs after the credit system and copies it to `behind_at_year_end`. V2a sets the fiscal score to 0 and leaves coin credibility and the bonus alone.
- The coin base's floor is `credibility.coin_floor_permille` (400), a number of its own (spec V2). `update_credibility` raises the base only when `debased_this_year` is 0, then clears the flag; `decide` (Task 3) sets it and applies the fall. The flag is state of this task: until Task 3 exists the tests set it by hand.
- `service_bond` keeps today's accrual for every row and adds the spread on its own for state bond rows: + `weekly_spread(face, bond_spread(fiscal credit of the issuer, ..))`. Task 1A puts the relief of E7 on that spread.

- [ ] **Step 1: Write the failing pure tests** (`tests/credibility_math.rs`)

```rust
#[test] fn sound_nation_scores_one()        { assert_eq!(fiscal_score(0, 0, false), 1000); }
#[test] fn worst_nation_scores_zero()       { assert_eq!(fiscal_score(1000, 4, false), 0); }
#[test] fn score_mixes_debt_and_deficits()  { assert_eq!(fiscal_score(900, 2, false), 300); assert_eq!(fiscal_score(901, 0, false), 550); }
#[test] fn deficits_beyond_four_count_as_four() { assert_eq!(fiscal_score(0, 9, false), 500); }
#[test] fn a_nation_behind_scores_zero()    { assert_eq!(fiscal_score(0, 0, true), 0); }
#[test] fn coin_base_follows_the_record() {
    let (r, f) = (20, 200);
    assert_eq!(step_coin_base(1000, true, r, f, 400), 800);
    assert_eq!(step_coin_base(800, false, r, f, 400), 820);
    assert_eq!(step_coin_base(500, true, r, f, 400), 400);
    assert_eq!(step_coin_base(400, true, r, f, 400), 400);
    assert_eq!(step_coin_base(990, false, r, f, 400), 1000);
}
#[test] fn base_falls_fast()                { assert_eq!(step_base(1000, 270, 20, 200), 800); }
#[test] fn base_rises_slowly()              { assert_eq!(step_base(500, 1000, 20, 200), 520); }
#[test] fn base_stops_at_the_target()       { assert_eq!(step_base(990, 1000, 20, 200), 1000); }
#[test] fn spread_is_five_points_at_half()  { assert_eq!(bond_spread(500, 100), 50); }
#[test] fn full_credit_pays_no_spread()     { assert_eq!(bond_spread(1000, 100), 0); }
#[test] fn weekly_spread_rounds_down_once()  { assert_eq!(weekly_spread(5200, 50), 5); assert_eq!(weekly_spread(1040, 50), 1); assert_eq!(weekly_spread(1039, 50), 0); }
```

- [x] **Step 2** (done on `claude/plan4-prep`)**:** `cargo test -p fes-sim --all-features --test integration credibility_math::` passes with `credibility_math.rs` in place.
- [ ] **Step 3: Write the failing world tests** (`tests/credibility_state.rs`)

```rust
#[test] fn every_nation_starts_fully_credible()                 // base 1.0, bonus 0, fiscal credit 1.0, fineness 1000
#[test] fn snapshot_is_taken_before_the_new_years_mint()        // wallet set to target − 10 in the last week: deficit_years == 1 after the new year even though the mint then fills the wallet
#[test] fn deficit_run_resets_on_a_sound_year()
#[test] fn clean_years_earn_the_bonus_up_to_a_tenth()           // 30 sound years: bonus == min(30 × 5‰, 100‰)
#[test] fn coin_value_is_its_metal_with_the_clean_bonus()       // fineness 900, bonus 0.05 → 0.945; setting the base to 0.5 changes nothing
#[test] fn bond_interest_carries_the_spread()                   // face 5200, fiscal credit 0.5: weekly accrual 9 (4% + 5 points)
#[test] fn company_bonds_carry_no_spread()
#[test] fn targets_follow_the_path_not_the_supply()             // coin_supply raised by 10% in set-up, path unchanged: state_excess and state_room of every nation unchanged
#[test] fn missed_payment_zeroes_the_fiscal_score()             // behind_now set in the year's last week, bonus 0.05 before: fiscal credit falls by 0.2; the coin base is unchanged and the bonus takes its usual step (50 → 55), no more and no less
#[test] fn coin_base_does_not_rise_in_a_year_that_began_with_a_debasement()   // the flag and a base of 800 set by hand at new year 1: at new year 2 still 800 and the flag cleared; at new year 3 820
#[test] fn coin_base_never_goes_under_its_floor()               // step_coin_base five times with debased set: 800, 600, 400, 400, 400; with `credibility.coin_floor_permille` 300: 800, 600, 400, 300, 300
#[test] fn debt_alone_leaves_the_coin_at_full_value()            // debt ratio 1.0, 4 deficit years, fineness 1000, the bonus held at 0 by the fixture: coin credibility 1.0, coin_value 1.0, fiscal credit below 1
#[test] fn debasement_alone_leaves_the_spread_at_zero()          // fineness 900, no debt, no deficit: fiscal credit 1.0, weekly accrual at the plain 4%
#[test] fn coin_value_test_of_4b_is_rewritten()                  // 4b's `every_coin_is_worth_one_unit` now reads: coin_value(&credibility, i, 1000, 1000) == 1000 for every issuer with bonus 0
#[test] fn credibility_is_saved_and_loaded()
```

- [ ] **Step 4:** Run; fail. Implement the component, the year-end system, `update_credibility`, the spread. Gates, bench, report. Commit.

### Task 1A: National credibility from national custody

> **[Planner 12-22; approved by the user 12-22]** Package C1, after Task 1 and before Task 2 (spec section 8, step 1a). It changes built 4a code (4a D3, the custody check) and builds on the stock market package, which comes before C1 (execution file section 12) and gives the player's company a dealing account at the national bank (`MAIN_NATIONAL`). Where the execution file places this task otherwise, that file holds.
>
> **[Review 12-22]** Revised after the Antigravity review of 2026-12-22 (its findings 11 to 13, 21 to 25, 32 and 33; the report is `.superpowers/sdd/unified-stock-market/agy-plan-review.md`, not tracked). Two of the changes are rules, both the Planner's: debt is taken off the custody counted only, the placeable money being counted in full (spec E5; approved by the user later on 12-22), and a group that is short takes out the larger of what it is short and what the other rules take out (spec E4; approved by the user later on 12-22). The user approved the Planner's other items of this task that day as well; they are marked **[Approved 12-22]** below.

**Goal:** Let private collective actors entrust coins to their national bank, and read the nation's credibility from what they entrust. Done when NPC groups move custody toward a yearly custody share, the weekly entrusted share is counted with debt to the national bank netted and the player capped, its yearly average is national credibility, and that figure lowers the bond spread.

Spec: 5.1b (E1–E9), D0, V5.

**Files:**
- Create: `economy/national_credibility.rs`
- Modify: `agents/banks.rs` (`BankState` claims, `validate_custody`, save), `agents/private_banks/term.rs` (`npc_deposits`, `lose`), `agents/bond_desk.rs` (`group_buys` becomes `pub(crate)`), `agents/bank_npc.rs` (the set-off of E8a), `stats/bond_evidence.rs` (group claims in the evidence), `economy/credibility.rs`, `economy/credibility_math.rs`, `economy/coinage_system.rs` (the D0 step), `agents/credit_system.rs` (the relief), config files, `tests/common/banks.rs` (`assert_full_reserve`), the three 4a tests named below
- Test: `tests/credibility_math.rs`, `tests/credibility_custody.rs`

**Interfaces:**
- Consumes: Task 1's `bond_spread`, `weekly_spread`, `Credibility::behind_now`, `update_credibility`; 4a's `depositors` and `group_buys` (`agents/bond_desk.rs`), `npc_deposits`, `lose`, `advertised_rate`, `best_bank`, `TermDeposits::held` (`agents/private_banks/term.rs`), `LoanTable`, `NpcLoanTable`, `LenderId::national`; `service_npc_into`, `reduce_loan` and `NpcRepaid` (`agents/bank_npc.rs`).
- Produces:

```rust
// credibility_math.rs: whole permille, one division each, rounded down
pub fn loss_rate(written_off: i64, average_principal: i64) -> i64;      // written_off × 1000 / average_principal; 0 when average_principal <= 0
pub fn custody_share(best_rate: i64, loss_rate: i64, full_yield: i64) -> i64; // E3: net = (best_rate − loss_rate) clamped to 0..=full_yield; (full_yield − net) × 1000 / full_yield
pub fn custody_target(share: i64, placeable: i64) -> i64;                // E4: share × placeable / 1000
pub fn custody_move(custody: i64, target: i64, placing: i64, short: i64, behind: bool, flight: i64) -> i64;
//   E4; > 0 pays in, < 0 takes out. out = custody × flight / 1000 when behind, at least 1 while custody > 0 [Approved 12-22];
//   else (custody − target).max(0). With short > 0, out = max(out, min(short, custody)) [Approved 12-22]. out > 0 → −out;
//   else 0 when short > 0 (a short group pays nothing in); else min(target − custody, placing)
pub fn counted(custody: i64, placeable: i64, debt: i64) -> (i64, i64);   // E5: ((custody − debt).max(0), placeable); the placeable money is counted in full
pub fn player_part(custody: i64, debt: i64, cap: i64) -> i64;           // E6: min((custody − debt).max(0), cap.max(0)); added to custody and placeable alike
pub fn entrusted_share(custody: i64, placeable: i64) -> i64;             // E5: custody × 1000 / placeable, at most 1000; 0 when placeable <= 0
pub fn yearly_average(sum: i64, weeks: i32) -> i64;                      // sum / weeks; 0 when weeks <= 0
pub fn relieved_spread(spread: i64, national: i64, relief: i64) -> i64;  // E7: spread × (1_000_000 − national × relief) / 1_000_000
// national_credibility.rs
pub fn move_custody(world: &mut WorldState, config: &SimulationConfig, placing: &[(Account, i32, i64)]) -> Vec<i64>;
//   E2, E4, weekly, for every group that may entrust or holds a claim; `placing` is what `depositors` gave before the move (0 for a group it left out); returns what each group paid in, by group index
pub fn count_entrusted(world: &mut WorldState, config: &SimulationConfig);   // E5, E6, weekly after the moves: each nation's entrusted share and the sums of spec section 6
pub fn update_national_credibility(world: &mut WorldState, config: &SimulationConfig);   // E5, E3, E8: the D0 step right after `update_credibility`
pub fn group_debt(world: &WorldState, group: usize, nation: i32) -> i64;   // E5 [Approved 12-22]: Σ (balance − interest) of the `NpcLoanTable` rows lent by `LenderId::national(nation)` to the group's facilities and merchant rows
pub fn player_debt(world: &WorldState, nation: i32) -> i64;               // Σ (balance − interest) of the `LoanTable` rows lent by that national bank
// tests/common/banks.rs (existing; it asserted national_custody == player_deposit)
pub fn assert_full_reserve(sim: &Simulation, what: &str);     // per nation now: national_custody == player_deposit + Σ the group claims held there
```

- Claims (E2, spec section 9): `BankState` gains, per group index, `group_custody: Vec<i64>` and `group_custody_nation: Vec<i32>` (−1 with no claim), saved as section version 7. A save of version 6 or older loads with no group claim: both columns are filled at the group table's length, with 0 and −1. A state with no custody of any kind still writes the version it writes today; the custody column is written for `version >= 6` (today `== 6`, `banks.rs:196`) and the claim columns for version 7. The columns follow the group table's length; a group added later starts with no claim. `validate_custody` refuses: a negative claim or a negative `player_deposit`; claim columns whose length is not the group table's; a claim above 0 whose nation is not a nation index, or a claim of 0 whose nation is not −1; and a nation whose custody is not `player_deposit` plus the group claims held there **[Review 12-22]**. `stats/bond_evidence.rs:244-248` adds the group claims held at a nation to both of its figures, DEPOSITS and CUSTODY, so the two stay equal as today **[Approved 12-22]**.
- Who may entrust (E2): a group for which `group_buys` holds and whose kind is not `KIND_STATE_ENTERPRISE`, `KIND_POSTAL_BANK` or `KIND_TRADE_BANK`. Its nation is the one `depositors` gives it (`node_float` of its node). **[Approved 12-22]** A group whose claim is at another nation takes the whole claim out that week and pays in nowhere until it is empty. A group that holds a claim and may no longer entrust (it blocks new business, or its kind changed) takes the whole claim out that week **[Approved 12-22]**.
- The weekly move runs at the head of `npc_deposits`, before its early return for a config without 52-week deposits (`term.rs:640`): `depositors` first, then `move_custody`, then `count_entrusted`; only then, where 52-week deposits exist, each depositor's time deposit is its amount less what it paid in. `move_custody` visits every group that may entrust or holds a claim, not only those `depositors` lists: it leaves out a group with no spare money, and such a group may still have to take custody out; a group it does not list has placing 0 **[Review 12-22]**. For a group: placing = its amount from `depositors`; spare = (cash − `bond_group_keep_times` × start cash).max(0); short = (keep − cash).max(0); placeable = claim + `TermDeposits::held` at both of the nation's banks + spare; target = `custody_target(custody_share, placeable)`, 0 while behind; behind = last week's `Credibility::behind_now`, as Task 2A's room reads it. Each move is a journal transfer between `Account::Group(g)` and `Account::NationalCustody(nation)` with the transfer kinds of the player's custody deposit and withdrawal. Coins a group takes out reach its cash after `depositors` has run, so they are placed from the next week on **[Approved 12-22]**.
- The count (E5, E6): per nation, over the groups that may entrust, `counted(claim, placeable, group_debt(..))`; the player's company adds `player_part(player_deposit, player_debt(..), cap)` to both sums, where cap = the largest placeable money of a group of that nation that may entrust, 0 with none. The week's `entrusted_share` is added to `entrusted_sum` and `entrusted_weeks` rises by 1.
- Losses (E3): `lose` adds the principal written off to its nation's `term_written_off`; `count_entrusted` adds the principal held at the nation's two banks to `term_principal_sum`, so the year's average principal is `yearly_average(term_principal_sum, entrusted_weeks)`.
- The new year (E8): `update_national_credibility` sets `national = yearly_average(entrusted_sum, entrusted_weeks)`, then `custody_share = custody_share(best, loss_rate(..), full_yield)` with best = `advertised_rate(best_bank(nation, 52), 52)` as whole permille by `mul_int(1000)`, which rounds: a floor reads an advertised 40‰ as 39 and gives a share of 512 for 500 **[Review 12-22]**; it keeps the net yield and the loss rate it used in `last_net_yield` and `last_loss_rate`, then clears the year's sums. National credibility starts at 0 (E5). **[Approved 12-22]** The custody share of the first year is 0: nothing has been measured yet.
- The spread (E7): `service_bond` adds for state bond rows `weekly_spread(face, relieved_spread(bond_spread(fiscal, ..), national, ..))`; with national credibility 0 this is Task 1's figure.
- `Credibility` gains, per nation: `national`, `custody_share`, `entrusted_sum`, `entrusted_weeks`, `term_written_off`, `term_principal_sum`, `last_net_yield`, `last_loss_rate`, and the weekly sums spec section 6 shows (group custody counted, player custody counted, placeable money counted, player custody cut by the cap, debt netted, weeks behind) with last year's figures. The section version stays 1 (Task 6).
- The config loader refuses `custody.full_yield_permille` under 1, `custody.flight_permille` outside 1 to 1000 and `custody.spread_relief_permille` outside 0 to 1000: a negative relief would raise a spread, against E7 **[Review 12-22]**.
- Set-off (E8a) **[Approved 12-22]**: in `service_npc_into` (`bank_npc.rs:163-206`), where a row lent by `LenderId::national(nation)` has passed `loan_grace_weeks` and before the cargo or the facility is seized. With g the group of the borrowing facility or merchant row: if `g >= 0` and `group_custody_nation[g] == nation`, take = min(`group_custody[g]`, the balance owed). `take` moves from `Account::NationalCustody(nation)` to `Account::BankReserve(nation)` with `TransferKind::CollateralSeizure`; the claim falls by it and its nation goes back to −1 at 0; the loan is paid down as by a payment of that week, with `repaid.add(world, nation, take)` and `reduce_loan::<NpcLoanTable>(world, config, l, take)`, which splits interest and principal by `owed(l).part` as any payment; a row paid off is removed with `remove_row_swap_back` and nothing is seized. Today's seizure follows only if a balance is left. A private lender's loan takes no claim, and a claim held at another nation is not taken **[Review 12-22]**.
- 4a tests rewritten here and listed in the report: `custody_coins_equal_deposit_every_turn` (the sum of the claims), `a_save_whose_custody_is_not_the_deposit_is_refused` (not the claims), `state_spending_cannot_touch_custody` (a group's claim too). `assert_full_reserve` in `tests/common/banks.rs` changes with them (the helper above), so every test that calls it checks the claims too; no second helper is added **[Review 12-22]**.

- [ ] **Step 1: Write the failing pure tests** (`tests/credibility_math.rs`)

```rust
#[test] fn custody_share_examples() {
    assert_eq!(custody_share(40, 0, 80), 500);   assert_eq!(custody_share(30, 0, 80), 625);
    assert_eq!(custody_share(80, 0, 80), 0);     assert_eq!(custody_share(120, 0, 80), 0);
    assert_eq!(custody_share(40, 40, 80), 1000); assert_eq!(custody_share(40, 90, 80), 1000);
    assert_eq!(custody_share(1, 0, 80), 987);
}
#[test] fn loss_rate_examples()       { assert_eq!(loss_rate(50, 1000), 50); assert_eq!(loss_rate(2, 3000), 0); assert_eq!(loss_rate(10, 0), 0); }
#[test] fn custody_target_examples()  { assert_eq!(custody_target(500, 1001), 500); assert_eq!(custody_target(0, 1000), 0); }
#[test] fn custody_move_examples() {
    assert_eq!(custody_move(0, 500, 100, 0, false, 250), 100);     // pays in at the pace of T8
    assert_eq!(custody_move(450, 500, 100, 0, false, 250), 50);    // the rest of the 100 goes to time deposits
    assert_eq!(custody_move(700, 500, 100, 0, false, 250), -200);  // over the target: out at once
    assert_eq!(custody_move(1000, 0, 100, 0, true, 250), -250);    // behind: flight
    assert_eq!(custody_move(3, 0, 0, 0, true, 250), -1);           // at least 1 while custody is left
    assert_eq!(custody_move(700, 900, 100, 30, false, 250), -30);  // short of its keep level: out first
    assert_eq!(custody_move(20, 900, 0, 30, false, 250), -20);
    assert_eq!(custody_move(1000, 0, 0, 1, true, 250), -250);      // short by 1 while behind: the flight still runs
    assert_eq!(custody_move(700, 500, 0, 30, false, 250), -200);   // short and over the target: the larger comes out
    assert_eq!(custody_move(0, 0, 0, 0, true, 250), 0);
}
#[test] fn netting_examples()         { assert_eq!(counted(300, 1000, 100), (200, 1000)); assert_eq!(counted(300, 1000, 500), (0, 1000)); assert_eq!(counted(300, 1000, 0), (300, 1000)); }
#[test] fn player_part_examples()     { assert_eq!(player_part(5000, 0, 800), 800); assert_eq!(player_part(5000, 4500, 800), 500); assert_eq!(player_part(300, 0, 0), 0); assert_eq!(player_part(100, 300, 800), 0); }
#[test] fn entrusted_share_examples() { assert_eq!(entrusted_share(250, 1000), 250); assert_eq!(entrusted_share(1, 3), 333); assert_eq!(entrusted_share(0, 0), 0); }
#[test] fn one_week_is_a_52nd()       { assert_eq!(yearly_average(1000, 52), 19); assert_eq!(yearly_average(0, 0), 0); }
#[test] fn large_sums_do_not_overflow() {
    assert_eq!(custody_target(1000, i64::MAX / 2), i64::MAX / 2);  assert_eq!(entrusted_share(i64::MAX / 2, i64::MAX / 2), 1000);
    assert_eq!(relieved_spread(i64::MAX / 2, 1000, 500), i64::MAX / 4);
}
#[test] fn relief_examples() {
    assert_eq!(relieved_spread(50, 400, 500), 40);  assert_eq!(relieved_spread(50, 1000, 500), 25);
    assert_eq!(relieved_spread(50, 0, 500), 50);    assert_eq!(relieved_spread(0, 1000, 500), 0);
    assert_eq!(relieved_spread(50, 1000, 1000), 0);
}
```

- [ ] **Step 2:** Run `cargo test -p fes-sim --all-features --test integration credibility_math::`; it fails to compile. Add the nine functions; it passes.
- [ ] **Step 3: Write the failing world tests** (`tests/credibility_custody.rs`)

```rust
#[test] fn custody_starts_empty_and_the_figure_at_zero()      // turn 0: no group claim, national 0, custody share 0 through the first year; every spread is Task 1's
#[test] fn custody_is_the_sum_of_its_holders_claims()        // 2 years with custody shares set by hand: assert_full_reserve every turn
#[test] fn group_pays_in_at_the_pace_of_its_placing()         // share 500 set by hand, a group placing 100 a week with no claim and no time deposit: +100 to custody and 0 to time deposits that week; in the week it reaches the target the rest of the 100 goes to time deposits
#[test] fn group_over_its_target_takes_out_at_once()           // claim 700, target 500: −200 in one week
#[test] fn a_short_group_takes_custody_back_first()            // cash 30 under its keep level, a claim of 700 under its target: 30 comes out and nothing else moves that week; with the claim 200 over its target, 200 comes out
#[test] fn loss_raises_the_custody_share_next_year()           // best 52-week rate 40‰; a write-off of 5% of the average principal in year 1: share 1000 in year 2 against 500 with no loss, and coins move into custody in year 2
#[test] fn arrears_drain_custody_at_the_flight_pace()          // behind_now set from one week on: a claim of 1000 is 750, 563, 423 in the next three weeks; nothing is paid in while it stays set
#[test] fn arrears_lower_the_years_figure()                    // the same world with and without a missed payment in week 10: the next year's national credibility is lower with it
#[test] fn debasement_leaves_the_custody_share_alone()         // fineness 900 set at the new year, rates and losses unchanged: the same custody share as without
#[test] fn borrowed_custody_adds_nothing()                     // a group's facility owes the national bank a principal of 300 and the group pays 300 of its spare money into custody, in a nation where another group holds custody: the week's entrusted share is unchanged (the placeable money is counted in full); the same for the player's company with a loan of 300 from that national bank
#[test] fn a_player_spike_moves_the_year_by_one_capped_week()  // ten times the largest group's placeable money paid in in week 51 and taken out in week 1: the next year's figure exceeds the one without it by at most (that week's share with the cap − without) / 52, rounded up
#[test] fn the_player_never_lowers_the_figure()                // a player's company with large placeable money and no custody: the figure equals the groups' alone
#[test] fn player_alone_adds_nothing()                         // a nation with no group that may entrust: entrusted share 0 whatever the player holds (the cap is 0)
#[test] fn full_national_credibility_halves_the_spread()       // face 5200, fiscal credit 0.5, national 1.0: weekly accrual 6 (4 + weekly_spread(5200, 25) = 2) against 9 at national 0
#[test] fn coin_and_fiscal_credibility_read_no_custody()       // two worlds that differ only in claims moved by hand: coin credibility, bonus, fiscal score and fiscal credit equal at the next new year
#[test] fn an_overdue_national_loan_takes_the_groups_claim_first() // a facility owes the national bank 300 past its grace and its group holds a claim of 500: the claim is 200, the wallet rose by 300, the loan row is gone and the facility is not seized; with a claim of 100: the claim is 0, the loan is 200 and the facility is seized as today; a private bank's overdue loan leaves the claim alone; the same for a merchant row of the group, whose cargo is not seized; a claim the group holds at another nation is left alone
#[test] fn a_claim_at_another_nation_goes_home()               // the group's node changes nation: the whole claim comes out that week; nothing is paid in at the new nation until it is empty
#[test] fn the_spread_uses_the_new_figure_from_week_one()      // D0: the first week's bond interest uses the figure taken at that new year
#[test] fn claims_are_saved_and_loaded()                       // a run resumed from a save between turns equals the unbroken one; a version 6 save loads with no group claim
#[test] fn every_group_is_visited_each_week()                  // a group with a claim over its target and no spare money, which `depositors` leaves out: the difference comes out that week; the same in a config without 52-week deposits
#[test] fn a_group_that_may_no_longer_entrust_takes_its_claim_out() // `blocks_new_business` set on a group with a claim: the whole claim comes out that week
#[test] fn a_save_with_a_bad_claim_is_refused()                // a negative claim, a claim at a nation index out of range, a negative player deposit, claim columns shorter than the group table: each fails to load
#[test] fn custody_config_out_of_range_is_refused()            // full yield 0, flight 0 and 1001, relief −1 and 1001: each fails to load
```

- [ ] **Step 4:** Run; fail. Implement the claims, the move, the count, the yearly step, the relief and the set-off; rewrite the three 4a tests. Gates, report. Commit with the package.

### Task 2: Standard coin, quality and the exchange rate

**Goal:** Name each continent's standard coin, measure how good its money is, and let lost trust show in the exchange rate. Done when the standard coin, quality and trust are fixed once a year, and exchange rates use the price index over trust with fineness left out.

Spec: S1–S5, S3b.

**Files:**
- Create: `economy/standard_coin.rs`
- Modify: `economy/currency.rs`, `economy/currency_system.rs`, `economy/coinage.rs` (the `ledger_hoarded` column, all 0), `economy/coinage_system.rs`, `economy/credibility_math.rs`
- Test: `tests/credibility_standard.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn quality(rows: &[(i64 /*circulating*/, i64 /*fineness ratio, bonus left out*/)]) -> i64;   // weighted average; 1000 when no coins circulate
pub fn premium(value: i64, quality: i64) -> i64;                          // (value × 1000 / quality).max(1000)
// standard_coin.rs
pub fn refresh_standard(world: &mut WorldState, config: &SimulationConfig); // S1, S2, S3, S3b and the risk mark-up flag of H5; last minting step of the year (S3a); publishes StandardCoinChanged
pub struct StandardCoinChanged { pub continent: i32, pub issuer: i32, pub fineness: i32, pub year: i32 }
// currency.rs
pub fn trust(rows: &[(i64 /*circulating*/, i64 /*issuer's coin credibility*/)]) -> i64;   // credibility_math.rs; weighted average, capped at 1000; 1000 when no coins circulate
pub fn update_rates(state: &mut CurrencyState, trust: &[i64]);          // effective index = price_index × 1000 / trust, on raw values in i128; rate = average(effective) / effective. trust is never under `credibility.coin_floor_permille`, and the config loader refuses a floor under 1, so trust adds no division by zero; a price index of 0 is handled as today's code handles it. The trait, the initialiser and the call in `economy/currency_system.rs` take the same argument. Trust fixed at a new year is used from the next update of the rates
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn quality_is_the_weighted_value()          { /* (600, 1.0), (400, 0.72) → 0.888 */ }
#[test] fn empty_circulation_has_quality_one()
#[test] fn quality_leaves_the_bonus_out()            // every row at standard fineness, one issuer with bonus 0.1: quality 1.0
#[test] fn premium_never_under_one()                { /* value 0.72, quality 0.888 → 1.0; value 1.0, quality 0.9 → 1.111 */ }
#[test] fn standard_starts_at_the_lowest_numbered_nation()
#[test] fn standard_needs_a_minimum_share()         // a row with value 1.1 and 4% of circulating coins is not chosen
#[test] fn standard_changes_only_past_the_margin()  // rival value higher by 40‰: no change; by 60‰: change and event
#[test] fn trust_is_the_weighted_credibility()     { /* (600, 1.0), (400, 0.5) → 0.8; (100, 1.1) → 1.0 */ }
#[test] fn lost_trust_weakens_the_exchange_rate()   // two continents, price index 1.0 both, trust 1.0 and 0.8 → rates 1.125 and 0.9
#[test] fn fineness_alone_does_not_move_the_rate()  // a row at fineness 900 whose issuer has coin credibility 1.0, same coin count: rates unchanged
#[test] fn full_trust_leaves_rates_as_before()      // price indices 1.0 and 2.0, both positive, trust equal on both continents: at 1.0 the raw rates are 98304 and 49152, exactly the pre-4c formula's; at 0.7 each raw rate equals the test's own integer quotient average(effective) / effective, computed with the same rounding as `Fx` division (98304 and 49151)
#[test] fn nationless_continent_has_quality_one()
#[test] fn trust_never_reaches_zero()               // two continents with circulating issuers, every base at its floor and every bonus 0, price indices 1.0 and 3.0: trust is 400 on both, the effective raw indices are 163840 and 491520, their average 327680, the raw rates 131072 and 43690, each equal to the test's own integer quotient. With a bonus of 5 on a base of 400 trust is 405. A price index of 0 gives a rate of 0, as today. The products rate × effective index differ by rounding (327680 and 327675) and are not compared
#[test] fn standard_and_quality_hold_for_the_year() // a row's `ledger_hoarded` changed by hand in mid-year (Task 4 does not exist yet): they do not move
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 2A: Emergency spending

> **[User 12-14]** Package C2 builds Tasks 2A and 3 as one commit.

**Goal:** Create real fiscal need, so that debasement has a cause: wars and disasters whose bills the state must pay. Done when an emergency starts by chance and lasts its years, and each week's bill is paid from excess, then from bonds, then from the wallet, with the rest dropped and recorded, while the nation offers metal ahead of each bill and what it sells reaches the wallet as plain money.

Spec: X1–X6, X3a.

**Files:**
- Create: `economy/emergency.rs`
- Modify: `economy/coinage_system.rs` (the yearly draw), `economy/metal_purchases.rs` (suspension), `agents/credit_system.rs` (the sale), `agents/state_spending.rs` (order), system registration, config files, `tests/common/credibility.rs`
- Test: `tests/credibility_emergency.rs`

**Interfaces:**
- Produces:

```rust
// emergency.rs
pub const EMERGENCY_STREAM: &str = "economy.emergency";
pub fn weekly_bill(target: i64, cost: i64) -> i64;                              // target × cost / 52_000, cost in permille, rounded down once
pub fn split_bill(bill: i64, excess: i64, room: i64, wallet: i64) -> (i64, i64, i64, i64);
//   (from excess, from bonds, from the wallet under target, dropped); excess and room are taken as max(_, 0);
//   excess is the wallet's excess as it stands, coins received for metal and pieces included: they are plain wallet money [User 12-13d];
//   from wallet <= wallet − from excess; the four parts sum to bill
pub fn offer_metal(ctx: &mut SimContext, nation: usize, next_bill: i64);   // X3a, after a week's bill and once at the draw. Worth, at par, V = max(next_bill − excess, 0), where excess is the wallet's spendable excess as it now stands, taken with its sign and with deposits left out: a wallet 40 under its target and a bill of 300 give 340 [User 12-13e]. Units [Proposal]: each metal is capped at `emergency.bullion_sale_permille` of its bullion, rounded down (under 10 units the cap is 0); 4b's `metal_for(V, capped solith, capped argen, pars)` gives the two counts, worth at most V; while they are worth less than V and a capped unit is left, one more unit, of the metal with the lower par first. With V = 340 and caps of (10, 10), (30, 10) and (10, 1) that is (1, 3), (2, 2) and (3, 1), worth 340, 360 and 380. They go out by 4m `offer_bullion_lots`, which returns what the market accepted; a unit it refused stays in bullion. Pieces [User 12-13f]: only when the capped units are worth less than V, `treasure::offer(Holder::Crown(nation), V − their par value)`, by 4m W6 as it stands (plate, then jewellery, the lowest grade first, valued at the market's price, until the value is covered, so at most one piece over). Metal that found no room is not replaced by pieces. Nothing is offered after the last bill, and nothing more in a week once its offer is made
// economy/metal_purchases.rs (Plan 4m): purchases_suspended(world, nation) now returns `in_emergency_this_week`
// Credibility keeps no count of sale coins. The year's receipts are the rise of 4m's `Coinage::sale_proceeds`, read by the view
pub fn draw_emergencies(ctx: &mut SimContext, year: i32);   // X1, at the new year before credibility; publishes EmergencyStarted and makes the first offer for the first bill. Purchases are suspended from the next week's production; the first bill is due the week after the draw
pub fn pay_emergency_bills(ctx: &mut SimContext);                              // X2–X4, weekly for each nation whose flag is set, before the mint's bids and ordinary state spending: 4m `withdraw_bullion_lots` (it settles first) and `treasure::take_back` for what did not sell, the bill, then `offer_metal` for the next bill; with the last bill it publishes EmergencyEnded and offers nothing
pub struct EmergencyStarted { pub nation: i32, pub kind: u8, pub year: i32 }
pub struct EmergencyEnded { pub nation: i32, pub kind: u8, pub year: i32 }
// tests/common/credibility.rs
pub fn start_emergency(sim: &mut Simulation, nation: usize, weeks: i32);       // test set-up: sets kind 1 and weeks_left
```

- The bond part is raised by the call `sell_state_bonds` uses (`raise` into `BankReserve(nation)`); it does not run the service of bonds, which stays with the credit system later in the week. What the offer does not raise falls to the wallet part. Room counts as 0 in a credit crunch and when last week's `Credibility::behind_now` is set: this week's arrears are known only after the bill, and the credit system's own `state_behind` is rebuilt later in the week and is not read here. All three paid parts leave by `transfer_to_nation_town_wages`, and the bill's parts are booked from the transfers really made. The offer is made right after the bill. The week's ordinary spending and the service of bonds come later and may take coins the offer counted on; that part of the next bill then falls to bonds or the wallet, and the offer is not topped up (spec X3a).
- Statistics per nation: bill paid from excess, from bonds, from the wallet, and dropped; coins received for metal and pieces sold; solith, argen and pieces sold (all cumulative).
- Offered bullion is the nation's lots, mirrored in 4m's `Coinage::offered`, apart from `bullion`; title is booked by 4m's `settle_sovereign_sales` and the coins by `nation_sale_paid`. A lot not sold within the week is taken back before the bill and a new offer follows the bill; with the last bill every unsold lot of bullion and of crown pieces is taken back and none is offered. So 4m's metal identity holds at every new year, an emergency running or not.
- `should_debase_in_emergency` (Task 3) is given bullion + offered at par.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn bill_examples()               { assert_eq!(weekly_bill(52_000, 300), 300); }
#[test] fn split_examples() {
    assert_eq!(split_bill(300, 500, 0, 900), (300, 0, 0, 0));
    assert_eq!(split_bill(300, 100, 500, 900), (100, 200, 0, 0));
    assert_eq!(split_bill(300, 250, 500, 900), (250, 50, 0, 0));
    assert_eq!(split_bill(300, 100, 50, 900), (100, 50, 150, 0));
    assert_eq!(split_bill(300, -40, 0, 120), (0, 0, 120, 180));
    assert_eq!(split_bill(300, 0, 500, 250), (0, 300, 0, 0));
    assert_eq!(split_bill(300, 0, 0, 0), (0, 0, 0, 300));
}
#[test] fn rich_nation_pays_from_excess_and_sells_no_bond()
#[test] fn the_state_never_spends_a_groups_claim()             // Task 1A's claims in custody and an emergency bill with the wallet empty: every claim and the coins in custody are unchanged (moved here from Task 1A, which has no emergency bill yet)
#[test] fn bonds_are_sold_before_the_wallet_goes_under_target()   // bullion and crown treasure 0
#[test] fn nation_sells_bullion_before_it_sells_bonds()       // a weekly bill of 300, the wallet at its target, bullion worth 100 bills, the capital's price set to par, market charges 0, a funded buyer that takes every lot in the next week's Markets phase: the draw offers 3 solith; in each of the first 8 weeks of bills the wallet's excess is 300 before the bill, the bill is (300, 0, 0, 0), a new offer of 3 follows it and no state bond is sold; `sold` is 24 and `sale_proceeds` 2,400 after the eighth The fixture pins what could move the excess: solith only, the wallet target fixed, taxes and other receipts 0, no room on the path (nothing is minted), no remint, no other borrowing and no service due. Stocks are read at named instants: after the eighth bill and its offer, bullion is 273 and offered 3.
#[test] fn receipts_are_plain_wallet_money()                  // target and wallet 100, 60 received for a sale, and a bill of 40 put in by the fixture (at this target `weekly_bill` would be 0): the bill is (40, 0, 0, 0) and the wallet stands at 120; the week's ordinary state spending then starts from an excess of 20, as it would for any other 20 coins; no figure of the bill names metal and the year's receipts read 60
#[test] fn no_buyer_sends_the_bill_to_bonds()                 // the same nation with no buyer on the market: every bill is (0, 300, 0, 0) while there is room, the lots come back each week and are offered again, bullion and `sold` are unchanged With 300 solith and 3 on offer: bullion is 297 while the lots stand, 300 right after the withdrawal and 297 after the new offer; bullion + offered is 300 at each.
#[test] fn offer_restores_a_wallet_under_its_target()          // solith only at par 100, bullion ample, next bill 300: with the wallet 40 under its target 4 solith are offered (worth 400, the fewest whole units that cover 340); with an excess of 0 it is 3; with an excess of 300 or more it is 0   [User 12-13e]; with both metals at pars 100 and 80 and caps of (10, 10), (30, 10) and (10, 1) the units for 340 are (1, 3), (2, 2) and (3, 1)
#[test] fn spending_after_the_offer_can_leave_a_bill_short()   // after a bill the excess is 300 and the next bill 300: nothing is offered though 100 solith are held; the fixture then spends 15 as ordinary spending; next week the bill is (285, 15, 0, 0) with room and (285, 0, 15, 0) without, and no second offer was made in between
#[test] fn full_market_does_not_send_pieces()                  // V = 340, 4 solith chosen, room for 2 on the capital's cell, the crown holding plate: 2 are listed (worth 200), 2 stay in bullion, no piece is offered and nothing more that week; with no other coins the next bill takes its missing part from bonds   [User 12-13f]
#[test] fn pieces_cover_only_what_bullion_lacks()               // a wallet 2,000 under its target and a bill of 300 (V = 2,300), 100 solith and 100 argen: 10 and 10 are offered (worth 1,800) and pieces are asked for 500: plate of the lowest grade first, at the market's price, until 500 is covered; with 9 units of each metal no bullion is offered and pieces are asked for 2,300   [User 12-13f]
#[test] fn emergency_drawn_at_the_mint_suspends_purchases_from_the_next_week()   // a draw in a week in which the nation's mine produced and the mint bids later in the same Finance phase: that week's pre-emption stands and the bid is made; from the next week on nothing is taken or bid; the first bill is paid the week after the draw
#[test] fn arrears_block_the_bond_part_from_the_next_week()   // the nation falls behind in week 5's service: week 5's bill could still sell a bond, week 6's bond part is 0; bonds are served once in each of those weeks
#[test] fn bullion_offer_is_capped_at_a_tenth_a_week()        // reserve of 1,000 solith, a bill worth 500 units: 100 offered
#[test] fn crown_pieces_are_offered_when_bullion_is_short()
#[test] fn unsold_metal_returns_to_the_reserve()              // no buyer: bullion and `sold` unchanged a week later
#[test] fn partly_sold_offer_reaches_the_wallet_once()        // 10 units offered, 4 bought: the wallet and `sale_proceeds` + what the seller received for 4, once; 6 back in bullion before the next bill; the bill's four parts sum to the bill
#[test] fn offered_bullion_is_not_minted_or_recoined()        // an offer standing over the new year: the mint and a recoinage use bullion only; 4m's assert_metal_identity at that new year
#[test] fn unsold_lots_return_when_the_emergency_ends()       // bullion and crown pieces on offer in the last week: after the last bill offered is 0, the pieces are back in the crown's stock and nothing new is on the market; the mint's bid later in that week is not made, the next week's is
#[test] fn crown_pieces_sold_reach_the_wallet_once()          // 3 pieces sold: the crown's stock − 3, the wallet + what the seller received for each, no bullion counter moves
#[test] fn offers_and_bills_are_saved_and_loaded()            // saved between turns, the only place a save is taken: before the first fill, after a partial fill, after a bill and its new offer, across the new year, after the emergency's last week, and at the end of the draw week, where the flag differs from weeks_left > 0: each resumed run equals the unbroken one in lots, cost, carry, wallet, sale_proceeds, the flag, journal, 4m's two identities and all four bill parts; 4m's queue is empty in every one of them
#[test] fn nation_in_an_emergency_buys_no_metal()             // no pre-emption, no bid, no standing bid from the week after the draw through the week of the last bill; they resume the week after it
#[test] fn blocked_sale_sends_the_bill_to_the_wallet()        // last week's `behind_now` set: the bonds part is 0
#[test] fn bill_reaches_the_towns_and_conserves_coins()       // towns' wage cash rises by what was paid; assert_conserved
#[test] fn emergency_ends_after_its_weeks_and_publishes_both_events()
#[test] fn no_second_emergency_while_one_lasts()              // also at the new year in whose first week the last bill falls: no draw there, and a draw is possible at the next new year
#[test] fn draws_use_their_own_stream()                       // same seed, emergency.chance 0 vs 50: every other stream's draws identical for the first year
#[test] fn sound_nation_survives_an_emergency_without_debasing()   // full wallet, no debt, 3 years: fineness stays 1000 (uses Task 3 once built; until then asserts deficit_years == 0)
#[test] fn poor_nation_reaches_deficit_years_and_a_rising_debt()  // start_emergency with an empty wallet, no bullion and no crown treasure, and test buyers funded for its bonds: at each of the two year-ends the snapshot shows a deficit, so deficit_years == 2, and the debt ratio of the second snapshot is above that at the start although principal was served every week
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report (with how often an emergency starts in 30 years on seeds 1, 2, 3). Commit.

### Task 3: Debasement and reminting

**Goal:** Let a state in fiscal trouble lower its coin's fineness for extra pieces, at a lasting cost to its coin credibility. Done when a debasement happens only under the conditions of D1 and never below the floor, a share of the old coin is reminted each year into the wallet, and the supply identity holds after every step.

Spec: D0–D8, D1a.

**Files:**
- Create: `economy/debasement.rs`
- Modify: `economy/coinage_system.rs`, `economy/coinage.rs`, `economy/credibility_math.rs`, `tests/common/credibility.rs`
- Test: `tests/credibility_debasement.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn should_debase(deficit_years: i32, debt_ratio: i64, limit_is_zero: bool, last_year_deep: bool, need_years: i32) -> bool;
pub fn should_debase_in_emergency(deficit_years: i32, debt_ratio: i64, bullion_value: i64, weekly_bill: i64, need_debt: i64) -> bool;
//   D1a: deficit_years >= 1 && debt_ratio >= need_debt && bullion_value < weekly_bill; `decide` uses it for a nation whose `in_emergency_this_week` is set, else should_debase. So the new year of the draw is decided by D1 [User 12-13e], and the new year whose first week holds the last bill by D1a
//   deficit_years >= need_years && (debt_ratio >= 900 || (limit_is_zero && last_year_deep))
pub fn extra_pieces(coins: i64, old_fineness: i32, new_fineness: i32) -> i64;   // coins × old / new − coins, rounded down
pub fn metal_budget(share: i64, fineness: i32, standard: i32) -> i64;           // D2: share × fineness / standard, rounded down
pub fn coins_for_metal(metal_value: i64, fineness: i32, standard: i32) -> i64;  // D2: metal_value × standard / fineness, rounded down
// debasement.rs
pub fn decide(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D1, D1a, D7; sets the bonus to 0 (V4) and lowers the coin base at once (V2)
pub fn remint(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D3, D6; 500‰ in the year of a debasement, 200‰ after
pub struct Debased { pub nation: i32, pub old_fineness: i32, pub new_fineness: i32, pub year: i32 }
// tests/common/credibility.rs
pub fn assert_supply_accounts(sim: &Simulation, what: &str);  // D4: supply == start + standard_minted + extra_pieces, per continent
pub fn press_nation(sim: &mut Simulation, nation: usize);     // test set-up for the last week before a new year. The system is not added here: a module under the `testing` feature adds one Finance system when the simulation is built, after the credit system (`LATE + 28`), so that week's snapshot (taken in `finish_turn`) sees what it leaves (the pipeline is `pub(crate)`, and a system id registered twice is refused). `press_nation` only arms it: it sets the pending nation in a test service through `context_mut`, and the system takes it once, in that same week. No command is queued for the next turn. In that system: when no emergency is running it starts one of 3 years (the week's flag is already latched, so the new year's week begins with it set and 156 weeks left); when one is running it leaves it alone, and after the last bill it re-arms without latching the current week again. It takes back the nation's unsold offers, puts all its bullion and the crown's pieces on the market by 4m's own calls, which have no weekly cap, and has a local test buyer with funds, cart room and market room buy them at once at a price above 0, with no other lot in those cells, in batches if its room is short; it settles the queue, moves the proceeds and the rest of the wallet out by journal transfers so that the closing excess is below 0, and sets the state debt to 600‰ of its limit. It sets no counter: `update_credibility` raises `deficit_years` itself. It asserts what D1a will read: a weekly bill above 0, a closing excess below 0, a debt ratio of 600, bullion + offered worth 0, and both of 4m's identities. One call makes D1a true at one new year; a test that needs several calls it before each
```

- `CoinageSystem` runs the yearly steps in the order of D0. 4b's minting adds to `standard_minted`; a nation below standard fineness chooses metal by `metal_for(metal_budget(share, fineness, standard), ..)` and mints `coins_for_metal(par value of the units chosen, fineness, standard)`, never more than its share (D2). 4b's `assert_on_or_under_path` is replaced in the long tests by `assert_supply_accounts` plus "standard minting only into room". The long tests also assert at every mint, per continent and on their own: Δ standard_minted <= max(path target after its step − supply before the mint, 0), and Δ supply == Δ standard_minted + Δ extra_pieces. The cumulative identity alone would accept standard minting over the path.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn extra_pieces_examples()          { assert_eq!(extra_pieces(1000, 1000, 900), 111); assert_eq!(extra_pieces(1000, 900, 800), 125); assert_eq!(extra_pieces(5, 1000, 900), 0); }
#[test] fn debased_share_uses_less_metal()  { assert_eq!(metal_budget(100, 900, 1000), 90); assert_eq!(metal_budget(7, 900, 1000), 6); }
#[test] fn debased_coins_are_backed_by_the_metal_chosen() { assert_eq!(coins_for_metal(90, 900, 1000), 100); assert_eq!(coins_for_metal(80, 900, 1000), 88); assert_eq!(coins_for_metal(0, 900, 1000), 0); assert_eq!(coins_for_metal(100, 1000, 1000), 100); }
#[test] fn debased_mint_issues_only_what_its_metal_backs()   // nation at 900 with a share of 100: holding only solith (par 100) it mints 0 and its bullion is unchanged; holding 1 solith and 1 argen it strikes the argen and mints 88
#[test] fn debase_rule_examples()           // (2, 900, false, false, 2) → true; (1, 1000, ..) → false; (2, 899, false, true, 2) → false; (2, 0, true, true, 2) → true; (2, 0, true, false, 2) → false
#[test] fn emergency_rule_examples()        // (1, 500, 0, 300, 500) → true; (0, 1000, 0, 300, 500) → false; (1, 499, 0, 300, 500) → false; (1, 900, 300, 300, 500) → false; (1, 900, 299, 300, 500) → true
#[test] fn pressed_nation_debases_after_one_deficit_year()   // press_nation: at the first new year fineness 1000 → 900, Debased published once
#[test] fn emergency_drawn_at_a_new_year_does_not_debase_that_year()   // one deficit year, a debt of 600‰, no metal, and the emergency drawn in this new year's steps: fineness stays 1000 because D1 is false; with nothing else changed it falls to 900 at the next new year   [User 12-13e]
#[test] fn nation_with_metal_to_sell_does_not_debase()       // same nation with bullion worth 100 weekly bills at par: fineness 1000 at the first new year
#[test] fn outside_an_emergency_two_deficit_years_are_needed() // no emergency; before each of two new years the fixture empties the wallet and sets the state debt to 900‰ of the limit, and the test reads both from the snapshot: no step at the first new year, one at the second
#[test] fn sound_nation_never_debases()                      // 30 years, no pressing: every fineness stays 1000 (seed 1; if the seed debases unaided, report it and use a wallet top-up in set-up)
#[test] fn no_debasement_below_the_floor()                   // press_nation before each of 8 new years (it starts a new emergency when the last has ended): fineness 900, 800, 700, 600, 500, 400, 400, 400. Before each decision the test reads the flag, a deficit year or more, the debt ratio of 600 and a cover below a bill above 0. At 600‰ of debt the ordinary rule is false, so every step is the emergency rule's; one emergency of 3 years gives three such new years and alone would stop at 700. The fixture never overwrites an emergency that is still running; with 2 units on offer and 8 in bullion it takes the 2 back and sells all 10, so `sold` rises by 10
#[test] fn remint_pays_the_extra_into_the_wallet()           // own row 10_000 circulating at 1000, debased to 900 this year: 5_000 called in (500‰), wallet +555, new row +5_555, old row −5_000; the year after 1_000 (200‰ of 5_000), wallet +111
#[test] fn remint_skips_hoarded_coins()                      // same row, all hoarded: 0 called, wallet unchanged
#[test] fn remint_leaves_other_nations_rows_alone()
#[test] fn supply_passes_the_path_only_by_extra_pieces()     // 10 years with one pressed nation: assert_supply_accounts every year
#[test] fn nobody_mints_standard_coin_over_the_path()        // while supply > target: standard_minted unchanged, no nation's bullion falls by minting
#[test] fn debasement_drops_the_bonus_and_the_base_at_once() // bonus 0.1, base 1.0, one step to 900: bonus 0, base 0.8 and debased_this_year set at that new year, before the remint of the same new year pays its gain; fiscal credit untouched by the step itself
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report (with `coinage_report` on a pressed-nation script). Commit.

### Task 4: Hoarding

> **[User 12-14]** Package C3 builds Tasks 4 and 5 as one commit.

**Goal:** Let households and the player keep good coin out of circulation when money turns bad, and make that a trade with a price. Done when hoards sit in their own accounts (counted in coin conservation, left out of the money total), households hoard before they save, and the player buys and sells at the trade bank at the year's premium with the fee and the risk mark-up.

Spec: H1–H6. May split: households (Codex) and the player's commands (Claude); `economy/hoards.rs` belongs to the integrator.

**Files:**
- Create: `economy/hoards.rs`, `commands/hoard.rs`
- Modify: `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs`, `economy/coinage.rs`, `economy/coinage_system.rs`, `agents/finance_system.rs`, `agents/ledger.rs` (conservation total), `commands/player_command.rs`, `tests/common/credibility.rs`
- Test: `tests/credibility_hoards.rs`

**Interfaces:**
- Produces:

```rust
// hoards.rs
pub fn idle_money(world: &WorldState, config: &SimulationConfig, node: i32) -> i64;      // (households' cash − bond_keep_weeks × desired).max(0)
pub fn household_hoarding(world: &mut WorldState, config: &SimulationConfig);            // H2–H4, weekly, before the households' time-deposit and fund placing of 4a
pub fn hoard_in(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;  // journal transfer + ledger_hoarded += ; capped by the row's circulating coins
pub fn hoard_out(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;
pub struct PlayerHoards { continent: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }   // "economy.player_hoards", version 1
pub struct HouseholdHoards { node: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }     // "economy.household_hoards", version 1
// commands
PlayerCommand::BuyHoard { bank: i32, coins: i64 }                                   // the continent's standard coin
PlayerCommand::SellHoard { bank: i32, issuer: i32, fineness: i32, coins: i64 }
// tests/common/credibility.rs
pub fn assert_hoard_identity(sim: &Simulation, what: &str);   // H1a: per continent Σ ledger_hoarded == Σ hoard account balances == Σ holdings
```

- `BuyHoard` at a trade-bank branch on the player's node: price = coins × premium × (1 + risk mark-up when `risk_markup[continent]` is set), both fixed for the year; fee = price × fee permille; refused whole when the row's circulating coins < coins, when coins > `hoard.bank_share_permille` of the bank's free capital less what it sold this week, or when the player cannot pay. Transfers: `Player → Group(bank)` price + fee; then `hoard_in(Group(bank) → PlayerHoard)`.
- `SellHoard`: refused whole when the bank's free capital < payout. Transfers: `hoard_out(PlayerHoard → Group(bank))`; then `Group(bank) → Player` coins × premium − fee.
- `MoneyTotals::recompute` skips both hoard accounts; `continent_money` (conservation) counts them.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn households_hoard_when_quality_is_low()          // idle 1000, quality 0.9, 500‰ → 50 moved to HouseholdHoard(node)
#[test] fn hoarding_runs_before_deposits_and_funds()       // same week: time-deposit and fund placing see idle money less the hoarded part
#[test] fn hoarding_lowers_new_lending_money()             // quality 0.8 vs 1.0, one year: term-bucket inflow from households is lower
#[test] fn no_hoarding_at_full_quality()
#[test] fn best_rows_are_hoarded_first()
#[test] fn hoard_never_exceeds_a_rows_circulating_coins()
#[test] fn short_households_take_coins_back()              // cash under the keep level by 30, hoard 50 → 30 returns, lowest-value row first
#[test] fn hoards_empty_within_two_years_of_recovery()
#[test] fn hoards_are_conserved_but_not_published()        // assert_conserved; published money total falls by the hoarded amount
#[test] fn hoard_identity_holds_every_turn()               // 10 years with a pressed nation
#[test] fn player_buys_standard_coin_at_the_premium()      // premium 1.111, 900 coins, fee 10‰: pays 999 + 9; PlayerHoard +900, row hoarded +900
#[test] fn near_debasement_adds_the_risk_markup()          // a nation with a deficit year, debt ratio 0.8, fineness 1000: buy price × 1.1, sell price unchanged
#[test] fn no_markup_when_nobody_can_debase()              // the only pressed nation is at the lowest fineness: no mark-up
#[test] fn buy_and_sell_in_one_year_loses_two_fees()
#[test] fn hoard_keeps_value_through_a_debasement()        // bought at premium 1.0; after a debasement the sale pays more than was paid
#[test] fn refused_trade_moves_nothing()                   // bank capital 0: SellHoard → Err, PlayerHoard and ledger unchanged
#[test] fn bank_sells_at_most_its_weekly_share()
#[test] fn hoard_trade_never_touches_the_guarantee_reserve()
#[test] fn player_without_a_company_may_hoard()
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 5: Recoinage

**Goal:** Give a state a way back: it restores its coin by buying in the bad pieces at its own cost. Done when a recoinage starts only after sound years with enough cover, exchanges the recoined rows one for one (hoards included), and ends with coin credibility at the restored level.

Spec: R1–R7, H7.

**Files:**
- Create: `economy/recoinage.rs`
- Modify: `economy/coinage_system.rs`, `economy/credibility_math.rs`, `economy/hoards.rs`
- Test: `tests/credibility_recoinage.rs`

**Interfaces:**
- Produces:

```rust
// credibility_math.rs
pub fn metal_needed(coins: i64, fineness: i32, standard: i32) -> i64;          // coins × (standard − fineness) / standard, rounded up
pub fn coins_covered(metal_value: i64, fineness: i32, standard: i32) -> i64;   // metal_value × standard / (standard − fineness), rounded down
// recoinage.rs
pub fn recoin(world: &mut WorldState, config: &SimulationConfig, year: i32);   // R1–R6; third yearly step (D0)
pub struct RecoinageStarted { pub nation: i32, pub year: i32 }
pub struct RecoinageCompleted { pub nation: i32, pub year: i32 }
```

- Metal is taken from bullion by 4b's `metal_for(metal_needed(..), ..)`. When the units chosen are worth less than the metal needed and bullion holds another unit, one more unit is taken, argen before solith, so that the last coins of a row can be recoined. Only then are the coins counted: `min(coins, coins_covered(par value of all units taken, ..))`. The units are added to the nation's `struck` counters with their cost (4m `take_cost`; a recoinage books no mint gain), so 4m's metal identity holds. Coins move from the debased row to the nation's standard row, hoarded coins and the matching holdings included (H7). `standard_minted` and `extra_pieces` do not change.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn metal_examples()                         { assert_eq!(metal_needed(1000, 900, 1000), 100); assert_eq!(metal_needed(7, 900, 1000), 1); assert_eq!(coins_covered(100, 900, 1000), 1000); assert_eq!(coins_covered(99, 900, 1000), 990); }
#[test] fn recoinage_is_bounded_by_the_metal_chosen()        // 1,000 coins at 900 need metal worth 100: with 1 argen (80) in bullion 800 coins move and 200 wait; with 1 solith all 1,000 move
#[test] fn last_coins_cost_one_whole_unit()                  // 7 coins at 900 left, 1 argen in bullion: the argen is struck, the 7 coins move, RecoinageCompleted
#[test] fn recoinage_waits_for_two_sound_years()
#[test] fn recoinage_waits_for_a_quarter_of_the_metal()
#[test] fn fineness_returns_to_standard_at_the_start()
#[test] fn lowest_fineness_is_recoined_first()
#[test] fn recoinage_changes_no_wallet_and_no_supply()       // every account balance and coin_supply equal before and after the step
#[test] fn metal_identity_holds_through_a_recoinage()         // assert_metal_identity (4m's formula) and 4m's assert_physical_balance
#[test] fn short_bullion_spreads_the_recoinage_over_years()
#[test] fn completion_restores_coin_credibility_to_seven_tenths()  // base 0.4 → 0.7; base 0.8 stays; clean_years 0
#[test] fn deficit_pauses_the_recoinage()
#[test] fn players_hoard_follows_the_recoinage()              // holding of (nation, 900) becomes (nation, 1000), same count, and sells
#[test] fn pressed_then_sound_nation_goes_full_circle()       // script of spec section 7. Year 1: press_nation, Debased with the base falling at once, then the remint's gain in the wallet. During year 1 households hoard. At the new year of year 2, and not before, the fixture gives a rival row the share and the margin S1 and S2 ask for: StandardCoinChanged. From then the fixture keeps the nation sound for `recoin.sound_years` (no deficit in each snapshot) and gives it bullion for `recoin.min_cover_permille`: RecoinageStarted, then RecoinageCompleted. The events come in this order and each precondition is asserted from the state before its event
```

- [ ] **Step 2–4:** Fail, implement, gates and bench, report. Commit.

### Task 6: Newspapers, statistics and views

> **[User 12-14]** Package C4, with Task 7 Steps 2, 3 and 5. It also carries the `credibility` view to the web (UI plan Task 7, engine part).

**Goal:** Tell the player what is happening to money: news in the month it happens and figures for the screens. Done when each money event makes one article of its own kind that names the nation, and one view carries every figure the money card and the hoard counter show.

Spec: N1, N2, 6.

**Files:**
- Create: `views/credibility.rs`
- Modify: `stats/news.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts`, `views.rs`, `economy/credibility.rs`, `views/publications.rs`, `examples/coinage_report.rs`
- Test: `tests/credibility_news.rs`, `tests/credibility_views.rs`, extend `tests/serde_roundtrip.rs`

**Interfaces:**
- Produces:
  - `ArticleKind::Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`, appended after the existing kinds so saved numbers keep their meaning. Sentiment: negative, positive, positive, neutral, negative, positive. `Article` gains `nation: Option<i32>`; the six kinds set it (the issuer for a standard change), other kinds leave it `None`.
  - The view the money card and the hoard counter read. Figures are those of spec section 6; `Fx` for ratios, made from the state's permille with `Fx::from_permille` at this boundary.

```rust
// views/credibility.rs
pub struct CredibilityView {
    pub nations: Vec<NationCredibility>,
    pub continents: Vec<ContinentMoney>,
    pub player_hoards: Vec<HoardRow>,
    pub hoard_fee_permille: i32,
    pub risk_permille: i32,              // the size of the mark-up where `risk_markup` is true
}
pub struct NationCredibility {
    pub nation: i32, pub continent: i32,
    pub coin: Fx,   // coin credibility (base + bonus)
    pub bonus: Fx,
    pub fiscal: Fx, pub fiscal_score: Fx,
    pub bond_spread: Fx,                 // after the relief of E7
    pub national: Fx, pub custody_share: Fx, pub net_yield: Fx, pub loss_rate: Fx, pub spread_before_relief: Fx,   // 5.1b, last year's
    pub behind_weeks: i32, pub group_custody: i64, pub player_custody: i64, pub placeable: i64, pub player_cut: i64, pub debt_netted: i64,   // 5.1b: last year's weekly averages of the count (E5, E6); behind_weeks is a count
    pub fineness: i32,
    pub deficit_years: i32, pub clean_years: i32,
    pub debased_this_year: bool,
    pub recoining: bool,
    pub emergency_kind: u8,              // 0 none, 1 war, 2 disaster
    pub emergency_year: i32,             // 1 in its first year; 0 when there is none
    pub bill_from_excess: i64, pub bill_from_bonds: i64, pub bill_from_wallet: i64, pub bill_dropped: i64, pub metal_receipts: i64,   // the last year's emergency bill by source (X3–X6): the four sum to the bills due; metal_receipts is what the nation received that year for metal and pieces it sold, a figure beside the bill and no part of it
    pub remint_gain: i64, pub recoin_metal: i64, pub remint_gain_year: i64, pub recoin_metal_year: i64,   // cumulative, and last year's part of each
    pub sold_solith: i64, pub sold_argen: i64, pub sold_pieces: i64,   // last year's emergency sales: fine units of each metal, pieces of the crown's treasure
}
pub struct ContinentMoney {
    pub continent: i32,
    pub standard_issuer: i32, pub standard_fineness: i32,
    pub standard_premium: Fx,            // the standard row's premium of the year (H5)
    pub quality: Fx, pub trust: Fx,
    pub risk_markup: bool,
    pub rows: Vec<MoneyRow>,
    pub over_path: i64,                  // supply − path target, 0 when on or under the path
}
pub struct MoneyRow { pub issuer: i32, pub fineness: i32, pub circulating: i64, pub hoarded: i64, pub premium: Fx }
pub struct HoardRow { pub continent: i32, pub issuer: i32, pub fineness: i32, pub coins: i64, pub premium: Fx, pub value: i64 }   // value = what a sale pays this year before the fee, computed in integers from the state's permille premium, never from the `Fx` shown
pub fn credibility(ctx: ViewContext) -> CredibilityView;   // the context type the other views take
```

  - `Credibility` gains what the view needs and the state lacks: per nation the four bill parts, the year's receipts for metal and pieces, the three sales and the two yearly parts of the last year (`debased_this_year` exists since Task 1); the section version stays 1 because 4c creates it.
  - Published each year: the per-nation and per-continent figures of spec section 6.
  - `coinage_report` fills its Task 0 zero columns: coin credibility, fiscal credit, fineness, extra pieces, hoards, standard coin, quality.

- [ ] **Step 1:** Failing tests: `each_money_event_makes_one_article_of_its_kind`, `article_names_the_nation`, `old_article_kinds_keep_their_numbers`, `view_matches_the_state`, `bill_parts_sum_to_the_bills_due`, `hoard_value_uses_the_years_premium`, `emergency_year_counts_from_one`, `over_path_is_zero_on_or_under_the_path`, `view_round_trips_through_serde`, `national_figures_match_the_count`.
- [ ] **Step 2–4:** Fail, implement, gates including the web type check (`npm run typecheck` in `web/`), report. Commit.

Web screens are not in this plan; they go into the UI plan shared with 4a and 4b.

### Task 7: Measurement, tuning, fixtures, documents

> **[User 12-14]** Part of package C4. `credibility_long.rs` is not created: its assertions are in `tests/money_long.rs`. Steps 4, 6 and 7 are milestone M3.

**Goal:** Prove that 4c holds over long runs, show that a sound nation is not punished and a pressed one is, and give the user the numbers the 31 [Draft] values need. Done when the long test and the scripted case pass, the measurement report is with the user, approved values are applied, fixtures are re-recorded and the documents are updated.

Spec: 7.

**Files:**
- Modify: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, fixtures under `engine/fixtures`
- Create: `.superpowers/sdd/plan4c/measurement.md` (+ `.ko.md` for the user), `engine/fes-sim/tests/credibility_long.rs`

- [ ] **Step 1:** `tests/credibility_long.rs`: 30 years, seeds 1, 2, 3; every turn `assert_conserved`, 4b's `assert_ledger_matches_supply`, `assert_hoard_identity`, `assert_full_reserve` (with the claims of Task 1A); every new year `assert_supply_accounts`, `assert_metal_identity` and 4m's `assert_physical_balance`. It must pass before the rest of this task.
- [ ] **Step 2:** Run `coinage_report` and 4a's `finance_report` on the three seeds, unscripted. Write `measurement.md` beside the Task 0 baseline: emergencies, debasements and recoinages per seed and nation, and emergencies that ended without a debasement; the fall in households' time-deposit and fund placing while they hoard; inflation, quality and exchange rates around each; years a continent's standard minting stood still; households' hoards; trade banks' gain or loss on hoard trades; state bond spreads paid. Observations, not pass marks. Add the metal and pieces sold in emergencies and the bill they paid, and how many emergencies a nation got through on metal alone. For 5.1b, the items of spec section 7: each nation's national credibility and custody share by year; how much lending falls while groups hold custody; how often a custody share is 0 or 1; how far a capped player's deposit and a controlled trade bank's rate each move the figure; how much of the groups' spare money the line of 80‰ takes from time deposits at the rates the banks really advertise; what coins lying idle in custody do to prices under the fixed minting rule.
- [ ] **Step 3: User gate.** The Planner takes the measurement to the user with any proposed change of a [Draft] value or of `credit.state_debt_permille`. Apply only what the user approves; re-run Steps 1 and 2 after a change.
- [ ] **Step 4:** Re-record fixtures (`fes-golden record`); list every file and the reason.
- [ ] **Step 5:** Write the new decision for 4c (DEC number after 4m's) with [Draft] on every value; note in it that 4b's "never over the path" now holds for standard minting only; update the system document, the data formats (new sections, two account kinds, six article kinds, thirty-one keys) and the CHANGELOG.
- [ ] **Step 6:** Full gates of agent rules section 4, Antigravity's pre-push review. The Planner writes `.superpowers/sdd/plan4c/review.md` against the spec. Plan 4 is then complete: the Planner raises the Known failures list of `Docs/superpowers/testing.md` with the user.
- [ ] **Step 7:** Commit. Push only with the user's yes.
