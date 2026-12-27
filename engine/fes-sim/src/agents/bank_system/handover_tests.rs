use super::auction_title_tests::Rig;
use super::*;

#[test]
fn probe_turn() {
    for loan in [false, true] {
        let mut rig = Rig::new();
        let f = rig.f;
        let w = &mut rig.sim.context_mut().world;
        println!(
            "owner {} group {} family {} turn {}",
            w.get::<FacilityTable>().owner[f],
            w.get::<FacilityTable>().group[f],
            rig.family,
            w.get::<crate::SimClock>().turn
        );
        if loan {
            let a = w.get_mut::<AuctionTable>();
            a.remove_row_swap_back(0);
            let t = w.get_mut::<FacilityTable>();
            t.owner[f] = OWNER_NPC;
            t.cash[f] = -1_000_000;
            t.negative_cash_weeks[f] = 100;
            w.get_mut::<super::super::NpcLoanTable>()
                .add(f as i32, 0, 1000, 1);
        }
        rig.sim.step().unwrap();
        let w = rig.sim.world();
        println!(
            "after owner {} group {} auctions {}",
            w.get::<FacilityTable>().owner[f],
            w.get::<FacilityTable>().group[f],
            w.get::<AuctionTable>().count()
        );
        for (i, g) in w.journal.goods().iter().enumerate() {
            if g.seller == rig.seller() {
                println!("goods {i} {g:?}");
            }
        }
        for t in w.journal.title_changes(0) {
            println!(
                "{:?}",
                (
                    t.facility,
                    t.owner,
                    t.group,
                    t.follows(crate::stats::Lane::Goods, 0)
                )
            );
        }
        for (i, g) in w.journal.records().iter().enumerate() {
            if g.payer == rig.seller() || g.payee == rig.seller() {
                println!("cash {i} {g:?}");
            }
        }
    }
}
