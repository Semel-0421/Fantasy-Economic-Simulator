//! Front-end plain data (commands, events, views) survives a JSON round trip.
#![cfg(feature = "serde")]
use crate::common;

use common::build_sample;
use fes_sim::agents::private_banks::BankPolicy;
use fes_sim::agents::receipts::{ReceiptId, ReceiptStatus, Side};
use fes_sim::agents::travel::PlayerArrived;
use fes_sim::commands::securities::SharesSold;
use fes_sim::views::BankView;
use fes_sim::{views, PlayerCommand, SimEventRecord};
use serde::{de::DeserializeOwned, Serialize};
use std::fmt::Debug;

fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let json = serde_json::to_string(value).expect("serialize");
    let back: T = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(value, &back, "{json}");
}

#[test]
fn player_commands_round_trip() {
    round_trip(&PlayerCommand::Exchange {
        from_continent: 0,
        to_continent: 1,
        amount: 500,
    });
    round_trip(&PlayerCommand::ChangeMethod {
        facility: 3,
        method: 2,
    });
    round_trip(&PlayerCommand::RepurposeFacility {
        facility: 3,
        def_key: "mill".to_string(),
    });
    round_trip(&PlayerCommand::BuyPlot);
    let (good, quantity) = (3, 5);
    round_trip(&PlayerCommand::ShowGoods { good, quantity });
    round_trip(&PlayerCommand::TakeBackTreasure { good, quantity });
}

/// Every command of the private banks, as its command object and back, and as JSON and back.
#[test]
fn private_bank_commands_round_trip() {
    use PlayerCommand as P;
    let (bank, amount) = (3, 100);
    let offered = [
        P::PrivateBankTransfer { bank, amount },
        P::SetMainBank { nation: 1, bank },
        P::SendMoneyOrder { to_node: 2, amount },
        P::OpenTermDeposit {
            bank,
            term_weeks: 26,
            amount,
        },
        P::BuyFundUnits {
            bank,
            coins: amount,
        },
        P::RedeemFundUnits { bank, units: 4 },
        P::BuyHoard {
            bank,
            coins: amount,
        },
        P::SellHoard {
            bank,
            issuer: 1,
            fineness: 900,
            coins: amount,
        },
        P::BuyBankShare { bank, count: 5 },
        P::BuyCompanyShare {
            company: 9,
            count: 7,
        },
        P::SellCompanyShare {
            company: 9,
            count: 3,
        },
        P::SellBankShare { bank, count: 5 },
        P::SetBankPolicy {
            bank,
            policy: BankPolicy {
                term_margin_permille: 1,
                loan_rate_offset_permille: -2,
                dividend_permille: 3,
                invest_share_permille: 4,
            },
        },
        P::TakeUpRight {
            issuer_kind: 1,
            issuer: 3,
            count: 2,
        },
    ];
    for command in &offered {
        round_trip(command);
        let object = command.clone().into_command();
        let back = PlayerCommand::from_command(object.as_ref());
        assert_eq!(back.as_ref(), Some(command));
    }
}

#[test]
fn the_private_banks_view_round_trips() {
    let bank = BankView {
        holders: vec![(-1, 5)],
        terms: vec![(26, fes_core::Fx::ONE)],
        buckets: vec![(30, 1, 2)],
        ..Default::default()
    };
    round_trip(&views::PrivateBanksView {
        banks: vec![bank],
        ..Default::default()
    });
}

fn receipt_view(side: Side, status: ReceiptStatus) -> views::ReceiptView {
    views::ReceiptView {
        id: ReceiptId(7),
        turn: 3,
        market_key: "port".to_string(),
        good: 2,
        side,
        requested: 10,
        filled: 6,
        fills: vec![(4, 12, 0), (2, 13, 0)],
        gross: 74,
        buyer_costs: 3,
        seller_charges: 0,
        tax: 1,
        net: -78,
        wallet: vec![(0, -48)],
        deposit: 30,
        basis: (side == Side::Buy).then_some((78, 0)),
        status,
    }
}

