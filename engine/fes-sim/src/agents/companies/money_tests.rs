use super::super::{CompanyKind, Member};
use super::*;
use crate::agents::groups::KIND_COMPANY;
use crate::agents::intermediation::partnership::figures::RowFigures;
use crate::agents::intermediation::partnership::rig::Firm;
use crate::agents::intermediation::partnership::Liability;
use crate::agents::merchants::coins_at_bank::own_coins;
use crate::agents::AgentTable;
use crate::testing::companies::{enter, open};

/// The workshop has paid the tax on it, so it is own capital: for a merchant on its own account, a
/// partner and one in the pay of a trading company.
#[test]
fn a_dividend_changes_no_profit_of_the_member_or_its_employer() {
    let mut firm = Firm::trading().partner(100, 50, 40, 10).hire(100, 100, 0);
    let rows = [firm.rows[0], firm.rows[1], firm.next_row()];
    let (home, config) = (firm.home, firm.config().clone());
    let world = firm.world_mut();
    let merchants = world.get::<AgentTable>().count();
    let books = world.get_mut::<IncomeTaxState>();
    books.merchant_start.resize(merchants, 0);
    let company = (world.get_mut::<GroupTable>()).add(KIND_COMPANY, home, -1, 1_000, false);
    let member = |row| Member {
        holder: Account::Merchant(row),
        stake: 1,
        base: 1,
        liability: Liability::Limited,
        estate_since: -1,
    };
    let members = rows.map(member).to_vec();
    enter(world, company, open(CompanyKind::General, members));

    let profits = |firm: &Firm| {
        let of_firm = [0, 1].map(|at| {
            let (account, assets) = (firm.account(at), &firm.assets(at));
            RowFigures { account, assets }.profit()
        });
        let world = firm.world();
        let start = &world.get::<IncomeTaxState>().merchant_start;
        let of_year = rows.map(|row| own_coins(world, row as usize) - start[row as usize]);
        (of_firm, of_year, firm.figures().equity())
    };
    let coins = |firm: &Firm| rows.map(|row| own_coins(firm.world(), row as usize));
    let (before, had) = (profits(&firm), coins(&firm));
    pay_owners(firm.world_mut(), &config, company, 600);
    assert_eq!(coins(&firm), had.map(|coins| coins + 100));
    assert_eq!(profits(&firm), before);
    assert_eq!([0, 1].map(|at| firm.account(at).own), [110, 100]);
}
