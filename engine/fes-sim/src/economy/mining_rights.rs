//! Mining rights and quotas (Plan 4m Task 1, spec G2 to G6; section `economy.mining_rights`,
//! version 2). A mine of solith or argen digs only under a right of the nation its node lies in,
//! and never more than its weekly part of the nation's yearly quota.
use super::coinage::CoinageRules;
use super::markets::MarketStore;
use super::metals_math::{mine_share, part_year_share, right_fee, step_quota, weekly_cap};
use super::{read_i32s, read_i64s, write_i32s, write_i64s};
use crate::agents::columns::{read_list, write_col};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::production::job::capacity_output;
use crate::agents::production::lines::Lines;
use crate::agents::production::lines_cache::shared_lines;
use crate::agents::production::seed::SeedSite;
use crate::agents::production::upkeep::dividend_buffer;
use crate::agents::requests::post::economics;
use crate::agents::FacilityTable;
use crate::clock::WEEKS_PER_YEAR;
use crate::context::{Services, SimContext};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{Component, NodeBanks, NodeSpecialties, NodeTable, WorldState};
use crate::SimClock;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, GoodId, IndustryTier, QualityGrade};
use fes_data::database::GameDatabase;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The base goods of the coin metals, by metal index.
pub const METAL_KEYS: [&str; 2] = ["solith", "argen"];
const METALS: usize = METAL_KEYS.len();

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MiningRights {
    // one row per mine that holds or held a right, by facility
    pub facility: Vec<i32>,
    pub nation: Vec<i32>,
    pub metal: Vec<u8>,
    /// The right is valid while turn < expires_turn.
    pub expires_turn: Vec<i32>,
    /// This year's share of the quota, in units of any grade.
    pub share: Vec<i64>,
    /// The weeks the share covers and the week of the year it starts in.
    pub share_weeks: Vec<i32>,
    pub share_from_week: Vec<i32>,
    /// Units dug so far this year; nothing from the end of a year's last week on.
    pub dug: Vec<i64>,
    /// Units dug in the last whole year; a renewal is paid by them.
    pub dug_last_year: Vec<i64>,
    // per nation and metal, index nation * 2 + metal
    pub quota: Vec<i64>,
    /// The quota and the capacity as fixed at the new year; every grant of the year uses them.
    pub open_quota: Vec<i64>,
    pub open_capacity: Vec<i64>,
    /// The mid grade's cell on the capital's market, -1 without one.
    pub capital_cell: Vec<i32>,
    /// The year's weekly prices there, summed, and how many weeks had one.
    pub price_sum: Vec<i64>,
    pub price_weeks: Vec<i32>,
}

/// A nation sold a mine a right, or renewed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MiningRightGranted {
    pub facility: i32,
    pub nation: i32,
    pub metal: u8,
    pub expires_turn: i32,
    pub fee: i64,
}

/// A mine's right ended and was not renewed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MiningRightLapsed {
    pub facility: i32,
    pub nation: i32,
    pub metal: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightRefused {
    NotAMine,
    NoNation,
    /// More than a year of the right is left.
    TooEarly,
    NoFunds,
}

/// What a right for a mine would cost now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RightOffer {
    pub nation: usize,
    pub metal: usize,
    pub fee: i64,
    capacity: i64,
    /// What a whole year of it may dig.
    share: i64,
}

/// Who founds a workshop, and so what it may use and who pays for the right a new mine opens with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Founder {
    /// The group that owns it, -1 for an owner without one. A mine's right is paid from its coins.
    Group(i32),
    /// The nation that sells the right founds the mine: it would pay itself, so no coin moves.
    Nation,
}

impl Default for Founder {
    fn default() -> Self {
        Self::Group(-1)
    }
}

impl Founder {
    pub fn pays(self, fee: i64) -> i64 {
        match self {
            Self::Group(_) => fee,
            Self::Nation => 0,
        }
    }

    /// The owner that `research::may_use` asks for.
    pub fn group(self) -> i32 {
        match self {
            Self::Group(group) => group,
            Self::Nation => -1,
        }
    }
}

impl MiningRights {
    pub fn new(nations: usize) -> Self {
        let keys = nations * METALS;
        Self {
            quota: vec![0; keys],
            open_quota: vec![0; keys],
            open_capacity: vec![0; keys],
            capital_cell: vec![-1; keys],
            price_sum: vec![0; keys],
            price_weeks: vec![0; keys],
            ..Self::default()
        }
    }

