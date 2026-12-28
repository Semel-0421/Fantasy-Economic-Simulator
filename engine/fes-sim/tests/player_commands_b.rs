//! Player commands on securities, bonds and roads (C# `ShortTests`, `ShareTests`, `VentureTests`,
//! `ClassesCoverAndBondsTests` command cases and `InfrastructureTests.Player_BuildsARoad_AndKeepsItUp`).
use crate::common;
use fes_sim::agents::share_capital::{lent_share_limit, ShareIssuer};

use common::{build, build_sample, sample_config};
use fes_sim::agents::asset_prices::{
    households_holder, share_price, venture_price, Refs, PLAYER_HOLDER,
};
use fes_sim::agents::banks::BankState;
use fes_sim::agents::bond_desk::offers_of;
use fes_sim::agents::credit::{BondOffers, BondTable};
use fes_sim::agents::facilities::{FacilityTable, OWNER_NPC};
use fes_sim::agents::groups::{GroupTable, KIND_COMPANY};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::private_banks::fund::{chosen_fund, fund_holder, subscribe, FundTable};
use fes_sim::agents::private_banks::PrivateBanks;
use fes_sim::agents::purses::PurseState;
use fes_sim::agents::receipts::{ReceiptBook, ReceiptId};
use fes_sim::agents::securities::{
    AssetMarkets, ShareTable, ShortLicences, ShortTable, VentureTable,
};
use fes_sim::agents::LoanTable;
use fes_sim::commands::bonds::{BuyBond, SellBond, BOND_PLAYER_HOLDER};
use fes_sim::commands::places::BuildRoad;
use fes_sim::commands::private_bank::PrivateBankTransfer;
use fes_sim::commands::securities::{
    BuyShare, BuyShortLicence, BuyVentureShare, CoverShort, SellShare, SellShort, SellVentureShare,
    SharesSold,
};
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::news::{Article, ArticleKind, Issue, Paper};
use fes_sim::stats::Account;
use fes_sim::world::roads::{MAX_CONDITION, PLAYER_OWNER};
use fes_sim::world::{NodeBanks, NodeTable, RoadState, RouteTable};
use fes_sim::{
    views, Command, CommandResult, PlayerCommand, RejectCode, SimEventRecord, Simulation,
};

const PLENTY: i64 = 100_000_000_000;

/// Gives the nation's towns idle money and puts part of it into a fund, through which households
/// buy bonds after Plan 4a (rule P3).
fn idle_money_in_funds(sim: &mut Simulation, nation: i32) {
    let towns = sim.world().get::<PurseState>().nation_nodes[nation as usize].clone();
    let config = sim.context().services.database.config.clone();
    let fund = chosen_fund(sim.world(), &config, nation).expect("a fund");
    for n in towns {
        let world = &mut sim.context_mut().world;
        world.get_mut::<HouseholdCash>().cash[n as usize] += 100_000_000;
        subscribe(world, fund, Account::Households(n), 10_000_000);
    }
}

fn error(cmd: &dyn Command, sim: &Simulation) -> Option<String> {
    match cmd.validate(sim.context()) {
        CommandResult::Ok => None,
        CommandResult::Error(e) => Some(e),
        CommandResult::Rejected(r) => Some(r.text),
    }
}

fn code(cmd: &dyn Command, sim: &Simulation) -> Option<fes_sim::commands::RejectCode> {
    cmd.validate(sim.context()).reject().map(|r| r.code)
}

fn run(sim: &mut Simulation, cmd: &dyn Command) {
    assert_eq!(None, error(cmd, sim));
    cmd.apply(sim.context_mut());
}

fn nodes(sim: &Simulation) -> NodeTable {
    sim.context().services.get::<NodeTable>().clone()
}

fn banks(sim: &Simulation) -> NodeBanks {
    sim.context().services.get::<NodeBanks>().clone()
}

fn coins_at(sim: &mut Simulation, node: i32) -> &mut i64 {
    let c = nodes(sim).continent[node as usize] as usize;
    &mut sim.context_mut().world.get_mut::<PlayerState>().coins[c]
}

fn share_price_of(sim: &Simulation, f: usize) -> i64 {
    let ctx = sim.context();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    share_price(&ctx.world, r, f)
}

fn nation(sim: &Simulation, f: usize) -> i32 {
    let node = sim.world().get::<FacilityTable>().node[f];
    banks(sim).nation_of(&nodes(sim), node)
}

/// C# `ShareTests.GroupFacility`.
fn group_facility(sim: &Simulation) -> usize {
    let t = sim.world().get::<FacilityTable>();
    let db = &sim.context().services.database;
    (0..t.count())
        .find(|&f| {
            t.owner[f] == OWNER_NPC
                && db.facilities[t.def_index[f] as usize].tier == fes_core::IndustryTier::Tertiary
                && t.group[f] >= 0
                && t.level[f] > 0
                && !db.facilities[t.def_index[f] as usize].state_owned
                && nation(sim, f) >= 0
        })
        .expect("a group facility")
}

/// At a branch of the facility's nation's bank, with coins; returns the branch.
fn at_the_exchange(sim: &mut Simulation, f: usize) -> i32 {
    let n = nodes(sim);
    let b = banks(sim);
    let nation = nation(sim, f);
    let branch = (0..n.count() as i32)
        .find(|&x| b.branch_nation(&n, x) == nation)
        .expect("a branch");
    sim.context_mut().world.get_mut::<PlayerState>().node = branch;
    *coins_at(sim, branch) = PLENTY;
    branch
}

#[test]
fn the_player_buys_shares_from_the_group_and_sells_them_back() {
    let mut sim = build_sample(&[]);
    let f = group_facility(&sim);
    let branch = at_the_exchange(&mut sim, f);
    let group = sim.world().get::<FacilityTable>().group[f] as usize;
    let price = share_price_of(&sim, f);
    let cash = sim.world().get::<GroupTable>().cash[group];
    run(
        &mut sim,
        &BuyShare {
            facility: f as i32,
            count: 10,
        },
    );
    assert_eq!(
        10,
        sim.world()
            .get::<ShareTable>()
            .held(f as i32, PLAYER_HOLDER)
    );
    assert_eq!(PLENTY - 10 * price, *coins_at(&mut sim, branch));
    assert_eq!(
        cash + 10 * price,
        sim.world().get::<GroupTable>().cash[group]
    );
    sim.context_mut().world.get_mut::<GroupTable>().cash[group] += PLENTY;
    run(
        &mut sim,
        &SellShare {
            facility: f as i32,
            count: 4,
        },
    );
    assert_eq!(
        6,
        sim.world()
            .get::<ShareTable>()
            .held(f as i32, PLAYER_HOLDER)
    );
    assert!(
        error(
            &SellShare {
                facility: f as i32,
                count: 7
            },
            &sim
        )
        .is_some(),
        "holds only six"
    );
    let view = views::shares(sim.context());
    assert_eq!(1, view.shares.len());
    assert_eq!(6, view.shares[0].count);
}

