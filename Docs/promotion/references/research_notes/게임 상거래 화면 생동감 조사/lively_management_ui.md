# Lively presentation of data-heavy management / economy screens

Researched 2026-12-23. "Read" means the page was fetched and answered through a summarizing fetch tool, not read verbatim. "Snippet" means only a search-result summary was seen. Check any wording against the page before quoting it in public. Years in the table are background knowledge of release or article dates unless the cited page states them.

## Q1. How do number-heavy games make static screens feel alive and inhabited?

### Takeaway
The sourced techniques are: show state on people and objects (colour, faces, movement), give the shop or desk a physical inhabitant (cat, customers, chef, announcer), and make connections move (animated strings, flames on score boxes). Hard evidence for pure ambient motion (smoke, flags, crowds) was weak in this pass.

### Cited Findings
- Two Point Hospital: a visualisation mode tints staff by status (red for poor hygiene, green once fixed), broken-heart icons mark failed treatment, and staff visibly rush to a newly placed sink. Read. — [PCGamesN interview](https://www.pcgamesn.com/two-point-hospital/two-point-hospital-developer-interview)
- Two Point Hospital: the lead designer singled out the small character animations as what brings characters to life; Cedar Studios made tannoy announcements, ambience and an in-game radio. Snippet. — [Gamedeveloper / interviews](https://www.gamedeveloper.com/business/how-two-point-studios-carved-its-simulation-game-niche), [Audient](https://audient.com/news/2018/09/17/two-point-hospital-880/)
- Theme Hospital: an advisor reports hospital events, the team targeted about 2,000 character animations, and each in-game year ends in an evaluation with trophies, reputation or cash. Read. — [Wikipedia](https://en.wikipedia.org/wiki/Theme_Hospital)
- Strange Horticulture: a draggable physical map and tactile desk UI inspired by board games; a black cat added late, which the developer counts among the best decisions; animations draw the eye to missed items; no tutorial. Read. — [Game Developer deep dive](https://www.gamedeveloper.com/design/deep-dive-strange-horticulture)
- Dave the Diver: customers flood the restaurant and order; upgraded recipes trigger animated chef close-ups; good reviews bring special customers. Read. — [Shacknews](https://www.shacknews.com/article/136261/dave-the-diver-review-score)
- Moonlighter: customers' faces show four price reactions (excited by cheap, content, grudging but buys, refuses); the game logs the best price seen per reaction. Snippet (fetch failed). — [Siliconera](https://www.siliconera.com/moonlighter-gouging-customers-just-right/)
- Shadows of Doubt: the cork board is the desktop; strings animate to show which way incrimination flows, shift white to red with severity, and vary in width with reliability. Read. — [Devblog #4](https://colepowered.com/?p=33958), [#10](https://colepowered.com/?p=34184) (width: #4 summary; #10 snippet)
- Crusader Kings 3: event windows hold up to five portraits, two animated at the sides and three static heads below; backgrounds carry lighting rigs that relight the portraits. Snippet (dev diary #30 fetch failed). — [DD #30](https://admin-forum.paradoxplaza.com/forum/developer-diary/crusader-kings-3-dev-diary-30-event-scripting.1397140/post-26642903), [DD #28](https://forum.paradoxplaza.com/forum/threads/ckiii-dev-diary-28-art-focus.1393627/)
- Balatro: when a hand clears the target, flames start small on the score boxes and grow until the numbers shake; the creator built it in one night. Snippet (article body fetch returned headline only). — [GamesRadar](https://www.gamesradar.com/games/roguelike/after-winning-big-at-the-game-awards-and-taking-hours-of-our-time-in-2024-balatro-creator-reveals-their-most-productive-night-resulted-in-one-of-the-games-most-satisfying-features/)
- Kingdom: started as a pixel-animation exercise; the developer names the water shader and clouds as favourite work, and the flat watery Dutch landscape as inspiration; music leaves stretches of silence. Read. — [Game Developer](https://gamedeveloper.com/audio/dev-interview-thomas-van-den-berg). Water reflection is a flipped, distorted, blue-tinted copy of the scene (community post, snippet). Money is shown as a pouch, not a number (snippet). — [Game Developer](https://gamedeveloper.com/design/-i-kingdom-two-crowns-i-and-the-practical-intersection-of-pixel-art-and-roguelike-design)
- Cultist Simulator: nothing but cards on a table; many cards and actions carry visible timers; the camera cannot leave the table, which the designer says adds unease. Snippet. — [Game Developer](https://gamedeveloper.com/design/why-the-i-cultist-simulator-i-devs-built-their-lovecraftian-game-on-a-house-of-cards)

### Inferences
- For still pixel art, the cheapest sourced-compatible motions are overlays that need no new frames: tint/flash by state, flowing lines on a route map, a shaking or burning number, timers, water shader.
- One recurring living creature or face in a fixed spot (cat, clerk) is a low-cost inhabitant.

### Gaps
- No source found on how Kairosoft or Game Dev Tycoon animate staff or floating points (widely known, but not confirmed here; capture footage to verify).
- RollerCoaster Tycoon: no source read on guest motion or thought bubbles as a liveliness device (Wikipedia page read, silent on it).
- Nothing usable for RimWorld, Reigns animation, Norland, Loop Hero, Not Tonight, Software Inc, The Guild, Recettear town screen (the PC Gamer fetch was truncated and unreliable).

## Q2. What do designers say about making numbers readable and exciting?

### Takeaway
Designers report gains from merging numbers, sorting and filtering to "mine", cutting notifications, explaining causes in tooltips, and tiles that expand into detail. A tile redesign that added clicks and hid data was badly received.

### Cited Findings
- Offworld Trading Company: collapsing separate buy and sell prices into one made the market much more powerful; the team sees the market panel, not the map, as where the game is understood. Read. — [Mohawk](https://mohawkgames.com/?p=110)
- Victoria 3 1.2: sortable trade-route list, group by goods or country, "only mine" filter; price report moved to the market panel and off by default; aim of about 50% fewer notifications; heatmaps and map-mode fades; tooltips say why a state is not connected. Read. — [Dev Diary #74](https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-74-ux-improvements)
- Anno 117 UI: dark blue base chosen for contrast of white, green, red and yellow; texture and ornament modules add character so UI feels part of the world, not an overlay; deliberately not aged or worn. Read. — [Anno Union](https://www.anno-union.com/devblog-the-user-interface-team-and-a-deeper-dive-into-the-visuals/)
- FM26: every screen is built of tiles that open into detail cards; home and inbox merged into one portal; glossary and bookmarks; font sizes and contrast fixed. Read. — [Sports Interactive](https://footballmanager.com/fm26/features/fm26s-reimagined-user-interface)
- Against the Storm: Eremite redid the UI from player feedback, keeping the look; a later style used fewer ornaments; trade screen lists what neighbouring settlements will buy. Snippet. — [Devlog](https://eremitegames.com/?p=236833)
- Frostpunk console: radial menus echo the circular city and heat rings. Snippet. — [Xbox Wire](https://news.xbox.com/en-us/2019/09/20/frostpunk-console-edition-radial-driven-design-of-gameplay-and-controls/)
- Frostpunk 2: after beta feedback the studio announced a clearer HUD, new construction menu and a more readable Idea Tree. Read. — [PCGamesN](https://www.pcgamesn.com/frostpunk-2/ui-improvements)
- "Juice It or Lose It" (GDC Europe 2012) demonstrates layering small effects for satisfaction; a counter-talk argues juice can cost immersion. Snippet. — [GDC Vault](https://gdcvault.com/play/1016487/Juice-It-or-Lose), [counter](https://gdcvault.com/play/1020861/Don-t-Juice-It-or)

### Inferences
- "Looks less like a spreadsheet" must not mean "shows less": keep the dense table one click or zero clicks away and add life around it.

### Gaps
- No Sports Interactive, Mohawk or Paradox statement found on animating graphs specifically. No source on animated graphs in any game.

## Q3. Diegetic and characterful UI in shop and management games

### Takeaway
Praise centres on handling physical objects (papers, stamp, map, board) with sound; the cited Papers, Please stamp was redesigned when dragging felt unresponsive.

### Cited Findings
- Papers, Please: moving documents around a desk was itself fun and seeded the game. Snippet. — [Road to the IGF](https://gamedeveloper.com/design/road-to-the-igf-lucas-pope-s-i-papers-please-i-)
- Papers, Please: the shutter at day start, the off-centre stamp punch and clinking tray items are cited as tactile. Snippet. — [Game Developer](https://www.gamedeveloper.com/design/designing-the-bleak-genius-of-i-papers-please-i-) (fetched copy did not contain this)
- Papers, Please: the stamp bar became a pull-out holder because dragging the stamp felt unresponsive. Snippet (development notes).
- Potion Craft: the UI is the rooms of the potion seller's house. Snippet. — [Wikipedia](https://en.wikipedia.org/wiki/Potion_Craft). Its haggling was called least intuitive (Screen Rant, snippet).
- Potionomics: haggling rebuilt as a card battle. Snippet. — [Game Developer](https://www.gamedeveloper.com/road-to-igf-2023/how-potionomics-turned-price-haggling-into-a-card-game)
- A ledger-UI developer blog and a Derby Creek dev post argue a flat popup menu leaves a spreadsheet on top of the game. Snippet. — [Derby Creek](https://derby-creek-website.pages.dev/news/how-were-designing-the-ui-of-derby-creek.html)

### Inferences
- A fantasy ledger, market board, seal stamp for confirming a turn, and a pinned-price board fit this game without animated characters.

### Gaps
- No developer source on Potion Craft's diegetic design intent; none for Suzerain's desk or Shadows of Doubt framed as "diegetic".

## Q4. Documented "spreadsheet" complaints and later praised changes

### Takeaway
Dwarf Fortress (2022) is the clearest praised conversion; FM26 is the clearest backfire.

### Cited Findings
- Dwarf Fortress Steam: full UX rework by Kitfox with mouse, buttons and pixel art; PC Gamer scored it 84 and welcomed click-to-interact, while saying the UI strains under the game's depth; classic mode remains a toggle. Snippet. — [PC Gamer review](https://www.pcgamer.com/dwarf-fortress-review/), [Boing Boing](https://boingboing.net/2022/12/07/epic-roguelike-dwarf-fortress-hits-steam-and-itch-io-with-a-beautiful-new-look.html)
- FM26 dropped the spreadsheet look for tiles; Steam reviews were reported about 81% negative ("Mostly Negative"). Snippet. — [PC Gamer](https://www.pcgamer.com/games/sim/football-manager-26-launches-straight-into-a-relegation-battle-as-steam-reviews-plummet-to-mostly-negative-been-playing-since-1993-and-this-is-the-worst-one)
- FM26 complaints: tablet-like layout on PC, one-click actions now take about three, dense data buried, sleek but sterile. Read. — [AbsoluteGeeks](https://www.absolutegeeks.com/article/featured/football-manager-26-review-a-beautiful-game-trapped-in-an-ugly-interface/)
- FM27 review calls the UI one of the biggest improvements over FM26. Snippet. — [Destructoid](https://www.destructoid.com/reviews/football-manager-27-review-high-potential-ability-stuck-with-silver-stars/)
- Victoria 3 DD #143: trade routes called unreliable, overly fiddly and inefficient since local prices; replaced in 1.9 by an autonomous World Market layer; placeholder sea-node tracker to get a better UI. Snippet (both fetches failed). — [DD #143](https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-143-trade-rework-the-world-market.1733205)
- A 2023 Steam thread criticised Victoria 3 for click-throughs and little map interaction (one user). Snippet. — [Steam](https://steamcommunity.com/app/529340/discussions/0/3782499798638364851)
- Game Dev Story: TouchArcade found presentation flat yet the game a good time sink. Snippet. — [TouchArcade](https://toucharcade.com/?p=51670)
- Game Dev Tycoon: Destructoid faulted monotony and poor feedback. Snippet. — [Destructoid](https://destructoid.com/?p=150087)
- Capitalism Plus (predecessor of Capitalism Lab) is for players who enjoy a nice spreadsheet, per PC Gamer. Snippet. — [PC Gamer](https://www.pcgamer.com/games/sim/i-played-the-economic-simulator-that-could-make-a-convert-out-of-karl-marx-himself-to-see-if-it-could-convert-me/)
- Big Ambitions: graphics called functional, sound weak, though the loop is praised. Snippet. — [Prima](https://primagames.com/reviews/big-ambitions-review)
- Port Royale 4: one review called the interface unintuitive, another the trading repetitive over time. Snippet. — [Gamereactor](https://ipv6.gamereactor.eu/port-royale-4-review/), [TheSixthAxis](https://www.thesixthaxis.com/2020/09/29/port-royale-4-review/)

### Inferences
- The praised changes add direct manipulation and visuals; the rejected one removed density and added clicks.

### Gaps
- No source measuring reception of Victoria 3's 1.9 trade UI after release.

## Q5. Presenting end of turn / period, news and price causes

### Takeaway
Newspapers and narrative news items turn numbers into consequences; period summaries work as a graph, a household budget, awards, or a yearly evaluation.

### Cited Findings
- Anno 1800 newspaper: reports milestones and looming problems, with effects on happiness, consumption, riot chance and taxes; special issues for drama; filler anecdotes in quiet times. Snippet. — [Anno Union Jan 2019](https://anno-union.com/2019/01/)
- Anno 1800: negative articles lower happiness, positive ones raise it, too much propaganda can cause riots; an article can be suppressed for Influence. Snippet (fan wiki/guide). — [Wiki](https://anno1800.fandom.com/wiki/Happiness), [ludo.guide](https://www.ludo.guide/guide/anno-1800/newspaper-articles)
- Democracy 4: text "media reports" appear on the turn screen now and then, do not change the simulation, and show human consequences of policy. Read. — [Positech](https://positech.co.uk/cliffsblog/2020/04/11/consequences-in-democracy-4)
- Papers, Please: day ends with pay per processed entrant plus bribes minus citation fines, then a budget for rent, food, heat and family; the family screen is deliberately plain. Read. — [Wikipedia](https://en.wikipedia.org/wiki/Papers,_Please)
- Dave the Diver: a detailed financial graph closes each night. Read. — [Shacknews](https://www.shacknews.com/article/136261/dave-the-diver-review-score)
- OpenTTD: each message type is Off, Summary (scrolls in the bottom bar) or Full (a news window pops up). Read; newer versions keep the option in Interface settings. — [wiki](https://wiki.openttd.org/en/Archive/Manual/Settings/Message%20settings). A patch prints the newspaper in colour after a certain date (snippet). — [wiki](https://wiki.openttd.org/en/Archive/Manual/Settings/Coloured%20newspaper)
- Game Dev Story: each release gets reviewer scores (page says 1 to 10) with comments, and weekly sales rankings, with current sales along the bottom. Read. — [Wikipedia](https://en.wikipedia.org/wiki/Game_Dev_Story)
- Suzerain: news comes from several newspapers with distinct bias and voice. Snippet. — [ModDB](https://www.moddb.com/news/may-monthly-report)
- Moonlighter/price causes: flooding the market with an item stops customers paying above default price. Snippet. — [Destructoid](https://www.destructoid.com/reviews/review-moonlighter/)
- Transport Tycoon: praised for SVGA animations, detailed isometric art, music and towns that grow with the economy. Read (page does not mention newspapers). — [Wikipedia](https://en.wikipedia.org/wiki/Transport_Tycoon)

### Inferences
- For a one-week turn: a short animated close (ledger lines writing in, total stamped), then a small weekly gazette with one headline giving the cause of the biggest price move, and a filler line in quiet weeks.
- Make stakes visible as consequences to named people or towns, not only as totals.

### Gaps
- No sourced description of an in-game time-passing animation (clock, day/night sweep). No source on showing price-change causes beyond tooltips and newspapers.

### All cases

| # | Category | Game / source | Year | What happens on screen | Numbers | Lesson | Verification | URL |
|---|---|---|---|---|---|---|---|---|
| 1 | ambient motion | Two Point Hospital | 2018 | Rich small character animations; tannoy, radio | - | Sound and idle motion carry life | snippet | https://audient.com/news/2018/09/17/two-point-hospital-880/ |
| 2 | map life | Two Point Hospital | 2018 | Staff tinted red/green by status, rush to new sink | - | Show state on bodies, not in a column | read | https://www.pcgamesn.com/two-point-hospital/two-point-hospital-developer-interview |
| 3 | character as UI | Theme Hospital | 1997 | Advisor reports events; yearly evaluation with trophies | ~2,000 animations targeted | A voice plus yearly awards | read | https://en.wikipedia.org/wiki/Theme_Hospital |
| 4 | ambient motion | Strange Horticulture | 2022 | Cat in the shop; animations nudge missed items | - | One pet inhabits a static screen | read | https://www.gamedeveloper.com/design/deep-dive-strange-horticulture |
| 5 | diegetic UI | Strange Horticulture | 2022 | Draggable map, tactile desk | - | Board-game handling | read | same as 4 |
| 6 | character as UI | Dave the Diver | 2023 | Crowding customers, chef close-ups | - | Short cut-ins mark upgrades | read | https://www.shacknews.com/article/136261/dave-the-diver-review-score |
| 7 | period summary | Dave the Diver | 2023 | Nightly financial graph | - | End each period on one graph | read | same as 6 |
| 8 | character as UI | Moonlighter | 2018 | Faces react to price; reactions logged | 4 reactions | Price feedback as faces | snippet | https://www.siliconera.com/moonlighter-gouging-customers-just-right/ |
| 9 | news and events | Moonlighter | 2018 | Oversupply caps what customers pay | - | Make the cause of a price felt | snippet | https://www.destructoid.com/reviews/review-moonlighter/ |
| 10 | map life | Shadows of Doubt | 2023 | Animated strings, colour and width encode data | - | Flow lines work for trade routes | read | https://colepowered.com/?p=33958 |
| 11 | character as UI | Crusader Kings 3 | 2020 | Portraits in event windows, relit per scene | 2 animated + 3 static | Events need faces | snippet | https://admin-forum.paradoxplaza.com/forum/developer-diary/crusader-kings-3-dev-diary-30-event-scripting.1397140/post-26642903 |
| 12 | ambient motion | Balatro | 2024 | Flames grow on score boxes, numbers shake | built in 1 night | Escalate effects with stakes | snippet | https://www.gamesradar.com/games/roguelike/after-winning-big-at-the-game-awards-and-taking-hours-of-our-time-in-2024-balatro-creator-reveals-their-most-productive-night-resulted-in-one-of-the-games-most-satisfying-features/ |
| 13 | ambient motion | Kingdom | 2015 | Water shader, clouds, silence | - | Water and sky move on pixel art | read | https://gamedeveloper.com/audio/dev-interview-thomas-van-den-berg |
| 14 | diegetic UI | Kingdom Two Crowns | 2018 | Money as a corner pouch of coins | - | Money as objects | snippet | https://gamedeveloper.com/design/-i-kingdom-two-crowns-i-and-the-practical-intersection-of-pixel-art-and-roguelike-design |
| 15 | diegetic UI | Cultist Simulator | 2018 | Cards on a table with timers | - | Time pressure visible on objects | snippet | https://gamedeveloper.com/design/why-the-i-cultist-simulator-i-devs-built-their-lovecraftian-game-on-a-house-of-cards |
| 16 | diegetic UI | Papers, Please | 2013 | Desk, shutter, stamp with sound | - | Confirm actions physically | snippet | https://gamedeveloper.com/design/road-to-the-igf-lucas-pope-s-i-papers-please-i- |
| 17 | period summary | Papers, Please | 2013 | Pay, fines, family budget | - | Turn totals into household stakes | read | https://en.wikipedia.org/wiki/Papers,_Please |
| 18 | diegetic UI | Potion Craft | 2022 | UI is the rooms of the house | - | Screens as places | snippet | https://en.wikipedia.org/wiki/Potion_Craft |
| 19 | character as UI | Potionomics | 2022 | Haggling as card battle | - | Trading as a confrontation | snippet | https://www.gamedeveloper.com/road-to-igf-2023/how-potionomics-turned-price-haggling-into-a-card-game |
| 20 | news and events | Anno 1800 newspaper | 2019 | Headlines, special issues, filler | effects on 4 stats | News explains and affects numbers | snippet | https://anno-union.com/2019/01/ |
| 21 | news and events | Anno 1800 propaganda | 2019 | Suppress or replace articles | costs Influence | Let player act on news | snippet | https://www.ludo.guide/guide/anno-1800/newspaper-articles |
| 22 | news and events | Democracy 4 | 2020 | Human-interest reports on turn screen | - | Text alone can raise stakes | read | https://positech.co.uk/cliffsblog/2020/04/11/consequences-in-democracy-4 |
| 23 | news and events | Suzerain | 2020 | Several biased newspapers | - | Voice per paper | snippet | https://www.moddb.com/news/may-monthly-report |
| 24 | news and events | OpenTTD | 2004+ | Ticker or newspaper popup per type | 3 levels | Player chooses intensity | read | https://wiki.openttd.org/en/Archive/Manual/Settings/Message%20settings |
| 25 | map life | Transport Tycoon | 1994 | Animated isometric map, growing towns | - | World grows with economy | read | https://en.wikipedia.org/wiki/Transport_Tycoon |
| 26 | period summary | Game Dev Story | 1997/2010 | Review scores, weekly sales rank | 1-10 scores | Verdict moments after a release | read | https://en.wikipedia.org/wiki/Game_Dev_Story |
| 27 | criticism | Game Dev Story | 2010 | Flat presentation, still compelling | - | Loop can survive flatness; trailers cannot show it | snippet | https://toucharcade.com/?p=51670 |
| 28 | criticism | Game Dev Tycoon | 2013 | Monotony, weak feedback | - | Feedback matters | snippet | https://destructoid.com/?p=150087 |
| 29 | criticism | Victoria 3 1.2 | 2023 | Sort, "only mine", fewer alerts, heatmaps | ~50% fewer notices | Filter before decorating | read | https://www.paradoxinteractive.com/games/victoria-3/news/dev-diary-74-ux-improvements |
| 30 | criticism | Victoria 3 1.9 | 2025 | Route micromanagement replaced by World Market | - | Remove fiddling | snippet | https://admin-forum.paradoxplaza.com/forum/developer-diary/victoria-3-dev-diary-143-trade-rework-the-world-market.1733205 |
| 31 | criticism | Offworld Trading Co. | 2016 | Single price per good, market panel central | 2 prices to 1 | One number per good | read | https://mohawkgames.com/?p=110 |
| 32 | criticism | Dwarf Fortress Steam | 2022 | ASCII/keys to art and mouse | review 84 | Visual rework praised | snippet | https://www.pcgamer.com/dwarf-fortress-review/ |
| 33 | criticism | FM26 redesign | 2025 | Tiles and cards replace tables | - | Intent: snapshot then detail | read | https://footballmanager.com/fm26/features/fm26s-reimagined-user-interface |
| 34 | criticism | FM26 backlash | 2025 | More clicks, data buried | 1 to 3 clicks; ~81% negative (snippet) | Do not trade density for gloss | read | https://www.absolutegeeks.com/article/featured/football-manager-26-review-a-beautiful-game-trapped-in-an-ugly-interface/ |
| 35 | criticism | Capitalism Plus | 1996 (press later) | Dense UI for spreadsheet lovers | - | Niche appeal limit | snippet | https://www.pcgamer.com/games/sim/i-played-the-economic-simulator-that-could-make-a-convert-out-of-karl-marx-himself-to-see-if-it-could-convert-me/ |
| 36 | criticism | Big Ambitions | 2023-26 | Functional graphics, weak sound | - | Sound is part of life | snippet | https://primagames.com/reviews/big-ambitions-review |
| 37 | criticism | Port Royale 4 | 2020 | Unintuitive UI, repetitive trade | - | Trading needs variety | snippet | https://ipv6.gamereactor.eu/port-royale-4-review/ |
| 38 | diegetic UI | Anno 117 UI | 2025 | Textured, ornamented but high-contrast panels | - | Character in frames, clarity in data | read | https://www.anno-union.com/devblog-the-user-interface-team-and-a-deeper-dive-into-the-visuals/ |
| 39 | criticism | Against the Storm | 2022-24 | UI redone from feedback; trade offers list | - | Trim ornament if it costs | snippet | https://eremitegames.com/?p=236833 |
| 40 | criticism | Frostpunk 2 | 2024 | Clearer HUD, readable idea tree | - | Readability pass before launch | read | https://www.pcgamesn.com/frostpunk-2/ui-improvements |
| 41 | map life | Frostpunk console | 2019 | Radial menus echo city rings | - | UI shape can echo the world | snippet | https://news.xbox.com/en-us/2019/09/20/frostpunk-console-edition-radial-driven-design-of-gameplay-and-controls/ |
