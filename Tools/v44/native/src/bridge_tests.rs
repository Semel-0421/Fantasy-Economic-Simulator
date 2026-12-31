//! Serves the real session to a browser for `commands-live.cjs`. Never part of a build.
//! Staging writes an ordinary save slot, so the UI still loads it through its own route.
use crate::{
    session::{Request, Session},
    slot::Snapshot,
    trade::Game,
};
use fes_sim::{
    CommandResult, SimContext,
    agents::{
        BankState, GroupTable, LandState, PlayerState, PolicyState, PrivateBanks,
        asset_prices::PLAYER_HOLDER,
        banks::AuctionTable,
        cargo::{CargoTable, PLAYER_CART},
        facilities::{FacilityTable, OWNER_BANK, OWNER_NPC, OWNER_PLAYER},
        groups::{KIND_GUILD, city_of},
        investment::{expansion_possible, may_stand},
        private_banks::{
            fund::FundVentureShares,
            shares::{BankShareTable, share_price},
        },
        regional_guilds::guild_region,
        securities::VentureTable,
        share_capital::{IssueRight, ShareCapital},
    },
    commands::support::{nodes, player, player_nation_node, refs},
    economy::{CurrencyState, HouseholdCash, MarketStore, MiningRights, mining_rights},
    stats::Account,
    world::{NodeBanks, NodePorts},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::Path,
};

/// Free play ships with disclosure adjustments off. Only a bridge asked for them turns them on.
pub fn rules(data: &mut fes_data::InMemoryDataSource) {
    if std::env::var_os("V44_BRIDGE_DISCLOSURE").is_some() {
        let base = include_str!("../../../../data/free/config.csv").trim_end();
        data.add(
            "config.csv",
            &format!("{base}\nstatistics.fraud_enabled,1\n"),
        );
    }
}

const WEALTH: i64 = 1_000_000;

#[derive(Debug)]
struct Staging(Vec<Value>);

impl fes_sim::commands::Command for Staging {
    fn validate(&self, _: &SimContext) -> CommandResult {
        CommandResult::Ok
    }
    fn apply(&self, ctx: &mut SimContext) {
        for step in &self.0 {
            stage(ctx, step);
        }
    }
}

fn local_facility(ctx: &SimContext, test: impl Fn(usize) -> bool) -> usize {
    let table = ctx.world.get::<FacilityTable>();
    let here = player(ctx).node;
    (0..table.count())
        .find(|&f| table.node[f] == here && table.level[f] > 0 && test(f))
        .expect("facility here")
}

fn is_mine(ctx: &SimContext, f: usize) -> bool {
    let def = ctx.world.get::<FacilityTable>().def_index[f];
    mining_rights::mined_metal(&ctx.services.database, def).is_some()
}

fn improvable(ctx: &SimContext, f: usize) -> bool {
    let table = ctx.world.get::<FacilityTable>();
    let db = &ctx.services.database;
    let def = &db.facilities[table.def_index[f] as usize];
    !def.state_owned
        && expansion_possible(def, table.level[f], &db.config)
        && db
            .facilities
            .iter()
            .any(|d| d.index != def.index && may_stand(d, nodes(ctx), table.node[f]))
}

fn suits(ctx: &SimContext, node: i32, need: &str) -> bool {
    let map = nodes(ctx);
    let banks = ctx.services.get::<NodeBanks>();
    let here = |test: &dyn Fn(usize) -> bool| {
        let table = ctx.world.get::<FacilityTable>();
        (0..table.count()).any(|f| {
            table.node[f] == node
                && table.level[f] > 0
                && table.owner[f] == OWNER_NPC
                && banks.nation_of(map, node) >= 0
                && test(f)
        })
    };
    match need {
        "branch" => banks.is_branch(map, node),
        "seat" => map.is_seat(node) && banks.nation_of(map, node) >= 0,
        "international" => banks.is_international_bank(map, node),
        "port" => ctx.services.get::<NodePorts>().is_port[node as usize],
        "land" => ctx.world.get::<LandState>().free(node as usize) > 0,
        "guild" => {
            let groups = ctx.world.get::<GroupTable>();
            let region = guild_region(map, node);
            city_of(map, node) == node
                && (0..groups.count())
                    .any(|g| groups.kind[g] == KIND_GUILD && groups.node[g] == region)
        }
        "exchange" => {
            let ventures = ctx.world.get::<VentureTable>();
            banks.is_branch(map, node) && ventures.continent.contains(&map.continent[node as usize])
        }
        "mine" => here(&|f| is_mine(ctx, f)),
        "improvable" => here(&|f| improvable(ctx, f)),
        _ => panic!("unknown need {need}"),
    }
}

