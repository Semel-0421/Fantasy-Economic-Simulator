//! The first right of a mine that is made after the start is part of its cost: its founder pays the
//! fee, and it digs from its first week (user rule 2026-12-26).
use super::aid_tests::open_markets;
use super::cap_tests::with_investor;
use super::*;
use crate::agents::asset_prices::land_price;
use crate::agents::production::seed::tests::coins;
use crate::agents::BankState;
use crate::agents::LandState;
use crate::economy::coinage::{CoinageRules, SOLITH};
use crate::economy::fiscal::week_receipts;
use crate::economy::mining_rights::{
    allowed_this_week, grant_first, mined_metal, Founder, MiningRights, MiningRightsSystem,
    RightRefused,
};
use crate::economy::MarketStore;
use crate::{SimClock, Simulation};

/// A village with a solith site and a free plot, whose mine sells dear, in a new year's first week.
pub(crate) struct MineSite {
    pub sim: Simulation,
    pub db: GameDatabase,
    pub node: i32,
    pub def: i32,
    pub nation: usize,
}

impl MineSite {
    pub fn new() -> Self {
        let mut sim = crate::stats::journal_tests::fixture();
        let mut db = (*sim.context().services.database).clone();
        db.config.company_debt_share = Fx::ZERO;
        let def = db.facilities.iter().find(|d| d.key == "solith_mine");
        let def = def.expect("a solith mine").clone();
        let nodes = sim.context().services.get::<NodeTable>();
        let node = (0..nodes.count() as i32)
            .find(|&n| may_stand(&def, nodes, n))
            .expect("a solith site");
        let nation = sim.context().services.get::<NodeBanks>();
        let nation = nation.nation_of(nodes, node) as usize;
        sim.context_mut().clock_mut().turn = 2 * WEEKS_PER_YEAR;
        open_markets(&mut sim, node, &def, 4);
        let world = &mut sim.context_mut().world;
        let land = world.get_mut::<LandState>();
        land.plots[node as usize] = land.used[node as usize] + 1;
        let markets = world.get_mut::<MarketStore>();
        for cell in 0..markets.cell_good.len() {
            let good = &db.good(fes_core::GoodId(markets.cell_good[cell]));
            if good.base_key == "solith" {
                markets.price[cell] = 20 * markets.good_base_price[good.id.0 as usize];
            }
        }
        Self {
            sim,
            db,
            node,
            def: def.index,
            nation,
        }
    }

    /// What a year's digging at the site, all of it in the quota, is asked for its right.
    pub fn fee(&self) -> i64 {
        let config = &self.db.config;
        let recipe = &self.db.recipes[self.db.facilities[self.def as usize]
            .method(self.db.era())
            .recipe];
        let units = i64::from(recipe.outputs[0].quantity);
        let year = config.specialty_output_multiplier.mul_int(units) * i64::from(WEEKS_PER_YEAR);
        let par = CoinageRules::of(config).par[SOLITH];
        year * par * config.mint_preempt_permille / 1000 * config.mining_right_fee_permille / 1000
    }

    /// The mine's building, plot and start cash.
    pub fn building(&self) -> i64 {
        let ctx = self.sim.context();
        let (config, nodes) = (&self.db.config, ctx.services.get::<NodeTable>());
        let tier = IndustryTier::Primary as usize;
        let plot = land_price(&ctx.world, nodes, config, self.node as usize);
        config.facility_value[tier] + config.facility_start_cash[tier] + plot
    }

    /// A family at the village, the richest there, that may spend `coins`.
    pub fn investor(&mut self, coins: i64) -> i32 {
        let kept = self.db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
        let groups = self.sim.context_mut().world.get_mut::<GroupTable>();
        for g in (0..groups.count()).filter(|&g| groups.node[g] == self.node) {
            groups.cash[g] = 0;
        }
        groups.add(KIND_PRIVATE_ENTERPRISE, self.node, -1, coins + kept, false)
    }

    /// The year's first project of the village's richest family.
    pub fn invest(&mut self) -> bool {
        let node = self.node;
        with_investor(&mut self.sim, &self.db, |i| i.invest(node, node)).is_some()
    }

