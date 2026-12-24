use super::{
    scene, Account, ContractSystem, ContractTable, DeliveryTerm, MarketStore, SimClock, System,
};
use super::{BUYER, SELLER};

#[test]
fn rejected_buyer_leg_keeps_the_goods_and_cash_at_the_source() {
    for detailed in [true, false] {
        let mut s = scene(detailed, 1, 4, 100_000);
        s.sim.context_mut().world.get_mut::<SimClock>().turn = 1;
        let id = s.contract(DeliveryTerm::BuyerCarries, 4, 1, 0);
        let balances = (s.cash(BUYER), s.cash(SELLER));
        let ctx = s.sim.context_mut();
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .next_contract_id = i32::MAX - 1;

        ContractSystem::default().execute(ctx).unwrap();

        assert_eq!((s.cash(BUYER), s.cash(SELLER)), balances);
        let markets = s.sim.world().get::<MarketStore>();
        assert_eq!(markets.owned_by(s.cell, Account::Group(SELLER)), 4);
        assert_eq!(markets.owned_by(s.cell, Account::Group(BUYER)), 0);
        let terms = &s.world_contracts().intermediation.supply[&id];
        assert!(terms.dispatch_schedule.is_empty());
        assert!(terms.settlements.is_empty());
        assert!(terms.title_events.is_empty());
        assert_eq!(terms.offered_unsent_units, 4);
    }
}
