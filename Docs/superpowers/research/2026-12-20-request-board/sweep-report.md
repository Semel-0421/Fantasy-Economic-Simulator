# Request board sweep (plan 2026-12-15, Task 4)

Branch `claude/request-board` (base `262bb918`): Task 1 `afcf018`, Task 2 `a77bac4`, Task 3 `0b94ba5`.
Free data, 5 years, seeds 1–3, release, `request_flow` study (`FES_STUDY_CONFIG=<row> FES_STUDY_YEARS=5`). All six rows ran in full (about 100 s a row, 34 s a seed). Raw logs: `sweep-S0.log` (session scratch, not kept) … `sweep-S5.log`.

Shares are of units on offer (open at the start + posted + topped up). "Lots taken" and the refusal shares are not split by poster kind (the tally counts decisions, not posters), so they repeat in both tables. Bankruptcies: starting facilities, economy_health rule (year 1; worst of years 2–5, max over seeds). Price gaps: year-3 rule, mean over seeds.

### town requests (mean of seeds; change vs S0 in brackets)

| row | change | units offered | units delivered | delivered % | expired % | lots taken (3 seeds) | top refusals (share of weighed) | bankrupt y1 % | bankrupt worst % | price-gap pass % | s/seed |
|---|---|---|---|---|---|---|---|---|---|---|---|
| S0 | (today) | 12361 | 1816 | 14.5 | 83.5 | 2939 | NoSource 54%, Barred 14%, NoProfit 11% | 0.0 | 0.0 | 69.5 | 34.2 |
| S1 | loaded_takes 1 | 12003 | 1641 (-10%) | 13.4 (-1.0) | 84.7 (+1.2) | 2892 (-2%) | NoSource 63%, Barred 15%, NoProfit 7% | 0.0 | 0.0 | 70.2 (+0.7) | 34.0 |
| S2 | reach_turns 6 | 13093 | 2170 (+19%) | 16.6 (+2.2) | 81.3 (-2.1) | 2864 (-3%) | NoSource 53%, Barred 21%, NoProfit 9% | 0.0 | 0.0 | 70.2 (+0.7) | 36.1 |
| S3 | deadline_weeks 12 | 9793 | 1561 (-14%) | 15.6 (+1.2) | 81.6 (-1.9) | 2666 (-9%) | NoSource 46%, NoProfit 13%, Barred 13% | 0.0 | 0.0 | 69.1 (-0.5) | 32.6 |
| S4 | town_cap_permille 3000 | 12644 | 2014 (+11%) | 15.7 (+1.2) | 82.4 (-1.1) | 2907 (-1%) | NoSource 55%, Barred 14%, NoProfit 11% | 0.0 | 0.0 | 71.2 (+1.6) | 33.7 |
| S5 | S1+S2+S3 | 10251 | 2417 (+33%) | 22.6 (+8.2) | 75.2 (-8.2) | 3074 (+5%) | NoSource 53%, Barred 21%, NoProfit 9% | 0.0 | 0.0 | 70.5 (+0.9) | 36.3 |

### facility requests (mean of seeds; change vs S0 in brackets)

| row | change | units offered | units delivered | delivered % | expired % | lots taken (3 seeds) | top refusals (share of weighed) | bankrupt y1 % | bankrupt worst % | price-gap pass % | s/seed |
|---|---|---|---|---|---|---|---|---|---|---|---|
| S0 | (today) | 72137 | 23459 | 32.5 | 66.8 | 2939 | NoSource 54%, Barred 14%, NoProfit 11% | 0.0 | 0.0 | 69.5 | 34.2 |
| S1 | loaded_takes 1 | 72544 | 23330 (-1%) | 32.1 (-0.4) | 67.2 (+0.4) | 2892 (-2%) | NoSource 63%, Barred 15%, NoProfit 7% | 0.0 | 0.0 | 70.2 (+0.7) | 34.0 |
| S2 | reach_turns 6 | 71332 | 22111 (-6%) | 31.2 (-1.3) | 68.0 (+1.2) | 2864 (-3%) | NoSource 53%, Barred 21%, NoProfit 9% | 0.0 | 0.0 | 70.2 (+0.7) | 36.1 |
| S3 | deadline_weeks 12 | 58232 | 22706 (-3%) | 38.8 (+6.2) | 60.2 (-6.6) | 2666 (-9%) | NoSource 46%, NoProfit 13%, Barred 13% | 0.0 | 0.0 | 69.1 (-0.5) | 32.6 |
| S4 | town_cap_permille 3000 | 72126 | 22809 (-3%) | 31.7 (-0.8) | 67.7 (+0.9) | 2907 (-1%) | NoSource 55%, Barred 14%, NoProfit 11% | 0.0 | 0.0 | 71.2 (+1.6) | 33.7 |
| S5 | S1+S2+S3 | 56588 | 23033 (-2%) | 40.2 (+7.7) | 58.9 (-7.9) | 3074 (+5%) | NoSource 53%, Barred 21%, NoProfit 9% | 0.0 | 0.0 | 70.5 (+0.9) | 36.3 |