    /// A facility of the group at the village that may change its use, with no plot left there.
    pub fn convertible(&mut self, group: i32) -> usize {
        let world = &mut self.sim.context_mut().world;
        let land = world.get_mut::<LandState>();
        land.plots[self.node as usize] = land.used[self.node as usize];
        let crops: Vec<bool> = (0..world.get::<FacilityTable>().count())
            .map(|f| has_crop(world, f))
            .collect();
        let facilities = world.get_mut::<FacilityTable>();
        let f = (0..facilities.count())
            .find(|&f| facilities.level[f] > 0 && facilities.def_index[f] != self.def && !crops[f])
            .expect("a facility");
        facilities.node[f] = self.node;
        facilities.group[f] = group;
        facilities.owner[f] = OWNER_NPC;
        facilities.efficiency[f] = Fx::ONE_RAW;
        facilities.repurposable[f] = 1;
        f
    }

    pub fn mines(&self) -> Vec<usize> {
        let facilities = self.sim.world().get::<FacilityTable>();
        (0..facilities.count())
            .filter(|&f| facilities.def_index[f] == self.def && facilities.level[f] > 0)
            .collect()
    }

    /// Runs the whole site, its rules too, under a changed config.
    pub fn configure(&mut self, change: impl FnOnce(&mut fes_data::SimulationConfig)) {
        change(&mut self.db.config);
        self.sim.context_mut().services.database = std::sync::Arc::new(self.db.clone());
    }

    /// The week's net tax of the nation.
    pub fn net_tax(&mut self) -> i64 {
        week_receipts(&mut self.sim.context_mut().world).net_tax[self.nation]
    }

    /// The mine that `found` opens at the site: the nation's coins fall by `cost` alone, none of
    /// them is booked as tax or as a fee, and its right is the one an investor's mine there gets.
    pub fn assert_founded_by_the_state(mut self, cost: i64, found: impl FnOnce(&mut Self)) {
        let f = self.sim.world().get::<FacilityTable>().count();
        let (tax, first) = (self.net_tax(), self.sim.world().journal.records().len());
        let ((), moved) = self.paid_by(found);
        assert_eq!(moved, -cost, "the fee is no cost");
        assert_eq!(self.net_tax(), tax, "the nation's own coins are no tax");
        let records = &self.sim.world().journal.records()[first..];
        assert!(records.iter().all(|r| r.kind != TransferKind::MiningRight));
        let wallet = Account::BankReserve(self.nation as i32);
        let start = self.db.config.facility_start_cash[IndustryTier::Primary as usize];
        let to_mine = records
            .iter()
            .filter(|r| (r.payer, r.payee) == (wallet, Account::Facility(f as i32)));
        assert_eq!(to_mine.map(|r| r.amount).sum::<i64>(), start);
        assert_eq!(self.sim.world().get::<FacilityTable>().cash[f], start);
        let turn = self.sim.turn();
        self.assert_digs_from(f, turn + 1);

        let mut paid = Self::new();
        paid.investor(paid.building() + paid.fee());
        assert!(paid.invest());
        let rights = |site: &Self| site.sim.world().get::<MiningRights>().clone();
        assert_eq!(rights(&self), rights(&paid), "term, share and quota");
    }

    pub fn wallet(&self) -> i64 {
        self.sim.world().get::<BankState>().reserve[self.nation]
    }

    /// What `act` moved into the nation's wallet; no coin is made or lost.
    pub fn paid_by<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> (T, i64) {
        let (before, wallet) = (coins(self.sim.context()), self.wallet());
        let done = act(self);
        assert_eq!(coins(self.sim.context()), before, "coins only move");
        (done, self.wallet() - wallet)
    }

    /// The mine digs in the week `turn` and for a whole term from there.
    pub fn assert_digs_from(&mut self, f: usize, turn: i32) {
        let term = self.db.config.mining_right_years * WEEKS_PER_YEAR;
        let ctx = self.sim.context_mut();
        let rights = ctx.world.get::<MiningRights>();
        let row = rights.row(f).expect("the mine holds a right");
        assert_eq!(
            (rights.nation[row], usize::from(rights.metal[row])),
            (self.nation as i32, SOLITH)
        );
        assert_eq!(rights.expires_turn[row], turn + term, "a whole term");
        let now = std::mem::replace(&mut ctx.world.get_mut::<SimClock>().turn, turn);
        let allowed = allowed_this_week(&ctx.world, &ctx.services, f);
        assert!(allowed > Some(0), "it may dig: {allowed:?}");
        ctx.world.get_mut::<SimClock>().turn = now;
    }
}

