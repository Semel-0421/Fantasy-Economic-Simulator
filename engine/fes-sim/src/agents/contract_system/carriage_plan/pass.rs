//! What annual signing records instead of rescanning: where rows stand (fixed for the year's
//! signing) and, per signing pass, which rows are free, booked or busy. A signing changes the
//! contract table, so `SigningRows::book` brings the pass record up to date after each one.
use super::{
    aggregate_own_rows, blocked_row, open_carriage_rows, party_group, payroll_employer,
    prospective_room, self_carriage_bookings, self_option, AgentTable, CarrierOption,
    CompanyCalendar, FreightAsk, FreshCosts, Lane, MerchantTraitTable, OutsideCosts, RowFacts,
    Standing, MODE_AUTOMATED,
};
use crate::agents::PolicyState;
use crate::probe::Counter;
use crate::world::{NodeBanks, NodeTable};
use crate::SimContext;
use fes_core::{det::det_hash, DetRandom, QualityGrade};
use std::collections::{BTreeMap, BTreeSet};

/// The answers of the per-row scans, valid until a contract is signed (`book`).
pub(in crate::agents::contract_system) struct SigningPass {
    by_turn: i32,
    /// By agent row: its payroll employer when the row can be offered a load.
    employer: Vec<Option<i32>>,
    /// By employer: its rows that can be offered a load, in row order.
    members: BTreeMap<i32, Vec<i32>>,
    self_booked: BTreeSet<i32>,
    open_carriage: BTreeSet<i32>,
    own_held: BTreeSet<i32>,
    capacity_raw: Vec<i64>,
}

impl SigningPass {
    pub(super) fn new(ctx: &SimContext, by_turn: i32) -> Self {
        let agents = ctx.world.get::<AgentTable>();
        let self_booked: BTreeSet<i32> = self_carriage_bookings(ctx, by_turn).collect();
        let mut employer = vec![None; agents.count()];
        let mut members = BTreeMap::<i32, Vec<i32>>::new();
        for (at, slot) in employer.iter_mut().enumerate() {
            let row = at as i32;
            if agents.mode[at] != MODE_AUTOMATED
                || self_booked.contains(&row)
                || blocked_row(ctx, row)
            {
                continue;
            }
            *slot = payroll_employer(&ctx.world, row);
            if let Some(group) = *slot {
                members.entry(group).or_default().push(row);
            }
        }
        let pass = Self {
            by_turn,
            employer,
            members,
            self_booked,
            open_carriage: open_carriage_rows(ctx).collect(),
            own_held: aggregate_own_rows(ctx, by_turn).collect(),
            capacity_raw: MerchantTraitTable::new(&ctx.services.database.config).capacity_raw,
        };
        #[cfg(feature = "testing")]
        pass.check(ctx);
        pass
    }

    pub(in crate::agents::contract_system) fn by_turn(&self) -> i32 {
        self.by_turn
    }

    /// `row` is tied to a contract from now on. Whether a company loses it by that.
    fn book(&mut self, row: i32) -> bool {
        self.self_booked.insert(row);
        let Some(group) = self.employer[row as usize].take() else {
            return false;
        };
        let members = self.members.get_mut(&group).expect("an employer's rows");
        members.retain(|&member| member != row);
        if members.is_empty() {
            self.members.remove(&group);
        }
        true
    }

    pub(super) fn members(&self, employer: i32) -> &[i32] {
        self.members.get(&employer).map_or(&[], Vec::as_slice)
    }

    #[cfg(any(test, feature = "testing"))]
    fn available(&self, rows: &[i32]) -> Vec<(i32, i32)> {
        let employed = |&row: &i32| self.employer[row as usize].map(|group| (row, group));
        rows.iter().filter_map(employed).collect()
    }

    /// Every recorded answer against the live scan it stands for, over all rows.
    #[cfg(feature = "testing")]
    fn check(&self, ctx: &SimContext) {
        use super::{available_rows, company_rows, Live};
        let count = ctx.world.get::<AgentTable>().count();
        assert_eq!(self.employer.len(), count, "signing pass rows");
        let mut employers = BTreeSet::new();
        for row in 0..count as i32 {
            let live = available_rows(ctx, self.by_turn, std::iter::once(row));
            assert_eq!(self.available(&[row]), live, "available row {row}");
            employers.extend(payroll_employer(&ctx.world, row));
            for (name, mine, live) in [
                (
                    "booked",
                    self.self_booked(ctx, row, self.by_turn),
                    Live.self_booked(ctx, row, self.by_turn),
                ),
                (
                    "open",
                    self.open_carriage(ctx, row),
                    Live.open_carriage(ctx, row),
                ),
                (
                    "own",
                    self.own_available(ctx, row, self.by_turn),
                    Live.own_available(ctx, row, self.by_turn),
                ),
            ] {
                assert_eq!(mine, live, "signing pass {name} row {row}");
            }
        }
        for (id, &factor) in self.capacity_raw.iter().enumerate() {
            assert_eq!(
                factor,
                Live.capacity_factor(ctx, id),
                "capacity factor {id}"
            );
        }
        assert!(self.members.keys().all(|group| employers.contains(group)));
        for group in employers {
            let live = company_rows(ctx, group, self.by_turn);
            assert_eq!(self.members(group), live, "members of {group}");
        }
    }
}

