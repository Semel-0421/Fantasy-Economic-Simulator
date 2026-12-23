# Money and reward feedback ("juice") in games

Method note for the writer: "READ" means the page was fetched, but the fetch tool returns a small-model summary of it, so re-open a page before quoting it. "Snippet" means only a search-result summary was seen. Numbers from hobby repos, sound-pack sellers and tutorials are design choices by their authors, not standards.

## What do named talks and articles prescribe?

### Takeaway
The talks prescribe layering many small, independent feedback effects on one event. The survey literature frames this as "amplification" that signals how important an event is. Few talk-level millisecond values could be verified.

### Cited Findings
- "Juice it or lose it" (Jonasson & Purho) layers onto a plain Breakout clone: white flash on hit, ease-out/back/bounce tweens with random delays, squash and stretch, contact sounds (called the most cost-effective), particles, screen shake, a face on the paddle. Every effect is a separate toggle, so all-off and all-on can be compared — [gdad.wiki summary, READ](https://gdad.wiki/wiki/sources/source-juice-it-or-lose-it)
- The same summary gives demo-code ranges: freeze 0–320 ms, fade in/out 0–160 ms each, shake power 0–1. Freeze appears only in the code, not the talk — [gdad.wiki, READ](https://gdad.wiki/wiki/sources/source-juice-it-or-lose-it)
- Nijman's "The Art of Screenshake" (INDIGO Classes 2013) shows about 30 small tweaks on a dull shooter; the official numbered list was not retrieved — [video page, snippet](https://www.youtube.com/watch?v=AJdEqssNZ-U), [game-juice research file, READ](https://github.com/m4bwav/game-juice/blob/main/skills/juice-principles/RESEARCH.md)
- Pichlmair & Johansen survey (200+ sources): game feel has three domains, physicality (tuning), amplification (juicing), support (streamlining). Juicing communicates the importance of game events — [arXiv 2011.09201, READ abstract only](https://arxiv.org/abs/2011.09201)
- Swink's figures as relayed: about 100 ms for a response to fuse with its cause, and a correction cycle of about 240 ms — [game-juice research file, READ, secondhand](https://github.com/m4bwav/game-juice/blob/main/skills/juice-principles/RESEARCH.md)
- Hearthstone, GDC 2015 (Derek Sakamoto): "our game is UI"; physical, responsive UI; a sense that things are valuable; "flavor over efficiency" — [Game Developer, snippet](https://www.gamedeveloper.com/design/video-designing-an-immersive-user-interface-for-i-hearthstone-i-), [Animex write-up, snippet](https://doublejumpsite.wordpress.com/2016/02/11/animex-2016-blizzards-derek-sakamoto-on-hearthstones-ui/)
- Currency animation principles (consultancy article): show currency travelling into the wallet's UI location; make it hard to ignore; animate more pieces than the units granted; pair with strong audio — [Game Economist Consulting, READ](https://www.gameeconomistconsulting.com/the-best-currency-animations-of-all-time/)

### Inferences
- "Animate more coins than granted" applies to the number of sprites, not to the displayed number. The same article praises Brawl Stars for showing exactly the 13 units added, so the two points pull apart for small amounts.

### Gaps
- No Marvel Snap UI talk, no Game Maker's Toolkit transcript on money feedback, and no Swink book text were retrieved (not searched for Marvel Snap specifically).

## What parameters do implementations give for fly-to-counter and count-up?

### Takeaway
Real projects cluster at about 250–700 ms for routine count-ups, ease-out curves, and 10–50 ms stagger between coins. CountUp.js defaults to a much longer 2 s with easeOutExpo.

### Cited Findings
- Unity DOTween + UniTask: 0.01 s between coin spawns, 0.05 s between flight starts, flight ease `InBack`, spawn punch (0,30,0) with `InOutElastic`, counter reaction punch scale 0.5 over 0.1 s, count incremented as each coin arrives — [velog, READ](https://velog.io/@suhan0304/Unity-Coin-Collection-Animation-DOTween)
- Godot 4 tutorial: coin moves in 0.4 s then scales to zero in 0.1 s; popup scale and alpha 0.3 s in parallel; button scale 1.2 over 0.2 s with TRANS_BACK/EASE_OUT — [codingquests, READ](https://codingquests.io/blog/godot-4-tween-tutorial-juice)
- CountUp.js defaults: duration 2 s, easeOutExpo, smartEasingThreshold 999, smartEasingAmount 333. For jumps over the threshold it counts linearly to 333 short of the target in half the time, then eases the rest in the other half — [source, READ](https://raw.githubusercontent.com/inorganik/countUp.js/master/src/countUp.ts)
- DOTween offers `DOCounter` for tweening numbers in TextMeshPro — [docs, snippet](https://dotween.demigiant.com/documentation.php)
- GSAP pattern: tween `innerText` with `snap` to whole numbers (one example: 3 s, snap 5) — [CodePen results, snippet](https://codepen.io/snorkltv/pen/NWRGwYQ)
- Web board game: count takes 400 ms up to a delta of 200, 700 ms above, `power3.out`; signed delta floats 14 px up and fades over 900 ms; number pulses 240 ms; instant under reduced motion — [PR 477, READ](https://github.com/rarpavel/board-economy-game/pull/477)
- Web HUD: about 250 ms cubic ease-out via requestAnimationFrame; a new change retargets from the value on screen; deltas under 4 skip the tween; 600 ms flash, gold for gain and red for spend; snaps and no flash under reduced motion — [PR 130, READ](https://github.com/ImpendingDoom28/layer-containment/pull/130)
- Web squash keyframes: 0.88 → (1.05, 0.92) at 50% → (0.99, 1.02) at 72% → 1, 0.42 s, `cubic-bezier(0.22,1,0.36,1)`; spring `cubic-bezier(0.34,1.56,0.64,1)`; particle burst 14 particles, 120 px spread, size 10 px, life 0.55–0.95 s, -30 px upward bias — [valdemird, READ](https://valdemird.com/blog/game-feel-on-the-web/)
- Balatro-style web digit roll: 0.4 s, `cubic-bezier(0.34,1.56,0.64,1)`, digits staggered 0/50/100/150 ms. These are the article author's illustrations, not game values — [blakecrosley, READ](https://blakecrosley.com/guides/design/balatro)
- NumberFlow (odometer-style web component): a docs mirror says its default transform timing matches a spring of 0.9 duration, zero bounce — [context7 mirror, snippet](https://context7.com/websites/number-flow_barvian_me/llms.txt?tokens=10000). A Flutter port (not the JS library) uses 600 ms transform and spin, 350 ms opacity — [pub.dev, snippet](https://pub.dev/documentation/number_flow)
- Use `font-variant-numeric: tabular-nums` so digits keep width; do not put a count-up inside an `aria-live` region — [Tabler docs, snippet](https://docs.tabler.io/ui/plugins/countup)

### Inferences
- A workable web starting point: 8–15 coin elements, 30–50 ms stagger, 400–600 ms flight, counter increments and punches (about 1.05–1.2) on each arrival, total under about 1.2 s. This is a synthesis of the values above, not a sourced standard.
- Keep the real balance as the state of truth and animate only the displayed value; retarget on interruption (PR 130).

### Gaps
- No source gave a recommended coin count, arc height or bezier for coin flight. The GSAP search found no coin-fly example.

## How do well-known games show money gain?

### Takeaway
Verifiable detail exists for Balatro, Vampire Survivors, Peggle, Mario and a few mobile games. It is thin or absent for most others on the list.

### Cited Findings
- Balatro: LocalThunk rebuilt the rotate/scale "juice" jiggle first when resuming the project — [PC Gamer, snippet](https://www.pcgamer.com/games/localthunk-gave-up-making-balatro-for-3-months-but-resumed-because-i-was-bored-but-the-internet-was-out-so-i-couldnt-play-rocket-league/); numbers tick up with escalating sounds, and LocalThunk calls the beat-the-blind flame effect a proudest feature, made in one night — [GamesRadar, snippet](https://www.gamesradar.com/games/roguelike/after-winning-big-at-the-game-awards-and-taking-hours-of-our-time-in-2024-balatro-creator-reveals-their-most-productive-night-resulted-in-one-of-the-games-most-satisfying-features/)
- Balatro secondary breakdown: rising notes C D E F G per scored card, extra "ka-ching" for multiplier, shake scaled by score (≤1,000: 0.2 s ~2 px; >1,000: 0.3 s ~4 px; >10,000: 0.5 s ~8 px ±1°), gold #f0c040 for money. Author's illustrations, unconfirmed — [blakecrosley, READ](https://blakecrosley.com/guides/design/balatro)
- Balatro speed: players use the game speed setting (up to 4x); some still want more, others say max hides interactions — [Steam forum, snippet](https://steamcommunity.com/app/2379780/discussions/0/4346606879508270539)
- Vampire Survivors: Galante liked a slot game's chest jingle but found its animation did not live up to it, so built an over-the-top chest (coin fountains, reel bands, gold tallying while symbols scroll, 1–5 items) matched to the sound — [TheXboxHub, snippet](https://www.thexboxhub.com/the-treasure-chest-trick-behind-vampire-survivors/), [JB Oger, snippet](https://jboger.substack.com/p/the-secret-sauce-of-vampire-survivors)
- Peggle: the final-peg "Extreme Fever" name came from pachinko "Fever!" callouts and the team chose maximum drama — [PC Gamer, snippet](https://www.pcgamer.com/the-making-of-peggle/2/) (a direct fetch did not show this passage); camera zooms on the ball, action slows, "Ode to Joy" plays — [BG Daily News review, snippet](https://bgdailynews.com/2009/05/04/player-two-extreme-fever-a-peggle-review/)
- Mario coin: two notes, B then a higher E — [Game Audio Lookout, snippet; fetch failed 403](https://medium.com/game-audio-lookout/musical-sound-effects-in-the-super-mario-series-b14872fb2d94); an Arduino recreation uses B5 short then E6 long — [UC Berkeley lab, snippet](https://courses.ischool.berkeley.edu/i262/s13/content/chan/lab5-super-mario-coin-bank.html)
- Clash Royale: gold flows to the balance with audio suggesting many coins; straight-line flight weakens impact — [Game Economist, READ](https://www.gameeconomistconsulting.com/the-best-currency-animations-of-all-time/)
- Brawl Stars: currency pauses mid-flight, spreads around the portrait, then enters the bar; shows exactly 13 units — [same, READ](https://www.gameeconomistconsulting.com/the-best-currency-animations-of-all-time/)
- Mobile Legends Adventure: fewer than 200 gems shown for 200 rewarded and a single-gem sound, so it feels small. Beatstar: coins flip, spin and catch light; each currency has its own sound. Game Dev Tycoon: icons fly to UI but read as points, weak sound. Spyro: gems become bouncing numbers, with a pull-in zone — [same, READ](https://www.gameeconomistconsulting.com/the-best-currency-animations-of-all-time/)
- Luck be a Landlord added a Counting Speed setting (v0.10.0) and a separate Menu Speed (v0.11.0) — [fandom wiki, snippet](https://luck-be-a-landlord.fandom.com/wiki/V0.10.0)

### Inferences
- For a trading game, the Brawl Stars and Clash Royale cases suggest: flight from the sold item/sale button to the wallet, spread paths, a short hang before landing.

### Gaps
- Nothing reliable found for money feedback in Slay the Spire, Hades, Stardew Valley, Animal Crossing, Cookie Clicker, AdVenture Capitalist, Zelda rupee counter timing, Candy Crush, Monster Train, Dave the Diver, Dorfromantik. These need video frame analysis; do not describe them from memory without saying so.

## What does audio literature say about coin/cash sounds?

### Takeaway
The common recipe is one semitone up per pickup in a streak, a cap of 8–12, reset after 0.6–1.6 s, overlapping voices and slight random detune. It comes from indie developers and sound sellers, not formal research.

### Cited Findings
- +1 semitone per coin (`pow(2, n/12)`), 0.6 s reset, 12-semitone cap, 4 round-robin players so a ringing coin is not cut off — [Ambience Forge devlog, READ](https://adielfru.itch.io/ambience-forge-procedural-sound-generator-rain-wind-fire-sword-explosion-laser/devlog/1827376/coin-combo-pitch-ladder-a-laser-that-does-not-machine-gun-your-ears-godot-4-45-lines)
- Same source, for another repeating sound (laser): 45 ms cooldown, max 3 voices, random pitch 0.95–1.05 — [READ](https://adielfru.itch.io/ambience-forge-procedural-sound-generator-rain-wind-fire-sword-explosion-laser/devlog/1827376/coin-combo-pitch-ladder-a-laser-that-does-not-machine-gun-your-ears-godot-4-45-lines)
- Streak window 45 fixed steps (0.75 s), capped at 8 semitones, reset on level load and retry — [super-mango-editor PR 404, READ](https://github.com/jonathanperis/super-mango-editor/pull/404)
- Alternative to chromatic: repeating C D E G A, sixth hit returns to the first; demoed at 160 ms and 360 ms spacing — [Clinkstep devlog, READ](https://pipstitch-tools.itch.io/clinkstep/devlog/1894757/clinkstep-10-make-a-50-coin-streak-sound-like-it-keeps-climbing-in-godot-4)
- Web synth: base 360 Hz, +16 Hz per streak step, cap 24, ±4% detune, 12 ms attack, reset after 1.6 s; tiers at 10/20/30/50 add burst count (8 + tier×5), spread (80 + tier×35), flash (0.07 + tier×0.025), shake only from tier 3 — [valdemird, READ](https://valdemird.com/blog/game-feel-on-the-web/)
- Distinct sound per currency lets players identify it by ear; a light or single-gem sound makes a large reward feel small — [Game Economist, READ](https://www.gameeconomistconsulting.com/the-best-currency-animations-of-all-time/)
- Slot research: celebratory sounds on net losses raise win overestimation; 96 players, 28 wins and 28 disguised losses; overestimation occurred with sound on and off but more with sound — [Waterloo news, READ](https://uwaterloo.ca/news/what-does-winning-sound-you); 24% vs 15% — [search summary of the same study, snippet](https://uwaterloo.ca/news/news/music-gamblers-ears)

### Inferences
- Honesty rule for a trading game: a sale at a loss should not play the profit fanfare. Play a neutral "cash received" sound and reserve the celebratory layer for net profit.
- Time each tick to coin arrival, not coin launch.

### Gaps
- No source gave a measured audio-visual offset tolerance or a layering spec (attack/body/tail) for cash sounds.

## What warns about overuse, accessibility and repeated actions?

### Takeaway
Frequent actions need shorter, subtler, cancellable motion; reduced-motion must have an instant path; flashes stay at or under 3 per second. Research suggests medium-to-high juice beats both none and extreme.

### Cited Findings
- Frequent animations should be subtler and shorter; "too long" is far more common than too short — [NN/g, READ](https://www.nngroup.com/articles/animation-duration/)
- Avoid adding motion to frequent interactions; make motion optional and never the only channel; let people cancel it rather than wait — [Apple HIG Motion, READ](https://developer.apple.com/tutorials/data/design/human-interface-guidelines/motion.json)
- WCAG 2.3.1: no more than three general or red flashes per second, or below the area threshold (341×256 CSS px reference) — [W3C, READ](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html)
- XAG 117: let players disable or pause moving/flashing content and camera shake; Halo Infinite offers 0–100% sliders for shake and full-screen effects — [Microsoft Learn (archived page), READ](https://learn.microsoft.com/en-us/gaming/accessibility/xbox-accessibility-guidelines/117)
- Kao 2020 (as cited by others): medium and high juiciness beat both none and extreme on experience, motivation, play time and performance — [secondary citation, snippet](http://www.diva-portal.org/smash/get/diva2:2013832/FULLTEXT01.pdf)
- Hicks et al., CHI PLAY 2019 (40 and 32 participants): embellishments raise visual appeal, affect competence only in some conditions — [ACM, snippet](https://dl.acm.org/doi/10.1145/3311350.3347171)
- Hidden cost of long reveals: Balatro players complain even with speed options — [Steam forum, snippet](https://steamcommunity.com/app/2379780/discussions/0/4346606879508270539)
- Screen shake can become distracting and draw criticism if overdone — [forum comments, READ](https://makegamessa.com/discussion/comment/16542)

### Inferences
- Anti-patterns for this game: blocking the next sale until coins land; replaying a full sequence on every rapid sale (merge into one running count instead); showing a number that does not equal the real balance after the animation ends; gold celebration on a net loss.

### Gaps
- No study specific to "reward fatigue" from money feedback was retrieved. "Input blocking" is covered only by Apple's cancel-motion advice.

## What do UX motion guidelines say about duration and easing?

### Takeaway
UI feedback is about 100 ms for simple changes, 150–300 ms for transitions, rarely above 400 ms, ease-out to enter and ease-in to exit. Count-ups and coin flights are celebratory and often run longer, so they must not block.

### Cited Findings
- NN/g: 100–500 ms range, most 100–400; simple feedback ~100 ms; modal 200–300 ms; large moves up to 400; enter 300 vs exit 200–250; ease-out in, ease-in out, no linear — [NN/g, READ](https://www.nngroup.com/articles/animation-duration/)
- Material (M1): mobile ~300 ms, enter 225, exit 195, full-screen ~375, desktop 150–200, over 400 may feel slow; standard `cubic-bezier(0.4,0,0.2,1)`, decelerate `(0,0,0.2,1)`, accelerate `(0.4,0,1,1)`, sharp `(0.4,0,0.6,1)` — [Material, READ](https://m1.material.io/motion/duration-easing.html)
- Apple HIG: brief, precise feedback animation tied to the action; no numbers — [Apple, READ](https://developer.apple.com/tutorials/data/design/human-interface-guidelines/motion.json)

### Inferences
- M1 is the old Material spec; Material 3 tokens were not checked.

### Gaps
- None beyond the above.

## Summary table (all items)

| # | Category | Game or source | Year | On screen | Concrete numbers | Lesson | Verification | URL |
|---|---|---|---|---|---|---|---|---|
|1|guideline|Juice it or lose it|2012|Stacked toggleable effects|freeze 0–320 ms, fades 0–160 ms (code)|Layer many small effects|READ (summary)|https://gdad.wiki/wiki/sources/source-juice-it-or-lose-it|
|2|guideline|Art of Screenshake|2013|Shooter improved step by step|~30 tweaks|Incremental layering|snippet|https://www.youtube.com/watch?v=AJdEqssNZ-U|
|3|guideline|Pichlmair & Johansen survey|2020|—|200+ sources|Juice signals event importance|READ (abstract)|https://arxiv.org/abs/2011.09201|
|4|guideline|Swink (secondhand)|n/a|—|~100 ms fusion, ~240 ms correction|Respond within ~100 ms|READ (relay)|https://github.com/m4bwav/game-juice/blob/main/skills/juice-principles/RESEARCH.md|
|5|guideline|Hearthstone UI talk|2015|Physical, tactile UI|none|Make things feel valuable|snippet|https://www.gamedeveloper.com/design/video-designing-an-immersive-user-interface-for-i-hearthstone-i-|
|6|fly-to-counter|Currency principles article|n/a|Currency moves into wallet UI|none|Never just bump the balance|READ|https://www.gameeconomistconsulting.com/the-best-currency-animations-of-all-time/|
|7|fly-to-counter|Clash Royale|n/a|Chest gold to balance|none|Straight lines look weak|READ|same as 6|
|8|sequencing|Brawl Stars|n/a|Pause mid-air, spread, then land|13 shown = 13 added|Hang time, honest count|READ|same as 6|
|9|anti-pattern|Mobile Legends Adventure|n/a|Few gems, thin sound|<200 shown for 200|Scale show to reward|READ|same as 6|
|10|sound|Beatstar|n/a|Spinning, glinting coins|none|One sound identity per currency|READ|same as 6|
|11|anti-pattern|Game Dev Tycoon|n/a|Icons fly to UI|none|Icons must read as money|READ|same as 6|
|12|fly-to-counter|Spyro|n/a|Gems pulled in, bouncing numbers|none|Pickup magnet|READ|same as 6|
|13|fly-to-counter|DOTween + UniTask demo|n/a|Coins spawn, fly, counter punches|0.01 s / 0.05 s stagger; InBack; punch 0.5, 0.1 s|Count per arrival|READ|https://velog.io/@suhan0304/Unity-Coin-Collection-Animation-DOTween|
|14|fly-to-counter|Godot tween tutorial|n/a|Coin moves, shrinks; popup grows|0.4 s + 0.1 s; popup 0.3 s; button 1.2/0.2 s Back-out|Short chained tweens|READ|https://codingquests.io/blog/godot-4-tween-tutorial-juice|
|15|count-up|CountUp.js|n/a|Number rolls up|2 s; easeOutExpo; 999/333|Split big jumps; default is long|READ|https://raw.githubusercontent.com/inorganik/countUp.js/master/src/countUp.ts|
|16|popup|board-economy-game PR 477|n/a|Signed delta floats, number pulses|400/700 ms; 14 px, 900 ms; 240 ms; power3.out|Green +, red −; instant mode|READ|https://github.com/rarpavel/board-economy-game/pull/477|
|17|count-up|layer-containment PR 130|n/a|Money eases, flashes gold/red|250 ms; 600 ms; skip delta <4|Retarget on interrupt|READ|https://github.com/ImpendingDoom28/layer-containment/pull/130|
|18|popup|chokepoint issue 139|n/a|Red −amount rises, counter tint|none|Show spending too|snippet|https://github.com/vectorviolet/chokepoint/issues/139|
|19|scaling|Roblox tycoon UI guide|n/a|Cash pops; red flash on big buy|scale 1.0→1.05|Flash only big spends|snippet|https://roblox-gui-maker.online/use-cases/tycoon-ui|
|20|scaling|valdemird web juice|n/a|Squash, particles, tiered celebration|0.42 s; 14 particles; tiers 10/20/30/50|Effect grows by tier|READ|https://valdemird.com/blog/game-feel-on-the-web/|
|21|count-up|Balatro-style web roll (author's)|n/a|Digits roll with overshoot|0.4 s; 0/50/100/150 ms|Stagger digits|READ (illustrative)|https://blakecrosley.com/guides/design/balatro|
|22|scaling|Balatro shake (author's)|n/a|Shake by score size|2/4/8 px; 0.2/0.3/0.5 s|Tiers by magnitude|READ (illustrative)|same as 21|
|23|sequencing|Balatro|2024|Numbers tick up card by card, jiggle|none|Reveal is the reward|snippet|https://www.gamesradar.com/games/roguelike/after-winning-big-at-the-game-awards-and-taking-hours-of-our-time-in-2024-balatro-creator-reveals-their-most-productive-night-resulted-in-one-of-the-games-most-satisfying-features/|
|24|anti-pattern|Balatro speed complaints|2024|Long scoring sequence|speed up to 4x|Offer speed/skip|snippet|https://steamcommunity.com/app/2379780/discussions/0/4346606879508270539|
|25|sequencing|Vampire Survivors chest|n/a|Coin fountain, reels, tally|1–5 items|Animation must match jingle|snippet|https://www.thexboxhub.com/the-treasure-chest-trick-behind-vampire-survivors/|
|26|scaling|Peggle Extreme Fever|n/a|Zoom, slow motion, Ode to Joy|none|Save the biggest for milestones|snippet|https://bgdailynews.com/2009/05/04/player-two-extreme-fever-a-peggle-review/|
|27|sound|Super Mario coin|n/a|Coin chime|B5 short, E6 long (recreation)|Two rising notes|snippet|https://courses.ischool.berkeley.edu/i262/s13/content/chan/lab5-super-mario-coin-bank.html|
|28|guideline|Luck be a Landlord|n/a|Counting Speed setting|default 1x|Let players speed counting|snippet|https://luck-be-a-landlord.fandom.com/wiki/V0.10.0|
|29|sound|Ambience Forge ladder|n/a|—|+1 st, 0.6 s reset, cap 12, 4 voices|Rising streak pitch|READ|https://adielfru.itch.io/ambience-forge-procedural-sound-generator-rain-wind-fire-sword-explosion-laser/devlog/1827376/coin-combo-pitch-ladder-a-laser-that-does-not-machine-gun-your-ears-godot-4-45-lines|
|30|sound|super-mango PR 404|n/a|—|0.75 s window, cap 8 st|Reset on new run|READ|https://github.com/jonathanperis/super-mango-editor/pull/404|
|31|sound|Clinkstep|n/a|—|C D E G A; 160/360 ms|Scale pattern avoids shrillness (inference)|READ|https://pipstitch-tools.itch.io/clinkstep/devlog/1894757/clinkstep-10-make-a-50-coin-streak-sound-like-it-keeps-climbing-in-godot-4|
|32|anti-pattern|Losses disguised as wins|2013|Win jingle on net loss|96 players; 28+28 spins|No fanfare on losses|READ|https://uwaterloo.ca/news/what-does-winning-sound-you|
|33|anti-pattern|Kao juiciness amount (cited)|2020|—|none retrieved|Moderate–high beats extreme/none|snippet|http://www.diva-portal.org/smash/get/diva2:2013832/FULLTEXT01.pdf|
|34|guideline|Hicks et al.|2019|—|n=40, n=32|Juice helps looks more reliably than competence|snippet|https://dl.acm.org/doi/10.1145/3311350.3347171|
|35|guideline|NN/g|n/a|—|100–500 ms|Shorter when frequent|READ|https://www.nngroup.com/articles/animation-duration/|
|36|guideline|Material M1|n/a|—|150–375 ms; 4 curves|Ease-out in|READ|https://m1.material.io/motion/duration-easing.html|
|37|guideline|Apple HIG Motion|n/a|—|none|Cancellable, optional|READ|https://developer.apple.com/tutorials/data/design/human-interface-guidelines/motion.json|
|38|guideline|WCAG 2.3.1|n/a|—|≤3 flashes/s|Cap money flashes|READ|https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html|
|39|guideline|XAG 117|n/a|—|0–100% sliders (Halo)|Shake toggle|READ|https://learn.microsoft.com/en-us/gaming/accessibility/xbox-accessibility-guidelines/117|
|40|guideline|Tabler countup docs|n/a|—|tabular-nums|No aria-live on rolling text|snippet|https://docs.tabler.io/ui/plugins/countup|
|—|fetch failed|PMC LDW article|n/a|—|—|—|fetch failed|https://pmc.ncbi.nlm.nih.gov/articles/PMC8144080|
|—|fetch failed|CHI 2024 juicy feedback paper|2024|—|—|—|fetch failed|https://dl.acm.org/doi/fullHtml/10.1145/3613904.3642656|
|—|fetch failed|Screenshake recreation devlog|n/a|—|—|—|fetch failed|https://dkliao.itch.io/the-art-of-screenshake-recreation/devlog/451576/quick-breakdown-of-all-the-effects|