    pub fn key(nation: usize, metal: usize) -> usize {
        nation * METALS + metal
    }

    pub fn row(&self, facility: usize) -> Option<usize> {
        self.facility.binary_search(&(facility as i32)).ok()
    }

    pub fn is_valid(&self, row: usize, turn: i32) -> bool {
        turn < self.expires_turn[row]
    }

    fn row_key(&self, row: usize) -> usize {
        Self::key(self.nation[row] as usize, usize::from(self.metal[row]))
    }

    /// The mine's row, made with no right in it when it has none.
    fn row_or_new(&mut self, facility: usize, nation: usize, metal: usize) -> usize {
        let id = facility as i32;
        let row = match self.facility.binary_search(&id) {
            Ok(row) => row,
            Err(row) => {
                self.facility.insert(row, id);
                self.nation.insert(row, 0);
                self.metal.insert(row, 0);
                self.expires_turn.insert(row, 0);
                self.share.insert(row, 0);
                self.share_weeks.insert(row, 0);
                self.share_from_week.insert(row, 0);
                self.dug.insert(row, 0);
                self.dug_last_year.insert(row, 0);
                row
            }
        };
        self.nation[row] = nation as i32;
        self.metal[row] = metal as u8;
        row
    }

    /// The mine as the holder of a right until `expires_turn`.
    #[cfg(test)]
    pub(crate) fn hold_for_test(
        &mut self,
        facility: usize,
        nation: usize,
        metal: usize,
        expires_turn: i32,
    ) {
        let row = self.row_or_new(facility, nation, metal);
        self.expires_turn[row] = expires_turn;
        self.share[row] = 1000;
    }

    pub fn remove_row(&mut self, row: usize) {
        self.facility.remove(row);
        self.nation.remove(row);
        self.metal.remove(row);
        self.expires_turn.remove(row);
        self.share.remove(row);
        self.share_weeks.remove(row);
        self.share_from_week.remove(row);
        self.dug.remove(row);
        self.dug_last_year.remove(row);
    }

    /// Whether every capital's price is read from one of the markets' cells.
    pub(crate) fn valid_cells(&self, cells: usize) -> bool {
        self.capital_cell
            .iter()
            .all(|&cell| usize::try_from(cell).map_or(true, |cell| cell < cells))
    }

    fn valid_rows(&self) -> bool {
        let keys = self.quota.len() as i32;
        self.facility.first().is_none_or(|&f| f >= 0)
            && self.facility.windows(2).all(|w| w[0] < w[1])
            && self.metal.iter().all(|&m| usize::from(m) < METALS)
            && self
                .nation
                .iter()
                .all(|&n| (0..keys / METALS as i32).contains(&n))
            && [&self.share_weeks, &self.share_from_week]
                .iter()
                .all(|col| col.iter().all(|w| (0..=WEEKS_PER_YEAR).contains(w)))
            && [
                &self.share,
                &self.dug,
                &self.dug_last_year,
                &self.quota,
                &self.open_quota,
                &self.open_capacity,
                &self.price_sum,
            ]
            .iter()
            .all(|col| col.iter().all(|&v| v >= 0))
    }
}

/// The coin metal a facility of this type digs; `None` for any other type.
pub fn mined_metal(db: &GameDatabase, def_index: i32) -> Option<usize> {
    let def = &db.facilities[def_index as usize];
    if def.tier != IndustryTier::Primary {
        return None;
    }
    db.recipes[def.method(db.era()).recipe]
        .outputs
        .iter()
        .find_map(|line| {
            let key = &db.good(line.good).base_key;
            METAL_KEYS.iter().position(|metal| metal == key)
        })
}

/// The metal an open mine digs. A closed facility (level 0) is no mine.
fn metal_of(world: &WorldState, db: &GameDatabase, facility: usize) -> Option<usize> {
    let facilities = world.get::<FacilityTable>();
    if *facilities.level.get(facility)? == 0 {
        return None;
    }
    mined_metal(db, facilities.def_index[facility])
}

