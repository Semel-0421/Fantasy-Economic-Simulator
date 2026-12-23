use super::*;

fn player_command(raw: &Value) -> Result<PlayerCommand> {
    if !safe(raw) {
        return Err(InvalidRequest);
    }
    let mut value = raw.clone();
    if let Some(fields) = value
        .as_object_mut()
        .and_then(|o| o.values_mut().next())
        .and_then(Value::as_object_mut)
    {
        for key in ["amount", "price", "cost", "quantity"] {
            let Some(v) = fields.get_mut(key) else {
                continue;
            };
            if let Some(n) = v.as_str() {
                *v = json!(decimal_i64(n).map_err(|_| InvalidRequest)?);
            }
        }
    }
    decode(&value)
}

fn purchase(s: &mut Session, p: &Value) -> Result<Value> {
    let command = player_command(&p["command"])?;
    let PlayerCommand::BuyGoods {
        pay_from_deposit, ..
    } = command
    else {
        return Err(InvalidRequest);
    };
    let ctx = s.sim.context();
    let site = player(ctx).node;
    let currency = local_continent(ctx) as i32;
    let turn = s.sim.turn();
    let revision = ctx.commands.len();
    let intent = Order {
        session: u64::from(s.id),
        actor: 1,
        turn,
        revision,
        site,
        reference: 0,
        command: command.clone(),
        funding: None,
    };
    let preview = s.preview(s.id, intent)?;
    let projected = preview.projected;
    let cash: i64 = projected.cash.iter().map(|(_, v)| *v).sum();
    let deposit = projected.deposit.map_or(0, |(_, v)| v);
    let max = cash
        .checked_add(deposit)
        .and_then(i64::checked_neg)
        .ok_or(InvalidRequest)?;
    legacy(
        json!({"session":s.id,"actor":1,"turn":turn,"revision":revision,"site":site,"command":command,
        "funding":{"currency":currency,"allow_deposit":pay_from_deposit,"max_debit":max.to_string()},"position":preview.position}),
    )
}

fn intent(p: &Value) -> Result<Order> {
    let command = player_command(&p["command"])?;
    let reference = uint(p, "reference").map_err(|_| Rejected("REFERENCE_REQUIRED".into()))?;
    let funding = if let Some(f) = p.get("funding").filter(|v| !v.is_null()) {
        Some(Funding {
            currency: decode(&f["currency"])?,
            allow_deposit: decode(&f["allow_deposit"])?,
            max_debit: decimal_i64(field(f, "max_debit")?).map_err(|_| InvalidRequest)?,
        })
    } else {
        None
    };
    Ok(Order {
        session: u64::from(decode::<u32>(&p["session"])?),
        actor: decode(&p["actor"])?,
        site: decode(&p["site"])?,
        turn: decode(&p["turn"])?,
        revision: decode(&p["revision"])?,
        reference,
        command,
        funding,
    })
}

fn receipt(row: &Receipt) -> Value {
    let cash: Vec<_> = row.cash.iter().map(|(c, v)| (*c, v.to_string())).collect();
    let deposit = row.deposit.map(|(n, c, v)| (n, c, v.to_string()));
    let lots: Vec<_> = row.lots.iter().map(|(n, q)| (n.to_string(), *q)).collect();
    json!({"branch":row.branch.to_string(),"reference":row.reference.to_string(),"executionTurn":row.execution_turn,"closeTurn":row.close_turn,
        "site":row.site,"good":row.good,"direction":format!("{:?}",row.direction),"requested":row.requested,"filled":row.filled,
        "rejection":row.rejection,"cash":cash,"deposit":deposit,"lots":lots})
}

fn submission(s: &Session, r: u64, response: Submission) -> Value {
    let mut answer = json!({"reference":r.to_string(),"revision":s.revision()});
    match response {
        Submission::Queued(n) => {
            answer["state"] = json!("queued");
            answer["queueRevision"] = json!(n);
        }
        Submission::Trade(row) => {
            answer["state"] = json!("terminal");
            answer["receipt"] = receipt(&row);
        }
        Submission::Other(outcome) => {
            answer["state"] = json!("terminal");
            answer["error"] = json!(outcome.error);
        }
    }
    answer
}

pub(super) fn command(s: &mut Session, op: &str, p: &Value) -> Result<Value> {
    let id = s.id;
    match op {
        "previewPurchase" => purchase(s, p),
        "submit" => {
            let order = intent(&p["order"])?;
            let r = order.reference;
            let result = s.submit(id, order)?;
            Ok(submission(s, r, result))
        }
        "cancelDraft" => {
            s.cancel_draft(id)?;
            Ok(Value::Null)
        }
        "orderStatus" => {
            let r = uint(p, "reference")?;
            Ok(submission(s, r, s.order_status(id, r)?))
        }
        "receipt" => Ok(receipt(s.receipt(id, uint(p, "reference")?)?)),
        "queue" | "preview" | "previewOrder" => {
            s.ready(id)?;
            let cmd = player_command(&p["command"])?;
            if op == "queue" {
                if matches!(cmd, PlayerCommand::BuyGoods { .. }) {
                    return Err(Rejected("CONSENT_REQUIRED".into()));
                }
                s.sim.queue(cmd.into_command());
                s.bump();
                Ok(json!({"revision":s.revision()}))
            } else if op == "preview" {
                Ok(
                    match s.sim.preview_queued(cmd.into_command().as_ref()).error {
                        None => json!({"result":"Ok"}),
                        Some(message) => json!({"result":"Error","message":message}),
                    },
                )
            } else {
                legacy(s.sim.preview_queued(cmd.into_command().as_ref()))
            }
        }
        _ => Err(InvalidRequest),
    }
}