const NO_SHARE_BUYER: &str = "Nobody can pay for a share this week.";

/// The player holds ten shares of a facility; its group can pay for `group` of them and the
/// households of its nation offer enough for `households`, in both cases with some coins over.
struct ShareSaleRig {
    sim: Simulation,
    facility: usize,
    price: i64,
}

impl ShareSaleRig {
    fn new(group: i64, households: i64) -> Self {
        let mut sim = build_sample(&[]);
        let facility = group_facility(&sim);
        at_the_exchange(&mut sim, facility);
        let shares = sim.context_mut().world.get_mut::<ShareTable>();
        shares.add(facility as i32, PLAYER_HOLDER, 10);
        let price = share_price_of(&sim, facility);
        let mut rig = Self {
            sim,
            facility,
            price,
        };
        rig.funds(group * price + price - 1, households * price + price - 1);
        rig
    }

    fn group(&self) -> usize {
        self.sim.world().get::<FacilityTable>().group[self.facility] as usize
    }

    /// The nation's towns that hold coins of their households.
    fn towns(&self) -> Vec<i32> {
        let nation = nation(&self.sim, self.facility) as usize;
        let world = self.sim.world();
        let nodes = &world.get::<PurseState>().nation_nodes[nation];
        let cash = &world.get::<HouseholdCash>().cash;
        let pays = |node: &i32| cash[*node as usize] > 0;
        nodes.iter().copied().filter(pays).collect()
    }

    /// The group's coins, and this week's offers of the nation's households, on two towns.
    fn funds(&mut self, group: i64, households: i64) {
        let (at, towns) = (self.group(), self.towns());
        only_offers(&mut self.sim, &[]);
        let ctx = self.sim.context_mut();
        ctx.world.get_mut::<GroupTable>().cash[at] = group;
        let offers = ctx.services.get_mut::<BondOffers>();
        offers.houses.fill(0);
        for (town, coins) in towns
            .iter()
            .zip([households / 3, households - households / 3])
        {
            offers.houses[*town as usize] = coins;
            ctx.world.get_mut::<HouseholdCash>().cash[*town as usize] = coins;
        }
    }

    fn sale(&self, count: i32) -> SellShare {
        SellShare {
            facility: self.facility as i32,
            count,
        }
    }

    /// Shares of the player and of the households; coins of the player, the group and the towns;
    /// what the households still offer this week.
    fn state(&mut self) -> ([i32; 2], [i64; 3], i64) {
        let nation = nation(&self.sim, self.facility);
        let node = self.sim.world().get::<PlayerState>().node;
        let player = *coins_at(&mut self.sim, node);
        let (group, towns) = (self.group(), self.towns());
        let ctx = self.sim.context();
        let holders = [PLAYER_HOLDER, households_holder(nation)];
        let shares = ctx.world.get::<ShareTable>();
        let held = holders.map(|holder| shares.held(self.facility as i32, holder));
        let sum = |column: &[i64]| towns.iter().map(|&town| column[town as usize]).sum();
        let households = sum(&ctx.world.get::<HouseholdCash>().cash);
        let coins = [
            player,
            ctx.world.get::<GroupTable>().cash[group],
            households,
        ];
        (held, coins, sum(&ctx.services.get::<BondOffers>().houses))
    }

    /// Orders `count` shares sold: the preview names what the sale then does.
    fn sells(&mut self, count: i32, [to_group, to_households]: [i32; 2]) {
        let (sale, price) = (self.sale(count), self.price);
        let (held, coins, offered) = self.state();
        let money = total_money(&self.sim);
        let preview = self.sim.preview_queued(&sale);
        assert_eq!(preview.error, None);
        let turn = self.sim.context().turn();
        let continent = continent_of(&self.sim, nation(&self.sim, self.facility));
        let sold = SharesSold {
            facility: sale.facility,
            requested: count,
            to_group,
            to_households,
            price,
            coins: i64::from(to_group + to_households) * price,
            continent,
            turn,
        };
        assert_eq!(preview.share_sales, [sold]);
        assert_eq!(
            self.state(),
            (held, coins, offered),
            "a preview sells nothing"
        );
        run(&mut self.sim, &sale);
        let [group, households] = [to_group, to_households].map(|n| i64::from(n) * price);
        let after = (
            [held[0] - to_group - to_households, held[1] + to_households],
            [
                coins[0] + group + households,
                coins[1] - group,
                coins[2] - households,
            ],
            offered - households,
        );
        assert_eq!(self.state(), after);
        assert_eq!(total_money(&self.sim), money);
    }
}

#[test]
fn a_share_sale_goes_on_to_the_households_where_the_group_cannot_pay() {
    let mut rig = ShareSaleRig::new(3, 4);
    rig.sells(10, [3, 4]);
    let refused = rig.sim.preview_queued(&rig.sale(3)).error;
    assert_eq!(refused.map(|r| r.text).as_deref(), Some(NO_SHARE_BUYER));
}

#[test]
fn a_group_with_coins_buys_every_share_itself() {
    ShareSaleRig::new(10, 4).sells(10, [10, 0]);
}

#[test]
fn the_households_buy_the_shares_of_a_group_without_coins() {
    ShareSaleRig::new(0, 12).sells(10, [0, 10]);
}

#[test]
fn a_share_sale_nobody_can_pay_is_refused() {
    let mut rig = ShareSaleRig::new(0, 0);
    let (sale, before) = (rig.sale(10), rig.state());
    let preview = rig.sim.preview_queued(&sale);
    assert_eq!(preview.share_sales, []);
    let refused = preview.error.expect("nobody can pay");
    assert_eq!(refused.code, RejectCode::NoBidder);
    assert_eq!(refused.text, NO_SHARE_BUYER);
    assert_eq!(rig.state(), before);
}

/// The sale as ordered, through the Commands phase of the week.
#[test]
fn a_queued_share_sale_tells_who_bought() {
    let mut rig = ShareSaleRig::new(3, 4);
    let sale = rig.sale(10);
    let sold = rig.sim.preview_queued(&sale).share_sales;
    assert_eq!(sold.len(), 1);
    rig.sim.queue(Box::new(sale));
    let report = rig.sim.step().expect("step");
    let told = report.events.iter().filter_map(|event| match event {
        SimEventRecord::SharesSold(sold) => Some(*sold),
        _ => None,
    });
    assert_eq!(told.collect::<Vec<_>>(), sold);
}

