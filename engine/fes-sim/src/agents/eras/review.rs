//! `agents.method_review`: once a year an owner looks at the method of a workshop (era change M1,
//! M2, M6, M7, M9).
use super::change::{has_failed_input, has_inputs_for, EraCtx, MethodChange, NoChange};
use super::shares::MethodShares;
use super::TradeState;
use crate::agents::asset_prices::Refs;
use crate::agents::bond_desk::{allotment, offered, raise, CompanyRooms};
use crate::agents::credit_system::working_cash_need;
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::groups::{
    draw_habit, group_start_cash, HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_UNDRAWN,
    KIND_STATE_ENTERPRISE,
};
use crate::agents::investment::{output_scale, repurpose_cost};
use crate::agents::production::lines::first_source;
use crate::agents::recipe_profit::{AidUse, RecipeSite, RunSales, Terms};
use crate::agents::research::usable;
use crate::agents::{BondOffers, CreditStats, FacilityTable, GroupTable, PurseState};
use crate::clock::{SimClock, WEEKS_PER_YEAR};
use crate::context::{Services, SimContext};
use crate::economy::fiscal_math::largest_face;
use crate::economy::mining_rights::right_covers;
use crate::economy::MarketStore;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::Account;
use crate::world::{NodeBanks, WorldState};
use fes_core::{Fx, GoodId};
use fes_data::config::EraRules;
use fes_data::defs::{FacilityDef, Method, RecipeDef, RecipeLine};
use fes_data::research::TechId;
use std::cmp::Reverse;

/// Every finished node is free to all as yet, so no right to one still runs.
const RIGHT_OVER: bool = true;

pub struct MethodReviewSystem;

impl System for MethodReviewSystem {
    fn id(&self) -> &'static str {
        "agents.method_review"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        sim_order::LATE + 14
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if ctx.services.database.last_era() == 1 {
            return Ok(());
        }
        let turn = ctx.turn();
        let rows = 0..ctx.world.get::<FacilityTable>().count();
        let mut review = Review::new(ctx);
        rows.filter(|&f| is_due(f, turn))
            .for_each(|f| review.look_at(f));
        review.close();
        Ok(())
    }
}

/// Whether workshop `f` is looked at this week.
fn is_due(f: usize, turn: i32) -> bool {
    (i64::from(turn) + f as i64) % i64::from(WEEKS_PER_YEAR) == 0
}

/// How an owner decides (M6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Habit {
    Calculating,
    Customary,
    Thrifty,
}

impl Habit {
    fn of_group(world: &WorldState, services: &Services, group: i32) -> Self {
        let (groups, g) = (world.get::<GroupTable>(), group as usize);
        if groups.kind[g] == KIND_STATE_ENTERPRISE {
            return Self::Calculating;
        }
        let habit = match groups.aid_habit[g] {
            HABIT_UNDRAWN => draw_habit(
                world.get::<SimClock>().seed,
                group,
                &services.database.config,
            ),
            drawn => drawn,
        };
        match habit {
            HABIT_CALCULATING => Self::Calculating,
            HABIT_CUSTOMARY => Self::Customary,
            _ => Self::Thrifty,
        }
    }

    fn terms(self) -> Terms {
        let aids = match self {
            Self::Thrifty => AidUse::Never,
            Self::Calculating | Self::Customary => AidUse::Best,
        };
        Terms {
            aids,
            ..Terms::PLAIN
        }
    }
}

/// The share of its capacity a workshop uses by a method: all where the market takes `min_plan` of
/// its makers' or more, else what it sells there.
fn used_at(plan: Fx, min_plan: Fx, sells: Fx) -> Fx {
    if plan >= min_plan {
        Fx::ONE
    } else {
        sells
    }
}

/// The share of its capacity that makes, at `quantity` a run, what sells today: `sold` in raw Fx
/// of units.
fn same_units(sold: i64, quantity: i32) -> Fx {
    Fx::min(Fx::ONE, Fx::from_raw(sold / i64::from(quantity).max(1)))
}

