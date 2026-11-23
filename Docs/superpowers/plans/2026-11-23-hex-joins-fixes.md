# Hex Joins Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix what the first user acceptance of the hex joins found:
- the wrap-seam defect;
- hex outlines left by the grid and by coastal nation borders;
- land boundaries that still read as hex plates;
- identical feature decals;
- a dot lattice in the open ocean.

The CPU reference and the shader keep matching within the existing tolerance.

**Architecture:**
- The design of `2026-11-22-hex-joins.md` stands: the CPU reference `rasterize` (`hex_raster.ts`) is the specification, the GLSL port (`hex_shader.ts`) is baked once, and today's drawing is the fallback.
- This plan changes four things:
  - (1) an integer-wrap bug in the shader;
  - (2) terrain boundaries become a **domain-warped hex partition** (both sides wobble), replacing the one-sided precedence bands and the separate water band;
  - (3) water, hills ground and decals get new art rules;
  - (4) the grid and coastal nation borders are not drawn when joins are on.
- Web only.

**Tech Stack:** as in the parent plan: PixiJS 8.10.2 `Mesh` + `Shader`, GLSL ES 3.00, Vitest in Node, and the e2e fixture page `tests/e2e/joins.test.ts`.

**Spec:**
- First acceptance: `.superpowers/sdd/2026-11-22-hex-joins/task-4-report.md` and the sheet `web/test-results/hex-joins/acceptance/acceptance-sheet.png`.
- The user's follow-up request of 2026-11-23.
- Parent plan: `Docs/superpowers/plans/2026-11-22-hex-joins.md` (commits 1ea7393..a8dd42b).

**Facts found at a8dd42b:**

| Item | Finding |
|---|---|
| Seam defect | `7-wrap-seam-zoom-5.png`: half-hex light-green blocks left of x = W on every second row, in water and on land. Their colour is the `coast` art, which is index 0 of `BIOMES`. `hex_shader.ts:75` wraps columns with `wrapInt(i, n) = i - n * int(floor(float(i) / float(n)))`. For `i = n` (the even-row hexes whose `[W-14, W)` half belongs to column 0), a GPU float division may give 0.99999994. `col` then stays `cols`, and an out-of-range `texelFetch` returns 0, which is `coast`. The CPU reference uses exact integer `wrapHex`. `shader_matches_reference` has no region at the seam, so tests passed. |
| Boundaries | One-sided bands `D = BLEND_BASE 4 ± BLEND_AMP 3` lie only inside the lower-ranked hex. The higher hex keeps its exact outline, so hills and mountain read as plates. At zoom 2 the wave is about 2 screen px. |
| Grid | `drawTileCopy` strokes every hex, including ocean (`hex_draw.ts`: width 0.7, INK alpha 0.18). `map.ts:137` shows the grid when `cam.scale * 28 >= 10`. |
| Borders | `drawBorders` (`hex_draw.ts:74-89`) draws INK 4.5 + nation 2.5 on every edge where `other?.nation !== tile.nation`, including land→water (water has `nation -1`). So every coast gets a hex-shaped dark line over the ragged waterline. |
| Ocean | The visible lattice is the water pattern synthesised from `water.png` (period 112 × 96). `MACRO_AMP 0.1` did not hide it. |
| Decals | One fixed decal per feature terrain. The hills decal is four corner mounds, faded at the ring, over a brown median ground. |
| Noise | `noiseFine` RGBA8 256² carries R blend, G coast, B road; A is free. `noiseMacro` is 128². `noise_is_smooth` bounds the change to ≤ 0.08 per 0.25 px. |
| Budget | Bake on − off = 33 ms (limit 300). Shader vs reference: 100% within 3, mean ≤ 0.023. |

## Rulings

1. **Seam first.**
   - GLSL wraps columns with integer arithmetic only: `int wrapInt(int i, int n) { int m = i % n; return m < 0 ? m + n : m; }`.
   - Every `texelFetch` coordinate into `uHex` is clamped to the texture after wrapping, as a guard: `clamp(col, 0, cols - 1)`. An out-of-range read can never turn into `coast` again.
   - Seam tests cover the CPU reference, the shader-vs-reference comparison and the baked texture (Task 1).