impl RowFacts for SigningPass {
    fn self_booked(&self, _ctx: &SimContext, row: i32, turn: i32) -> bool {
        debug_assert_eq!(turn, self.by_turn);
        self.self_booked.contains(&row)
    }

    fn open_carriage(&self, _ctx: &SimContext, row: i32) -> bool {
        self.open_carriage.contains(&row)
    }

    fn own_available(&self, _ctx: &SimContext, row: i32, turn: i32) -> bool {
        debug_assert_eq!(turn, self.by_turn);
        !self.own_held.contains(&row)
    }

    fn capacity_factor(&self, _ctx: &SimContext, trait_id: usize) -> i64 {
        self.capacity_raw[trait_id]
    }
}

/// Positions cannot change during annual signing: rows stay in scan order by the source they
/// stand at, and the pass record answers what a signing can change.
pub(in crate::agents::contract_system) struct SigningRows {
    by_turn: i32,
    sources: Standing,
    /// By agent row: whether it holds a merchant licence (a fixed draw per row and seed).
    licensed: Vec<bool>,
    pass: SigningPass,
}

impl SigningRows {
    pub(in crate::agents::contract_system) fn new(ctx: &SimContext, by_turn: i32) -> Self {
        let count = ctx.world.get::<AgentTable>().count();
        let pass = ctx
            .world
            .probe()
            .time("contracts/signing_pass", || SigningPass::new(ctx, by_turn));
        let stream = det_hash::of("agents.licenses.merchants");
        let permille = ctx.services.database.config.licensed_merchant_permille;
        let draw =
            |row| DetRandom::for_key(ctx.seed(), 0, stream, row, 0).chance_permille(permille);
        Self {
            by_turn,
            sources: Standing::new(ctx, by_turn),
            licensed: (0..count as i32).map(draw).collect(),
            pass,
        }
    }

    /// `licensed_for_load` for every row on `lane`: whether either end licenses the good.
    fn needs_licence(ctx: &SimContext, lane: Lane) -> bool {
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let policy = ctx.world.get::<PolicyState>();
        let goods = ctx.services.database.base_good_count();
        [lane.origin, lane.destination].into_iter().any(|node| {
            let nation = banks.nation_of(nodes, node);
            let index = usize::try_from(nation).unwrap_or(policy.nation_count);
            policy.licensed[index * goods + lane.good as usize / QualityGrade::COUNT] != 0
        })
    }

    /// Records the contract just signed and the row it is tied to, all that a signing changes
    /// here. Whether a company loses the row by that.
    pub(in crate::agents::contract_system) fn book(
        &mut self,
        ctx: &SimContext,
        booked: Option<i32>,
    ) -> bool {
        let lost = booked.is_some_and(|row| self.pass.book(row));
        #[cfg(feature = "testing")]
        self.pass.check(ctx);
        #[cfg(not(feature = "testing"))]
        let _ = ctx;
        lost
    }

    pub(in crate::agents::contract_system) fn pass(&self) -> &SigningPass {
        &self.pass
    }

