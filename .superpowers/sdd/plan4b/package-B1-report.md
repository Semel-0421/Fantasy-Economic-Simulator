# Package B1 report (Plan 4b Tasks 0-3)

Shared through GitHub: cross-session messages from this cloud session to the Planner's session
are refused, so this file and the commit messages carry the report. Read it with
`git fetch origin claude/plan4b-impl && git show FETCH_HEAD:.superpowers/sdd/plan4b/package-B1-report.md`.

- Branch `claude/plan4b-impl`, base `4bdec358` (A1). Not built on A2 or the default branch.
- Commits: `9a81f99` (B1), `e143847` (review fixes), then this notes commit (`.superpowers/`
  files only, force-added past `.gitignore`).
- Built by a Claude Code cloud session (the user asked Claude to run it). No PR, nothing merged.
  B2 not started.
- Since then the integrator pushed `020c448` (aid redesign Task 1 merged in) and `08d6542`
  (start fixtures and GDD entries re-recorded); this notes commit was merged on top of them. The
  gate figures below are for `e143847` and were not run again on the joined tree.

## Changes (9a81f99)

- Task 0: `examples/coinage_report.rs`, run once on the unchanged A1 tree (below).
- Task 1: `economy/coinage.rs`, the `Coinage` component (`economy.coinage` v1): start bullion
  per nation (M1-M5), the k-step path target (K1-K4), the ledger by (continent, issuer,
  fineness) (L1-L5). Set up by `set_up_coinage` right after `seed_money`. The pure functions of
  `coinage_split.rs` from the prep branch are used unchanged.
- Task 2: `economy/coinage_system.rs`, `CoinageSystem` (Finance, DEFAULT+1, each new year
  after turn 0): `plan_mint` and `strike` per nation (C1-C7), coins into the nation's bank
  reserve (Genesis -> BankReserve, `TransferKind::Mint`), `NationMinted` per nation and
  `CurrencyMinted { continent, year, coins }` per continent. The international bank refills
  pro rata to spendable reserves (`bank_system::refill_shares`); `distribute_minted` and
  `BankState.distributed_supply` are gone.
- Task 3 (R1-R5): `mint_rate_multiplier`, gold and silver reserves, `PolicyState.mint_step`,
  `MintingPolicyChanged`, the minting vote, `POLICY_MINTING` (number 3 stays unused) and the
  config keys `currency.mint_permille`, `gold_reserve`, `silver_reserve`, `coins_per_gold`,
  `coins_per_silver`, `endowment_spread_permille`.
