# Sharing a place's carrying capacity over its ways out (short design)

Status: decided by the lead on 2026-12-25, under the user's order of that day to work without stops and to ask only where approved texts conflict. No approved text changes: the rule replaced here is a rule of the code, named as a fault in the M3 checklist (step 7) and in the tile map design (8.4, fault a). It is built in stage 3 of the tile map. Korean copy: `2026-12-25-capacity-share-design.ko.md`.

## Why

Today (`engine/fes-sim/src/agents/merchants/flow_job.rs`, `share_capacity`) every way out of a place gets the same part of the capacity of its merchant groups: capacity ÷ (ways out × travel weeks of the way). A way that carries nothing keeps its part, and the part is lost. The tile map gives a city more ways out (the villages along its roads and up to about five cities), so every part gets smaller while most ways carry little.

## Approaches

1. Equal parts among the ways that have at least one good worth carrying. Cheap, but a way with a small want still holds a full part, so the thinning stays.
2. **Parts by want (chosen).** Each way gets what it would carry; when that is more than the capacity, all are cut in the same proportion.
3. One pool for the place, best margin first. This is the market's own answer, but it needs a sort of all pairs of good and way every week, and without the sort the present loop would hand the pool to the first goods of the table. To look at again if rule 2 still starves trade.
4. Parts by what each way carried last week. No second pass, but new saved state, and a way without a part never starts.

## Rule

For each place and week, before anything moves:

1. For every way out that is open to the place's groups, the **want**: what would be carried on it if capacity had no limit, by the same test of margin and quantity as the move itself, summed over the goods as weight × travel weeks of the way (at least 1).
2. If all wants together fit in the capacity, every way gets its want.
3. If not, each way gets capacity × its want ÷ the sum of the wants, rounded down. What the rounding leaves is not used.
4. A way to another continent has no want while flow between continents is off, as today.

The budget of a way stays a weight, as today: its part ÷ its travel weeks.

## Checks (mechanical)

- The parts never sum above the capacity.
- A way without a want gets nothing, and adding such ways changes nothing for the others.
- With equal wants above the capacity the result equals today's equal parts.
- When the wants fit, nothing is cut.
- Two runs are equal; coins and goods are conserved.

## Cost and limits

- The want needs the test of margin once more for every pair of good and way. The builder may keep the wants of the first pass for the move.
- Stock that several ways want is counted for each of them. The parts are still in proportion between the ways.
- The time of the merchants' step is measured after the M3 merge.

## Not changed

The capacity itself, margins, tolls, the quantity of a good, and the order in which goods and ways are served.
