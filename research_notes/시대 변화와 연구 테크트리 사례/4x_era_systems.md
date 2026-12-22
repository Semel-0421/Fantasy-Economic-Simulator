# 4X and historical strategy games: era systems and era-advancing research

Scope note: the per-game metadata (studio, year, era names) not cited below is from my own background knowledge and is NOT sourced; I left it out unless a source backs it. Numbers marked [patch] are patch-dependent. Fandom wiki pages (civilization.fandom.com, ageofempires.fandom.com, humankind.fandom.com) returned HTTP 402 to fetches, so those were not read directly.

## Q1. Per-player era vs shared world era, and what each does to the player who is behind

### Takeaway
Designs split into three: (a) pure per-player era (AoE II/IV, Endless Legend, Rise of Nations, Humankind), (b) a shared meter that every player fills and that flips the era for all at once (Civ VII), (c) hybrids where each player researches alone but the first to enter an era locks the timeline for everyone (Millennia) or where a shared world clock only sets a scoring checkpoint (Civ VI). Shared designs punish laggards by removing content they have not reached; per-player designs let laggards stay on old content but cost them power.

### Cited Findings
- **Civ VII (Firaxis, 2025):** three Ages: Antiquity, Exploration, Modern. Each Age has its own Age Progress meter that rises a little every turn, rises faster with all players' actions, and gets extra from Legacy Path milestones; the Crisis unlocks at a threshold, and when the meter fills the Age Transition begins. The meter is effectively shared (all players' actions fill it) while tech trees, civic trees and Legacy Paths are tracked per player. — [CivFanatics Civ VII Ages](https://civfanatics.com/civ7/civ-vii-gameplay-mechanics/civilization-vii-ages/) (the page does not state "shared" explicitly; this is its implication)
- Civ VII: each Age can also be played alone for roughly 150-200 turns. — [CivFanatics](https://civfanatics.com/civ7/civ-vii-gameplay-mechanics/civilization-vii-ages/)
- Civ VII: each Age has crises that affect all players; crisis policy slots are per player and are filled with negative policies; the Antiquity crisis ends in a scripted event (large barbarian assault); the Modern Age has no crisis and no transition. — [CivFanatics](https://civfanatics.com/civ7/civ-vii-gameplay-mechanics/civilization-vii-ages/), [Wikipedia](https://en.wikipedia.org/wiki/Civilization_VII)
- **Civ VI (Firaxis, 2016; Rise and Fall 2018):** a "World Era" advances for everyone; at each new World Era the game compares your Era Score to Dark Age and Golden Age thresholds. Below the Dark threshold = Dark Age; between = Normal; above = Golden. Thresholds for the next era are set from your score at the moment of change. Historic Moments (new government, wonders, clearing barbarians, meeting civs) add Era Score. Dark Age to Golden Age in consecutive eras = Heroic Age (three dedications instead of one, extra loyalty). A Dark Age lowers the next threshold. — [Search summary of Civ VI sources: Digital Trends guide](https://digitaltrends.com/gaming/civ-vi-rise-and-fall-ages-guide) and [CivFanatics thread on era progression](https://forums.civfanatics.com/threads/does-everyone-go-through-each-era-at-the-same-time-under-r-f.625034/) (snippets only; exact threshold values were not found)
- Civ VI "Dramatic Ages" mode: Heroic Ages removed; Golden threshold rises by 3 per city after the capital; earning a Golden Age raises the next threshold by 5, a Dark Age lowers it by 10; +1 Era Score per tech or civic completed and per extra promotion; a Dark Age makes at least one city revolt into a Free City (capital safe); on Settler difficulty 5% of human cities and 30% of AI cities are lost, on Deity 40% of human and 10% of AI. — [Civilopedia: Dramatic Ages](https://www.civilopedia.net/rise-and-fall/concepts/dramaticages)
- **Millennia (Paradox / C Prompt, 2024):** 10 Ages; each nation researches its own way forward but "if you're the first person to enter an age, you also lock in that Age for the timeline"; others must follow that Age sequence. Age Rules apply globally while that Age leads. Other players see your Age-research progress and are alerted to the Age research closest to completion, so you can race for a preferred Age. — [Paradox dev diary: Ages part one](https://paradoxinteractive.com/games/millennia/news/ages-part-one)
- Millennia Age types: Historical (minimum tech count only), Variant (special requirements, sometimes met by accident; "what-if" branch, rejoins the next historical Age), Crisis (unique content, a disaster hits every nation; once requirements are met you are locked out of other Age options), Victory (Age 10 usually, some earlier "off-ramp" ones). Some conditions are hidden; example given: Plague depends on not dealing with Sanitation. — [Paradox dev diary](https://paradoxinteractive.com/games/millennia/news/ages-part-one), [search summary of press](https://videogames.si.com/features/millennia-first-look)
- **Humankind (Amplitude, 2021):** six major eras; in each era the player picks one of ten cultures (can switch each era), each with bonuses/penalties. Era change is per empire, gated by Era Stars. — [Wikipedia](https://en.wikipedia.org/wiki/Humankind_(video_game))
- **Endless Legend (Amplitude, 2014):** six eras, per empire, one era per nine techs researched (quest techs excluded); count is total techs, so an empire may reach a later era without finishing earlier-era techs. — [Endless Legend wiki: Research](https://endlesslegend.wiki.gg/wiki/Research)
- **AoE II (Ensemble/Forgotten Empires/World's Edge):** age is per player and purchased at buildings (see Q2). — [ageofempires.com](https://www.ageofempires.com/learn-to-play/advancing-aoe2/)
- **Rise of Nations (Big Huge Games, 2003):** per player; climbing one rung on all four Library tracks unlocks the ability to advance to the next age. — [PC Gamer retrospective, via search snippet](https://www.pcgamer.com/uk/reinstall-rise-of-nations)

### Inferences
- Shared-clock designs (Civ VII) cannot let a laggard stay in the old era; the cost is paid in lost content (military units are age-specific, obsolete buildings lose yield, obsolete policy cards removed). Per-player designs (AoE, Endless Legend) let laggards keep old content but leave them under-powered versus rivals.
- Millennia's "first to enter locks the timeline" is the one design that keeps research per nation but makes the content set shared; it creates a race and a hard cut-off for late nations.
- For a merchant-not-ruler economy sim, the closest analogues are a world-level era that changes recipe availability for all producers (Civ VII / Millennia lock-in) with per-facility adoption of the new recipes (per-owner upgrade), rather than a per-player tech race.

### Gaps
- Exact Civ VI Era Score thresholds and what triggers the World Era to advance: not found in readable sources.
- Civ IV and V era mechanics (they are cosmetic/tech-count-derived in my memory, but I found no source): not verified.
- Old World: search found no era system description (it uses a randomised tech-card deck and per-turn Orders; the sources do not describe eras). — [PC Gamer Old World preview](https://www.pcgamer.com/au/old-world-4x-preview/)

## Q2. What aging up costs, how long it takes, and whether it is one decision or many techs

### Takeaway
RTS games (AoE) make aging up one paid, timed purchase at one building. 4X games make it the sum of many techs (Endless Legend: 9 per era; Millennia: minimum techs + Age research) or of many milestones plus a global meter (Civ VII). Humankind uses a points threshold (7 era stars) that can be hit from many sources.

### Cited Findings
- **AoE II (DE):** Feudal 500 food; Castle 800 food + 200 gold; Imperial 1,000 food + 800 gold. Required buildings: Dark to Feudal = Lumber Camp and Mill (two buildings; the source lists them alongside); Feudal to Castle = Blacksmith and Stable; Castle to Imperial = two Castle Age buildings or one Castle. — [ageofempires.com Advancing](https://www.ageofempires.com/learn-to-play/advancing-aoe2/) (patch-dependent [patch])
- AoE II advance research times: not given by the official page; not found. — see Gaps
- **AoE IV (Relic/World's Edge, 2021):** Feudal 400 food + 200 gold, 3 m 10 s; Castle 1,200 food + 600 gold, 3 m 40 s; Imperial 2,400 food + 1,200 gold, 4 m 10 s [patch]. Age up = building a Landmark; each civ has two Landmark choices per age; same cost for every Landmark; one Feudal landmark makes techs researched there 50% cheaper and 50% faster. — [ProGameGuides / GameSkinny via search](https://progameguides.com/age-of-empires/how-to-advance-to-a-new-age-in-age-of-empires-iv/), [GuildOrder AoE4 wiki](https://guildorder.com/games/aoe4/wiki/age-progression-landmarks)
- **Endless Legend:** one era per 9 techs (see Q1); quest techs don't count. — [wiki.gg](https://endlesslegend.wiki.gg/wiki/Research)
- **Endless Space 2:** early-access forum posts say "any 10 technologies" per era, six techs per era per research group; the final released figures were NOT confirmed. — [Amplitude forum](https://community.amplitude-studios.com/amplitude-studios/endless-space-2/forums/65-general/threads/29859-how-many-techs?page=1) (early access, unreliable)
- **Humankind:** advance requires 7 Era Stars out of 21 available per era (7 affinities x 3 levels), from any source; advancing is optional and staying longer can earn more Fame; Neolithic-to-Ancient is claimed by two guides to need only 1 star, which conflicts with the wiki's 7. — [Humankind wiki via search](https://humankind.fandom.com/wiki/Era_Star), [GamesRadar](https://gamesradar.com/humankind-tips-guide), [GamePressure](https://www.gamepressure.com/humankind/ancient-era-how-to-advance/z0ec35)
- **Millennia:** three steps: research a minimum number of techs in the current Age, meet extra requirements of the next Age, then research the Age itself. Minimum count not given. — [Paradox dev diary](https://paradoxinteractive.com/games/millennia/news/ages-part-one)
- **Rise of Nations:** four Library tracks (Military = pop limit + military units; Commerce = commerce limit; Civics = city limit; Science = makes all research cheaper including other Library tracks), 7 levels each in a fan wiki; Science-first is the common strategy; final-age major techs are very expensive and slow. Advance to next age after one rung on all four tracks. — [Rise of Nations fan wiki via search](https://riseofnations.fandom.com/wiki/Military), [PC Gamer](https://www.pcgamer.com/uk/reinstall-rise-of-nations) (per-age cost table not found)
- **Civ VII:** age ends when the progress meter fills (no purchase). The end of the Technology and Civic trees also adds Age Progress. — [CivFanatics](https://civfanatics.com/civ7/civ-vii-gameplay-mechanics/civilization-vii-ages/), [CivFanatics Civ VII forum summary](https://forums.civfanatics.com/threads/gameplay-mechanic-discussion-ages.691392)
- **AoW4 (Triumph/Paradox, 2023):** research is in Tomes; higher-tier tomes unlock by count of completed tomes. A SteamDB patch note says tier 3 opens after four tier-1 tomes (rule changed from "two of previous tier"); tiers 4 and 5 also need affinity; counts of research projects needed per new tome disagree across sources (3 vs 4). — [SteamDB patch note](https://steamdb.info/patchnotes/11674441), [dbltap guide](https://www.dbltap.com/guides/age-of-wonders-4-all-tomes-of-magic) [patch]

### Inferences
- A "paid timed step at one building" (AoE) makes the era a visible, interruptible, raid-able decision; a "count of techs" (Endless Legend) makes it a smooth side effect with no moment of choice.
- Era thresholds based on total tech count (not per-era count) allow skipping old techs, which is the cheapest way to prevent a tech tree from forcing completion.

### Gaps
- AoE II and AoE IV age-up research durations for AoE II; AoE II Dark Age costs: official page silent, not found.
- Rise of Nations age-advance costs: not found.
- Civ VII numeric thresholds (turns/points per Age): not found.

## Q3. Catch-up rules and how strong they are

### Takeaway
Catch-up is implemented as (1) cheaper research for techs others already know (Civ IV, possibly others), (2) boosts that give a partial discount for doing an activity (Civ VI Eureka/Inspiration, 40% [patch]), (3) automatic passive stars (Humankind Competitive Spirit), (4) score thresholds that go easier after a Dark Age (Civ VI). Several designs have no explicit catch-up (Civ VII, Millennia).

### Cited Findings
- **Civ IV (Firaxis, 2005):** knowing civilizations that have a tech gives a beaker bonus (not a cost discount): multiplier = 1 + 0.30 x (known civs with tech / civs that started the game); example: 3 of 7 gives about 1.12. Costs are base cost x difficulty x map x speed modifiers, not by era; number of cities does not change tech cost. — [CivFanatics: Technology Research Explained](https://civfanatics.com/civ4/strategy/game-mechanics/technology-research-explained/); a forum thread gave about 11.43% per known civ, which conflicts and is not primary. Tech trading AI refusal is tied to number of known civs with the tech. — [CivFanatics forum search result](https://forums.civfanatics.com/threads/technology-research-explained.146163/)
- **Civ V (Firaxis, 2010):** community claims each additional city adds about 5% to tech cost (disputed whether linear or compounding). Not an official source. — [Steam discussion](https://steamcommunity.com/app/8930/discussions/0/4418677017728213314), [CivFanatics thread](https://forums.civfanatics.com/threads/how-bad-is-the-expansion-tech-penalty.496757/page-2)
- **Civ VI:** Eureka (tech) and Inspiration (civic) boosts: originally 50% of the cost, reduced to 40% in Rise and Fall (+10% for China or some dedications). The sources disagree on whether the percentage applies to base or current cost. — [Civilization wiki via search](https://civ6.gamepedia.com/Eureka), [CivFanatics: nerfed to 40%](https://forums.civfanatics.com/threads/rise-and-fall-eurkas-nerfed-to-40.627427/page-2) [patch]
- Civ VI era score: a Dark Age lowers the next era's threshold ("easier to climb out"); Heroic Age gives three dedications. — [Digital Trends](https://digitaltrends.com/gaming/civ-vi-rise-and-fall-ages-guide)
- **Humankind:** empires that fall behind receive a "Competitive Spirit" era star category that passively grants era stars each turn until the next era unlocks; these give no Fame. — [Humankind wiki via search](https://humankind.fandom.com/wiki/Era_Star)
- **Civ VII:** no catch-up described; Dark Age Legacy Option is the nearest item but is a penalty for a path with no progress, not a catch-up tool. — [CivFanatics](https://civfanatics.com/civ7/civ-vii-gameplay-mechanics/civilization-vii-ages/)
- **Millennia:** no formal catch-up; late players can join the strongest Faction via a Government choice; the first to complete the Space Race gets a reward. — [Paradox dev diary](https://paradoxinteractive.com/games/millennia/news/ages-part-one)
- **Rise of Nations:** Science track makes all Library research cheaper (an in-game catch-up for those who invest) — [fan wiki](https://riseofnations.fandom.com/wiki/Military)
- **AoE IV:** a Landmark can make techs researched there 50% cheaper/faster, but this is an economy of scale, not catch-up. — [ProGameGuides](https://progameguides.com/age-of-empires/how-to-advance-to-a-new-age-in-age-of-empires-iv/)

### Inferences
- The strongest published catch-up is Civ VI's 40-50% per-boost cost cut (but gated on doing a specific action); Civ IV's is mild (+30% x share of civs knowing, so up to +30% beakers when all known civs have the tech).
- For the target game, "known good already produced by other facilities lowers the cost of adopting the recipe" is the direct analogue of Civ IV's known-civs bonus and requires no ruler.

### Gaps
- Tech trading, espionage numbers (Civ IV/V/VI tech steal): not searched in depth; no sourced numbers.
- Old World and AoW4 catch-up: none found.

## Q4. Hard era transitions vs gradual ones: what players and designers say

### Takeaway
Civ VII's hard transition (reset of tech/civic trees, civ swap, age-specific units) was the single most criticised design choice; Firaxis partly reversed it in the May 2026 Test of Time update. Gradual systems (Endless Legend tech count, Humankind stars) draw less structural criticism but less drama.

### Cited Findings
- Critics found the three-age system plus civ-changing "divisive"; criticised it for separating civs into eras instead of one campaign. Months after release Steam players rated Civ VII "Mixed" with 48% recommending; Metacritic 79/100, OpenCritic 77% recommend; harshest criticism targeted the abruptness of the ages system. — [Wikipedia: Civilization VII](https://en.wikipedia.org/wiki/Civilization_VII)
- Firaxis 1.4 "Test of Time" update (19 May 2026) lets a player keep one civilization across all Ages ("Time-Tested" civ outside its Apex Age; choice at each transition). Firaxis said it had "heard loud and clear" that civ swapping was hard to swallow; Creative Director Ed Beach said the change was "personally challenging" because it was not in the original vision; Legacy Paths (called "railroady") are being removed completely. — [Civ VII patch 1.4.0 notes](https://civilization.2k.com/civ-vii/game-update-notes/2026-may-19-patch-1-4-0/), [PC Gamer](https://www.pcgamer.com/games/strategy/civilization-7s-game-changing-update-was-personally-challenging-for-its-creative-director-as-being-able-to-play-as-a-single-civ-wasnt-part-of-the-original-vision/), [GosuGamers review](https://www.gosugamers.net/entertainment/news/78465-review-civilization-vii-s-test-of-time-update-is-the-rejuvenation-it-needs)
- Civ VII what carries over: leader and attributes, Ageless buildings/wonders/unique quarters, Commander units with promotions, unlocked Traditions; resets: tech and civic progress, Legacy Path progress; reduced/removed: obsolete buildings' yields, obsolete policy cards, most age-specific military units; optional carryover of buildings to a city founded via a Legacy Option. — [CivFanatics](https://civfanatics.com/civ7/civ-vii-gameplay-mechanics/civilization-vii-ages/)
- Civ VII post-update: after a transition players now choose three Dedications from unlocked ones without spending points (Apple Arcade Test of Time notes). — [2K: Test of Time](https://civilization.2k.com/civ-vii/apple-arcade/test-of-time-update/)
- Civ VI Dark Age mechanics are optional ("Dramatic Ages") and cause city revolts; Dark Age = risk but gives powerful policies. — [Civilopedia](https://www.civilopedia.net/rise-and-fall/concepts/dramaticages)
- Millennia: Paradox says Variant and Crisis Ages are "based on the idea of being different", not reward/penalty; a Steam commenter reports the AI struggles with variant/crisis ages; PCGamesN calls the variant system the most appealing feature. — [Paradox dev diary](https://paradoxinteractive.com/games/millennia/news/ages-part-one), [PCGamesN review](https://www.pcgamesn.com/millennia/review)
- Civ VI Eureka: community debate over whether boosts are too strong and force "boost-chasing"; Firaxis cut 50% to 40%. — [CivFanatics: Eureka system thread](https://forums.civfanatics.com/threads/eureka-system-anyone-else-started-to-dislike-it.625210/page-2)
- Old World design intent: randomised tech choices presented like cards so each choice is interesting; one reviewer found linear science-to-tech unrealistic. — [PC Gamer Old World preview](https://www.pcgamer.com/au/old-world-4x-preview/)

### Inferences
- The cleanest lesson from Civ VII: a hard cut was accepted for tech/trees but rejected where it replaced the player's identity (civ swap). In a game where the player is a merchant, a hard era cut of recipes is lower risk if the player's capital (trade network, stock, reputation) carries over.
- A "crisis" before a transition (Civ VII, Millennia) is a way to make the cut feel earned; both are designed as a global event.

### Gaps
- No post-mortem/GDC talk found for era design in Civ VII, Humankind or Millennia beyond dev diaries and press.
- No sourced numbers for how Civ VII's age length (turns) is tuned.
- Civ IV, V, AoE II era criticism: not found in sources.
