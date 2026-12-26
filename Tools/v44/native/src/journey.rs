//! Travel uses the engine's automatic arrival. The session owns rollback on errors.
use crate::trade::amount;
use fes_sim::{
    SimEventRecord, Simulation, TurnReport,
    commands::{
        Command,
        journey::PlannedJourney,
        travel::{LOSS_CARGO, LOSS_CASH, Travel, WaitOnRoad, try_quote},
    },
    context::SimContext,
    views::{self, TripQuoteView},
    world::{Criterion, RouteTable},
};
use serde_json::{Value, json};

pub fn view(ctx: &SimContext) -> Value {
    let p = views::purse(ctx);
    let active = p.travel_destination >= 0;
    // Arrival runs after commands on the due turn. Count that step as well.
    let remaining = if active {
        (p.arrival_turn - ctx.turn()).max(0) + 1
    } else {
        0
    };
    json!({
        "active":active,"automatic":true,
        "waitLimit":WaitOnRoad.validate(ctx).reject().map(|reason|reason.code.as_str()),
        "destination":active.then_some(p.travel_destination),
        "arrivalWeek":active.then_some(p.arrival_turn+1),"remaining":remaining,
        "wallets":p.coins.into_iter().map(amount).collect::<Vec<_>>(),
        "localContinent":p.local_continent
    })
}

pub fn known_quotes(sim: &Simulation) -> Vec<Value> {
    views::known_quotes(sim)
        .into_iter()
        .map(|market| {
            let prices: Vec<_> = market
                .prices
                .into_iter()
                .map(|(good, price)| json!({"good":good,"price":price}))
                .collect();
            json!({"node":market.node,"currency":market.currency,"seenWeek":market.seen_turn+1,
            "weeksAgo":market.weeks_ago,"prices":prices})
        })
        .collect()
}

pub fn settlement(sim: &Simulation) -> Result<Value, String> {
    use views::{PlaceAction, PlaceKind};
    let town = match views::settlement(sim) {
        Ok(town) => town,
        Err(reason) if reason.code == fes_sim::commands::RejectCode::RemoteNode => {
            return Ok(Value::Null);
        }
        Err(reason) => return Err(reason.text),
    };
    let places:Vec<_>=town.places.into_iter().map(|place|{
        let kind=match place.kind {
            PlaceKind::Bank=>"bank",PlaceKind::Facility=>"facility",PlaceKind::Guild=>"guild",PlaceKind::Land=>"land"
        };
        let actions:Vec<_>=place.actions.into_iter().map(|(action,code)|{
            let name=match action {
                PlaceAction::Deposit=>"deposit", PlaceAction::Withdraw=>"withdraw",
                PlaceAction::BuyFacility=>"buyFacility", PlaceAction::JoinGuild=>"joinGuild",
                PlaceAction::BuyPlot=>"buyPlot", PlaceAction::SellPlot=>"sellPlot"
            };
            json!({"action":name,"code":code.map(|c|c.as_str())})
        }).collect();
        json!({"key":place.key,"kind":kind,"ownedByPlayer":place.owned_by_player,"actions":actions})
    }).collect();
    Ok(
        json!({"nodeKey":town.node_key,"market":town.market,"bankBranch":town.bank_branch,"places":places}),
    )
}

pub fn events(report: &TurnReport) -> Value {
    Value::Array(report.events.iter().filter_map(|event| match event {
        SimEventRecord::TripStarted(t) => Some(json!({
            "kind":"departure","week":t.turn+1,"destination":t.destination,
            "arrivalWeek":t.arrival_turn+1,"departureCost":amount(t.paid.departure_cost()),
            "feeContinent":t.paid.fee_continent,"toll":amount(t.paid.toll),"tollContinent":t.paid.toll_continent
        })),
        SimEventRecord::JourneyStarted(t) => {
            let toll = report.events.iter().filter_map(|event| match event {
                SimEventRecord::TollPaid(row) if row.turn == t.turn => Some(row.coins),
                _ => None,
            }).sum();
            Some(json!({
                "kind":"departure","week":t.turn+1,"destination":t.destination,
                "arrivalWeek":t.arrival_turn+1,
                "departureCost":amount(t.carriage+t.base_fee+t.guards+t.insurance),
                "feeContinent":t.currency,"toll":amount(toll),"tollContinent":t.currency
            }))
        }
        SimEventRecord::PlayerArrived(t) => Some(json!({
            "kind":"arrival","week":t.turn+1,"destination":t.node
        })),
        SimEventRecord::TripEncounter(t) => {
            let loss = match t.loss { LOSS_CASH=>"cash",LOSS_CARGO=>"cargo",_=>"none" };
            Some(json!({
                "kind":"encounter","week":t.turn+1,"destination":t.destination,
                "loss":loss,"lossValue":amount(t.loss_value),"refund":amount(t.refund)
            }))
        }
        _ => None,
    }).collect())
}

