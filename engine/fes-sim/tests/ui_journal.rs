mod common;
use fes_core::QualityGrade;
use fes_save::{read_save, write_save, RawSection};
use fes_sim::agents::{BankState, PlayerState};
use fes_sim::client::orders::{Funding, Order};
use fes_sim::economy::MarketStore;
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{PlayerCommand as P, Simulation};

fn load(sim: &Simulation, bytes: &[u8]) -> Result<Simulation, fes_sim::SimError> {
    let s = &sim.context().services;
    Simulation::load((*s.database).clone(), (*s.map).clone(), bytes)
}

fn fixture() -> (Simulation, Order) {
    let mut sim = common::build_sample(&[]);
    let ctx = sim.context_mut();
    ctx.clock_mut().turn = 25;
    let nodes = ctx.services.get::<NodeTable>();
    let site = nodes.try_find("aur_n1_r1_c1").unwrap().0;
    let currency = nodes.continent[site as usize];
    let good = ctx
        .services
        .database
        .try_get_good("grain", QualityGrade::Mid)
        .unwrap()
        .0;
    let p = ctx.world.get_mut::<PlayerState>();
    p.node = site;
    p.coins[currency as usize] = 100;
    let market = ctx.world.get_mut::<MarketStore>();
    let cell = market.try_find_cell(site as usize, good).unwrap();
    market.price[cell] = 10;
    market.good_weight[good as usize] = 1;
    market.good_size[good as usize] = 1;
    assert!(market.consign_owned(cell, Account::Households(site), 30));
    let order = Order {
        session: 1,
        actor: 1,
        revision: 0,
        turn: 25,
        reference: 42,
        site,
        command: P::BuyGoods {
            good,
            quantity: 1,
            pay_from_deposit: false,
        },
        funding: Some(Funding {
            currency,
            allow_deposit: false,
            max_debit: 10,
        }),
    };
    (sim, order)
}

#[test]
fn legacy_and_roundtrip() {
    let (mut sim, order) = fixture();
    let legacy = sim.save();
    let clean = load(&sim, &legacy).unwrap();
    assert!(clean.history().page(0, 1).is_empty());
    assert_eq!(clean.history().observation_count(), 0);
    assert!(clean.save() == legacy);
    let key = key(&order);
    sim.confirm_quote(key, 10).unwrap();
    order.submit(&mut sim, 1, 1).unwrap();
    sim.step().unwrap();
    let restored = load(&sim, &sim.save()).unwrap();
    assert_eq!(restored.history().page(0, 1).len(), 1);
    assert_eq!(restored.history().quote(key), Some((25, 10)));
    assert_eq!(restored.history(), sim.history());
}

use fes_sim::client::journal::{Direction, QuoteKey};
fn key(order: &Order) -> QuoteKey {
    let P::BuyGoods { good, .. } = order.command else {
        panic!()
    };
    QuoteKey {
        site: order.site,
        good,
        side: Direction::Buy,
        currency: order.funding.unwrap().currency,
    }
}
use fes_save::{MERCHANT_HISTORY_KEY as KEY, STATISTICS_SECTION_KEY as STATS};
use fes_sim::agents::{cargo::PLAYER_CART, CargoTable};
use fes_sim::stats::Account;
#[cfg(feature = "scenario")]
use fes_sim::stats::{transfer, TransferKind};
#[cfg(feature = "scenario")]
use fes_sim::{Command, CommandResult, WorldState};

fn edit(sim: &Simulation, change: impl FnOnce(&mut Vec<RawSection>)) -> Vec<u8> {
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    change(&mut sections);
    write_save(&header, &sections)
}
fn section(v: &mut [RawSection]) -> &mut RawSection {
    v.iter_mut().find(|s| s.key == KEY).unwrap()
}

fn buy() -> (Simulation, Order) {
    let (mut sim, o) = fixture();
    sim.confirm_quote(key(&o), 10).unwrap();
    o.clone().submit(&mut sim, 1, 1).unwrap();
    sim.step().unwrap();
    (sim, o)
}
#[test]
fn pending_preview_and_settled_references() {
    let (mut sim, o) = fixture();
    let legacy = sim.save();
    o.preview(&mut sim, 1, 1).unwrap();
    o.clone().submit(&mut sim, 1, 1).unwrap();
    assert!(sim.save() == legacy);
    let loaded = load(&sim, &sim.save()).unwrap();
    assert!(loaded.context().commands.is_empty());
    assert!(loaded.context().commands.outcomes().is_empty());
    sim.step().unwrap();
    let mut restored = load(&sim, &sim.save()).unwrap();
    let mut again = o;
    again.turn = restored.turn();
    assert_eq!(
        again.submit(&mut restored, 1, 1).unwrap_err().reason,
        "REF_CONFLICT"
    );
}

