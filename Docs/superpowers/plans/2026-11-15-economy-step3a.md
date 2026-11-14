# Economy step 3a: one catalogue at era 1 — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The engine and the web app run free mode and the three teaching scenarios on the approved
98-good catalogue at era 1, with the C# parity rule replaced by fixtures the Rust engine records itself.

**Architecture:** First move the data to one home and turn `fes-parity` into `fes-golden`, a recorder and
checker of Rust-made fixtures, proven by re-recording today's fixtures unchanged. Then teach the loader the
new columns while still reading the old ones (fixtures stay unchanged, which proves no behaviour moved).
Only then swap in the new data, drop the old columns, and re-record.

**Tech Stack:** Rust workspace `engine/` (fes-core, fes-data, fes-sim, fes-save, fes-wasm), TypeScript web
app `web/` (Vite, Vitest), CSV and RON data.

**Specs:** `Docs/superpowers/specs/2026-11-14-industry-structure-design.md` (structure) and
`Docs/superpowers/specs/2026-11-14-goods-and-tags-design.md` (catalogue). Executors read both.

**Executor:** Sonnet subagents, one per task, with a fresh reviewer per task (the user's choice,
2026-11-14). The planner (Claude) reviews each task report against this plan.

## Global Constraints

- Branch `rust-port`. Commit by path only (`git commit -- <paths>`); never `git add -A`; never stage
  `Packages/`, `ProjectSettings/`, `.serena/`, build output, files over 5 MB. Do not push.
- Commit trailer: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- Code, comments, commits and reports in English. Nothing delivered to the user in this plan.
- Determinism: same data, seed and commands give the same hashes; no randomness at load; no floats in
  simulation state.
- File length limits: `bash engine/scripts/check_file_length.sh` passes after every task.
- Engine gate after every task: in `engine/`, `cargo fmt --check`, `cargo clippy --all-targets
  --all-features -- -D warnings`, `cargo test --all-features`, `cargo check -p fes-sim --target
  wasm32-unknown-unknown`, and (from Task 2) the `fes-golden check` commands of `.github/workflows/engine.yml`.
- Web gate when `web/` changes: `npm run lint`, `npm run typecheck`, `npm test`, `npm run build`.
- Turn budget (web build, full-scale world, turns 0-53): worst < 1 s, average < 0.7 s.
- Unity files (`Assets/`, `ProjectSettings/`, `Packages/`) are frozen: not read by anything after Task 1,
  not edited.
- Era for this whole plan is 1. Later-era rows are written and validated but not loaded into a world.
- Re-recording fixtures (`fes-golden record`) is allowed only in the task steps that say so; the task
  report lists every re-recorded file and the reason.

## Review Focus

1. A save from before the data change loaded afterwards must be refused with the existing "different data"
   message, not a panic. Test in Task 5.
2. A village whose tags match no primary facility must get no primary producer and no panic; every
   free-mode village has at least one terrain tag. Tests in Task 4 and Task 5.
3. A player or group repurposing a facility on a node without the facility's terrain must be refused.
   Test in Task 4.
4. A scenario that names a good, facility or tag the loaded era does not have must fail to load with a
   message naming the key. Test in Task 7.
5. Good keys are ordinary words now (`bread`, `iron`): display text must replace only marked tokens
   (`{bread}`), never the word "bread" inside a sentence. Test in Task 8.

---

### Task 1: One home for the data

