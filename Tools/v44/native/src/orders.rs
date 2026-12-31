//! Only the player's public board and the exact command the engine accepted.
use fes_sim::{
    PlayerCommand, SimContext, SimEventRecord, Simulation,
    agents::requests::{RequestBoard, Take},
    commands::requests::TakeRequest,
    views,
    world::NodeTable,
};
use serde_json::{Value, json};

fn terms(ctx: &SimContext, id: i32, node: i32, good: i32, reward: i64, deadline: i32) -> Value {
    json!({
        "id":id, "node":node, "city":ctx.services.get::<NodeTable>().name_of(node),
        "good":good, "name":ctx.services.database.goods[good as usize].key(),
        "reward":reward.to_string(), "deadline":deadline
    })
}

fn lot(ctx: &SimContext, l: views::LotView) -> Value {
    let mut value = terms(ctx, l.id, l.node, l.good, l.reward, l.deadline_week);
    value["qty"] = json!(l.quantity.to_string());
    value["bond"] = json!(l.bond.to_string());
    value["barred"] = json!(l.barred.to_string());
    if ctx
        .services
        .try_get::<fes_sim::scenario::ScenarioRules>()
        .is_none()
    {
        use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
        let cart = ctx.world.get::<CargoTable>();
        value["eligible"] = json!(cart.filling_quantity(PLAYER_CART, l.good).to_string());
    }
    value
}

fn entry(ctx: &SimContext, r: views::RequestView) -> Value {
    let mut value = terms(ctx, r.id, r.node, r.good, r.reward, r.deadline);
    value["open"] = json!(r.open.to_string());
    value["minGrade"] = json!(r.min_grade);
    value["turnsAway"] = json!(r.turns_away);
    value["posterKind"] = json!(r.poster_kind);
    value["guild"] = json!(r.guild);
    value["refusal"] = json!(r.take.refusal());
    value
}

/// `requests` can be taken from here; `elsewhere` is the rest of the board, to be read only.
pub fn view(ctx: &SimContext) -> Value {
    let board = views::requests(ctx);
    let (here, elsewhere): (Vec<_>, Vec<_>) = board
        .requests
        .into_iter()
        .partition(|r| r.take == Take::Now);
    let [requests, elsewhere] =
        [here, elsewhere].map(|part| part.into_iter().map(|r| entry(ctx, r)).collect::<Vec<_>>());
    let mut view = json!({
        "requests":requests, "elsewhere":elsewhere, "lot":board.lot.map(|l| lot(ctx,l))
    });
    if ctx
        .services
        .try_get::<fes_sim::scenario::ScenarioRules>()
        .is_none()
    {
        view["onTheRoad"] = json!(board.on_the_road);
    }
    view
}

fn quantity(input: &Value) -> Option<i64> {
    match input {
        Value::String(s) if s.len() <= 19 && s.bytes().all(|b| b.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => input.as_i64().filter(|n| *n < 1_i64 << 53),
    }
    .filter(|n| *n > 0)
}

pub fn take(
    sim: &mut Simulation,
    payload: &Value,
    commit: bool,
) -> Result<Value, crate::session::Refusal> {
    let request = payload["request"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .ok_or("의뢰 번호를 확인하세요.")?;
    let quantity = quantity(&payload["qty"]).ok_or("수량은 1 이상의 정수로 입력하세요.")?;
    let board = views::requests(sim.context());
    let r = board
        .requests
        .into_iter()
        .find(|r| r.id == request)
        .ok_or("현재 수락할 수 없는 의뢰입니다.")?;
    let cmd = TakeRequest { request, quantity };
    if let Some(reason) = sim.preview(&cmd).reject() {
        return Err(reason.into());
    }
    let bond = RequestBoard::bond_for(
        sim.context().services.database.config.request_bond_permille,
        r.reward,
        quantity,
    );
    let mut result = lot(
        sim.context(),
        views::LotView {
            id: request,
            node: r.node,
            good: r.good,
            quantity,
            reward: r.reward,
            deadline_week: r.deadline,
            bond,
            barred: views::barred_units(sim.context(), r.good),
        },
    );
    result["committed"] = json!(commit);
    if commit {
        let turn = sim.turn();
        sim.queue(Box::new(cmd));
        let report = sim
            .step()
            .map_err(|_| "의뢰 처리 중 오류가 발생했습니다.")?;
        crate::session::check_report(&report)?;
        result["messages"] = crate::story::messages(&report);
        // A lot can be delivered in the same step. A public fill need not be the player's.
        let accepted = report.events.iter().any(|event| {
            matches!(event,
                SimEventRecord::CommandApplied {
                    command:Some(PlayerCommand::TakeRequest {request:id, quantity:qty}), turn:t
                } if (*id,*qty,*t) == (request,quantity,turn)
            )
        });
        if !accepted || report.turn != turn || sim.turn() != turn + 1 {
            return Err("의뢰 수락 결과를 확인할 수 없습니다.".into());
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trade::Game;

    #[test]
    fn invalid_requests_leave_the_live_game_unchanged() -> Result<(), String> {
        let mut game = Game::new()?;
        let before = game.bytes()?;
        for payload in [
            json!({"request":-1,"qty":"1"}),
            json!({"request":0,"qty":0}),
            json!({"request":0,"qty":1.5}),
            json!({"request":0,"qty":"9223372036854775808"}),
        ] {
            assert!(take(&mut game.0, &payload, true).is_err());
        }
        assert_eq!(game.bytes()?, before);
        Ok(())
    }

    #[test]
    fn quantity_is_lossless() {
        assert_eq!(quantity(&json!("9223372036854775807")), Some(i64::MAX));
        assert_eq!(quantity(&json!(9_007_199_254_740_992_i64)), None);
        assert_eq!(quantity(&json!("1e3")), None);
        assert_eq!(quantity(&json!("1")), Some(1));
    }
    #[test]
    fn real_request_preview_and_acceptance() -> Result<(), String> {
        let mut game = Game::new()?;
        let sim = &mut game.0;
        for _ in 0..=4 {
            let board = view(sim.context());
            for r in board["requests"].as_array().unwrap() {
                let payload = json!({"request":r["id"], "qty":"1"});
                let turn = sim.turn();
                let Ok(quote) = take(sim, &payload, false) else {
                    continue;
                };
                assert_eq!(turn, sim.turn());
                assert_eq!(view(sim.context()), board);
                let receipt = take(sim, &payload, true)?;
                assert_eq!(sim.turn(), turn + 1);
                let held = &view(sim.context())["lot"];
                assert_eq!(held["id"], r["id"]);
                assert_eq!(held["qty"], "1");
                assert_eq!(held["bond"], quote["bond"]);
                assert_eq!(receipt["committed"], true);
                return Ok(());
            }
            sim.step().map_err(|e| e.to_string())?;
        }
        Err("No affordable opening request".into())
    }
}

#[cfg(test)]
#[path = "delivery_tests.rs"]
mod delivery_tests;