/// Whether a gain of so much a week pays `cost` back in the years its owner allows.
pub(crate) fn repays(
    habit: Habit,
    gain_a_week: i64,
    cost: i64,
    rules: &EraRules,
    payback_years: i32,
) -> bool {
    let years = match habit {
        Habit::Thrifty => rules.thrifty_payback_years,
        Habit::Calculating | Habit::Customary => payback_years,
    };
    let weeks = i128::from(years) * i128::from(WEEKS_PER_YEAR);
    gain_a_week > 0 && i128::from(gain_a_week) * weeks >= i128::from(cost)
}

/// Whether a customary owner does as its trade does.
pub(crate) fn customary_follows(used_permille: i64, right_over: bool, rules: &EraRules) -> bool {
    right_over || used_permille >= rules.customary_share_permille
}

/// Who decides on a workshop and what it can spend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Owner {
    habit: Habit,
    payer: Account,
    /// What it holds above its reserve.
    own: i64,
    /// The group that may sell bonds for the rest, and its nation.
    borrower: Option<(i32, i32)>,
}

impl Owner {
    /// `None` when nobody decides: the workshop is closed, the player's, or its group starts
    /// nothing.
    fn of(world: &WorldState, services: &Services, f: usize) -> Option<Self> {
        let facilities = world.get::<FacilityTable>();
        if facilities.level[f] == 0 || facilities.owner[f] == OWNER_PLAYER {
            return None;
        }
        let Ok(g) = usize::try_from(facilities.group[f]) else {
            let refs = Refs {
                db: &services.database,
                nodes: services.get(),
                banks: services.get(),
            };
            return Some(Self {
                habit: Habit::Calculating,
                payer: Account::Facility(f as i32),
                own: facilities.cash[f] - working_cash_need(world, refs, f),
                borrower: None,
            });
        };
        let (groups, group) = (world.get::<GroupTable>(), g as i32);
        if groups.is_player[g] != 0 || groups.blocks_new_business(group) {
            return None;
        }
        let (config, kind) = (&services.database.config, groups.kind[g]);
        let habit = Habit::of_group(world, services, group);
        let purses = world.get::<PurseState>();
        let nation = purses.node_float[groups.node[g] as usize];
        let borrows = habit != Habit::Thrifty
            && kind != KIND_STATE_ENTERPRISE
            && config.company_debt_share.raw() > 0
            && (nation as usize) < purses.nation_count;
        Some(Self {
            habit,
            payer: Account::Group(group),
            own: groups.cash[g] - group_start_cash(config, kind),
            borrower: borrows.then_some((group, nation)),
        })
    }
}

/// Machines an owner looked for in vain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wish {
    cell: usize,
    units: i64,
}

/// Another method a workshop could run, what it would bring a week more and what it costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    method: Method,
    gain: i64,
    cost: i64,
    /// What the machines lack when the change cannot be made yet; `cost` is then what they would
    /// cost at the price of that market.
    change: Result<MethodChange, Wish>,
}

/// The share of its capacity a workshop uses by a method, and what sells of its runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Use {
    share: Fx,
    sales: RunSales,
}

impl Use {
    /// It runs for the machine or for the rest, whichever its market takes more of.
    fn greater([machine, rest]: [Fx; 2]) -> Self {
        Self {
            share: machine.max(rest),
            sales: RunSales::by_use(machine, rest),
        }
    }

    fn at_most(self, share: Fx) -> Self {
        Self {
            share: Fx::min(self.share, share),
            ..self
        }
    }
}

/// The recipe a workshop runs, where it sells and how much of its capacity it uses there.
struct Today<'a> {
    recipe: &'a RecipeDef,
    site: RecipeSite<'a>,
    used: Use,
}

impl Today<'_> {
    /// The units of `good` in any grade that it sells for a run at full capacity, in raw Fx.
    fn sells(&self, good: GoodId) -> i64 {
        let Use { share, sales } = self.used;
        let lines = self.site.lines_that_sell(self.recipe, sales);
        let alike = lines.filter(|(line, _)| line.good.base_index() == good.base_index());
        let sold =
            |(line, part): (&RecipeLine, Fx)| i64::from(line.quantity) * (share * part).raw();
        alike.map(sold).sum()
    }
}

