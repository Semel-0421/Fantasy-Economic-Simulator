//! The company book through the New Year, in the ordinary small sample world.
use crate::common::companies::{
    add_workshop, families, merchants, plant, Plant, STANDINGS, WORKSHOP,
};
use crate::common::credibility::{claim, give_claim};
use crate::common::future::same_future;
use crate::common::metals::set_turn;
use crate::common::{assert_conserved, build_sample, on_own_account, saved_and_loaded};
use crate::company_kinds::{cost, found, fund, town};
use fes_sim::agents::asset_prices::{households_holder, PLAYER_HOLDER};
use fes_sim::agents::bank_system::BankSystem;
use fes_sim::agents::bond_desk::group_holder;
use fes_sim::agents::companies::shares::CompanyShareTable;
use fes_sim::agents::companies::{
    Companies,
    CompanyKind::{General, JointStock, LimitedCompany, LimitedPartnership},
    CompanyState::{Bankrupt, WindingUp},
};
use fes_sim::agents::groups::{KIND_CLOSED_COMPANY, KIND_PRIVATE_ENTERPRISE};
use fes_sim::agents::intermediation::partnership::StakeForm;
use fes_sim::agents::intermediation::{
    partnership::Liability::{Limited, Unlimited},
    Debt, DebtKind,
};
use fes_sim::agents::merchants::traits::{trait_of, CAUTIOUS, LOCAL, NORMAL};
use fes_sim::agents::private_banks::fund::fund_holder;
use fes_sim::agents::private_banks::term::{mature, open_deposit, TermDeposits};
use fes_sim::agents::production::upkeep::pass_on_dividends;
use fes_sim::agents::{
    AgentTable, BondTable, CargoTable, ContractTable, FacilityTable, GroupTable, NobleState,
    NpcLoanTable, PrivateBanks,
};
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::{
    companies::{entry_mut, stand, stop},
    merchant_exits::settle_bankruptcy,
    run_alone,
};
use fes_sim::world::{node_currency, NodeBanks};
use fes_sim::{Simulation, TurnPipeline};
use std::sync::Arc;
use Account::{Group, Households, Merchant, Noble};

fn share_companies(sim: &mut Simulation, place: i32) -> [i32; 4] {
    let services = &sim.context().services;
    let nation = services.get::<NodeBanks>().nation_of(services.get(), place);
    let bank = sim.world().get::<PrivateBanks>().of_nation(nation)[0];
    STANDINGS.map(|standing| {
        let open = standing.0 == fes_sim::agents::companies::CompanyState::Open;
        let group = plant(
            sim,
            place,
            Plant {
                kind: JointStock,
                cash: 500,
                facilities: usize::from(open),
                members: vec![],
            },
        );
        let ctx = sim.context_mut();
        let firm = entry_mut(&mut ctx.world, group);
        firm.form = StakeForm::Traded;
        firm.shares = 1000;
        let holdings = ctx.world.get_mut::<CompanyShareTable>();
        holdings.add(group, households_holder(nation), 500);
        holdings.add(group, fund_holder(bank), 400);
        holdings.add(group, PLAYER_HOLDER, 100);
        if open {
            stand(&mut ctx.world, group, standing);
        } else {
            stop(ctx, group, standing.0);
        }
        group
    })
}

fn year_end() -> Simulation {
    let mut sim = build_sample(&[]);
    set_turn(&mut sim, 51);
    let family = families(&sim).next().unwrap();
    let place = sim.world().get::<GroupTable>().node[family as usize];
    for (i, standing) in STANDINGS.into_iter().enumerate() {
        let (kind, members) = match i {
            0 => (General, vec![(Group(family), 100, Unlimited)]),
            1 => (LimitedCompany, vec![(Noble(place), 100, Limited)]),
            _ => (General, vec![]),
        };
        let group = plant(
            &mut sim,
            place,
            Plant {
                kind,
                members,
                cash: 500,
                facilities: usize::from(i < 2),
            },
        );
        stand(&mut sim.context_mut().world, group, standing);
    }
    share_companies(&mut sim, place);
    assert_conserved(&sim, "each state planted");
    sim
}

#[test]
fn one_worker_and_eight_give_the_same_week() {
    let mut one = year_end();
    let mut eight = year_end();
    one.set_workers(1);
    eight.set_workers(8);
    for _ in 0..3 {
        assert_eq!(one.step().unwrap(), eight.step().unwrap());
        assert_conserved(&one, "over the new year");
        assert!(one.save() == eight.save(), "week {}", one.turn());
    }
}