/// Every open mine of a coin metal, by facility index, and its metal.
fn mines(world: &WorldState, db: &GameDatabase) -> Vec<(usize, usize)> {
    let by_def: Vec<Option<usize>> = (0..db.facilities.len() as i32)
        .map(|def| mined_metal(db, def))
        .collect();
    let facilities = world.get::<FacilityTable>();
    (0..facilities.count())
        .filter(|&f| facilities.level[f] > 0)
        .filter_map(|f| Some((f, by_def[facilities.def_index[f] as usize]?)))
        .collect()
}

fn nation_at(services: &Services, node: i32) -> Option<usize> {
    let nation = services
        .get::<NodeBanks>()
        .nation_of(services.get::<NodeTable>(), node);
    usize::try_from(nation).ok()
}

/// G4: the recipe's output at the mine's level and expansion, aids present, no variance, times the
/// specialty multiplier of its site, times 52; units of any grade.
pub fn yearly_capacity(world: &WorldState, services: &Services, facility: usize) -> i64 {
    site_capacity(services, SeedSite::standing(world, facility))
}

/// The share of its capacity by the method of `era` that workshop `f` may use a week under its
/// right as it stands: all of it for what mines no coin metal, nothing for a mine without a right
/// (era change M2).
pub(crate) fn right_covers(world: &WorldState, services: &Services, f: usize, era: u8) -> Fx {
    if metal_of(world, &services.database, f).is_none() {
        return Fx::ONE;
    }
    let (rights, turn) = (world.get::<MiningRights>(), world.get::<SimClock>().turn);
    let Some(row) = rights.row(f).filter(|&row| rights.is_valid(row, turn)) else {
        return Fx::ZERO;
    };
    let site = SeedSite {
        method: era,
        ..SeedSite::standing(world, f)
    };
    let yearly = site_capacity(services, site) * i64::from(rights.share_weeks[row]);
    let allowed = rights.share[row] * i64::from(WEEKS_PER_YEAR);
    Fx::min(Fx::ONE, Fx::from_ratio(allowed, yearly))
}

fn site_capacity(services: &Services, site: SeedSite) -> i64 {
    let db = &services.database;
    let bonus = db.config.facility_expansion_bonus.raw();
    let output = capacity_output(site.efficiency.raw(), site.level, bonus);
    let specialties = services.get::<NodeSpecialties>();
    let week: i64 = site
        .recipe(db)
        .outputs
        .iter()
        .map(|line| {
            let units = Fx::mul_int_raw(i64::from(line.quantity), output.raw());
            if specialties.is_specialty(site.node, line.good.base_index()) {
                db.config.specialty_output_multiplier.mul_int(units)
            } else {
                units
            }
        })
        .sum();
    week.max(0) * i64::from(WEEKS_PER_YEAR)
}

/// World start: a free right for every solith and argen mine inside a nation, and the first quotas.
pub fn set_up_rights(world: &mut WorldState, services: &Services) {
    let nodes = services.get::<NodeTable>();
    let banks = services.get::<NodeBanks>();
    let markets = world.get::<MarketStore>();
    let mut rights = MiningRights::new(banks.nation_count(nodes) as usize);
    for nation in 0..banks.nation_count(nodes) {
        let capital = nodes.core[banks.nation_node(nodes, nation) as usize] as usize;
        for (metal, key) in METAL_KEYS.iter().enumerate() {
            let cell = services
                .database
                .try_get_good(key, QualityGrade::Mid)
                .and_then(|GoodId(good)| markets.try_find_cell(capital, good));
            rights.capital_cell[MiningRights::key(nation as usize, metal)] =
                cell.map_or(-1, |c| c as i32);
        }
    }
    let term = services.database.config.mining_right_years * WEEKS_PER_YEAR;
    let node = &world.get::<FacilityTable>().node;
    for (facility, metal) in mines(world, &services.database) {
        if let Some(nation) = nation_at(services, node[facility]) {
            let row = rights.row_or_new(facility, nation, metal);
            rights.expires_turn[row] = term;
        }
    }
    *world.get_mut::<MiningRights>() = rights;
    open_year(world, services);
}