/// The units of `good` in any grade that a run of `recipe` makes.
fn units_of(recipe: &RecipeDef, good: GoodId) -> i32 {
    let alike = |line: &&RecipeLine| line.good.base_index() == good.base_index();
    let lines = recipe.outputs.iter().filter(alike);
    lines.map(|line| line.quantity).sum()
}

/// A workshop under review.
#[derive(Clone, Copy)]
struct Look<'a> {
    world: &'a WorldState,
    services: &'a Services,
    f: usize,
    level: i32,
    def: &'a FacilityDef,
    terms: Terms,
}

impl<'a> Look<'a> {
    fn new(world: &'a WorldState, services: &'a Services, f: usize, habit: Habit) -> Self {
        let facilities = world.get::<FacilityTable>();
        Self {
            world,
            services,
            f,
            level: facilities.level[f],
            def: &services.database.facilities[facilities.def_index[f] as usize],
            terms: habit.terms(),
        }
    }

    /// Where it stands: the nation, -1 outside of all.
    fn nation(&self) -> i32 {
        let node = self.world.get::<FacilityTable>().node[self.f];
        let banks = self.services.get::<NodeBanks>();
        banks.nation_of(self.services.get(), node)
    }

    /// The other methods it could run now, the best first: what brings most, then what costs least,
    /// then the older one.
    fn choices(&self) -> Vec<Choice> {
        let (world, services, f) = (self.world, self.services, self.f);
        let (db, facilities) = (&services.database, world.get::<FacilityTable>());
        let (group, runs) = (facilities.group[f], facilities.method[f]);
        let others = usable(world, db, self.def, group, self.nation())
            .into_iter()
            .map(|(method, _)| method)
            .filter(|method| method.era != runs)
            .filter(|method| {
                let recipe = &db.recipes[method.recipe];
                has_inputs_for(world, services, (f, self.level), recipe)
            });
        let priced: Vec<_> = others
            .filter_map(|method| {
                self.price(method)
                    .map(|(cost, change)| (method, cost, change))
            })
            .collect();
        if priced.is_empty() {
            return Vec::new();
        }
        let today = self.today();
        // A loss counts as nothing: a method that only loses less is no gain.
        let present = self.gain_today(&today).max(0);
        let choice = |(method, cost, change)| Choice {
            method,
            gain: self.gain_by(method, &today) - present,
            cost,
            change,
        };
        let mut choices: Vec<Choice> = priced.into_iter().map(choice).collect();
        choices.sort_by_key(|choice| (Reverse(choice.gain), choice.cost, choice.method.era));
        choices
    }

    /// What the change to `method` costs, and the change or the machines it lacks; `None` when
    /// something else stands against it.
    fn price(&self, method: Method) -> Option<(i64, Result<MethodChange, Wish>)> {
        let (good, units, missing) =
            match MethodChange::quote(self.world, self.services, self.f, method.era) {
                Ok(change) => return Some((change.total(), Ok(change))),
                Err(NoChange::NoMachines {
                    good,
                    units,
                    missing,
                }) => (good, units, missing),
                Err(_) => return None,
            };
        let (cell, price) = self.market_of(good)?;
        let works =
            repurpose_cost(self.def, &self.services.database.config) * i64::from(self.level);
        let wish = Wish {
            cell,
            units: missing,
        };
        Some((works + units * price, Err(wish)))
    }

    fn market_of(&self, good: GoodId) -> Option<(usize, i64)> {
        let node = self.world.get::<FacilityTable>().node[self.f];
        let (nodes, roads) = (self.services.get(), self.services.get());
        first_source(nodes, self.world.get::<MarketStore>(), roads, node, good)
    }

