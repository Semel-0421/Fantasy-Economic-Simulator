//! The published figures as lines: the office tables and the view read the same ones.
use super::money::{Money, QuantityCheck};
use super::MacroFigures;
use crate::stats::aggregate::Scope;
use crate::stats::office::{Table, TableView};
use fes_core::Fx;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    /// Q16 of the scope's coins.
    Coins,
    /// A yearly rate or a change, raw `Fx`.
    Rate,
    /// Raw `Fx`.
    Ratio,
    Units,
}

pub(crate) struct Line {
    pub key: &'static str,
    label: &'static str,
    pub value: i128,
    pub unit: Unit,
}

type Entry = (&'static str, &'static str, i128);

fn lines<const N: usize>(unit: Unit, entries: [Entry; N]) -> impl Iterator<Item = Line> {
    entries.into_iter().map(move |(key, label, value)| Line {
        key,
        label,
        value,
        unit,
    })
}

/// The entries that have a figure.
fn known<const N: usize>(
    unit: Unit,
    entries: [(&'static str, &'static str, Option<i128>); N],
) -> impl Iterator<Item = Line> {
    let known = entries.into_iter();
    known.filter_map(move |(key, label, value)| {
        value.map(|value| Line {
            key,
            label,
            value,
            unit,
        })
    })
}

fn raw(figure: Fx) -> i128 {
    i128::from(figure.raw())
}

/// Output and income, the real figures, and the memo lines.
pub(crate) fn gdp_lines(figures: &MacroFigures, scope: Scope) -> Vec<Line> {
    accounts(figures)
        .chain(real_lines(figures, scope))
        .chain(memo_lines(figures))
        .collect()
}

fn accounts(figures: &MacroFigures) -> impl Iterator<Item = Line> {
    let (made, earned, memo) = (&figures.production, &figures.income, &figures.memo);
    let production = [
        ("market_output", "시장 산출", made.market_output),
        ("own_account_output", "자가 산출", made.own_account),
        ("government_output", "정부 산출(원가)", made.government),
        ("construction", "건설(원가)", made.construction),
        ("intermediate", "중간 투입(차감)", made.intermediate),
        ("gdp", "GDP(생산 측)", made.gdp()),
    ];
    let income = [
        ("wages", "임금", earned.wages),
        ("public_wages", "공공 임금", earned.public_wages),
        (
            "wages_from_excess",
            "공공 임금 중 초과 준비금 지출",
            memo.wages_from_excess,
        ),
        (
            "wages_to_towns",
            "공공 임금 중 도시 공공 근로",
            memo.wages_to_towns,
        ),
        (
            "wages_from_bonds",
            "공공 임금 중 국채 발행 재원",
            memo.wages_from_bonds,
        ),
        (
            "wages_for_roads",
            "공공 임금 중 도로 유지",
            memo.wages_for_roads,
        ),
        ("construction_pay", "건설 보수", earned.construction_pay),
        ("own_account_income", "자가 생산 소득", earned.own_account),
        ("dividends", "배당", earned.dividends),
        (
            "retained_and_margin",
            "유보 이익과 유통 마진 (맞춤 줄)",
            earned.retained_and_margin,
        ),
    ];
    lines(Unit::Coins, production).chain(lines(Unit::Coins, income))
}

fn memo_lines(figures: &MacroFigures) -> impl Iterator<Item = Line> {
    let memo = &figures.memo;
    let beside = [
        ("product_subsidy", "참고: 생산 보조금", memo.product_subsidy),
        ("aid_subsidy", "참고: 보조재 보조금", memo.aid_subsidy),
        ("subsidy_paid", "참고: 보조금 지급액", memo.subsidy_paid),
        ("shipper_toll", "참고: 화물 통행세", memo.shipper_toll),
        ("road_toll", "참고: 도로 통행료", memo.road_toll),
        ("company_tax", "참고: 법인세(환급 차감)", memo.company_tax),
        ("tax_households", "참고: 가계 세금", memo.tax_households),
        ("tax_merchants", "참고: 상인 세금", memo.tax_merchants),
        ("tax_other", "참고: 기타 세금", memo.tax_other),
        ("service_wages", "참고: 가사 고용 임금", memo.service_wages),
        (
            "company_dividends",
            "참고: 회사 간 배당",
            memo.company_dividends,
        ),
        (
            "passed_on_dividends",
            "참고: 가계가 넘긴 배당",
            memo.passed_on_dividends,
        ),
        (
            "transport_bought_in",
            "참고: 운송업이 산 투입",
            memo.transport_bought_in,
        ),
    ];
    let unpriced = [
        (
            "unpriced_output_units",
            "참고: 가격 없는 산출 수량(개)",
            i128::from(memo.unpriced_output_units),
        ),
        (
            "unpriced_input_units",
            "참고: 가격 없는 투입 수량(개)",
            i128::from(memo.unpriced_input_units),
        ),
    ];
    lines(Unit::Coins, beside).chain(lines(Unit::Units, unpriced))
}

