//! A carrier's markup costs no pair its contract (T1).
use super::*;
use crate::agents::contract_system::tests::with_signer;
use crate::agents::dispositions::Dispositions;

const CAUTIOUS: u8 = 0;
const BOLD: u8 = 2;

/// From every market with goods to spare to every other market of the good.
fn routes(s: &Signer<'_>) -> Vec<ContractRoute> {
    let markets = s.markets();
    let least = s.db().config.contract_min_stock;
    let sellers = (0..markets.cell_count()).filter(|&from| markets.owned_units(from) >= least);
    let routes = sellers.flat_map(|from| {
        let good = markets.cell_good[from];
        let buyers = (0..markets.cell_count()).filter(move |&to| markets.cell_good[to] == good);
        buyers
            .filter(move |&to| to != from)
            .map(move |to| ContractRoute {
                from_cell: from as i32,
                to_cell: to as i32,
                from_node: markets.market_for_cell(from),
                to_node: markets.market_for_cell(to),
            })
    });
    routes.collect()
}

#[test]
fn no_pair_loses_its_contract_to_a_markup() {
    with_signer(1, |s| {
        let kinds = &s.ctx.world.get::<GroupTable>().kind;
        let carriers = (0..kinds.len()).filter(|&group| kinds[group] == KIND_CARRIER);
        let carriers: Vec<_> = carriers.map(|group| group as i32).collect();
        let routes = routes(s);
        let mut unit_costs = |style| {
            for &carrier in &carriers {
                let types = s.ctx.world.get_mut::<Dispositions>();
                types.set_style(carrier, style);
            }
            let db = std::sync::Arc::make_mut(&mut s.ctx.services.database);
            db.config.dispositions.markup_permille[usize::from(CAUTIOUS)] = 1_000_000;
            let plan = |&route: &ContractRoute| {
                let plan = s.plan_pair(route, &mut FreshCosts::default());
                plan.map(|plan| plan.unit_cost)
            };
            routes.iter().map(plan).collect::<Vec<_>>()
        };
        let bold = unit_costs(BOLD);
        let greedy = unit_costs(CAUTIOUS);
        let mut dearer = 0;
        for (bold, greedy) in bold.into_iter().zip(greedy) {
            assert_eq!(bold.is_some(), greedy.is_some());
            assert!(bold <= greedy);
            dearer += usize::from(bold < greedy);
        }
        assert!(dearer > 0, "no pair hires a firm");
    });
}

/// Whether the side can sign at all; if so, it settles for the most it can give.
fn settles(s: &Signer<'_>, route: ContractRoute, base: Terms, delivery: DeliveryTerm) -> bool {
    const DEAR: i64 = 1 << 40;
    let settle = |least, asked| {
        let ask = FreightAsk { least, asked };
        let side = s.settle(route, base, delivery, Side::unbooked(ask, base.term));
        (side.cost, side.terms.is_some())
    };
    let (most, signs) = settle(1, DEAR);
    if signs {
        assert_eq!(settle(1, most), (most, true));
        assert_eq!(settle(most, DEAR), (most, true));
        assert_eq!(settle(most + 1, DEAR), (most + 1, false));
    }
    signs
}

#[test]
fn a_side_settles_for_the_highest_freight_at_which_it_can_sign() {
    with_signer(1, |s| {
        let agreed = |route| Some((route, s.agree_terms(route, 0, 1)?));
        let agreed: Vec<_> = routes(s).into_iter().filter_map(agreed).collect();
        for delivery in [DeliveryTerm::SupplierCarries, DeliveryTerm::BuyerCarries] {
            let signed = agreed
                .iter()
                .filter(|&&(route, base)| settles(s, route, base, delivery));
            assert!(signed.count() > 0, "{delivery:?}");
        }
    });
}
