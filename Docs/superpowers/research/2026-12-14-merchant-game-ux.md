# From a merchant’s first trade to the next market day

**A player finishing a trade should be able to say where the quote came from, what they committed to, and how many units sold at what price.** Link the order to its outcome first, carry one item through town comparison, then preserve that flow in small frames. The player decides which risk to take.

2026-12-14 · Fantasy Economic Simulator web · Research and design proposals · [Source register](2026-12-14-merchant-game-ux-sources.md) · [한국어](2026-12-14-merchant-game-ux.ko.md)

| Decision | New scope for review | Intended experience | Cost and risk |
|---|---|---|---|
| 1. Order to receipt | State labels, guide exit and direct receipt access | Recover from a failed attempt | Medium. Confusing queue and fill risks duplicates |
| 2. Compare towns for one item | Selection, grade, observation age and absent observations | Build knowledge and choose a destination | Medium. Slot, currency and week confusion |
| 3. Market day in tight spaces | Space allocation, visual order and weekly feedback | Anticipate the next turn without losing context | Medium. Fixed regions compete with trading space |

**Recommended order** is 1 → 2 → 3. Apply the type, contrast and width constraints of 3 from the first draft. All three work together. This supplements the [design](../specs/2026-12-14-pixel-ui-design.md) and [plan](../plans/2026-12-14-pixel-ui.md) for review. Keep the Market day palette, quote visibility policy and bank counters. No judging-specific path.

## Method and limits

1. **Question.** Separate strategic judgment from interface friction. The unit is one player choosing an item and route, interpreting settlement and returning to play. Exclude unverified statements from the [prior audit](2026-12-14-pixel-ui-ux-research.md) and [art references](2026-12-14-pixel-ui-references.md).

2. **Collection.** Search terms included 교역소, 시세, 구매 예약, merchant route, transaction log, trade rumors, management statistics, game tutorial and player experience. Sample by task across trade and shipping (10), management and strategy (10), shops and progression (12), roles and market rules (8). G01–40 count titles once. Sources include publisher descriptions, manuals, wikis and patch notes. Exclude mere genre matches, unsourced summaries and snippet-only claims.

3. **Visual and contrary evidence.** Select 12 inspected screenshots from seven official galleries (S01–12). Record placement and cues. Cross-read eight Steam posts and replies (P01–08) for provenance, commitment, outcome, discoverability and interruption burden. Self-selected threads cannot establish prevalence, overall preference or current defects.

4. **Local cross-check.** Inspect GDD 07, web sources and four historical captures from the rust-port working copy. Compute flat-color ratios and trace a hypothetical order below. This was a static review. Builds, comparison games, live frames and human satisfaction were not tested. Three research helpers ran at low effort. Exact model names were unavailable.

## What makes the loop rewarding

