mod common;
use fes_core::QualityGrade;
use fes_sim::agents::{cargo::PLAYER_CART, CargoTable, PlayerState};
use fes_sim::client::{
    journal::{Direction, QuoteKey},
    orders::{Funding, Order},
    session::*,
};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::NodeTable;
use fes_sim::{PlayerCommand as P, Simulation};
use Fault::*;

fn next(turn: i32, revision: usize, reference: u64) -> Advance {
    Advance {
        turn,
        revision,
        reference,
    }
}
fn write(s: &Session, slot: Slot, expected: u64, reference: u64) -> Write {
    Write {
        slot,
        expected,
        reference,
        turn: s.sim().turn(),
        revision: s.revision(),
    }
}
fn save(s: &mut Session, db: &mut Slots, w: Write) {
    let id = s.id();
    assert_eq!(s.begin_save(id, w), Ok(SaveState::Pending));
    assert_eq!(
        s.publish(id, w.reference, db),
        Ok(SaveState::Saved {
            generation: w.expected + 1,
            turn: w.turn
        })
    );
}
#[test]
fn dropped_order_and_advance_acknowledgments_do_not_repeat_either_mutation() {
    let (mut s, o) = fixture();
    let key = key(&o);
    check_retried_submit(&mut s, &o);
    check_lost_advance(&mut s);
    let r = s.receipt(1, 42).unwrap().clone();
    let before = s.sim().save();
    assert_eq!(s.submit(1, o.clone()), Ok(Submission::Trade(r.clone())));
    let mut conflict = o.clone();
    conflict.funding.as_mut().unwrap().max_debit = 11;
    assert_eq!(s.submit(1, conflict), Err(RefConflict));
    assert_eq!(s.submit(2, o.clone()), Err(SessionChanged));
    assert_eq!(s.sim().turn(), 26);
    assert_eq!(s.sim().history().page(0, 2).len(), 1);
    assert_eq!(r.cash, [(key.currency, -10)]);
    assert!(before == s.sim().save());
    let revision = s.revision();
    assert_eq!(s.batch(1, 25).unwrap_err(), StaleWeek);
    assert_eq!(s.batch(1, 26).unwrap().turn, 26);
    assert_eq!(s.ack_batch(1, revision - 1), Err(StaleRevision));
    s.ack_batch(1, revision).unwrap();
    assert_eq!(s.next(1, next(25, 1, 8)), Err(StaleWeek));
    check_loaded_receipt(s, o, r);
}

#[test]
fn deliberate_second_intent_and_fenced_failure() {
    let (mut s, o) = fixture();
    let mut second = o.clone();
    second.reference = 43;
    second.revision = 1;
    s.submit(1, o).unwrap();
    assert_eq!(s.submit(1, second), Ok(Submission::Queued(2)));
    let state = s.sim().save();
    let n = next(25, 2, 1);
    s.begin_next(1, n).unwrap();
    assert_eq!(s.abort_before_step(1, 1), Ok(Progress::FailedNoCommit));
    assert_eq!(s.next(1, n), Ok(Progress::FailedNoCommit));
    assert!(state == s.sim().save());
    assert!(s.sim().history().page(0, 2).is_empty());
    assert_eq!(s.next(1, next(25, 2, 2)), Ok(Progress::Committed(26)));
    assert_eq!(s.sim().history().page(0, 3).len(), 2);
}
fn fixture() -> (Session, Order) {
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
    (Session::new(1, sim), order)
}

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

#[cfg(feature = "scenario")]
mod scenario_control {
    use fes_core::testing::flat_free_data_dir;
    use fes_data::FileDataSource;
    use fes_sim::agents::player::PlayerState;
    use fes_sim::client::session::*;
    use fes_sim::scenario::ScenarioDef;
    use fes_sim::SimulationBuilder;