fn real_lines(figures: &MacroFigures, scope: Scope) -> impl Iterator<Item = Line> {
    // Below the world a reference price is still the world's mean.
    let (goods_label, label) = if scope == Scope::World {
        (
            "재화 디플레이터 (Q16, 2년 차 가격 = 1)",
            "GDP 디플레이터 (Q16, 2년 차 가격 = 1)",
        )
    } else {
        (
            "재화 디플레이터 (Q16, 2년 차 세계 평균 가격 = 1, 지역 간 가격 차이 포함)",
            "GDP 디플레이터 (Q16, 2년 차 세계 평균 가격 = 1, 지역 간 가격 차이 포함)",
        )
    };
    let real = figures.real.as_ref();
    let real_gdp = [("real_gdp", "실질 GDP(2년 차 가격)", real.map(|r| r.gdp))];
    let deflators = [
        (
            "goods_deflator",
            goods_label,
            real.map(|r| raw(r.goods_deflator)),
        ),
        ("gdp_deflator", label, real.map(|r| raw(r.deflator))),
    ];
    known(Unit::Coins, real_gdp).chain(known(Unit::Ratio, deflators))
}

/// The quantity check: changes on the period before.
fn check_lines(money: &Money) -> impl Iterator<Item = Line> {
    let check = money.check.as_ref();
    let change = |of: fn(&QuantityCheck) -> Option<i64>| check.and_then(of).map(i128::from);
    let changes = [
        ("dln_money", "Δln M1(Q16)", change(|c| Some(c.dln_m))),
        (
            "dln_velocity",
            "Δln 유통 속도(Q16)",
            change(|c| Some(c.dln_v)),
        ),
        (
            "dln_real_gdp",
            "Δln 실질 GDP(Q16)",
            change(|c| Some(c.dln_y)),
        ),
        (
            "dln_deflator",
            "Δln GDP 디플레이터(Q16)",
            change(|c| Some(c.dln_p_deflator)),
        ),
        (
            "quantity_residual",
            "화폐수량식 잔차(Q16)",
            change(|c| Some(c.residual_deflator)),
        ),
        (
            "dln_cpi",
            "Δln 2년 차 바구니 물가(Q16)",
            change(|c| c.dln_p_cpi),
        ),
        (
            "quantity_residual_cpi",
            "화폐수량식 잔차, 바구니 물가 기준(Q16)",
            change(|c| c.residual_cpi),
        ),
    ];
    known(Unit::Ratio, changes)
}

/// Money, its velocity and the interest rates.
pub(crate) fn money_lines(figures: &MacroFigures) -> Vec<Line> {
    let money = &figures.money;
    let stocks = [
        ("m0", "발행 주화 M0(주간 평균)", money.m0_mean_q16),
        ("m1", "M1(주간 평균)", Some(money.m1_mean_q16)),
        ("m2", "M2(주간 평균)", Some(money.m2_mean_q16)),
        (
            "real_balances",
            "실질 잔고(2년 차 바구니 가격)",
            money.real_balances_q16,
        ),
    ];
    let ratios = [
        ("velocity", "유통 속도(Q16)", money.velocity.map(raw)),
        ("cambridge_k", "마셜 k(Q16)", money.cambridge_k.map(raw)),
    ];
    let rates = figures.rates.as_ref();
    let bond = |figure: Option<Fx>| figure.map(raw);
    let interest = [
        (
            "inflation",
            "공표 물가 상승률(Q16)",
            rates.map(|r| raw(r.inflation)),
        ),
        (
            "loan_nominal",
            "명목 대출 금리(Q16)",
            rates.map(|r| raw(r.loan_nominal)),
        ),
        (
            "loan_real",
            "실질 대출 금리(Q16)",
            rates.map(|r| raw(r.loan_real)),
        ),
        (
            "bond_nominal",
            "명목 채권 적용 금리(Q16)",
            rates.and_then(|r| bond(r.bond_nominal)),
        ),
        (
            "bond_real",
            "실질 채권 적용 금리(Q16)",
            rates.and_then(|r| bond(r.bond_real)),
        ),
    ];
    known(Unit::Coins, stocks)
        .chain(known(Unit::Ratio, ratios))
        .chain(known(Unit::Rate, interest))
        .chain(check_lines(money))
        .collect()
}

/// `Table::MoneyVelocity` or else `Table::Gdp`: the stored figures, unrounded.
pub(crate) fn table(figures: &MacroFigures, scope: Scope, table: Table) -> TableView {
    let lines = match table {
        Table::MoneyVelocity => money_lines(figures),
        _ => gdp_lines(figures, scope),
    };
    let row = |line: Line| (line.label.to_string(), vec![line.value]);
    TableView {
        columns: vec!["Q16 주화"],
        rows: lines.into_iter().map(row).collect(),
    }
}