#[test]
fn a_save_in_each_state_continues_the_same() {
    let mut sim = year_end();
    let states = sim
        .world()
        .get::<Companies>()
        .iter()
        .map(|(_, c)| (c.state, c.behind))
        .collect::<Vec<_>>();
    assert_eq!(states, STANDINGS.repeat(2));
    let shares = sim.world().get::<CompanyShareTable>();
    for (g, firm) in sim
        .world()
        .get::<Companies>()
        .iter()
        .filter(|(_, c)| c.kind == JointStock)
    {
        assert_eq!(shares.holders(g).map(|(_, n)| n).sum::<i64>(), firm.shares);
    }
    let mut copy = saved_and_loaded(&sim);
    same_future(&mut sim, &mut copy, 3).unwrap();
    let mut copy = saved_and_loaded(&sim);
    same_future(&mut sim, &mut copy, 1).unwrap();
}

fn found_each_kind() {
    let price = cost();
    for (kind, trait_id) in [
        (General, NORMAL),
        (LimitedCompany, CAUTIOUS),
        (LimitedPartnership, NORMAL),
    ] {
        let mut t = town();
        let noble = if kind == LimitedPartnership {
            price / 2
        } else {
            0
        };
        let [Merchant(row)] = fund(&mut t, [price - noble]) else {
            unreachable!()
        };
        let ctx = t.sim.context_mut();
        ctx.world.get_mut::<AgentTable>().trait_id[row as usize] = trait_of(trait_id, LOCAL);
        if noble > 0 {
            let rules = &mut Arc::make_mut(&mut ctx.services.database)
                .config
                .dispositions;
            rules.work_permille.fill(0);
            rules.house_keep_weeks = 0;
            let houses = ctx.world.get_mut::<NobleState>();
            houses.city_holder[t.node as usize] = t.node;
            houses.cash[t.node as usize] = noble;
        }
        let (_, _, company) = found(&mut t);
        assert_eq!(company.kind, kind);
        assert_conserved(&t.sim, "founding");
    }
}

fn payout_with_and_without_arrears(sim: &mut Simulation, group: i32, place: i32, owner: Account) {
    let ctx = sim.context_mut();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get(), place);
    let currency = node_currency(ctx.services.get(), place);
    let mut earnings = vec![0; ctx.world.get::<GroupTable>().count()];
    earnings[group as usize] = 2_000;
    let pay = |sim: &mut Simulation| {
        let ctx = sim.context_mut();
        pass_on_dividends(
            &mut ctx.world,
            ctx.services.get(),
            ctx.services.get(),
            &ctx.services.database,
            &earnings,
        );
        assert_conserved(sim, "payout");
        owner.spendable(sim.world()).unwrap()
    };
    let before = owner.spendable(sim.world()).unwrap();
    let paid = pay(sim);
    assert!(paid > before);
    let tax = Debt {
        debtor: Group(group),
        creditor: Account::BankReserve(nation),
        currency,
        kind: DebtKind::AnnualTax,
        accrual_turn: 7,
        row: None,
        outstanding: 37,
    };
    sim.context_mut()
        .world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(tax);
    assert_eq!(pay(sim), paid, "no payout in tax arrears");
}

fn rescue_workshop(sim: &mut Simulation, place: i32, group: i32, shop: usize) {
    let ctx = sim.context();
    let nation = ctx
        .services
        .get::<NodeBanks>()
        .nation_of(ctx.services.get(), place);
    let ctx = sim.context_mut();
    let loans = ctx.world.get_mut::<NpcLoanTable>();
    let loan = loans.count();
    loans.add(shop as i32, nation, 3_000, 3_000);
    loans.overdue_weeks[loan] = ctx.services.database.config.loan_grace_weeks;
    run_alone(&mut BankSystem, ctx).unwrap();
    assert!(sim
        .world()
        .get::<NpcLoanTable>()
        .find(shop as i32)
        .is_none());
    assert_eq!(sim.world().get::<FacilityTable>().group[shop], group);
    assert_conserved(sim, "rescue");
}

