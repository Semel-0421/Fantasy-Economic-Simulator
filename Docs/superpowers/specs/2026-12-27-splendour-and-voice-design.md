# Splendour: the rich show off, compete, and are heard (design)

Date: 2026-12-27. Status: **approved by the user on 2026-12-27.** Korean copy: `2026-12-27-splendour-and-voice-design.ko.md`. Build plan: `../plans/2026-12-27-splendour-and-voice.md`; where it says it corrects or narrows this text (S-c, S-m, S-p), the plan holds.

It adds to two approved designs of the same day: `2026-12-27-participant-dispositions-design.md` ("the dispositions design", rules C, I, N, G, O, V) and `2026-12-27-regional-guilds-opinion-hedge-design.md` ("the guild design", rules CG, PN, DC). It is built in the same stage, right before the balance patch. Documents only until then.

Marks: **[User date]** the user said it. **[Draft]** a rule proposed here and approved with this text. **[Call]** a technical or small choice of the planner. Every number is a placeholder in a data file, set in the balancing. Code was read at `a77712a0`; nothing was run.

## 1. Intent and why

Money stops at the rich. A house spends 2% of its purse a week and puts most of what is left into the fund, where it moves between rich hands. A firm that has more than it needs keeps it. The user wants the rich to *want* to spend: whoever consumes fine goods and owns luxuries gains **splendour (위엄)**, rivals try to outdo each other, their money goes to the makers and from them as wages to the households, and the one who shines most is heard most when policy is made.

## 2. What the user decided

| # | Words | Date |
|---|---|---|
| D21 | "자본주의에서 소비는 미덕이라는 관용어에 걸맞게 상품, 최상품급 소비가 많을 수록, 보유한 사치재가 많을수록 올라가는 수치를 추가하면 좋겠어." | 12-27 |
| D22 | "이것 또한 경쟁의 요소로 사치 경쟁을 불러일으키고 부자의 수요가 확장되며 가계에 돈이 공급되는 여력을 만들어서 자본을 순환시키는거지." | 12-27 |
| D23 | "그 정당성을 부여하기 위해 위엄을 과시한다는 설정으로 비율로 나눠 발언권이 강해진다는 야수자본주의식 세계관도 더했으면 좋겠어." | 12-27 |

Earlier words that bind this design: households have no say in policy (D15); nobles and royals consume and are policy makers of their place (D3, D4); the royal house puts the state first (D7); nothing touches money growth, the base rate, minting or the bond rule (D10).

## 3. The picture

```
 spare coins of the rich ──► fine goods, treasure ──► makers ──► wages ──► households
          ▲                        │
          │                        ▼
   rivals spend more ◄──────  SPLENDOUR  ──share of the nation's total──► voice in the yearly review
```

**The world.** Consumption is a virtue, and the hall takes it literally. Once a year each nation holds its review of tolls and licences. Seats are given by splendour: who has shown more sits nearer and speaks longer. Nobody asks where the money came from. **[Draft]**

## 4. Goals, non-goals, anti-goals

**Goals.** One figure that everybody can see and compare. A race that pulls idle coins of the rich into the goods market. A voice that is divided by share. A thing for the player to compete in.

**Non-goals.** Votes for households. Titles, ranks, balls, sumptuary laws. A wardrobe for every household. Splendour that changes prices, loans or trust.

**Anti-goals.** A race that eats bread, wages, tax or the money for works. Splendour that can be faked by paying oneself a high price, or put on show for one day. A nation in which one rich house decides alone. Any new coin.

## 5. How it works today (what the change touches)

- **The rich in a place.** Of each place's income the top fifth of the households gets 80% (DEC-115). Its luxury demand grows with what it holds, up to four times, and is limited by what is left after necessities (DEC-127, `household_cash.rs`).
- **Luxury in the data.** Each good has a luxury share by grade: necessities 0, 0, 50, 100%; semi-luxuries 25, 65, 90, 100%; luxuries always 100% (`pricing/mod.rs`, `luxury_share`).
- **What is owned.** Only treasure (coin metal, jewellery, plate) is kept, by households, houses, crown and state; it never wears (`economy/treasure.rs`). Every other good is gone once bought.
- **Houses.** With the dispositions design a house spends 60% of its week on goods and a tenth on treasure (N1), keeps 39 weeks of income, sets aside for works, helps the state and puts half of the rest into the fund (I2).
- **Firms.** They pay half of the dividends they receive to the households of their place (`groups.payout_permille` 500). What piles up beyond that has no use of its own.
- **Voice.** Yearly, a sum of influence from assets, jobs and lobbying (DEC-058). With the dispositions design a house is heard for the capital it placed with the state (G15), and the king weighs half of all others together (G8). A policy needs 10% of the total to move, and 10% more for each step it already stands away from the middle.