#[test]
fn the_group_keeps_control() {
    let mut sim = build_sample(&[]);
    let f = group_facility(&sim);
    at_the_exchange(&mut sim, f);
    let most = sim
        .context()
        .services
        .database
        .config
        .facility_max_outside();
    assert_eq!(
        None,
        error(
            &BuyShare {
                facility: f as i32,
                count: most
            },
            &sim
        )
    );
    assert_eq!(
        Some("The group keeps control of it."),
        error(
            &BuyShare {
                facility: f as i32,
                count: most + 1
            },
            &sim
        )
        .as_deref()
    );
}

#[test]
fn shares_are_traded_only_at_a_branch_of_their_continent() {
    let mut sim = build_sample(&[]);
    let f = group_facility(&sim);
    let n = nodes(&sim);
    let b = banks(&sim);
    let continent = n.continent[sim.world().get::<FacilityTable>().node[f] as usize];
    let away = (0..n.count() as i32)
        .find(|&x| b.branch_nation(&n, x) < 0 && n.continent[x as usize] == continent)
        .expect("no branch");
    sim.context_mut().world.get_mut::<PlayerState>().node = away;
    *coins_at(&mut sim, away) = PLENTY;
    assert_eq!(
        Some(fes_sim::commands::RejectCode::TradeOnContinent),
        code(
            &BuyShare {
                facility: f as i32,
                count: 1
            },
            &sim
        )
    );
}

/// C# `ShortTests.Listed`: a world where groups have listed shares.
fn listed() -> Simulation {
    listed_with(&[])
}

/// `listed` with more config rows.
fn listed_with(rows: &[&str]) -> Simulation {
    let mut lines = vec!["credit.working_weeks,4", "credit.company_debt_permille,0"];
    lines.extend_from_slice(rows);
    let mut sim = build(&sample_config(&lines), 1);
    for _ in 0..30 {
        sim.step().expect("step");
    }
    sim
}

fn listed_facility(sim: &Simulation) -> usize {
    *listed_facilities(sim).first().expect("a listed facility")
}

/// The listed facility whose funds hold the most shares, those shares passed to the households
/// as by a sale of rule I2a (after Plan 4a only the funds take new shares): the households lend
/// them, up to the 20 the lender test sells (a thin one makes a week's fee round to 0).
fn deepest_listed_facility(sim: &mut Simulation) -> usize {
    let banks: Vec<i32> = {
        let b = sim.world().get::<PrivateBanks>();
        b.postal.iter().chain(&b.trade).copied().collect()
    };
    let in_funds = |sim: &Simulation, f: usize| -> i32 {
        let shares = sim.world().get::<ShareTable>();
        banks
            .iter()
            .map(|&b| shares.held(f as i32, fund_holder(b)))
            .sum()
    };
    let mut all = listed_facilities(sim);
    all.sort_by_key(|&f| {
        std::cmp::Reverse(i64::from(in_funds(sim, f).min(20)) * share_price_of(sim, f))
    });
    let f = all[0];
    let households = households_holder(nation(sim, f));
    let shares = sim.context_mut().world.get_mut::<ShareTable>();
    for &b in &banks {
        let held = shares.held(f as i32, fund_holder(b));
        shares.add(f as i32, fund_holder(b), -held);
        shares.add(f as i32, households, held);
    }
    f
}

fn listed_facilities(sim: &Simulation) -> Vec<usize> {
    let t = sim.world().get::<FacilityTable>();
    let shares = sim.world().get::<ShareTable>();
    let db = &sim.context().services.database;
    (0..t.count())
        .filter(|&f| {
            t.owner[f] == OWNER_NPC
                && t.group[f] >= 0
                && t.level[f] > 0
                && !db.facilities[t.def_index[f] as usize].state_owned
                && nation(sim, f) >= 0
                && shares.outside(f as i32) > 0
                && shares.outside(f as i32) < 60
        })
        .collect::<Vec<_>>()
}

/// Buys one unit of some good here from the deposit alone, in an open week.
fn open_purchase(sim: &mut Simulation, nation: i32) -> ReceiptId {
    sim.open_week().unwrap().unwrap();
    let node = sim.world().get::<PlayerState>().node;
    let coins = std::mem::take(coins_at(sim, node));
    let goods = sim.context().services.database.goods.len() as i32;
    let bought = (0..goods).find_map(|good| {
        let buy = PlayerCommand::BuyGoods {
            good,
            quantity: 1,
            pay_from_deposit: true,
        };
        sim.apply_now(buy, None).unwrap().result.ok()
    });
    *coins_at(sim, node) = coins;
    let at = Account::BankVault(margin_bank(sim, nation));
    assert!(sim.world().get::<ReceiptBook>().reserved_deposit(at) > 0);
    bought.expect("a good for sale").unwrap()
}

/// `cmd` passes, but not while an open purchase holds part of the deposit.
fn assert_needs_the_whole_deposit(
    sim: &mut Simulation,
    nation: i32,
    cmd: &dyn Command,
    refusal: &str,
) {
    assert_eq!(error(cmd, sim), None);
    let receipt = open_purchase(sim, nation);
    assert_eq!(error(cmd, sim).as_deref(), Some(refusal));
    let cancel = PlayerCommand::CancelPurchase { receipt };
    sim.apply_now(cancel, None).unwrap().result.unwrap();
}

/// The continent of `nation`, whose stock market its shares trade on.
fn continent_of(sim: &Simulation, nation: i32) -> i32 {
    sim.world().get::<AssetMarkets>().nation_continent[nation as usize]
}

fn licence(sim: &mut Simulation, nation: i32) {
    let c = continent_of(sim, nation) as usize;
    sim.context_mut().world.get_mut::<ShortLicences>().licensed[c] = 1;
}

/// The postal bank of `nation`, which holds the margin of the player's shorts in these tests.
fn margin_bank(sim: &Simulation, nation: i32) -> i32 {
    sim.world().get::<PrivateBanks>().of_nation(nation)[0]
}

/// The player's demand deposit at `nation`'s postal bank.
fn vault(sim: &Simulation, nation: i32) -> i64 {
    let bank = Account::BankVault(margin_bank(sim, nation));
    fes_sim::agents::private_banks::deposits::player_deposit_in(sim.world(), bank)
}

/// Sets the player's demand deposit at `nation`'s postal bank, through their purse there.
fn set_vault(sim: &mut Simulation, nation: i32, amount: i64) {
    use fes_sim::agents::private_banks::deposits::{deposit, withdraw};
    let bank = margin_bank(sim, nation);
    let purse = Account::Player(continent_of(sim, nation));
    let now = vault(sim, nation);
    let world = &mut sim.context_mut().world;
    if amount > now {
        deposit(world, purse, bank, amount - now);
    } else {
        withdraw(world, purse, bank, now - amount);
    }
}