- **Learning and mastery have different pacing.** A [three-game study with over 45,000 players](https://grail.cs.washington.edu/projects/game-abtesting/chi2012/) found tutorial effects varied by complexity. Offer a next step during first trade, with hide and restore. Play time alone cannot establish satisfaction.

- **Connecting observation to outcome may build mastery.** G23 and G39 motivate a notebook with clear scope. P01–03 show how quote age and discovery can go wrong. Make age legible and leave destination judgment open. Different habits in P08 favor a summary that needs no dismissal.

- **Pair identity with discovery.** S04 and S09 suggest a recognizable awning, S08 a named list. P06–07 warn about icon-only and drag-only features. Preserve the map, place and trade roles in [GDD 07](../../GDD/07_Merchant_UI_Concept.md). No new scene is required.

- **Separate dimensions of satisfaction.** The [Player Experience Inventory](https://playerexperienceinventory.org/docs) distinguishes ease and feedback from autonomy and mastery. Ask about usability and the reward of making decisions separately. Use interactive instruction and non-color cues from [Game Accessibility Guidelines](https://gameaccessibilityguidelines.com/basic/).

## Constraints found in the interface and data

These paths refer to local historical captures under web/test-results. Different dates and sizes preclude a direct language comparison.

| Capture | Visible evidence | Risk to retest |
|---|---|---|
| Dec 6 · 1280×802 ui/1280-no-preference-market.png | Five columns, order form, then requests. Cargo absent from the header | Adding hints and a column can push orders down |
| Dec 6 ui/900-no-preference-market.png | Log occupies a second row. Grades wrap | This capture is 900×746. Check 900×500 separately |
| Dec 6 ui/360-reduce-market.png | Take overlaps its border. Only part of the request list fits | Check button width and focus occlusion |
| Nov 10 ui-ko/390x844-market.png | Three item rows and tabs are visible. Quantity input is outside this view | Check discovery of the order form after selection |

**Current code.** [market.ts](../../../web/src/ui/market.ts) exposes buy, sell, consign and withdraw. Quantity or deposit edits clear preview, stale replies are ignored and confirmation queues. Display uses coinsOf(q.price) for buying and q.offer for selling. Applying the same conversion to both would risk corrupt notebook values.

[main.ts](../../../web/src/main.ts) lines 280 and 381 mount reports under Finance and pass turn reports. [reports.ts](../../../web/src/ui/reports.ts) lines 23–46 and 85–101 distinguish fills, consignment changes and settlements. Only nonempty receipts replace the list. Check dates before linking because a prior receipt may remain visible.

## Proposal 1 · From placing an order to reading the outcome

**Recommendation.** Link the existing market form and Finance receipts. S02–03 show parties and one commitment point. P04–05 flag confusion over proceeds, G19 notification priority. Apply these checks when reviewing the existing guide, order and weekly work.

1. **Discover.** In scenario 1 and free mode collapse the extra hint whenever existing instruction is open. Offer “Browse market” with empty cargo and “Choose a town” after acquisition. Use “View cargo” when ambiguous. Show arrival timing while traveling. Keep one Next week control.

2. **Act.** Group item, grade, direction, quantity, currency, payment and preview. Invalidate confirmation immediately on edit. Enable “주문 넣기 / Queue order” only on a valid current preview. Cancel returns to the selected row. Never infer insufficient cash without evidence.

3. **Commit.** On acknowledgement announce “주문 대기 중 · 다음 주에 처리 / Queued · processes next week” once. This takes priority over another buy hint. Prevent duplicate submissions while permitting intentional new orders. Queued cancellation needs E1. Consignment withdrawal has its own command.

4. **Reward and recover.** Offer a sale receipt only after a real sale. Expand the matching dated Finance entry and return to the market selection on close. Lead with quantity on partial fills. For confirmed zero fills, show any known reason and a return action. Without evidence leave the outcome unconfirmed. Do not surface an older receipt as new. End guidance on opening a first sale receipt or dismissing the guide.

**Desk walkthrough** · One hypothetical sale in one currency. These values illustrate the design.

| Stage | Visible line | Interpretation |
|---|---|---|
| Week 7 edit | Sell 6 mid-grade apples · preview 6 × 8 silver | Editing to 4 invalidates the preview for 6 |
| Reconfirmed | 4 queued · processes next week | No proceeds booked |
| Next result | Sold 3 of 4 · 7 silver each · proceeds 21 silver | No assumption about reordering the remainder |

For a single fill in one currency, proceeds equal filled units × actual unit price. Distinguish gross proceeds, net profit and weekly purse movement. Show reported consignment proceeds and operator fee separately to avoid double subtraction. Without a reliable link key in the [event schema](../../../web/src/sim/types.ts), open the week’s group and avoid amount-based matching. Persistent order tracing and cost allocation need separate engine review.

## Proposal 2 · A price notebook that follows one item across towns

**Recommendation.** Carry the item, grade and list position through market and map selection. See S01, S03, G15 and G18. Map and [route list](../../../web/src/ui/travel.ts) share a selection. Inspection is free of side effects. Departure requires an explicit command. Discard the previous preview on destination change.

> Example · Week 7, carrying 4 mid-grade apples  
> Here at Ferry · Sell here for 6 silver each  
> Selected Pineport · Last seen sell price 8 silver · Week 4, 3 weeks ago  
> [View route]  [Observations]  [Back to market]

| Edge case | Display rule |
|---|---|
| Unvisited or unseen grade | “관측 기록 없음 / No observation”. Avoid zero, estimates and substitute grades |
| No prior quote for first route | Supply the known journey duration and destination. No promise of availability or profit |
| Same week or year boundary | Update that observation within a week. Age is the absolute-turn difference in one run. Year 1 week 52 to year 2 week 1 is one week |
| Three-week gap | Label the comparison “since observation 3 weeks ago”. Leave intervening weeks blank |
| Different or unknown currencies | Preserve currency on each amount. Avoid cross-currency rankings or differences. Withhold comparisons of unknown currency |
| Slot change or new run | Restore matching observations only. Older saves, invalid records or denied storage must still play with an empty notebook |

Use up to eight local observations as proposed in tasks 5–6. Scenarios use the [turn.ts](../../../web/src/ui/turn.ts) start offset and session memory. Pair free-mode manual and auto saves with the corresponding observation snapshot. Remote comparisons expose last observed sell price and date only. Omit remote supply, demand, predicted profit and recommendations. No route cost quote (E2), engine persistence (E3) or unseen weekly series (E4) is required.

## Proposal 3 · Market day atmosphere with room to play

**Recommendation.** Preserve the reading order of status, item, then outcome across sizes. See G11, G19 and S06–10. Dark wood carries week, actual location, purse and cargo. Put figures on parchment and use warm wood in gutters. Mark position with a solid shape and destination with a ring and label. Reserve red and teal awnings for place identity. Warnings carry shape and reason.

| Frame | Default and overflow behavior |
|---|---|
| 1280×800 | Map left, market right. Only selection shows quote details. Separate orders from requests |
| 1280×600 · 900×500 · 899×500 · 768×450 | Shared short layout. Fold routes to a line and narrow the map during edits. Move secondary tabs into More before wrapping. Keep horizontal scrolling local to tables |
| 768×1024 · 390×640 | Half sheet at rest, expand to order on selection. Read position and target separately and return to map in one action |
| 360×740 · 320×568 · 1280×800 at 200% zoom | Allow a two-line header. Place quantity and accept below request text. Scroll focused fields, confirm and cancel clear of the on-screen keyboard |

**Height check.** The [phone.css](../../../web/src/ui/phone.css) 46dvh sheet at 640px is 294.4px high. Remove a 44px handle, 56px Next week and at least 44px of tabs. At most 150.4px remains before padding and safe areas. Three lines at 16px and 1.5 spacing plus two 44px action rows already need 160px. Keep selection summary at rest and expand for edits. Apply the 35% map target at rest, retaining a map return action during edits. At widths from 900px, the [shell.css](../../../web/src/ui/shell.css) 560px map floor alone exceeds 500px by 60px. These are CSS calculations, not measured clipping.

**Feedback and repetition.** Update selection corners and item name immediately. After resolution summarize evidenced fills, arrival or deadlines in one line with access to existing details. Reserve dialogs for required choices. Avoid repeating the same notice through news, guidance and celebration. Skip extra effects during growth presentation. Preserve amounts and status with reduced motion.

### Contrast and control checks

Recompute [tokens](../../../web/src/ui/tokens.css) and proposed Market day colors using linearized sRGB relative luminance. Check text, control boundaries, focus occlusion, targets and status separately per [WCAG 2.2](https://www.w3.org/TR/WCAG22/) 1.4.3, 1.4.11, 2.4.11, 2.5.8 and 4.1.3. Project targets are 4.5:1 for ordinary text, 3:1 for essential boundaries, 44×44 CSS px for touch or compact controls and 24×24 elsewhere.

| Foreground / background | Ratio | Recommendation |
|---|---|---|
| #2B2118 / #B07716 → #F3C14A | 4.12 → 9.40 | Use bright gold behind Next week |
| #2B2118 / #F3E9D2 | 13.05 | Tables and body |
| #A67C52 → #6B5135 / #DBA463 | 1.69 → 3.33 | Darken the card boundary on light wood |
| #F3C14A / #DBA463 · #F3E9D2 | 1.32 · 1.39 | Avoid a gold-only focus ring on light surfaces |
| #2F5D62 / #DBA463 · #F3E9D2 · #2B2118 | 3.32 · 6.08 · 2.15 | Teal focus on light surfaces, bright gold on dark |
| #F3E9D2 → #2B2118 / #3C9F9C | 2.62 → 4.97 | Dark text over flat sea. Opaque labels over textures |

Set Korean and English body, table and button text at least 16 CSS px, right-align tabular figures and favor pixel faces for titles. See Xbox guidance on [text](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/101), [contrast](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/102) and [redundant cues](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/103). Following [objectives](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/109), [navigation](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/112), [context](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/114) and [timing](https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/116), let players revisit guidance and outcomes after notices fade. Flat colors alone cannot certify a rendered screen.

## Validation after approval

The following **proposed study** uses preliminary targets for finding problems. No outcome or statistical significance is claimed.

1. Match build conditions, starting state, language and input. Start with 12 participants, six per language including four newcomers and two experienced players each. Balance languages and experience for six first exposures per version. For subsequent comparisons use equivalent items and counterbalance order.

2. Observe item choice, edit, cancel, reorder, travel, sale and receipt without coaching over ten minutes. Record economic blockers separately. Log completion time, completions over attempts, mistaken confirmations, help requests, abandonment point and backtracking.

3. Ask whether the price is guaranteed, what actually sold and which town they would choose next and why. Rate readability, agency, satisfaction with understanding the result and willingness to trade again separately from 1–7 with reasons. These local questions are not validated PXI scores.

4. **Provisional criteria.** Seek 5 of 6 first-time prototype users reaching a receipt unaided within ten minutes. Seek 10 of 12 after prototype exposure correctly reporting both quote age and filled quantity. Rework any duplicate commitment, wrong receipt or slot leak. Target medians of at least 5 for readability and agency separately. Investigate any regression versus baseline. Speed alone cannot justify adoption.

5. **Technical review.** Across listed sizes check Korean and English copy, all 21 language keys, actual iframe dimensions, long names, large values, Tab, reverse Tab, Escape return, touch and keyboard alternatives, status announcements, zoom and reduced motion. Include blocked storage, same-week revisit, year rollover, late replies, partial and zero fills, consignments and multiple currencies. Capture texture contrast, page overflow and clipped actions. Collect only consented anonymous local notes without in-game telemetry.

All three proposals concern web presentation. Plan 3 engine work and Plan 4 bank counters remain untouched. Incorporation into the existing design awaits review.
