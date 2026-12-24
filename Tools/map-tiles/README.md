# Map tiles

`export_tiles.mjs` writes `map_tiles.csv` of a data folder: the hex map the client draws, as data for the engine.

```
cd web && npm ci && cd ..
node Tools/map-tiles/export_tiles.mjs data/free
node Tools/map-tiles/export_tiles.mjs data/fullscale
```

Options: `--web <folder>` (a client folder with its packages installed, default `web/`), `--out <file>` (default `<data folder>/map_tiles.csv`).

It bundles the client's generator (`web/src/map/hex_layout.ts`) with the esbuild that comes with Vite, gives it the nodes in the engine's order and the seed `free-1`, and writes one row per tile, sorted by `r` then `q`.

Format: a first line `# cols=<n> rows=<n> wrap=1 seed=<seed>`, a header, then `q,r,terrain,river,node`. `q, r` are axial, pointy-top; the column of a tile is `q + floor(r / 2)`. `river` is `1` or empty, `node` a key of `map_nodes.csv` or empty.

Run it again only when the node list, a parent or a tag in `map_nodes.csv` changes. The checked-in file is the source: the generator uses floating-point math, so another Node version may give another map.
