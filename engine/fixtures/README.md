# Golden fixtures

Recorded by the Rust engine (`fes-golden record`) and checked by `fes-golden check`. Do not edit by hand.
They began as exports of the C# reference simulation (frozen at `4bf3804`); C# parity ended 2026-11-15 and
`primitives.json` is the only file kept from the C# era (it is data-free, so `record` never rewrites it).

**Only `primitives.json` is here now.** The other files were removed on 2026-12-25, before the M3 merge, and are
recorded again on the merged tree with `record --all`; the sections below describe what it writes.

The sections below describe each file; the "C#" names in them are the field names the format kept.

## Record and check

```
cargo run --release -p fes-golden -- check  --fixtures fixtures                    # start.save sections, data hash
cargo run --release -p fes-golden -- check  --fixtures fixtures --steps            # step files
cargo run --release -p fes-golden -- check  --fixtures fixtures --runs --run <name> [--until <turn>]
cargo run --release -p fes-golden -- record --fixtures fixtures                    # data/, build/, runs/*/start.save
cargo run --release -p fes-golden -- record --fixtures fixtures --steps            # runs/*/steps/
cargo run --release -p fes-golden -- record --fixtures fixtures --runs [--run <name>] [--until <turn>]
cargo run --release -p fes-golden -- record --fixtures fixtures --all              # everything, about a minute
```

