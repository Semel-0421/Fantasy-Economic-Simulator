use crate::slots;
use fes_sim::client::transport::Transport;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
};
use tokio::sync::oneshot;

type Job = (Value, oneshot::Sender<Value>);

/// The admission limit counts the running operation. No command can wait behind a save or a step.
pub struct Worker {
    queue: mpsc::SyncSender<Job>,
    shared: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    busy: bool,
    session: Value,
    statuses: HashMap<(String, String), Value>,
    #[cfg(all(feature = "ipc-test", debug_assertions))]
    barrier: u8,
}

fn reply(req: &Value, result: Result<Value, &str>) -> Value {
    let mut out = json!({"version":1,"id":req["id"],"session":req["session"],"ok":result.is_ok()});
    match result {
        Ok(value) => out["value"] = value,
        Err(code) => {
            out["code"] = json!(code);
            out["message"] = json!(code);
        }
    }
    out
}

impl Worker {
    pub fn new(root: PathBuf) -> std::io::Result<Self> {
        std::fs::create_dir_all(&root)?;
        let (queue, rx) = mpsc::sync_channel::<Job>(1);
        let shared = Arc::new(Mutex::new(State::default()));
        let state = shared.clone();
        thread::Builder::new()
            .name("fes-session".into())
            .spawn(move || {
                let mut world = Owner {
                    root,
                    transport: Transport::default(),
                    state,
                };
                for (req, tx) in rx {
                    let response = world.handle(req);
                    world.state.lock().unwrap().busy = false;
                    let _ = tx.send(response);
                }
            })?;
        Ok(Self { queue, shared })
    }

    pub fn send(&self, request: Value) -> oneshot::Receiver<Value> {
        let (tx, rx) = oneshot::channel();
        let mut state = self.shared.lock().unwrap();
        let op = request["op"].as_str().unwrap_or_default();
        let immediate = match op {
            _ if request["version"] != 1
                || !request["payload"].is_object()
                || !["id", "session"]
                    .iter()
                    .all(|k| request[*k].as_u64().is_some_and(|v| v <= u32::MAX.into())) =>
            {
                Err("INVALID_REQUEST")
            }
            #[cfg(not(all(feature = "ipc-test", debug_assertions)))]
            "injectPartial" | "scenarioProbe" | "abortNext" => Err("INVALID_REQUEST"),
            #[cfg(all(feature = "ipc-test", debug_assertions))]
            "testHold" => {
                state.barrier = 1;
                Ok(json!(true))
            }
            #[cfg(all(feature = "ipc-test", debug_assertions))]
            "testHeld" => Ok(json!(state.barrier == 2)),
            #[cfg(all(feature = "ipc-test", debug_assertions))]
            "testRelease" => {
                state.barrier = 0;
                Ok(json!(true))
            }
            "beginSave" | "finishSave" | "beginNext" | "finishNext" => Err("INVALID_REQUEST"),
            "advanceStatus" | "saveStatus" if state.busy => {
                if request["session"] != state.session {
                    Err("SESSION_CHANGED")
                } else if let Some(status) = state.statuses.get(&(
                    op.into(),
                    request["payload"]["reference"]
                        .as_str()
                        .unwrap_or_default()
                        .into(),
                )) {
                    let mut result = status.clone();
                    result["id"] = request["id"].clone();
                    let _ = tx.send(result);
                    return rx;
                } else {
                    Err("UNKNOWN")
                }
            }
            _ if state.busy => Err("BUSY"),
            _ => {
                state.busy = true;
                if let Err(e) = self.queue.try_send((request, tx)) {
                    state.busy = false;
                    let (req, tx) = match e {
                        mpsc::TrySendError::Full(job) | mpsc::TrySendError::Disconnected(job) => {
                            job
                        }
                    };
                    let _ = tx.send(reply(&req, Err("SESSION_CHANGED")));
                }
                return rx;
            }
        };
        let _ = tx.send(reply(&request, immediate));
        rx
    }
}

struct Owner {
    root: PathBuf,
    transport: Transport,
    state: Arc<Mutex<State>>,
}
impl Owner {
    fn pause(&self) {
        #[cfg(all(feature = "ipc-test", debug_assertions))]
        {
            let mut state = self.state.lock().unwrap();
            if state.barrier != 1 {
                return;
            }
            state.barrier = 2;
            drop(state);
            while self.state.lock().unwrap().barrier == 2 {
                thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
    fn execute(&mut self, req: &Value, internal: bool) -> Value {
        let text = req.to_string();
        let result = if internal {
            self.transport.internal(&text)
        } else {
            self.transport.dispatch(&text)
        };
        serde_json::from_str(&result).expect("serialized session response")
    }
    fn refresh(&mut self, req: &Value, op: &str) {
        let Some(reference) = req["payload"]["reference"].as_str() else {
            return;
        };
        let query = json!({"version":1,"session":req["session"],"id":req["id"],"op":op,"payload":{"reference":reference}});
        let status = self.execute(&query, true);
        let mut state = self.state.lock().unwrap();
        if state.session == req["session"]
            && (status["ok"] == true || status["code"] == "QUARANTINED")
        {
            state.statuses.insert((op.into(), reference.into()), status);
        }
    }
    fn handle(&mut self, mut req: Value) -> Value {
        let op = req["op"].as_str().unwrap_or_default().to_owned();
        match op.as_str() {
            "readSlot" => reply(&req, slots::read(&self.root, &req["payload"]["slot"])),
            "saveSlot" | "next" => {
                let save = op == "saveSlot";
                let status = if save { "saveStatus" } else { "advanceStatus" };
                req["op"] = json!(if save { "beginSave" } else { "beginNext" });
                let mut result = self.execute(&req, false);
                self.refresh(&req, status);
                if result["value"]["state"] == "pending" {
                    let reference = req["payload"]["reference"].clone();
                    if save {
                        let record = result["value"]["record"].take();
                        let published =
                            slots::publish(&self.root, record, &req["payload"]["mapSeed"], || {
                                self.pause()
                            });
                        req["op"] = json!("finishSave");
                        req["payload"] = json!({"reference":reference,"success":published.is_ok(),"stale":published==Err("STALE_SLOT")});
                    } else {
                        self.pause();
                        req["op"] = json!("finishNext");
                        req["payload"] = json!({"reference":reference,"manualAck":req["payload"]["manualAck"]==true});
                    }
                    result = self.execute(&req, true);
                    self.refresh(&req, status);
                }
                result
            }
            _ => {
                let result = self.execute(&req, false);
                if result["ok"] == true
                    && matches!(op.as_str(), "start" | "scenario" | "load" | "exit")
                {
                    let mut state = self.state.lock().unwrap();
                    state.session = if op == "exit" {
                        Value::Null
                    } else {
                        req["session"].clone()
                    };
                    state.statuses.clear();
                }
                #[cfg(all(feature = "ipc-test", debug_assertions))]
                if op == "injectPartial" {
                    self.refresh(&req, "advanceStatus")
                }
                result
            }
        }
    }
}