2. **Boundaries: domain-warped partition, both sides.**
   - Warped point: `w = p + WARP_AMP · (nWX(p), nWY(p))`, with `nWX` and `nWY` from `noiseFine` R and G (2 octaves, cells 28 and 14 logical, periodic as before). `WARP_AMP = 6` logical.
   - The **terrain hex** of a pixel is `pixelToAxial(w)`, wrapped. Its local point is `w − centre`, and `d_k` = `edgeDistance(k, local)`.
   - Weights: own terrain 1. For each neighbour k of the terrain hex whose terrain T differs (water included), `c_k = 1 − smoothstep(0, F_T, d_k)`, with `F_T = FEATHER = 1.5` for land, and `0.35` when either side is water. `w_T = max` over T's edges.
   - Ground colour = `Σ w_T · ground_T(p) / Σ w_T`, which is order-free. On a shared warped edge both sides compute the same set {own: 1, other: 1, third: x}, so the colour is continuous at edges and corners by construction.
   - Precedence (`JOIN_PRECEDENCE`) no longer shapes the picture. It stays exported, used only by `rasterCounts`, unchanged.
   - **Injectivity:** `WARP_AMP · max|∇n| <= 0.9` (tested). The warp is then a smooth bijection, so no hex is lost and no island forms. The hex centre always keeps its own terrain, since `|warp| <= 6√2 < 13.9`.
3. **Coast on the warped partition.**
   - The waterline is the warped land/water edge itself; the separate water band (`COAST_BASE`, `COAST_AMP`) is removed.
   - Foam: `FOAM_ALPHA · (1 − smoothstep(0, FOAM_HALF, |d_W|))` on both sides, where `d_W` is the warped distance to the nearest edge between land and water.
   - Wet sand: `SAND_ALPHA · (1 − smoothstep(FOAM_HALF, 2.1, d_W))`, land side only.
   - Constants keep their values: `FOAM_ALPHA 0.7`, `FOAM_HALF 0.6`, `SAND_ALPHA 0.35`.
4. **Real-hex layers stay unwarped.**
   - Roads (6-bit masks, spokes, hub) and decals use the real hex `pixelToAxial(p)`.
   - Road alpha is multiplied by `(1 − waterWeight)`, so no road is drawn on water.
   - Decal alpha is multiplied by the normalised weight of the real hex's terrain, so a decal never sits on intruding foreign ground.
5. **Water is procedural, not the tile.**
   - `water(p) = mix(WATER_DEEP, WATER_LIGHT, smoothstep(-0.25, 0.65, nWater(p))) · macro`.
   - `nWater` comes from `noiseFine` A: 2 octaves, cells 18 and 9 logical.
   - `WATER_DEEP` is the per-channel median of `water.png`'s alpha-255 pixels; `WATER_LIGHT = WATER_DEEP` lightened by 12% toward white. If `water.png` is missing, the deep colour is `HEX_TERRAIN_COLOURS.water`.
   - The water slot of the ground atlas stays, filled with nothing new; the shader branches on `BIOMES` index 6.
6. **Hills are ground-dominant.** The hills ground is the pasture pattern tinted `HILLS_GROUND_TINT = 0.25` toward the hills median (not recoloured to it). The hills decal keeps its mounds. Forest and mountain grounds are unchanged.
7. **Decal variation per hex.** `decalTransform(q, r): { mirror: boolean; dx: number; dy: number; scale: number }` in `hex_join.ts`, all from `hash3` over the canonical hex:
   - `mirror = hash3(q, r, 11) & 1`;
   - `dx`, `dy` in `[-2, 2]` logical, in steps of 0.5;
   - `scale` in `{0.92, 0.96, 1.0, 1.04}`.
   - Decal texel: `local' = (local − (dx, dy)) / scale`, mirrored in x when `mirror`, nearest texel. The fade still uses the unjittered `dmin`.
   - Applies to forest, hills and mountain. A second crop variant is not added (it risks cut features).
8. **Grid off when joins are on.** With `stats.joins`, the grid `Graphics` gets no strokes. The grid bake is still made, empty, so `map.ts` is untouched. The fallback keeps today's grid.
9. **Coastal nation borders off when joins are on.**
   - With `stats.joins`, `drawBorders` skips every edge whose other side is water or missing, for both the nation line and the region dots.
   - Land-land nation and region borders are unchanged.
   - The coast is shown by the raster waterline and foam. Nation membership along the coast is still shown by the 0.12 tint.
