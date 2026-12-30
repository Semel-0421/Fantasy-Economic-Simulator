use super::saved::{ManifestItem, Move, Relocations};
use crate::agents::intermediation::partnership::week::convert_accounts;
use crate::agents::splendour::owners::convert_costs;
use crate::agents::{AgentTable, ContractTable, GroupTable};
use crate::economy::settlement::exchange::{
    ExchangeBudget, ExchangeFill, ExchangeLedger, ExchangePayment, FeePayer,
};
use crate::economy::CurrencyState;
use crate::stats::{relocation_transfer, transfer, Account, Journal, Record, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::{SimContext, WorldState};
use fes_core::Fx;
use std::collections::BTreeMap;

pub(super) fn move_accounts(world: &WorldState, group: i32, rows: &[i32]) -> Vec<(Account, i64)> {
    std::iter::once(Account::Group(group))
        .chain(rows.iter().copied().map(Account::Merchant))
        .filter_map(|account| {
            let amount = account.spendable(world)?;
            (amount > 0).then_some((account, amount))
        })
        .collect()
}

pub(super) fn reserve_target_allows(ctx: &SimContext, pair: (i32, i32), principal: i64) -> bool {
    let (source, destination) = pair;
    if source == destination || principal == 0 {
        return true;
    }
    let currency = ctx.world.get::<CurrencyState>();
    let target = ctx
        .services
        .database
        .config
        .international_bank_reserve_share
        .mul_int(currency.coin_supply[destination as usize]);
    let rate = currency.rate(source as usize, destination as usize);
    i128::from(rate.mul_int(principal)) <= 2 * i128::from(target)
}

/// Pay from the original wallet, posting the returned share as it arrives.
pub(super) fn return_cash(
    world: &mut WorldState,
    movement: &Move,
    owner: Account,
    amount: i64,
) -> bool {
    if owner
        .spendable(world)
        .is_none_or(|balance| balance.checked_add(amount).is_none())
    {
        return false;
    }
    relocation_transfer(
        world,
        Account::RelocationCash(movement.wallet),
        owner,
        amount,
        TransferKind::Transfer,
    ) == amount
}

struct RestrictedLedger<'a>(&'a mut WorldState);

impl ExchangeLedger for RestrictedLedger<'_> {
    fn balance(&mut self, account: Account) -> Option<i64> {
        match account {
            Account::RelocationCash(id) => {
                self.0.get::<ContractTable>().relocations.account_cash(id)
            }
            _ => account.spendable(self.0),
        }
    }

    fn post(&mut self, entry: Record) -> i64 {
        if matches!(entry.payer, Account::RelocationCash(_))
            || matches!(entry.payee, Account::RelocationCash(_))
        {
            relocation_transfer(self.0, entry.payer, entry.payee, entry.amount, entry.kind)
        } else {
            transfer(self.0, entry.payer, entry.payee, entry.amount, entry.kind)
        }
    }

    fn journal(&mut self) -> &mut Journal {
        &mut self.0.journal
    }
}

struct Settlement {
    pair: (i32, i32),
    rate: Fx,
    fee_rate: Fx,
    manifest: ExchangeFill,
    waiting: ExchangeFill,
}

fn quote_fill(amount: i64, rate: Fx, fee_rate: Fx) -> ExchangeFill {
    let destination = rate.mul_int(amount);
    ExchangeFill {
        source: amount,
        destination,
        fee: fee_rate.mul_int(destination),
    }
}

impl Settlement {
    /// Coins that buy none of the other currency stay with the exchange, as a fee in the old one:
    /// the move converts all cash of the headquarters and leaves no account in the old currency.
    fn keep_rests(&mut self, ledger: &mut RestrictedLedger<'_>, payers: [Account; 2], turn: i32) {
        let fills = [&mut self.manifest, &mut self.waiting];
        for (payer, fill) in payers.into_iter().zip(fills) {
            if fill.source == 0 || fill.destination > 0 {
                continue;
            }
            let fee = Record {
                payer,
                payee: Account::InternationalReserve(self.pair.0),
                amount: fill.source,
                kind: TransferKind::FxFee,
                turn,
            };
            assert_eq!(ledger.post(fee), fee.amount);
            fill.source = 0;
        }
    }
}