#[test]
fn unchanged_running_session_on_invalid_load() {
    let (sim, _) = buy();
    let saved = sim.save();
    let reject = |bytes: Vec<u8>| {
        assert!(load(&sim, &bytes).is_err());
        assert!(saved == sim.save());
    };
    let (mut h, s) = read_save(&saved).unwrap();
    load(&sim, &saved).unwrap();
    h.turn += 1;
    assert!(
        matches!(load(&sim, &write_save(&h, &s)), Err(fes_sim::SimError::Invalid(reason)) if reason == "History clock mismatch")
    );
    assert!(saved == sim.save());
    h.turn -= 1;
    h.data_hash ^= 1;
    reject(write_save(&h, &s));
    reject(edit(&sim, |s| s.retain(|a| a.key != STATS)));
    reject(edit(&sim, |s| {
        s.iter_mut().find(|a| a.key == STATS).unwrap().version += 1
    }));
    reject(edit(&sim, |s| {
        let copy = section(s).clone();
        s.push(copy)
    }));
    reject(edit(&sim, |s| section(s).version = 2));
    reject(edit(&sim, |s| section(s).key = "ui.unrecognized".into()));
    reject(edit(&sim, |s| section(s).bytes.push(0)));
    reject(edit(&sim, |s| {
        section(s).bytes.pop();
    }));
    // v1 root with a single receipt and one 21-byte quote.
    assert_eq!(sim.turn(), 26);
    reject(edit(&sim, |s| {
        let b = &mut section(s).bytes;
        b[24..28].copy_from_slice(&26i32.to_le_bytes());
        b[28..32].copy_from_slice(&27i32.to_le_bytes());
    }));
    reject(edit(&sim, |s| section(s).bytes[16..24].fill(0)));
    reject(edit(&sim, |s| section(s).bytes[48] = 255));
    // Cash currency and the sign of the purchase movement.
    reject(edit(&sim, |s| section(s).bytes[57..61].fill(255)));
    reject(edit(&sim, |s| {
        section(s).bytes[61..69].copy_from_slice(&10i64.to_le_bytes())
    }));
    for (start, end, value) in [
        (0, 4, 255),
        (4, 8, 255),
        (8, 12, 255),
        (12, 13, Direction::Consign as u8),
        (13, 17, 255),
        (17, 21, 0),
    ] {
        reject(edit(&sim, |s| {
            let b = &mut section(s).bytes;
            let quote = b.len() - 21;
            b[quote + start..quote + end].fill(value);
        }));
    }
    for offset in [0, 4, 8, 24, 28, 32, 36, 40, 44, 49] {
        reject(edit(&sim, |s| {
            section(s).bytes[offset..offset + 4].fill(255)
        }));
    }
    reject(edit(&sim, |s| {
        let b = &mut section(s).bytes;
        let end = b.len() - 25;
        b[4] = 2;
        b.extend_from_within(8..end);
        b[end..].rotate_right(end - 8);
    }));
    reject(edit(&sim, |s| {
        let b = &mut section(s).bytes;
        let n = b.len();
        b[n - 25] = 2;
        b.extend_from_within(n - 21..);
    }));
}

#[test]
fn future_price_is_scrubbed_permanently() {
    let (mut sim, o) = fixture();
    let key = key(&o);
    sim.confirm_quote(key, 10).unwrap();
    let bytes = edit(&sim, |s| {
        let b = &mut section(s).bytes;
        let n = b.len();
        b[n - 8..n - 4].copy_from_slice(&26i32.to_le_bytes());
    });
    let loaded = load(&sim, &bytes).unwrap();
    assert!(loaded.history().anomalous(key));
    assert_eq!(loaded.history().quote(key), None);
    let mut restored = load(&sim, &loaded.save()).unwrap();
    restored.step().unwrap();
    assert_eq!(restored.turn(), 26);
    assert!(restored.history().anomalous(key));
    assert_eq!(
        load(&restored, &restored.save())
            .unwrap()
            .history()
            .quote(key),
        None
    );
}

