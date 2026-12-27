# Tile map, stage 1: map tool and data (plan)

Design: `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md` (7.1, 7.2, starting roads of 7.3, 7.8, "Tool" checks of 9, stage 1 of 10). Builder: Claude, on the lead's order of 2026-12-25. No approval step.

**Not touched:** `engine/`, `web/`, client code, `data/*/map_*.csv` (shipped), `data/tools/`, balancing values.

## Shape

`Tools/map-tiles/` holds everything. TypeScript that Node (22.18 or newer) runs as it is: no packages, no bundling.

| File | Content |
|---|---|
| `export_tiles.mjs` | command line: read a data folder, build, print the report, write the three files, exit 1 when a check fails |
| `gen/*.ts`, `hex_partition.ts` | copy of the client's generator (W21), changed: land size, sea strip, open sea, terrain by share |
| `tile_map.ts` | the tile file as an object |
| `world_data.ts` | CSV rows, the tree of places, ports and sea routes |
| `territory.ts` | landmass to continent, nations, zones of regions, holders |
| `sites.ts` | tiles of cities and villages |
| `tags.ts` | terrain tags from tiles |
| `roads.ts` | tile paths and the road web |
| `build.ts`, `search.ts` | the order of steps; the sizes and variants of the seed that are tried |
| `checks.ts` | works on the finished files only, not on the generator's state |
| `tests/*.test.mjs` | `node --test Tools/map-tiles/tests/*.test.mjs` |

`checks.ts` reads what was written, so a fault of any step shows, and a test can break a good map and see the refusal.

**Output** (`data/<set>/next/`), read by stage 2:

- `map_tiles.csv`: `# cols= rows= wrap=1 seed=`, then `q,r,terrain,river,node,holder,road,flow,shore`; empty or value as in the table of 7.1. `flow` counts the engine's `DIRECTIONS` (`fes-data/src/tiles.rs`): `(1,0) (0,1) (-1,1) (-1,0) (0,-1) (1,-1)`.
- `map_nodes.csv`: as shipped, with `tags`, `port`, `international_bank` and, on the small map, `tariff_permille` rewritten.
- `map_routes.csv`: water routes only.

## Tasks (each: test, code, commit, push)

1. **Generator copy and land.** Copy without the client's drawing code. Land by settlements and a stated number of tiles a place; a strip of open sea, turned to the edge; open sea told from lakes; rivers run on to water. *Check:* over several seeds no land crosses the edge, no lake is open sea, every river ends in water.
2. **Terrain.** Mountain, hills, forest, pasture by rank so that the shares of 7.1 come out; coast only at the open sea. *Check:* shares within the tolerance, coast touches open sea.
3. **Territory and sites.** Landmasses to keys by latitude; nations with a shore; cities core first, then villages within 3 tiles by the mix; port cities on the shore; holders by range. *Check:* rules on made-up small worlds; holders against a brute-force search.
4. **Tags, ports, routes, roads.** *Check:* tag cases by hand; paths against brute force; every settlement joined; water routes only between ports.
5. **Checks, report, command line.** Smallest size from 3 to 4 tiles a place that passes. *Check:* each rule broken once in a good map gives its refusal and exit code 1.
6. **Both data sets**, README, `.superpowers/sdd/m3-map/s1-report.md`.

If a rule cannot be met, it stays, the numbers go into the report, and the rest goes on.