fn preflight(
    ctx: &SimContext,
    budget: &ExchangeBudget,
    group: i32,
    movement: &Move,
) -> Option<Settlement> {
    let nodes = ctx.services.get::<NodeTable>();
    let pair = (
        node_currency(nodes, movement.origin),
        node_currency(nodes, movement.destination),
    );
    let manifest_cash = i64::try_from(movement.cash_remaining()).ok()?;
    let ordinary = Account::Group(group).spendable(&ctx.world)?;
    if pair.0 == pair.1 {
        ordinary.checked_add(manifest_cash)?;
        return Some(Settlement {
            pair,
            rate: Fx::ONE,
            fee_rate: Fx::ZERO,
            manifest: quote_fill(manifest_cash, Fx::ONE, Fx::ZERO),
            waiting: quote_fill(0, Fx::ONE, Fx::ZERO),
        });
    }

    let rate = ctx
        .world
        .get::<CurrencyState>()
        .rate(pair.0 as usize, pair.1 as usize);
    let fee_rate = ctx.services.database.config.exchange_fee;
    let manifest = quote_fill(manifest_cash, rate, fee_rate);
    let waiting = quote_fill(ordinary.max(0), rate, fee_rate);
    let quoted = manifest.destination.checked_add(waiting.destination)?;
    let from = Account::InternationalReserve(pair.0).spendable(&ctx.world)?;
    let to = Account::InternationalReserve(pair.1).spendable(&ctx.world)?;
    from.checked_add(manifest.source)?
        .checked_add(waiting.source)?;
    if quoted > to.min(budget.available(pair)) {
        return None;
    }
    Some(Settlement {
        pair,
        rate,
        fee_rate,
        manifest,
        waiting,
    })
}

/// Apply both preflighted FX legs at the one HQ boundary. No posting is made on a failed preflight.
pub(super) fn complete(ctx: &mut SimContext, group: i32, movement: &Move) -> bool {
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let Some(mut settlement) = preflight(ctx, &budget, group, movement) else {
        budget.put_back(&mut ctx.world);
        return false;
    };

    let turn = ctx.turn();
    let group_account = Account::Group(group);
    let payers = [Account::RelocationCash(movement.wallet), group_account];
    settlement.keep_rests(&mut RestrictedLedger(&mut ctx.world), payers, turn);
    let waiting = settlement.waiting.source;
    change_locations(ctx, group, movement, usize::from(waiting > 0));
    let waiting_wallet = (waiting > 0).then(|| {
        let id = relocations_mut(&mut ctx.world).wallet(group, movement.origin);
        assert_eq!(
            relocation_transfer(
                &mut ctx.world,
                group_account,
                Account::RelocationCash(id),
                waiting,
                TransferKind::Transfer
            ),
            waiting
        );
        id
    });
    update_nodes(&mut ctx.world, group, movement);

    let manifest_net = settlement.manifest.destination - settlement.manifest.fee;
    let mut ledger = RestrictedLedger(&mut ctx.world);
    let payment = |id, amount| ExchangePayment {
        pair: settlement.pair,
        payer: Account::RelocationCash(id),
        payee: group_account,
        amount,
        destination_limit: i64::MAX,
        rate: settlement.rate,
        fee_rate: settlement.fee_rate,
        fee_payer: FeePayer::Recipient,
        kind: TransferKind::Transfer,
        turn,
    };
    if settlement.manifest.source > 0 {
        budget.post_fill(
            &mut ledger,
            payment(movement.wallet, settlement.manifest.source),
            &settlement.manifest,
        );
    }
    if let Some(id) = waiting_wallet {
        budget.post_fill(&mut ledger, payment(id, waiting), &settlement.waiting);
    }
    budget.put_back(&mut ctx.world);
    let received = distribute_rows(&mut ctx.world, group_account, movement, manifest_net);
    if settlement.pair.0 != settlement.pair.1 {
        // The fee of a wallet: its coins at the rate, less what the row got.
        let fees: Vec<_> = movement
            .moving_home
            .iter()
            .map(|row| {
                let (coins, got) = received.get(row).copied().unwrap_or_default();
                (*row, settlement.rate.mul_int(coins) - got)
            })
            .collect();
        let rate = (settlement.rate, settlement.pair.1);
        convert_accounts(&mut ctx.world, group, rate, &fees);
        convert_costs(&mut ctx.world, group, settlement.rate);
    }
    true
}