#[test]
fn an_investor_pays_the_first_right_of_the_mine_it_founds() {
    let mut site = MineSite::new();
    let old = site.mines();
    let (cost, fee) = (site.building(), site.fee());
    let group = site.investor(cost + fee);
    let (invested, paid) = site.paid_by(MineSite::invest);
    assert!(invested);
    let new = site.mines();
    assert_eq!(new.len(), old.len() + 1, "one mine more");
    let f = *new.last().unwrap();
    assert_eq!(paid, fee, "the nation has the fee");
    let start = site.db.config.facility_start_cash[IndustryTier::Primary as usize];
    let world = site.sim.world();
    assert_eq!(world.get::<FacilityTable>().cash[f], start);
    let kept = site.db.config.group_start_cash[KIND_PRIVATE_ENTERPRISE as usize];
    assert_eq!(world.get::<GroupTable>().cash[group as usize], kept);
    let turn = site.sim.turn();
    site.assert_digs_from(f, turn + 1);
    site.sim.context_mut().clock_mut().turn = turn + 1;
    site.sim.step().unwrap();
    let rights = site.sim.world().get::<MiningRights>();
    assert!(rights.dug[rights.row(f).unwrap()] > 0, "it digs");
}

/// A mine founded in a year's last week has its share from the new year's quota.
#[test]
fn a_mine_founded_at_a_years_end_digs_as_the_new_year_opens() {
    let mut site = MineSite::new();
    site.investor(site.building() + site.fee());
    let new_year = site.sim.turn() + WEEKS_PER_YEAR;
    site.sim.context_mut().clock_mut().turn = new_year - 1;
    assert!(site.invest());
    let f = *site.mines().last().unwrap();
    site.sim.context_mut().clock_mut().turn = new_year;
    MiningRightsSystem.execute(site.sim.context_mut()).unwrap();
    site.assert_digs_from(f, new_year);
}

#[test]
fn an_investor_short_of_the_fee_founds_no_mine() {
    let mut site = MineSite::new();
    let old = site.mines();
    site.investor(site.building() + site.fee() - 1);
    let (_, paid) = site.paid_by(MineSite::invest);
    assert_eq!((site.mines(), paid), (old, 0));
}

#[test]
fn a_change_of_use_into_a_mine_pays_its_first_right() {
    let site = MineSite::new();
    let def = site.db.facilities[site.def as usize].clone();
    let cost = repurpose_cost(&def, &site.db.config) + site.fee();
    for (cash, changes) in [(cost - 1, false), (cost, true)] {
        let mut site = MineSite::new();
        let group = site.investor(cash);
        let f = site.convertible(group);
        let held = site.sim.world().get::<FacilityTable>().cash[f];
        let (_, paid) = site.paid_by(MineSite::invest);
        assert_eq!(site.mines().contains(&f), changes, "cash {cash}");
        assert_eq!(paid, if changes { site.fee() } else { 0 });
        if changes {
            assert_eq!(site.sim.world().get::<FacilityTable>().cash[f], held);
            let turn = site.sim.turn();
            site.assert_digs_from(f, turn + 1);
        }
    }
}

/// A rival that earns more per coin than the mine with its fee, and less than the mine without it,
/// is the better project.
#[test]
fn a_mine_is_ranked_by_its_cost_with_the_fee() {
    let mut site = MineSite::new();
    let (node, def, building, fee) = (site.node, site.def, site.building(), site.fee());
    let mine = site.db.facilities[def as usize].clone();
    let upkeep = site.db.config.facility_upkeep[IndustryTier::Primary as usize];
    let db = site.db.clone();
    with_investor(&mut site.sim, &db, |i| {
        let gain =
            i.site_at(node)
                .unit_margin(i.db.starting_recipe(mine.index), Fx::ONE, Terms::PLAIN)
                - upkeep;
        for (rival_cost, chosen) in [(building + fee - 1, false), (building + fee + 1, true)] {
            let mut best = Project {
                facility: -1,
                def: -2,
                cost: rival_cost,
                gain,
                ..Project::default()
            };
            i.weigh_new_facilities(node, -1, i64::MAX / 4, true, None, &mut best);
            assert_eq!(best.def == def, chosen, "a rival at {rival_cost}");
        }
    });
}