10. **Matching and budget unchanged.**
    - Shader vs reference: at least 99.5% of pixels within 3 per channel, mean ≤ 0.5. This now includes two seam regions.
    - Bake on − off ≤ 300 ms (3000 on a software renderer).
    - Fixed seeds, no `Math.random`.
11. **Stats and counts.**
    - `transitions` becomes the number of unique land/land different-terrain hex pairs; `shores` the number of unique land/water pairs; `spokes` and `hubs` are unchanged.
    - `HexWorld.stats` gains `gridHexes` (hex copies stroked) and `coastBorderSegments`.

## Global Constraints

As in the parent plan, with these file permissions:
- **Modify:**
  - `web/src/map/hex_join.ts` (`decalTransform`);
  - `web/src/map/hex_raster.ts`;
  - `web/src/map/hex_shader.ts`;
  - `web/src/map/hex_noise.ts` (channel use);
  - `web/src/map/hex_patterns.ts` (hills ground, water colours);
  - `web/src/map/hex_gpu.ts` (only if the atlas or uniforms need it);
  - `web/src/map/hex_draw.ts` (grid, borders, stats);
  - their tests: `web/tests/hex_join.test.ts`, `hex_raster.test.ts`, `hex_patterns.test.ts`, `hex_gpu.test.ts`, `web/tests/e2e/joins.test.ts`, `web/tests/e2e/fixtures/joins.ts`.
- **Not touched:** `engine/`, `data/`, config, `web/src/sim/`, `web/src/map/map.ts`, `web/src/map/gen/*`, the manifest, `web/public/assets/*`, fixtures.
- **Success test:** `git diff --stat -- engine data web/public web/tests/fixtures web/src/map/map.ts web/src/map/gen` is empty at every commit.
- **Web gates** as in the parent plan: lint, typecheck, dup, the full vitest run with `BROWSER_CHANNEL=chrome`, `test:ui`, build + capture, smoke.
- **Git:**
  - Commit by path only.
  - Never stage `Packages/`, `ProjectSettings/`, `.serena/`, `.superpowers/`, `Docs/assets/*`, `web/public/assets/*`, `web/scripts/pixel-fit.mjs` or `test-results/`.
  - No push, stash, reset or branch switch.
  - Co-Authored-By trailer for the builder's model.
- **Thresholds:** a test threshold of the parent plan may change only where this plan replaces the rule it tests. Each such test is named in a task below.

## Review Focus

1. **Seam:** the integer wrap and the guard; seam tests in the CPU reference, the shader comparison and the bake (`seam_*`).
2. **Warp:**
   - `warp_is_injective`;
   - `colour_continuous_across_warped_edges`;
   - `corners_continuous`;
   - `boundary_is_not_hex_shaped`;
   - `junctions_leave_the_vertex`;
   - `hex_centre_keeps_its_terrain`.
3. **Coast:** foam on both sides, thin; sand on the land side only; no road on water (`coast_*`, `roads_avoid_water`).
4. **Art:** `ocean_has_no_lattice`, `hills_ground_is_grassy`, `decals_vary_per_hex`.
5. **Overlays:** `grid_off_when_joins`, `no_coast_border_when_joins`, with the fallback unchanged.
6. **Parity and budget:** `shader_matches_reference` on five regions (three old, two seam); `budget_on_vs_off`.
7. **Second user acceptance** (Task 5).

---

### Task 1: Wrap seam

**Files:** `web/src/map/hex_shader.ts`, `web/tests/hex_raster.test.ts`, `web/tests/e2e/joins.test.ts`, `web/tests/e2e/fixtures/joins.ts`.