`record --all` also rewrites `fullscale/turns.json` (the full-scale world's hash at turns 0-11). The kept
runs, their seeds, config overrides, step turns and length are the `RUNS` table in
`engine/fes-golden/src/record_runs.rs`; a new run is added there.

**When to re-record.** Only when a plan step says so (rule 13 of `Docs/superpowers/agent-rules.md`): a
plan that changes game data (`data/free`, `data/fullscale`), rules or save layout names the step that runs
`record`, and its report lists every re-recorded file and why. A re-record that was not planned means the
engine changed behaviour: fix the engine, do not record over it. Recording on unchanged data and code
rewrites every file unchanged, except that step files may differ in compressed bytes only (their
decompressed content is identical); keep the committed ones when nothing else changed.

## JSON conventions (`ParityJson`)

- Objects: public instance fields, then public readable (non-indexer) properties, each in declaration
  (metadata token) order. Field and property names are the C# names.
- Enums as their names. Id structs (`NodeId`, `GoodId`, ...) as their `int Value`.
- `long`, `ulong` and `Fx` (its `Raw`) as **decimal strings**; 32-bit and smaller integers as numbers.
- Lists and arrays as arrays; dictionaries as objects.

## Files

### `primitives.json`

- `fx`: rows `{op, a, b, result}` (all decimal strings), 300 per op. Ops: `FromInt(a)`, `FromPermille(a)`,
  `RoundShift(a)` (unary, `b` is `"0"`), `FromRatio(a, b)`, `MulInt` (`Fx.FromRaw(a).MulInt(b)`: `a` is
  the Fx raw, `b` the integer), `MulIntRaw(a, b)` (`a` integer, `b` raw), and `+ - * /` on raws. `result`
  is a raw for ops returning `Fx`, the integer otherwise. Each op first takes every edge input (pairs for
  binary ops): `0, ±1, ±2^31, ±(2^31+1), ±(i64::MAX >> 16), ±0x8000`; then random inputs from
  `DetRandom(0xF1E5)` (a random 64-bit pattern shifted right 0..63 bits, random sign). C# arithmetic is
  unchecked, so shifts and products wrap.
- `fx_skipped`: inputs where C# threw `OverflowException` (not counted in the 300). See below.
- `det_hash`: `mix [[x, r]]`, `combine [[a, b, r]]`, `hash [[seed, turn, stream, entity, salt, r]]`
  (seed and r strings, the 32-bit arguments numbers), `of [[text, r]]` (r a number). 100 rows each.
- `det_random`: per seed `{seed, next_ulong, next_int_1000, next_fx01_raw, chance_300, spread_250_raw}`,
  each list eight draws from a **fresh** `DetRandom(seed)`.

### `data/`

- `config_effective.json`: `SimulationConfig.EffectiveValues` for the shipped data.
- `config_defaults_effective.json`: `SimulationConfig.Load(null).EffectiveValues` (every code default).
- `config_fields.json`: the shipped `SimulationConfig` object.
- `definitions.json`: `GameDatabase` `Categories, Goods, Recipes, Facilities, Events, MarketProfiles`,
  `Specialties` (rules for the tags listed in `specialties.csv`, in file order) and `Map {Nodes, Routes}`.
  `Facilities[].Recipe` is the full recipe object.
- `hashes.json`: `content_hash` (`GameDatabase.ContentHash`), `map_hash` (`MapDef.ComputeHash`),
  `data_hash` (`DetHash.Combine(content, map)`, the save header's), `config_hash` (`SimulationConfig.ComputeHash`).

### `runs/<name>/`

Kept golden runs (spec section 6): `Default_Seed1_ThirtyYears`, `Default_Seed2`, `Default_Seed3`, `NoBills`.

- `start.save`: `GameSimulation.Save` right after `Build()`.
- `turns.json`: `{name, seed, config, turns: [...], final_sha256_32}`. One entry per `AdvanceTurn`:
  `turn` is the clock turn after it (1-based count of turns run), `world_hash` is `WorldState.ComputeHash`,
  `sections` maps each persistent component key to the FNV-1a 64 hash of the bytes its `Write` produces
  (section bytes only, no key or version). `final_sha256_32` is the first 32 hex digits of SHA-256 of the
  final save, equal to the `GoldenRunTests` hash.
- `turn0.json`: `{world_hash, sections}` in the `turns.json` entry format, for the built world before any turn
  (`start.save` content). Hashes are decimal u64 strings.
- `steps/turn_<t>.bin.gz` (`Default_Seed1_ThirtyYears` only, t in 0, 1, 3, 51, 52, 53, 103, 104; `t` is
  the clock turn before the turn runs). Gzip of, little-endian, strings as .NET `BinaryWriter` strings
  (7-bit-encoded length prefix, UTF-8 bytes):

  ```
  bytes[8]  "FESSTEP1"
  i32       t
  i32 n, bytes[n]   the full save before the turn (same format as start.save)
  i32       record count
  record*:
    string  label          "system:<id>" after each system's Execute,
                           "dispatch:<SimPhase>" after each phase's event dispatch,
                           "clock" after the clock advance
    u64     world hash after this step
    i32     changed section count
    (string key, i32 version, i32 n, bytes[n] section bytes)*   sections whose bytes changed
  ```

  `StepFile::record` (`fes-sim/src/replay.rs`) runs one turn through `TurnPipeline::advance_observed`, which
  reports after each system, each phase's event dispatch and the clock advance. A section is listed when its
  bytes differ from the previous record. The files are gzip: the compressed bytes depend on the compressor,
  the content does not.

## Skipped Fx inputs

81 inputs threw `OverflowException` and are listed in `primitives.json` `fx_skipped` (op, a, b):
8 for `FromRatio` (the exact `decimal` path, used when |a| > i64::MAX >> 16, whose quotient does not fit
a `long`) and 73 for `MulInt` (the `decimal` path, used when |a| or |b| > 2^31, whose rounded product does
not fit a `long`; including the four `±(i64::MAX >> 16)` edge pairs). No other op threw: `/` by a zero raw
returns zero, and the other ops wrap silently. The Rust port must not be expected to match these inputs.

## Game data

`fes-golden` reads the game data (CSV files) from `<repo>/data/free` by default; `--data <dir>` overrides it.
The full-scale CSVs are in `<repo>/data/fullscale`.

### `build/` (Default_Seed1 built world, Plan 2)

- `nodes.json`: `{nodes, routes, outgoing}`. `nodes` is the `NodeTable` in built order: `key, level, parent,
  continent, core, child_start, child_count, children` (the CSR slice). `routes` is the `RouteTable`:
  `from, to, travel_turns, cost_per_unit, base_fee, terrain`. `outgoing` has one row per node:
  `out_start, out_count, routes` (route indices from `RouteIndex`). Not exported: `CoreStrength`, which is
  zero until classes are absorbed.
- `systems.json`: `{systems, modules}`. `systems` is every system in pipeline order (`id, phase, order`);
  `modules` is `ModuleOrder.Sort` of the default modules (`id, requires`).

## `written_roads/`

Not a record: the small map of before the tile map (2026-12-25), whose land routes are written by hand and whose tiles hold no roads. `fes_core::testing::written_roads_data_dir` lays it over the free data, for tests of a set without the road columns.