    fn today(&self) -> Today<'a> {
        let recipe = self.recipe();
        let site = RecipeSite::after_change((self.world, self.services), (self.f, recipe));
        let plans = [site.asked_plan(recipe), site.rest_plan(recipe)];
        let used = plans.map(|plan| {
            let plan = plan.unwrap_or(Fx::ZERO);
            used_at(plan, self.min_plan(), plan)
        });
        let used = Use::greater(used);
        Today { recipe, site, used }
    }

    /// What it earns a week as it is, at what its market takes; 0 once an input has failed.
    fn gain_today(&self, today: &Today) -> i64 {
        if has_failed_input(self.world, self.services, self.f) {
            return 0;
        }
        let era = self.world.get::<FacilityTable>().method[self.f];
        let used = today.used.at_most(self.right_covers(era));
        self.gain(&today.site, today.recipe, used)
    }

    /// What it would earn a week by `method`.
    fn gain_by(&self, method: Method, today: &Today) -> i64 {
        let recipe = &self.services.database.recipes[method.recipe];
        let site = RecipeSite::after_change((self.world, self.services), (self.f, recipe));
        let used = self.used_by(recipe, &site, today);
        self.gain(&site, recipe, used.at_most(self.right_covers(method.era)))
    }

    /// What it would use by another recipe: where the market does not take what its makers make, it
    /// sells the units of today and no more. A machine nobody makes there has no plan to go by: the
    /// market itself must ask for it.
    fn used_by(&self, recipe: &RecipeDef, site: &RecipeSite, today: &Today) -> Use {
        let scale = output_scale(self.level, &self.services.database.config);
        let is_unasked = site.is_first_maker(recipe) && !site.is_asked_for(recipe, scale);
        let asked = |plan| if is_unasked { Fx::ZERO } else { plan };
        let used = |(plan, good): (Option<Fx>, Option<GoodId>)| {
            plan.zip(good).map_or(Fx::ZERO, |(plan, good)| {
                let sells = same_units(today.sells(good), units_of(recipe, good));
                used_at(plan, self.min_plan(), sells)
            })
        };
        let first = recipe.outputs.first().map(|line| line.good);
        let goods = [
            (site.asked_plan(recipe).map(asked), site.asked_for(recipe)),
            (site.rest_plan(recipe), first),
        ];
        Use::greater(goods.map(used))
    }

    fn min_plan(&self) -> Fx {
        self.services.database.config.investment_min_plan
    }

    fn gain(&self, site: &RecipeSite, recipe: &RecipeDef, used: Use) -> i64 {
        let terms = Terms {
            sales: used.sales,
            ..self.terms
        };
        site.gain_at(self.def, recipe, (self.level, used.share), terms)
    }

    /// The recipe it runs.
    fn recipe(&self) -> &'a RecipeDef {
        let facilities = self.world.get::<FacilityTable>();
        facilities.recipe_of(&self.services.database, self.f)
    }

    fn right_covers(&self, era: u8) -> Fx {
        right_covers(self.world, self.services, self.f, era)
    }
}

/// The looks of one week, one after the other: each finds the shelves, the places and the offers
/// for bonds as the one before left them.
struct Review<'a> {
    ctx: &'a mut SimContext,
    offers: BondOffers,
    /// What companies may still borrow; read when the first asks.
    rooms: Option<CompanyRooms>,
    raised: i64,
}

impl<'a> Review<'a> {
    fn new(ctx: &'a mut SimContext) -> Self {
        let offers = std::mem::take(ctx.services.get_mut::<BondOffers>());
        Self {
            ctx,
            offers,
            rooms: None,
            raised: 0,
        }
    }

    fn close(self) {
        let services = &mut self.ctx.services;
        *services.get_mut::<BondOffers>() = self.offers;
        services.get_mut::<CreditStats>().company_raised += self.raised;
    }

    /// The owner of workshop `f` takes up the best method that repays, that its habit allows and
    /// that it can pay whole. When only machines are missing, it asks for them.
    fn look_at(&mut self, f: usize) {
        let (world, services) = (&self.ctx.world, &self.ctx.services);
        let Some(owner) = Owner::of(world, services, f) else {
            return;
        };
        let look = Look::new(world, services, f, owner.habit);
        let (db, nation) = (services.database.clone(), look.nation());
        let (def, choices) = (look.def.index as usize, look.choices());
        let mut wish = None;
        for choice in choices {
            let tech = db.tech(&db.facilities[def], choice.method.era);
            if !self.would_take(&owner, &choice, (nation, tech)) {
                continue;
            }
            match choice.change {
                Ok(change) if self.pay(&owner, change.total()) => {
                    // Every look of the week sees the shares from before its first change.
                    MethodShares::of_week(self.ctx);
                    change.carry_out(&mut EraCtx::of(self.ctx), owner.payer);
                    return;
                }
                Err(lack) if wish.is_none() && self.can_pay(&owner, choice.cost) => {
                    wish = Some(lack);
                }
                _ => {}
            }
        }
        if let Some(wish) = wish {
            self.ask_for(wish);
        }
    }