/// G4, G5: the year's quotas, and each valid right's share of them.
fn open_year(world: &mut WorldState, services: &Services) {
    let config = &services.database.config;
    let par = CoinageRules::of(config).par;
    let turn = world.get::<SimClock>().turn;
    let mut rights = std::mem::take(world.get_mut::<MiningRights>());
    rights.share.fill(0);
    rights.share_weeks.fill(WEEKS_PER_YEAR);
    rights.share_from_week.fill(0);
    let mut rows = vec![Vec::new(); rights.quota.len()];
    for row in (0..rights.facility.len()).filter(|&row| rights.is_valid(row, turn)) {
        rows[rights.row_key(row)].push(row);
    }
    for (key, rows) in rows.iter().enumerate() {
        let capacities: Vec<i64> = rows
            .iter()
            .map(|&row| yearly_capacity(world, services, rights.facility[row] as usize))
            .collect();
        let capacity: i64 = capacities.iter().sum();
        // A nation whose last year opened with no mine has its first quota now.
        let quota = if rights.open_capacity[key] == 0 {
            capacity
        } else {
            step_quota(
                rights.quota[key],
                capacity,
                rights.price_sum[key],
                i64::from(rights.price_weeks[key]),
                par[key % METALS],
                config.mining_quota_step_permille,
                config.mining_quota_low_permille,
                config.mining_quota_min_permille,
            )
        };
        rights.quota[key] = quota;
        rights.open_quota[key] = quota;
        rights.open_capacity[key] = capacity;
        for (&row, share) in rows.iter().zip(mine_share(quota, &capacities)) {
            rights.share[row] = share;
        }
    }
    rights.price_sum.fill(0);
    rights.price_weeks.fill(0);
    *world.get_mut::<MiningRights>() = rights;
}

/// `None` for a facility that digs no coin metal, `Some(0)` without a valid right, else this
/// week's cap. Read before the mine digs: it digs once a week.
pub fn allowed_this_week(world: &WorldState, services: &Services, facility: usize) -> Option<i64> {
    metal_of(world, &services.database, facility)?;
    let clock = world.get::<SimClock>();
    let rights = world.get::<MiningRights>();
    let row = rights
        .row(facility)
        .filter(|&row| rights.is_valid(row, clock.turn));
    Some(row.map_or(0, |row| {
        weekly_cap(
            rights.share[row],
            i64::from(rights.share_weeks[row]),
            i64::from(clock.week() - rights.share_from_week[row]),
        )
    }))
}

/// `allowed_this_week` of every coin-metal mine, by facility.
pub(crate) fn weekly_allowances(world: &WorldState, services: &Services) -> BTreeMap<usize, i64> {
    mines(world, &services.database)
        .into_iter()
        .filter_map(|(f, _)| Some((f, allowed_this_week(world, services, f)?)))
        .collect()
}

/// Adds to what the mine dug this year; every grade counts, a count below nothing is none.
pub fn record_dug(world: &mut WorldState, facility: usize, units: i64) {
    let rights = world.get_mut::<MiningRights>();
    if let Some(row) = rights.row(facility) {
        rights.dug[row] += units.max(0);
    }
}

fn owner_account(world: &WorldState, services: &Services, facility: usize) -> Account {
    let facilities = world.get::<FacilityTable>();
    if facilities.owner[facility] == OWNER_PLAYER {
        let node = facilities.node[facility] as usize;
        Account::Player(services.get::<NodeTable>().continent[node])
    } else {
        Account::Facility(facility as i32)
    }
}

/// The mine's next right: a renewal at the fee of what it dug in the last whole year (user rule
/// 2026-12-27), a mine that never held a right for this metal at the fee of a first one.
fn quote(
    world: &WorldState,
    services: &Services,
    facility: usize,
) -> Result<RightOffer, RightRefused> {
    let mut offer = quote_first(world, services, facility)?;
    let rights = world.get::<MiningRights>();
    if let Some(row) = rights.row_for(facility, offer.metal) {
        offer.fee = fee_of(services, offer.metal, rights.dug_last_year[row]);
    }
    Ok(offer)
}

/// The first right of a mine that stands.
fn quote_first(
    world: &WorldState,
    services: &Services,
    facility: usize,
) -> Result<RightOffer, RightRefused> {
    metal_of(world, &services.database, facility).ok_or(RightRefused::NotAMine)?;
    quote_site(world, services, SeedSite::standing(world, facility))
}

/// G3: the fee for a year in which `units` of the metal are dug.
fn fee_of(services: &Services, metal: usize, units: i64) -> i64 {
    let config = &services.database.config;
    right_fee(
        units,
        CoinageRules::of(config).par[metal],
        config.mint_preempt_permille,
        config.mining_right_fee_permille,
    )
}

