//! Cash-settled postings, in the currency of the selected scope. The historical
//! workbook groups by system and original account, neither retained in these
//! lanes. A loan or escrow payment is a financial cash flow. A generic transfer
//! can include a secondary asset sale and has no reliable income classification.
//! Repay includes settlement of bills at face value and bank instalments.
use super::aggregate::Flows;
use super::office::CashTurnover;
use super::{Sector, TransferKind};
use std::collections::BTreeMap;

pub(super) type Rows = Vec<(String, Vec<i128>)>;

pub(super) const SECTORS: [Sector; 6] = [
    Sector::S11,
    Sector::S12,
    Sector::S13,
    Sector::S14,
    Sector::S15,
    Sector::S2,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Ordinary,
    Financing,
    Adjustment,
}

use Class::{Adjustment, Financing, Ordinary};
use TransferKind::*;

const LINES: &[(TransferKind, &str, Class)] = &[
    (Purchase, "재화·서비스 매매", Ordinary),
    (Construction, "시설 건설·개조", Ordinary),
    (Wage, "임금", Ordinary),
    (WeeklyWage, "주급", Ordinary),
    (Upkeep, "차량 유지비", Ordinary),
    (SurplusLevy, "상인 잉여금 분담금", Ordinary),
    (Rent, "임대료", Ordinary),
    (Interest, "이자", Ordinary),
    (Dividend, "배당", Ordinary),
    (Tax, "조세", Ordinary),
    (CompanyTax, "기업세", Ordinary),
    (CompanyTaxRefund, "기업세 환급", Ordinary),
    (CompanyTaxDistribution, "기업세 배분", Ordinary),
    (ShipperToll, "화물 통행세", Ordinary),
    (RoadToll, "상인 통행세", Ordinary),
    (TollPart, "통행세 영주 몫", Ordinary),
    (Subsidy, "보조금", Ordinary),
    (Premium, "보험료", Ordinary),
    (Claim, "보험금", Ordinary),
    (Fee, "수수료", Ordinary),
    (LobbyFee, "로비 분담금", Ordinary),
    (MiningRight, "채굴권 요금", Ordinary),
    (MetalPurchase, "주화용 금속 매입", Ordinary),
    (SiteGoods, "건설 자재 매입", Ordinary),
    (OwnerConsumption, "소유주 과시 소비", Ordinary),
    (RouteFee, "운송 경로 이용료", Ordinary),
    (MakersPart, "이름난 상품의 생산자 몫", Ordinary),
    (Royalty, "기술 사용료", Ordinary),
    (EscortFee, "호위비", Ordinary),
    (MarketCommission, "위탁 판매 수수료", Ordinary),
    (StorageFee, "보관료", Ordinary),
    (FxFee, "환전 수수료", Ordinary),
    (Seizure, "압류 대금", Ordinary),
    (CollateralSeizure, "담보 압류 대금", Ordinary),
    (StolenCash, "도난 현금", Ordinary),
    (InternalFunding, "내부 자금 이전", Adjustment),
    (CrownGrant, "왕실 교부금", Adjustment),
    (ProfitShare, "이익 분배", Adjustment),
    (PartnerDistribution, "출자자 배당", Adjustment),
    (EstateRecovery, "파산 회수", Adjustment),
    (CarriageFreight, "운송 운임", Ordinary),
    (CarriageDamages, "운송 손해배상", Ordinary),
    (DelayPenalty, "운송 지연 위약금", Ordinary),
    (AgencyCommission, "판매 대리 수수료", Ordinary),
    (AgencyPenalty, "판매 대리 위약금", Ordinary),
    (StorageReimbursement, "대리 보관료 상환", Ordinary),
    (Transfer, "기타 이전", Ordinary),
    (ShareIssue, "주식 발행", Financing),
    (BondIssue, "채권 발행", Financing),
    (BondRedeem, "채권 상환", Financing),
    (BondSale, "채권 매매", Financing),
    (CrownLoan, "국고 대여금", Financing),
    (Loan, "대출 실행", Financing),
    (Repay, "채무 상환", Financing),
    (Deposit, "예치", Financing),
    (Withdraw, "인출", Financing),
    (Seeding, "개장자본", Adjustment),
    (Mint, "주조", Adjustment),
    (WriteOff, "상각", Adjustment),
];

