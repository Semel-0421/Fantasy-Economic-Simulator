//! `economy.coinage` (Plan 4b, spec K2–K4, C1–C7): once a year, right after the currency system,
//! each continent's path steps and its nations mint into the room from their bullion.
use super::coinage::{nations_of, Coinage, CoinageRules};
use super::credibility::{update_credibility, Credibility};
use super::currency_system::CurrencyMinted;
use super::debasement::{decide, remint};
use super::emergency::draw_emergencies;
use super::fiscal::Fiscal;
use super::national_credibility::update_national_credibility;
use super::recoinage::recoin;
use super::sovereign_sales::settle_sovereign_sales;
use super::standard_coin::refresh_standard;
use super::year_figures::close_year;
use super::CurrencyState;
use crate::context::SimContext;
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{NodeBanks, NodeTable, WorldState};

/// One nation's mint of the year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NationMinted {
    pub nation: i32,
    pub continent: i32,
    pub year: i32,
    pub coins: i64,
    pub solith: i64,
    pub argen: i64,
}

/// The fineness the nation strikes at: the standard until it debases.
fn fineness_of(world: &WorldState, nation: usize, rules: &CoinageRules) -> i32 {
    let cred = world.try_get::<Credibility>();
    cred.map_or(rules.fineness, |c| c.fineness[nation])
}

/// C7: strikes the metal, raises the coin supply and pays the new coins into the nation's wallet,
/// so the identities hold at every step. Returns the coins.
pub(crate) fn mint(
    world: &mut WorldState,
    nation: usize,
    continent: usize,
    metal: (i64, i64),
    rules: &CoinageRules,
) -> i64 {
    let fineness = fineness_of(world, nation, rules);
    let coinage = world.get_mut::<Coinage>();
    let before = coinage.mint_gain[nation];
    let coins = coinage.strike((nation, fineness), continent, metal, rules);
    // 8b: the coins over the metal's cost are the crown's; a loss is the wallet's.
    let gain = (coinage.mint_gain[nation] - before).max(0);
    // Without the fiscal state there is no purse, and all of it is the wallet's.
    let gain = if world.try_get::<Fiscal>().is_some() {
        gain
    } else {
        0
    };
    world.get_mut::<CurrencyState>().coin_supply[continent] += coins;
    if let Some(cred) = world.try_get_mut::<Credibility>() {
        cred.standard_minted[continent] += coins;
    }
    let n = nation as i32;
    for (payee, part) in [
        (Account::BankReserve(n), coins - gain),
        (Account::CrownPurse(n), gain),
    ] {
        let paid = transfer(world, Account::Genesis, payee, part, TransferKind::Mint);
        assert_eq!(paid, part);
    }
    coins
}

pub struct CoinageSystem;

impl System for CoinageSystem {
    fn id(&self) -> &'static str {
        "economy.coinage"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        sim_order::DEFAULT + 1
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        if !ctx.clock().is_new_year() || ctx.turn() == 0 {
            return Ok(());
        }
        settle_sovereign_sales(ctx);
        let year = ctx.clock().year();
        if ctx.world.try_get::<Credibility>().is_some() {
            close_year(&mut ctx.world);
        }
        // D0: the emergency draw comes first, then coin credibility and fiscal credit.
        draw_emergencies(ctx, year);
        let rules = CoinageRules::of(&ctx.services.database.config);
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let nation_continent: Vec<i32> = (0..banks.nation_count(nodes))
            .map(|n| nodes.continent[banks.nation_node(nodes, n) as usize])
            .collect();
        if ctx.world.try_get::<Credibility>().is_some() {
            let config = &ctx.services.database.config;
            update_credibility(&mut ctx.world, config);
            update_national_credibility(&mut ctx.world, config);
            for debased in decide(&mut ctx.world, config, year) {
                ctx.events.publish(debased);
            }
            let recoinages = recoin(&mut ctx.world, config, year);
            for started in recoinages.started {
                ctx.events.publish(started);
            }
            for completed in recoinages.completed {
                ctx.events.publish(completed);
            }
        }
        ctx.world.get_mut::<Coinage>().start_year();
        for c in 0..ctx.world.get::<CurrencyState>().continent_count() {
            let supply = ctx.world.get::<CurrencyState>().coin_supply[c];
            let nations: Vec<(usize, i32)> = nations_of(&nation_continent, c)
                .into_iter()
                .map(|n| (n, fineness_of(&ctx.world, n, &rules)))
                .collect();
            let plan = ctx
                .world
                .get_mut::<Coinage>()
                .plan_mint(c, supply, &nations, &rules);
            let mut total = 0;
            for (n, solith, argen) in plan {
                let coins = mint(&mut ctx.world, n, c, (solith, argen), &rules);
                total += coins;
                ctx.events.publish(NationMinted {
                    nation: n as i32,
                    continent: c as i32,
                    year,
                    coins,
                    solith,
                    argen,
                });
            }
            ctx.events.publish(CurrencyMinted {
                continent: c as i32,
                year,
                coins: total,
            });
        }
        // D3, then S3a: the standard coin, quality and trust, last of the year's minting steps (D0).
        if ctx.world.try_get::<Credibility>().is_some() {
            let config = &ctx.services.database.config;
            remint(&mut ctx.world, config);
            for change in refresh_standard(&mut ctx.world, config, year) {
                ctx.events.publish(change);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::BankState;
    use crate::economy::coinage::{MetalSource, SOLITH};

    #[test]
    fn without_a_fiscal_state_the_whole_mint_is_the_wallets() {
        let mut world = WorldState::new();
        world.add(crate::clock::SimClock::default()).unwrap();
        world.add(CurrencyState::new(1)).unwrap();
        world.add(BankState::new(1, 1)).unwrap();
        let mut coinage = Coinage::new(1, 1);
        coinage.add_fine(0, SOLITH, 2_000, 150, MetalSource::Bought);
        world.add(coinage).unwrap();
        let rules = CoinageRules {
            k_permille: 30,
            par: [100, 80],
            bullion_years_permille: 1500,
            fineness: 1000,
        };
        assert_eq!(mint(&mut world, 0, 0, (2, 0), &rules), 200);
        assert_eq!(world.get::<BankState>().reserve, [200]);
        assert_eq!(world.get::<Coinage>().mint_gain, [50]);
    }
}