/// The first right of a mine at `site`: its fee is counted on the share of a whole year at this
/// year's ratio of quota to capacity.
fn quote_site(
    world: &WorldState,
    services: &Services,
    site: SeedSite,
) -> Result<RightOffer, RightRefused> {
    let metal = mined_metal(&services.database, site.def).ok_or(RightRefused::NotAMine)?;
    let nation = nation_at(services, site.node).ok_or(RightRefused::NoNation)?;
    let rights = world.get::<MiningRights>();
    let capacity = site_capacity(services, site);
    let key = MiningRights::key(nation, metal);
    let share = part_year_share(
        capacity,
        rights.open_quota[key],
        rights.open_capacity[key],
        i64::from(WEEKS_PER_YEAR),
    );
    Ok(RightOffer {
        nation,
        metal,
        fee: fee_of(services, metal, share),
        capacity,
        share,
    })
}

/// What `site` pays for the right it opens with: nothing for a type that digs no coin metal, `None`
/// where no nation sells one or none of the quota is left to it (user rule 2026-12-26).
pub(crate) fn first_fee(world: &WorldState, services: &Services, site: SeedSite) -> Option<i64> {
    match quote_site(world, services, site) {
        Err(RightRefused::NotAMine) => Some(0),
        Ok(offer) if offer.share > 0 => Some(offer.fee),
        _ => None,
    }
}

impl RightOffer {
    /// The offer, if the mine's owner holds its fee. A fee of nothing needs no coins: a cash below
    /// nothing (a loaded save) does not stop it.
    fn if_affordable(
        self,
        world: &WorldState,
        services: &Services,
        facility: usize,
    ) -> Result<Self, RightRefused> {
        let payer = owner_account(world, services, facility);
        if self.fee > 0 && payer.spendable(world).unwrap_or(0) < self.fee {
            return Err(RightRefused::NoFunds);
        }
        Ok(self)
    }
}

/// What a right, or its renewal, costs the mine's owner now, if it can be bought.
pub fn offer(
    world: &WorldState,
    services: &Services,
    facility: usize,
) -> Result<RightOffer, RightRefused> {
    let quoted = quote(world, services, facility)?;
    let turn = world.get::<SimClock>().turn;
    let rights = world.get::<MiningRights>();
    let ends = rights.row(facility).map(|row| rights.expires_turn[row]);
    if ends.is_some_and(|end| end - turn > WEEKS_PER_YEAR) {
        return Err(RightRefused::TooEarly);
    }
    quoted.if_affordable(world, services, facility)
}

/// What a mine keeps back from its dividends for its next right.
#[derive(Clone, Copy, Default)]
pub(crate) struct FeeSaving {
    /// On top of its dividend buffer.
    pub part: i64,
    /// The cash a dividend leaves at least: all that the renewal asks in the right's last year.
    pub floor: i64,
}

/// What each mine that holds or held a right keeps of its next fee: the part that the passed
/// weeks of the running term make. After a lapse that is the whole fee; a right renewed ahead
/// saves nothing until its new term starts. The fee is the larger of the last year's and of this
/// year's so far, its last week included: the renewal may fall in either year.
pub(crate) fn fee_savings(ctx: &mut SimContext) -> BTreeMap<usize, FeeSaving> {
    let term = ctx.services.database.config.mining_right_years * WEEKS_PER_YEAR;
    let turn = ctx.turn();
    let rights = ctx.world.get::<MiningRights>();
    let held = |(&facility, &end): (&i32, &i32)| (facility as usize, end - turn);
    let held: Vec<_> = rights
        .facility
        .iter()
        .zip(&rights.expires_turn)
        .map(held)
        .collect();
    let mut lines = None;
    let mut savings = BTreeMap::new();
    for (facility, left) in held {
        let Ok(RightOffer { metal, fee, .. }) = quote(&ctx.world, &ctx.services, facility) else {
            continue;
        };
        let rights = ctx.world.get::<MiningRights>();
        let row = rights.row_for(facility, metal);
        let this_year = row.map_or(0, |row| rights.dug[row]);
        let fee = fee.max(fee_of(&ctx.services, metal, this_year));
        let passed = (term - left).clamp(0, term);
        let part = (i128::from(fee) * i128::from(passed) / i128::from(term)) as i64;
        let floor = if (1..=WEEKS_PER_YEAR).contains(&left) {
            early_renewal_cash(ctx, facility, fee, &mut lines)
        } else {
            0
        };
        savings.insert(facility, FeeSaving { part, floor });
    }
    savings
}

