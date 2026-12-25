# Tile map, stage 1: report

Builder: Claude (Opus). Plan: `Docs/superpowers/plans/2026-12-25-tile-map-stage-1.md`. The tool runs for both sets and all its checks pass. New files: `data/fullscale/next/` and `data/free/next/`, three each. The shipped files, the engine and `web/` are not touched.

The terrain was changed after the review: see "Terrain per continent" at the end. The reports of the tool below are of the maps as they are now; the counts in the points of the next section and under "Open points" are of the first maps.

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
waste per continent: k0 10.5%, k1 19.0%, k2 15.5%, k3 16.7%, k4 14.8%
islands without a settlement: 2 tiles
terrain mix (target): plains 25.0% (25.0%), pasture 18.0% (18.0%), forest 25.0% (25.0%), hills 15.0% (15.0%), mountain 8.0% (8.0%), coast 9.0% (9.0%)
terrain of k0: plains 24.9%, pasture 18.0%, forest 25.0%, hills 15.0%, mountain 8.0%, coast 9.0%
terrain of k1: plains 25.0%, pasture 18.0%, forest 25.0%, hills 15.0%, mountain 8.0%, coast 9.0%
terrain of k2: plains 24.9%, pasture 17.9%, forest 25.2%, hills 15.0%, mountain 8.0%, coast 9.0%
terrain of k3: plains 25.0%, pasture 18.0%, forest 25.0%, hills 15.0%, mountain 8.0%, coast 9.0%
terrain of k4: plains 25.1%, pasture 18.0%, forest 25.0%, hills 15.0%, mountain 8.0%, coast 8.9%
neighbouring land tiles of the same terrain: 72.6%
land tiles without a neighbour of their terrain: 1.2%
villages per terrain tag: plains 474, pasture 339, forest 465, hills 344, mountain 181, coast 313
villages per terrain of their own tile: plains 260, pasture 226, forest 328, hills 157, mountain 104, coast 175
villages of k0 per terrain tag: plains 40.8%, pasture 27.2%, forest 40.4%, hills 26.0%, mountain 12.4%, coast 26.4%
villages of k1 per terrain tag: plains 36.4%, pasture 28.8%, forest 32.4%, hills 26.0%, mountain 13.2%, coast 23.2%
villages of k2 per terrain tag: plains 37.6%, pasture 30.0%, forest 34.8%, hills 27.6%, mountain 13.2%, coast 25.6%
villages of k3 per terrain tag: plains 39.2%, pasture 23.2%, forest 43.2%, hills 28.0%, mountain 13.6%, coast 28.0%
villages of k4 per terrain tag: plains 35.6%, pasture 26.4%, forest 35.2%, hills 30.0%, mountain 20.0%, coast 22.0%
nations without a village of a terrain: plains 0, pasture 6, forest 1, hills 2, mountain 10, coast 0 of 25
villages with two terrain tags: 866 of 1250 (69.3%)
villages by steps from their city: 1: 453, 2: 329, 3: 468
tiles at the open sea: 747, lakes 91 tiles
ports: 25, with an international bank 5
water routes: 60
river tiles: 169
mean latitude: k2 (cold north) 34, k0 (temperate north) 26, k1 (warm north) 6, k4 (warm south) -0, k3 (temperate south) -26
road tiles: 2362, paved 0
roads between cities: 335, mean 4.6 tiles, longest 16 tiles, 3.09 weeks (k3n1r1c1-k3n1r1c2)
longest way by road from a village to its city: 1.46 weeks (k4n2r0c4v4)
villages whose way to their city crosses another region: 13
All checks pass. Written to data/fullscale/next
```

`data/free`:

```
3 tiles a place: does not hold the places (1460), land a place is not 3 to 4 (15), waste is under 10.0% (39), almost every village has two terrain tags (26), a colder continent is not 5 degrees farther from the equator (1), a terrain has too few villages on a continent (3), a continent lies in the wrong hemisphere (1)
grid: 40 x 24, seed free-1~1457/3.1
land: 114 tiles, 11.9% of the map, 3.17 a place
waste per continent: aur 10.9%, bor 10.2%
islands without a settlement: 0 tiles
terrain mix (target): plains 10.5% (25.0%), pasture 18.4% (18.0%), forest 39.5% (25.0%), hills 14.9% (15.0%), mountain 7.9% (8.0%), coast 8.8% (9.0%)
terrain of aur: plains 12.7%, pasture 18.2%, forest 38.2%, hills 14.5%, mountain 7.3%, coast 9.1%
terrain of bor: plains 8.5%, pasture 18.6%, forest 40.7%, hills 15.3%, mountain 8.5%, coast 8.5%
neighbouring land tiles of the same terrain: 37.1%
land tiles without a neighbour of their terrain: 8.8%
villages per terrain tag: plains 6, pasture 8, forest 10, hills 6, mountain 4, coast 4
villages per terrain of their own tile: plains 4, pasture 4, forest 3, hills 4, mountain 4, coast 1
villages of aur per terrain tag: plains 40.0%, pasture 30.0%, forest 50.0%, hills 30.0%, mountain 20.0%, coast 20.0%
villages of bor per terrain tag: plains 20.0%, pasture 50.0%, forest 50.0%, hills 30.0%, mountain 20.0%, coast 20.0%
nations without a village of a terrain: plains 0, pasture 0, forest 0, hills 0, mountain 0, coast 0 of 2
villages with two terrain tags: 18 of 20 (90.0%)
villages by steps from their city: 1: 7, 2: 4, 3: 9
tiles at the open sea: 55, lakes 0 tiles
ports: 3, with an international bank 1
water routes: 4
river tiles: 0
mean latitude: aur (temperate north) 17, bor (warm north) 12
road tiles: 47, paved 20
roads between cities: 10, mean 6.0 tiles, longest 12 tiles, 2.09 weeks (bor_n1_r1_c1-bor_n1_r2_c1)
longest way by road from a village to its city: 0.92 weeks (aur_n1_r2_c2_v1)
villages whose way to their city crosses another region: 0
All checks pass. Written to data/free/next
```

The lines before the grid tell why smaller sizes failed: the number of variants with each fault. "Does not hold the places" covers landmasses in the wrong hemisphere (by far the most on the small map), land that does not split into the landmasses, continents too close in latitude and a place without a tile.

## Choices (design section 11, or not said there)

- **Search.** Sizes 3.0, 3.1 ... 4.0; for each up to 300 variants of the seed `free-1` (1,500 on the small map); the first map without a fault is kept. The header names it: `seed=free-1~137/3`.
- **Land a place** counts all 1,580 (36) places with the offices, as the 1.66 of the design does. What a continent gets follows its settlements only.
- **Terrain** goes by rank within each continent, so the shares come out on every large one: highest land mountain, then hills; at the sea the driest low land is coast and the rest forest; inland the wettest is forest, the driest pasture.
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

- 27 tests (`node --test Tools/map-tiles/tests/*.test.mjs`): ways, holders, distances and links against brute force on random small maps; tags by hand; each check of a finished map refuses a map broken in that point. Exception: "a village is over 3 weeks from its city" has no broken map of its own; it was seen to refuse one variant during a search.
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

## Terrain per continent

Done after the review: no continent may lose a terrain. Both sets are made again and pass; their files in `next/` are new.

| | Before | After |
|---|---|---|
| Large map, header | 143 x 101, `free-1~137/3` | 143 x 101, `free-1~137/3` |
| Land a place | 3.04 | 3.04 |
| Waste k0, k1, k2, k3, k4 | 14.2, 18.5, 15.7, 16.3, 14.7% | 10.5, 19.0, 15.5, 16.7, 14.8% |
| Small map, header | 40 x 24, `free-1~469/3.2` | 40 x 24, `free-1~1457/3.1` |
| Land a place | 3.25 | 3.17 |
| Waste aur, bor | 10.5, 10.0% | 10.9, 10.2% |

**The small set changed too, into another map.** Its terrain is ranked anew as well, and the search now finds a map that passes at a smaller size. The large map keeps its coasts, heights and rivers; terrain, sites, roads and holders are new.

**What I chose.** The terrain is ranked within each continent instead of over all land; the islands nobody lives on are ranked together. The rules by which land gets its terrain stay. On the large map every continent so has the whole mix, and there is no lean by climate between continents any more. The climate still decides where within a continent a terrain lies.

Share of the land tiles, before → after (large map; the least is half the target: 12.5, 9, 12.5, 7.5, 4, 4.5%):

| | plains | pasture | forest | hills | mountain | coast |
|---|---|---|---|---|---|---|
| k0 | 26.3% → 24.9% | 17.7% → 18.0% | 18.1% → 25.0% | 22.9% → 15.0% | 5.2% → 8.0% | 9.8% → 9.0% |
| k1 | 23.5% → 25.0% | 12.3% → 18.0% | 38.2% → 25.0% | 12.1% → 15.0% | 6.3% → 8.0% | 7.7% → 9.0% |
| k2 | 26.9% → 24.9% | 31.5% → 17.9% | 5.8% → 25.2% | 15.3% → 15.0% | 7.2% → 8.0% | 13.4% → 9.0% |
| k3 | 33.6% → 25.0% | 28.5% → 18.0% | 11.1% → 25.0% | 12.2% → 15.0% | 6.0% → 8.0% | 8.6% → 9.0% |
| k4 | 14.8% → 25.1% | 0.1% → 18.0% | 51.2% → 25.0% | 13.0% → 15.0% | 15.3% → 8.0% | 5.6% → 8.9% |

Share of the villages that carry the tag, before → after (large map; at least 6%):

| | plains | pasture | forest | hills | mountain | coast |
|---|---|---|---|---|---|---|
| k0 | 39.6% → 40.8% | 29.2% → 27.2% | 31.2% → 40.4% | 33.6% → 26.0% | 11.2% → 12.4% | 26.4% → 26.4% |
| k1 | 36.4% → 36.4% | 25.6% → 28.8% | 37.2% → 32.4% | 23.2% → 26.0% | 12.8% → 13.2% | 22.0% → 23.2% |
| k2 | 40.4% → 37.6% | 34.4% → 30.0% | 17.6% → 34.8% | 33.2% → 27.6% | 13.6% → 13.2% | 28.8% → 25.6% |
| k3 | 48.8% → 39.2% | 31.2% → 23.2% | 27.2% → 43.2% | 27.2% → 28.0% | 12.0% → 13.6% | 28.8% → 28.0% |
| k4 | 26.8% → 35.6% | 0.4% → 26.4% | 55.2% → 35.2% | 32.8% → 30.0% | 23.2% → 20.0% | 22.8% → 22.0% |

Small map, land tiles (printed only, 114 tiles) and villages (10 a continent, at least 6%):

| | plains | pasture | forest | hills | mountain | coast |
|---|---|---|---|---|---|---|
| aur | 3.5% → 12.7% | 19.3% → 18.2% | 28.1% → 38.2% | 19.3% → 14.5% | 10.5% → 7.3% | 19.3% → 9.1% |
| bor | 20.0% → 8.5% | 16.7% → 18.6% | 46.7% → 40.7% | 11.7% → 15.3% | 5.0% → 8.5% | 0.0% → 8.5% |

| | plains | pasture | forest | hills | mountain | coast |
|---|---|---|---|---|---|---|
| aur | 20.0% → 40.0% | 30.0% → 30.0% | 30.0% → 50.0% | 50.0% → 30.0% | 30.0% → 20.0% | 20.0% → 20.0% |
| bor | 30.0% → 20.0% | 30.0% → 50.0% | 50.0% → 50.0% | 40.0% → 30.0% | 20.0% → 20.0% | 30.0% → 20.0% |

Nations without a village of a terrain:

| | plains | pasture | forest | hills | mountain | coast |
|---|---|---|---|---|---|---|
| Large map (25), before | 1 | 9 | 4 | 2 | 12 | 0 |
| Large map (25), after | 0 | 6 | 1 | 2 | 10 | 0 |
| Small map (2), before and after | 0 | 0 | 0 | 0 | 0 | 0 |

**Checks.** Both rules are checks of the tool, printed per continent, each with a broken map in the tests. The old check "a terrain is missing on a continent" (small map only) is gone, as the second rule covers it. The rules were seen to refuse the maps from before: forest on k2 and k3 and pasture on k4 by land, pasture on k4 by villages. The tests also fail when a limit is set to 0 or the ranking goes back to all land. Two old tests relied on chance features of the small map (a holder tile without a town, a river); they now choose their tile properly, the river one on the large map.

Worth knowing:

- The small map now has no river tile (2 before). Its water route by river stays, as it joins ports.
- On the large map the longest road between two neighbouring cities went from 2.13 to 3.09 weeks, and 13 villages (9 before) reach their city only through another region.

Verified: 27 tests of the tool, `--check` of both sets, strict type check, both maps made twice with the same bytes. With the new files in place, the tests of the map branch for the tile file and the tile state pass (`tiles`, `tiles_land`, `tile_state`, at `07e9eaab`).