#[test]
fn the_licence_needs_a_year_of_trading_and_a_deposit() {
    let mut sim = listed();
    let f = listed_facility(&sim);
    let nation = nation(&sim, f);
    let branch = at_the_exchange(&mut sim, f);
    let (continent, bank) = (continent_of(&sim, nation), margin_bank(&sim, nation));
    let buy = BuyShortLicence { continent, bank };
    assert_eq!(
        Some("The licence needs a year of trading on this exchange."),
        error(&buy, &sim).as_deref()
    );
    run(
        &mut sim,
        &BuyShare {
            facility: f as i32,
            count: 1,
        },
    );
    let config = sim.context().services.database.config.clone();
    for _ in 0..config.short_licence_weeks {
        sim.step().expect("step");
    }
    assert_eq!(
        Some("The licence needs a deposit at this bank."),
        error(&buy, &sim).as_deref()
    );
    set_vault(&mut sim, nation, config.short_licence_deposit);
    let refusal = "The licence needs a deposit at this bank.";
    assert_needs_the_whole_deposit(&mut sim, nation, &buy, refusal);
    let reserve = sim.world().get::<BankState>().reserve[nation as usize];
    let cash = sim.world().get::<GroupTable>().cash[bank as usize];
    let coins = *coins_at(&mut sim, branch);
    run(&mut sim, &buy);
    assert_eq!(
        1,
        sim.world().get::<ShortLicences>().licensed[continent as usize]
    );
    assert_eq!(
        coins - config.short_licence_fee,
        *coins_at(&mut sim, branch)
    );
    // The fee goes to the bank's own account; the state's reserve is not touched.
    assert_eq!(
        cash + config.short_licence_fee,
        sim.world().get::<GroupTable>().cash[bank as usize]
    );
    assert_eq!(
        reserve,
        sim.world().get::<BankState>().reserve[nation as usize]
    );
}

#[test]
fn selling_short_needs_the_licence_and_the_margin() {
    let mut sim = listed();
    let f = listed_facility(&sim);
    let nation = nation(&sim, f);
    at_the_exchange(&mut sim, f);
    let bank = margin_bank(&sim, nation);
    let short = |count| SellShort {
        venture: false,
        asset: f as i32,
        count,
        bank,
    };
    assert_eq!(
        Some("Short selling needs this exchange's licence."),
        error(&short(5), &sim).as_deref()
    );
    licence(&mut sim, nation);
    set_vault(&mut sim, nation, 0);
    assert_eq!(
        Some("The deposit at this bank does not cover the margin."),
        error(&short(5), &sim).as_deref()
    );
    // Spec K7: the limit is a part of the starting count, read against the shares outstanding.
    let max = lent_share_limit(
        sim.world(),
        &sim.context().services.database.config,
        ShareIssuer::Facility(f as i32),
    ) as i32;
    assert_eq!(
        Some("No one lends so many shares."),
        error(&short(max + 1), &sim).as_deref()
    );
}

#[test]
fn an_open_purchase_holds_back_its_part_of_the_margin() {
    let mut sim = listed();
    let f = listed_facility(&sim);
    let nation = nation(&sim, f);
    at_the_exchange(&mut sim, f);
    licence(&mut sim, nation);
    let set_deposit = |sim: &mut Simulation, amount| set_vault(sim, nation, amount);
    let (venture, asset) = (false, f as i32);
    let count = 5;
    let short = SellShort {
        venture,
        asset,
        count,
        bank: margin_bank(&sim, nation),
    };
    let proceeds = i64::from(count) * share_price_of(&sim, f);
    let open_share = sim.context().services.database.config.short_open_share;
    set_deposit(&mut sim, open_share.mul_int(proceeds) - proceeds);
    let refusal = "The deposit at this bank does not cover the margin.";
    assert_needs_the_whole_deposit(&mut sim, nation, &short, refusal);

    run(&mut sim, &short);
    let count = sim.world().get::<ShortTable>().total_held(venture, asset) as i32;
    let cover = CoverShort {
        venture,
        asset,
        count,
    };
    let cost = i64::from(count) * share_price_of(&sim, f);
    set_deposit(&mut sim, cost);
    // C1 (rework 1): the deposit holds the margin, so no purchase may reserve any of it; the
    // cover keeps full access.
    let at = Account::BankVault(margin_bank(&sim, nation));
    let spendable = fes_sim::agents::private_banks::deposits::spendable_in(
        sim.world(),
        common::bank_kit::refs(&sim),
        at,
    );
    assert_eq!(spendable, 0);
    assert_eq!(error(&cover, &sim), None);
}

#[test]
fn a_short_sale_sells_borrowed_shares_into_the_deposit_and_is_bought_back() {
    let mut sim = listed();
    let f = listed_facility(&sim);
    let nation = nation(&sim, f);
    at_the_exchange(&mut sim, f);
    common::banks::found_player_company(&mut sim);
    licence(&mut sim, nation);
    set_vault(&mut sim, nation, 10_000_000);
    let bank = margin_bank(&sim, nation);
    let holder = households_holder(nation);
    let households = sim.world().get::<ShareTable>().held(f as i32, holder);
    let price = share_price_of(&sim, f);
    let before = vault(&sim, nation);
    run(
        &mut sim,
        &SellShort {
            venture: false,
            asset: f as i32,
            count: 5,
            bank,
        },
    );
    let sold = sim.world().get::<ShortTable>().total_held(false, f as i32) as i32;
    assert!(sold > 0);
    assert_eq!(
        households + sold,
        sim.world().get::<ShareTable>().held(f as i32, holder)
    );
    let now = vault(&sim, nation);
    assert_eq!(before + i64::from(sold) * price, now);
    let withdraw = PrivateBankTransfer { bank, amount: -now };
    assert_eq!(
        Some("The deposit holds the margin on short sales."),
        error(&withdraw, &sim).as_deref()
    );
    run(
        &mut sim,
        &CoverShort {
            venture: false,
            asset: f as i32,
            count: sold,
        },
    );
    assert_eq!(
        0,
        sim.world().get::<ShortTable>().total_held(false, f as i32) as i32
    );
    assert_eq!(
        households,
        sim.world().get::<ShareTable>().held(f as i32, holder)
    );
    assert_eq!(before, vault(&sim, nation));
}

/// The player's one short of `f`, as the view shows it.
fn short_shown(sim: &Simulation) -> views::ShortView {
    let [short] = &views::shares(sim.context()).shorts[..] else {
        panic!("one short");
    };
    short.clone()
}

