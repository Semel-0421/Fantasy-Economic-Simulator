//! `agents.policy` (C# `PolicySystem`, DEC-058 to DEC-060): the yearly review. Every group's
//! influence in each nation (assets, jobs, lobbying) weighs its stance on tolls, license prices
//! and licensed goods, then the nobles, the splendid (`pot`) and the king vote (`royal_vote`); a
//! policy whose balance passes a growing share of the nation's influence moves one step. The rates
//! of the tolls are set anew after it.
use super::asset_prices::facility_value;
use super::companies::{company_is_open, keeps_out};
use super::eras::is_known;
use super::facilities::{FacilityTable, OWNER_BANK};
use super::groups::{
    is_bank, GroupTable, HABIT_CALCULATING, HABIT_CUSTOMARY, KIND_CARRIER, KIND_CLOSED_COMPANY,
    KIND_MERCHANT_ESTATE, KIND_STATE_ENTERPRISE, KIND_STOPPED_COMPANY, KIND_TRADING_COMPANY,
    KIND_WHOLESALER,
};
use super::intermediation::tax::{CompanyTaxLedger, NationalTaxRate};
use super::local_rule::toll::refresh_tolls;
use super::merchants::{capital_start, AgentTable};
use super::policy::PolicyState;
use super::regional_guilds::names::review_names;
use super::regional_guilds::GuildIndex;
use super::requests::RequestBoard;
use super::ContractTable;
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::clock::WEEKS_PER_QUARTER;
use crate::context::{Services, SimContext};
use crate::error::SimError;
use crate::events::EventBus;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};
use fes_core::det::det_hash;
use fes_core::{DetRandom, Fx, GoodId, QualityGrade};
use fes_data::database::GameDatabase;
use fes_data::defs::RecipeDef;
use fes_data::SimulationConfig;
use std::collections::{BTreeSet, HashMap};

mod pot;
mod royal_vote;
pub use royal_vote::{stance, Stance, VoteFacts};

/// C# `FinanceOrder.Policy`.
pub const ORDER: i32 = sim_order::LATE + 30;

/// C# `PolicyKind` bytes. 3 was minting (Plan 4b R4) and stays unused.
pub const POLICY_TOLLS: u8 = 0;
pub const POLICY_LICENSE_PRICE: u8 = 1;
pub const POLICY_LICENSED_GOODS: u8 = 2;

/// One nation's yearly review (C# `PolicyReviewed`); `nation` is the nation's node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PolicyReviewed {
    pub nation: i32,
    pub year: i32,
    pub toll_step: i32,
    pub license_price_step: i32,
    pub license_added: i32,
    pub license_removed: i32,
    pub influence: i64,
}

/// C# `PolicyRules.Scale`.
pub fn scale(config: &SimulationConfig, step: i32) -> Fx {
    Fx::ONE + config.policy_step * Fx::from_int(i64::from(step))
}

fn clamp(raw: i64) -> i64 {
    raw.clamp(-Fx::ONE_RAW, Fx::ONE_RAW)
}

/// `agents.policy`.
pub struct PolicySystem;

impl System for PolicySystem {
    fn id(&self) -> &'static str {
        "agents.policy"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn initialize(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        refresh_tolls(ctx);
        Ok(())
    }

    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        refresh_tolls(ctx);
        Ok(())
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if !ctx.clock().is_new_year() || ctx.turn() == 0 {
            return Ok(());
        }
        let year = ctx.clock().year() - 1;
        let mut review = Review::new(ctx);
        review.gather();
        review.weigh(year);
        review.world.get_mut::<PolicyState>().lobbying.clear();
        refresh_tolls(ctx);
        review_names(ctx);
        Ok(())
    }
}

/// What one group holds in one nation, and its stances there.
#[derive(Default)]
struct Holding {
    group: i32,
    nation: i32,
    assets: i64,
    jobs: i64,
    output_value: i64,
    input_value: i64,
    produces: BTreeSet<i32>,
    buys: BTreeSet<i32>,
    licensed_merchants: i32,
    unlicensed_merchants: i32,
}