## Reading

- **Bankruptcies:** 0% in every row and seed. **Price gaps:** 69–71% pass in every row (all under the 80% line, as today); differences are −0.5 to +1.6 points, within seed noise. No row worsens bankruptcies; no row worsens price gaps beyond noise (S3 is the only lower mean, −0.5).
- **Seed noise is large:** S0 town delivered share is 15.8 / 18.7 / 8.9% by seed. Treat changes under about 3 points as noise.
- **S1 (loaded takes) changes nothing measurable.** Town delivered units −10% (seed 1 up, seeds 2–3 down), facility −1%, lots taken −2%. Loaded decision points are rare at this base: HasCargo fell from 809 to 482 a seed over 5 years (≈300 loaded takes a seed, estimated; the tally does not separate them), and total lots taken stayed flat, so loaded takes replaced ordinary ones. The extra NoSource share (54% → 63%) is the loaded weighing counting requests for goods the group does not carry.
- **S3 (deadline 12 weeks) raises the facility share only on paper:** delivered share +6.2 points, but delivered units −3%; fewer units are offered because fewer requests expire and repost.
- **S2 (reach 6 turns):** towns +19% delivered units, facilities −6%.
- **S4 (town cap ×3):** towns +11%, facilities −3%.
- **S5 (S1+S2+S3):** towns +33% delivered units (+8.2 points), all three seeds up; facilities −2% units (share +7.7 points, again mostly from fewer units offered).
- **Main refusal everywhere is NoSource (46–63%)**: no reachable market stocks the good. The board's reach and deadline are not the main limit.

## Recommendation (user's decision, Task 5)

1. Do not count on `request.loaded_takes` alone; keep it at 0 or treat it as harmless. If wanted, a follow-up could hook loaded takes before `sell_or_carry` (groups mostly sell before they reach the request decision at this base); that is a rule change and not done here.
2. For towns, S2 (`request.reach_turns,6`) is the clearest single lever (+19% delivered units) with a small facility cost; S5 is the strongest for towns overall.
3. Judge Task 5 on delivered units, not only delivered share: deadline changes move the denominator.
4. The real gap is NoSource: supply of the requested goods within reach. Worth a look before tuning board numbers.

## Plan vs base (`aa11298` → `262bb918`)

- `JobParams` in the plan is `JobRules` (`merchants/job.rs`) at this base; the switch is `JobRules.loaded_takes`.
- The plan's premise "HasCargo is 74% of decisions" did not reproduce: 26% in year 1 (seed 1). At this base, loaded groups mostly sell (`sell_or_carry`) before `took_a_request`; the plan's hook only sees groups with unsold cargo. Implemented as the plan specifies.
- Loaded takes match the exact good id only (not higher grades), and the lot uses `source = -1` (goods held) so the existing lot path delivers it; a `source` ≥ 0 would make `serve_lot` buy at a market. Groups carrying client freight do not take loaded lots.
- `request.loaded_takes` at 0 is left out of the effective config (as `market.commission_permille` at 0), so the data hash, saves and every fixture stay byte-identical: `fes-golden record` (data) changed no file; `config_effective.json`, `config_defaults_effective.json`, `hashes.json`, `config_fields.json` are unchanged. No run fixture was re-recorded, none needed it.
- Shipped configs (`data/free`, `data/fullscale`) state `request.loaded_takes,0` under the `[Draft]` request-board block.

## Gates

- Each task: `cargo fmt --check` 0, `cargo clippy --workspace --all-targets --all-features -D warnings` 0, nextest (lib, fes-data, requests*/merchant*/request_tally/replay/save_load_run/serde_roundtrip/input_store/web_fixtures + changed modules): Task 1 686/686, Task 2 689/689, Task 3 696/696 passed.
- `fes-golden check` (data): 196 ported, 4 not ported, 0 different. `--steps`: all turns equal. (After Task 1 and Task 3.)
- New tests: `request_tally` 3, `requests_loaded` 6 (5 fail with the switch forced off), `config::loaded_takes_reads_0_and_1_and_rejects_2`, `common::study_config::rows_split_on_semicolons`.

## Not run

Whole test suite, bench, `fes-golden check --runs` (release run fixtures), `economy_health` (30-year study), agy pre-push review, wasm (dropped), Copilot (not used).