- [ ] **Step 1: Write the failing tests.**
  - `hex_raster.test.ts` → `seam_reference_is_continuous`:
    - Free layout with the **real art** (as `real_art_reference_preview` builds it) at res 2.
    - For every raster row, compare the mean absolute RGB difference between column 0 and column `width − 1` with the mean over 50 interior adjacent column pairs of that row. Over all rows, the seam mean is at most 1.5 × the interior mean.
    - For every pixel in the band `x < 28` or `x > W − 28`, the terrain index used equals that of `wrapHex(pixelToAxial(p))`. Use `terrainAt(input, x, y)`, exported for tests; after Task 2 it returns the warped terrain hex.
  - `joins.ts` and `joins.test.ts`:
    - Add two comparison regions, 64 × full-height raster px: `x ∈ [0, 64)` and `x ∈ [W·res − 64, W·res)` of the free map at res 2. Shader vs reference with the Ruling 10 tolerance (`shader_matches_reference_at_seam`).
    - `seam_baked_is_continuous`: in the final baked texture, the mean absolute difference between columns 0 and `width − 1`, over all rows, is at most 1.5 × the mean of interior adjacent columns.
    - `seam_has_no_coast_index`: over the seam regions, no pixel of a water hex differs from the reference by more than 3 per channel.
  - Run them. The two shader tests must **fail** on a8dd42b, which confirms the diagnosis. If they pass, stop and report: the cause is then elsewhere.
- [ ] **Step 2: Fix** `wrapInt` and add the clamp guard (Ruling 1). Re-run; all pass.
- [ ] **Step 3:** `npm run lint; npm run typecheck; npm run dup`; the full vitest gate.
- [ ] **Step 4: Commit** `Map: fix the hex shader wrap at the world seam` with `git add -- web/src/map/hex_shader.ts web/tests/hex_raster.test.ts web/tests/e2e/joins.test.ts web/tests/e2e/fixtures/joins.ts`.

### Task 2: Warped boundaries and coast (CPU reference, then shader)

**Files:** `web/src/map/hex_raster.ts`, `web/src/map/hex_noise.ts`, `web/src/map/hex_shader.ts`, `web/tests/hex_raster.test.ts`, `web/tests/hex_gpu.test.ts`, `web/tests/e2e/joins.test.ts`.

**Interfaces:**
- `hex_raster.ts` exports:
  - `WARP_AMP = 6`, `FEATHER = 1.5`, `WATER_FEATHER = 0.35`;
  - `terrainAt(input, x, y): { hex: Axial; terrain: Biome }` (warped);
  - `weightsAt(input, x, y)` now returns `{ terrains: Partial<Record<Biome, number>>; foam: number; sand: number; road: number }` (normalised terrain weights).
- It removes `BLEND_BASE`, `BLEND_AMP`, `COAST_BASE`, `COAST_AMP`.
- `hex_noise.ts`: `noiseFine` channels R `warpX`, G `warpY` (cells 28 and 14), B road (unchanged), A water (cells 18 and 9). The `noiseMacro` tile is unchanged.

- [ ] **Step 1: Replace or adjust the tests** in `hex_raster.test.ts`. They are replaced because Rulings 2 and 3 replace their rules:
  - `blend_on_lower_side_only` → `colour_continuous_across_warped_edges`: on the free layout at res 1 with flat art, for 500 seeded pairs of horizontally adjacent pixels whose terrain hexes differ, the colour difference per channel is at most `maxColourDiff · (1/res) / FEATHER + 3`. That is the step a 1-px move can make through the feather.
  - `blend_continuous_at_corners` → `corners_continuous`: three-terrain synthetic corner; 12 points on each warped edge near the corner. The pixels 1 px either side differ by at most the same bound.
  - `no_islands` → `warp_is_injective`:
    - over a 1-px lattice of a 512 × 512 logical window, the Jacobian determinant of `p ↦ w` is > 0.1 everywhere;
    - `noise_is_smooth` in `hex_gpu.test.ts` is tightened to "max change ≤ 0.035 per 0.25 px" for R and G, so `WARP_AMP · max|∇n| ≤ 0.9`.
  - `hex_centre_keeps_its_terrain`: for every hex of the free layout, `terrainAt(centre).hex` is the hex itself.
  - `boundary_is_not_hex_shaped`, on the free layout:
    - for each unique land/land different-terrain hex pair, walk 16 points along the real shared edge. At each, find along the edge normal (±10 logical, 0.25 steps) where the dominant terrain switches; record the signed offsets.
    - The median over pairs of `(max − min)` offset is ≥ 5 logical px, and at least 80% of pairs have a range ≥ 3 px.
  - `junctions_leave_the_vertex`: for each hex vertex where three different terrains meet, locate the warped junction (the point within 10 px where all three weights are ≥ 0.3). The median distance from the real vertex is ≥ 2 logical px.
  - `coast_is_ragged`: unchanged assertion (std of the waterline depth ≥ 0.4), with the depth now measured to the warped land/water switch. Its range is `[-9, 9]` instead of `[0, 5]`.
  - `foam_is_a_thin_line`: the foam run along each normal is ≤ `2·FOAM_HALF + 0.5` logical px. Foam never exceeds `FOAM_ALPHA`. Sand weight is 0 on the water side.
  - `roads_avoid_water`: at every pixel whose water weight is ≥ 0.5, road weight · (1 − water) ≤ 0.5·`ROAD_ALPHA`.
  - `roads_are_continuous`, `ground_is_world_pattern` (all-plains layout, where the warp changes nothing), `deterministic`, `each_pixel_one_hex`, `wrap_is_continuous` and the seam tests: unchanged.