    fn offered_contract() -> Session {
        let def = ScenarioDef::parse(
            r#"(id: "t", title: "Test", seed: 3, start_node: "aur_n1_r1_c1_v1",
                start_coins: 5000, weeks: 8, objectives: [],
                events: [(id: "offer", trigger: Week(1), effects: [
                    OfferContract(id: "c1", good: "grain", quantity: 2,
                        node: "aur_n1_r1_c2", reward: 900, deadline_week: 5, text: "")
                ])])"#,
        )
        .expect("parse scenario");
        let source = FileDataSource::new(flat_free_data_dir());
        let mut sim = SimulationBuilder::from_data(&source, 99)
            .expect("builder")
            .scenario(def)
            .build()
            .expect("build scenario");
        sim.step().expect("offer contract");
        Session::new(1, sim)
    }

    fn check_reservation(mut healthy: Session, reward: i64) {
        assert_eq!(healthy.reserved_rewards(), 0);
        healthy.accept_contract(1, "c1").expect("accept");
        let accepted = healthy.sim().scenario_contracts();
        assert!(accepted[0].accepted);
        assert_eq!(healthy.reserved_rewards(), reward);
        healthy.accept_contract(1, "c1").expect("repeat acceptance");
        assert_eq!(healthy.sim().scenario_contracts(), accepted);
        assert_eq!(healthy.reserved_rewards(), reward);
    }
    fn coins(session: &Session) -> i64 {
        session
            .sim()
            .world()
            .get::<PlayerState>()
            .coins
            .iter()
            .sum()
    }

    #[test]
    fn direct_acceptance_reserves_once_and_cannot_bypass_quarantine() {
        let healthy = offered_contract();
        let mut damaged = offered_contract();
        let initial = healthy.sim().scenario_contracts();
        assert_eq!(initial.len(), 1);
        assert!(!initial[0].accepted);
        assert_eq!(damaged.sim().scenario_contracts(), initial);

        assert_eq!(healthy.snapshot(1), Err(Fault::ModeForbidden));

        let balance = coins(&damaged);
        assert_eq!(damaged.inject_partial(1, 99), Err(Fault::Quarantined));
        assert_eq!(coins(&damaged), balance - 1);
        let offer = damaged.sim().scenario_contracts();
        let reserved = damaged.reserved_rewards();
        assert_eq!(offer, initial);
        assert_eq!(reserved, 0);
        assert_eq!(damaged.accept_contract(1, "c1"), Err(Fault::Quarantined));
        assert_eq!(damaged.sim().scenario_contracts(), offer);
        assert_eq!(damaged.reserved_rewards(), reserved);

        check_reservation(healthy, initial[0].reward);
        damaged.exit(1).expect("exit without recovery");
        assert_eq!(damaged.accept_contract(1, "c1"), Err(Fault::SessionChanged));
        assert_eq!(damaged.sim().scenario_contracts(), offer);
        assert_eq!(damaged.reserved_rewards(), reserved);
    }
}

#[test]
fn atomic_slot_retry_and_late_snapshot() {
    let (mut s, o) = fixture();
    let mut db = Slots::default();
    let slot = Slot::Manual1;
    for i in 0..8 {
        let w = write(&s, slot, i, i + 1);
        save(&mut s, &mut db, w);
    }
    let w = check_paused_write(&mut s, &mut db, &o, slot);
    let saved = SaveState::Saved {
        generation: 9,
        turn: 25,
    };
    assert_eq!(s.save_status(1, 9), Ok(saved));
    assert_eq!(s.begin_save(1, w), Ok(saved));
    for changed in [
        Write { turn: 24, ..w },
        Write { expected: 9, ..w },
        Write {
            slot: Slot::Auto,
            ..w
        },
    ] {
        assert_eq!(s.begin_save(1, changed), Err(RefConflict));
    }
    s.begin_save(1, Write { reference: 10, ..w }).unwrap();
    assert_eq!(s.publish(1, 10, &mut db), Err(StaleSlot));
    assert_eq!(s.save_status(1, 10), Ok(SaveState::FailedNoWrite));
    check_late_snapshot(s, o, db, w);
}

fn position(sim: &Simulation, good: i32) -> (i32, Vec<i64>, i32) {
    (
        sim.turn(),
        sim.world().get::<PlayerState>().coins.clone(),
        sim.world()
            .get::<CargoTable>()
            .quantity_of(PLAYER_CART, good),
    )
}
#[test]
fn quarantine_blocks_writes_and_preserves_status_until_verified_recovery() {
    let (mut s, o) = fixture();
    let k = key(&o);
    let mut db = Slots::default();
    s.submit(1, o.clone()).unwrap();
    let old = next(25, 1, 1);
    s.next(1, old).unwrap();
    s.ack_batch(1, s.revision()).unwrap();
    let expected = position(s.sim(), k.good);
    let receipt = s.receipt(1, 42).unwrap().clone();
    let w = write(&s, Slot::Auto, 0, 1);
    save(&mut s, &mut db, w);
    let durable = db.get(w.slot).unwrap().clone();
    let token = s.local_quote(1, k).unwrap();
    let late = write(&s, w.slot, 1, 2);
    s.begin_save(1, late).unwrap();
    assert_eq!(s.inject_partial(1, 9), Err(Quarantined));
    assert_ne!(position(s.sim(), k.good), expected);
    check_quarantine(&mut s, &mut db, w, o, token);
    assert!(db.get(w.slot) == Some(&durable));
    db.fail_fence = true;
    assert_eq!(s.recover(1, &mut db, w.slot, 2, 70), Err(Busy));
    assert_eq!(s.snapshot(1), Err(Quarantined));
    db.fail_fence = false;
    s.recover(1, &mut db, w.slot, 2, 70).unwrap();
    assert_eq!(position(s.sim(), k.good), expected);
    assert_eq!(s.receipt(2, 42), Ok(&receipt));
    assert_eq!(s.publish(1, 2, &mut db), Err(SessionChanged));
    assert_eq!(s.advance_status(1, 9), Err(SessionChanged));
    assert!(db.get(w.slot) == Some(&durable));
}

