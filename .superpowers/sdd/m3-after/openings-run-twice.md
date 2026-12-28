# The openings of the quarter that run twice

Model: Opus. Order F of 12-28 (user's date), a diagnosis: no engine file changed. Measured on 2026-12-28 (UTC) on `52a49db1`, seed 1, `data/fullscale`, release profile, one worker.

## In short

- **All 22 openings have one cause.** A private enterprise passes the check of its hire, the company tax of the closed quarter then takes the coins, and the payment is refused. No exit and no payout took a coin from any of them.
- **They are more frequent after year 10 because more enterprises are exposed**: more hires are asked for, and more enterprises still owe tax at the opening. The share of exposed hires that is refused does not rise.
- **The second pass went through in 21 of 22.** Turn 1469 needed a third. The thirty-year report counts it as two; that is wrong.
- **The memory peak is the restore itself**, in the step that writes out and reads back the statistics. It is neither the kept copies nor the second run. A smaller or later capture does not remove it.
- **Recommended: repair A.** The check keeps back the company tax that is already known. Tried on all 30 years: no opening runs twice, and the world hash is the same at every one of the 30 year ends. The decided order of the opening stays.
- **Repair B beside it**, for the restores that stay possible: put back only the journal. Tried on 15 years with the same hashes; the highest peak falls from 2,116 to 1,747 MiB.

## How it was traced

I replayed the 30 years in six pieces from the kept saves (years 0, 3, 10, 15, 20, 25) with a copy of the engine that prints each check, each payment, the journal entries between them and the memory at each step. All 30 year-end hashes equal the thirty-year run, and the same 22 openings ran more than once.

Three pieces ran side by side. So times from the replay are only compared with each other; times "in the thirty-year run" come from that run.

## 1. What refused the first pass

The check is `prepare_hires` (`hiring/lifecycle.rs:566`), step 2 of `apply_opening`. The company tax is `settle_continuing_companies`, step 5. The payment is `complete_hires` (`lifecycle.rs:597`), the last step, and it is what refuses.

First passes: 34 hires refused, of 12 enterprises, in 29 cases of one enterprise at one opening.

| Kind | Cases | What happens |
|---|---:|---|
| The tax takes the whole purse | 27 | Nothing is left for the hire. The rest of the tax becomes a debt. In 6 cases the purse stood at exactly 100,000, the start cash an enterprise keeps when it invests |
| The tax is paid in full and leaves too little | 2 | Turn 689: 30,316 short of 180,000. Turn 741, enterprise 2716: 15,862 short of 50,000 |

The due is always the company tax to the treasury of the enterprise's own nation, in its own currency. The price is what the old owner of the row gets: 10,000 (22 times), 50,000 (10) or 180,000 (2). No role was declined.

| Turn | Year | Enterprise | Its rows | Coins at the check | Tax due | Coins after the tax | Tax still owed | Hires refused |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| 221 | 4 | 2877 | 3 | 79,321 | 217,801 | 0 | 138,480 | 10,000 |
| 325 | 6 | 2893 | 2 | 100,000 | 235,949 | 0 | 135,949 | 10,000 |
| 325 | 6 | 2438 | 2 | 100,000 | 2,675,676 | 0 | 2,575,676 | 50,000 |
| 325 | 6 | 3369 | 2 | 100,000 | 1,174,762 | 0 | 1,074,762 | 10,000 |
| 403 | 8 | 3053 | 2 | 39,520 | 50,629 | 0 | 11,109 | 10,000 |
| 637 | 12 | 3695 | 3 | 253,013 | 718,005 | 0 | 464,992 | 10,000 |
| 689 | 13 | 3695 | 3 | 744,618 | 404,934 | 339,684 | 0 | 180,000, 180,000 |
| 741 | 14 | 3440 | 3 | 100,000 | 2,616,250 | 0 | 2,516,250 | 50,000, 10,000 |
| 741 | 14 | 2716 | 8 | 52,823 | 18,685 | 34,138 | 0 | 50,000 |
| 741 | 14 | 3695 | 5 | 100,000 | 569,979 | 0 | 469,979 | 10,000 |
| 767 | 15 | 2716 | 9 | 73,062 | 190,689 | 0 | 117,627 | 50,000 |
| 793 | 15 | 3509 | 3 | 103,378 | 2,724,875 | 0 | 2,621,497 | 10,000 |
| 845 | 16 | 2993 | 4 | 95,113 | 517,523 | 0 | 422,410 | 50,000, 10,000 |
| 845 | 16 | 3168 | 3 | 100,000 | 2,809,352 | 0 | 2,709,352 | 10,000 |
| 858 | 17 | 2716 | 11 | 81,044 | 94,954 | 0 | 13,910 | 10,000 |
| 897 | 17 | 2993 | 4 | 555,361 | 1,947,805 | 0 | 1,392,444 | 50,000, 10,000 |
| 1027 | 20 | 2716 | 11 | 19,210 | 103,859 | 0 | 84,649 | 10,000 |
| 1053 | 20 | 3168 | 3 | 83,567 | 753,604 | 0 | 670,037 | 10,000 |
| 1053 | 20 | 3509 | 4 | 103,095 | 3,128,887 | 0 | 3,025,792 | 10,000 |
| 1209 | 23 | 3509 | 4 | 853,885 | 3,608,606 | 0 | 2,754,721 | 10,000, 10,000 |
| 1300 | 25 | 2716 | 12 | 60,522 | 212,129 | 0 | 151,607 | 50,000 |
| 1313 | 25 | 3369 | 7 | 1,198,889 | 2,523,432 | 0 | 1,324,543 | 10,000 |
| 1352 | 26 | 2716 | 12 | 57,845 | 392,046 | 0 | 334,201 | 50,000 |
| 1391 | 27 | 2716 | 12 | 40,483 | 59,341 | 0 | 18,858 | 10,000 |
| 1417 | 27 | 2716 | 12 | 86,669 | 677,122 | 0 | 590,453 | 50,000 |
| 1469 | 28 | 2877 | 3 | 107,016 | 548,708 | 0 | 441,692 | 10,000 |
| 1469 | 28 | 2716 | 12 | 60,433 | 587,935 | 0 | 527,502 | 50,000 |
| 1560 | 30 | 3116 | 11 | 33,649 | 123,625 | 0 | 89,976 | 10,000 |
| 1573 | 30 | 2993 | 7 | 2,716,473 | 3,365,070 | 0 | 648,597 | 10,000 |

In the 27 cases the whole price is missing. Turn 1469 refused a further hire of 2716 (50,000) in its second pass; see point 3.

**Why tax is still due at the opening.** The tax is paid in weekly advances (`prepay`, `tax/weekly.rs:392`). They take coins of the enterprise and of its rows, not those of its facilities. What an advance could not take is due at the opening. In all 120 openings every enterprise that owed 100 coins or more had enough coins in its facilities: 18.9 million on average in years 26 to 30, against 0.3 million owed. So it is not poverty; the coins lie elsewhere.

## 2. Why more often after year 10

Sums over the 20 openings of each five years, private enterprises only; the last three rows are averages for one opening.

| Years | 1–5 | 6–10 | 11–15 | 16–20 | 21–25 | 26–30 |
|---|---:|---:|---:|---:|---:|---:|
| Openings that ran more than once | 1 | 2 | 5 | 5 | 3 | 6 |
| Hires checked for coins | 82 | 219 | 353 | 285 | 255 | 256 |
| – payable at the check | 55 | 127 | 211 | 135 | 165 | 145 |
| – payable, and tax is due | 5 | 10 | 28 | 33 | 28 | 24 |
| – of these refused in the first pass | 1 | 4 | 9 | 9 | 4 | 7 |
| Enterprises in the quarterly tax | 692 | 430 | 360 | 364 | 377 | 410 |
| – owing 100 or more at the opening | 15 | 19 | 25 | 27 | 33 | 41 |
| – owed by all of them, millions | 3.6 | 2.9 | 6.3 | 7.7 | 10.2 | 13.0 |

- **More exposed hires**: 15 in the first decade, 61 in the second, 52 in the third. Of these 5, 18 and 11 were refused: 33, 30 and 21 %.
- **More hires**: enterprises ask for three to four times as many as in years 1 to 5.
- **More tax still due**: fewer enterprises are in the quarterly tax than in years 1 to 5, but nearly three times as many of them owe, and the median sum they owe rises from about 9,600 to 32,600.
- **The same few come back.** Enterprise 2716 is in 9 of the 22 openings while it grows to 12 rows; 3695, 3509 and 2993 are in three each.

## 3. The second pass

- In 21 of 22 openings it went through.
- **At turn 1469 it was refused again.** 2716 (60,433 coins) asked for two rows at 50,000. In the first pass the check allowed one and refused the other. With the first one struck out, the check of the second pass allowed the other, and the same tax took the coins again. The third pass went through. The thirty-year report counts "2.8 s" for one restore there; it is two.
- **The restore changes nothing for the enterprise.** The same tax takes the same coins and leaves the same debt. The only difference is that the refused hire is no longer in the plan. So the annual tax window of that row is not closed early, and the row is free for the choice of roles.
- **Nobody gains from the second pass**: in all 22 openings the last pass completed exactly the hires with a price that the first had paid.

## 4. The memory

Turn 845, the highest peak of the thirty-year run, in the replay. "Live" is what the program holds, "process" what the system counts. MiB.

| Step | Live, highest | Process, highest |
|---|---:|---:|
| First pass, copies included | 1,727 | 1,454 |
| Restore: components read back | 2,075 | 1,650 |
| **Restore: statistics read back** | **2,430** | **2,037** |
| Second pass | 1,453 | 1,504 |

- **The kept copies** are 142 to 170 MiB, of which contracts 128 and markets 27. They are in the first pass of every opening, also of those that run once.
- **The statistics step** (`StatsRollback::restore`, `stats/save/rollback.rs:94`) writes out the whole live statistics, about 220 MB, and reads them back beside the old ones. Only the journal can have changed since the capture, and its copy is empty at an opening.
- **It also stays in the process afterwards.** In the piece from year 15 the process stood at 1,300 MiB before turn 845 and at 1,860 from turn 910 on; with repair A it stays at 1,300 to 1,340. So a second pass also lifts later peaks: year 18 has none and still peaks at 2,016 MiB in the replay, with repair A at 1,481.
- **A later capture changes nothing**: each component is already copied only when it is first written, the first step of the opening writes, and the refusal comes in the last step.
- **A smaller capture** would lower the component step, not the statistics step on top of it.

## 5. The repairs, as options

| | What it does | Rules | World | Saves |
|---|---|---|---|---|
| **A** | The check starts from the coins less the company tax already known | Decided order unchanged. An enterprise that gets coins between check and payment can be refused where it could pay today, as already accepted for the running total | **Same** in all 30 years | All 22 second passes: 47 s of 2,156 s in the thirty-year run; the memory peak |
| **B** | The restore puts back only the journal of the statistics | None | **Same** (15 years tried) | About 1 s of 1.6 s for each restore; 340 to 420 MiB of the peak |
| **C** | A hire that cannot be paid is left out at the payment, without a restore | **Changes a rule**: the row's annual tax window stays closed early, and the row has missed the choice of roles | Can change from turn 221 on; not tried | As A |
| **D** | The company tax is settled before the check | **Changes the decided order** (merchant-exits design §8, steps 2 to 7): the tax would come before the annual closings, dismissals and exits | Can change from the first opening on; not tried | As A |
| **E** | Smaller or later capture | None | Same | Does not remove the peak (point 4) |
| **F** | Leave it | None | Same | Nothing |

**A in detail.** `pending_assessment` (`tax/weekly.rs:503`) already gives the exact sum before the tax is taken; the design uses it the same way for the share of a leaver (merchant-exits design §5.3). In `prepare_hires` the running total `promised` of an employer starts at that sum instead of 0. This is the "compute" half of choice B in `stage3-findings.md`. What I wrote there still holds: it cannot always give today's result, because coins can come in during the opening. New is that this never mattered in 30 years.

- *By calculation*: for all 1,766 hires checked for coins in 30 years, by employers of every kind, its answer equals what happened in the end. No difference.
- *By trial*: 120 openings, none ran twice, all 30 year-end hashes equal.
- *Memory in the replay*: the highest peak falls from 2,116 to 1,508 MiB. Against year 2 that is 1.20 at most, where the limit is 1.5.
- *Time in the thirty-year run*: without the second passes the eight weeks above 8 s would be 5.3 to 7.8 s. The opening for each group would be 1.04 and 1.21 at years 20 and 30 instead of 2.03 and 2.28.
- *What stays*: the loop and its restore. Coins that leave through an exit or a payout, or a declined role, can still cause a second pass. None did in 30 years.
- *Tests*: those that produce the second pass by the company tax (`owe_a_hire_in_tax` in `hiring/rollback_tests.rs`) need another way to produce it.

**B in detail.** The checking build already asserts at every restore that nothing but the journal changed. In the trial the restores took 0.58 s instead of 1.60 s on average, and the highest peak was 1,747 MiB, 1.39 against year 2.

**Whether A touches a decided rule** is for the lead to judge. I read it as no: the order stays, and the same hires are refused as today. The one difference is the case in the table, and it did not occur.

**Not proposed, only noted:** the weekly advance could also take coins from the facilities. That would remove most of the tax due at an opening. It changes who holds the coins every week, so it is a rule for the user.

## What I did not trace

- Seed 2, and more than one worker.
- Why each single advance went unpaid. That advances do not reach the facilities' coins is read in the code; their coins were counted only at the openings.
- Memory of A or B in an unbroken run. The replay starts afresh from a save every five years or so, so its peaks are lower than a long run's in years without a second pass (year 11: 1,427 against 1,721 MiB).
- The trial code is a scratch copy: no tests, no clippy. Its conversion of a tax due in a foreign currency never ran, because no employer with a hire owed one.
- C and D were not run.

## Raw files

In `openings-run-twice/`:

- `refused-hires.csv`: the 35 refusals with coins at each step.
- `hires-checked.csv`: all 1,766 hires checked for coins, what happened, and the answer of repair A.
- `openings.csv`: the 120 openings with passes, hires and tax owed.
- `memory-by-step.csv`: memory at each step of the 22 openings.
- `restore-sections-turn-845.csv`: the components read back at one restore.
- `trials.csv`: hashes, openings that ran more than once and peak memory of each year for the replay, A, B and both.
