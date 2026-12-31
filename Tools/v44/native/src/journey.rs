//! Travel uses the engine's automatic arrival. The session owns rollback on errors.
use crate::trade::amount;
use fes_sim::{
    PlayerCommand, SimEventRecord, Simulation, TurnReport,
    agents::ship::PlayerShip,
    commands::{
        Command,
        journey::PlannedJourney,
        travel::{LOSS_CARGO, LOSS_CASH, Travel, WaitOnRoad, try_quote},
        walk::WalkTiles,
    },
    context::SimContext,
    views::{self, TripQuoteView},
    world::{Criterion, RouteTable, Way},
};
use serde_json::{Value, json};

pub fn view(ctx: &SimContext) -> Value {
    let p = views::purse(ctx);
    let active = p.travel_destination >= 0;
    // The engine assigns a ship in use to the receiving port at departure.
    let port = if active { p.travel_destination } else { p.node };
    // Arrival runs after commands on the due turn. Count that step as well.
    let remaining = if active {
        (p.arrival_turn - ctx.turn()).max(0) + 1
    } else {
        0
    };
    json!({
        "active":active,"automatic":true,
        "shipAtPort":ctx.world.get::<PlayerShip>().available_at(port),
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
                .filter(|(good, _)| {
                    sim.is_scenario()
                        || fes_sim::commands::support::known_good(sim.context(), *good)
                })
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

fn events(records: &[SimEventRecord]) -> Value {
    Value::Array(records.iter().filter_map(|event| match event {
        SimEventRecord::TripStarted(t) => Some(json!({
            "kind":"departure","week":t.turn+1,"destination":t.destination,
            "arrivalWeek":t.arrival_turn+1,"departureCost":amount(t.paid.departure_cost()),
            "feeContinent":t.paid.fee_continent,"toll":amount(t.paid.toll),"tollContinent":t.paid.toll_continent
        })),
        SimEventRecord::JourneyStarted(t) => {
            let toll = records.iter().filter_map(|event| match event {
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
        SimEventRecord::PlayerWalked(t) => Some(json!({
            "kind":"walk","week":t.turn+1,"fromTile":t.from,"tile":t.to,
            "carriage":amount(t.carriage),"baseFee":amount(t.base_fee),
            "guards":amount(t.guards),"currency":t.currency
        })),
        SimEventRecord::GoodsLeft(t) => Some(json!({
            "kind":"discard","week":t.turn+1,"tile":t.tile,"good":t.good,"quantity":t.quantity
        })),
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
        json!({"week":sim.turn()+1,"messages":crate::story::messages(&report),"events":events(&report.events)}),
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

pub fn tile_place(ctx: &SimContext) -> Value {
    views::player_place(ctx).map_or(Value::Null, |p| {
        json!({
            "node":p.node,"tile":p.tile,"region":p.region,"onTheRoad":p.on_the_road,
            "destination":(p.destination >= 0).then_some(p.destination),
            "arrivalWeek":(p.destination >= 0).then_some(p.arrival_turn+1),
            "way":p.way,"week":p.week,"weeks":p.weeks,
            "leftPermille":p.left_permille,"queuedSteps":p.queued_steps,
            "queuedLeftPermille":p.queued_left_permille
        })
    })
}

fn toll_rows(ctx: &SimContext, tolls: &[(i32, i64)]) -> Vec<Value> {
    let nodes = ctx.services.get::<fes_sim::world::NodeTable>();
    tolls
        .iter()
        .map(|&(node, coins)| {
            json!({
                "node":node,"coins":amount(coins),"currency":nodes.continent[node as usize]
            })
        })
        .collect()
}

pub fn reachable(ctx: &SimContext, payload: &Value) -> Result<Value, crate::session::Refusal> {
    let guards = payload["guards"]
        .as_bool()
        .ok_or("호위 선택을 확인해 주세요.")?;
    let draft = WalkTiles {
        tiles: Vec::new(),
        guards: false,
    };
    let rows = views::tiles_in_reach(ctx, &draft, guards)?;
    Ok(Value::Array(rows.into_iter().map(|r| json!({
        "tile":r.way.last(),"way":r.way,"timePermille":r.time_permille,
        "leftPermille":r.left_permille,"carriage":amount(r.carriage),"baseFee":amount(r.base_fee),
        "guards":amount(r.guards),"makers":amount(r.makers),"currency":r.currency,"tolls":toll_rows(ctx, &r.tolls),
        "danger":r.danger,"affordable":r.affordable
    })).collect()))
}

pub fn road_order(
    sim: &mut Simulation,
    op: &str,
    payload: &Value,
) -> Result<Value, crate::session::Refusal> {
    if sim.is_scenario() {
        return Err(fes_sim::commands::RejectReason::new(
            fes_sim::RejectCode::ScenarioUnsupported,
            &[],
            "Scenarios do not walk over tiles.",
        )
        .into());
    }
    if op == "walkTiles" {
        #[derive(serde::Deserialize)]
        struct Order {
            tiles: Vec<i32>,
            guards: bool,
        }
        let order: Order =
            serde_json::from_value(payload.clone()).map_err(|_| "이동 경로를 확인해 주세요.")?;
        let outcome = sim
            .apply_now(
                PlayerCommand::WalkTiles {
                    tiles: order.tiles,
                    guards: order.guards,
                },
                None,
            )
            .map_err(|_| "이동을 처리할 수 없습니다.")?;
        outcome.result?;
        return Ok(json!({"events":events(&outcome.events)}));
    }
    #[derive(serde::Deserialize)]
    struct Order {
        good: i32,
        quantity: i32,
    }
    let order: Order =
        serde_json::from_value(payload.clone()).map_err(|_| "화물과 수량을 확인해 주세요.")?;
    let cmd = Box::new(fes_sim::commands::walk::LeaveGoods {
        good: order.good,
        quantity: order.quantity,
    });
    if let Some(reason) = sim.preview(cmd.as_ref()).reject() {
        return Err(reason.into());
    }
    sim.queue(cmd);
    advance(sim)
}

fn criterion_name(criterion: Criterion) -> &'static str {
    match criterion {
        Criterion::Cost => "cost",
        Criterion::Time => "time",
        Criterion::Safety => "safety",
    }
}

pub fn planned(
    sim: &mut Simulation,
    payload: &Value,
    commit: bool,
) -> Result<Value, crate::session::Refusal> {
    if sim.is_scenario() {
        return Err(fes_sim::commands::RejectReason::new(
            fes_sim::RejectCode::ScenarioUnsupported,
            &[],
            "Scenarios use chapter journeys.",
        )
        .into());
    }
    let options: Options = serde_json::from_value(payload.clone())
        .map_err(|_| "목적지와 호위·보험 선택을 확인해 주세요.")?;
    let criterion = |key: &Value| {
        Criterion::ALL
            .into_iter()
            .find(|&way| key == criterion_name(way))
            .ok_or("이동 경로를 선택해 주세요.")
    };
    let order = match payload.get("order") {
        None => Criterion::ALL,
        Some(keys) => {
            let Some([a, b, c]) = keys.as_array().map(Vec::as_slice) else {
                return Err("이동 경로를 선택해 주세요.".into());
            };
            [criterion(a)?, criterion(b)?, criterion(c)?]
        }
    };
    if commit {
        let way = criterion(&payload["way"])?;
        return travel_by_plan(sim, options, true, Some(way), order);
    }
    let ctx = sim.context();
    let quote = views::journey_quote(
        ctx,
        options.destination,
        order,
        options.guards,
        options.insurance,
    )?;
    let ways: Vec<_> = quote.ways.iter().map(|w| json!({
        "way":criterion_name(w.by),"tiles":w.tiles,"weeks":w.weeks,
        "arrivalWeek":ctx.turn()+w.weeks+1,"carriage":amount(w.carriage),"baseFee":amount(w.base_fee),
        "guards":amount(w.guards),"insurance":amount(w.insurance),"currency":w.currency,
        "makers":amount(w.makers.iter().map(|part| part.coins).sum()),"insurer":w.insurer,
        "tolls":toll_rows(ctx, &w.tolls),"danger":w.danger,"encounterChance":w.encounter_chance,
        "insurable":w.insurable,"licences":w.licences,"affordable":w.affordable
    })).collect();
    Ok(
        json!({"recommended":criterion_name(quote.recommended),"order":order.map(criterion_name),"ways":ways}),
    )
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
        "makers":amount(quote.makers),"insurer":quote.insurer,
        "toll":amount(quote.toll),"tollCurrency":quote.toll_currency,"affordable":quote.affordable,
        "arrivalWeek":arrival_turn+1,"refusal":refusal
    })
}

fn departure_details(
    mut receipt: Value,
    scenario: bool,
    makers: i64,
    insurer: Option<i32>,
    total: i64,
) -> Value {
    // Scenario saves replay the existing ledger format when there is no makers' payment.
    if !scenario || makers != 0 {
        receipt["makers"] = amount(makers);
        receipt["insurer"] = json!(insurer);
        receipt["departureCost"] = amount(total);
        if let Some(departure) = receipt["events"]
            .as_array_mut()
            .and_then(|events| events.iter_mut().find(|event| event["kind"] == "departure"))
        {
            departure["makers"] = amount(makers);
            departure["insurer"] = json!(insurer);
            departure["departureCost"] = amount(total);
        }
    }
    receipt
}

fn travel_by_plan(
    sim: &mut Simulation,
    options: Options,
    commit: bool,
    criterion: Option<Criterion>,
    order: [Criterion; 3],
) -> Result<Value, crate::session::Refusal> {
    let Options {
        destination,
        guards,
        insurance,
    } = options;
    let plan = views::journey_quote(sim.context(), destination, order, guards, insurance)?;
    let way = plan
        .ways
        .iter()
        .find(|way| way.by == criterion.unwrap_or(plan.recommended))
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
        insurer: way.insurer,
        fee_currency: way.currency,
        toll: way.tolls.iter().map(|(_, coins)| coins).sum(),
        toll_currency: way.currency,
        makers: way.makers.iter().map(|part| part.coins).sum(),
        affordable: way.affordable,
    };
    let tolls = &way.tolls;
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
    let log = events(&report.events);
    let event_cost = quote.fee + quote.passage + quote.guards + quote.insurance;
    if criterion.is_some() {
        let paid_tolls = report.events.iter().filter_map(|event| match event {
            SimEventRecord::TollPaid(row) => Some((row.node, row.coins)),
            _ => None,
        });
        if !paid_tolls.eq(tolls.iter().copied()) {
            return Err("실제 통행료가 견적과 일치하지 않습니다.".into());
        }
    }
    if criterion.is_some() && !report.events.iter().any(|event| {
        matches!(event, SimEventRecord::JourneyStarted(t) if t.destination == destination
            && t.arrival_turn == arrival && t.carriage == quote.passage && t.base_fee == quote.fee
            && t.guards == quote.guards && t.insurance == quote.insurance && t.currency == quote.fee_currency)
    }) {
        return Err("실제 출발 내역이 견적과 일치하지 않습니다.".into());
    }
    if !log.as_array().unwrap().iter().any(|event| {
        event["kind"] == "departure"
            && event["destination"] == destination
            && event["arrivalWeek"] == arrival + 1
            && event["departureCost"] == amount(event_cost)
            && event["toll"] == amount(quote.toll)
    }) {
        return Err("실제 출발 내역이 견적과 일치하지 않습니다.".into());
    }
    let receipt = json!({
        "messages":crate::story::messages(&report),"events":log,"destination":destination,
        "guards":guards,"insurance":insurance,"turns":quote.weeks,"arrivalWeek":arrival+1,
        "fee":amount(quote.fee),"passage":amount(quote.passage),"guardCost":amount(quote.guards),
        "insuranceCost":amount(quote.insurance),"departureCost":amount(event_cost),
        "feeContinent":quote.fee_currency,"toll":amount(quote.toll),"tollContinent":quote.toll_currency,
        "week":sim.turn()+1
    });
    // JourneyStarted confirms the departure and base charges. The accepted plan also pays makers.
    Ok(departure_details(
        receipt,
        sim.is_scenario(),
        quote.makers,
        quote.insurer,
        event_cost + quote.makers,
    ))
}

pub fn travel(
    sim: &mut Simulation,
    payload: &Value,
    commit: bool,
) -> Result<Value, crate::session::Refusal> {
    let way = match payload.get("way").and_then(Value::as_str) {
        None if payload.get("way").is_none() => None,
        Some("land") => Some(Way::Land),
        Some("water") if !sim.is_scenario() => Some(Way::Water),
        _ => return Err("이동 수단을 확인해 주세요.".into()),
    };
    let options = serde_json::from_value(payload.clone())
        .map_err(|_| "목적지와 호위·보험 선택을 확인해 주세요.")?;
    if sim.is_scenario() && sim.context().services.get::<RouteTable>().on_tiles() {
        return travel_by_plan(sim, options, commit, None, Criterion::ALL);
    }
    let Options {
        destination,
        guards,
        insurance,
    } = options;
    let ctx = sim.context();
    let routes = ctx.services.get::<RouteTable>();
    let from = views::purse(ctx).node;
    let pair = !sim.is_scenario()
        && way.is_none()
        && routes.between(from, destination, Way::Land).is_some()
        && routes.between(from, destination, Way::Water).is_some();
    if pair && commit {
        return Err("육로 또는 해로를 선택하세요.".into());
    }
    let command = Travel {
        destination,
        way,
        guards,
        insurance,
    };
    if !commit && pair {
        let mut choices = Vec::new();
        for (key, route) in [("land", Way::Land), ("water", Way::Water)] {
            let cmd = Travel {
                way: Some(route),
                ..command
            };
            let refusal = sim
                .preview(&cmd)
                .reject()
                .map(crate::session::Refusal::from);
            let routes = sim.context().services.get::<RouteTable>();
            let trail = routes
                .between(from, destination, route)
                .is_some_and(|r| routes.is_trail(r));
            let q = views::trip_quote(sim, destination, cmd.way, guards, insurance && !trail)?;
            let mut row = quote_reply(&q, sim.turn() + q.weeks, refusal);
            row["way"] = json!(key);
            row["insurable"] = json!(!trail);
            row["ownShip"] = json!(
                route == Way::Water
                    && sim
                        .context()
                        .world
                        .get::<fes_sim::agents::ship::PlayerShip>()
                        .available_at(from)
            );
            choices.push(row);
        }
        return Ok(json!({"choices":choices}));
    }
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
    // Road works may rebuild the route table during the departure week.
    let by_water = sim
        .context()
        .services
        .get::<RouteTable>()
        .is_water(q.route as usize);
    sim.queue(Box::new(command));
    let report = step(sim)?;
    if !report.events.iter().any(|e| matches!(e,SimEventRecord::TripStarted(t)
        if t.destination==destination && t.arrival_turn==arrival_turn && t.paid==q && t.turn==report.turn)){
        return Err("실제 출발 내역이 견적과 일치하지 않습니다.".into());
    }
    let messages = crate::story::messages(&report);
    let log = events(&report.events);
    let mut receipt = json!({
        "messages":messages,"destination":destination,"guards":guards,"insurance":insurance,"turns":quote.weeks,
        "arrivalWeek":arrival_turn+1,"fee":amount(q.fee),"passage":amount(q.passage),
        "guardCost":amount(q.guards),"insuranceCost":amount(q.insurance),
        "departureCost":amount(q.departure_cost()),"feeContinent":q.fee_continent,
        "toll":amount(q.toll),"tollContinent":q.toll_continent,
        "week":sim.turn()+1,"events":log
    });
    if !sim.is_scenario() {
        receipt["way"] = json!(if by_water { "water" } else { "land" });
    }
    Ok(departure_details(
        receipt,
        sim.is_scenario(),
        q.makers,
        q.insurer,
        q.departure_cost(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trade::Game;

    #[test]
    fn ship_tracks_the_crossing_after_save_and_restore() -> Result<(), String> {
        let mut game = Game::new()?;
        let sea = views::map(game.0.context())
            .routes
            .into_iter()
            .find(|route| route.terrain as u8 == 3)
            .expect("sea crossing");
        crate::region_tests::visit(&mut game, sea.from, |ctx| {
            let node = views::purse(ctx).node;
            let ship = ctx.world.get_mut::<PlayerShip>();
            ship.owned = true;
            ship.docked_at = node;
        })?;
        let order = json!({"destination":sea.to,"guards":false,"insurance":false});
        assert_eq!(view(game.0.context())["shipAtPort"], true);
        assert_eq!(travel(&mut game.0, &order, true)?["passage"], 0);
        let resumed = Game::from_bytes(&game.bytes()?)?;
        assert_eq!(view(resumed.0.context())["shipAtPort"], true);
        Ok(())
    }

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
        payload["way"] = json!("fastest");
        assert!(travel(sim, &payload, true).is_err());
        payload.as_object_mut().unwrap().remove("way");
        let before = view(sim.context());
        assert_eq!(before["shipAtPort"], false);
        let quote = travel(sim, &payload, false)?;
        assert_eq!(quote["makers"], 0);
        assert_eq!(quote.get("insurer"), Some(&Value::Null));
        assert_eq!(view(sim.context()), before);
        assert_eq!(sim.turn(), start);
        assert_eq!(quote["arrivalWeek"], start + 1 + route.turns);
        let receipt = travel(sim, &payload, true)?;
        assert_eq!(receipt["events"][0]["kind"], "departure");
        assert_eq!(receipt["makers"], quote["makers"]);
        assert_eq!(receipt["insurer"], quote["insurer"]);
        assert_eq!(receipt["events"][0]["makers"], receipt["makers"]);
        assert_eq!(
            receipt["events"][0]["departureCost"],
            ["fee", "passage", "guards", "insurance", "makers"]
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
