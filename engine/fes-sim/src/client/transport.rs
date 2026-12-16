//! JSON transport shared by the browser Worker and native worker.
use super::*;
use crate::client::orders::Funding;
use crate::client::protocol::{decimal_i64, decimal_u64, Batch};
use crate::commands::support::{local_continent, player};
use crate::{scenario::ScenarioDef, PlayerCommand, SimulationBuilder};
use fes_data::{database::GameDatabase, InMemoryDataSource, MapDef};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

#[path = "transport_operations.rs"]
mod operations;
#[path = "transport_views.rs"]
mod read;
pub use operations::validate_record;
use operations::{advance, batch, parse_record, progress, save};
#[path = "transport_orders.rs"]
mod trading;
use trading::command;

#[derive(Default)]
pub struct Transport {
    active: Option<Session>,
    scenario: Value,
}

fn field<'a>(p: &'a Value, k: &str) -> Result<&'a str> {
    p[k].as_str().ok_or(InvalidRequest)
}
fn uint(p: &Value, k: &str) -> Result<u64> {
    decimal_u64(field(p, k)?).map_err(|_| InvalidRequest)
}
fn decode<T: DeserializeOwned>(v: &Value) -> Result<T> {
    serde_json::from_value(v.clone()).map_err(|_| InvalidRequest)
}
fn reject(e: impl std::fmt::Display) -> Fault {
    Rejected(e.to_string())
}

fn safe(v: &Value) -> bool {
    match v {
        Value::Number(n) => n
            .as_f64()
            .is_some_and(|x| x.abs() < 9_007_199_254_740_992.0),
        Value::Array(a) => a.iter().all(safe),
        Value::Object(o) => o.values().all(safe),
        _ => true,
    }
}
fn legacy(v: impl Serialize) -> Result<Value> {
    let value = serde_json::to_value(v).map_err(reject)?;
    safe(&value).then_some(value).ok_or(InvalidRequest)
}

fn code(f: &Fault) -> &str {
    match f {
        SessionChanged => "SESSION_CHANGED",
        RefConflict => "REF_CONFLICT",
        StaleRevision => "STALE_REVISION",
        StaleWeek => "STALE_WEEK",
        StaleSlot => "STALE_SLOT",
        StaleSnapshot => "STALE_SNAPSHOT",
        InvalidSlot => "INVALID_SLOT",
        InvalidRequest => "INVALID_REQUEST",
        StaleQuote => "STALE_QUOTE",
        Busy => "BUSY",
        Unknown => "UNKNOWN",
        Quarantined => "QUARANTINED",
        ModeForbidden => "MODE_FORBIDDEN",
        Rejected(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_uppercase() || b == b'_') => s,
        Rejected(_) => "REJECTED",
    }
}