/// The player at the exchange of a listed facility, licensed, with rich households, one share
/// short and no fee on it.
fn one_short() -> (Simulation, usize, i32, SellShort) {
    let mut sim = listed_with(&["short.fee_permille,0"]);
    let f = listed_facility(&sim);
    let nation = nation(&sim, f);
    at_the_exchange(&mut sim, f);
    licence(&mut sim, nation);
    set_vault(&mut sim, nation, 10_000_000);
    for node in sim.world().get::<PurseState>().nation_nodes[nation as usize].clone() {
        let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
        cash.cash[node as usize] += 100_000_000;
    }
    *sim.context_mut().services.get_mut::<BondOffers>() = BondOffers::default();
    let short = SellShort {
        venture: false,
        asset: f as i32,
        count: 1,
        bank: margin_bank(&sim, nation),
    };
    assert!(views::shares(sim.context()).shorts.is_empty());
    run(&mut sim, &short);
    (sim, f, nation, short)
}

#[test]
fn a_short_shows_what_it_was_opened_at() {
    let (mut sim, f, nation, short) = one_short();
    let first = share_price_of(&sim, f);
    assert_eq!(short_shown(&sim).entry_price, first);
    let market = continent_of(&sim, nation) as usize;
    let markets = sim.context_mut().world.get_mut::<AssetMarkets>();
    markets.premium[market] *= 2;
    let second = share_price_of(&sim, f);
    assert!(second > first);
    run(&mut sim, &SellShort { count: 3, ..short });
    let shown = short_shown(&sim);
    assert_eq!((shown.holding.count, shown.holding.price), (4, second));
    assert_eq!(shown.proceeds, first + 3 * second);
    assert_eq!(shown.entry_price, (first + 3 * second) / 4);
    let cover = CoverShort {
        venture: false,
        asset: f as i32,
        count: 2,
    };
    run(&mut sim, &cover);
    let left = short_shown(&sim);
    assert_eq!(left.proceeds, shown.proceeds - shown.proceeds * 2 / 4);
}

/// The bank calls for margin at one coin under the line, and buys back in the turn shown.
#[test]
fn the_call_line_and_its_deadline_are_the_banks() {
    use fes_sim::agents::shorts::ShortSystem;
    let week = |sim: &mut Simulation| {
        fes_sim::testing::run_alone(&mut ShortSystem, sim.context_mut()).unwrap();
    };
    let (mut sim, _, nation, _) = one_short();
    let shown = short_shown(&sim);
    assert!(0 < shown.call_line && shown.call_line <= shown.margin_required);
    set_vault(&mut sim, nation, shown.call_line);
    week(&mut sim);
    assert_eq!(short_shown(&sim).cover_turn, None);
    set_vault(&mut sim, nation, shown.call_line - 1);
    week(&mut sim);
    let called = short_shown(&sim);
    assert_eq!(
        (called.margin, called.call_line),
        (shown.call_line - 1, shown.call_line)
    );
    let cover = called.cover_turn.unwrap();
    let weeks = sim.context().services.database.config.margin_call_weeks;
    assert_eq!(cover, sim.turn() + weeks);
    let at = |sim: &mut Simulation, turn| {
        sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn = turn;
    };
    at(&mut sim, cover - 1);
    week(&mut sim);
    assert_eq!(short_shown(&sim).cover_turn, Some(cover));
    at(&mut sim, cover);
    week(&mut sim);
    assert!(views::shares(sim.context()).shorts.is_empty());
}

/// Nothing under the margin required leaves the deposit.
#[test]
fn the_margin_required_is_what_the_bank_locks() {
    let (mut sim, _, nation, short) = one_short();
    let shown = short_shown(&sim);
    assert_eq!(shown.margin, vault(&sim, nation));
    let draw = |amount: i64| PrivateBankTransfer {
        bank: short.bank,
        amount: -amount,
    };
    let free = shown.margin - shown.margin_required;
    assert!(error(&draw(free + 1), &sim).is_some());
    run(&mut sim, &draw(free));
    assert_eq!(short_shown(&sim).margin, shown.margin_required);
}

/// The largest short that is carried out: it sells all its shares, and one more does not.
#[test]
fn the_most_that_can_be_borrowed_is_sold_in_full() {
    let sells = |sim: &mut Simulation, order: SellShort| {
        let before = short_shown(sim).holding.count;
        run(sim, &order);
        short_shown(sim).holding.count - before
    };
    let more = |short: &SellShort, count| SellShort {
        count,
        ..short.clone()
    };
    // The lenders' limit.
    let (mut sim, _, _, short) = one_short();
    let most = short_shown(&sim).can_borrow;
    assert!(most > 1);
    let refusal = error(&more(&short, most + 1), &sim);
    assert_eq!(refusal.as_deref(), Some("No one lends so many shares."));
    assert_eq!(sells(&mut sim, more(&short, most)), most);
    assert_eq!(short_shown(&sim).can_borrow, 0);
    // The margin.
    let (mut sim, f, nation, short) = one_short();
    let price = share_price_of(&sim, f);
    let deposit = short_shown(&sim).margin_required + 2 * price;
    set_vault(&mut sim, nation, deposit);
    let few = short_shown(&sim).can_borrow;
    assert!(0 < few && few < most, "{few} of {most}");
    let refusal = error(&more(&short, few + 1), &sim);
    let text = "The deposit at this bank does not cover the margin.";
    assert_eq!(refusal.as_deref(), Some(text));
    assert_eq!(sells(&mut sim, more(&short, few)), few);
    // The households' money: an order for more is taken and sells no more.
    let (mut sim, f, nation, short) = one_short();
    let money = 3 * share_price_of(&sim, f) - 1;
    let towns = sim.world().get::<PurseState>().nation_nodes[nation as usize].clone();
    let cores = nodes(&sim).core;
    let own = |&&n: &&i32| cores[n as usize] == n;
    let rich = *towns.iter().find(own).unwrap() as usize;
    let offers = sim.context_mut().services.get_mut::<BondOffers>();
    assert!(offers.houses[rich] > money);
    towns.iter().for_each(|&n| offers.houses[n as usize] = 0);
    offers.houses[rich] = money;
    assert_eq!(short_shown(&sim).can_borrow, 2);
    assert_eq!(sells(&mut sim, more(&short, 3)), 2);
    // Away from the exchange.
    let away = {
        let (n, b) = (nodes(&sim), banks(&sim));
        let far = |&x: &i32| n.continent[x as usize] != continent_of(&sim, nation);
        let bare = |&x: &i32| b.branch_nation(&n, x) < 0;
        (0..n.count() as i32).find(|x| far(x) || bare(x)).unwrap()
    };
    sim.context_mut().world.get_mut::<PlayerState>().node = away;
    assert_eq!(short_shown(&sim).can_borrow, 0);
}