#[test]
fn the_receipt_view_round_trips() {
    assert_eq!(
        serde_json::to_string(&receipt_view(Side::Buy, ReceiptStatus::Open)).unwrap(),
        concat!(
            r#"{"id":7,"turn":3,"market_key":"port","good":2,"side":"Buy","requested":10,"#,
            r#""filled":6,"fills":[[4,12,0],[2,13,0]],"gross":74,"buyer_costs":3,"#,
            r#""seller_charges":0,"tax":1,"net":-78,"wallet":[[0,-48]],"deposit":30,"#,
            r#""basis":[78,0],"status":"Open"}"#,
        )
    );
    for side in [Side::Buy, Side::Sell] {
        for status in [
            ReceiptStatus::Open,
            ReceiptStatus::Cancelled,
            ReceiptStatus::Closed,
        ] {
            round_trip(&receipt_view(side, status));
        }
    }
}

/// Both results of `apply_now`: a receipt (or none) with its events, and a refusal.
#[test]
fn the_apply_outcome_round_trips() {
    use fes_sim::{ApplyOutcome, RejectCode, RejectReason};
    let applied = SimEventRecord::CommandApplied {
        command: Some(PlayerCommand::BuyShip),
        turn: 4,
    };
    for result in [Ok(Some(ReceiptId(11))), Ok(None)] {
        round_trip(&ApplyOutcome {
            result,
            events: vec![applied.clone()],
            replayed: false,
            events_expired: false,
        });
    }
    let refused = ApplyOutcome {
        result: Err(RejectReason::new(
            RejectCode::NoFunds,
            &[("need", 120), ("have", 80)],
            "not enough money",
        )),
        events: Vec::new(),
        replayed: true,
        events_expired: true,
    };
    round_trip(&refused);
    assert_eq!(
        serde_json::to_string(&refused).unwrap(),
        concat!(
            r#"{"result":{"Err":{"code":"NoFunds","args":[["need",120],["have",80]],"#,
            r#""text":"not enough money"}},"events":[],"replayed":true,"events_expired":true}"#,
        )
    );
}

#[test]
fn the_command_preview_round_trips() {
    use fes_sim::{preview::CommandPreview, RejectCode, RejectReason};
    let preview = CommandPreview {
        error: Some(RejectReason::new(
            RejectCode::NoFunds,
            &[("need", 5)],
            "short",
        )),
        purse: views::PurseView {
            node: 1,
            on_the_road: false,
            local_continent: 0,
            coins: vec![2],
            travel_destination: -1,
            arrival_turn: -1,
            deposits: vec![],
            loans: vec![],
            bonds: vec![],
        },
        cargo: views::CargoView {
            cart: vec![],
            warehouses: vec![],
            ship_owned: false,
            ship_docked_at: -1,
        },
        stock: vec![(3, 7)],
        consignments: vec![],
        trades: vec![],
        consignment_changes: vec![],
        share_sales: vec![],
    };
    round_trip(&preview);
    assert_eq!(
        serde_json::to_string(&preview).unwrap(),
        concat!(
            r#"{"error":{"code":"NoFunds","args":[["need",5]],"text":"short"},"#,
            r#""purse":{"node":1,"on_the_road":false,"local_continent":0,"coins":[2],"travel_destination":-1,"#,
            r#""arrival_turn":-1,"deposits":[],"loans":[],"bonds":[]},"#,
            r#""cargo":{"cart":[],"warehouses":[],"ship_owned":false,"ship_docked_at":-1},"#,
            r#""stock":[[3,7]],"consignments":[],"trades":[],"consignment_changes":[]}"#,
        )
    );
    let sold = SharesSold {
        facility: 1,
        requested: 5,
        to_group: 2,
        to_households: 1,
        price: 100,
        coins: 300,
        continent: 0,
        turn: 9,
    };
    round_trip(&CommandPreview {
        share_sales: vec![sold],
        ..preview
    });
    round_trip(&SimEventRecord::SharesSold(sold));
}

#[test]
fn event_records_round_trip() {
    round_trip(&SimEventRecord::PlayerArrived(PlayerArrived {
        node: 4,
        turn: 9,
    }));
    round_trip(&SimEventRecord::CommandRejected {
        command: Some(PlayerCommand::BuyShip),
        code: fes_sim::RejectCode::Other,
        args: Vec::new(),
        reason: "no money".to_string(),
        turn: 2,
    });
}