/// How the influence falls, per nation and per continent.
struct Votes {
    goods: usize,
    total: Vec<i64>,
    company_tax: Vec<i64>,
    tolls: Vec<i64>,
    prices: Vec<i64>,
    all_goods: Vec<i64>,
    per_good: Vec<i64>,
}

impl Votes {
    fn new(policy: &PolicyState) -> Self {
        let (nations, goods) = (policy.nation_count, policy.base_good_count);
        Self {
            goods,
            total: vec![0; nations],
            company_tax: vec![0; nations],
            tolls: vec![0; nations],
            prices: vec![0; nations],
            all_goods: vec![0; nations],
            per_good: vec![0; nations * goods],
        }
    }
}

struct Review<'a> {
    db: &'a GameDatabase,
    config: &'a SimulationConfig,
    nodes: &'a NodeTable,
    banks: &'a NodeBanks,
    services: &'a Services,
    world: &'a mut WorldState,
    events: &'a mut EventBus,
    seed: u64,
    holdings: Vec<Holding>,
    by_key: HashMap<i64, usize>,
    tilt: Vec<i64>,
    lobbied: Vec<i64>,
    guilds: GuildIndex,
    /// By base good: whether the world knows it.
    known: Vec<bool>,
}

fn holding_key(group: i32, nation: i32) -> i64 {
    (i64::from(group) << 32) | i64::from(nation as u32)
}

impl<'a> Review<'a> {
    fn new(ctx: &'a mut SimContext) -> Self {
        let seed = ctx.seed();
        let s = &ctx.services;
        Self {
            db: &s.database,
            config: &s.database.config,
            nodes: s.get::<NodeTable>(),
            banks: s.get::<NodeBanks>(),
            services: s,
            guilds: GuildIndex::of(ctx.world.get::<GroupTable>()),
            known: (s.database.goods.iter().step_by(QualityGrade::COUNT))
                .map(|good| is_known(&ctx.world, &s.database, good))
                .collect(),
            world: &mut ctx.world,
            events: &mut ctx.events,
            seed,
            holdings: Vec::new(),
            by_key: HashMap::new(),
            tilt: Vec::new(),
            lobbied: Vec::new(),
        }
    }

    fn get(&mut self, group: i32, nation: i32) -> &mut Holding {
        let i = *self
            .by_key
            .entry(holding_key(group, nation))
            .or_insert_with(|| {
                self.holdings.push(Holding {
                    group,
                    nation,
                    ..Holding::default()
                });
                self.holdings.len() - 1
            });
        &mut self.holdings[i]
    }

    fn holding_of(&self, group: i32, nation: i32) -> Option<&Holding> {
        let row = self.by_key.get(&holding_key(group, nation))?;
        Some(&self.holdings[*row])
    }

    fn nation_of(&self, node: i32) -> i32 {
        self.banks.nation_of(self.nodes, node)
    }

    fn gather(&mut self) {
        let mut worth: Vec<i64> = self
            .world
            .get::<GroupTable>()
            .cash
            .iter()
            .map(|&c| c.max(0))
            .collect();
        self.gather_facilities(&mut worth);
        self.gather_merchants(&mut worth);
        self.gather_groups(&worth);
    }

    /// A closed facility and one in the hands of a bank speak for nobody.
    fn gather_facilities(&mut self, worth: &mut [i64]) {
        for f in 0..self.world.get::<FacilityTable>().count() {
            let facilities = self.world.get::<FacilityTable>();
            let level = facilities.level[f];
            if level == 0 || facilities.owner[f] == OWNER_BANK {
                continue;
            }
            let nation = self.nation_of(facilities.node[f]);
            let recipe = facilities.recipe_of(self.db, f);
            self.owner_speaks(f, nation, (recipe, level), worth);
            if nation >= 0 {
                self.guild_speaks(f, nation, recipe, level);
            }
        }
    }

