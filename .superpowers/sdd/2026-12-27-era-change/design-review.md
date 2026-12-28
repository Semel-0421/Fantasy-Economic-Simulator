# Review of the era-change design (lead, 2026-12-27)

Read: `Docs/superpowers/specs/2026-12-27-era-change-design.md` at `32e90c65` on `claude/relaxed-rubin-2zlkts`. First pass by a subagent on Opus; the lead checked the points marked "checked" in the design, the engine and the earlier decisions. "Line" is a line of the English design.

**Verdict: BLOCKED on four points.** The structure holds. Nothing below touches the user's answers (section 17), the right of 5 years or the approval.

## Blockers

1. **X2 rests on a rule that does not exist: closing does not free the plot.** Line 243: "by the existing rule: goods and coins to its owner, the plot free." In the engine `agents/facilities/closing.rs:138` only sets `level[f] = 0`, and `LandState.used` is only ever raised (`investment.rs:1021`, `state_projects.rs:609`, `subsidies.rs:392`). DEC-128 (`Docs/GDD/03_Decisions.md:720`): "A closed facility (DEC-120, off) keeps its plot." The user's answer Q2 needs the plot to come free, so write it as new work: the plot is given back at closing, who holds it afterwards, what a later founder pays, and the amendment of DEC-128. Checked.
2. **A workshop with a loan cannot close.** `can_close` (`closing.rs:41-47`) asks for `find_npc_loan(..).is_none()`, besides no open bills or contracts and an owner who covers the shortfall. After years of loss a loan is likely. Say what X2 does then: it waits, or who settles the loan (the debt rules of 12-26 and the company kinds of 12-23 apply). Coins go to all holders of shares (DEC-120 as amended 12-24), not "to its owner". Checked (line 47).
3. **An unpaid royalty has no standing.** Section 16, line 391: "It is owed and ranks behind wages and taxes". By the approved overdue-interest design (`Docs/superpowers/specs/2026-12-26-overdue-interest-design.md:33`) wages and the yearly income tax are "lost in the same week and never become a debt", so there is nothing to rank behind, and "Whether one of them becomes a debt is a decision of its own." Arrears are also missing from the saved state (line 297). Two ways out that need no new decision: (a) the unpaid part is lost that week, like wages; (b) the royalty is taken out of the proceeds when the goods are sold (`pay_from_proceeds` exists), so nothing can stay unpaid; this moves R12's base from output to sales. A royalty that becomes a debt needs the user. Checked.
4. **R14, the licence from abroad, names no way for the coins.** Each continent has its own coins (`economy/currency.rs`); in the small world every nation sits on its own continent (`data/free/map_nodes.csv`), so every such licence crosses currencies. `transfer` does not convert; payments across go through the exchange, which has limits. Name the path, what happens when the exchange cannot pay, which seller is chosen, and whether "until that right ends" ends the royalty or the use. Checked for the currencies and the map, not for the exchange code.

## To repair before the plan

5. **R11 compares the wrong things.** A holder that sells keeps the gain of its own workshops; it loses only being alone. As written (own gain against royalties, line 156) keeping is the normal case: by the design's own figures one bakery of its own gains about 3.0 M a year (line 82) and another workshop pays 150,000 to 250,000 (half of line 174), so it keeps until 12 to 20 others exist. The target "both keeping and selling occur" (line 309) is then unlikely. Compare the royalties with the part of the own gain that selling costs.
6. **Line 174 ("about ten workshops", "about 26") counts royalties only; R8 (line 150) also counts the gain of the owner's own workshops.** So an owner with one or two workshops of its own is drawn far earlier and a pure seller of licences hardly at all: private research is not dead by construction with 5 years. In the other direction R8 lets half of the others pay during the whole right, while the design spreads adoption over about 15 years (line 23): use the adoption expected inside the right. Recompute line 174 and the risk text of section 13.
7. **R7: the state's research money has no place in the order and no earmark.** The same excess is used by weekly wages, projects (they start from the whole reserve, `state_projects.rs:160`), the strategic subsidy, workshop subsidies and the repayment to the king. Pay weekly out of that week's excess, or store the sum set aside, and name its place in the order.
8. **A2 ("nothing else is started until it can be paid") stops farmland too**, whose score is the gap in necessities: against the anti-goal on hunger, and a vein without a permitted site would block for ever. Exempt farmland; block only while a site exists.
9. **S5: say that the state's royalty is not tax.** The bond limit follows expected tax; what the state's own businesses earn is not tax and widens no limit (user 12-22). Line 253, and the new kind of payment at line 292.
10. **Growth.** A closed row stays in the facility table (DEC-120, `03_Decisions.md:777`); X2 with new foundings then grows it without end, and the lists of givers for each node have no end either. Reuse rows or give them an end; drop the givers once the node is finished and its right has ended.
11. **A node filled only by the yearly gift (R13) has no largest giver (R10).** Say: no right, free use.
12. **Section 12 misses:** building race BC5 (three more candidates of the state) and BM1 to BM2 (mines and farmland buy lumber and hand tools week by week), which touch A2's "can be paid" and N3's "hand tools unwanted"; dispositions G6 (farms founded by noble houses: which method, who buys the machines); "base price" in BM2, BK2 and SP1: the data price or the usual price.

## Notes

13. The test "the state never overtakes a private leader" (line 311) contradicts R7, where the state takes a node its private giver has left.
14. Research houses: when one closes, what an idle one costs, what happens to its plot.

## The author's five points

1. **R8 with 5 years:** not dead by construction (point 6). The levers of section 13 are enough as mechanisms once 5 and 6 are repaired.
2. **A kept trunk** slows a nation for up to 5 years in an era and does not stop it: the holder's toolsmiths still sell, imports and the givers of a tenth remain. R11 as written makes keeping the rule (point 5). The user allowed the exclusive patent in so many words, so keeping stays possible: a point for the balancing, no question.
3. **R7 and A2:** D10 holds. Order, earmark and the block on farmland are missing (7, 8).
4. **R12 and P2:** workable. Once prices have fallen the royalty is a third to a half of the margin that is kept; thin trades need a look in the runs.
5. **Section 12:** point 12. No conflict found in the guild design beyond the one the design names.

## What holds

Statements about the engine the first pass found true: `START_PLAN` and the base-price gate, the memory of 52 weeks, the four readers of the base price, the change of use at half price, the stored years of loss, the era in the hash, the counts of veins. The player is covered (C1, C2, C4, C5). "Fixed at load" is replaced knowingly through DEC-137. No leftover of the 10 years, of private aether mines or of the change of use.

## Not checked

The figures of the tables were not computed again. The Korean copy and the designs of the stock market, coinage, credibility and seasons were not read against it. The exchange code for point 4. Nothing was built or run.

## Next

Repair 1 to 12 in both languages and push. The lead then reads the changed places again: a short second look, no new full review. Where a repair sets a rule or who pays (1: who holds the freed plot; 2: who settles the loan; 3 if a debt is wanted), ask the user in the session. After that the plan in both languages; it gets the lead's review and one adversarial review before any build.