fn stage(ctx: &mut SimContext, step: &Value) {
    let number = |key: &str, default: i64| step[key].as_i64().unwrap_or(default);
    let turn = ctx.turn();
    match step["do"].as_str().unwrap() {
        "at" => {
            let needs = step["needs"].as_array().unwrap();
            let node = (0..nodes(ctx).count() as i32)
                .find(|&n| needs.iter().all(|x| suits(ctx, n, x.as_str().unwrap())))
                .unwrap_or_else(|| panic!("no town with {needs:?}"));
            ctx.world.get_mut::<PlayerState>().node = node;
        }
        "fund" => {
            let coins = number("coins", WEALTH);
            let only = step["continent"].as_u64();
            for (i, purse) in ctx
                .world
                .get_mut::<PlayerState>()
                .coins
                .iter_mut()
                .enumerate()
            {
                if only.is_none_or(|c| c == i as u64) {
                    *purse = coins;
                }
            }
        }
        "households" => {
            // Only money above several weeks of needs is offered for shares.
            for cash in &mut ctx.world.get_mut::<HouseholdCash>().cash {
                if *cash > 0 {
                    *cash += number("coins", WEALTH);
                }
            }
        }
        "own" => {
            let mine = step["what"] == "mine";
            let f = local_facility(ctx, |f| {
                if mine {
                    is_mine(ctx, f)
                } else {
                    improvable(ctx, f)
                }
            });
            let table = ctx.world.get_mut::<FacilityTable>();
            table.owner[f] = OWNER_PLAYER;
            table.repurposable[f] = 1;
        }
        "right" => {
            let f = local_facility(ctx, |f| is_mine(ctx, f)) as i32;
            let rights = ctx.world.get_mut::<MiningRights>();
            let row = rights.row(f as usize).expect("opening right");
            if step["left"].is_null() {
                rights.remove_row(row);
            } else {
                // One staged week runs before the player sees the save.
                rights.expires_turn[row] = turn + 1 + number("left", 0) as i32;
            }
        }
        "auction" => {
            let f = local_facility(ctx, |f| {
                let table = ctx.world.get::<FacilityTable>();
                table.owner[f] == OWNER_NPC
                    && !ctx
                        .world
                        .get::<MarketStore>()
                        .titled_lots()
                        .any(|(_, lot)| lot.owner == Account::Facility(f as i32))
            });
            let nation = ctx
                .services
                .get::<NodeBanks>()
                .nation_of(nodes(ctx), player(ctx).node);
            ctx.world.get_mut::<FacilityTable>().owner[f] = OWNER_BANK;
            let table = ctx.world.get_mut::<AuctionTable>();
            table.facility.push(f as i32);
            table.lender.push(nation);
            table.closes_turn.push(turn + 3);
            table.reserve_price.push(100);
            table.player_bid.push(0);
            table.for_player_loan.push(0);
        }
        "regulate" => {
            let nation = ctx
                .services
                .get::<NodeBanks>()
                .nation_of(nodes(ctx), player_nation_node(ctx));
            let policy = ctx.world.get_mut::<PolicyState>();
            policy.licensed[nation as usize * policy.base_good_count] = 1;
        }
        "cargo" => {
            let (good, units) = (number("good", 0) as i32, number("units", 2) as i32);
            ctx.world
                .get_mut::<CargoTable>()
                .add_with_basis(PLAYER_CART, good, units, None);
        }
        "reserves" => {
            for reserve in &mut ctx.world.get_mut::<BankState>().reserve {
                *reserve += WEALTH;
            }
            for coins in &mut ctx.world.get_mut::<CurrencyState>().coin_supply {
                *coins += WEALTH;
            }
        }
        "lendable" => {
            ctx.world.get_mut::<FundVentureShares>().shares.fill(0);
        }
        "listedCompany" => {
            use fes_sim::{
                agents::{
                    asset_prices::households_holder,
                    companies::{CompanyKind, shares::CompanyShareTable},
                    groups::KIND_COMPANY,
                    intermediation::partnership::StakeForm,
                },
                testing::companies::{enter, open},
            };
            let place = player(ctx).node;
            let nation = ctx.services.get::<NodeBanks>().nation_of(nodes(ctx), place);
            let shop = local_facility(ctx, |f| {
                ctx.world.get::<FacilityTable>().owner[f] == OWNER_NPC && improvable(ctx, f)
            });
            let seed = ctx.world.get::<fes_sim::SimClock>().seed;
            let groups = ctx.world.get_mut::<GroupTable>();
            let id = groups.add(KIND_COMPANY, place, -1, WEALTH, false);
            groups.draw_habits(seed, &ctx.services.database.config);
            ctx.world.get_mut::<FacilityTable>().group[shop] = id;
            let mut firm = open(CompanyKind::JointStock, Vec::new());
            firm.form = StakeForm::Traded;
            firm.shares = 1000;
            enter(&mut ctx.world, id, firm);
            ctx.world
                .get_mut::<CompanyShareTable>()
                .add(id, households_holder(nation), 1000);
        }
        "companyRights" => {
            let away = step["abroad"] == true;
            let map = nodes(ctx);
            let home = map.continent[player(ctx).node as usize];
            let table = ctx.world.get::<FacilityTable>();
            let ventures = ctx.world.get::<VentureTable>();
            let facility = (0..table.count())
                .find(|&f| {
                    table.owner[f] == OWNER_NPC
                        && table.level[f] > 0
                        && table.group[f] >= 0
                        && (map.continent[table.node[f] as usize] != home) == away
                })
                .expect("issuing facility");
            let venture = (0..ventures.count())
                .find(|&v| (ventures.continent[v] != home) == away)
                .expect("issuing venture");
            // Any whole price above zero serves. This one is a bank share's.
            let bank = ctx.world.get::<PrivateBanks>().trade[0];
            let price = share_price(&ctx.world, refs(ctx), bank);
            for (issuer_kind, issuer) in [(1, facility as i32), (2, venture as i32)] {
                ctx.world.get_mut::<ShareCapital>().rights.push(IssueRight {
                    issuer_kind,
                    issuer,
                    count: 5,
                    price,
                    lapses_turn: turn + 10,
                });
            }
        }
        "bankRight" | "bankControl" => {
            let nation = ctx
                .services
                .get::<NodeBanks>()
                .nation_of(nodes(ctx), player(ctx).node);
            let bank = ctx.world.get::<PrivateBanks>().trade[nation as usize];
            if step["do"] == "bankRight" {
                let price = share_price(&ctx.world, refs(ctx), bank);
                let right = IssueRight {
                    issuer_kind: 0,
                    issuer: bank,
                    count: 5,
                    price,
                    lapses_turn: turn + 10,
                };
                ctx.world.get_mut::<ShareCapital>().rights.push(right);
            } else {
                let table = ctx.world.get_mut::<BankShareTable>();
                for (holder, count) in table.holders(bank) {
                    let part = count - count / 4;
                    table.add(bank, holder, -part);
                    table.add(bank, PLAYER_HOLDER, part);
                }
            }
        }
        other => panic!("unknown step {other}"),
    }
}