#[test]
fn the_lender_is_paid_a_fee_each_week() {
    // Households offer twenty times the usual share of their spare cash, so the shorted shares are not thin.
    // No 52-week term is offered, so households keep their idle money for shares (Plan 4a T8).
    let mut sim = listed_with(&["credit.bond_buy_permille,100", "bank.term_weeks,\"26,104\""]);
    let f = deepest_listed_facility(&mut sim);
    let nation = nation(&sim, f);
    at_the_exchange(&mut sim, f);
    licence(&mut sim, nation);
    set_vault(&mut sim, nation, 10_000_000);
    // Plan 4a K6 can consolidate the shares into few dear ones: the households need the coins.
    let nodes = sim.world().get::<PurseState>().nation_nodes[nation as usize].clone();
    let world = &mut sim.context_mut().world;
    for node in nodes {
        world.get_mut::<HouseholdCash>().cash[node as usize] += 100_000_000;
    }
    let bank = margin_bank(&sim, nation);
    run(
        &mut sim,
        &SellShort {
            venture: false,
            asset: f as i32,
            count: 20,
            bank,
        },
    );
    let deposit = vault(&sim, nation);
    let config = sim.context().services.database.config.clone();
    // The lender may lend fewer than 20 shares: the fee follows the shares actually shorted.
    let shorted = sim.world().get::<ShortTable>().total_held(false, f as i32);
    let fee = config.short_fee.mul_int(shorted * share_price_of(&sim, f)) / 52;
    assert!(fee > 0, "price {} fee {fee}", share_price_of(&sim, f));
    sim.step().expect("step");
    let paid = deposit - vault(&sim, nation);
    assert!(
        paid >= fee / 2,
        "a week's fee left the deposit: paid {paid}, fee {fee}"
    );
    assert!(paid < fee * 2, "no more than about a week's fee");
}

#[test]
fn a_rising_price_calls_for_margin_then_the_bank_buys_back() {
    let mut sim = listed();
    let f = listed_facility(&sim);
    let nation = nation(&sim, f);
    at_the_exchange(&mut sim, f);
    licence(&mut sim, nation);
    let price = share_price_of(&sim, f);
    let open = sim.context().services.database.config.short_open_share;
    set_vault(&mut sim, nation, open.mul_int(10 * price) - 10 * price + 1);
    let bank = margin_bank(&sim, nation);
    run(
        &mut sim,
        &SellShort {
            venture: false,
            asset: f as i32,
            count: 10,
            bank,
        },
    );
    let market = continent_of(&sim, nation) as usize;
    sim.context_mut()
        .world
        .get_mut::<PlayerState>()
        .coins
        .fill(0);
    let weeks = sim.context().services.database.config.margin_call_weeks;
    let (mut called, mut covered) = (0, Vec::new());
    for _ in 0..=weeks + 1 {
        sim.context_mut().world.get_mut::<AssetMarkets>().premium[market] =
            fes_core::Fx::from_int(4).raw();
        let report = sim.step().expect("step");
        called += count_of(&report, "ShortCalled");
        covered.extend(report.events.iter().filter_map(|e| match e {
            fes_sim::SimEventRecord::ShortsCovered(c) => Some(*c),
            _ => None,
        }));
    }
    assert_eq!(1, called);
    assert_eq!(1, covered.len());
    let lent = covered[0].lent;
    assert!(
        lent > 0,
        "the deposit fell short, and the bank lent the rest"
    );
    assert_eq!(0, sim.world().get::<ShortTable>().count());
    assert_eq!(1, sim.world().get::<LoanTable>().count());
}

#[test]
fn shorts_keep_the_coins_and_are_saved() {
    let mut sim = listed();
    let f = listed_facility(&sim);
    let nation = nation(&sim, f);
    at_the_exchange(&mut sim, f);
    licence(&mut sim, nation);
    set_vault(&mut sim, nation, 10_000_000);
    let market = continent_of(&sim, nation) as usize;
    let counts = common::continent_count(&sim);
    let supply: Vec<i64> = (0..counts)
        .map(|c| common::continent_money(&sim, c))
        .collect();
    let bank = margin_bank(&sim, nation);
    run(
        &mut sim,
        &SellShort {
            venture: false,
            asset: f as i32,
            count: 10,
            bank,
        },
    );
    let check = |sim: &Simulation, what: &str| {
        for (c, expected) in supply.iter().enumerate() {
            assert_eq!(*expected, common::continent_money(sim, c), "{what}");
        }
    };
    check(&sim, "after the sale");
    for t in 0..10 {
        sim.context_mut().world.get_mut::<AssetMarkets>().premium[market] =
            fes_core::Fx::from_int(5).raw();
        sim.step().expect("step");
        check(&sim, &format!("turn {t}"));
    }
    common::assert_saved_and_loaded(&sim);
}

#[test]
fn the_player_trades_venture_shares_at_the_continental_exchange() {
    let mut sim = build_sample(&[]);
    let n = nodes(&sim);
    let b = banks(&sim);
    let continent = sim.world().get::<VentureTable>().continent[0];
    let exchange = (0..n.count() as i32)
        .find(|&x| b.is_branch(&n, x) && n.continent[x as usize] == continent)
        .expect("a branch on the venture's continent");
    let away = (0..n.count() as i32)
        .find(|&x| !b.is_branch(&n, x) && n.continent[x as usize] == continent)
        .expect("a node without a branch");
    sim.context_mut().world.get_mut::<PlayerState>().node = away;
    *coins_at(&mut sim, exchange) = PLENTY;
    assert_eq!(
        Some(fes_sim::commands::RejectCode::TradeOnContinent),
        code(
            &BuyVentureShare {
                venture: 0,
                count: 1
            },
            &sim
        )
    );
    sim.context_mut().world.get_mut::<PlayerState>().node = exchange;
    sim.context_mut().world.get_mut::<VentureTable>().cash[0] = 5_000_000;
    let price = venture_price(sim.world(), &sim.context().services.database.config, 0);
    run(
        &mut sim,
        &BuyVentureShare {
            venture: 0,
            count: 20,
        },
    );
    assert_eq!(20, sim.world().get::<VentureTable>().player_shares[0]);
    assert_eq!(PLENTY - 20 * price, *coins_at(&mut sim, exchange));
    let all = sim.context().services.database.config.venture_shares;
    assert!(
        error(
            &BuyVentureShare {
                venture: 0,
                count: all
            },
            &sim
        )
        .is_some(),
        "only what the households hold"
    );
    assert!(error(
        &SellVentureShare {
            venture: 0,
            count: 21
        },
        &sim
    )
    .is_some());
    assert_eq!(
        None,
        error(
            &SellVentureShare {
                venture: 0,
                count: 5
            },
            &sim
        )
    );
}

