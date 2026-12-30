use super::{external_balance, government_balance, sector_financial, sfc, Rows, LINES};
use crate::stats::aggregate::Flows;
use crate::stats::Sector::{S11, S12, S13, S14, S15, S2};
use crate::stats::TransferKind::*;

fn observation() -> Flows {
    let mut flows = Flows::default();
    flows.cash.extend([
        ((S14, S13, Tax), 30),
        ((S13, S14, Wage), 12),
        ((S2, S13, Interest), 3),
        ((S13, S2, Repay), 8),
        ((S14, S13, BondIssue), 20),
        ((S11, S11, ShareIssue), 15),
        ((S12, S15, Loan), 7),
        ((S13, S2, Transfer), 6),
        ((S13, S13, Mint), 40),
        ((S13, S11, Seeding), 18),
        ((S14, S13, WriteOff), 2),
    ]);
    flows.accruals.insert((S2, S13, Interest), 100);
    flows
}

fn row<'a>(rows: &'a Rows, label: &str) -> &'a [i128] {
    &rows.iter().find(|(name, _)| name == label).unwrap().1
}

#[test]
fn financial_cash_keeps_internal_turnover_and_excludes_income_and_adjustments() {
    let rows = sector_financial(&observation());
    assert_eq!(row(&rows, "주식 발행 수납"), [15, 0, 0, 0, 0, 0]);
    assert_eq!(row(&rows, "주식 발행 지급"), [15, 0, 0, 0, 0, 0]);
    assert_eq!(row(&rows, "금융거래 순현금흐름"), [0, -7, 12, -20, 7, 8]);
}

#[test]
fn government_and_external_cash_keep_income_financing_and_other_transfers_apart() {
    let flows = observation();
    let government = government_balance(&flows);
    assert_eq!(row(&government, "조세"), [30, 0, 30]);
    assert_eq!(row(&government, "임금"), [0, 12, -12]);
    assert_eq!(row(&government, "이자"), [3, 0, 3]);
    assert_eq!(row(&government, "채권 발행"), [20, 0, 20]);
    assert_eq!(row(&government, "기타 이전"), [0, 6, -6]);
    assert_eq!(row(&government, "주조"), [40, 40, 0]);
    assert_eq!(row(&government, "개장·통화 조정 제외 합계"), [53, 26, 27]);

    let foreign = external_balance(&flows);
    assert_eq!(row(&foreign, "이자"), [3, 0, 3]);
    assert_eq!(row(&foreign, "채무 상환"), [0, 8, -8]);
    assert_eq!(row(&foreign, "기타 이전"), [0, 6, -6]);
    assert_eq!(row(&foreign, "개장·통화 조정 제외 합계"), [3, 14, -11]);
}

#[test]
fn cash_matrix_offsets_each_kind_and_preserves_sector_column_movements() {
    let rows = sfc(&observation());
    assert!(rows
        .iter()
        .all(|(_, cells)| cells.iter().sum::<i128>() == 0));
    assert_eq!(row(&rows, "임금"), [0, 0, -12, 12, 0, 0]);
    assert_eq!(row(&rows, "주조"), [0; 6]);
    let totals: Vec<i128> = (0..6)
        .map(|col| rows.iter().map(|(_, cells)| cells[col]).sum())
        .collect();
    assert_eq!(totals, [18, -7, 11, -40, 7, 11]);
}