- [ ] **Step 2:** Implement Rulings 2 to 4 in the CPU reference; run the Node tests.
- [ ] **Step 3:** Port to GLSL in the same stage order, then run `joins.test.ts`. All five comparison regions must be within the tolerance.
- [ ] **Step 4:** Update `rasterCounts` and `stats_match_data` per Ruling 11.
- [ ] **Step 5:** Gates.
- [ ] **Step 6: Commit** `Map: warped terrain boundaries and coast`, adding the changed files by path.

### Task 3: Ocean, hills ground and decal variation

**Files:** `web/src/map/hex_join.ts`, `web/src/map/hex_patterns.ts`, `web/src/map/hex_raster.ts`, `web/src/map/hex_shader.ts`, `web/src/map/hex_gpu.ts` (if needed), `web/tests/hex_join.test.ts`, `web/tests/hex_patterns.test.ts`, `web/tests/hex_raster.test.ts`, `web/tests/e2e/joins.test.ts`.

**Interfaces:**
- `hex_join.ts`: `export function decalTransform(q: number, r: number): { mirror: boolean; dx: number; dy: number; scale: number }`.
- `hex_patterns.ts`:
  - `export const HILLS_GROUND_TINT = 0.25`;
  - `export function waterColours(tile: Rgba | undefined): { deep: number; light: number }`;
  - `buildArt` puts `waterColours` into `art.water` as `{ ground: deep, light }`. Extend `TerrainArt` with an optional `light?: number`.

- [ ] **Step 1: Tests.**
  - `ocean_has_no_lattice` (`hex_raster.test.ts`): on a synthetic all-water layout, 512 × 512 logical at res 1, real art. The normalised autocorrelation of the luminance is ≤ 0.3 at offsets (112, 0), (0, 96) and (112, 96), and ≤ 0.5 at every offset with 16 ≤ |offset| ≤ 200.
  - `water_is_procedural`: water pixels do not depend on the water pattern. Rasters with two different `water.png` crops but the same median give identical bytes.
  - `hills_ground_is_grassy` (`hex_patterns.test.ts`): the mean of the hills ground is 0.25 ± 0.05 of the way from the pasture mean to the hills median, per channel.
  - `decal_transform_is_stable_and_spread` (`hex_join.test.ts`):
    - stable per hex;
    - over the full-scale layout's mountain, hills and forest hexes, both `mirror` values occur at a share between 0.35 and 0.65;
    - at least 20 distinct `(dx, dy)` occur;
    - `scale` stays in the set.
  - `decals_vary_per_hex` (`hex_raster.test.ts`):
    - two adjacent mountain hexes with different transforms differ in their central 16 × 16 logical px by a mean of ≥ 10 per channel;
    - with equal transforms (found by search), they are equal;
    - the decal alpha is still 0 where `dmin < DECAL_EDGE`.
  - `joins.test.ts`: all five regions still match. Add a sixth region of open ocean, 192 × 192.