impl Transport {
    pub fn dispatch(&mut self, request: &str) -> String {
        self.handle(request, false)
    }
    /// Worker-only second half of an already claimed call.
    pub fn internal(&mut self, request: &str) -> String {
        self.handle(request, true)
    }
    fn handle(&mut self, request: &str, internal: bool) -> String {
        let req: Value = serde_json::from_str(request).unwrap_or_default();
        let mut response = json!({"version":1,"session":req["session"],"id":req["id"]});
        let result = self.run(&req, internal);
        response["ok"] = json!(result.is_ok());
        match result {
            Ok(v) => response["value"] = v,
            Err(f) => {
                response["code"] = json!(code(&f));
                response["message"] = json!(match &f {
                    Rejected(s) => s,
                    _ => code(&f),
                });
                if matches!(
                    req["op"].as_str(),
                    Some("beginNext" | "next" | "queue" | "submit" | "accept")
                ) && f != Quarantined
                    && code(&f) != "COMMITTED_REPORT_UNAVAILABLE"
                {
                    response["failedNoCommit"] = json!(true);
                }
            }
        }
        response.to_string()
    }
    fn run(&mut self, req: &Value, internal: bool) -> Result<Value> {
        let id: u32 = decode(&req["session"])?;
        let call: u32 = decode(&req["id"])?;
        let op = field(req, "op")?;
        let p = &req["payload"];
        if req["version"] != 1
            || !p.is_object()
            || (internal
                && !matches!(
                    op,
                    "finishNext" | "finishSave" | "advanceStatus" | "saveStatus"
                ))
        {
            return Err(InvalidRequest);
        }
        if matches!(op, "start" | "scenario" | "load") {
            return self.start(id, call, op, p);
        }
        let s = self.active.as_mut().ok_or(SessionChanged)?;
        if internal {
            s.check(id)?;
        } else {
            s.claim_call(id, call)?;
        }
        match op {
            "view" => {
                s.healthy(id)?;
                read::view(&s.sim, &self.scenario, p)
            }
            "turn" => {
                s.healthy(id)?;
                Ok(json!(s.sim.turn()))
            }
            "hash" => {
                s.healthy(id)?;
                Ok(json!(s.sim.world_hash().to_string()))
            }
            "revision" => Ok(json!(s.revision())),
            "branch" => Ok(json!(s.sim.history().branch().to_string())),
            "save" => Ok(json!(s.snapshot(id)?)),
            "exit" => {
                s.exit(id)?;
                Ok(Value::Null)
            }
            "accept" => {
                s.accept_contract(id, field(p, "contract")?)?;
                Ok(json!({"revision":s.revision()}))
            }
            "batch" => batch(s, call, decode(&p["turn"])?),
            "ackBatch" => {
                s.ack_batch(id, decode(&p["revision"])?)?;
                Ok(Value::Null)
            }
            "advanceStatus" => progress(s, s.advance_status(id, uint(p, "reference")?)?, false),
            "next" | "beginNext" | "finishNext" | "abortNext" => advance(s, op, p),
            "beginSave" | "finishSave" | "saveStatus" => save(s, op, p),
            #[cfg(feature = "testing")]
            "injectPartial" => {
                s.inject_partial(id, uint(p, "reference")?)?;
                Ok(Value::Null)
            }
            #[cfg(feature = "testing")]
            "scenarioProbe" => Ok(
                json!({"offers":s.sim.scenario_contracts(),"reserved":s.reserved_rewards().to_string()}),
            ),
            _ => command(s, op, p),
        }
    }
    fn start(&mut self, id: u32, call: u32, op: &str, p: &Value) -> Result<Value> {
        if let Some(s) = &self.active {
            if id <= s.id {
                return Err(SessionChanged);
            }
            if s.pending.is_some() {
                return Err(Busy);
            }
            if op == "load"
                && !s.retired
                && !(p["recover"] == true && (s.quarantined || s.syncing || s.advancing.is_some()))
            {
                s.idle(s.id)?;
            }
        }
        let mut source = InMemoryDataSource::new();
        for (name, text) in p["files"].as_object().ok_or(InvalidRequest)? {
            let text = text.as_str().ok_or(InvalidRequest)?;
            source.add(name, text.strip_prefix('\u{feff}').unwrap_or(text));
        }
        let db = GameDatabase::load(&source).map_err(reject)?;
        let map = MapDef::load(&source).map_err(reject)?;
        let mut info = Value::Null;
        let mut sim = match op {
            "load" => {
                let record = p.get("record").map(parse_record).transpose()?;
                let raw;
                let bytes = if let Some(r) = &record {
                    &r.bytes
                } else {
                    raw = decode::<Vec<u8>>(&p["bytes"])?;
                    &raw
                };
                let sim = Simulation::load(db, map, bytes).map_err(|_| InvalidSlot)?;
                if record.is_some_and(|r| r.write.turn != sim.turn()) {
                    return Err(InvalidSlot);
                }
                sim
            }
            "scenario" => {
                let def = ScenarioDef::parse(field(p, "text")?).map_err(reject)?;
                info = json!({"id":def.id,"intro":def.intro,"title":def.title,"weeks":def.weeks});
                SimulationBuilder::new(db, map, def.seed)
                    .with_default_modules()
                    .map_err(reject)?
                    .scenario(def)
                    .build()
                    .map_err(reject)?
            }
            _ => SimulationBuilder::new(db, map, uint(p, "seed")?)
                .with_default_modules()
                .and_then(SimulationBuilder::build)
                .map_err(reject)?,
        };
        if op == "load" || p.get("branch").is_some() {
            sim.fork(uint(p, "branch")?).map_err(|_| RefConflict)?;
        }
        let turn = sim.turn();
        let mut s = Session::new(id, sim);
        s.claim_call(id, call)?;
        self.active = Some(s);
        self.scenario = info;
        Ok(json!({"turn":turn,"revision":0}))
    }
}
