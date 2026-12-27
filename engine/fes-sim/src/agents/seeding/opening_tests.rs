use super::*;
use crate::agents::intermediation::partnership::assets::company_figures;
use crate::agents::intermediation::partnership::entry::is_partnership;
use crate::agents::intermediation::partnership::rig::Firm;
use crate::world::NodeTable;

fn members(ctx: &SimContext, company: i32) -> Vec<(i64, i64)> {
    let book = &ctx.world.get::<ContractTable>().partnership;
    let rows = book.members(company).into_iter();
    rows.map(|row| (book.stakes[&row].stake, book.accounts[&row].capital))
        .collect()
}

#[test]
fn example_1_opening_records_the_swept_coins_as_stake() {
    let mut firm = Firm::trading().hire(300, 0, 0).hire(100, 0, 0);
    let choices = firm.rows.iter().map(|&row| opportunities::OpeningRole {
        row,
        role: SpecialistRole::TradingCompany,
        working_cash: 100,
    });
    let choices = choices.collect();
    let ctx = firm.ctx_mut();
    ctx.world
        .get_mut::<ContractTable>()
        .partnership
        .accounts
        .clear();
    fund_opening_roles(ctx, choices).unwrap();
    let company = ctx.world.get::<GroupTable>().count() as i32 - 1;
    assert_eq!(members(ctx, company), [(300, 100), (100, 100)]);
    let figures = company_figures(&ctx.world, ctx.services.get::<NodeTable>(), &[], company);
    assert_eq!((figures.coins, figures.equity()), (200, 400));
}

/// Every member of a built world has an account, and no company starts with a gain or a deficit.
#[test]
fn an_opening_world_starts_even() {
    use fes_core::testing::free_data_dir;
    use fes_data::{database::GameDatabase, FileDataSource, MapDef};
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    let map = MapDef::load(&source).unwrap();
    let builder = crate::SimulationBuilder::new(db, map, 42).with_default_modules();
    let sim = builder.unwrap().build().unwrap();
    let ctx = sim.context();
    let book = &ctx.world.get::<ContractTable>().partnership;
    assert!(!book.stakes.is_empty());
    let owners = &ctx.world.get::<AgentTable>().group;
    for (row, &group) in owners.iter().enumerate() {
        let member = is_partnership(&ctx.world, group);
        assert_eq!(
            member,
            book.accounts.contains_key(&(row as i32)),
            "row {row}"
        );
    }
    for &company in book.forms.keys() {
        let nodes = ctx.services.get::<NodeTable>();
        let figures = company_figures(&ctx.world, nodes, &[], company);
        let partners = book.partners(company);
        let stakes: Vec<_> = partners.iter().map(|row| &book.stakes[row]).collect();
        assert_eq!(figures.gain(&stakes), 0, "company {company}: {figures:?}");
    }
}