fn step(sim: &mut Simulation) -> Result<TurnReport, crate::session::Refusal> {
    let turn = sim.turn();
    let report = sim.step().map_err(|_| "한 주를 진행할 수 없습니다.")?;
    crate::session::check_report(&report)?;
    if report.turn != turn || sim.turn() != turn + 1 {
        return Err("진행한 주를 확인할 수 없습니다.".into());
    }
    Ok(report)
}

pub fn advance(sim: &mut Simulation) -> Result<Value, crate::session::Refusal> {
    let report = step(sim)?;
    Ok(
        json!({"week":sim.turn()+1,"messages":crate::story::messages(&report),"events":events(&report)}),
    )
}

pub fn wait(sim: &mut Simulation) -> Result<Value, crate::session::Refusal> {
    if let Some(reason) = sim.preview(&WaitOnRoad).reject() {
        return Err(reason.into());
    }
    sim.queue(Box::new(WaitOnRoad));
    advance(sim)
}

#[derive(serde::Deserialize)]
struct Options {
    destination: i32,
    guards: bool,
    insurance: bool,
}

fn quote_reply(
    quote: &TripQuoteView,
    arrival_turn: i32,
    refusal: Option<crate::session::Refusal>,
) -> Value {
    json!({
        "to":quote.to,"baseWeeks":quote.base_weeks,"weeks":quote.weeks,
        "fee":amount(quote.fee),"passage":amount(quote.passage),"guards":amount(quote.guards),
        "insurance":amount(quote.insurance),"feeCurrency":quote.fee_currency,
        "toll":amount(quote.toll),"tollCurrency":quote.toll_currency,"affordable":quote.affordable,
        "arrivalWeek":arrival_turn+1,"refusal":refusal
    })
}

fn travel_in_chapter(
    sim: &mut Simulation,
    options: Options,
    commit: bool,
) -> Result<Value, crate::session::Refusal> {
    let Options {
        destination,
        guards,
        insurance,
    } = options;
    // Keep the existing destination confirmation usable in chapters with tile roads.
    let order = Criterion::ALL;
    let plan = views::journey_quote(sim.context(), destination, order, guards, insurance)?;
    let way = plan
        .ways
        .iter()
        .find(|way| way.by == plan.recommended)
        .ok_or("이동 경로를 확인할 수 없습니다.")?;
    let cmd = PlannedJourney {
        destination,
        way: way.by,
        order,
        guards,
        insurance,
    };
    let quote = TripQuoteView {
        to: destination,
        base_weeks: way.weeks,
        weeks: way.weeks,
        fee: way.base_fee,
        passage: way.carriage,
        guards: way.guards,
        insurance: way.insurance,
        fee_currency: way.currency,
        toll: way.tolls.iter().map(|(_, coins)| coins).sum(),
        toll_currency: way.currency,
        affordable: way.affordable,
    };
    let arrival = sim.turn() + quote.weeks;
    let refusal = sim
        .preview(&cmd)
        .reject()
        .map(crate::session::Refusal::from);
    if !commit {
        return Ok(quote_reply(&quote, arrival, refusal));
    }
    if let Some(reason) = refusal {
        return Err(reason);
    }
    sim.queue(Box::new(cmd));
    let report = step(sim)?;
    let log = events(&report);
    let departure_cost = amount(quote.fee + quote.passage + quote.guards + quote.insurance);
    if !log.as_array().unwrap().iter().any(|event| {
        event["kind"] == "departure"
            && event["destination"] == destination
            && event["arrivalWeek"] == arrival + 1
            && event["departureCost"] == departure_cost
            && event["toll"] == amount(quote.toll)
    }) {
        return Err("실제 출발 내역이 견적과 일치하지 않습니다.".into());
    }
    Ok(json!({
        "messages":crate::story::messages(&report),"events":log,"destination":destination,
        "guards":guards,"insurance":insurance,"turns":quote.weeks,"arrivalWeek":arrival+1,
        "fee":amount(quote.fee),"passage":amount(quote.passage),"guardCost":amount(quote.guards),
        "insuranceCost":amount(quote.insurance),"departureCost":departure_cost,
        "feeContinent":quote.fee_currency,"toll":amount(quote.toll),"tollContinent":quote.toll_currency,
        "week":sim.turn()+1
    }))
}

