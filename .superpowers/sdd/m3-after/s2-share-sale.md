# Order S: Chapter 2 cannot sell its shares back

Local branch `claude/s2-share-sale`, pushed to `claude/eager-planck-4wbhpn`. Model: Opus, no subagents. The measurements ran on `rust-port` at `f06f9280`, before the join of W5, W7 and W4; the numbers can shift a little since.

**Result:** no fault in the code. The group that must buy the shares has become poor by the week of the rumour. Rules and data are unchanged; the user chooses a way out below.

## 1. Reproduced

`scenario_s2::the_shares_can_be_sold_on_the_rumour`, `#[ignore]`d as open. It fails as reported: `Other`, "The group cannot pay for them." It runs 792 s in a release build with the profile `long`.

## 2. What happens

- **Buyer:** only the group that owns the workshop (group 2469, a private enterprise with 14 facilities), all or nothing, at `share_price`, from the group's own account. The workshop's cash and the households are not asked.
- **At turn 33:** the group holds 86,510. Twenty shares at 22,035 cost 440,700. It can pay for 3.
- **Units:** share price, orders (600,000), dividend (1,000), start coins (1,000,000), the 100,000 a group keeps, facility values and least prices are all in silver. Nothing is left in the old unit. Preview and sale read the same account and the same amount.

| Turn | Group cash | Share price | Shares it can buy |
|---|---|---|---|
| 26 | 559,904 | 12,786 | 43 |
| 27 | 780,710 | 13,133 | 59 |
| 28 | 621,455 | 13,489 | 46 |
| 29 | 444,035 | 20,467 | 21 |
| 30 | 250,547 | 20,868 | 12 |
| 31 | 100,000 | 21,038 | 4 |
| 32 | 95,804 | 21,467 | 4 |
| **33, rumour** | **86,510** | **22,035** | **3** |
| 34 | 76,245 | 10,310 | 7 |
| 35 | 65,073 | 10,580 | 6 |
| 36 | 53,939 | 10,857 | 4 |
| 37 | 42,892 | 11,139 | 3 |

**Could the sale ever succeed?** Yes, at turns 26 to 29 (to the end of chapter week 3). From turn 30 on, no longer, up to turn 37 where the trace ends. Without the player's purchase the group also runs down to 100,000 by turn 30.

**Why it is poor:** each week the group fills the working cash of its other facilities (four weeks of upkeep and inputs, DEC-097). Two of them, a potter (402) and a chandlery (409), take 63,000 to 105,000 a week each, because their inputs got dearer. This stops at the 100,000 a group keeps. After that, account fee, wages and bonds use up the rest. The group is not poor as a whole: its facilities hold 7.6 to 9.3 million, the workshop alone 1,043,190 at turn 33.

This is the same cause as "Scenario 2 (open, not repaired)" in `long-tests.md`, where the golden path and the save test fail.

## 3. Ways out, for the user to choose

**A. In the chapter: the group gets coins in the week of the rumour (recommended).** A small new scripted effect moves about 355,000 from an account that has them to the group, so no coin is created. All 20 shares sell at once and the lesson stays as written. No other game changes. The coins must come in that same week, or the group passes them on to its facilities. If the workshop itself pays, its value and so the share price fall (about 19,100 a share, estimated), and about 295,000 is enough. Not built or measured.

**B. In the rules: the households buy what the group cannot.** The code exists: a forced sale of the player's shares works like this (DEC-130). Measured at turn 33: 13 of the 20 shares sell for 286,455, 3 to the group and 10 to the nation's households; then the households' offers of that week are used up. So the sale must also become partial, and the last 7 shares wait. This changes selling in every game.

**C. In the chapter: text and timing only.** The rumour comes by the end of week 3, when the group can still pay, or the chapter asks for fewer shares. Smallest change, but it moves the rumour before the dividend of week five.

`long-tests.md` notes that both objectives of the chapter are still reached when only 3 shares are sold.

## Checks

fmt and clippy with `-D warnings`: clean. Only the new test was added.