- New config fields with their plan values: `currency.k_permille` 30,
  `coinage.coins_per_solith` 100, `coinage.coins_per_argen` 80,
  `mint.bullion_years_permille` 1500, `currency.standard_fineness_permille` 1000. No
  `config.csv` row and no parity row added (A2's precedent).
- Save versions, no migration: CurrencyState 4, PolicyState 2, BankState 4/5/6 (was 1/2/3),
  economy.coinage 1.
- Web: `types.ts` (`CurrencyMinted.coins`, `NationMinted` replaces `MintingPolicyChanged`),
  `web/tests/fixtures/events.json` rewritten by `tests/web_fixtures.rs`.

## Choices where the plan leaves room

- Shapes the shipped map lacks (several nations on one continent, a nationless continent, odd
  rooms) are tested directly on `Coinage` in `tests/coinage_mint.rs` and `coinage_ledger.rs`.
- Start ledger: the coins of a continent are booked evenly to its nations, the remainder to its
  first nation; a nationless continent books to issuer -1.
- `refill_shares`: floor shares pro rata; the remainder goes to the largest spendable reserve
  (lowest index on a tie), capped by its spare.
- `CurrencyMinted` is published every year for every continent, 0 included.
- Currency set-up no longer draws from the random stream.
- `Coinage` is registered in the economy module after `CurrencyState`; `CoinageSystem` after
  `CurrencySystem`.
- Review fix 3: `Coinage::read` refuses metal figures above `METAL_LIMIT` = 2^40 and a broken
  M4 identity (checked arithmetic), since par is not known at load; `bullion_value` saturates.

## Shared files (section 6 first group), lines changed

- `agents/seeding.rs`: `get2_mut::<CurrencyState, BankState>` -> `get_mut::<CurrencyState>`;
  the `bank.distributed_supply = issued;` line and one comment line removed.
- `agents/module.rs`: one line after `seed_money`: `set_up_coinage(&mut b.world, &db.config, seed)`.
- `event_record.rs`: `MintingPolicyChanged` line removed; `NationMinted` line added after
  `MerchantVehicleBought`.
- `agents/mod.rs` (e143847): `PolicyState::new(nations, &db)`.
- `web/src/sim/types.ts`: as above.
- `tests/common/mod.rs`: `pub mod coinage;`. `tests/main.rs`: four `mod` lines.
- `lib.rs` `TURN0_KEYS` and `fes-golden/src/steps.rs` `PORTED_SYSTEMS`: `economy.coinage`.
- `engine/.config/nextest.toml`: long default-filter `money_long_seed_[123]`; a default-profile
  override (120 s x 10) for the ten-year `coinage_policy` test.
- No account tag and no group kind added.

## Review fixes (e143847)

1. `coinage_policy`: one ten-year test, `ten_years_bring_no_minting_policy_and_no_dug_metal`,
   with all three assertions; the `OnceLock` is gone.
2. R1 leftovers removed: config `inflation_opposition` (field, default, parity row, reader of
   `policy.inflation_opposition_permille`) and `PolicyState.continent_count` with its argument.
   No other Rust reader. The C# `Assets/` still read the key (untouched); the recorded
   `fixtures/data/config_effective.json` still lists it until M2. `published_inflation` stays.
3. `Coinage::read` refuses negative figures, metal over `METAL_LIMIT` and a broken metal
   identity. Test: `coinage_ledger::spoiled_amounts_are_refused_at_load`.

## Gates

Package gate, in `engine/`, filter = section 1 + `kind(lib) | package(fes-data) |
(binary_id(=fes-sim::integration) & test(/^policy_commands::/))`, `--no-fail-fast`:

| tree | fmt | clippy -D warnings | nextest |
|---|---|---|---|
| 4bdec358 (baseline) | exit 0 | exit 0 | 920 run, 905 passed, 15 failed, 552 skipped |
| 9a81f99 | exit 0 | exit 0 | 943 run, 926 passed, 17 failed, 555 skipped |
| e143847 | exit 0 | exit 0 | 943 run, 926 passed, 17 failed, 555 skipped (306 s) |

Failing in the baseline too (15): `fes-data::config` effective_values_match_csharp,
fields_match_csharp, hash_matches_csharp, missing_key_takes_default; `fes-data::database`
crlf_bom_data_directory_hashes_like_lf, hashes_match_csharp; `build::load_then_save_is_identity`;
`replay::` a_recorded_section_rust_lacks_is_reported, a_wrong_fake_system_is_reported_with_offset,
a_wrong_service_is_reported_against_its_rebuild,
quarter_close_replays_with_mixed_and_all_rust_systems,
replay_accepts_a_legacy_step_without_an_opening_record,
replay_rejects_tampered_observations_of_a_skipped_system,
replay_with_nothing_ported_reaches_every_recorded_hash, step_files_parse.

Failing until M2, bound to recorded fixtures (2): `build::build_matches_turn0_world_hash`
(`turn0.json`), `agents::facilities::remote_sale_tests::quarterly_facility_sales_registered`
(42 systems vs 41 in `build/systems.json`). `turn0.json`, `start.save` and `systems.json` are
not re-recorded (left to the M2 integrator).

Long gate, plan step, run once on 9a81f99: `cargo nextest run -p fes-sim --profile long
--run-ignored only -E 'test(/money_long_seed_[123]$/)'`: 3 run, 3 passed, 1337 s test time
(seed 2 1204 s, seed 3 1309 s, seed 1 1337 s), 1506 s wall with build.

Web gate (`web/`, on 9a81f99): `npm run lint` exit 0, `npm run typecheck` exit 0, `npm test`
339 passed, 2 failed, 4 files failed: `hex_patterns`, `hex_raster` (Invalid PNG signature),
`check-assets`, `draw-frame`. The PNG/WebP assets are Git LFS pointers in this checkout, so
these do not touch this change.

## coinage_report baseline (A1 tree, release, 36 min 11 s)

`cargo run --release --example coinage_report -p fes-sim -- --data ../data/free --seeds 1,2,3 --years 30`.
Full table: `coinage_report_A1.md` next to this file. Old policy-rate minting; the coinage
columns print 0.

| seed/continent | y0 supply | y1 growth permille | y10 supply | y10 growth permille | y29 supply | y29 growth / inflation permille |
|---|---|---|---|---|---|---|
| 1/0 | 4,024,921 | 146 | 8,030,191 | 30 | 11,936,621 | 15 / 16 |
| 1/1 | 4,078,525 | 182 | 9,120,236 | 34 | 14,037,525 | 16 / 17 |
| 2/0 | 4,185,822 | 146 | 8,362,114 | 30 | 12,435,369 | 15 / 16 |
| 2/1 | 4,037,413 | 159 | 8,401,030 | 31 | 12,656,981 | 15 / 16 |
| 3/0 | 4,136,557 | 130 | 7,809,913 | 28 | 11,392,644 | 14 / 15 |
| 3/1 | 4,077,067 | 161 | 8,548,646 | 32 | 12,909,869 | 15 / 16 |

## Not run

- Full suite, bench, long gates other than money_long, `fes-golden check`.
- Fixture re-record: one attempt (`fes-golden record`) was refused by the session's permission
  classifier and not retried.
- `coinage_report` on the new tree (B4 measures).
- Antigravity pre-push review (no `agy` in this cloud session); the Planner's review came as
  the cross-session message answered in e143847.

## Concerns

- The ten-year test takes about 240-270 s on this machine; the override allows 20 min.
- `.superpowers/` is ignored; these files were force-added so that the Planner can read them.
  The integrator may drop them at the merge if the notes should stay out of the tree.