/// With no quota to share, the nation has no right to sell.
#[test]
fn no_mine_is_founded_where_no_right_is_sold() {
    let mut site = MineSite::new();
    let old = site.mines();
    site.investor(site.building() + 10 * site.fee());
    let key = MiningRights::key(site.nation, SOLITH);
    let rights = site.sim.context_mut().world.get_mut::<MiningRights>();
    assert!(rights.open_capacity[key] > 0);
    rights.open_quota[key] = 0;
    let (_, paid) = site.paid_by(MineSite::invest);
    assert_eq!((site.mines(), paid), (old, 0));
}

/// A mine that turns to the other metal gives its old right up and pays for a new one.
#[test]
fn a_mine_that_changes_its_metal_buys_a_new_right() {
    let mut site = MineSite::new();
    let group = site.investor(100 * site.fee());
    let argen = site.db.facilities.iter().find(|d| d.key == "argen_mine");
    let argen = argen.unwrap().index;
    let f = site.convertible(group);
    let world = &mut site.sim.context_mut().world;
    world.get_mut::<FacilityTable>().def_index[f] = argen;
    let turn = world.get::<SimClock>().turn;
    let rights = world.get_mut::<MiningRights>();
    let metal = mined_metal(&site.db, argen).unwrap();
    rights.hold_for_test(f, site.nation, metal, turn + 4 * WEEKS_PER_YEAR);
    let quota = rights.quota.clone();
    let (_, paid) = site.paid_by(MineSite::invest);
    assert_eq!(paid, site.fee());
    site.assert_digs_from(f, turn + 1);
    let key = |metal| MiningRights::key(site.nation, metal);
    let rights = site.sim.world().get::<MiningRights>();
    assert_eq!(rights.quota[key(metal)], quota[key(metal)]);
    assert!(rights.quota[key(SOLITH)] > quota[key(SOLITH)]);
}

/// A right that costs nothing needs no coins: a facility below nothing (a loaded save) gets it.
#[test]
fn a_facility_below_nothing_opens_as_a_mine_with_its_free_right() {
    let free: [fn(&mut SimulationConfig); 2] = [
        |config| config.mining_right_fee_permille = 0,
        |config| config.mint_preempt_permille = 0,
    ];
    for free in free {
        let mut site = MineSite::new();
        site.configure(free);
        assert_eq!(site.fee(), 0);
        let cost = repurpose_cost(&site.db.facilities[site.def as usize], &site.db.config);
        let group = site.investor(cost);
        let f = site.convertible(group);
        site.sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = -100;
        let (invested, paid) = site.paid_by(MineSite::invest);
        assert!(invested && site.mines().contains(&f));
        assert_eq!(paid, 0);
        assert_eq!(site.sim.world().get::<FacilityTable>().cash[f], -100);
        let turn = site.sim.turn();
        site.assert_digs_from(f, turn + 1);
    }
}

#[test]
fn a_facility_below_nothing_is_no_site_for_a_right_with_a_fee() {
    let mut site = MineSite::new();
    let group = site.investor(100 * site.fee());
    let f = site.convertible(group);
    site.sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = -100;
    let (_, paid) = site.paid_by(MineSite::invest);
    assert!(!site.mines().contains(&f));
    assert_eq!(paid, 0);
}

#[test]
fn a_mine_refused_a_first_right_keeps_the_one_it_holds() {
    let mut site = MineSite::new();
    let f = site.mines()[0];
    let ctx = site.sim.context_mut();
    let turn = ctx.turn();
    ctx.world.get_mut::<FacilityTable>().cash[f] = 0;
    let rights = ctx.world.get_mut::<MiningRights>();
    rights.hold_for_test(f, site.nation, SOLITH, turn + 4 * WEEKS_PER_YEAR);
    let held = rights.clone();
    let refused = grant_first(
        &mut ctx.world,
        &ctx.services,
        f,
        turn + 1,
        Founder::default(),
    );
    assert_eq!(refused, Err(RightRefused::NoFunds));
    assert_eq!(*ctx.world.get::<MiningRights>(), held);
}
