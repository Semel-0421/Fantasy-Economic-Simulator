# Map tiles

`export_tiles.mjs` makes the hex map of a data folder: land first, then nations, regions, cities and villages on it, then tags, ports, holders, roads and sea routes read off the result (design `Docs/superpowers/specs/2026-12-25-tile-territory-and-movement-design.md`, 7.1 to 7.3 and 7.8).

```
node Tools/map-tiles/export_tiles.mjs data/free
node Tools/map-tiles/export_tiles.mjs data/fullscale
```

It needs Node 22.18 or newer and no packages. It reads `map_nodes.csv` and `map_routes.csv` of the folder and writes `map_tiles.csv`, `map_nodes.csv` and `map_routes.csv` to `<data folder>/next`. It prints what it made and what it checked. If a check fails it writes nothing, names the faults and ends with code 1.

- `--out <folder>`: write (or read, with `--check`) another folder than `next`.
- `--check`: make nothing, only check the files that are there.

It tries land sizes from 3 to 4 tiles a place, for each a number of variants of the seed, and keeps the first map without a fault. The large map takes about a minute, the small one about three.

`map_tiles.csv`: a first line `# cols=<n> rows=<n> wrap=1 seed=<seed>/<size>`, a header, then one row per tile, sorted by `r` then `q`. `q, r` are axial, pointy-top; the column of a tile is `q + floor(r / 2)`.

| Column | Meaning |
|---|---|
| `terrain`, `river` | the ground; `1` or empty |
| `node` | key of the city or village on the tile, or empty |
| `holder` | key of the region, or of the nation for crown waste; empty on water |
| `road` | empty, `1` road, `2` paved, `3` highway |
| `flow` | direction a river leaves by, 0 to 5 in the engine's order of neighbours: `(1,0) (0,1) (-1,1) (-1,0) (0,-1) (1,-1)` |
| `shore` | `1` when the tile touches the open sea; a lake does not count |

The checked-in files are the source: the generator uses floating-point math, so another Node version may give another map. Run it on data that still lists its land routes: the paved ones become paved tiles, and a converted set no longer names them.

Tests: `node --test Tools/map-tiles/tests/*.test.mjs`

`gen/` and `hex_partition.ts` began as a copy of the client's generator in `web/src/map/`; the two are no longer kept alike.
