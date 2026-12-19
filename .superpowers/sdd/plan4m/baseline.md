# Plan 4m Task 0: base, seams and baseline

Base: `0165c322` (lane B with M1 merged: Plan 4b, the aid redesign's Task 1 and package A2). Paths are
under `engine/fes-sim/src` unless they name another folder. Where the plan's line numbers differ, this
file is right for this commit.

## Lot owners

- `economy/markets/lots.rs:196` `owner_key` takes households, a merchant, a facility, a group and the
  player, and refuses every other account, a noble and a nation with them. `lots.rs:14`
  `lot_owner_currency` says in which currency the owner is paid.
- A purchase pays the owner the price less the market's charges; a partial purchase leaves the rest of the
  lot with its owner and its arrival order.
- Purchases without an owner filter: `take_purchase` (`economy/settlement.rs:551`) from
  `agents/defense.rs:189` and `agents/contract_system/supply_week.rs:269`; `quote_owned` from
  `agents/order_system.rs:340`, `agents/ventures.rs:322`, `agents/facilities/remote_sale/opening.rs:866`,
  `commands/trade/resale.rs:414`. `quote_household` is gone.
- Callers of `owned_units`, `eligible_owned_units`, `quote_owned*`, `quote_shelf` or `buyable_units`:
  `agents/cargo.rs:715`; `contract_system/supply_week.rs:219,269`; `contract_system.rs:596,626,644`;
  `defense.rs:168,189,216`; `demand_forecast.rs:280,794`; `demand_forecast/bid_pass.rs:804`;
  `facilities/remote_sale/opening.rs:785,866`; `intermediation/agency/offer.rs:860`;
  `investment.rs:623,638`; `merchants/flow_requests.rs:147,160`; `merchants/needs.rs:34,42`;
  `merchant_vehicles.rs:161`; `order_system.rs:340`; `production/job.rs:462,476`;
  `requests/post.rs:382,396`; `requests/town.rs:135,163`; `seeding/opening/opportunities.rs:560`;
  `ventures.rs:308,322,429`; `commands/trade/resale.rs:414`; `economy/pricing/foreign.rs:154,180`;
  `pricing/mod.rs:438`; `economy/settlement.rs:301,306,314,551`; `stats/prices.rs:96`.
- Callers that hold the lot book: `demand_forecast/bid_pass.rs:780`, `intermediation/agency.rs:221`,
  `merchants/aggregate.rs:249-260`, `merchants/flow_job.rs:70`, `merchants/job.rs:175`,
  `merchants/job_search.rs:489`, `merchants/job_freight/replacement.rs:174,230`, `preview.rs:69`.
- Households: consumed in `economy/pricing/reprice.rs` `buy` (a market further up included, by
  `buy_up_chain`: the purchase is booked for the node where the buyer lives), paid in
  `agents/purses_systems.rs` `settle_sale`.

The two sovereign owners, the commission's carry and the order holds are Task 3A's. They are built in
another session and were not read further here.

## The production job

- The mines' recipes are `recipes.csv` 964-979 in both data sets (the plan says 1012-1029): one aid line and
  one mid output, no input. So a mine's batch is known before anything is used up.
- A site makes the recipe's units x 1250 permille, and 200 permille of them one grade higher: the whole line
  by one draw where the node is detailed, that share where it is aggregated (`job/output.rs`
  `specialty_share`).
- `agents/production/job.rs` `make_goods`: `plan_output` for each line, `plan_seed` (new since the plan;
  nothing for a mine), `plan_storage` (the player only), the wage on output, the payroll, `emit_costed`.
  NPC and player facilities both pass it.
- `Output` (`job/output.rs`) has two fields the plan does not name, `kept` and `seed_line`.
- Rounding, each step on its own: quantity x output (`units`), `output_mul`, the unaided cut, the upgrade by
  specialty and aid, the grade cap (`capped_output`), the market's modifier of each target.
- Facilities run one after another in index order. A forked path exists (`job/survey.rs`), but
  `Batching::RELEASE.min_forked` is `usize::MAX`; it too applies the facilities in index order on one thread.
- `modifier_mul` can be above 1 in code: it is the product of the events' multipliers
  (`economy/modifier_fold.rs`) with no upper bound, and a scenario script can add modifiers
  (`scenario/script.rs:510`). No shipped event reaches a mine of solith or argen: the free set has
  bumper_harvest (1500, crops), drought (500, crops) and mine_collapse (300, category `metal`), the
  full-scale set drought (500, crops) and a festival on demand; both metals are of category `specialty`.

## How units leave the world other than as a recipe's input

- Household use (`pricing/reprice.rs` `buy`; `agents/purses_systems.rs:311-321` for goods found at home).
- Defence purchases, used up (`agents/defense.rs`).
- Robbery on the road: `merchants/job_trip.rs:469-498`, `job_facility.rs:142-149`,
  `merchants/aggregate/carriage.rs`, `merchants/flow_job.rs`, `commands/travel.rs:537` (the player).
- A wreck (`agents/ventures.rs:121-137`).
- A warehouse claim that runs out after a bankruptcy (`production/bankruptcy.rs:284`).
- Spoiling on a market (`pricing/decay.rs`, `lots.rs:645` `spoil_with_owners`). `market.decay_permille` is 0
  in both sets (free `config.csv:241`, full-scale `:239`), so nothing spoils today, raw metal included. With
  a rate above 0 a lot on offer can spoil.

## Order of the systems

Production comes before Finance. In Finance: `economy.currency` DEFAULT, `economy.coinage` DEFAULT+1 (new
year only, not on turn 0), private banks LATE+1, `agents.state_spending` LATE+5, `agents.defense` LATE+7. The
clock is not set back when the player arrives: the weeks before count from turn 0 (26 in the free set, 20 in
the full-scale one).

A function given the world alone cannot read the node table, the recipes or the config: they are services of
the context.

## Stop conditions of Step 3

- A recipe's output is never of a higher grade than its lowest input: holds (`capped_output`).
- The outputs of NPC and player facilities pass the same step: holds (`make_goods`).
- `agents/defense.rs` is the only place a state buys goods: holds as far as a search for purchases paid from
  `Account::BankReserve` shows; state projects pay for work, not for goods.

## Smoke run of `metals_report` (one seed, one year)

A check that the report runs on this base, not a baseline: the run of three seeds over 30 years was not made.
The columns quota, spent on metal and mint gain print 0 until Tasks 1 and 3.

The first table of each set also answers which sites carry a mine at world start. The report's loops were
flattened for Clippy after the full-scale run; the free set's run was repeated with the same figures.

### `data/free` (6.7 s in release)

#### seed 1, sites and the mines on them at world start
| continent | nation | solith sites | mines | argen sites | mines |
|---|---|---|---|---|---|
| 0 | 0 | 1 | 2 | 0 | 0 |
| 1 | 1 | 0 | 0 | 1 | 2 |

#### seed 1, continent 0 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 4362419 | 4362419 | 1000 | 115 | 112 | 0/2104/744/0 | 0/0/0/0 | 870 | 0 | 48 | 101 |

#### seed 1, continent 1 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 4416023 | 4416023 | 1000 | 166 | 101 | 0/0/0/0 | 0/1639/557/0 | 0 | 345 | 42 | 159 |

#### seed 1, nations at the year's end
| year | nation | bullion value | wallet | solith quota | argen quota | spent on metal | mint gain |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 196180 | 436061 | 0 | 0 | 0 | 0 |
| 0 | 1 | 198660 | 421541 | 0 | 0 | 0 | 0 |

### `data/fullscale` (8 min in release)

#### seed 1, sites and the mines on them at world start
| continent | nation | solith sites | mines | argen sites | mines |
|---|---|---|---|---|---|
| 1 | 6 | 20 | 46 | 0 | 0 |
| 1 | 8 | 0 | 0 | 11 | 44 |
| 4 | 22 | 0 | 0 | 11 | 45 |

#### seed 1, continent 0 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 41554199 | 41554199 | 1000 | 134 | 106 | 0/0/0/0 | 0/0/0/0 | 0 | 0 | 665 | 745 |

#### seed 1, continent 1 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 41683823 | 41683823 | 1000 | 124 | 100 | 0/32218/8051/0 | 0/30296/8353/0 | 4714 | 3892 | 711 | 905 |

#### seed 1, continent 2 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 41470334 | 41470334 | 1000 | 135 | 107 | 0/0/0/0 | 0/0/0/0 | 0 | 0 | 777 | 878 |

#### seed 1, continent 3 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 41969611 | 41969611 | 1000 | 135 | 107 | 0/0/0/0 | 0/0/0/0 | 0 | 0 | 780 | 835 |

#### seed 1, continent 4 (amounts in its own coin)
| year | coin supply | path target | price index ‰ | solith price | argen price | solith dug (low/mid/high/best) | argen dug | raw solith bought | raw argen bought | jewellery bought | plate bought |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 41246844 | 41246844 | 1000 | 135 | 99 | 0/0/0/0 | 0/30986/8784/0 | 0 | 4223 | 770 | 1309 |

#### seed 1, nations at the year's end
| year | nation | bullion value | wallet | solith quota | argen quota | spent on metal | mint gain |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 373860 | 729988 | 0 | 0 | 0 | 0 |
| 0 | 1 | 373860 | 737150 | 0 | 0 | 0 | 0 |
| 0 | 2 | 373860 | 699468 | 0 | 0 | 0 | 0 |
| 0 | 3 | 373860 | 700012 | 0 | 0 | 0 | 0 |
| 0 | 4 | 373860 | 735030 | 0 | 0 | 0 | 0 |
| 0 | 5 | 375020 | 754359 | 0 | 0 | 0 | 0 |
| 0 | 6 | 375020 | 757113 | 0 | 0 | 0 | 0 |
| 0 | 7 | 375020 | 735180 | 0 | 0 | 0 | 0 |
| 0 | 8 | 375020 | 734360 | 0 | 0 | 0 | 0 |
| 0 | 9 | 375020 | 710751 | 0 | 0 | 0 | 0 |
| 0 | 10 | 373160 | 718616 | 0 | 0 | 0 | 0 |
| 0 | 11 | 373160 | 752906 | 0 | 0 | 0 | 0 |
| 0 | 12 | 373160 | 697751 | 0 | 0 | 0 | 0 |
| 0 | 13 | 373160 | 721680 | 0 | 0 | 0 | 0 |
| 0 | 14 | 373160 | 720969 | 0 | 0 | 0 | 0 |
| 0 | 15 | 377600 | 718384 | 0 | 0 | 0 | 0 |
| 0 | 16 | 377600 | 748297 | 0 | 0 | 0 | 0 |
| 0 | 17 | 377600 | 752505 | 0 | 0 | 0 | 0 |
| 0 | 18 | 377600 | 715062 | 0 | 0 | 0 | 0 |
| 0 | 19 | 377600 | 718256 | 0 | 0 | 0 | 0 |
| 0 | 20 | 371200 | 701378 | 0 | 0 | 0 | 0 |
| 0 | 21 | 371200 | 723782 | 0 | 0 | 0 | 0 |
| 0 | 22 | 371200 | 724650 | 0 | 0 | 0 | 0 |
| 0 | 23 | 371200 | 717291 | 0 | 0 | 0 | 0 |
| 0 | 24 | 371200 | 716563 | 0 | 0 | 0 | 0 |

## Gate of Task 0

- `cargo fmt --check` and `cargo clippy --workspace --all-targets --all-features -- -D warnings`: clean.
- Package gate command, `kind(lib)` and all of fes-data: 996 run, 981 passed, 15 failed. The 15 are the
  known ones (4 of fes-data `config`, 3 of `database`, 8 of `replay`); the other two known failures are
  outside this filter.