#[test]
fn what_is_shown_of_companies_round_trips() {
    use fes_sim::agents::companies::{
        CompanyBankrupt, CompanyClosed, CompanyFounded, CompanyKind, CompanyState,
    };
    use fes_sim::stats::Account;
    use views::{CompanyView, OwnerView};
    let (company, node) = (40, 4);
    let holders = [
        Account::Noble(node),
        Account::Merchant(7),
        Account::Group(3),
    ];
    let kinds = [
        CompanyKind::General,
        CompanyKind::LimitedPartnership,
        CompanyKind::LimitedCompany,
        CompanyKind::JointStock,
    ];
    for kind in kinds {
        round_trip(&SimEventRecord::CompanyFounded(CompanyFounded {
            company,
            kind,
            node,
            facility: 12,
            owners: holders.map(|holder| (holder, 60_000)).to_vec(),
        }));
    }
    round_trip(&SimEventRecord::CompanyBankrupt(CompanyBankrupt {
        company,
        proceeds: 7,
        paid: 6,
        lost: 5,
        by_members: 4,
    }));
    let paid_out = 9;
    round_trip(&SimEventRecord::CompanyClosed(CompanyClosed {
        company,
        paid_out,
    }));
    let states = [
        CompanyState::Open,
        CompanyState::WindingUp,
        CompanyState::Bankrupt,
    ];
    for (state, price) in states.into_iter().zip([Some(12), None, None]) {
        round_trip(&CompanyView {
            node,
            kind: CompanyKind::JointStock,
            state,
            owners: vec![OwnerView {
                holder: holders[0],
                amount: 500,
                permille: 1_000,
            }],
            price,
        });
    }
}

#[test]
fn what_is_shown_of_buildings_round_trips() {
    use fes_sim::agents::buildings::{BuildingFinished, BuildingLost};
    use fes_sim::agents::sites::WorkGivenUp;
    use views::{ChestView, MapWorkHolder, NextWork, Rest, SiteView, Why};
    let (kind, place, turn) = (6, 4, 30);
    let finished = BuildingFinished { kind, place, turn };
    round_trip(&SimEventRecord::BuildingFinished(finished));
    round_trip(&SimEventRecord::BuildingLost(BuildingLost {
        kind,
        place,
        turn,
    }));
    let from = place;
    round_trip(&SimEventRecord::WorkGivenUp(WorkGivenUp {
        kind,
        from,
        turn,
    }));
    for rest in [Rest::Coins, Rest::Material, Rest::None] {
        round_trip(&SiteView {
            kind,
            place,
            holder: MapWorkHolder::House(3),
            steps: 2,
            weeks: 16,
            lacks: vec![(12, 40), (15, 7)],
            rest,
        });
    }
    round_trip(&ChestView {
        coins: 70,
        room: 500,
        given: 90,
        paid: 20,
    });
    let reasons = [
        Why::Hunger(899),
        Why::Discontent(410),
        Why::Payback(6),
        Why::Copies(17),
        Why::Rival(250_000),
        Why::Road,
    ];
    for why in reasons {
        round_trip(&NextWork {
            kind,
            saved: 1_234,
            price: 500_000,
            why,
        });
    }
}

#[test]
fn views_of_a_running_world_round_trip() {
    let mut sim = build_sample(&[]);
    let report = sim.step().expect("step");
    for e in &report.events {
        round_trip(e);
    }
    let ctx = sim.context();
    round_trip(&views::coinage(ctx));
    round_trip(&views::fiscal(ctx));
    round_trip(&views::credibility(ctx));
    round_trip(&views::metals(ctx));
    round_trip(&views::purse(ctx));
    round_trip(&views::cargo(ctx));
    round_trip(&views::contracts(ctx));
    round_trip(&views::shares(ctx));
    round_trip(&views::licences(ctx));
    round_trip(&views::statement(ctx));
    round_trip(&views::dispositions(ctx));
    round_trip(&views::map_tiles(ctx));
    round_trip(&views::settlement(&sim).expect("at a node"));
    round_trip(&views::sites(ctx));
}