/// Whether coins of this kind are lent, saved, invested or paid back.
pub(crate) fn is_financing(kind: TransferKind) -> bool {
    let line = LINES.iter().find(|&&(of, ..)| of == kind);
    line.is_some_and(|&(.., class)| class == Financing)
}

fn turnover(flows: &Flows) -> BTreeMap<(TransferKind, Sector), CashTurnover> {
    let mut cash = BTreeMap::<_, CashTurnover>::new();
    for (&(payer, payee, kind), &amount) in &flows.cash {
        cash.entry((kind, payer)).or_default().paid += i128::from(amount);
        cash.entry((kind, payee)).or_default().received += i128::from(amount);
    }
    cash
}

/// Gross receipts and payments for the identifiable financing kinds, including
/// payments within a sector. The net is a cash movement, not net lending.
pub(super) fn sector_financial(flows: &Flows) -> Rows {
    let mut rows = Rows::new();
    let mut net = [0; 6];
    let turnover = turnover(flows);
    for &(kind, name, class) in LINES {
        if class != Financing {
            continue;
        }
        let cash = SECTORS.map(|sector| turnover.get(&(kind, sector)).copied().unwrap_or_default());
        for (balance, c) in net.iter_mut().zip(cash) {
            *balance += c.received - c.paid;
        }
        rows.push((format!("{name} 수납"), cash.map(|c| c.received).to_vec()));
        rows.push((format!("{name} 지급"), cash.map(|c| c.paid).to_vec()));
    }
    rows.push(("금융거래 순현금흐름".to_owned(), net.to_vec()));
    rows
}

/// Signed sector columns offset across each transaction row, including S2.
/// Their column sums are net posted movements. Independent opening and closing
/// cash stocks, other assets and liabilities are unavailable in this history.
pub(super) fn sfc(flows: &Flows) -> Rows {
    let turnover = turnover(flows);
    LINES
        .iter()
        .filter(|&&(kind, _, _)| {
            kind != CompanyTaxDistribution || turnover.contains_key(&(kind, Sector::S13))
        })
        .map(|&(kind, name, _)| {
            let net = SECTORS.map(|sector| {
                let cash = turnover.get(&(kind, sector)).copied().unwrap_or_default();
                cash.received - cash.paid
            });
            (name.to_owned(), net.to_vec())
        })
        .collect()
}

fn balance(flows: &Flows, sector: Sector) -> Rows {
    let mut rows = Rows::new();
    let mut total = [0; 3];
    let turnover = turnover(flows);
    for &(kind, name, class) in LINES {
        if kind == CompanyTaxDistribution && !turnover.contains_key(&(kind, sector)) {
            continue;
        }
        let cash = turnover.get(&(kind, sector)).copied().unwrap_or_default();
        // External receipts are paid by S2. Government receipts are received by S13.
        let (received, paid) = if sector == Sector::S2 {
            (cash.paid, cash.received)
        } else {
            (cash.received, cash.paid)
        };
        let columns = [received, paid, received - paid];
        if class != Adjustment {
            for (sum, value) in total.iter_mut().zip(columns) {
                *sum += value;
            }
        }
        rows.push((name.to_owned(), columns.to_vec()));
    }
    rows.push(("개장·통화 조정 제외 합계".to_owned(), total.to_vec()));
    rows
}

/// Both sides of transfers within S13 are visible. Genesis also maps to S13,
/// so opening capital, minting and write-offs stay outside the reported total.
pub(super) fn government_balance(flows: &Flows) -> Rows {
    balance(flows, Sector::S13)
}

/// Cross-continent settlement from the resident side, in local coins. Purchase
/// settlements can differ from the value of goods delivered in the same period.
pub(super) fn external_balance(flows: &Flows) -> Rows {
    balance(flows, Sector::S2)
}

#[cfg(test)]
#[path = "cash_tables_tests.rs"]
mod tests;