#[test]
fn damaged_slot_cannot_replace_the_active_session() {
    let (mut s, _) = fixture();
    let mut db = Slots::default();
    let w = write(&s, Slot::Manual1, 0, 1);
    save(&mut s, &mut db, w);
    db.corrupt(w.slot);
    let state = s.sim().save();
    assert_eq!(s.load(1, &db, w.slot, 2, 1), Err(InvalidSlot));
    assert!(state == s.sim().save());
    let corrupt = db.get(w.slot).unwrap().clone();
    s.inject_partial(1, 99).unwrap_err();
    assert_eq!(s.recover(1, &mut db, w.slot, 2, 1), Err(InvalidSlot));
    assert_eq!(s.snapshot(1), Err(Quarantined));
    assert!(db.get(w.slot) == Some(&corrupt));
}

#[test]
fn confirmations_are_local_bound_and_serialized() {
    let (mut s, o) = fixture();
    let k = key(&o);
    let issued = s.local_quote(1, k).unwrap();
    assert_eq!(
        s.local_quote(
            1,
            QuoteKey {
                site: k.site + 1,
                ..k
            }
        ),
        Err(StaleQuote)
    );
    assert_eq!(
        s.confirm(
            1,
            Token {
                price: 100,
                ..issued
            }
        ),
        Err(StaleQuote)
    );
    s.begin_confirmation(1, issued).unwrap();
    assert_eq!(s.snapshot(1), Err(Busy));
    assert_eq!(s.next(1, next(25, 0, 1)), Err(Busy));
    s.confirm(1, issued).unwrap();
    let revision = s.revision();
    assert_eq!(s.confirm(1, issued), Ok(25));
    assert_eq!(s.revision(), revision);
    assert_eq!(
        s.confirm(
            1,
            Token {
                price: 100,
                ..issued
            }
        ),
        Err(StaleQuote)
    );
    assert_eq!(s.sim().history().quote(k), Some((25, 10)));
    let delayed = s.local_quote(1, k).unwrap();
    s.next(1, next(25, 0, 1)).unwrap();
    s.ack_batch(1, s.revision()).unwrap();
    assert_eq!(s.confirm(1, delayed), Err(StaleQuote));
    assert_eq!(s.sim().history().quote(k), Some((25, 10)));
    assert_eq!(s.confirm(1, issued), Ok(25));
    s.claim_call(1, 3).unwrap();
    assert_eq!(s.claim_call(1, 3), Err(RefConflict));
    assert_eq!(s.revision(), 2);
}

