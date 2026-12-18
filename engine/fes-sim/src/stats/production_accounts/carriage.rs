use super::{Observation, ProductionClass};
use crate::agents::ContractTable;
use crate::economy::CurrencyState;
use crate::stats::{Account, Journal, TransferKind};
use crate::world::{NodeTable, WorldState};
use fes_core::Fx;

fn posting_rates<'a>(
    journal: &'a Journal,
    closing: &'a [Fx],
    index: usize,
    accrual: bool,
) -> &'a [Fx] {
    let spans = &journal.rate_spans;
    spans
        .get(spans.partition_point(|span| {
            let end = if accrual { span.accruals } else { span.cash };
            end <= index
        }))
        .map_or(closing, |span| span.rates.as_slice())
}

pub(in crate::stats) fn record_carriage_week(world: &mut WorldState, nodes: &NodeTable, week: i32) {
    if world.try_get::<ContractTable>().is_none() {
        return;
    }
    let mut period = std::mem::take(&mut world.production_evidence.current);
    let table = world.get::<ContractTable>();
    let journal = &world.journal;
    let closing = &world.get::<CurrencyState>().exchange_rate;
    for (&index, delivery) in journal.freight_services.iter().rev() {
        let entry = &journal.accruals()[index];
        if entry.week != week {
            break;
        }
        let node = entry.payee.node(world);
        period.record_in_currency(
            nodes,
            posting_rates(journal, closing, index, true),
            (node, -1),
            delivery.currency,
            Observation::coins(ProductionClass::TransportOutput, entry.amount),
        );
    }
    for (index, entry) in journal
        .records()
        .iter()
        .enumerate()
        .rev()
        .take_while(|(_, entry)| entry.turn == week)
    {
        let (node, class) = match entry.kind {
            TransferKind::CarriageFreight if matches!(entry.payee, Account::Group(_)) => {
                (entry.payee.node(world), ProductionClass::TransportPaid)
            }
            TransferKind::RouteFee
            | TransferKind::Upkeep
            | TransferKind::EscortFee
            | TransferKind::StorageFee
            | TransferKind::Premium
            | TransferKind::FxFee => {
                let Some(carrier) = journal
                    .carriage_links
                    .get(&index)
                    .into_iter()
                    .flatten()
                    .find_map(|&(contract, _)| {
                        let terms = table.intermediation.carriage.get(&contract)?;
                        let row = table.detailed_carriage.get(&contract)?.row;
                        (entry.payer == terms.carrier || entry.payer == Account::Merchant(row))
                            .then_some(terms.carrier)
                    })
                else {
                    continue;
                };
                (carrier.node(world), ProductionClass::TransportIntermediate)
            }
            _ => continue,
        };
        let actual = if class == ProductionClass::TransportPaid {
            entry.payee
        } else {
            entry.payer
        };
        let currency = nodes.continent[actual.node(world) as usize];
        period.record_in_currency(
            nodes,
            posting_rates(journal, closing, index, false),
            (node, -1),
            currency,
            Observation::coins(class, entry.amount),
        );
    }
    world.production_evidence.current = period;
}