/// G3: buys or renews the mine's right; its owner pays the nation's wallet.
pub fn grant(
    world: &mut WorldState,
    services: &Services,
    facility: usize,
) -> Result<MiningRightGranted, RightRefused> {
    let offer = offer(world, services, facility)?;
    let turn = world.get::<SimClock>().turn;
    Ok(sell(world, services, facility, offer, turn))
}

/// The right a mine opens with, for a whole term from `opens`, the first turn it works in. What it
/// held as a mine of another metal ends with the sale; a refusal changes nothing.
pub(crate) fn grant_first(
    world: &mut WorldState,
    services: &Services,
    facility: usize,
    opens: i32,
    founder: Founder,
) -> Result<MiningRightGranted, RightRefused> {
    let mut offer = quote_first(world, services, facility)?;
    offer.fee = founder.pays(offer.fee);
    let offer = offer.if_affordable(world, services, facility)?;
    let rights = world.get_mut::<MiningRights>();
    if let Some(row) = rights.row(facility) {
        rights.remove_row(row);
    }
    Ok(sell(world, services, facility, offer, opens))
}

/// Sells what was offered now, for a term from the turn `first` or from the end of the last one.
fn sell(
    world: &mut WorldState,
    services: &Services,
    facility: usize,
    offer: RightOffer,
    first: i32,
) -> MiningRightGranted {
    let RightOffer {
        nation,
        metal,
        fee,
        capacity,
        ..
    } = offer;
    let payer = owner_account(world, services, facility);
    let payee = Account::BankReserve(nation as i32);
    let paid = transfer(world, payer, payee, fee, TransferKind::MiningRight);
    assert_eq!(paid, fee, "a right's fee is paid whole");
    let term = services.database.config.mining_right_years * WEEKS_PER_YEAR;
    let rights = world.get_mut::<MiningRights>();
    let held = rights.row(facility);
    let expires_turn = match held.filter(|&row| first <= rights.expires_turn[row]) {
        // Renewed up to the week it ends in: no week is lost and the share runs on.
        Some(row) => {
            rights.expires_turn[row] += term;
            rights.expires_turn[row]
        }
        None => {
            let row = rights.row_or_new(facility, nation, metal);
            rights.expires_turn[row] = first + term;
            // A right from a new year's first week gets its share with all the others; the world's
            // first year is open from the start.
            let week = first % WEEKS_PER_YEAR;
            if week > 0 || first == 0 {
                rights.start_part_year(row, capacity, week);
            }
            first + term
        }
    };
    MiningRightGranted {
        facility: facility as i32,
        nation: nation as i32,
        metal: metal as u8,
        expires_turn,
        fee,
    }
}

impl MiningRights {
    /// The mine's row while it is one for `metal`: the counts of another metal are not its own.
    fn row_for(&self, facility: usize, metal: usize) -> Option<usize> {
        let row = self.row(facility)?;
        (usize::from(self.metal[row]) == metal).then_some(row)
    }

    /// What was dug in the year that ended is last year's count; the new year starts at nothing.
    fn close_year(&mut self) {
        self.dug_last_year.clone_from(&self.dug);
        self.dug.fill(0);
    }

    /// A version 1 section has no count of the last year. Its mines pay on their share, as they did,
    /// until its year turns; a save from between two years still holds the ended year's count.
    pub(crate) fn count_older_year(&mut self, clock: &SimClock) {
        if self.dug_last_year.len() == self.facility.len() {
            return;
        }
        if clock.is_new_year() && clock.turn > 0 {
            self.close_year();
        } else {
            self.dug_last_year.clone_from(&self.share);
        }
    }

    /// G5: the share of a right granted in `week`, spread over the weeks left. It takes the place of
    /// the share that a right lapsed this year had in the quota.
    fn start_part_year(&mut self, row: usize, capacity: i64, week: i32) {
        let key = self.row_key(row);
        let weeks = WEEKS_PER_YEAR - week;
        self.quota[key] -= self.share[row];
        self.share[row] = part_year_share(
            capacity,
            self.open_quota[key],
            self.open_capacity[key],
            i64::from(weeks),
        );
        self.share_weeks[row] = weeks;
        self.share_from_week[row] = week;
        self.quota[key] += self.share[row];
    }