fn observe(s: &mut Session, key: QuoteKey, price: i32) {
    let id = s.id();
    s.stage_visit(key, price);
    let t = s.local_quote(id, key).unwrap();
    assert_eq!(t.price, price);
    s.confirm(id, t).unwrap();
}
fn reopen(db: &Slots, slot: Slot, id: u32) -> Session {
    let (mut s, _) = fixture();
    s.load(1, db, slot, id, u64::from(id) * 100).unwrap();
    s
}
#[test]
fn snapshots_preserve_observation_dates_and_branch_isolation() {
    let (mut s, o) = fixture();
    let k = key(&o);
    let ctx = s.sim().context();
    let nodes = ctx.services.get::<NodeTable>();
    let other = (0..nodes.count())
        .find(|&n| {
            n != k.site as usize
                && nodes.continent[n] == k.currency
                && ctx
                    .world
                    .get::<MarketStore>()
                    .try_find_cell(n, k.good)
                    .is_some()
        })
        .unwrap();
    let b_only = QuoteKey {
        site: other as i32,
        ..k
    };
    let mut db = Slots::default();
    s.stage_turn(22);
    observe(&mut s, k, 10);
    let a = write(&s, Slot::Manual1, 0, 100);
    save(&mut s, &mut db, a);
    for turn in 22..25 {
        s.next(1, next(turn, 0, turn as u64)).unwrap();
        s.ack_batch(1, s.revision()).unwrap();
    }
    observe(&mut s, b_only, 13);
    let b = write(&s, Slot::Manual2, 0, 101);
    save(&mut s, &mut db, b);
    drop(s);
    let mut fork = reopen(&db, b.slot, 2);
    assert_eq!(fork.sim().turn(), 25);
    assert_eq!(fork.sim().history().quote(k), Some((22, 10)));
    assert_eq!(fork.sim().history().quote(b_only), Some((25, 13)));
    let revisit = fork.sim().turn();
    observe(&mut fork, k, 12);
    let c = write(&fork, Slot::Manual3, 0, 102);
    save(&mut fork, &mut db, c);
    drop(fork);
    let third = reopen(&db, c.slot, 3);
    assert_eq!(third.sim().history().quote(k), Some((revisit, 12)));
    drop(third);
    let original = reopen(&db, a.slot, 4);
    assert_eq!(original.sim().turn(), 22);
    let observed = original.sim().history().quote(k);
    assert_eq!(observed, Some((22, 10)));
    assert_ne!(observed, Some((21, 10)));
    assert_eq!(original.sim().history().quote(b_only), None);
}

fn check_retried_submit(s: &mut Session, o: &Order) {
    let a = s.submit(1, o.clone()).unwrap();
    assert_eq!(a, Submission::Queued(1));
    assert_eq!(s.submit(1, o.clone()), Ok(a));
    let mut stale = o.clone();
    stale.reference = 43;
    assert_eq!(s.submit(1, stale.clone()), Err(StaleRevision));
    assert_eq!(s.order_status(1, 43), Err(StaleRevision));
}

fn check_lost_advance(s: &mut Session) {
    let n = next(25, 1, 7);
    assert_eq!(s.begin_next(1, n), Ok(Progress::Pending));
    assert_eq!(s.advance_status(1, 7), Ok(Progress::Pending));
    assert_eq!(s.advance_status(1, 8), Err(Unknown));
    assert_eq!(s.next(1, next(25, 1, 8)), Err(Busy));
    let committed = s.finish_next(1, 7).unwrap();
    assert_eq!(committed, Progress::Committed(26));
    assert_eq!(s.advance_status(1, 7), Ok(committed));
    assert_eq!(s.next(1, n), Ok(committed));
    assert_eq!(s.next(1, next(25, 0, 7)), Err(RefConflict));
    for id in 8..10 {
        assert_eq!(s.next(1, next(26, 0, id)), Err(Busy));
    }
}

fn check_loaded_receipt(mut s: Session, o: Order, r: fes_sim::client::journal::Receipt) {
    let mut db = Slots::default();
    let w = write(&s, Slot::Auto, 0, 10);
    save(&mut s, &mut db, w);
    s.load(1, &db, Slot::Auto, 2, 901).unwrap();
    assert_eq!(s.receipt(2, 42), Ok(&r));
    assert_eq!(s.sim().history().page(0, 2).len(), 1);
    assert_eq!(s.begin_save(1, w), Err(SessionChanged));
    let mut repeat = o;
    repeat.turn = 26;
    repeat.session = 2;
    assert_eq!(s.submit(2, repeat), Err(RefConflict));
}

fn check_paused_write(s: &mut Session, db: &mut Slots, o: &Order, slot: Slot) -> Write {
    let before = db.get(slot).unwrap().clone();
    let w = write(s, slot, 8, 9);
    s.preview(1, o.clone()).unwrap();
    assert_eq!(s.begin_save(1, w), Err(Busy));
    s.cancel_draft(1).unwrap();
    s.begin_save(1, w).unwrap();
    assert_eq!(s.submit(1, o.clone()), Err(Busy));
    assert_eq!(s.next(1, next(25, 0, 1)), Err(Busy));
    assert_eq!(s.load(1, db, slot, 2, 50), Err(Busy));
    assert_eq!(s.save_status(1, 9), Ok(SaveState::Pending));
    assert_eq!(s.advance_status(1, 1), Err(Unknown));
    assert!(db.get(slot) == Some(&before));
    s.publish(1, 9, db).unwrap();
    w
}