    fn source(&self, source: i32) -> &[i32] {
        self.sources.at(source)
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn rows(&self, ctx: &SimContext, source: i32) -> Vec<(i32, i32)> {
        let rows = self.pass.available(self.source(source));
        #[cfg(feature = "testing")]
        assert_eq!(rows, self.live_rows(ctx, source), "rows at {source}");
        #[cfg(not(feature = "testing"))]
        let _ = ctx;
        rows
    }

    #[cfg(feature = "testing")]
    fn live_rows(&self, ctx: &SimContext, source: i32) -> Vec<(i32, i32)> {
        super::available_rows(ctx, self.by_turn, self.source(source).iter().copied())
    }

    /// The direct computation the lazy answers are checked against: every option, priced.
    #[cfg(feature = "testing")]
    pub(in crate::agents::contract_system) fn options(
        &self,
        ctx: &SimContext,
        party: i32,
        lane: Lane,
    ) -> Vec<CarrierOption> {
        let rows = self.live_rows(ctx, lane.origin);
        super::price_options(ctx, party, None, lane, self.by_turn, rows, None)
    }

    /// A merchant party's own vehicle (R-46), the only own option it has.
    pub(in crate::agents::contract_system) fn own_option(
        &self,
        ctx: &SimContext,
        party: i32,
        lane: Lane,
    ) -> Option<CarrierOption> {
        self_option(ctx, &self.pass, !party, false, lane, self.by_turn)
    }

    /// The lowest freight an outside row with room for the weekly load asks, and the lowest one of
    /// them comes down to: signing ties none of them to the contract. Freight comes from the run's
    /// quotes (`OutsideCosts`), priced on first need.
    pub(in crate::agents::contract_system) fn outside(
        &self,
        ctx: &SimContext,
        calendar: &CompanyCalendar,
        (party, lane): (i32, Lane),
        (costs, fresh): (&OutsideCosts, &mut FreshCosts),
    ) -> Option<FreightAsk> {
        #[cfg(feature = "testing")]
        assert_eq!(
            calendar.returns,
            super::company_returns(ctx),
            "company returns"
        );
        let own_group = party_group(ctx, party);
        let returning = |row: &i32| {
            let booking = calendar.returns.get(row);
            booking.is_some_and(|booking| booking.until > self.by_turn)
        };
        let needs_licence = Self::needs_licence(ctx, lane);
        let holds_licence = |row: i32| {
            let held = !needs_licence || self.licensed[row as usize];
            #[cfg(feature = "testing")]
            assert_eq!(
                held,
                super::licensed(ctx, row, super::account(party), lane),
                "licence of row {row}"
            );
            held
        };
        #[cfg(feature = "testing")]
        let _ = self.rows(ctx, lane.origin);
        let employed = |&row: &i32| Some((row, self.pass.employer[row as usize]?));
        let source = self.source(lane.origin);
        ctx.world
            .probe()
            .count(Counter::ContractOutsideRowsScreened, source.len() as u64);
        source
            .iter()
            .filter_map(employed)
            .filter(|&(row, group)| {
                Some(group) != own_group
                    && !returning(&row)
                    && holds_licence(row)
                    && prospective_room(ctx, &self.pass, row, lane.good) >= lane.units
            })
            .filter_map(|(row, _)| costs.cost(fresh, ctx, row, party, lane))
            .reduce(FreightAsk::beside)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{prospective_room, CompanyCalendar, FreightAsk, Lane, Live};
    use super::SigningRows;
    use crate::agents::dispositions::Dispositions;
    use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
    use crate::agents::groups::{GroupTable, KIND_CARRIER, KIND_TRADING_COMPANY};
    use crate::agents::merchants::AgentTable;
    use crate::world::NodeTable;
    use crate::SimulationBuilder;
    use fes_core::testing::flat_free_data_dir;
    use fes_data::FileDataSource;

    #[test]
    fn the_lazy_outside_price_is_the_lowest_of_the_options_with_room() {
        let source = FileDataSource::new(flat_free_data_dir());
        let mut sim = SimulationBuilder::from_data(&source, 1)
            .and_then(|builder| builder.build())
            .unwrap();
        let ctx = sim.context_mut();
        let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
        config.labor_weekly_wage = 0;
        config.merchant_upkeep.iter_mut().for_each(|cost| *cost = 0);
        let first = ctx.turn() + 1;
        let nodes = ctx.services.get::<NodeTable>().count() as i32;
        let groups = ctx.world.get_mut::<GroupTable>();
        let carrier = groups.add(KIND_CARRIER, 0, -1, 1_000_000, false);
        let company = groups.add(KIND_TRADING_COMPANY, 0, -1, 1_000_000, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        for (node, group) in
            (0..nodes).flat_map(|node| [carrier, company, carrier].map(|g| (node, g)))
        {
            let at = agents.add(node, OWNER_NPC, 1, MODE_AUTOMATED, 1_000);
            agents.group[at] = group;
        }
        let types = ctx.world.get_mut::<Dispositions>();
        types.set_style(carrier, 0);
        types.set_style(company, 2);
        let rows = SigningRows::new(ctx, first);
        let calendar = CompanyCalendar::rebuild_in(ctx, rows.pass());
        let mut found = 0;
        let parties = [(company, 1), (company, i32::MAX), (!0, 1), (carrier, 1)];
        let lanes = (0..nodes).flat_map(|from| (0..nodes).map(move |to| (from, to)));
        for ((origin, destination), (party, units)) in lanes.flat_map(|l| parties.map(|p| (l, p))) {
            let lane = Lane {
                origin,
                destination,
                good: 0,
                units,
                unit_value: 1_000,
            };
            let options = rows.options(ctx, party, lane);
            let fits = options.iter().filter(|option| {
                !option.own && prospective_room(ctx, &Live, option.row, lane.good) >= lane.units
            });
            let direct = fits.map(|option| option.ask).reduce(FreightAsk::beside);
            let costs = super::super::OutsideCosts::default();
            let mut fresh = super::super::FreshCosts::default();
            let lazy = rows.outside(ctx, &calendar, (party, lane), (&costs, &mut fresh));
            assert_eq!(
                lazy, direct,
                "party {party} units {units} lane {origin}-{destination}"
            );
            found += usize::from(lazy.is_some_and(|ask| ask.least < ask.asked));
        }
        assert!(found > 0, "no outside row asks more than its least");
    }
}