fn rejected(report: &fes_sim::TurnReport) -> usize {
    report
        .events
        .iter()
        .filter(|e| e.name() == "CommandRejected")
        .count()
}

fn count_of(report: &fes_sim::TurnReport, name: &str) -> usize {
    report.events.iter().filter(|e| e.name() == name).count()
}

#[test]
fn player_builds_a_road_and_keeps_it_up() {
    let mut sim = common::build_written_roads(&[]);
    let config = sim.context().services.database.config.clone();
    let n = nodes(&sim);
    let village = n.try_find("aur_n1_r1_c1_v1").expect("village").0;
    let city = n.try_find("aur_n1_r1_c1").expect("city").0;
    {
        let p = sim.context_mut().world.get_mut::<PlayerState>();
        p.coins.iter_mut().for_each(|c| *c = 0);
        p.node = village;
    }
    *coins_at(&mut sim, village) = 1_000_000;
    sim.queue(Box::new(BuildRoad { destination: city }));
    sim.queue(Box::new(BuildRoad { destination: city })); // already under construction
    let report = sim.step().expect("step");
    assert_eq!(1, rejected(&report));
    assert_eq!(
        1_000_000 - config.road_build_cost_per_turn,
        *coins_at(&mut sim, village)
    );
    let routes = sim.context().services.get::<RouteTable>().clone();
    let (there, back) = (
        routes.trip(village, city, None).unwrap(),
        routes.trip(city, village, None).unwrap(),
    );
    let mut built = count_of(&report, "RoadBuilt");
    for _ in 0..config.road_build_weeks {
        if built > 0 {
            break;
        }
        built = count_of(&sim.step().expect("step"), "RoadBuilt");
    }
    assert_eq!(2, built);
    let roads = sim.world().get::<RoadState>();
    assert_eq!(MAX_CONDITION, roads.condition[there]);
    assert_eq!(PLAYER_OWNER, roads.owner[back]);
    let coins = *coins_at(&mut sim, village);
    sim.step().expect("step");
    assert_eq!(coins - 2 * config.road_upkeep, *coins_at(&mut sim, village));
    sim.queue(Box::new(BuildRoad { destination: city }));
    assert_eq!(1, rejected(&sim.step().expect("step")), "already paved");
}

/// C# `ClassesCoverAndBondsTests.AtBranch`: the player at the first branch with local coins.
fn at_branch() -> (Simulation, i32) {
    let mut sim = build_sample(&[]);
    let n = nodes(&sim);
    let b = banks(&sim);
    let branch = (0..n.count() as i32)
        .find(|&x| b.branch_nation(&n, x) >= 0)
        .expect("a branch");
    sim.context_mut().world.get_mut::<PlayerState>().node = branch;
    *coins_at(&mut sim, branch) = 100_000_000;
    (sim, b.branch_nation(&n, branch))
}

fn total_money(sim: &Simulation) -> i64 {
    (0..common::continent_count(sim))
        .map(|c| common::continent_money(sim, c))
        .sum()
}

fn player_bonds(sim: &Simulation, issuer: i32) -> i64 {
    views::purse(sim.context())
        .bonds
        .iter()
        .find(|b| b.0 == issuer)
        .map_or(0, |b| b.1)
}

#[test]
fn the_player_buys_a_state_bond_and_earns_in_the_account() {
    let (mut sim, nation) = at_branch();
    let issuer = !nation;
    let node = sim.world().get::<PlayerState>().node;
    let coins = *coins_at(&mut sim, node);
    let deposit = common::banks::player_deposits(&sim, nation);
    let money = total_money(&sim);
    // Package C1b: the room follows expected tax, which is 0 before week 14.
    common::fiscal::give_expected(&mut sim, nation as usize, 100_000_000);
    assert!(common::fiscal::player_room(&sim, nation as usize) >= 100_000);
    run(
        &mut sim,
        &BuyBond {
            issuer,
            amount: 100_000,
        },
    );
    assert_eq!(coins - 100_000, *coins_at(&mut sim, node));
    assert_eq!(100_000, player_bonds(&sim, issuer));
    assert_eq!(money, total_money(&sim));
    sim.step().expect("step");
    assert!(common::banks::player_deposits(&sim, nation) > deposit);
    assert!(player_bonds(&sim, issuer) < 100_000);
}

#[test]
fn the_player_sells_a_bond_to_those_with_idle_money() {
    let (mut sim, nation) = at_branch();
    let issuer = !nation;
    sim.context_mut()
        .world
        .get_mut::<BondTable>()
        .add(issuer, BOND_PLAYER_HOLDER, 50_000);
    idle_money_in_funds(&mut sim, nation);
    let node = sim.world().get::<PlayerState>().node;
    let coins = *coins_at(&mut sim, node);
    let money = total_money(&sim);
    run(
        &mut sim,
        &SellBond {
            issuer,
            amount: 50_000,
        },
    );
    let sold = *coins_at(&mut sim, node) - coins;
    assert!(sold > 0);
    assert_eq!(50_000 - sold, player_bonds(&sim, issuer));
    assert_eq!(money, total_money(&sim));
    assert!(
        error(
            &SellBond {
                issuer,
                amount: 50_001
            },
            &sim
        )
        .is_some(),
        "more than held"
    );
}

const FROM_ONE_GOLD: &str = "Bonds trade from one gold up.";
const NO_BUYER: &str = "No one is buying this week.";

/// The order is refused with `text`; queued, it trades nothing.
fn assert_no_bond_trade(sim: &mut Simulation, order: impl Command + Clone + 'static, text: &str) {
    // Events of trades applied before are delivered in this week.
    sim.step().expect("step");
    assert_eq!(error(&order, sim).as_deref(), Some(text));
    sim.queue(Box::new(order));
    let report = sim.step().expect("step");
    let names: Vec<&str> = report.events.iter().map(|e| e.name()).collect();
    assert!(names.contains(&"CommandRejected"));
    assert!(!names.contains(&"BondTraded"));
}

#[test]
fn the_player_sells_no_bond_part_under_one_gold() {
    let (mut sim, nation) = at_branch();
    let issuer = !nation;
    let bonds = sim.context_mut().world.get_mut::<BondTable>();
    bonds.add(issuer, BOND_PLAYER_HOLDER, 50_000);
    idle_money_in_funds(&mut sim, nation);
    for (amount, left) in [(100, 49_900), (250, 49_650)] {
        run(&mut sim, &SellBond { issuer, amount });
        assert_eq!(player_bonds(&sim, issuer), left, "a sale of {amount}");
    }
    let bonds = sim.world().get::<BondTable>();
    assert!(bonds.face.iter().all(|&face| face == 0 || face >= 100));
    let none = SellBond { issuer, amount: 0 };
    assert_eq!(
        error(&none, &sim).as_deref(),
        Some("Amount must be positive.")
    );
    assert_no_bond_trade(&mut sim, SellBond { issuer, amount: 99 }, FROM_ONE_GOLD);
}

