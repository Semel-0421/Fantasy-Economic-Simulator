use fes_sim::{
    PlayerCommand, SimEventRecord, Simulation, agents::share_capital::ShareIssuer, stats::Account,
};
use serde_json::{Value, json};

pub(crate) fn has_receipt(order: &PlayerCommand) -> bool {
    matches!(
        order,
        PlayerCommand::MoveGuildHallCargo { .. }
            | PlayerCommand::RepayLoan { .. }
            | PlayerCommand::BuyShip
            | PlayerCommand::Exchange { .. }
            | PlayerCommand::SellBankShare { .. }
            | PlayerCommand::SellCompanyShare { .. }
    )
}

pub(crate) fn receipt(order: &PlayerCommand, events: &[SimEventRecord]) -> Option<Value> {
    events.iter().find_map(|event| match (order, event) {
        (PlayerCommand::MoveGuildHallCargo { guild, good, quantity, to_hall }, SimEventRecord::GuildHallCargoMoved(e))
            if (*guild, *good, *quantity, *to_hall) == (e.guild, e.good, e.requested, e.to_hall) =>
            Some(json!({"requested":e.requested,"moved":e.moved,"sourceBefore":e.source_before,
                "sourceAfter":e.source_after,"destinationAfter":e.destination_after,"toHall":e.to_hall})),
        (PlayerCommand::RepayLoan { lender, amount }, SimEventRecord::PlayerLoanPayment(e))
            if (*lender,*amount) == (e.lender,e.requested) =>
            Some(json!({"requested":e.requested.to_string(),"paid":e.paid.to_string(),
                "before":e.before.to_string(),"after":e.after.to_string(),"continent":e.continent})),
        (PlayerCommand::BuyShip, SimEventRecord::ShipBought(e)) =>
            Some(json!({"price":e.price.to_string(),"continent":e.continent,"seized":e.seized,
                "clearingContinent":e.clearing_continent,"cleared":e.cleared.to_string(),
                "offset":e.offset.to_string(),"refund":e.refund.to_string()})),
        (PlayerCommand::Exchange { from_continent, to_continent, amount }, SimEventRecord::CoinsExchanged(e))
            if (*from_continent,*to_continent,*amount) == (e.from_continent,e.to_continent,e.paid) =>
            Some(json!({"fromContinent":e.from_continent,"toContinent":e.to_continent,
                "paid":e.paid.to_string(),"received":e.received.to_string(),"fee":e.fee.to_string()})),
        (order, SimEventRecord::PlayerEquitySale(e)) => {
            let (issuer, count) = match *order {
                PlayerCommand::SellCompanyShare { company, count } => (ShareIssuer::Company(company), count),
                PlayerCommand::SellBankShare { bank, count } => (ShareIssuer::Bank(bank), count),
                _ => return None,
            };
            if issuer.code() != (e.issuer_kind, e.issuer) || count != e.requested {
                return None;
            }
            let (destination, account) = match (e.account, e.fund) {
                _ if e.coins == 0 => ("none", None),
                (_, Some((bank, _, _))) => ("fund", Some(bank)),
                (Account::NationalCustody(nation), _) => ("national", Some(nation)),
                (Account::BankVault(bank), _) => ("bank", Some(bank)),
                _ => ("wallet", None),
            };
            Some(json!({"requested":e.requested.to_string(),"coins":e.coins.to_string(),"continent":e.continent,
                "filled":e.filled.to_string(),"destination":destination,"account":account,
                "credited":e.credited.to_string(),
                "fundAmount":e.fund.map(|(_, _, coins)| coins.to_string()),
                "fundUnits":e.fund.map(|(_, units, _)| units.to_string())}))
        }
        _ => None,
    })
}

pub(crate) fn report_receipt(order: &PlayerCommand, events: &[SimEventRecord]) -> Option<Value> {
    let applied = events.iter().rposition(|event| {
        matches!(event, SimEventRecord::CommandApplied { command: Some(cmd), .. } if cmd == order)
    })?;
    let prior = &events[..applied];
    let start = prior
        .iter()
        .rposition(|event| {
            matches!(
                event,
                SimEventRecord::CommandApplied { .. } | SimEventRecord::CommandRejected { .. }
            )
        })
        .map_or(0, |index| index + 1);
    receipt(order, &prior[start..])
}

pub(super) fn road_quote(game: &Simulation, destination: i32) -> Option<Value> {
    use fes_sim::commands::{
        places::BuildRoad,
        support::{local_continent, player},
    };
    let ctx = game.context();
    let (estimate, staged) = BuildRoad { destination }.quote(ctx)?;
    Some(
        json!({"from":player(ctx).node,"to":destination,"estimate":estimate.to_string(),"staged":staged,
        "continent":local_continent(ctx),"weeks":ctx.services.database.config.road_build_weeks}),
    )
}

pub(crate) fn road_week(e: &fes_sim::agents::sites::PlayerRoadWeek) -> Value {
    json!({"from":e.from,"to":e.to,"estimate":e.estimate.to_string(),
        "staged":e.staged,"continent":e.continent,"paid":e.paid.to_string(),
        "reserved":e.reserved.to_string(),
        "steps":e.steps,"weeks":e.weeks,"remaining":e.remaining.to_string(),
        "givenUp":e.given_up})
}

pub(super) fn road_receipt(events: &[SimEventRecord], from: i32, to: i32) -> Option<Value> {
    events.iter().find_map(|event| match event {
        SimEventRecord::PlayerRoadWeek(e) if e.from == from && e.to == to => Some(road_week(e)),
        _ => None,
    })
}
