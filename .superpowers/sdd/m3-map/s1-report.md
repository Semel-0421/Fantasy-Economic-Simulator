# Tile map, stage 1: report

Builder: Claude (Opus). Plan: `Docs/superpowers/plans/2026-12-25-tile-map-stage-1.md`. The tool runs for both sets and all its checks pass. New files: `data/fullscale/next/` and `data/free/next/`, three each. The shipped files, the engine and `web/` are not touched.

## What the lead should know first

1. **The large map passes at the smallest size, 3.04 land tiles a place, with 14 to 19% waste.** The sketch in the design expected a size near 4. The difference: the tool lets the cities of a region stand near its core, so waste gathers between the regions.
2. **Almost half of the land is road (48% on both maps).** 1,500 settlements stand on 4,811 land tiles, and each has a road. The `road` column says only that a tile has a road, not where the road leads. If the engine joins every two neighbouring road tiles, as "a step between two road tiles" reads, the web has 3,904 links where the tool laid 2,427 (large map; 82 for 57 on the small one). To settle before stage 3: accept it, or give the file the directions of a road as it gives those of a river.
3. **The small map misses the terrain mix**: 38% forest for 25%, 12% plains for 25%. Half of its land touches the sea, and there low land can only be coast or forest (the rule of the generator). I apply the check of the mix only from 1,000 land tiles on; below that it is printed. The rules of the catalogue for the small map hold.
4. **One contradiction in 7.1.** The second tag is "the most frequent other terrain among the six neighbours", and "the `coast` tag means the sea". An inland village with two coast tiles beside it would get `coast` by the first text and touches no sea. I followed the second: neighbours never give `coast`. The other reading could change up to 98 villages of the large map and none of the small one. It is one condition in `tags.ts`.

## Report of the tool

`data/fullscale`:

```
grid: 143 x 101, seed free-1~137/3
land: 4811 tiles, 33.3% of the map, 3.04 a place
waste per continent: k0 14.2%, k1 18.5%, k2 15.7%, k3 16.3%, k4 14.7%
islands without a settlement: 2 tiles
terrain mix (target): plains 25.0% (25.0%), pasture 18.0% (18.0%), forest 25.0% (25.0%), hills 15.0% (15.0%), mountain 8.0% (8.0%), coast 9.0% (9.0%)
neighbouring land tiles of the same terrain: 74.6%
land tiles without a neighbour of their terrain: 1.0%
villages per terrain tag: plains 480, pasture 302, forest 421, hills 375, mountain 182, coast 322
villages per terrain of their own tile: plains 271, pasture 185, forest 328, hills 184, mountain 109, coast 173
villages with two terrain tags: 832 of 1250 (66.6%)
villages by steps from their city: 1: 475, 2: 335, 3: 440
tiles at the open sea: 747, lakes 91 tiles
ports: 25, with an international bank 5
water routes: 60
river tiles: 169
mean latitude: k2 (cold north) 34, k0 (temperate north) 26, k1 (warm north) 6, k4 (warm south) -0, k3 (temperate south) -26
road tiles: 2323, paved 0
roads between cities: 333, mean 4.6 tiles, longest 12 tiles, 2.13 weeks (k1n0r0c3-k1n0r1c4)
longest way by road from a village to its city: 1.62 weeks (k4n2r0c4v1)
villages whose way to their city crosses another region: 9
All checks pass. Written to data/fullscale/next
```

`data/free`:

```
3 tiles a place: does not hold the places (1459), land a place is not 3 to 4 (15), waste is under 10.0% (41), a terrain is missing on a continent (21), almost every village has two terrain tags (27), a colder continent is not 5 degrees farther from the equator (1), a terrain has under 2 villages (2), a continent lies in the wrong hemisphere (1)
3.1 tiles a place: does not hold the places (1455), waste is under 10.0% (44), a terrain is missing on a continent (23), almost every village has two terrain tags (28), a colder continent is not 5 degrees farther from the equator (1), land a place is not 3 to 4 (6), a continent lies in the wrong hemisphere (1)
grid: 40 x 24, seed free-1~469/3.2
land: 117 tiles, 12.2% of the map, 3.25 a place
waste per continent: aur 10.5%, bor 10.0%
islands without a settlement: 0 tiles
terrain mix (target): plains 12.0% (25.0%), pasture 17.9% (18.0%), forest 37.6% (25.0%), hills 15.4% (15.0%), mountain 7.7% (8.0%), coast 9.4% (9.0%)
neighbouring land tiles of the same terrain: 42.9%
land tiles without a neighbour of their terrain: 3.4%
villages per terrain tag: plains 5, pasture 6, forest 8, hills 9, mountain 5, coast 5
villages per terrain of their own tile: plains 3, pasture 4, forest 3, hills 5, mountain 3, coast 2
villages with two terrain tags: 18 of 20 (90.0%)
villages by steps from their city: 1: 5, 2: 3, 3: 12
tiles at the open sea: 58, lakes 0 tiles
ports: 3, with an international bank 1
water routes: 4
river tiles: 2
mean latitude: aur (temperate north) 10, bor (warm north) 3
road tiles: 56, paved 20
roads between cities: 10, mean 5.5 tiles, longest 8 tiles, 1.50 weeks (aur_n1_r1_c2-aur_n1_r2_c1)
longest way by road from a village to its city: 0.79 weeks (aur_n1_r1_c2_v1)
villages whose way to their city crosses another region: 0
All checks pass. Written to data/free/next
```

