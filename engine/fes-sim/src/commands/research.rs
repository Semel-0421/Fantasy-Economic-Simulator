//! The research houses and rights of the player's company (era change C4).
use super::facility::player_company;
use super::support::{check, fail, fail_code};
use super::{Command, CommandResult, RejectCode};
use crate::agents::private_banks::postal::nation_at;
use crate::agents::research::{
    at_home, extra_permille, sell, Aim, House, NewHouse, NoHouse, Offer, Project, Research,
};
use crate::agents::GroupTable;
use crate::context::SimContext;
use crate::stats::{transfer, Account, TransferKind};
use fes_data::research::TechId;

/// Builds a research house where the company is at home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundResearchHouse;

/// Builds another level of a house.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaiseResearchHouse {
    pub slot: u8,
}

/// Puts an idle house to work for 1, 2, 4 or 8 years.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartResearch {
    pub slot: u8,
    pub aim: Aim,
    pub years: u8,
}

/// Breaks a project off: its points stay, what a full term gives on top is lost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopResearch {
    pub slot: u8,
}

/// Sells the use of a node the company holds the right to, to everybody in the nation and for good.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellRight {
    pub nation: i32,
    pub tech: TechId,
}

/// Buys the use of a node from the holder of the right of `nation`, for the workshops of the
/// company wherever the node is not finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyUse {
    pub nation: i32,
    pub tech: TechId,
}

/// The player's company; -1 for none, which has no house.
fn company(ctx: &SimContext) -> i32 {
    player_company(ctx.world.get::<GroupTable>())
}

fn house(ctx: &SimContext, slot: u8) -> Result<&House, CommandResult> {
    let houses = &ctx.world.get::<Research>().houses;
    let house = houses.rows.get(&(company(ctx), slot));
    house.ok_or_else(|| fail("The company has no such research house."))
}

fn house_mut(ctx: &mut SimContext, slot: u8) -> &mut House {
    let key = (company(ctx), slot);
    let houses = &mut ctx.world.get_mut::<Research>().houses;
    houses.rows.get_mut(&key).expect("validated")
}

/// Immediate company funds and charge for a validated research command.
/// Ongoing work and royalties settle during the week, outside this transaction.
pub fn quote(ctx: &SimContext, command: &crate::PlayerCommand) -> Option<(i64, i64)> {
    use crate::PlayerCommand as P;
    let cost = match *command {
        P::FoundResearchHouse => FoundResearchHouse::quote(ctx).ok()?.cost(),
        P::RaiseResearchHouse { slot } => house(ctx, slot)
            .ok()?
            .raise_cost(&ctx.services.database.config)?,
        P::BuyUse { nation, tech } => BuyUse { nation, tech }.offer(ctx).ok()?.cost,
        P::StartResearch { .. } | P::StopResearch { .. } | P::SellRight { .. } => 0,
        _ => return None,
    };
    Some((Account::Group(company(ctx)).spendable(&ctx.world)?, cost))
}

/// Whether the company holds the coins now.
fn can_pay(ctx: &SimContext, cost: i64) -> CommandResult {
    match Account::Group(company(ctx)).spendable(&ctx.world) {
        Some(cash) if cash >= cost => CommandResult::Ok,
        _ => fail_code(RejectCode::NoFunds, &[], "The company has not enough cash."),
    }
}

impl FoundResearchHouse {
    fn quote(ctx: &SimContext) -> Result<NewHouse, CommandResult> {
        let company = company(ctx);
        if company < 0 {
            return Err(fail("The player has no company."));
        }
        let house = NewHouse::quote(&ctx.world, &ctx.services, company);
        house.map_err(|why| {
            fail(match why {
                NoHouse::NoResearch => "There is no research in this world.",
                NoHouse::NoOwner => "The company is at home in no nation.",
                NoHouse::Enough => "The company has all the research houses it may have.",
                NoHouse::NoPlot => "There is no free plot where the company is at home.",
            })
        })
    }
}