    /// The group that owns the facility, if one does.
    fn owner_speaks(
        &mut self,
        f: usize,
        nation: i32,
        (recipe, level): (&RecipeDef, i32),
        worth: &mut [i64],
    ) {
        let facilities = self.world.get::<FacilityTable>();
        let g = facilities.group[f];
        if g < 0 {
            return;
        }
        let money = facilities.cash[f] + self.world.get::<RequestBoard>().escrow_of(f as i32);
        let cash = money.max(0);
        worth[g as usize] += cash;
        if nation < 0 || !company_is_open(self.world, g) {
            return;
        }
        let value = facility_value(self.db, facilities, f);
        let jobs = i64::from(level) * i64::from(self.config.jobs_per_facility_level);
        let db = self.db;
        let owner = self.get(g, nation);
        owner.assets += value + cash;
        owner.jobs += jobs;
        add_trade(db, owner, recipe, level);
    }

    /// A craft guild speaks for its members (CG2, CG3).
    fn guild_speaks(&mut self, facility: usize, nation: i32, recipe: &RecipeDef, level: i32) {
        let data = (self.nodes, self.db);
        let Some(guild) = self.guilds.member_of(self.world, data, facility) else {
            return;
        };
        let jobs = i64::from(level) * i64::from(self.config.jobs_per_facility_level);
        let members = self.get(guild, nation);
        members.jobs += jobs;
        add_trade(data.1, members, recipe, level);
    }

    fn gather_merchants(&mut self, worth: &mut [i64]) {
        let config = self.config;
        let stream = det_hash::of("agents.licenses.merchants");
        for a in 0..self.world.get::<AgentTable>().count() {
            let agents = self.world.get::<AgentTable>();
            let g = agents.group[a];
            if g < 0 {
                continue;
            }
            let cash = own_coins(self.world, a).max(0);
            worth[g as usize] += cash;
            let nation = self.nation_of(agents.home[a]);
            if nation < 0 || !company_is_open(self.world, g) {
                continue;
            }
            let stake = capital_start(config, self.seed, a as i32);
            let licensed = DetRandom::for_key(self.seed, 0, stream, a as i32, 0)
                .chance_permille(config.licensed_merchant_permille);
            let h = self.get(g, nation);
            h.assets += stake + cash;
            h.jobs += i64::from(config.jobs_per_merchant_group);
            h.input_value += stake; // merchants pay the tolls
            if licensed {
                h.licensed_merchants += 1;
            } else {
                h.unlicensed_merchants += 1;
            }
        }
    }

    /// Loss tilt (DEC-059) and lobbying from group cash.
    fn gather_groups(&mut self, worth: &[i64]) {
        let config = self.config;
        let count = self.world.get::<GroupTable>().count();
        self.tilt = vec![0; count];
        self.lobbied = vec![0; count];
        let groups = self.world.get_mut::<GroupTable>();
        groups.draw_habits(self.seed, config);
        for g in 0..count {
            let last = &mut self.world.get_mut::<PolicyState>().last_worth;
            if g < last.len() && last[g] > 0 && worth[g] < last[g] {
                let lost =
                    (config.policy_loss_tilt * Fx::from_ratio(last[g] - worth[g], last[g])).raw();
                self.tilt[g] = Fx::ONE_RAW.min(lost);
            }
            if g < last.len() {
                last[g] = worth[g];
            } else {
                last.push(worth[g]);
            }
            let groups = self.world.get::<GroupTable>();
            let kind = groups.kind[g];
            if matches!(
                kind,
                KIND_WHOLESALER | KIND_CLOSED_COMPANY | KIND_MERCHANT_ESTATE | KIND_STOPPED_COMPANY
            ) || is_bank(kind)
            {
                continue;
            }
            let (node, cash, player) = (groups.node[g], groups.cash[g], groups.is_player[g]);
            let business_blocked =
                groups.blocks_new_business(g as i32) || keeps_out(self.world, g as i32);
            let nation = self.nation_of(node);
            if nation < 0 {
                continue;
            }
            self.get(g as i32, nation).assets += cash.max(0);
            if player != 0 || cash <= 0 || business_blocked || !self.pays_lobby(g, nation) {
                continue;
            }
            let spend = config.npc_lobby_share.mul_int(cash);
            self.lobbied[g] = transfer(
                self.world,
                Account::Group(g as i32),
                Account::BankReserve(nation),
                spend,
                TransferKind::LobbyFee,
            );
        }
    }