fn change_locations(ctx: &mut SimContext, group: i32, movement: &Move, old_group_postings: usize) {
    let week = ctx.turn();
    let world = &mut ctx.world;
    let account = Account::Group(group);
    world
        .journal
        .record_relocation_location(account, movement.origin, old_group_postings);
    relocations_mut(world).note_location(account, week, movement.origin);
    for &row in &movement.moving_home {
        let previous = world.get::<AgentTable>().home[row as usize];
        if previous != movement.destination {
            let account = Account::Merchant(row);
            world
                .journal
                .record_relocation_location(account, previous, 0);
            relocations_mut(world).note_location(account, week, previous);
        }
    }
}

fn update_nodes(world: &mut WorldState, group: i32, movement: &Move) {
    world.get_mut::<GroupTable>().node[group as usize] = movement.destination;
    if let Some(metadata) = world
        .get_mut::<ContractTable>()
        .intermediation
        .groups
        .get_mut(&group)
    {
        metadata.headquarters = movement.destination;
    }
    let agents = world.get_mut::<AgentTable>();
    for &row in &movement.moving_home {
        agents.home[row as usize] = movement.destination;
    }
}

/// The coins each row had in the wallet and what it got for them.
fn distribute_rows(
    world: &mut WorldState,
    group: Account,
    movement: &Move,
    net: i64,
) -> BTreeMap<i32, (i64, i64)> {
    let principal = movement.cash_remaining();
    let mut received = BTreeMap::new();
    if principal == 0 {
        return received;
    }
    for item in &movement.manifest {
        let Some(owner @ Account::Merchant(row)) = item.cash_owner else {
            continue;
        };
        // Each wallet retains its pro-rata share of the company's converted manifest after fees.
        let allowance = (i128::from(net) * i128::from(item.total) / principal) as i64;
        assert_eq!(
            transfer(world, group, owner, allowance, TransferKind::Transfer),
            allowance
        );
        received.insert(row, (item.total, allowance));
    }
    received
}

/// Coins a moving row got after its wallet was packed join it, so that no coin changes its
/// currency unconverted.
pub(super) fn pack_late_coins(world: &mut WorldState, movement: &mut Move) {
    for row in movement.moving_home.clone() {
        let owner = Account::Merchant(row);
        let coins = owner.spendable(world).unwrap_or(0).max(0);
        if coins == 0 {
            continue;
        }
        let wallet = Account::RelocationCash(movement.wallet);
        let moved = relocation_transfer(world, owner, wallet, coins, TransferKind::Transfer);
        let mut items = movement.manifest.iter_mut();
        if let Some(item) = items.find(|item| item.cash_owner == Some(owner)) {
            item.total += moved;
            item.arrived += moved;
            continue;
        }
        movement.manifest.push(ManifestItem {
            cash_owner: Some(owner),
            stock: None,
            unit_value: 1,
            total: moved,
            waiting: 0,
            arrived: moved,
            returned: 0,
        });
    }
}

pub(super) fn relocations_mut(world: &mut WorldState) -> &mut Relocations {
    &mut world.get_mut::<ContractTable>().relocations
}
