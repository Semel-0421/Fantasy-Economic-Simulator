use super::{u, DetailedJob};
use crate::agents::merchants::job_coins::CashPreview;
use crate::economy::markets::LotFill;
use crate::economy::settlement::exchange::{source_to_cover, ExchangePayment, FeePayer};
use crate::stats::{Account, TransferKind};
use fes_core::Fx;

impl DetailedJob<'_> {
    /// Test the aggregate purchase against a copy of the same budget and only the affected
    /// purse slots. Neither an unavailable last lot nor a blocked pair can start a purchase.
    pub(super) fn preview_replacement_purchase(
        &self,
        owner: Account,
        node: i32,
        cell: usize,
        fills: &[LotFill],
    ) -> Option<i64> {
        let here = self.p.continent[u(node)];
        let from = self.carriage_currency(owner);
        let mut budget = self.s.exchange.as_ref()?.clone();
        let accounts = [
            owner,
            Account::InternationalReserve(here),
            Account::InternationalReserve(from),
        ]
        .into_iter()
        .chain(fills.iter().map(|fill| fill.owner));
        let mut draft = CashPreview::new(self.s, accounts)?;
        let initial = draft.cash(owner);
        for fill in fills {
            if self.carriage_currency(fill.owner) != here {
                return None;
            }
            let value = i64::from(fill.units) * i64::from(self.p.price[cell]);
            let payment = self.replacement_payment(owner, fill.owner, here, value);
            let fill = budget.convert_and_pay(&mut draft, payment)?;
            if fill.destination != value {
                return None;
            }
        }
        Some(initial - draft.cash(owner))
    }

    pub(super) fn pay_replacement_supplier(
        &mut self,
        owner: Account,
        seller: Account,
        here: i32,
        value: i64,
        link: (i32, i32),
    ) -> i64 {
        let payment = self.replacement_payment(owner, seller, here, value);
        let mut budget = self
            .s
            .exchange
            .take()
            .expect("detailed replacement borrows the turn budget");
        let first = self.s.journal.records().len();
        let fill = budget
            .convert_and_pay(&mut *self.s, payment)
            .expect("preflighted replacement purchase");
        assert_eq!(fill.destination, value);
        self.s.exchange = Some(budget);
        self.link_carriage_from(first, &[link]);
        fill.source + fill.fee
    }

    fn replacement_payment(
        &self,
        owner: Account,
        seller: Account,
        here: i32,
        value: i64,
    ) -> ExchangePayment {
        let from = self.carriage_currency(owner);
        let rate = self.rate(from, here);
        ExchangePayment {
            pair: (from, here),
            payer: owner,
            payee: seller,
            amount: source_to_cover(value, rate),
            destination_limit: value,
            rate,
            fee_rate: Fx::from_raw(self.r.exchange_fee_raw),
            fee_payer: FeePayer::Payer,
            kind: TransferKind::Purchase,
            turn: self.r.turn,
        }
    }
}