    /// O1: owners pay for lobbying out of custom; a calculating one only when it weighed enough
    /// last year not to ride free, a frugal one never.
    fn pays_lobby(&self, g: usize, nation: i32) -> bool {
        let policy = self.world.get::<PolicyState>();
        match self.world.get::<GroupTable>().aid_habit[g] {
            HABIT_CUSTOMARY => true,
            HABIT_CALCULATING => {
                let own = policy.last_group_influence.get(g).copied().unwrap_or(0);
                let least = self.config.dispositions.free_ride_permille;
                own * 1000 >= least * policy.last_influence[nation as usize]
            }
            _ => false,
        }
    }

    fn weigh(&mut self, year: i32) {
        let policy = self.world.get::<PolicyState>();
        let nations = policy.nation_count;
        let mut votes = Votes::new(policy);
        let mut home = vec![0; self.lobbied.len()];
        for h in &self.holdings {
            let influence = self.count_holding(h, &mut votes);
            if self.is_home(h.group, h.nation) {
                home[h.group as usize] = influence;
            }
        }
        let lobbying = self.world.get::<PolicyState>().lobbying.clone();
        for e in &lobbying {
            self.count_lobbying(e, &mut votes);
        }
        self.count_rulers(&mut votes, &mut home);
        self.world.get_mut::<PolicyState>().last_group_influence = home;
        for n in 0..nations {
            self.decide_nation(n, year, &votes);
        }
    }

    fn is_home(&self, group: i32, nation: i32) -> bool {
        let groups = self.world.get::<GroupTable>();
        self.nation_of(groups.node[group as usize]) == nation
    }

    /// Counts what a holding wants and returns its influence.
    fn count_holding(&self, h: &Holding, votes: &mut Votes) -> i64 {
        let config = self.config;
        let mut influence =
            config.influence_asset_weight.mul_int(h.assets) + h.jobs * config.influence_per_job;
        if self.is_home(h.group, h.nation) {
            let lobbied = self.lobbied[h.group as usize];
            influence += config.influence_lobby_weight.mul_int(lobbied);
        }
        self.cast(h, influence, votes);
        influence
    }

    /// Lays `influence` on what the holding wants.
    fn cast(&self, h: &Holding, influence: i64, votes: &mut Votes) {
        let groups = self.world.get::<GroupTable>();
        let (g, n) = (h.group as usize, h.nation as usize);
        votes.total[n] += influence;
        votes.company_tax[n] += match groups.kind[g] {
            KIND_STATE_ENTERPRISE => influence,
            KIND_TRADING_COMPANY | KIND_CARRIER => -influence,
            _ => 0,
        };
        if groups.kind[g] == KIND_STATE_ENTERPRISE {
            // Up on tolls, wider and dearer licenses (DEC-059).
            votes.tolls[n] += influence;
            votes.prices[n] += influence;
            votes.all_goods[n] += influence;
            return;
        }
        let tilt = self.tilt[g];
        let trade = h.output_value + h.input_value;
        let toll = if trade == 0 {
            0
        } else {
            Fx::from_ratio(h.output_value - h.input_value, trade).raw()
        } + tilt;
        votes.tolls[n] += Fx::from_raw(clamp(toll)).mul_int(influence);
        self.count_goods(h, tilt, influence, votes);
    }

    fn count_goods(&self, h: &Holding, tilt: i64, influence: i64, votes: &mut Votes) {
        let policy = self.world.get::<PolicyState>();
        let n = h.nation as usize;
        let goods = policy.base_good_count;
        let requires = |b: i32| policy.licensed[n * goods + b as usize] != 0;
        let mut involved: BTreeSet<i32> = h.produces.union(&h.buys).copied().collect();
        if h.licensed_merchants + h.unlicensed_merchants > 0 {
            let known = |&b: &i32| self.known[b as usize];
            involved.extend((0..goods as i32).filter(known).filter(|&b| requires(b)));
        }
        let (mut price_stance, mut licensed_involved) = (0i64, 0i64);
        for b in involved {
            let licensed = requires(b);
            let Some(stance) = good_stance(h, b, licensed, tilt) else {
                continue;
            };
            votes.per_good[n * votes.goods + b as usize] += Fx::from_raw(stance).mul_int(influence);
            if licensed {
                price_stance += stance;
                licensed_involved += 1;
            }
        }
        if licensed_involved > 0 {
            votes.prices[n] += Fx::from_raw(price_stance / licensed_involved).mul_int(influence);
        }
    }

