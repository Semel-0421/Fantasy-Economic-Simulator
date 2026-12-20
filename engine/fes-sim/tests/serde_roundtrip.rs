//! Front-end plain data (commands, events, views) survives a JSON round trip.
#![cfg(feature = "serde")]
use crate::common;

use common::build_sample;
use fes_sim::agents::private_banks::BankPolicy;
use fes_sim::agents::travel::PlayerArrived;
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
    round_trip(&PlayerCommand::RepurposeFacility {
        facility: 3,
        def_key: "mill".to_string(),
    });
    round_trip(&PlayerCommand::BuyPlot);
}

/// Every command of the private banks, as its command object and back, and as JSON and back. The
/// ones a later package builds are refused with a code and change nothing.
#[test]
fn private_bank_commands_round_trip() {
    use fes_sim::RejectCode::NotOffered;
    use PlayerCommand as P;
    let mut sim = build_sample(&[]);
    let hash = sim.world_hash();
    let (bank, amount) = (3, 100);
    let offered = [
        P::PrivateBankTransfer { bank, amount },
        P::SetMainBank { nation: 1, bank },
    ];
    let later = [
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
        P::BuyBankShare { bank, count: 5 },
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
    ];
    for command in offered.iter().chain(&later) {
        round_trip(command);
        let object = command.clone().into_command();
        let back = PlayerCommand::from_command(object.as_ref());
        assert_eq!(back.as_ref(), Some(command));
    }
    for command in later {
        let object = command.into_command();
        let refusal = object.validate(sim.context()).reject().expect("a refusal");
        assert_eq!(refusal.code, NotOffered);
        object.apply(sim.context_mut());
    }
    assert_eq!(sim.world_hash(), hash);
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
fn views_of_a_running_world_round_trip() {
    let mut sim = build_sample(&[]);
    let report = sim.step().expect("step");
    for e in &report.events {
        round_trip(e);
    }
    let ctx = sim.context();
    round_trip(&views::coinage(ctx));
    round_trip(&views::metals(ctx));
    round_trip(&views::purse(ctx));
    round_trip(&views::cargo(ctx));
    round_trip(&views::contracts(ctx));
    round_trip(&views::shares(ctx));
    round_trip(&views::licences(ctx));
    round_trip(&views::statement(ctx));
}