**Not measured:** how much High and Best output there is today, and how many coins lie idle with houses and firms.

## 6. What history offers

- **Spending as a duty at court.** Louis XIV made French luxury desirable by example and required his court to keep spending on new luxury goods to stay in favour ([Heidelberg](https://digi.ub.uni-heidelberg.de/diglit/biedronska_slota2005/0046)).
- **Voice by share of money.** In Prussia's three-class franchise the voters were sorted by the direct tax they paid; each class stood for a third of the tax and had the same number of votes, and the first class held under 5% of the voters on average ([Becker and Hornung](https://wigesch.uni-koeln.de/sites/wigesch/files/Papers/BH-Franchise-fc-JEH.pdf)).
- **Vice that feeds others.** Mandeville's *Fable of the Bees* (1714) argued that vanity and luxury keep trade and work going ([IEP](https://iep.utm.edu/mandevil/)).
- **Looking one rung up.** Frank, Levine and Dijk describe "expenditure cascades": people orient themselves by those just above them ([RePEc](https://ideas.repec.org/a/now/jnlrbe/105.00000003.html)). The evidence is mixed; a study of tax cuts found no such effect ([KDI School](https://archives.kdischool.ac.kr/bitstream/11125/57216/1/Do%20Expenditure%20Cascades%20Exist.pdf)).

**One nuance on D23.** The nearest real case gave voice by tax paid, not by luxury shown. I found no state that counted votes by display. And the laws of the time often went the other way: they forbade luxury to those of lower rank. So this rule is the world's own, which is what the user asked for. (Read from search summaries and abstracts, not from the full texts.)

## 7. Approaches

**How splendour becomes voice.**
1. **A fixed pot, divided by share (recommended).** The pot is a part of all other influence; each gets the share it has in the nation's splendour. This is D23's "비율로 나눠". It is also a known game, a contest for shares: more spending by one makes the others' share smaller. The pot does not grow, so the race cannot swallow politics.
2. Count it like lobbying coins. Simple, but the richer a nation gets, the more display drowns everything else.
3. Ranks with fixed votes. Easy to read, but no share, and all effort sits at the edge of a rank.

**What it measures.**
1. **Goods at a fixed worth (recommended).** Units times the base price of the data. Paying dear does not help, and rising prices leave every figure as it is.
2. Coins paid. Closer to showing off, but one could buy from one's own shop at a high price, and inflation would count as splendour.

**Whom one looks at.** The next rung above (recommended), against the average (half of all would never race) and the very top (nearly all would always race).

## 8. Design

### 8.1 The figure

- **SP1 [User D21, form Draft] What counts.** Units of High (상등품) and Best (최상품) goods that are consumed, times their base price in the data, times the luxury share of the good at that grade. So High bread counts half, High ale 90%, High silk in full. Low and Mid grades count nothing. A good with a protected name counts one and a half times (`splendour.named_permille` 1500): this gives named goods buyers who want to be seen.
- **SP2 [User D21, form Draft] What is owned.** Four parts are added up:

| Part | Goods | How it goes away |
|---|---|---|
| Used up | food, drink, spice, perfume | fades by 1/52 a week, about a year |
| Lasting | clothes, silk, furniture, books, mirrors, clocks, vehicles (new tag `lasting`) | wears by 1/208 a week, about four years |
| Treasure | coin metal, jewellery, plate, any grade | never wears; counts 250 permille of its worth; gone when sold or put up for sale |
| Buildings | finished works at listed price times weight and condition | falls with condition. Counts for the current house of the place or the player who built it. State works are excluded |

  "Lasting" is how owned luxuries count without a cupboard for every household **[Call]**. Treasure counts only in its own part, not a second time as consumption.
- **SP3 [Draft] Who has it.**

| Holder | From | Voice |
|---|---|---|
| Noble house | its purchases and treasure | yes |
| King | royal house and crown treasure together | yes |
| Private owner: company, private enterprise, trading company, carrier | purchases by SR4 | yes |
| Player | what the player puts on show (SR5) | yes |
| The rich of a place (top fifth of its households) | what the place's households buy of such goods, per head | **no** (D15) |

  Wholesalers, guilds, banks and state enterprises have none: nobody lives in them **[Call]**.

### 8.2 The race

- **SR1 [User D22, form Draft] The rival.** Once a quarter each holder looks at the next one above it among its peers; the first looks at the second. Peers are: houses of the same level in the nation; the kings of a continent; all private owners and the player in a nation; villages of a region; cities of a nation. Without a peer there is no race.
- **SR2 [Draft] The pace.** `pace = 1000 + 1000 x zeal x closeness`, with closeness = smaller figure / larger figure. The race is hottest between equals and calm where one is far ahead. Example with full zeal: 900 against 1,000 gives 1,900 permille; 100 against 1,000 gives 1,100. It never exceeds twice the ordinary pace. In a crowded field nearly everybody has a close rival, so most of those with zeal race there.
- **SR3 [Draft] Zeal by the types that exist.** No new draw:

| Zeal | Noble house, king (ruling) | Private owner (aid habit) | The rich of a place (investing) |
|---|---|---|---|
| 1 | extractor | customary | trend |
| ½ | matcher | calculating | value |
| 0 | improver | frugal | safe |

  An improver spends on works, an extractor on his table. A customary owner keeps up with his equals because one does; a calculating one goes half the way.
- **SR4 [User D22, form Draft] What the pace moves.**
  - *Houses and king:* at pace 1,900 a house spends 90% more in the week than its ordinary 2%. All of the extra buys High and Best goods, Best first. It comes only from what is above the keep and the sum set aside for works, before the fund gets its part. The king adds nothing while the treasury is short.
  - *Villa and castle:* after aid to the state, the pace also multiplies the share a house sets aside for works for show (building race BC3). The king saves nothing while the treasury is short.
  - *Private owners:* once a quarter 50 permille, times the pace, of the coins above a year of the firm's spending. This is new demand. A firm with an overdue loan or closed for new business buys nothing.
  - *The rich of a place:* the wish for High and Best goods, luxury part only, is multiplied by the pace, on top of today's wealth effect. Today's limit stays: only what is left after necessities is spent.
  - What was wanted and not found counts as unmet demand (N4), so makers, merchants and investors see it. The demand forecast reads the same pace.
- **SR5 [Draft] The player** puts goods on show where he stands. High and Best goods are used up and count at once; treasure stays his and can be taken back at that place, and then no longer counts.

### 8.3 The voice

- **SV1 [User D23, form Draft] The pot.** In the yearly review, after groups, lobbying and placed capital are counted, a pot of 300 permille of that sum is added and divided among the holders with voice, each by its share of the nation's splendour. Example: all others 1,000, so the pot is 300. King 400, a house 250, a firm 150, the player 200 of 1,000 splendour: 120, 75, 45 and 60.
- **SV2 [Draft] The average of the year.** The share comes from the mean of the four quarters. Whoever puts his silver on the table the day before the review gains little.
- **SV3 [Draft] For what.** Each holder uses it as it votes already: houses and king by type (G8, G15), firms and the player's firm by their trade (DEC-059). A house that placed nothing with the state is now heard if it shines.
- **SV4 [Draft] The king.** His own weight (G8) is reckoned on the sum with the pot. If all others abstain he reaches step 3 of 5, as approved. With 434 permille or more of the nation's splendour he reaches step 4, never step 5. A king who is outshone gains nothing here.
- **SV5 [Draft] Lobbying weighs less than before.** The total grows by the pot, so the same bribe moves about a quarter less.
- **SV6 [User D10]** The voice moves tolls, licences and company tax, as today. Money growth, base rate, minting, debasement, bond limit and order of payments do not read splendour.

### 8.4 What keeps it in bounds

- **SB1 [Draft]** Only spare coins race: necessities, keep, works, the state's need and a year of a firm's costs come first.
- **SB2 [Draft]** Houses and firms buy no necessity, not even Best bread, while the place gets less than its full supply (N3).
- **SB3 [Call]** An old house can stay ahead for years through its buildings. The size of the pot, the limit on the king’s weight, the level caps and upkeep bound that advantage.
- **SB4 [Call]** No coin is made. Coins change hands faster, so prices may settle somewhat higher at the same money, luxuries first. The money rule does not answer that, by D10.
- **SB5 [Draft]** The luxury tax (10%) stays on households only. Houses and firms do not pay it, as they do not today.

### 8.5 How it plays out

| Situation | What happens | Settles? |
|---|---|---|
| Two equal extractors | both near double pace until one touches his keep; he falls behind, closeness falls, both calm down | in waves |
| One giant, many small | the giant is calm and holds most of the pot; the small race among themselves for the rest | yes |
| Improver among extractors | outshone, less voice; his place grows instead | a wanted conflict |
| Rich firm in a poor town | buys furniture and ale there; the makers' wages rise | yes |
| Hungry town | the rich buy no more bread than before; silk may still sell | yes |
| No fine goods on the shelf | unmet demand, coins stay, makers of the next quarter plan for it | slowly |
| Player with full warehouses | shows them off, is heard more, has less to sell | the player's choice |

### 8.6 What the player sees

- **SV7 [Draft]** A ladder per nation: every holder with voice, its splendour, its part of the pot, the rival above and what is missing to pass him. Splendour is public by its nature. For a place: how its rich stand among their peers. The setting text of section 3 goes with it.

### 8.7 Saves, cost, sameness

- **Save [Call].** A section `agents.splendour`: used-up and lasting part per house, place, group and the player; sums of the quarters; the pace; the player's treasure on show. Old saves stay refused, as in the other two designs.
- **Cost [Call].** Peers are sorted once a quarter. The weekly pricing gets one more factor per place for High and Best goods. No row per good and holder.
- **Same everywhere [Call].** Ties go to the lower id, sums in `i128`, every payment a `transfer`.

### 8.8 Data keys (new, placeholders)

| Key | Value | Rule |
|---|---|---|
| `splendour.used_weeks`, `splendour.lasting_weeks` | 52, 208 | SP2 |
| `splendour.treasure_permille`, `splendour.named_permille` | 250, 1500 | SP2, SP1 |
| `splendour.race_permille` | 1000 | SR2 |
| `splendour.owner_keep_weeks`, `splendour.owner_permille` | 52, 50 | SR4 |
| `splendour.voice_permille` | 300 | SV1 |
| tag `lasting` in `goods.csv` | see SP2 | SP2 |

## 9. What changes in approved texts

| Text | Change |
|---|---|
| Dispositions design, I2 | the race stands between the help for the state and the fund |
| Same, N1 | the 2% a week are the ordinary pace, no longer the most |
| Same, G15 | a house is also heard for its splendour |
| Same, 7.11 | the rich of a place race by their investing type; the rest of the households stay as they are |
| Same, O1 | "its influence last year" includes the pot |
| Guild design, PN4 | named goods also count more for splendour |
| DEC-058 | a fourth source of influence |
| DEC-127 | the wealth effect is followed by the pace; its cap of four times stays for the wealth part alone |

## 10. How it is checked

**Mechanical tests, short.** Vectors for the figure (10 High ale at worth 900: 8,100; named: 12,150; Mid: 0), the pace (1,900; 1,100; both 0: 1,000), the pot (120, 75, 45, 60; nobody shines: no pot), the king's steps (433: 3; 434: 4). Paying twice the price gives the same splendour. A purse at its keep adds nothing. No necessity is bought by a house or firm in a short place. The households of a place never enter the pot. Treasure shown in the last week of the year gives a quarter of its share at most. Coins are conserved every week. With the same books, money growth, base rate and minting do not change with splendour. Same result with 1 and 8 workers; save and load give the same week.

**For the balancing (long runs, asked for first).** Coins idle with houses and firms, before and after. Wages paid to households. High and Best output, and whether makers leave necessities for luxuries. Money in the fund and new workshops, since the race takes from the fund. Luxury prices. How often one holder has more than half of the pot.

## 11. Build order

After Task 6 of the dispositions plan (voice) and the package of protected names in the guild plan.

1. The figure and the ladder: counts only, nothing reacts.
2. The race: houses and king, private owners, the rich of a place.
3. The pot and the king's steps.
4. The player's show.

Each stage can stand alone; stage 1 alone already shows whether there is enough to compare.

## 12. Left to the builder

- Where the weekly pricing takes the factor for High and Best goods without slowing the cell loop; the forecast, the order system and the contract system read it too.
- What "a year of the firm's spending" is read from (proposed: the week's journal, summed as the guild plan does for guilds).
- How the player's treasure on show is kept apart from his cargo.

## 13. Open points

- **A building race** (temples, walls, castles) was approved on 2026-12-27 (`2026-12-27-building-race-design.md`). SP2, SR4 and SB3 now include the building race (DEC-163).
- **Nothing was simulated.** Whether the race moves enough coins, or too many, only the balancing can say.
- **300 permille for the pot** is a guess at "strong, but not decisive".
- **The fund loses money to the race.** If workshops are missing afterwards, the pace is the number to lower.
- **The luxury tax** could be laid on houses and firms too. It is left out because nobody asked for it.