    fn count_lobbying(&self, e: &super::policy::LobbyEntry, votes: &mut Votes) {
        let weight = self.config.influence_lobby_weight.mul_int(e.amount);
        let push = i64::from(e.direction) * weight;
        let n = e.nation as usize;
        votes.total[n] += weight;
        match e.policy {
            POLICY_TOLLS => votes.tolls[n] += push,
            POLICY_LICENSE_PRICE => votes.prices[n] += push,
            POLICY_LICENSED_GOODS => votes.per_good[n * votes.goods + e.base_good as usize] += push,
            _ => {}
        }
    }

    fn decide_nation(&mut self, n: usize, year: i32, votes: &Votes) {
        let config = self.config;
        let threshold = config.policy_move_threshold.mul_int(votes.total[n]);
        let turn = self.world.get::<crate::SimClock>().turn;
        if self.world.try_get::<ContractTable>().is_some() {
            let contracts = self.world.get_mut::<ContractTable>();
            review_company_tax_rate(
                config,
                &mut contracts.company_tax,
                n as i32,
                turn,
                votes.company_tax[n],
                threshold,
            );
        }
        let change = licensed_change(self.world.get::<PolicyState>(), n);
        let resisted = resisted(config, threshold, change);
        let policy = self.world.get_mut::<PolicyState>();
        policy.toll_step[n] = step(config, policy.toll_step[n], votes.tolls[n], threshold);
        policy.license_price_step[n] = step(
            config,
            policy.license_price_step[n],
            votes.prices[n],
            threshold,
        );
        let (added, removed) = change_licensed_goods(policy, n, &self.known, votes, resisted);
        policy.last_influence[n] = votes.total[n];
        let (toll, price) = (policy.toll_step[n], policy.license_price_step[n]);
        let nation_node = self.banks.nation_node(self.nodes, n as i32);
        self.events.publish(PolicyReviewed {
            nation: nation_node,
            year,
            toll_step: toll,
            license_price_step: price,
            license_added: added,
            license_removed: removed,
            influence: votes.total[n],
        });
    }
}

/// What a facility sells and buys in a week at full output, valued at base prices.
fn add_trade(db: &GameDatabase, h: &mut Holding, recipe: &RecipeDef, level: i32) {
    for line in &recipe.outputs {
        h.produces.insert(line.good.base_index());
    }
    for line in &recipe.inputs {
        h.buys.insert(line.good.base_index());
    }
    let value = |lines: &[fes_data::defs::RecipeLine]| -> i64 {
        lines
            .iter()
            .map(|l| {
                i64::from(l.quantity)
                    * i64::from(level)
                    * i64::from(db.good(GoodId(l.good.0)).base_price)
            })
            .sum()
    };
    h.output_value += value(&recipe.outputs);
    h.input_value += value(&recipe.inputs);
}

/// A group's stance on licensing a good, or none (DEC-059).
fn good_stance(h: &Holding, b: i32, licensed: bool, tilt: i64) -> Option<i64> {
    let mut stance = 0i64;
    let mut involved = false;
    if h.produces.contains(&b) {
        stance += Fx::ONE_RAW;
        involved = true;
    }
    if h.buys.contains(&b) {
        stance -= Fx::ONE_RAW;
        involved = true;
    }
    let merchants = h.licensed_merchants + h.unlicensed_merchants;
    if licensed && merchants > 0 {
        stance += Fx::from_ratio(
            i64::from(h.licensed_merchants - h.unlicensed_merchants),
            2 * i64::from(merchants),
        )
        .raw();
        involved = true;
    }
    involved.then(|| clamp(stance + tilt))
}