#[test]
fn siblings_share_references_but_children_reject_inherited_references() {
    let (sim, o) = fixture();
    let root = sim.save();
    let mut a = load(&sim, &root).unwrap();
    let mut b = load(&sim, &root).unwrap();
    for (branch, s) in [(11, &mut a), (12, &mut b)] {
        s.fork(branch).unwrap();
        assert!(s.fork(branch).is_err());
        o.clone().submit(s, 1, 1).unwrap();
        s.step().unwrap();
    }
    let original = a.save();
    let mut fork = load(&b, &b.save()).unwrap();
    fork.fork(13).unwrap();
    let mut later = o.clone();
    later.turn = fork.turn();
    later.funding.as_mut().unwrap().max_debit = 100;
    assert_eq!(
        later.clone().submit(&mut fork, 1, 1).unwrap_err().reason,
        "REF_CONFLICT"
    );
    assert_eq!(fork.history().page(0, 2), b.history().page(0, 2));
    later.reference = 43;
    later.submit(&mut fork, 1, 1).unwrap();
    fork.step().unwrap();
    let loaded = load(&fork, &fork.save()).unwrap();
    assert_eq!(loaded.history().lineage(), [12, 13]);
    assert_eq!(loaded.history().page(0, 1)[0].branch, 12);
    assert_eq!(loaded.history().page(1, 1)[0].branch, 13);
    assert!(loaded.history().page(2, 1).is_empty());
    assert_eq!(loaded.history().page(1, 1)[0].reference, 43);
    let duplicate = edit(&fork, |s| {
        // Two lineage IDs, two counts, a cash receipt, then the child's branch ID.
        let start = 16 + 8 + 66 + 8;
        let field = &mut section(s).bytes[start..start + 8];
        assert_eq!(field, &43u64.to_le_bytes());
        field.copy_from_slice(&42u64.to_le_bytes());
    });
    assert!(load(&fork, &duplicate).is_err());
    assert!(load(&a, &original).unwrap().history().page(1, 1).is_empty());
    assert_eq!(a.history().page(0, 1)[0].branch, 11);
}

#[test]
fn refused_purchase_and_deposit_are_terminal() {
    for denied in [true, false] {
        let (mut sim, mut o) = fixture();
        let ctx = sim.context_mut();
        let k = key(&o);
        let bank = ctx
            .services
            .get::<NodeBanks>()
            .branch_nation(ctx.services.get::<NodeTable>(), o.site) as usize;
        let banks = ctx.world.get_mut::<BankState>();
        banks.player_deposit[bank] = 100;
        banks.reserve[bank] = 1000;
        o.command = P::BuyGoods {
            good: k.good,
            quantity: 1,
            pay_from_deposit: true,
        };
        o.funding.as_mut().unwrap().allow_deposit = !denied;
        o.submit(&mut sim, 1, 1).unwrap();
        sim.context_mut().world.get_mut::<PlayerState>().coins[k.currency as usize] = 3;
        sim.step().unwrap();
        let restored = load(&sim, &sim.save()).unwrap();
        let r = &restored.history().page(0, 1)[0];
        assert_eq!((r.execution_turn, r.close_turn), (25, 26));
        if denied {
            assert_eq!(r.rejection.as_deref(), Some("FUNDING_CHANGED"));
            assert_eq!(r.filled, 0);
        } else {
            assert_eq!(r.cash, [(k.currency, -3)]);
            assert_eq!(r.deposit, Some((bank, k.currency, -7)));
            let wrong_bank = edit(&sim, |s| {
                let field = &mut section(s).bytes[70..74];
                assert_eq!(field, &(bank as u32).to_le_bytes());
                field.copy_from_slice(&((bank as u32) ^ 1).to_le_bytes());
            });
            assert!(load(&sim, &wrong_bank).is_err());
        }
    }
}

