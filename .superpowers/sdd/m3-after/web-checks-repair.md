# The web checks pass again

Side order of 2026-12-27. `web.yml` had failed on every push since 2026-12-23, at `npm run typecheck`. Nothing under `engine/` and not `web/src/sim/types.ts` was changed; the types look right.

## What was wrong

| Step | Fault | Repair |
|---|---|---|
| typecheck | six kinds of articles had no text | `reports.*` for each in all 20 languages |
| typecheck | the sample article in `tests/ui/play.test.ts` had no `nation` | `nation: null` |
| test | **not in the order:** 16 of the 31 scenario texts had no translation in any of the 19 other languages | the 16 translations follow the English texts |
| test | `tests/labels.test.ts` named scenario 1's old town `k0n0r0c1` | `k0n0r1c1`, the town the scenario names now |

The last two stood behind the type errors: `npm test` had not run in the workflow since then. The scenarios were changed for the tile map (towns, the way to stop at) and for money in gold and silver, and `web/` was not brought along. A player would have read those texts in English.

**Kinds with a new text:** `Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`.

**The scenario texts.** The Korean ones are those of the native client (`Tools/v44/native/locale`) where it has them. In the other languages only the changed parts of the old translation were replaced: the towns, the amounts and their unit (gold coins), the road of scenario 3, the stop in scenario 1, and two passages of scenario 2 (who buys shares back, what to sell).

The sample sentence in `tests/scenario-i18n.test.ts` was still in the old form with coins. It passed untranslated, so it now has the engine's form and must come back in Korean.

## Checks

- `npm run lint`: no finding. `npm run typecheck`: exit 0. `npm test`: `Test Files 37 passed (37)`, `Tests 377 passed (377)`.
- In a checkout without the LFS images four more test files fail ("Invalid PNG signature" and the like). The workflow fetches them (`lfs: true`).

## Not checked

- No speaker of the languages has read the new texts.
- The page was not opened in a browser. The workflow itself has not run on this branch.
- The panel of the newspapers does not show the nation of an article about money. The type has it; showing it was not asked.
- Amounts inside a translated sentence stay in English ("1,500 gold"), because the engine writes them. The native client turns them into its language (`scenario-money-text`); `web/` does not.