/// One good per review, of those the world knows: the strongest case to license an unlicensed
/// good or to free a licensed one.
fn change_licensed_goods(
    policy: &mut PolicyState,
    n: usize,
    known: &[bool],
    votes: &Votes,
    threshold: i64,
) -> (i32, i32) {
    let goods = policy.base_good_count;
    let (mut added, mut removed) = (-1i32, -1i32);
    let (mut best_add, mut best_remove) = (0i64, 0i64);
    for b in (0..goods).filter(|&b| known[b]) {
        let net = votes.per_good[n * goods + b] + votes.all_goods[n];
        let requires = policy.licensed[n * goods + b] != 0;
        if !requires && net >= threshold && net > best_add {
            best_add = net;
            added = b as i32;
        }
        if requires && net <= -threshold && -net > best_remove {
            best_remove = -net;
            removed = b as i32;
        }
    }
    if added >= 0 && removed >= 0 {
        if best_add >= best_remove {
            removed = -1;
        } else {
            added = -1;
        }
    }
    if added >= 0 {
        policy.licensed[n * goods + added as usize] = 1;
    }
    if removed >= 0 {
        policy.licensed[n * goods + removed as usize] = 0;
    }
    (added, removed)
}

fn resisted(config: &SimulationConfig, threshold: i64, step: i32) -> i64 {
    threshold + (config.policy_resistance * Fx::from_int(i64::from(step.abs()))).mul_int(threshold)
}

/// How many goods the nation licenses beyond (or below) goods.csv's list.
fn licensed_change(policy: &PolicyState, n: usize) -> i32 {
    let goods = policy.base_good_count;
    (0..goods)
        .map(|b| {
            i32::from(policy.licensed[n * goods + b])
                - i32::from(policy.licensed[policy.nation_count * goods + b])
        })
        .sum()
}

fn step(config: &SimulationConfig, step: i32, net: i64, threshold: i64) -> i32 {
    let threshold = resisted(config, threshold, step);
    let max = config.policy_max_steps;
    if net > 0 && net >= threshold {
        return max.min(step + 1);
    }
    if net < 0 && -net >= threshold {
        return (-max).max(step - 1);
    }
    step
}

/// Bounds for the configured yearly company-tax review, in whole permille.
pub fn company_tax_rate_bounds(config: &SimulationConfig) -> (i32, i32) {
    let base = config.tax_company.mul_int(1_000);
    let span =
        i64::from(config.policy_max_steps) * i64::from(config.policy_company_tax_step_permille);
    (
        base.saturating_sub(span).clamp(0, 1_000) as i32,
        base.saturating_add(span).clamp(0, 1_000) as i32,
    )
}

fn review_company_tax_rate(
    config: &SimulationConfig,
    ledger: &mut CompanyTaxLedger,
    nation: i32,
    turn: i32,
    net: i64,
    threshold: i64,
) {
    let size = config.policy_company_tax_step_permille;
    if size == 0 || net == 0 {
        return;
    }
    let base = config.tax_company.mul_int(1_000).clamp(0, 1_000) as i32;
    let current = ledger.rate_at(nation, turn, base);
    let from_base = current - base;
    let distance = from_base.unsigned_abs().div_ceil(size as u32) as i32;
    let threshold = resisted(config, threshold, distance);
    if net.unsigned_abs() < threshold.max(0) as u64 {
        return;
    }
    let (lower, upper) = company_tax_rate_bounds(config);
    let candidate = current
        .saturating_add(size * net.signum() as i32)
        .clamp(lower, upper);
    if candidate != current {
        ledger.announce_rate(
            nation,
            NationalTaxRate {
                announced_turn: turn,
                effective_turn: turn + WEEKS_PER_QUARTER,
                rate_permille: candidate,
            },
        );
    }
}