pub fn travel(
    sim: &mut Simulation,
    payload: &Value,
    commit: bool,
) -> Result<Value, crate::session::Refusal> {
    let options = serde_json::from_value(payload.clone())
        .map_err(|_| "목적지와 호위·보험 선택을 확인해 주세요.")?;
    if sim.is_scenario() && sim.context().services.get::<RouteTable>().on_tiles() {
        return travel_in_chapter(sim, options, commit);
    }
    let Options {
        destination,
        guards,
        insurance,
    } = options;
    let command = Travel {
        destination,
        way: None,
        guards,
        insurance,
    };
    let quote = views::trip_quote(sim, destination, command.way, guards, insurance)?;
    let arrival_turn = sim.turn() + quote.weeks;
    let refusal = sim
        .preview(&command)
        .reject()
        .map(crate::session::Refusal::from);
    if !commit {
        return Ok(quote_reply(&quote, arrival_turn, refusal));
    }
    if let Some(reason) = refusal {
        return Err(reason);
    }
    let q = try_quote(sim.context(), destination, command.way, guards, insurance)
        .ok_or("이동 비용을 확인할 수 없습니다.")?;
    sim.queue(Box::new(command));
    let report = step(sim)?;
    if !report.events.iter().any(|e| matches!(e,SimEventRecord::TripStarted(t)
        if t.destination==destination && t.arrival_turn==arrival_turn && t.paid==q && t.turn==report.turn)){
        return Err("실제 출발 내역이 견적과 일치하지 않습니다.".into());
    }
    let messages = crate::story::messages(&report);
    let log = events(&report);
    Ok(json!({
        "messages":messages,"destination":destination,"guards":guards,"insurance":insurance,"turns":quote.weeks,
        "arrivalWeek":arrival_turn+1,"fee":amount(q.fee),"passage":amount(q.passage),
        "guardCost":amount(q.guards),"insuranceCost":amount(q.insurance),
        "departureCost":amount(q.departure_cost()),"feeContinent":q.fee_continent,
        "toll":amount(q.toll),"tollContinent":q.toll_continent,
        "week":sim.turn()+1,"events":log
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trade::Game;

    #[test]
    fn quote_is_read_only_and_arrival_requires_processing_the_due_turn() -> Result<(), String> {
        let mut game = Game::new()?;
        let sim = &mut game.0;
        let start = sim.turn();
        let map = views::map(sim.context());
        let node = views::purse(sim.context()).node;
        let route = map.routes.iter().find(|r| r.from == node).unwrap();
        let mut payload = json!({"destination":node,"guards":false,"insurance":false});
        assert!(travel(sim, &payload, true).is_err());
        payload["destination"] = json!(route.to);
        let before = view(sim.context());
        let quote = travel(sim, &payload, false)?;
        assert_eq!(view(sim.context()), before);
        assert_eq!(sim.turn(), start);
        assert_eq!(quote["arrivalWeek"], start + 1 + route.turns);
        let receipt = travel(sim, &payload, true)?;
        assert_eq!(receipt["events"][0]["kind"], "departure");
        assert_eq!(
            receipt["events"][0]["departureCost"],
            ["fee", "passage", "guards", "insurance"]
                .iter()
                .map(|k| quote[*k].as_i64().unwrap())
                .sum::<i64>()
        );
        let in_transit = sim.save();
        assert!(travel(sim, &payload, true).is_err());
        assert_eq!(sim.save(), in_transit);
        let mut resumed = Game::from_bytes(&in_transit)?;
        assert_eq!(view(resumed.0.context()), view(sim.context()));
        for left in (1..=route.turns).rev() {
            assert_eq!(view(sim.context())["remaining"], left);
            let step = advance(sim)?;
            assert_eq!(advance(&mut resumed.0)?, step);
            assert_eq!(view(resumed.0.context()), view(sim.context()));
            if left == 1 {
                assert_eq!(step["events"][0]["kind"], "arrival");
                assert_eq!(step["events"][0]["week"], quote["arrivalWeek"]);
            }
        }
        assert_eq!(sim.turn(), start + 1 + route.turns);
        assert_eq!(views::purse(sim.context()).node, route.to);
        assert_eq!(view(sim.context())["active"], false);
        Ok(())
    }
}
