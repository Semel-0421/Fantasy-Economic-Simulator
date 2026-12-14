//! R-52. Supply obligations use the destination market's currency. Only the actual cash
//! balances and journal legs use the parties' account currencies.
use crate::economy::markets::InventoryBasis;
use crate::economy::settlement::exchange::{
    CurrencyPair, ExchangeBudget, ExchangeFill, ExchangeLedger, ExchangePayment, FeePayer,
};
use crate::economy::settlement::{acquisition_basis, funded_units};
use crate::economy::CurrencyState;
use crate::stats::inventory::owner_group;
use crate::stats::{Account, GoodsRecord, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::SimContext;
use fes_core::Fx;

#[derive(Clone, Copy)]
pub(crate) struct SupplyPayment {
    payer: Account,
    payee: Account,
    pair: CurrencyPair,
    to_payer: Fx,
    to_payee: Fx,
    fee: Fx,
}

impl SupplyPayment {
    pub(super) fn new(ctx: &SimContext, payer: Account, payee: Account, currency: i32) -> Self {
        let nodes = ctx.services.get::<NodeTable>();
        let from = node_currency(nodes, payer.node(&ctx.world));
        let to = node_currency(nodes, payee.node(&ctx.world));
        let fx = ctx.world.get::<CurrencyState>();
        Self::from_rates(
            payer,
            payee,
            (from, to),
            fx.rate(currency as usize, from as usize),
            fx.rate(currency as usize, to as usize),
            ctx.services.database.config.exchange_fee,
        )
    }

    pub(crate) fn from_rates(
        payer: Account,
        payee: Account,
        pair: CurrencyPair,
        to_payer: Fx,
        to_payee: Fx,
        fee: Fx,
    ) -> Self {
        Self {
            payer,
            payee,
            pair,
            to_payer,
            to_payee,
            fee,
        }
    }

    fn amounts(self, amount: i64) -> ExchangeFill {
        let source = self.to_payer.mul_int(amount);
        let destination = self.to_payee.mul_int(amount);
        ExchangeFill {
            source,
            destination,
            fee: if self.pair.0 == self.pair.1 {
                0
            } else {
                self.fee.mul_int(destination)
            },
        }
    }

    fn request(self, fill: &ExchangeFill, turn: i32, kind: TransferKind) -> ExchangePayment {
        ExchangePayment {
            pair: self.pair,
            payer: self.payer,
            payee: self.payee,
            amount: fill.source,
            destination_limit: fill.destination,
            rate: Fx::ONE,
            fee_rate: self.fee,
            fee_payer: FeePayer::Recipient,
            kind,
            turn,
        }
    }

    pub(crate) fn affordable_amount(&self, amount: i64, payer_cash: i64) -> bool {
        self.to_payer.mul_int(amount) <= payer_cash.max(0)
    }

    /// The exact rounded cash of a positive obligation needs a cash leg in each currency.
    pub(crate) fn has_principals(&self, amount: i64) -> bool {
        amount == 0 || (self.to_payer.mul_int(amount) > 0 && self.to_payee.mul_int(amount) > 0)
    }

    fn fits_amount(
        &self,
        amount: i64,
        funds: i64,
        available: i64,
        balance: impl FnMut(Account) -> Option<i64>,
    ) -> bool {
        if amount == 0 {
            return true;
        }
        let fill = self.amounts(amount);
        ExchangeBudget::exact_fill_fits(
            self.request(&fill, 0, TransferKind::Purchase),
            &fill,
            funds,
            available,
            balance,
        )
    }

    pub(super) fn fits(&self, ctx: &SimContext, amount: i64, payer_cash: i64) -> bool {
        let world = &ctx.world;
        let available = ExchangeBudget::available_in_world(world, self.pair);
        self.fits_amount(amount, payer_cash, available, |account| {
            account.spendable(world)
        })
    }

    pub(crate) fn fits_in(
        &self,
        ledger: &mut impl ExchangeLedger,
        budget: &ExchangeBudget,
        amount: i64,
        payer_cash: i64,
    ) -> bool {
        self.fits_amount(amount, payer_cash, budget.available(self.pair), |account| {
            ledger.balance(account)
        })
    }

    pub(crate) fn post_in(
        &self,
        ledger: &mut impl ExchangeLedger,
        budget: &mut ExchangeBudget,
        amount: i64,
        turn: i32,
        kind: TransferKind,
    ) {
        if amount > 0 {
            let fill = self.amounts(amount);
            assert!(self.has_principals(amount));
            budget.post_fill(ledger, self.request(&fill, turn, kind), &fill);
        }
    }

    pub(super) fn pay(&self, ctx: &mut SimContext, amount: i64, kind: TransferKind) -> i64 {
        let funds = self.payer.spendable(&ctx.world).unwrap_or(0);
        let payable = funded_units(amount, |price| self.fits(ctx, price, funds));
        if !self.has_principals(payable) || payable == 0 {
            return 0;
        }
        let turn = ctx.turn();
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        self.post_in(&mut ctx.world, &mut budget, payable, turn, kind);
        budget.put_back(&mut ctx.world);
        payable
    }
}

/// Book the sale in the signed currency and the acquired basis in the buyer's currency.
pub(super) fn record_supply_sale(
    ctx: &mut SimContext,
    sale: GoodsRecord,
    basis: Option<InventoryBasis>,
    basis_currency: Option<i32>,
    currency: i32,
) -> Option<InventoryBasis> {
    let nodes = ctx.services.get::<NodeTable>();
    let source = node_currency(nodes, sale.seller.node(&ctx.world));
    let destination = node_currency(nodes, sale.buyer.node(&ctx.world));
    let converted = ctx.world.get::<CurrencyState>().convert(
        sale.value,
        currency as usize,
        destination as usize,
    );
    let basis_acquired = acquisition_basis(
        &ctx.world,
        GoodsRecord {
            value: converted,
            ..sale
        },
        basis,
    );
    if let Some(group) = owner_group(&ctx.world, sale.seller)
        .filter(|group| basis.is_some() && Some(*group) != owner_group(&ctx.world, sale.buyer))
    {
        ctx.world
            .journal
            .note_external_inventory(group, basis_currency.unwrap_or(source), basis);
    }
    ctx.world.journal.record_goods_in_currency(sale, currency);
    basis_acquired
}