    /// One week of the capital's price of each metal; a week without a price is not counted.
    fn sample_prices(&mut self, markets: &MarketStore) {
        for key in 0..self.capital_cell.len() {
            let Ok(cell) = usize::try_from(self.capital_cell[key]) else {
                continue;
            };
            let price = i64::from(markets.price[cell]);
            if price > 0 {
                self.price_sum[key] += price;
                self.price_weeks[key] += 1;
            }
        }
    }
}

/// The end of a year's last week, after its statistics have read what was dug: whoever asks from now
/// on, a command or a preview before the new year's first week too, is asked by the year that ended.
pub fn close_year(ctx: &mut SimContext) {
    if ctx.clock().week() != WEEKS_PER_YEAR - 1 {
        return;
    }
    if let Some(rights) = ctx.world.try_get_mut::<MiningRights>() {
        rights.close_year();
    }
}

/// `economy.mining_rights`, right before production: drops the rows of mines that are gone, sells
/// and renews the rights of NPC mines, opens the year's quotas and samples the metals' prices.
pub struct MiningRightsSystem;

impl System for MiningRightsSystem {
    fn id(&self) -> &'static str {
        "economy.mining_rights"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Production
    }

    fn order(&self) -> i32 {
        sim_order::EARLY
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        drop_gone_mines(ctx);
        let mut lines = None;
        for (facility, _) in mines(&ctx.world, &ctx.services.database) {
            renew_or_lapse(ctx, facility, &mut lines);
        }
        #[cfg(feature = "testing")]
        if let Some(lines) = lines {
            let fresh = crate::agents::production::lines_of(ctx);
            assert_eq!(*lines, fresh, "a sale of rights changes no line");
        }
        let SimContext {
            world, services, ..
        } = ctx;
        let clock = world.get::<SimClock>();
        if clock.is_new_year() && clock.turn > 0 {
            open_year(world, services);
        }
        let (rights, markets) = world.get2_mut::<MiningRights, MarketStore>();
        rights.sample_prices(markets);
        Ok(())
    }
}

/// A mine that closed or changed its use keeps no right; its part of the quota is dug by no one.
fn drop_gone_mines(ctx: &mut SimContext) {
    let db = &ctx.services.database;
    let world = &ctx.world;
    let rights = world.get::<MiningRights>();
    let gone: Vec<usize> = (0..rights.facility.len())
        .filter(|&row| {
            metal_of(world, db, rights.facility[row] as usize)
                != Some(usize::from(rights.metal[row]))
        })
        .collect();
    let rights = ctx.world.get_mut::<MiningRights>();
    for row in gone.into_iter().rev() {
        rights.remove_row(row);
    }
}

/// What a mine holds to renew before its right ends: the fee, and its dividend buffer at the costs
/// of a full week. `lines` is filled by the first mine that asks: a sale moves only coins and
/// rights, so it holds for the whole pass.
fn early_renewal_cash(
    ctx: &mut SimContext,
    facility: usize,
    fee: i64,
    lines: &mut Option<Arc<Lines>>,
) -> i64 {
    let lines = lines.get_or_insert_with(|| shared_lines(ctx));
    let (world, db) = (&ctx.world, &ctx.services.database);
    let (facilities, markets) = (world.get::<FacilityTable>(), world.get::<MarketStore>());
    let week = economics(db, facilities, markets, lines, facility);
    fee.saturating_add(dividend_buffer(&db.config, week.upkeep + week.inputs))
}

fn can_spare_fee(ctx: &mut SimContext, facility: usize, lines: &mut Option<Arc<Lines>>) -> bool {
    offer(&ctx.world, &ctx.services, facility).is_ok_and(|offer| {
        let asked = early_renewal_cash(ctx, facility, offer.fee, lines);
        ctx.world.get::<FacilityTable>().cash[facility] >= asked
    })
}

