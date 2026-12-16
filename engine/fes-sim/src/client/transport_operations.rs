use super::*;

fn write(p: &Value) -> Result<Write> {
    Ok(Write {
        slot: match field(p, "slot")? {
            "Auto" => Slot::Auto,
            "Manual1" => Slot::Manual1,
            "Manual2" => Slot::Manual2,
            "Manual3" => Slot::Manual3,
            _ => return Err(InvalidSlot),
        },
        reference: uint(p, "reference")?,
        expected: uint(p, "expected")?,
        turn: decode(&p["turn"])?,
        revision: decode(&p["revision"])?,
    })
}

pub(super) fn parse_record(p: &Value) -> Result<Record> {
    let record = Record {
        session: decode(&p["session"])?,
        write: write(p)?,
        generation: uint(p, "generation")?,
        bytes: decode(&p["bytes"])?,
        digest: decode(&p["digest"])?,
    };
    record.verify(record.write.slot)?;
    Ok(record)
}

/// Verify the generation, provenance, metadata and snapshot digest before publication.
pub fn validate_record(json: &str) -> bool {
    serde_json::from_str(json).is_ok_and(|v| parse_record(&v).is_ok())
}

pub(super) fn save(s: &mut Session, op: &str, p: &Value) -> Result<Value> {
    let r = uint(p, "reference")?;
    let state = match op {
        "beginSave" => s.begin_save(s.id, write(p)?)?,
        "finishSave" if s.save_status(s.id, r)? == SaveState::Pending => {
            if decode::<bool>(&p["success"])? {
                // The storage adapter has committed its compare-and-swap transaction.
                let record = s.pending_record(s.id, r)?;
                let result = SaveState::Saved {
                    generation: record.generation,
                    turn: record.write.turn,
                };
                s.writes.get_mut(&r).ok_or(Unknown)?.1 = result;
                s.pending = None;
                result
            } else {
                let result = s.abort_write(s.id, r)?;
                if p["stale"] == true {
                    return Err(StaleSlot);
                }
                result
            }
        }
        _ => s.save_status(s.id, r)?,
    };
    Ok(match state {
        SaveState::FailedNoWrite => json!({"state":"failedNoWrite"}),
        SaveState::Saved { generation, turn } => {
            json!({"state":"saved","generation":generation.to_string(),"turn":turn})
        }
        SaveState::Pending if op == "beginSave" => {
            let record = s.pending_record(s.id, r)?;
            let w = record.write;
            json!({"state":"pending","record":{"session":s.id,"slot":format!("{:?}",w.slot),"reference":r.to_string(),"expected":w.expected.to_string(),"turn":w.turn,"revision":w.revision,"generation":record.generation.to_string(),"digest":record.digest,"bytes":record.bytes}})
        }
        SaveState::Pending => json!({"state":"pending"}),
    })
}

pub(super) fn advance(s: &mut Session, op: &str, p: &Value) -> Result<Value> {
    let reference = uint(p, "reference")?;
    let manual: bool = p.get("manualAck").map(decode).transpose()?.unwrap_or(false);
    let status = match op {
        "finishNext" => s.finish_next(s.id, reference)?,
        "abortNext" => s.abort_before_step(s.id, reference)?,
        _ => {
            let n = Advance {
                reference,
                turn: decode(&p["turn"])?,
                revision: decode(&p["revision"])?,
            };
            let known = s.advances.contains_key(&reference);
            let state = s.begin_checked(s.id, n, s.revision as usize)?;
            if op == "beginNext" || known {
                state
            } else {
                s.finish_next(s.id, reference)?
            }
        }
    };
    let result = progress(s, status, op != "abortNext")
        .map_err(|_| Rejected("COMMITTED_REPORT_UNAVAILABLE".into()))?;
    if !manual && status == Progress::Committed(s.sim.turn()) && op != "abortNext" {
        s.ack_batch(s.id, s.revision())?;
    }
    Ok(result)
}

pub(super) fn progress(s: &Session, status: Progress, full: bool) -> Result<Value> {
    match status {
        Progress::Pending => Ok(json!({"state":"pending"})),
        Progress::FailedNoCommit => Ok(json!({"state":"failedNoCommit"})),
        Progress::Committed(turn) if full && turn == s.sim.turn() => {
            let report = s.report.as_ref().ok_or(Unknown)?;
            legacy(
                json!({"state":"committed","turn":report.turn,"events":report.events,"revision":s.revision(),"closedTurn":turn}),
            )
        }
        Progress::Committed(turn) => Ok(json!({"state":"committed","closedTurn":turn})),
    }
}

pub(super) fn batch(s: &Session, call: u32, turn: i32) -> Result<Value> {
    let v = s.batch(s.id, turn)?;
    let ctx = s.sim.context();
    // The simulation has no map coordinates. Group by continent and depth.
    let map = crate::views::map(ctx)
        .nodes
        .into_iter()
        .map(|n| (n.id as u32, n.continent, i32::from(n.level)))
        .collect();
    let table = v
        .receipts
        .iter()
        .flat_map(|r| &r.cash)
        .enumerate()
        .map(|(i, (currency, amount))| (i as u32, *amount, currency.to_string()))
        .collect();
    let data = Batch {
        session: s.id,
        request: call,
        state_turn: turn,
        revision: v.revision,
        base: None,
        seed: ctx.seed(),
        map,
        table,
    };
    Ok(json!(data.encode().map_err(|_| InvalidRequest)?))
}