#[test]
fn posted_wage_reconciles_to_observed_cash_changes_in_each_scope() {
    use super::SECTORS;
    use crate::agents::GroupTable;
    use crate::economy::CurrencyState;
    use crate::stats::aggregate::Scope;
    use crate::stats::{fold_quarter, transfer, Account};
    use crate::world::{NodeTable, WorldState};
    use fes_core::WorldLevel;

    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let node = (0..nodes.count() as i32)
        .find(|&n| {
            nodes.ancestor_at(n, WorldLevel::Region) >= 0
                && ctx.world.household_account_node(n) == n
        })
        .unwrap();
    let continent = nodes.continent[node as usize];
    let groups = ctx.world.get_mut::<GroupTable>();
    let id = groups.count() - 1;
    groups.node[id] = node;
    groups.cash[id] = 50;
    let payer = Account::Group(id as i32);
    let payee = Account::Households(node);
    let payer_sector = payer.sector(groups);
    let stocks = |world: &WorldState| {
        let mut cash = [0_i128; 6];
        for (account, balance) in Account::balances(world) {
            if account == payer || account == payee {
                let sector = account.sector(world.get::<GroupTable>());
                let col = SECTORS.iter().position(|&s| s == sector).unwrap();
                cash[col] += i128::from(balance);
            }
        }
        cash
    };
    ctx.world.journal.clear();
    let opening = stocks(&ctx.world);
    transfer(&mut ctx.world, payer, payee, 20, Wage);
    let closing = stocks(&ctx.world);
    let payer_col = SECTORS.iter().position(|&s| s == payer_sector).unwrap();
    assert_eq!(opening[payer_col] - closing[payer_col], 20);
    let rate = ctx.world.get::<CurrencyState>().exchange_rate[continent as usize];
    let quarter = fold_quarter(&mut ctx.world, nodes);
    for scope in [
        Scope::World,
        Scope::Continent(continent),
        Scope::Nation(nodes.ancestor_at(node, WorldLevel::Nation)),
        Scope::Region(nodes.ancestor_at(node, WorldLevel::Region)),
    ] {
        let rows = sfc(&quarter.by_scope[&scope]);
        assert!(rows
            .iter()
            .all(|(_, cells)| cells.iter().sum::<i128>() == 0));
        for col in 0..SECTORS.len() {
            let local = closing[col] - opening[col];
            let change = if scope == Scope::World {
                local.signum() * i128::from(rate.mul_int(local.abs() as i64))
            } else {
                local
            };
            let posted: i128 = rows.iter().map(|(_, cells)| cells[col]).sum();
            assert_eq!(posted - change, 0, "{scope:?} {:?}", SECTORS[col]);
        }
    }
}

#[test]
fn every_transfer_kind_has_one_cash_line() {
    // Every code, not up to the first unused one: a package may leave a gap.
    let kinds: Vec<_> = (0..=u8::MAX)
        .filter_map(|code| {
            crate::stats::read_kind_code(&mut fes_core::io::DotNetReader::new(&[code])).ok()
        })
        .collect();
    assert!(kinds.contains(&RoadToll));
    for kind in &kinds {
        let lines = LINES.iter().filter(|(line, ..)| line == kind).count();
        assert_eq!(lines, 1, "{kind:?}");
    }
    assert_eq!(kinds.len(), LINES.len());
}

#[test]
fn partnership_kinds_are_internal_and_recovery_is_not() {
    use crate::stats::aggregate::is_internal;
    assert!(is_internal(ProfitShare) && is_internal(PartnerDistribution));
    assert!(is_internal(InternalFunding) && !is_internal(EstateRecovery));
}

#[test]
fn the_merchant_exit_kinds_survive_a_save() {
    for (tag, kind) in [
        (49, ProfitShare),
        (50, PartnerDistribution),
        (51, EstateRecovery),
        (52, BondSale),
        (53, CrownLoan),
        (54, TollPart),
        (55, SiteGoods),
        (56, MakersPart),
        (57, Royalty),
        (58, OwnerConsumption),
    ] {
        let mut writer = fes_core::io::DotNetWriter::new(Vec::new());
        crate::stats::write_kind_code(kind, &mut writer);
        let bytes = writer.into_inner();
        assert_eq!(bytes, [tag]);
        let read = crate::stats::read_kind_code(&mut fes_core::io::DotNetReader::new(&bytes));
        assert_eq!(read.ok(), Some(kind));
    }
}