fn check_late_snapshot(mut s: Session, o: Order, mut db: Slots, w: Write) {
    let slot = w.slot;
    s.submit(1, o).unwrap();
    assert_eq!(s.snapshot(1), Err(Busy));
    s.next(1, next(25, 1, 2)).unwrap();
    assert_eq!(s.snapshot(1), Err(Busy));
    s.ack_batch(1, s.revision()).unwrap();
    assert_eq!(
        s.begin_save(
            1,
            Write {
                expected: 9,
                reference: 11,
                ..w
            }
        ),
        Err(StaleSnapshot)
    );
    let failed = write(&s, slot, 9, 12);
    s.begin_save(1, failed).unwrap();
    assert_eq!(s.abort_write(1, 12), Ok(SaveState::FailedNoWrite));
    assert_eq!(s.publish(1, 12, &mut db), Ok(SaveState::FailedNoWrite));
    assert_eq!(s.sim().turn(), 26);
    let durable = db.get(slot).unwrap();
    assert_eq!(
        (
            durable.generation,
            durable.write.reference,
            durable.write.turn
        ),
        (9, 9, 25)
    );
}

fn check_quarantine(s: &mut Session, db: &mut Slots, w: Write, o: Order, token: Token) {
    assert_eq!(s.load(1, db, w.slot, 2, 70), Err(Busy));
    assert_eq!(s.publish(1, 2, db), Err(Quarantined));
    assert_eq!(s.save_status(1, 2), Ok(SaveState::Pending));
    s.abort_write(1, 2).unwrap();
    assert_eq!(s.load(1, db, w.slot, 2, 70), Err(Quarantined));
    assert_eq!(s.id(), 1);
    assert_eq!(s.advance_status(1, 1), Ok(Progress::Committed(26)));
    assert_eq!(s.advance_status(1, 9), Err(Quarantined));
    assert_eq!(s.next(1, next(26, 0, 9)), Err(Quarantined));
    assert_eq!(s.next(1, next(26, 0, 10)), Err(Quarantined));
    assert_eq!(s.submit(1, o), Err(Quarantined));
    assert_eq!(s.confirm(1, token), Err(Quarantined));
    for slot in [Slot::Manual1, Slot::Auto] {
        let blocked = write(s, slot, 1, 3);
        assert_eq!(s.begin_save(1, blocked), Err(Quarantined));
    }
}

#[test]
fn non_trade_retry_uses_the_session_cache() {
    let (mut s, mut o) = fixture();
    o.command = P::BankTransfer { amount: 1 };
    o.funding = None;
    s.submit(1, o.clone()).unwrap();
    s.next(1, next(25, 1, 88)).unwrap();
    let replay = s.submit(1, o.clone()).unwrap();
    assert!(matches!(replay, Submission::Other(_)));
    assert_eq!(s.order_status(1, 42), Ok(replay));
    o.revision = 1;
    assert_eq!(s.submit(1, o), Err(RefConflict));
    assert!(s.sim().history().page(0, 1).is_empty());
}

#[test]
fn real_step_error_requires_recovery_even_after_the_queue_drains() {
    let (base, o) = fixture();
    let services = &base.sim().context().services;
    let mut sim = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &base.sim().save(),
    )
    .unwrap();
    sim.context_mut()
        .events
        .subscribe::<fes_sim::commands::CommandApplied>(|_, _| {
            Err(fes_sim::SimError::Invalid("injected after debit".into()))
        });
    let mut s = Session::new(1, sim);
    let k = key(&o);
    let before = position(s.sim(), k.good);
    s.submit(1, o.clone()).unwrap();
    let n = next(25, 1, 12);
    assert_eq!(s.next(1, n), Err(Quarantined));
    assert_ne!(before, position(s.sim(), k.good));
    assert!(s.sim().context().commands.is_empty());
    assert_eq!(s.next(1, n), Err(Quarantined));
    assert_eq!(s.submit(1, o), Err(Quarantined));
    assert_eq!(s.snapshot(1), Err(Quarantined));
    assert_eq!(s.advance_status(1, 12), Err(Quarantined));
}

#[test]
fn invalidated_publication_resolves_the_write() {
    let (mut s, _) = fixture();
    let mut db = Slots::default();
    let w = write(&s, Slot::Auto, 0, 7);
    s.begin_save(1, w).unwrap();
    s.stage_turn(26);
    assert_eq!(s.publish(1, 7, &mut db), Err(StaleSnapshot));
    assert_eq!(s.save_status(1, 7), Ok(SaveState::FailedNoWrite));
    assert!(db.get(w.slot).is_none());
    assert!(s.snapshot(1).is_ok());
}