- [ ] **Step 2:** Implement Rulings 5 to 7 in the CPU reference, then GLSL. Decal sampling uses `floor` on the transformed texel coordinate in both; at most 0.5% of pixels may differ at texel boundaries.
- [ ] **Step 3:** Gates.
- [ ] **Step 4: Commit** `Map: procedural ocean, grassy hills and varied decals`.

### Task 4: Grid and coastal borders off when joins are on

**Files:** `web/src/map/hex_draw.ts`, `web/tests/e2e/joins.test.ts`, `web/tests/e2e/fixtures/joins.ts`.

- [ ] **Step 1: Tests** in `joins.test.ts`:
  - `grid_off_when_joins`: `stats.gridHexes` is 0 when on and equals the hex copy count when off. The baked grid texture is fully transparent when on (sum of alpha = 0).
  - `no_coast_border_when_joins`: `stats.coastBorderSegments` is 0 when on and > 0 when off. The land-land segment count is equal in both, recorded via `stats.landBorderSegments`.
  - `fallback_on_broken_shader`: unchanged; the fallback draws the grid and coastal borders as today.
- [ ] **Step 2:** Implement Rulings 8 and 9. `drawBorders` takes the joins flag through `Paint`.
- [ ] **Step 3:** Gates, including `tests/ui/hex.test.ts`. Its label-overlap and frame-time checks must still pass.
- [ ] **Step 4: Commit** `Map: no grid or coastal borders over joined terrain`.

### Task 5: Tuning, verification and second user acceptance

**Files:** constants only, if needed: `WARP_AMP`, `FEATHER`, `FOAM_ALPHA`, `HILLS_GROUND_TINT`, `WATER_LIGHT` lightening, `MACRO_AMP`.

- [ ] **Step 1:** Re-shoot the acceptance material with the Task 4 report's method (`targets.json`, zoom 0/2/5, contact sheet). Add the seam target (the world wrap at a coast and in open ocean) and the fallback set.
- [ ] **Step 2: Builder self-check.** Tune only within these bounds:
  - `WARP_AMP` 4 to 7, keeping `warp_is_injective` green;
  - `FEATHER` 1.0 to 2.5;
  - `FOAM_ALPHA` ≤ 0.85;
  - `HILLS_GROUND_TINT` 0.15 to 0.4;
  - water lightening 6 to 18%;
  - `MACRO_AMP` ≤ 0.1.
  Re-run `hex_raster.test.ts` and `joins.test.ts` after any change, and report every change.
- [ ] **Step 3:** Full gates. Report:
  - bake on − off, with the art, input and GPU split;
  - the six comparison regions' statistics;
  - `frame-times.json`.
- [ ] **Step 4: Second user acceptance.** **Pass** means all of these:
  1. Inside a same-terrain region no hex outline or tile edge is visible at zoom 2 (no grid when joins are on).
  2. Between different land terrains the boundary wobbles on both sides of the old hex edge, does not trace hex plates, and matches at corners.
  3. Coasts show a ragged waterline with a thin foam line, no white band and no hex-shaped dark border over the coast.
  4. Mountains, hills and forest read as varied feature clusters on continuous ground, with no rows of identical stamps at zoom 5. Hills read as grassy ground with mounds, not brown plates.
  5. Roads read as continuous lines at zoom 0 and as spokes with hubs at zoom 5, never drawn on water.
  6. No repeat or dot lattice is obvious at zoom 2, on land or ocean.
  7. **Seam:** at x = 0 / W, colours, coast and patterns continue at zoom 0, 2 and 5, with no bars and no brightness step.

  On "fail", the user names the item. The builder may adjust only the Step 2 constants; anything else goes back to the Planner.
- [ ] **Step 5:** The success-test diff is empty. If constants changed, commit `Map: tune hex join fix constants` by path.

## Open decisions (for the user)

- With joins on, the grid is gone entirely. If you want hex outlines for planning, a later plan can add a toggle (UI text and `map.ts`, so outside this plan).
- Coastal nation borders are gone with joins on; nations along a coast are shown only by the 0.12 tint. If that is too weak, the option is a nation-coloured wash along the land side of the warped waterline (a later plan).
- Decals vary by mirror, ±2 px offset and ±4–8% scale. Mirroring flips mountain lighting from upper-left to upper-right; judge it at item 4. The cure is hand-made decal variants (optional art in the parent plan).