    fn would_take(
        &mut self,
        owner: &Owner,
        choice: &Choice,
        (nation, tech): (i32, Option<TechId>),
    ) -> bool {
        let config = &self.ctx.services.database.config;
        let years = config.investment_payback_years;
        if !repays(owner.habit, choice.gain, choice.cost, &config.eras, years) {
            return false;
        }
        // The first method of a type belongs to nobody.
        let Some(tech) = tech.filter(|_| owner.habit == Habit::Customary) else {
            return true;
        };
        let used = MethodShares::of_week(self.ctx).used_permille(nation, tech);
        customary_follows(used, RIGHT_OVER, &self.ctx.services.database.config.eras)
    }

    fn can_pay(&mut self, owner: &Owner, cost: i64) -> bool {
        cost <= owner.own || self.issue(owner, cost).is_some()
    }

    /// Whether the owner holds `cost` above its reserve, now or once its bonds are sold. They are
    /// sold only when they bring all that is missing.
    fn pay(&mut self, owner: &Owner, cost: i64) -> bool {
        if cost <= owner.own {
            return true;
        }
        let Some((issuer, nation, face)) = self.issue(owner, cost) else {
            return false;
        };
        let (world, services) = (&mut self.ctx.world, &self.ctx.services);
        let turn = world.get::<SimClock>().turn;
        let sale = (owner.payer, face);
        let config = &services.database.config;
        let raised = raise(world, &mut self.offers, config, turn, issuer, nation, sale);
        if let Some(rooms) = &mut self.rooms {
            rooms.add_debt(issuer as usize, raised);
        }
        self.raised += raised;
        raised >= cost - owner.own
    }

    /// The smallest issue of bonds that brings what `cost` takes beyond the owner's own coins, as
    /// (issuer, nation, face); `None` when its room or the buyers do not reach so far. Each buyer's
    /// part is rounded down, so the face is more than what it brings.
    fn issue(&mut self, owner: &Owner, cost: i64) -> Option<(i32, i32, i64)> {
        let (issuer, nation) = owner.borrower?;
        let (world, services) = (&self.ctx.world, &self.ctx.services);
        let (db, need) = (&services.database, cost - owner.own);
        let rooms = self.rooms.get_or_insert_with(|| {
            let mut rooms = CompanyRooms::default();
            rooms.refresh(world, db);
            rooms
        });
        let room = rooms.room(&db.config, issuer as usize);
        let turn = world.get::<SimClock>().turn;
        let offers = &mut self.offers;
        let limit = room.min(offered(offers, world, &db.config, turn, nation, issuer));
        if need > limit {
            return None;
        }
        let brings = |face: i64| -> i64 {
            let sale = (owner.payer, face);
            let parts = allotment(world, offers, &db.config, (issuer, nation), sale, false);
            parts.into_iter().map(|(_, coins)| coins).sum()
        };
        let face = largest_face(need - 1, limit, brings) + 1;
        (face <= limit).then_some((issuer, nation, face))
    }

    /// Asks the market for machines, and the next forecast for their makers.
    fn ask_for(&mut self, wish: Wish) {
        let is_planned = self.ctx.services.database.config.forecast_enabled;
        let world = &mut self.ctx.world;
        let bid = &mut world.get_mut::<MarketStore>().input_bid[wish.cell];
        *bid = MarketStore::clamp_to_non_negative_int(i64::from(*bid) + wish.units);
        if is_planned {
            let wishes = &mut world.get_mut::<TradeState>().wishes;
            *wishes.entry(wish.cell as i32).or_default() += wish.units;
        }
    }
}

#[cfg(test)]
mod tests;