#[test]
fn coins_are_the_same_through_every_step_of_a_company() {
    found_each_kind();
    let mut sim = build_sample(&[]);
    set_turn(&mut sim, 8);
    let agents = sim.world().get::<AgentTable>();
    let groups = sim.world().get::<GroupTable>();
    let row = merchants(&sim)
        .find(|&m| {
            let owner = agents.group[m as usize] as usize;
            groups.kind.get(owner) == Some(&KIND_PRIVATE_ENTERPRISE)
                && groups.is_player[owner] == 0
                && on_own_account(sim.world(), m as usize)
        })
        .unwrap();
    let place = agents.home[row as usize];
    let family = agents.group[row as usize];
    let owner = Merchant(row);
    let [_, _, winding, failed] = share_companies(&mut sim, place);
    let group = plant(
        &mut sim,
        place,
        Plant {
            cash: 100_000,
            members: vec![(owner, 100, Unlimited)],
            ..Plant::default()
        },
    );
    let shop = add_workshop(&mut sim, place, group, WORKSHOP);
    payout_with_and_without_arrears(&mut sim, group, place, owner);
    rescue_workshop(&mut sim, place, group, shop);
    let currency = node_currency(sim.context().services.get(), place);
    let ctx = sim.context_mut();
    let cash = owner.spendable(&ctx.world).unwrap();
    transfer(
        &mut ctx.world,
        owner,
        Households(place),
        cash,
        TransferKind::Transfer,
    );
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .debts
        .push(Debt {
            debtor: owner,
            creditor: Group(family),
            currency,
            kind: DebtKind::OwnUpkeep,
            accrual_turn: 7,
            row: Some(row),
            outstanding: 100,
        });
    settle_bankruptcy(ctx, row);
    assert!(sim.world().get::<Companies>().stake_of(owner).is_none());
    assert_conserved(&sim, "bankrupt member");
    TurnPipeline::new(Vec::new())
        .advance(sim.context_mut())
        .unwrap();
    assert_conserved(&sim, "the week before bankruptcy");
    stop(sim.context_mut(), group, Bankrupt);
    sim.step().unwrap();
    assert_ne!(
        sim.world().get::<FacilityTable>().owner[shop],
        fes_sim::agents::facilities::OWNER_NPC
    );
    assert_conserved(&sim, "bankrupt company");
    assert_closed(&sim, winding);
    assert_closed(&sim, failed);
}

#[test]
fn no_closed_row_has_coins_custody_deposits_goods_or_bonds() {
    for state in [WindingUp, Bankrupt] {
        let mut sim = build_sample(&["company.sale_years,1"]);
        set_turn(&mut sim, 8);
        let family = families(&sim).next().unwrap();
        let seat = sim.world().get::<GroupTable>().node[family as usize];
        let [_, _, winding, failed] = share_companies(&mut sim, seat);
        let group = plant(
            &mut sim,
            seat,
            Plant {
                cash: 50_000,
                members: vec![(Group(family), 100, Limited)],
                ..Plant::default()
            },
        );
        let row = Group(group);
        let services = &sim.context().services;
        let nation = services.get::<NodeBanks>().nation_of(services.get(), seat);
        give_claim(&mut sim, group as usize, nation as usize, 1000);
        assert_eq!(claim(&sim, group as usize).0, 1000);
        let ctx = sim.context_mut();
        let bank = ctx.world.get::<PrivateBanks>().of_nation(nation)[0];
        assert_eq!(
            open_deposit(
                &mut ctx.world,
                &ctx.services.database.config,
                row,
                bank,
                26,
                2000
            ),
            2000
        );
        let bonds = ctx.world.get_mut::<BondTable>();
        bonds.push_holding(!nation, group_holder(group), 50);
        bonds.add(group, seat, 70);
        let markets = ctx.world.get_mut::<MarketStore>();
        let cell = markets.market_cell_start[seat as usize] as usize;
        assert!(markets.consign_owned(cell, row, 1));
        stop(ctx, group, state);
        assert_eq!(claim(&sim, group as usize).0, 0);
        assert!(sim.world().get::<TermDeposits>().holder.contains(&row));
        assert_conserved(&sim, "stop");
        set_turn(&mut sim, 60);
        mature(&mut sim.context_mut().world, 60);
        TurnPipeline::new(Vec::new())
            .advance(sim.context_mut())
            .unwrap();
        assert_closed(&sim, group);
        assert_closed(&sim, winding);
        assert_closed(&sim, failed);
    }
}

fn assert_closed(sim: &Simulation, group: i32) {
    let row = Group(group);
    let world = sim.world();
    assert_eq!(
        world.get::<GroupTable>().kind[group as usize],
        KIND_CLOSED_COMPANY
    );
    assert!(world.get::<Companies>().get(group).is_none());
    assert_eq!(world.get::<CompanyShareTable>().holders(group).count(), 0);
    assert_eq!(row.spendable(world), Some(0));
    assert_eq!(claim(sim, group as usize).0, 0);
    assert!(!world.get::<TermDeposits>().holder.contains(&row));
    assert!(!world
        .get::<MarketStore>()
        .titled_lots()
        .any(|(_, lot)| lot.owner == row));
    assert!(!world
        .get::<CargoTable>()
        .basis_lots()
        .any(|(_, _, lot)| lot.title() == Some(row)));
    let bonds = world.get::<BondTable>();
    assert!(!bonds.issuer.contains(&group));
    assert!(!bonds.holder.contains(&group_holder(group)));
    assert_conserved(sim, "closing");
}