Today free-mode CSVs live in `Assets/StreamingAssets/Data/` (Unity) and are copied to `web/public/data/`;
full-scale CSVs live in `engine/fixtures/fullscale/` (a C# export). Move both under `data/`, beside
`data/scenarios/`.

**Files:**
- Create: `data/free/*.csv` (copied from `Assets/StreamingAssets/Data/*.csv`, no `.meta`), `data/fullscale/*.csv`
  (moved with `git mv` from `engine/fixtures/fullscale/*.csv`; `turns.json` stays in `engine/fixtures/fullscale/`).
- Create: `data/README.md` (one paragraph: what each folder is, that Unity's copy is frozen).
- Modify: `engine/fes-core/src/testing.rs` (add helpers), every test and bench that builds a path to
  `Assets/StreamingAssets/Data` or `fixtures/fullscale` (list: `grep -rn "StreamingAssets\|fixtures_dir().join(\"fullscale\")" engine --include=*.rs`),
  `web/scripts/prepare.mjs`, `web/bench/vite.config.mjs`, `web/bench/worker.ts` if it fetches `turns.json`.

**Interfaces:**
- Produces: `fes_core::testing::free_data_dir() -> PathBuf` (`<repo>/data/free`),
  `fes_core::testing::fullscale_data_dir() -> PathBuf` (`<repo>/data/fullscale`). Every later task uses
  these, never a literal path.

- [ ] **Step 1:** Add the two helpers next to `fixtures_dir()`; replace every literal data path in engine tests, benches and `fes-parity` (its `--data` default) with them.
- [ ] **Step 2:** `prepare.mjs` copies `data/free/*.csv` to `public/data/` and `data/fullscale/*.csv` plus `engine/fixtures/fullscale/turns.json` to `public/data/fullscale/`. The bench serves the same files.
- [ ] **Step 3:** Run the engine gate, the parity commands of `.github/workflows/engine.yml` (still `fes-parity` here), the web gate, and `cd web/bench && npm run wasm && node run-bench.mjs`. Expected: all pass, bench hash after turn 11 matches.
- [ ] **Step 4:** Commit: `Data: move free-mode and full-scale CSVs under data/`.

### Task 2: `fes-golden` replaces C# parity

The fixtures stop being C# exports and become Rust recordings. The proof that the recorder is right: run
on today's data, it rewrites today's fixtures with no change.

**Files:**
- Rename: `engine/fes-parity/` → `engine/fes-golden/` (crate `fes-golden`, bin `fes-golden`); update
  `engine/Cargo.toml` `members`.
- Modify: `engine/fes-golden/src/*.rs` (add recording), `.github/workflows/engine.yml`,
  `engine/fixtures/README.md`, `AGENTS.md`, `Docs/superpowers/agent-rules.md`, `Docs/superpowers/agent-rules.ko.md`,
  `Docs/superpowers/port-notes.md` (one note at the top: C# parity ended 2026-11-15; the notes are history).
- Test: `engine/fes-golden/tests/runner.rs`.

**Interfaces:**
- Produces, CLI (same flags as today's `fes-parity`, plus `record`/`check` first):
  - `fes-golden check --fixtures fixtures [--steps] [--runs --run <name>] [--until <turn>]` — what
    `fes-parity` does today.
  - `fes-golden record --fixtures fixtures [--steps] [--runs --run <name>] [--until <turn>]` — writes the
    same files `check` reads: `data/*.json`, `build/nodes.json`, `build/systems.json`, `runs/<name>/*`
    (`start.save`, `turn0.json`, `turns.json`, `steps/turn_<t>.bin.gz`), `fullscale/turns.json`.
    `primitives.json` (Fx and DetRandom vectors, data-free) is never rewritten.
  - `fes-golden record --all` records every run named in `engine.yml`.

- [ ] **Step 1: Write the failing test** `record_then_check_round_trips` in `tests/runner.rs`: record the `NoBills` run into a temp copy of `fixtures/`, then `check` that copy; assert both succeed and the recorded `turns.json` equals the committed one byte for byte.
- [ ] **Step 2:** Run it; expect failure (no `record` mode).
- [ ] **Step 3:** Implement recording. Writers reuse the existing exporters (`fes-data/src/config/parity.rs`, `fes-data/src/parity_defs.rs`, `fes_save::write_save`); add a `StepFile` writer in `fes-sim/src/replay.rs` beside its reader.
- [ ] **Step 4:** Run `fes-golden record --all`, then `git status --short engine/fixtures`. Expected: no changed files. If a file differs only in formatting (key order, number spelling), make the writer match; if it cannot, the report names the file and shows the diff, and all tests must still pass on the re-recorded file.
- [ ] **Step 5:** CI: `.github/workflows/engine.yml` runs `fes-golden check` with today's four argument sets.
- [ ] **Step 6:** Rules:
  - `AGENTS.md`: the Planner row says "determinism and fixture questions" instead of "parity questions"; the key rule "Free mode must equal the C# reference" becomes "Free mode must match the recorded fixtures (`fes-golden check`); a plan that changes rules or data says when to re-record".
  - `agent-rules.md` and `.ko.md` rule 13: the same, with the `fes-golden check` commands; re-recording only when a plan step says so, the report listing every re-recorded file. Remove "parity" from the role lines and the pre-push gate (it runs rule 13's commands).
  - `engine/fixtures/README.md`: recorded by `fes-golden record`; when to re-record; `primitives.json` is the only file kept from the C# era.
- [ ] **Step 7:** Engine gate; `cargo test -p fes-golden`. Expected: pass.
- [ ] **Step 8:** Commit: `Golden fixtures: fes-golden records and checks, C# parity ends`.

### Task 3: Goods loader reads stage, era and tags

**Files:**
- Modify: `engine/fes-data/src/defs.rs` (`GoodDef`, `GoodTraits`), `engine/fes-data/src/database.rs`
  (`load_goods`, `read_traits`), and the wasm/web view of a good if it lists traits
  (`engine/fes-wasm/src`, `web/src/sim/types.ts`).
- Test: `engine/fes-data/tests/goods_tags.rs` (inline CSV through the in-memory data source the existing
  tests use).

**Interfaces:**
- Produces in `fes_data::defs`:
  - `enum GoodStage { Raw, Material, Product }` (CSV `raw`, `material`, `product`).
  - `struct GoodTags(u16)` with consts `CONSUMER, CAPITAL, POWER, CROP, PRECIOUS, UPGRADE_PART, LICENSED,
    MADE_TO_ORDER, PRESERVED` and `fn has(self, tag: GoodTags) -> bool`.
  - `GoodDef` gains `stage: GoodStage`, `era: u8`, `tags: GoodTags`. `GoodTraits.requires_license`,
    `made_to_order` and `is_preserved` stay, now derived from tags.
- **[Planner's call]** `preserved` is a ninth tag: the household home-grown sale rule
  (`purses_systems.rs`) reads `is_preserved`, so the trait needs a source once the `preserved` category
  goes. Goods carrying it in Task 5: `pickles`, `salt_fish`, `cheese`, `canned_food`.

Rules (new format = the file has a `tags` column):
- `stage` required, `era` 1-4 required, `tags` `|`-separated; an unknown tag, stage or era is a load error
  naming the row.
- `consumer` present ⇔ `base_demand` > 0; otherwise a load error.
- `requires_license` and `made_to_order` columns are a load error in the new format.
- Food-grade pricing applies to categories `food` and `drink` (and, until Task 5, `provisions`, `preserved`).
- Old format (no `tags` column): stage `Product`, era 1, tags from `requires_license`, `made_to_order`,
  `base_demand` > 0 and category `preserved` — exactly today's traits.

- [ ] **Step 1: Write the failing tests:** `new_format_reads_stage_era_and_tags`; `unknown_tag_is_an_error` (message contains the tag and the row); `consumer_tag_must_match_base_demand` (both directions); `old_format_columns_rejected_with_tags`; `old_format_keeps_todays_traits`.
- [ ] **Step 2:** Run `cargo test -p fes-data --test goods_tags`; expect failures.
- [ ] **Step 3:** Implement in `database.rs`; keep `read_traits` under the file length limit by moving tag parsing to `fes-data/src/goods_tags.rs`.
- [ ] **Step 4:** Engine gate and `fes-golden check` (all four). Expected: pass with fixtures unchanged.
- [ ] **Step 5:** Commit: `Goods: stage, era and tags columns`.

### Task 4: Facilities by era, terrain tags, exclusive specialties

**Files:**
- Modify: `engine/fes-data/src/database.rs` (`load_facilities`, `load_specialties`, recipe loading),
  `engine/fes-data/src/defs.rs` (`FacilityDef`, `SpecialtyRule`), `engine/fes-sim/src/world/nodes.rs`
  (`NodeTable`), `engine/fes-sim/src/world/extras.rs` (`NodeSpecialties::new`),
  `engine/fes-sim/src/agents/places.rs` (`allowed`), `engine/fes-sim/src/agents/facilities.rs` (spawn).
- Test: `engine/fes-data/tests/facility_eras.rs`, `engine/fes-sim/tests/terrain.rs`.

**Interfaces:**
- Produces:
  - `GameDatabase::load_at_era(source: &dyn DataSource, era: u8) -> Result<GameDatabase, DataError>`;
    `GameDatabase::load(source)` = `load_at_era(source, 1)`. `GameDatabase::era() -> u8`.
  - `GameDatabase::tags() -> &[String]`: the tag vocabulary, the distinct `tag` values of
    `specialties.csv` in sorted order; more than 64 is a load error. `GameDatabase::tag_bit(&str) -> Option<u64>`.
  - `FacilityDef` gains `era: u8` (first era with a recipe) and `terrain_mask: u64` (0 = anywhere);
    `recipe` is the recipe of the loaded era.
  - `SpecialtyRule` gains `kind: SpecialtyKind { Exclusive, Affinity }`.
  - `NodeTable.tag_mask: Vec<u64>`, filled at world build from the map's node tags.
- Rules:
  - `facilities.csv` columns `recipe_e1`..`recipe_e4` (old `recipe` = `recipe_e1`). A facility loads when
    its first non-empty column is ≤ the era; its recipe is the last non-empty column ≤ the era. `terrain`:
    `|`-separated tags, each in the vocabulary.
  - Goods whose era > the loaded era are skipped. A recipe loads only when all its goods loaded; a loaded
    facility pointing at a recipe that did not load is a load error naming both.
  - `specialties.csv` new form `tag,good,kind` (`exclusive` | `affinity`); old form `tag,category,good`
    reads as affinity. Both kinds give today's four effects. An exclusive good may be an output only of
    facilities whose terrain is exactly its tag — a load error otherwise.
  - `allowed(def, nodes, node)` also requires `def.terrain_mask == 0 || nodes.tag_mask[node] & def.terrain_mask != 0`.
  - Spawn: `draw` and its primary fallback skip facilities whose terrain the drawing node lacks; an empty
    choice leaves the slot empty. New `spawn_exclusive` (after `spawn_continental`): every facility with an
    exclusive tag in its terrain gets `continental_producers` producers spread over the villages carrying
    that tag, by today's `spawn_continental` spreading formula.

- [ ] **Step 1: Write the failing tests:** `facility_recipe_follows_era` (recipe_e1 / recipe_e3 at eras 1, 2, 3, 4); `later_era_facility_not_loaded`; `recipe_with_later_good_is_error_when_used`; `unknown_terrain_tag_is_error`; `exclusive_good_needs_matching_terrain`; in `terrain.rs`: `primary_stands_only_on_its_terrain`, `village_without_matching_terrain_gets_no_primary`, `repurpose_refused_without_terrain` (through the command path of `commands/facility.rs`), `exclusive_good_spawns_on_tagged_villages`.
- [ ] **Step 2:** Run them; expect failures.
- [ ] **Step 3:** Implement. Keep `continent` working (removed in Task 5).
- [ ] **Step 4:** Engine gate and `fes-golden check`. Expected: pass with fixtures unchanged (today's data has no terrain and no exclusive rows).
- [ ] **Step 5:** Commit: `Facilities: recipes by era, terrain tags, exclusive specialties`.

### Task 5: The free-mode catalogue

**Files:**
- Rewrite: `data/free/goods.csv`, `recipes.csv`, `facilities.csv`, `specialties.csv`, `market_profiles.csv`,
  `map_nodes.csv` (tags only), `events.csv` and `config.csv` where they name old goods or categories.
- Modify: `engine/fes-data/src/database.rs` (remove old-format paths and the `provisions`/`preserved`
  category names), `defs.rs` and `places.rs`/`facilities.rs` (remove `continent` and `spawn_continental`),
  every engine test naming an old good key or category (list: `grep -rln '"iron_tools"\|"wheat"\|"iron_ore"\|"provisions"' engine --include=*.rs`).
- Create: `engine/fes-data/tests/catalogue.rs`.
- Modify: `Docs/GDD/systems/SYS_PRODUCTION.md`, `Docs/GDD/03_Decisions.md` (new DEC: industry structure
  and catalogue, pointing at both specs; DEC-016's four effects now read through `specialties.csv` kinds).

Data rules: the catalogue spec, sections 2-5, is the source; numbers follow its section 4. Specifics:
- `goods.csv` columns: `key,category,stage,era,class,tags,base_price,base_demand,weight,size,home_output`.
- `home_output`: `produce` 40, `cheese` 10, `pickles` 10, others 0 (today's household garden goods).
- Weight and size: keep today's value for kept keys; for new keys, copy the nearest today's good
  (a raw like `wheat` or `iron_ore`, a material like `flour` or `iron_bar`, a product like `clothes` or `cookware`).
- `cart` and `wagon` keep their keys; `config.csv` vehicle rules stay.
- Recipes for all four eras are written now (catalogue spec 3.1 ladder plus each row's "Changes").
- Free-mode tags per catalogue spec section 5. Affinity rows: `plains` → grain, produce, fibre;
  `pasture` → livestock, fibre; `forest` → timber; `hills` → stone, clay; `mountain` → ore;
  `coast` → fish, salt. Exclusive rows: `aether_vein` → aether_stone; `sp_<key>` → `<key>` for the ten.

- [ ] **Step 1: Write the failing tests in `catalogue.rs`** (each loads `free_data_dir()` with `load_at_era` for era 1, 2, 3 and 4):
  - `catalogue_has_98_goods_at_era_4` and the per-era counts 53 / 16 / 13 / 16;
  - `every_input_is_made_earlier` — every `in` and `aid` good of a loaded recipe is a raw output or an output of some loaded facility;
  - `inputs_within_budget` — at most 4 distinct `in` goods per recipe;
  - `every_facility_profits_at_base_prices` — Σ out qty × mid base price > Σ in qty × mid base price + tier upkeep;
  - `every_good_has_a_use` — `consumer`, or an `in`/`aid` of some recipe, or `capital`;
  - `primary_facilities_have_terrain` and `specialty_raws_are_exclusive`;
  - `every_village_has_a_terrain_tag` and `each_specialty_tag_on_one_village` (free-mode map);
  - `old_save_is_refused` — a save recorded before this task (copy one into the test's data) fails to load with the content-hash message, no panic.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Write the data; remove old-format support and `continent`; update tests that name old keys (a test about iron tools uses `hand_tools`, wheat → `grain`, and so on).
- [ ] **Step 4:** Run the 30-year free-mode run (`fes-golden record --runs --run Default_Seed1_ThirtyYears --until 520`) and check the run summary: no bankrupt wave in year 1 (fewer than 10% of facilities), bread, clothes and hand tools traded every year.
- [ ] **Step 5:** Re-record all free-mode fixtures (`fes-golden record --all`, except `fullscale/turns.json`). Engine gate, `fes-golden check`.
- [ ] **Step 6:** Commit: `Free mode: the 98-good catalogue at era 1`.

### Task 6: The full-scale world on the catalogue

**Files:**
- Replace: `data/fullscale/goods.csv`, `recipes.csv`, `facilities.csv`, `specialties.csv`,
  `market_profiles.csv` with the free-mode files (byte copies).
- Create: `data/tools/tag-fullscale.mjs` (writes the `tags` column of `data/fullscale/map_nodes.csv`).
- Modify: `data/fullscale/map_nodes.csv`, `data/fullscale/config.csv` and `events.csv` where they name
  old goods or categories; `web/bench/ceiling.json`.
- Test: `engine/fes-sim/tests/fullscale_tags.rs`, `engine/fes-data/tests/catalogue.rs` (add `fullscale_matches_free_catalogue`).

Tag rule (catalogue spec section 5), deterministic from the node key with `det_hash`-style FNV-1a of the
key: every village gets one or two terrain tags; each `sp_` tag goes to about 1.5% of villages inside one
or two regions; `aether_vein` to about 3% of villages; `coast` only to villages of port cities.

- [ ] **Step 1: Write the failing tests:** `fullscale_matches_free_catalogue` (the five files equal); `every_tag_present`; `no_nation_holds_all_specialties`; `every_village_has_a_terrain_tag`.
- [ ] **Step 2:** Run; expect failures.
- [ ] **Step 3:** Write the script, run it, copy the files.
- [ ] **Step 4:** Re-record `fullscale/turns.json` (`fes-golden record` for the full-scale run). Run the bench: `cd web/bench && npm run wasm && node run-bench.mjs`. Expected: worst < 1 s, average < 0.7 s. Set `ceiling.json` `worstMs` to the measured worst × 1.5, rounded up to 100 ms, never above 3000.
- [ ] **Step 5:** Engine gate, `fes-golden check`. Commit: `Full-scale world: catalogue goods and rule-made node tags`.

### Task 7: The three scenarios on the new goods

**Files:**
- Modify: `data/scenarios/s1_first_venture.ron`, `s2_shares_and_bonds.ron`, `s3_licences_abroad.ron`,
  `data/scenarios/README.md`, and the scenario tests that name old keys
  (`engine/fes-sim/tests/scenario_*.rs`, `scenario_play/`).
- Modify: the scenario loader (`engine/fes-sim/src/scenario/`) if it does not already reject unknown keys.

Mapping (keep each lesson, change the goods):
- S1 (first trade, a tools contract): the cheap good is `grain`; the contract good `g6_0` → `hand_tools`.
- S2 (shares and bonds in a tool workshop, facility 130): the workshop is a `toolsmith`; find its index in
  the new world and replace 130 with it, with a comment naming how it was found.
- S3 (licences abroad, `g19_0`): the licensed good is `solith_jewellery` (licensed, luxury). If no
  jewellery is made near the start in era 1, use `hand_tools`; the report says which and why.
- Good keys inside scenario text are written as `{key}` (`{hand_tools}`), place keys as today.

- [ ] **Step 1: Write the failing test** `scenario_unknown_key_names_it` (a scenario naming `g6_0` fails with a message containing `g6_0`).
- [ ] **Step 2:** Run; expect failure if the loader accepts it, else note it already passes.
- [ ] **Step 3:** Rewrite the three scenarios and their tests; retune targets until each golden scenario test passes with net profit ≥ 1.3 × target.
- [ ] **Step 4:** Engine gate, `fes-golden check`. Commit: `Scenarios: rewritten on the catalogue goods`.

### Task 8: Names in the web app

**Files:**
- Modify: `web/src/data/name-data/*.ts` (21 files), `web/src/data/name-types.ts`,
  `web/src/data/name-generator.ts`, `web/src/data/names.ts`, `web/src/assets/goods.ts`,
  `web/src/assets/manifest.ts` and `manifest.json` (goods keys), tests under `web/src/**/*.test.ts` that
  name `g*` keys.

**Interfaces:**
- Produces: `NameData.goods: Record<string, string>` and `NameData.facilities: Record<string, string>`
  (every catalogue key); `goodName(key)` and new `facilityName(key)` read them, falling back to the
  English table, then to the key humanised. Place names stay generated.
- `displayText(text)` replaces `{key}` tokens with the good's name (`{key@grade}` adds the grade) and place
  keys as today; it no longer matches `g\d+_\d+`.
- English and Korean names come from the catalogue spec; the other 19 languages are translated from
  English; the ten coined specialty names are written by sound.
- The synthetic qualifier and category-noun tables go; `curatedGoods` goes.
- The goods chip category in `assets/goods.ts` comes from the good's engine category, not a key regex.

- [ ] **Step 1: Write the failing tests:** `every_catalogue_good_has_a_name_in_every_language` (reads keys from `data/free/goods.csv`); same for facilities; `display_text_replaces_marked_tokens_only` (`"Buy {bread} and bread"` → `"Buy Bread and bread"` in English).
- [ ] **Step 2:** Run `npm test`; expect failures.
- [ ] **Step 3:** Implement and fill the 21 tables.
- [ ] **Step 4:** Web gate. Commit: `Web: catalogue goods and facility names in 21 languages`.

### Task 9: Whole-branch check

- [ ] **Step 1:** Engine gate, `fes-golden check` (all four), web gate, bench (worst < 1 s, average < 0.7 s, ceiling holds).
- [ ] **Step 2:** `git grep -n "g[0-9]\+_[0-9]\+\|iron_tools\|wheat\|fes-parity\|C# reference"` outside `Docs/superpowers/` history files, `Assets/` and `engine/fixtures/primitives.json`: no hits, or each hit listed in the report with why it stays.
- [ ] **Step 3:** Report with the bench numbers, the list of re-recorded fixtures per task, and anything left for step 3b (eras that change in play, household and industry demand kept apart, parallel factories founded by groups).

## Not in this plan (step 3b and later specs)

- The world's era changing during play, recipe change on upgrade, research.
- Household and industry demand kept apart per good (structure spec 6.9 item 4).
- Groups founding parallel factories; DEC-065 switched back on.
- Upgrades that cost goods, in two tracks.
- Goods icons (the asset session works from the catalogue spec).
