---
doc: INDEX
title: Fantasy Economic Simulator design index
status: draft
updated: 2026-11-01
---

# Fantasy Economic Simulator design docs

> Read order: this file, then only the documents for the task at hand.
> Status markers: [Confirmed] decided by the user · [Draft] provisional · [TBD] needed but open (has a Q).
> IDs: SYS-* system · DEC-* decision · Q-* open question.

## At a glance
| Item | Value |
|---|---|
| Public title (DEC-152) | [Why Save the World When You Can Buy It?](09_Title_and_Pitch.md) · [세상을 살 수 있는데 굳이 구해야 할까?](09_Title_and_Pitch.ko.md) |
| Pitch | A peddler in one kingdom grows into a five-continent trading power; lower tiers automate as the business scales |
| Genre | Turn-based economic simulation |
| Visual style | 2D pixel art |
| Platform direction | Windows desktop first. Android and web are earlier delivery targets. See [08_Windows_Direction.md](08_Windows_Direction.md). |
| Unity version | 6000.6.6f1 (URP 2D) |
| Turn | 1 week (52 turns per year) |
| Start | A random village, no bank access (DEC-040) |
| World | 5 continents, 25 nations, 50 regions, 250 cities, 1,250 villages |
| Goods | 20 categories x 50 goods x 4 grades = 4,000 items |
| Stage | Economy simulation built (P1 to P13d, labor, tax, state economy); refactored to the enforced limits (DEC-108); balance next; P14 to P18 ready (see 04_Roadmap) |

## Document map
| Document | Contents |
|---|---|
| [00_Architecture.md](00_Architecture.md) | Assemblies, world model, markets, determinism, pipeline, LOD, currency, save/load (as built) |
| [01_Extension_Guide.md](01_Extension_Guide.md) | How to add systems, state, commands, views and Burst jobs |
| [02_Data_Formats.md](02_Data_Formats.md) | CSV files and config keys (as built) |
| [03_Decisions.md](03_Decisions.md) | Decision log (DEC) and open questions (Q) |
| [04_Roadmap.md](04_Roadmap.md) | Implementation phases for the economy rules |
| [05_Refactoring_Standards.md](05_Refactoring_Standards.md) | Refactoring procedure and the limits the tests enforce |
| [06_Design_Additions.md](06_Design_Additions.md) · [한국어판](06_Design_Additions.ko.md) | World map zoom and point-and-click locations |
| [08_Windows_Direction.md](08_Windows_Direction.md) · [한국어판](08_Windows_Direction.ko.md) | Windows-first direction and the native simulation prototype |
| [systems/SYS_MERCHANTS.md](systems/SYS_MERCHANTS.md) | NPC merchant arbitrage |
| [systems/SYS_PRODUCTION.md](systems/SYS_PRODUCTION.md) | Production inputs, player output, node specialties |
| [systems/SYS_INVENTORY.md](systems/SYS_INVENTORY.md) | Item weight and size, cart, warehouses, player trading |
| [systems/SYS_TRAVEL_COSTS.md](systems/SYS_TRAVEL_COSTS.md) | Travel fees and protective tolls |
| [systems/SYS_BANKING.md](systems/SYS_BANKING.md) | Banks, currency exchange, loans and seizure |
| [systems/SYS_INFRASTRUCTURE.md](systems/SYS_INFRASTRUCTURE.md) | Ports and paved roads |
| [systems/SYS_INTEREST_GROUPS.md](systems/SYS_INTEREST_GROUPS.md) | Companies, guilds, state and private enterprises |
| [systems/SYS_STATE_ECONOMY.md](systems/SYS_STATE_ECONOMY.md) | Labor market, income tax, defense, land development, subsidies |
| [systems/SYS_LICENSES.md](systems/SYS_LICENSES.md) | Licenses for special goods |
| [systems/SYS_ROUTE_HAZARDS.md](systems/SYS_ROUTE_HAZARDS.md) | Hard terrain and random encounters |
| [systems/SYS_MARKETS.md](systems/SYS_MARKETS.md) | Demand, necessity/luxury elasticity |
| [systems/SYS_PLAYER_START.md](systems/SYS_PLAYER_START.md) | Random village start |
| [01_Overview.md](01_Overview.md) | Goal, core loop, ranks at a glance |
| [systems/SYS_PROGRESSION.md](systems/SYS_PROGRESSION.md) | Ranks and ruin |
| [references/EconomySystemSpecification.md](references/EconomySystemSpecification.md) | Outside reference, not decided: data-oriented backend with trait-based agents, rumors, a changing hierarchy and a genetic algorithm (differs from DEC-003, DEC-043 and the static map) |
| [systems/SYS_AUTOMATION.md](systems/SYS_AUTOMATION.md) | Facility managers and hired merchant groups |

Documents 00 and 02 describe the built code; `systems/` holds each system's rules, with implementation
notes saying what is built.

## Open questions
Detail: [03_Decisions.md](03_Decisions.md)

| ID | Question | Blocks |
|---|---|---|
| Q-030 | Basic price index basket (deferred by the user) | Later |

## Recent changes
See [CHANGELOG.md](CHANGELOG.md).
