# Tech-tree design theory and the economics of technology adoption (for a simulation game with eras)

Method note: ~17 tool calls. Pages actually opened and read: Ghys (Game Studies), two Designer Notes posts. Everything else is from search-result summaries (not opened in full), so wording and numbers marked "snippet" need a check against the original before the writer quotes them. Several key sources (Griliches, Mansfield, Friedman's own text, Schumpeter, Mokyr's books, Rogers) were NOT read directly.

## Part A1 — What kinds of tech-tree structure exist, and what they do to pacing and replay value

### Takeaway
Designers split into (1) fixed trees/vines with a "golden path", (2) randomised or card-draw research (Soren Johnson's Old World), (3) learning-by-doing boosts (Civ VI eurekas), and (4) cost-discount diffusion (Civ IV). Ghys's academic reading is that a fixed tree encodes technological determinism; the pacing effect of trees is explicitly left unexplored by him.

### Cited Findings
- Ghys models a tree as a directed graph: a "vine" (techs with and-/or-prerequisites; Civ IV is the main example) versus separate linear branches (Empire Earth; Age of Empires has a building tree under linear upgrade paths; Rise of Nations mixes vertical and cross-branch links). — [Ghys, Game Studies 2012](https://www.gamestudies.org/1201/articles/tuur_ghys)
- Ghys names three forms of technological determinism in trees: fixed set sequence, technology driving social change (Civ IV civics), and characterisation of eras/civilisations by their tech (Age of Empires gives each civilisation a different tree). He calls determinism a fallacy in academia that persists in popular culture. — [Ghys](https://www.gamestudies.org/1201/articles/tuur_ghys)
- Ghys: the tree puts "all civilizations on the same track of evolution", producing absurdities (Civ IV: writing without the alphabet cannot lead to literature). Players find bypasses (Age of Empires players gathering berries instead of farming). He says the tree's effect on the pace of historical time is left to future research. — [Ghys](https://www.gamestudies.org/1201/articles/tuur_ghys)
- Soren Johnson (Civ IV lead designer): a fixed tree has a "golden path" — in Civ 4, clicking Gunpowder shows the exact 11 techs needed; "for a game with average playtimes in the hundreds of hours, this becomes a real problem", and fixed trees run against the trend to random runs. — [Johnson, My Elephant in the Room Part 2](https://designer-notes.com/?p=2087)
- Johnson's remedy, used in Old World: techs are cards; draw four, pick one, discards return only after reshuffle, so passing on a tech means it may not come back for a long time; "there is no longer a golden path". Bonus (non-tech) cards such as a free Settler or a Stone boost sit in the same deck and are trashed once taken, creating short-term vs long-term choices. Johnson says Civ 1 offered a random subset of techs and calls that an "inelegant" fix. — [Johnson, Old World Designer Notes #4](https://www.designer-notes.com/?p=1703)
- The same post does not discuss pacing or catch-up. A reader comment (not the designer) argues the draw is large enough that waits rarely exceed one turn, i.e. the random deck may add little friction. — [Designer Notes #4 comments](https://www.designer-notes.com/?p=1703)
- Johnson also names "Eternal China Syndrome" — civilisations grow stable and dull as they accumulate buildings/techs — and proposes powers attached to mortal characters so the available powers keep changing. — [Johnson](https://designer-notes.com/?p=2087)
- Civ VI "eureka/inspiration" boosts: each tech has an action goal (e.g. settle a coastal city for Sailing) that cuts its research cost substantially; players are split — one calls it more dynamic, another says the boost is so large it harms pacing and the AI (forum posts, not designers). — [Civ fandom/forums snippet](https://forums.civfanatics.com/threads/do-people-actually-like-eurekas-inspirations.632904/page-7); lead designer listed as Ed Beach — [Civ wiki](https://civilization.fandom.com/wiki/File:Masonry_Eureka_moment_(Civ6).jpg)
- Civ IV cost discount by number of known civs that already have the tech (leakage): one forum measurement ~3–4% per civ (≈3.85% for 1 civ, ≈25% for 6), a Steam thread says 10% per civ — figures conflict and are unofficial; the discount is symmetric (AI gets it too), so leaders pay full price while followers get cheaper. — [CivFanatics guide snippet](https://civfanatics.com/civ4/strategy/game-mechanics/technology-research-explained/); [Steam thread](https://steamcommunity.com/app/1268590/discussions/0/4348864737708000144)
- Johnson says in a podcast-type recollection (secondhand forum) that Civ3 split the tree by era to ease the problem. — [CivFanatics thread](https://forums.civfanatics.com/threads/fixing-things-that-werent-broken.400810/page-3) (weak source)

### Inferences
- A fixed tree gives predictability and teachability but a solved optimal order; card-draw/random gives replay value but the player cannot plan a supply chain around a tech — an issue in an economy sim where capital goods must be built first. A hybrid (fixed era ladder, random or demand-driven order of techs inside an era) fits better.
- Learning-by-doing (boost on use) naturally ties research to the economy the player is running, fitting "goods-consuming research".
- Pacing remains the least-sourced area: Ghys explicitly defers it; Johnson's post gives none.

### Gaps
- Did not read Sid Meier / Jon Shafer / GDC progression talks or the Gamasutra "Techs of Civilization" article (search surfaced them; not opened). Tuur Ghys's own pacing material absent. No designer-sourced treatment of "goods-consuming research" or calendar-driven era change found.

## Part A2 — Criticisms and remedies (determinism, snowball, tech as timer, "everyone ends the same")

### Takeaway
Determinism and golden path are documented by Ghys and Johnson. "Snowballing leader" and "tech as timer" are NOT addressed by the sources I read; the only concrete remedies found are random deck (Johnson), eureka boosts (Civ VI) and known-civ cost discount (Civ IV).

### Cited Findings
- Determinism / same track for all: see Ghys above. — [Ghys](https://www.gamestudies.org/1201/articles/tuur_ghys)
- Golden path remedy: card deck. — [Johnson](https://www.designer-notes.com/?p=1703)
- Catch-up via diffusion discount: Civ IV (conflicting numbers). — [CivFanatics](https://civfanatics.com/civ4/strategy/game-mechanics/technology-research-explained/)
- A Civ VI mod proposal (not designers) penalises entering the next era without finishing the previous one. — [search snippet, civfanatics.com](https://civfanatics.com/?p=752)

### Inferences
- Where the Civ IV discount makes leaders subsidise followers, it mirrors real knowledge spillover (Part B), so it is defensible as a model of diffusion, not only as a balance patch.
- "Branching exclusives" as remedy: no source found in this pass.

### Gaps
- No designer essay found on snowballing leader or "tech as timer". Remedy list for branching exclusives unsourced.

## Part B1 — Diffusion of innovations: S-curves and what sets the speed

### Takeaway
Adoption follows an S (logistic) curve; speed depends on profitability of the new method, its cost, and imitation/information spread; Rogers adds perceived attributes and adopter categories. Firm-size and distance claims could not be verified from sources read.

### Cited Findings
- Griliches (1957): hybrid corn adoption follows lazy-S logistic curves; he decomposed each curve into origin (when it starts), slope (speed) and ceiling (final share), each explained by economics; regional differences are explained by profitability of hybrid use, with rising relative yield and falling seed price as drivers. — [Econometric Society page](https://www.econometricsociety.org/publications/econometrica/1957/10/01/hybrid-corn-exploration-economics-technological-change); [NBER chapter](https://www.nber.org/chapters/c8339.pdf); summary via [UCR paper](https://economics.ucr.edu/papers/papers08/08-07.pdf) (snippets)
- Mansfield (1961): imitation model — the chance a non-user adopts rises with the number of existing users, giving the logistic shape. (Full formulation not confirmed; snippet only.) — [Stokey review](https://cmegroup.com/company/files/stokey-technology-diffusion-red-2021.pdf)
- Rogers (1962 book, claims to synthesise 508 diffusion studies): five adopter categories (innovators 2.5%, early adopters 13.5%, early/late majority 34% each, laggards ~16%); attributes include compatibility, complexity, trialability, observability, relative advantage. — [IMD summary](https://www.imd.org/blog/innovation/diffusion-of-innovation-theory/); [Wikipedia](https://www.wikipedia.com/wiki/Adoption_rate) (secondary; laggard 16% is from memory, not in snippets)
- Steam-engine adoption: operating (fuel) cost of each power source was the main factor in adoption decisions; Newcomen's fuel consumption was high, Watt's engine roughly halved or better coal use, making steam viable at coal-expensive tin/copper mines. — [Nuvolari et al. snippet](https://www.iris.sssup.it/retrieve/dd9e0b31-bf88-709e-e053-3705fe0a83fd/SteamClioDiffusion.pdf); [Springer](https://link.springer.com/doi/10.1007/s11698-011-0063-6)

### Inferences
Simulation rule candidates: (1) adoption share per owner follows logistic growth where the growth rate scales with (profit gain of new recipe ÷ cost of conversion) — Griliches; (2) imitation term proportional to share of neighbours already using it — Mansfield; (3) owner habit types (calculating / customary / frugal) map onto Rogers categories as differing thresholds. These are my mapping, not sourced.

### Gaps
- Firm size, distance and information effects: not verified (Mansfield's size finding is from memory only). Original papers not opened (NBER PDF w27466 returned 403).

## Part B2 — Who pays for invention

### Takeaway
Authors disagree: Schumpeter defends some monopoly profit as reward and spur; Friedman favours private funding with shorter patents; Hayek stresses dispersed knowledge; Romer treats ideas as non-rival with monopoly rents funding R&D; Allen says price structure (high wages, cheap energy) pulled invention; Mokyr stresses culture and institutions. Chicago-line prescriptions are from advocacy summaries, not Friedman's text.

### Cited Findings
- Friedman: kept patents but wanted shorter terms (blog summary); argued for abolishing NSF/NIH and public funding of higher education, expecting private funding of science (Cato summary — libertarian advocacy). — [C4SIF](https://c4sif.org/2011/07/milton-friedman-on-the-distorting-effect-of-patents/); [Cato](https://cato.org/blog/topics/11?page=19). Primary text not read; searchable at [Capitalism and Freedom PDF](https://is.muni.cz/el/fss/podzim2022/ENSn4444/um/Friedman_1962_-_Capitalism_and_Freedom.pdf?lang=en).
- Hayek 1945: knowledge is dispersed fragments held by individuals; competition is decentralised planning; local "time-and-place" knowledge is useful only if the holder decides. — [Econlib](https://www.econlib.org/library/Essays/hykKnw.html)
- Schumpeter: creative destruction (1942); a measure of monopoly preferable to perfect competition, since innovation competition "disciplines before it attacks"; unclear whether monopoly itself or the prospect of it drives innovation. — [Econlib bio](https://www.econlib.org/library/Enc/bios/Schumpeter.html)
- Solow: technological change drives growth but is exogenous in his model; the unexplained residual. Romer 1990: technological change is endogenous, produced by profit-seeking actors; ideas are non-rival; monopolistic competition gives the profits that cover R&D. — [VoxEU on Romer](https://voxeu.org/article/new-ideas-about-new-ideas-paul-romer-nobel-laureate); [Romer 1990](https://web.stanford.edu/~klenow/Romer_1990.pdf)
- Allen: Britain's high wages and cheap energy (coal) made labour-saving machines profitable; he rejects "British genius"; notes high fixed costs of developing "macro-inventions" (Newcomen engine) as an obstacle; critic Jane Humphries disputes the high-wage account; Mokyr's culture-based account is the rival. — [Allen, Oxford paper](https://www.nuff.ox.ac.uk/Economics/History/Paper115/allen115.pdf); [Keynes Lecture](https://www.thebritishacademy.ac.uk/documents/2079/pba167p199_0.pdf); [review](https://reviews.history.ac.uk/review/943/print)
- Mokyr: ideas and culture (an elite mixing curiosity with practical interest) matter more than material factors; resistance from those whose prestige rests on guarding tradition; high resistance can discourage new ideas emerging at all. — [Econlib column](https://www.econlib.org/library/Columns/y2017/Klingideasgrowth.html); [Mokyr inertia paper](https://resolve.cambridge.org/core/services/aop-cambridge-core/content/view/D02DF5B00AD6FA52FB4CBDDAEDC70070/S0022050700010767a.pdf/technological-inertia-in-economic-history.pdf)

### Disagreements to flag
- Monopoly: Schumpeter (some monopoly spurs/rewards) vs Friedman-line (shorter patents) — I did not find Friedman engaging Schumpeter directly.
- Cause of British lead: Allen (prices/incentives) vs Mokyr (culture/ideas).
- Public basic research: Friedman-line (abolish; private funds) vs Romer (non-rival ideas imply under-supply without rents/subsidy; I infer that, the snippets do not state the policy conclusion).

### Inferences
For a Friedman-line state in the game: state does not fund research; private owners fund it from profits; patent-like exclusivity short and optional; guild/customary resistance acts as friction. Whether the state may protect property and keep money stable only (my reading, consistent with the project's stated policy line) is not tested against Friedman's text here.

### Gaps
- Friedman primary quotes on patents/subsidies/basic research not verified. Hayek on technology specifically not found (only the general knowledge essay). Solow/Nobel lecture not opened.

## Part B3 — Resistance, and general-purpose technologies spreading over decades

### Takeaway
Steam and electricity each took decades from invention to payoff; resistance (guilds, Luddites) is often about distribution of gains and legal rights rather than anti-technology as such; guilds also transmitted skills.

### Cited Findings
- Crafts: steam's contribution to productivity growth small and delayed; diffusion dated 1760–1910; Watt patent 1769 but steam reached parity with water power only around 1830; big effect after 1850 with high-pressure engines. Dissent: Antràs and coauthors reject the steam-as-GPT interpretation. — [Crafts 2004 (Economic Journal)](https://istmat.org/files/uploads/62016/the_economic_journal._vol._114_no._495.pdf); [FRBSF/Crafts](https://www.frbsf.org/crafts.pdf); [UPF paper](https://repositori.upf.edu/server/api/core/bitstreams/7a4cbce8-56f4-47b1-9365-0e17873cd067/content)
- Steam engines in Britain: over 2,500 by 1800, mostly mines, cotton mills, factories. — [World History Encyclopedia](https://www.worldhistory.org/article/2166/the-steam-engine-in-the-british-industrial-revolution/)
- David (1990): factory electrification lifted manufacturing productivity only from the early 1920s, because plants built around shafts/belts gained little from swapping engines; the gain came with redesign around individual motors; David and Wright cite replacement cost of serviceable plants and limited energy savings; an NBER paper models the delay as redesign plus time to build new plants. — [David 1990](https://www.gwern.net/doc/economics/automation/1990-david.pdf); [NBER w8676](https://www.nber.org/papers/w8676.pdf)
- Luddites: Hobsbawm's "collective bargaining by riot"; Nottinghamshire knitters attacked frames to press wages/piece rates/frame rents, invoking a 1663 guild charter; machine-breaking made a capital offence, ~24 hanged, 12,000 troops sent; many historians see grievance as loss of skilled livelihood. — [Hobsbawm via libcom](https://libcom.org/history/machine-breakers-eric-hobsbawm); [Encyclopedia.com](https://www.encyclopedia.com/social-sciences/applied-and-social-sciences-magazines/luddites); [JSTOR Daily](https://daily.jstor.org/luddites-on-trial)
- Guilds as knowledge transmitters: de la Croix, Doepke, Mokyr (NBER 2016) argue guilds and journeymanship helped Western Europe via tacit skill transfer, not only as barriers. — [NBER w22131](https://www.nber.org/papers/w22131.pdf)

### Inferences
- A GPT recipe should produce a long lag: the first adopters gain little until complementary changes (layout, labour skills) occur; model as a "reorganisation" penalty that fades after N years of use.
- Guild rule candidate: guilds raise adoption cost or block it in their trade (Luddite/Mokyr), but also supply skill (de la Croix et al.) — a guild can be both friction and training bonus; the two sources need not conflict.

### Gaps
- No quantitative guild-resistance data (e.g. specific towns/trades) was collected.

## Part B4 — Embodied technology and the supply chain

### Takeaway
Evidence found supports that new methods wait on complementary capital and fuel, but direct sources on machine-tool supply bottlenecks were not found.

### Cited Findings
- Steam adoption depended on the running cost of fuel (coal price) and on engine design; Watt's more efficient engine opened coal-expensive mines. — [Nuvolari et al.](https://www.iris.sssup.it/retrieve/dd9e0b31-bf88-709e-e053-3705fe0a83fd/SteamClioDiffusion.pdf)
- Crafts: accumulation of capital in the form of steam engines was slow. — [Crafts 2004 snippet](https://istmat.org/files/uploads/62016/the_economic_journal._vol._114_no._495.pdf)
- David: delay partly from the time needed to build new plants. — [NBER w8676](https://www.nber.org/papers/w8676.pdf)
- Allen: cheap coal itself was a precondition (energy price). — [Allen](https://www.nuff.ox.ac.uk/Economics/History/Paper115/allen115.pdf)

### Inferences
- Rule for the game: a recipe of era N+1 is "available" when its aid good (tool/engine) and fuel (aether) exist in the owner's market at a price low enough that profit gain exceeds the conversion cost; the owner then adopts logistically. This matches Griliches (profitability) plus the embodied-tech evidence. It is my synthesis.
- Machine-making sector as bottleneck (Rosenberg-style) is a known idea I did not source here.

### Gaps
- No source on capital-goods sector bottlenecks (Rosenberg machine-tool diffusion, Landes) in this pass; Newcomen/Watt cost figures not found.