#[test]
fn partial_withdrawal_tracks_only_local_lots_across_markets() {
    let (mut sim, mut o) = fixture();
    let QuoteKey { good, currency, .. } = key(&o);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get_mut::<MarketStore>();
    let local = markets.try_find_cell(o.site as usize, good).unwrap();
    let other = (0..nodes.count())
        .filter(|&i| i != o.site as usize && nodes.continent[i] == currency)
        .find_map(|i| markets.try_find_cell(i, good))
        .unwrap();
    let owner = Account::Player(currency);
    assert!(markets.consign_owned(local, owner, 2));
    assert!(markets.consign_owned(other, owner, 5));
    let sequence = |cell| {
        markets
            .titled_lots()
            .find(|(c, l)| *c == cell && l.owner == owner)
            .unwrap()
            .1
            .sequence
    };
    let first = sequence(local);
    let remote = sequence(other);
    // LotBook::deposit advances one next_sequence across all market cells.
    assert_eq!(remote, first + 1);
    let added = remote + 1;
    ctx.world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, 3);
    o.funding = None;
    o.command = P::ConsignGoods { good, quantity: 3 };
    o.clone().submit(&mut sim, 1, 1).unwrap();
    o.revision = 1;
    o.reference += 1;
    o.command = P::WithdrawConsignment { good, quantity: 4 };
    o.submit(&mut sim, 1, 1).unwrap();
    sim.step().unwrap();
    let restored = load(&sim, &sim.save()).unwrap();
    let rows = restored.history().page(0, 2);
    assert_eq!(rows[0].lots, [(added, 3)]);
    assert_eq!(rows[1].lots, [(first, 2), (added, 2)]);
    assert_eq!(rows[1].filled, 4);
    // The final two lots precede the empty quote count.
    let wrong_total = edit(&sim, |s| {
        let b = &mut section(s).bytes;
        let end = b.len() - 4;
        b[end - 4..end].copy_from_slice(&1i32.to_le_bytes());
    });
    assert!(load(&sim, &wrong_total).is_err());
    let reversed = edit(&sim, |s| {
        let b = &mut section(s).bytes;
        let end = b.len() - 4;
        b[end - 24..end].rotate_left(12);
    });
    assert!(load(&sim, &reversed).is_err());
}

#[cfg(feature = "scenario")]
#[track_caller]
fn fund(world: &mut WorldState, payer: Account, recipient: Account, amount: i64) {
    assert_eq!(
        transfer(world, payer, recipient, amount, TransferKind::Transfer),
        amount
    );
}
#[cfg(feature = "scenario")]
#[test]
fn split_sale_preserves_both_currencies() {
    let (mut sim, market, home, foreign, good) = split_market();
    Order {
        session: 1,
        actor: 1,
        turn: sim.turn(),
        revision: 0,
        reference: 5,
        site: market,
        command: P::SellGoods { good, quantity: 6 },
        funding: None,
    }
    .submit(&mut sim, 1, 1)
    .unwrap();
    sim.step().unwrap();
    let restored = load(&sim, &sim.save()).unwrap();
    let r = &restored.history().page(0, 1)[0];
    assert_eq!((r.requested, r.filled), (6, 5));
    assert!(
        r.cash.contains(&(foreign, 42)) && r.cash.contains(&(home, 30)),
        "{:?}",
        r.cash
    );
}

#[cfg(feature = "scenario")]
fn split_market() -> (Simulation, i32, i32, i32, i32) {
    use fes_core::{Fx, WorldLevel};
    use fes_sim::agents::GroupTable;
    use fes_sim::commands::trade::BuyGoods;
    use fes_sim::economy::CurrencyState;
    use fes_sim::scenario::{Opening, ScenarioRules};

    let mut rules = ScenarioRules::scenario();
    rules.opening = Opening::Waiting;
    let mut sim = common::build_sample(&[]);
    sim.context_mut().services.add(rules).unwrap();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let origin = nodes.try_find("aur_n1_r1_c1_v1").unwrap().0;
    let home = nodes.continent[origin as usize];
    let good = ctx
        .services
        .database
        .try_get_good("produce", QualityGrade::Mid)
        .unwrap()
        .0;
    let markets = ctx.world.get::<MarketStore>();
    let origin_cell = markets.try_find_cell(origin as usize, good).unwrap();
    let (destination, cell) = (0..nodes.count())
        .find_map(|n| {
            (nodes.level_of(n as i32) == WorldLevel::City && nodes.continent[n] != home)
                .then(|| markets.try_find_cell(n, good).map(|c| (n, c)))
                .flatten()
        })
        .unwrap();
    let foreign = nodes.continent[destination];
    let ctx = sim.context_mut();
    ctx.world.get_mut::<PlayerState>().node = origin;
    let origin_house = Account::Households(Account::Households(origin).node(&ctx.world));
    for account in [Account::Noble(origin), Account::Player(home)] {
        fund(&mut ctx.world, origin_house, account, 100);
    }
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[origin_cell] = 10;
    assert!(markets.consign_owned(origin_cell, origin_house, 5));
    let buy = BuyGoods {
        good,
        quantity: 5,
        pay_from_deposit: false,
    };
    assert_eq!(buy.validate(ctx), CommandResult::Ok);
    buy.apply(ctx);
    assert_eq!(
        ctx.world.get::<CargoTable>().quantity_of(PLAYER_CART, good),
        5
    );

    let market = destination as i32;
    ctx.world.get_mut::<PlayerState>().node = market;
    let buyer = Account::Group(ctx.world.get_mut::<GroupTable>().add_wholesaler(market));
    fund(&mut ctx.world, Account::Households(market), buyer, 42);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.good_base_price[good as usize] = 15;
    markets.good_base_demand[good as usize] = 100;
    markets.price[cell] = 15; // The local bid is 14 coins, worth 15.4 in the contract currency.
    let currency = ctx.world.get_mut::<CurrencyState>();
    currency.exchange_rate[home as usize] = Fx::ONE;
    currency.exchange_rate[foreign as usize] = Fx::from_ratio(11, 10);
    (sim, market, home, foreign, good)
}