#[test]
fn the_player_buys_no_bond_under_one_gold() {
    let (mut sim, nation) = at_branch();
    let issuer = !nation;
    common::fiscal::give_expected(&mut sim, nation as usize, 100_000_000);
    let order = |amount| BuyBond { issuer, amount };
    assert_eq!(error(&order(99), &sim).as_deref(), Some(FROM_ONE_GOLD));
    run(&mut sim, &order(100));
    assert_eq!(player_bonds(&sim, issuer), 100);
    assert_no_bond_trade(&mut sim, order(99), FROM_ONE_GOLD);
}

/// The week's offers are `offers` alone, each backed by coins.
fn only_offers(sim: &mut Simulation, offers: &[(usize, i64)]) {
    let ctx = sim.context_mut();
    let (turn, config) = (ctx.turn(), ctx.services.database.config.clone());
    let mut week = BondOffers::default();
    offers_of(&mut week, &ctx.world, &config, turn);
    week.groups.fill(0);
    ctx.world.get_mut::<FundTable>().coins.fill(0);
    for &(group, coins) in offers {
        week.groups[group] = coins;
        ctx.world.get_mut::<GroupTable>().cash[group] = coins;
    }
    *ctx.services.get_mut::<BondOffers>() = week;
}

#[test]
fn the_player_is_told_when_no_buyer_has_room_for_one_gold() {
    let (mut sim, nation) = at_branch();
    let seat = sim.world().get::<PurseState>().nation_nodes[nation as usize][0];
    let groups = sim.context_mut().world.get_mut::<GroupTable>();
    let [company, a, b] = [(); 3].map(|()| groups.add(KIND_COMPANY, seat, -1, 0, false) as usize);
    for issuer in [!nation, company as i32] {
        let bonds = sim.context_mut().world.get_mut::<BondTable>();
        bonds.add(issuer, BOND_PLAYER_HOLDER, 50_000);
    }
    let sale = |issuer| SellBond {
        issuer,
        amount: 1_000,
    };
    let (state, own) = (sale(!nation), sale(company as i32));

    only_offers(&mut sim, &[(a, 99), (b, 99)]);
    let small_rooms = error(&state, &sim);
    only_offers(&mut sim, &[(company, 5_000), (a, 99)]);
    let own_issuer = error(&own, &sim);
    only_offers(&mut sim, &[(a, 150)]);
    assert_eq!(error(&own, &sim), None);
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    let continent = ctx.world.get::<PurseState>().continent_of(nation as usize);
    for paper in [Paper::Gazette, Paper::Optimist, Paper::Pessimist] {
        let article = Article {
            paper,
            continent,
            subject: Some(company as i32),
            kind: ArticleKind::Bankruptcy,
            sentiment: -500,
            nation: None,
        };
        let issue = Issue {
            turn,
            articles: vec![article],
        };
        let papers = &mut ctx.world.newspapers;
        papers.issues.insert((continent, paper), issue);
    }
    // Of the 150 on offer a bad report leaves 75.
    let bad_report = error(&own, &sim);
    let told = Some(NO_BUYER.to_string());
    assert_eq!(
        [small_rooms, own_issuer, bad_report],
        [(); 3].map(|()| told.clone())
    );

    only_offers(&mut sim, &[(a, 99), (b, 100)]);
    run(&mut sim, &state);
    assert_eq!(player_bonds(&sim, !nation), 49_900);
}

#[test]
fn a_bond_trades_only_at_the_issuers_bank_and_never_the_players_own_group() {
    let (mut sim, nation) = at_branch();
    let other = if nation == 0 { 1 } else { 0 };
    assert!(error(
        &BuyBond {
            issuer: !other,
            amount: 1_000
        },
        &sim
    )
    .is_some());
    let node = sim.world().get::<PlayerState>().node;
    let coins = *coins_at(&mut sim, node);
    assert!(error(
        &BuyBond {
            issuer: !nation,
            amount: coins + 1
        },
        &sim
    )
    .is_some());
    let groups = sim.world().get::<GroupTable>().clone();
    for g in 0..groups.count() {
        if groups.is_player[g] != 0 {
            assert!(error(
                &BuyBond {
                    issuer: g as i32,
                    amount: 1_000
                },
                &sim
            )
            .is_some());
        }
    }
}

/// A bond preview is not part of the turn: the offers it builds from pre-turn cash must not be
/// the offers the credit system asks during the next steps.
fn bond_world(preview: bool) -> (Vec<u8>, Vec<String>) {
    let (mut sim, nation) = at_branch();
    let issuer = !nation;
    sim.context_mut()
        .world
        .get_mut::<BondTable>()
        .add(issuer, BOND_PLAYER_HOLDER, 50_000);
    idle_money_in_funds(&mut sim, nation);
    if preview {
        let cmd = SellBond {
            issuer,
            amount: 50_000,
        };
        assert_eq!(CommandResult::Ok, sim.preview(&cmd));
        assert_eq!(CommandResult::Ok, sim.preview(&cmd));
    }
    let mut events = Vec::new();
    for _ in 0..3 {
        let report = sim.step().expect("step");
        events.extend(report.events.iter().map(|e| format!("{e:?}")));
    }
    (sim.save(), events)
}

#[test]
fn a_bond_preview_does_not_change_the_next_turns() {
    let (saved_a, events_a) = bond_world(true);
    let (saved_b, events_b) = bond_world(false);
    assert_eq!(events_b, events_a, "turn events");
    assert!(saved_a == saved_b, "save bytes differ");
}

#[test]
fn previews_leave_the_bond_offers_as_they_were() {
    let (mut sim, nation) = at_branch();
    let issuer = !nation;
    sim.context_mut()
        .world
        .get_mut::<BondTable>()
        .add(issuer, BOND_PLAYER_HOLDER, 50_000);
    let before = sim
        .context()
        .services
        .get::<fes_sim::agents::BondOffers>()
        .clone();
    let cmd = SellBond {
        issuer,
        amount: 50_000,
    };
    sim.preview(&cmd);
    assert_eq!(
        before,
        *sim.context().services.get::<fes_sim::agents::BondOffers>()
    );
    let queued = SellBond {
        issuer,
        amount: 10_000,
    };
    sim.queue(Box::new(queued));
    sim.preview_queued(&cmd);
    assert_eq!(
        before,
        *sim.context().services.get::<fes_sim::agents::BondOffers>()
    );
}