#[cfg(test)]
mod era_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::facilities::OWNER_PLAYER;
    use crate::agents::groups::GuildMembershipTable;
    use crate::agents::regional_guilds::member_of;

    #[test]
    fn r17_company_rate_takes_one_resisted_step_at_the_next_quarter() {
        use crate::agents::intermediation::tax::CompanyTaxLedger;
        let mut config = SimulationConfig::defaults();
        config.tax_company = Fx::from_permille(995);
        config.policy_company_tax_step_permille = 10;
        config.policy_max_steps = 2;
        let mut ledger = CompanyTaxLedger::default();
        review_company_tax_rate(&config, &mut ledger, 0, 52, 10, 10);
        assert_eq!(ledger.rate_at(0, 64, 995), 995);
        assert_eq!(ledger.rate_at(0, 65, 995), 1_000);
        review_company_tax_rate(&config, &mut ledger, 0, 104, -10, 10);
        assert_eq!(ledger.national_rates()[&0].len(), 1);
        for turn in [156, 208, 260, 312, 364] {
            review_company_tax_rate(&config, &mut ledger, 0, turn, -100, 10);
        }
        assert_eq!(ledger.rate_at(0, 377, 995), 975);
        assert_eq!(ledger.rate_at(1, 377, 995), 995);
    }

    /// Group, jobs and goods made, as the facilities speak for them.
    fn voices(ctx: &mut SimContext) -> Vec<(i32, i64, usize)> {
        let mut worth = vec![0; ctx.world.get::<GroupTable>().count()];
        let mut review = Review::new(ctx);
        review.gather_facilities(&mut worth);
        let holdings = review.holdings.iter();
        holdings
            .map(|h| (h.group, h.jobs, h.produces.len()))
            .collect()
    }

    /// The jobs a group speaks for, in all nations.
    fn jobs_of(ctx: &mut SimContext, group: i32) -> i64 {
        let own = voices(ctx).into_iter().filter(|voice| voice.0 == group);
        own.map(|(_, jobs, _)| jobs).sum()
    }

    /// Facility 0, its guild, and what the facility brings to the guild's voice.
    fn a_member() -> (crate::Simulation, i32, i64) {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let guild = member_of(&ctx.world, &ctx.services, 0).expect("a guild");
        let level = i64::from(ctx.world.get::<FacilityTable>().level[0]);
        let own = level * i64::from(ctx.services.database.config.jobs_per_facility_level);
        assert!(own > 0);
        (sim, guild, own)
    }

    #[test]
    fn a_craft_guild_speaks_for_its_members_not_for_the_states_facility() {
        let (mut sim, guild, own) = a_member();
        let ctx = sim.context_mut();
        let all = jobs_of(ctx, guild);
        let groups = ctx.world.get::<GroupTable>();
        let state = groups.kind.iter().position(|&k| k == KIND_STATE_ENTERPRISE);
        let facilities = ctx.world.get_mut::<FacilityTable>();
        facilities.group[0] = state.unwrap() as i32;
        assert_eq!(jobs_of(ctx, guild), all - own);
    }

    #[test]
    fn the_guild_speaks_for_the_players_facility_while_the_fee_is_paid() {
        let (mut sim, guild, own) = a_member();
        let ctx = sim.context_mut();
        let all = jobs_of(ctx, guild);
        let facilities = ctx.world.get_mut::<FacilityTable>();
        (facilities.owner[0], facilities.group[0]) = (OWNER_PLAYER, -1);
        assert_eq!(jobs_of(ctx, guild), all - own, "no fee");
        let turn = ctx.turn();
        let paid = ctx.world.get_mut::<GuildMembershipTable>();
        paid.extend(guild, turn);
        assert_eq!(jobs_of(ctx, guild), all, "no company is asked for");
    }

    #[test]
    fn a_facility_in_the_hands_of_a_bank_is_no_member() {
        let (mut sim, guild, own) = a_member();
        let ctx = sim.context_mut();
        let all = jobs_of(ctx, guild);
        let facilities = ctx.world.get_mut::<FacilityTable>();
        (facilities.owner[0], facilities.group[0]) = (OWNER_BANK, -1);
        assert_eq!(member_of(&ctx.world, &ctx.services, 0), None);
        assert_eq!(jobs_of(ctx, guild), all - own);
    }

    #[test]
    fn a_closed_facility_speaks_for_nobody() {
        let (mut sim, ..) = a_member();
        let ctx = sim.context_mut();
        assert!(!voices(ctx).is_empty());
        ctx.world.get_mut::<FacilityTable>().level.fill(0);
        assert_eq!(voices(ctx), []);
    }
}