The lines before the grid tell why smaller sizes failed: the number of variants with each fault. "Does not hold the places" covers landmasses in the wrong hemisphere (1,245 of the 1,459 on the small map at size 3), land that does not split into the landmasses (193), continents too close in latitude (17) and a place without a tile (4).

## Choices (design section 11, or not said there)

- **Search.** Sizes 3.0, 3.1 ... 4.0; for each up to 300 variants of the seed `free-1` (1,500 on the small map); the first map without a fault is kept. The header names it: `seed=free-1~137/3`.
- **Land a place** counts all 1,580 (36) places with the offices, as the 1.66 of the design does. What a continent gets follows its settlements only.
- **Terrain** goes by rank, so the shares come out on a large map: highest land mountain, then hills; at the sea the driest low land is coast and the rest forest; inland the wettest is forest, the driest pasture.
- **Seam.** No land grows within one column of a chosen meridian; the map is turned so that it is column 0.
- **Climate.** A landmass must lie in the hemisphere of its key, and a colder continent at least 5 degrees farther from the equator than a warmer one of the same hemisphere. The design asks only for the order by latitude.
- **Zones.** Each nation's land is parted among its regions for the siting only. Holders follow the range rule.
- **Range rule.** Only settlements of the tile's own nation count, because the range never moves a national border.
- **Islands** without a settlement belong to the nearest nation. They do not count toward the 10% of waste.
- **Cities** stand at least 4 tiles apart. **Villages** go to the terrain that lags most behind its share among the villages (at least 12% each).
- **Roads.** Tree and "two nearest" go by time over open ground. Short roads are laid first, cities before villages.
- **Paving of the small map.** Its four paved city roads become road `2` along the way by road (20 tiles). Otherwise the paving would be lost with the land routes. A converted set no longer names them, so the tool must run on the data as it was before.
- **Ports of the large map** follow the overlay of `codex/v44-m2-cloud`: the continent's core city is the hub, each other nation has its port at the first city of its last region. Compared with the overlay: same ports, same hubs, same 60 routes, amounts times 100. The base fee inside a continent (10, now 1,000) is in the overlay and not in the table of 7.8.
- **River route of the small map** stays, with its ports, both on the open sea.
- **Limits of mine in the checks:** the mix within 3 points; "almost every village has two tags" from 90% on (the small map has exactly 90%, 18 of 20).
- **Generator.** TypeScript run by Node itself (22.18 or newer), no packages. `gen/` and `hex_partition.ts` are the client's code with the changes of the design.

## Checked

- 25 tests (`node --test Tools/map-tiles/tests/*.test.mjs`): ways, holders, distances and links against brute force on random small maps; tags by hand; each check of a finished map refuses a map broken in that point. Exception: "a village is over 3 weeks from its city" has no broken map of its own; it was seen to refuse one variant during a search.
- I broke 12 rules in the code on purpose. 11 were caught at once; the port of the hub's nation was not, its test was mended, and it is caught now.
- Strict type check with TypeScript 5: clean.
- Both maps made a second time: the files are the same byte for byte, with Node 22.24.
- The engine's present loader reads both new folders. By its own directions every `flow` leads to a river tile or water.

## Not checked

- No simulation was run on the new files; that is stage 3.
- No other Node version or processor. The generator uses floating point, so the checked-in files are the source.
- No comparison of the road web with the reach of merchants (share of city pairs within 8 weeks).
- The tests of the tool are not part of any CI workflow.
- `data/tools/tag-fullscale.mjs` still writes terrain tags by key. It must not be run after the switch; its terrain part can go in stage 3.

## Open points

1. Road links between neighbouring road tiles (point 2 above): for the lead, before stage 3.
2. `coast` from neighbours (point 4 above): confirm.
3. On the large map 9 villages reach their own city only through another region. The design asks for the number, not for a limit. By road these pay a toll on the way.
4. The small map takes about three minutes to make, since most variants put one of its two northern continents in the south. The large one takes about one.