// Replicate an actual encoded cash receipt, varying only its reference.
// This measures retained bytes without running hundreds of economic turns.
#[test]
fn sizes_and_pages() {
    let (sim, _) = buy();
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let raw = section(&mut sections).bytes.clone();
    let end = raw.len() - 25;
    let row = &raw[8..end];
    for n in [0u32, 100, 1000] {
        let mut bytes = vec![0; 4];
        bytes.extend(n.to_le_bytes());
        for reference in 1..=n {
            let from = bytes.len();
            bytes.extend(row);
            bytes[from + 8..from + 16].copy_from_slice(&u64::from(reference).to_le_bytes());
        }
        bytes.extend(&raw[end..]);
        section(&mut sections).bytes = bytes;
        let loaded = load(&sim, &write_save(&header, &sections)).unwrap();
        let (_, mut out) = read_save(&loaded.save()).unwrap();
        let size = section(&mut out).bytes.len();
        assert_eq!(section(&mut out).bytes, section(&mut sections).bytes);
        let mut count = 0;
        loop {
            let page = loaded.history().page(count, 37);
            if page.is_empty() {
                break;
            }
            for r in page {
                count += 1;
                assert_eq!(r.reference, count as u64);
            }
        }
        assert_eq!(count, n as usize);
        assert_eq!(loaded.history().observation_count(), 1);
        println!("restored {count} receipts, one quote, {size} bytes");
    }
}

#[test]
fn replacing_quotes_does_not_grow_the_section() {
    let (mut sim, o) = fixture();
    let k = key(&o);
    for price in 1..=1000 {
        sim.confirm_quote(k, price).unwrap();
    }
    let loaded = load(&sim, &sim.save()).unwrap();
    assert_eq!(loaded.history().quote(k), Some((25, 1000)));
    assert_eq!(loaded.history().observation_count(), 1);
    let repeated = section(&mut read_save(&sim.save()).unwrap().1).bytes.len();
    let n = sim.context().services.database.goods.len().min(100);
    for i in 0..n {
        sim.confirm_quote(
            QuoteKey {
                good: i as i32,
                side: Direction::Sell,
                ..k
            },
            10,
        )
        .unwrap();
    }
    let distinct = section(&mut read_save(&sim.save()).unwrap().1).bytes.len();
    assert_eq!(
        load(&sim, &sim.save())
            .unwrap()
            .history()
            .observation_count(),
        n + 1
    );
    assert_eq!(distinct - repeated, n * 21);
    println!(
        "1000 confirmations {repeated} bytes, {} distinct keys {distinct} bytes",
        n + 1
    );
}

#[test]
fn failed_advance_does_not_publish_a_receipt() {
    let (mut sim, o) = fixture();
    o.submit(&mut sim, 1, 1).unwrap();
    sim.context_mut()
        .events
        .subscribe::<fes_sim::commands::CommandApplied>(|_, _| {
            Err(fes_sim::SimError::Invalid("injected failure".into()))
        });
    assert!(sim.step().is_err());
    assert!(sim.history().page(0, 1).is_empty());
}