fn write_slot(path: &Path, message: &Value) -> Result<Value, String> {
    let mut game = if message["from"] == "slot" {
        Snapshot::load(path)?.game()?
    } else {
        Game::new()?
    };
    let steps = message["stage"].as_array().unwrap().clone();
    if !steps.is_empty() {
        game.0.queue(Box::new(Staging(steps)));
        game.0.step().map_err(|e| e.to_string())?;
    }
    for _ in 0..message["weeks"].as_u64().unwrap_or(0) {
        game.0.step().map_err(|e| e.to_string())?;
    }
    crate::immediate::open(&mut game.0)?;
    Snapshot::capture(&game, json!([]))?.save(path)?;
    Ok(json!({"week":game.0.turn() + 1}))
}

#[test]
#[ignore = "started by commands-live.cjs"]
fn serve() {
    let dir = std::env::var_os("V44_BRIDGE_DIR").expect("temporary profile");
    let path = Path::new(&dir).join("free-p4-v2.slot");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    println!("BRIDGE {}", listener.local_addr().unwrap().port());
    let (stream, _) = listener.accept().unwrap();
    let mut output = stream.try_clone().unwrap();
    let mut session = Session::new(path.clone());
    for line in BufReader::new(stream).lines() {
        let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let reply = if message["stage"].is_array() {
            write_slot(&path, &message).unwrap_or_else(|text| json!({"failed":text}))
        } else if message["restart"] == true {
            session = Session::new(path.clone());
            json!({})
        } else {
            session.handle(serde_json::from_value::<Request>(message).unwrap())
        };
        writeln!(output, "{reply}").unwrap();
    }
}