impl Command for FoundResearchHouse {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match Self::quote(ctx) {
            Ok(house) => can_pay(ctx, house.cost()),
            Err(refusal) => refusal,
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let house = Self::quote(ctx).expect("validated");
        house.build(ctx);
    }
}

impl Command for RaiseResearchHouse {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match house(ctx, self.slot).map(|house| house.raise_cost(&ctx.services.database.config)) {
            Ok(Some(cost)) => can_pay(ctx, cost),
            Ok(None) => fail("The research house has its last level."),
            Err(refusal) => refusal,
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let owner = Account::Group(company(ctx));
        let config = &ctx.services.database.config;
        let house = house(ctx, self.slot).expect("validated");
        let cost = house.raise_cost(config).expect("validated");
        let builders = Account::Households(house.node);
        transfer(
            &mut ctx.world,
            owner,
            builders,
            cost,
            TransferKind::Construction,
        );
        house_mut(ctx, self.slot).level += 1;
    }
}

impl StartResearch {
    fn refusal(&self, ctx: &SimContext, house: &House) -> Option<&'static str> {
        let db = &ctx.services.database;
        let nation = nation_at(&ctx.world, house.node);
        let is_open = match self.aim {
            Aim::Node(tech) => {
                usize::from(tech) < db.techs().len()
                    && ctx.world.get::<Research>().tree.open(db, nation, tech)
            }
            Aim::Quality(trade) => {
                let research = ctx.world.get::<Research>();
                research.quality.can_learn(
                    db,
                    &research.tree,
                    at_home(&ctx.world, company(ctx)),
                    trade,
                )
            }
        };
        let rules = &db.config.research;
        if house.project.is_some() {
            Some("The research house is at work.")
        } else if extra_permille(rules, self.years).is_none() {
            Some("A project runs for 1, 2, 4 or 8 years.")
        } else if !is_open || rules.points_a_week == 0 {
            Some("The nation cannot work on this now.")
        } else {
            None
        }
    }
}

impl Command for StartResearch {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match house(ctx, self.slot) {
            Ok(house) => check(self.refusal(ctx, house)),
            Err(refusal) => refusal,
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        house_mut(ctx, self.slot).project = Some(Project::new(self.aim, self.years));
    }
}

impl Command for StopResearch {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match house(ctx, self.slot) {
            Ok(house) if house.project.is_some() => CommandResult::Ok,
            Ok(_) => fail("The research house has no project."),
            Err(refusal) => refusal,
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let turn = ctx.turn();
        house_mut(ctx, self.slot).end_project(turn);
    }
}

impl Command for SellRight {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        let rights = &ctx.world.get::<Research>().rights;
        match rights.keeper(self.nation, self.tech) {
            Some(keeper) if keeper == company(ctx) => CommandResult::Ok,
            _ => fail("The company keeps no such right."),
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        sell(ctx, self.nation, self.tech);
    }
}

impl BuyUse {
    fn offer(&self, ctx: &SimContext) -> Result<Offer, CommandResult> {
        let (company, research) = (company(ctx), ctx.world.get::<Research>());
        if company < 0 {
            return Err(fail("The player has no company."));
        }
        if research.rights.abroad.contains_key(&(company, self.tech)) {
            return Err(fail("The company has the use of this already."));
        }
        let right = (self.nation, self.tech);
        if !research.rights.rows.contains_key(&right) || research.tree.finished(-1, self.tech) {
            return Err(fail("There is no such use to buy."));
        }
        let offer = Offer::of(&ctx.world, &ctx.services, company, right, 0);
        offer.ok_or_else(|| {
            fail("The holder does not sell, or the exchange cannot change the fee this week.")
        })
    }
}

impl Command for BuyUse {
    fn validate(&self, ctx: &SimContext) -> CommandResult {
        match self.offer(ctx) {
            Ok(offer) => can_pay(ctx, offer.cost),
            Err(refusal) => refusal,
        }
    }

    fn apply(&self, ctx: &mut SimContext) {
        let (company, offer) = (company(ctx), self.offer(ctx).expect("validated"));
        let is_bought = offer.buy(&mut ctx.world, &ctx.services, company);
        assert!(is_bought, "validated");
    }
}