/// An NPC mine buys the next right in the last year of the one it has when it can spare the fee,
/// and at its end, or without one, when it can pay; the player uses `BuyMiningRight`.
fn renew_or_lapse(ctx: &mut SimContext, facility: usize, lines: &mut Option<Arc<Lines>>) {
    let npc = ctx.world.get::<FacilityTable>().owner[facility] != OWNER_PLAYER;
    let turn = ctx.world.get::<SimClock>().turn;
    let rights = ctx.world.get::<MiningRights>();
    let left = rights
        .row(facility)
        .map_or(0, |row| rights.expires_turn[row] - turn);
    if left > WEEKS_PER_YEAR || left > 0 && !(npc && can_spare_fee(ctx, facility, lines)) {
        return;
    }
    let SimContext {
        world,
        services,
        events,
        ..
    } = ctx;
    let rights = world.get::<MiningRights>();
    let ends_now = rights
        .row(facility)
        .filter(|&row| rights.expires_turn[row] == turn);
    let lapsed = ends_now.map(|row| MiningRightLapsed {
        facility: facility as i32,
        nation: rights.nation[row],
        metal: rights.metal[row],
    });
    let granted = npc.then(|| grant(world, services, facility).ok()).flatten();
    if let Some(granted) = granted {
        events.publish(granted);
    } else if let Some(lapsed) = lapsed {
        events.publish(lapsed);
    }
}

impl Component for MiningRights {
    fn key(&self) -> &'static str {
        "economy.mining_rights"
    }

    fn version(&self) -> i32 {
        2
    }

    fn reads_version(&self, version: i32) -> bool {
        (1..=2).contains(&version)
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.facility);
        write_col(w, &self.nation);
        write_col(w, &self.metal);
        write_col(w, &self.expires_turn);
        write_col(w, &self.share);
        write_col(w, &self.share_weeks);
        write_col(w, &self.share_from_week);
        write_col(w, &self.dug);
        write_i64s(w, &self.quota);
        write_i64s(w, &self.open_quota);
        write_i64s(w, &self.open_capacity);
        write_i32s(w, &self.capital_cell);
        write_i64s(w, &self.price_sum);
        write_i32s(w, &self.price_weeks);
        write_col(w, &self.dug_last_year);
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        if !self.reads_version(version) {
            return Err(IoError::InvalidLength);
        }
        read_list(r, &mut self.facility)?;
        read_list(r, &mut self.nation)?;
        read_list(r, &mut self.metal)?;
        read_list(r, &mut self.expires_turn)?;
        read_list(r, &mut self.share)?;
        read_list(r, &mut self.share_weeks)?;
        read_list(r, &mut self.share_from_week)?;
        read_list(r, &mut self.dug)?;
        let lengths = [
            self.nation.len(),
            self.metal.len(),
            self.expires_turn.len(),
            self.share.len(),
            self.share_weeks.len(),
            self.share_from_week.len(),
            self.dug.len(),
        ];
        if lengths.iter().any(|&n| n != self.facility.len()) {
            return Err(IoError::InvalidLength);
        }
        read_i64s(r, &mut self.quota)?;
        read_i64s(r, &mut self.open_quota)?;
        read_i64s(r, &mut self.open_capacity)?;
        read_i32s(r, &mut self.capital_cell)?;
        read_i64s(r, &mut self.price_sum)?;
        read_i32s(r, &mut self.price_weeks)?;
        if version >= 2 {
            read_list(r, &mut self.dug_last_year)?;
        } else {
            // `count_older_year` fills it once the clock is read.
            self.dug_last_year.clear();
        }
        let counted = version < 2 || self.dug_last_year.len() == self.facility.len();
        if counted && self.valid_rows() {
            Ok(())
        } else {
            Err(IoError::InvalidLength)
        }
    }
}

impl MiningRights {
    pub(crate) fn referred_facilities(&self, used: &mut [bool], turn: i32) {
        let Self {
            facility,
            nation: _,
            metal: _,
            expires_turn: _,
            share: _,
            share_weeks: _,
            share_from_week: _,
            dug: _,
            dug_last_year: _,
            quota: _,
            open_quota: _,
            open_capacity: _,
            capital_cell: _,
            price_sum: _,
            price_weeks: _,
        } = self;
        for (r, &f) in facility.iter().enumerate() {
            if self.is_valid(r, turn) {
                crate::agents::facilities::rows::mark(used, f);
            }
        }
    }
    pub(crate) fn clear_facility(&mut self, f: usize) {
        if let Some(r) = self.row(f) {
            self.remove_row(r);
        }
    }
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn facility_dump(&self, f: usize) -> String {
        format!(
            "{:?}",
            self.row(f).map(|i| (
                self.nation[i],
                self.metal[i],
                self.expires_turn[i],
                self.share[i],
                self.share_weeks[i],
                self.share_from_week[i],
                self.dug[i],
                self.dug_last_year[i]
            ))
        )
    }
}
