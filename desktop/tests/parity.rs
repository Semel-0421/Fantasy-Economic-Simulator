use fes_desktop::Worker;
use serde_json::{Value, json};

fn request(id: u32, op: &str, payload: Value) -> Value {
    json!({"version":1,"session":1,"id":id,"op":op,"payload":payload})
}
fn call(worker: &Worker, id: u32, op: &str, payload: Value) -> Value {
    let result = worker
        .send(request(id, op, payload))
        .blocking_recv()
        .unwrap();
    assert_eq!(result["version"], 1);
    assert_eq!(result["session"], 1);
    assert_eq!(result["id"], id);
    result
}
fn files() -> Value {
    let mut files = json!({});
    for name in [
        "config",
        "events",
        "facilities",
        "goods",
        "map_nodes",
        "map_routes",
        "market_profiles",
        "recipes",
        "specialties",
    ] {
        files[format!("{name}.csv")] = std::fs::read_to_string(format!("../data/free/{name}.csv"))
            .unwrap()
            .into();
    }
    // Match the paired Worker driver. Stock appears after the first step.
    let config = files["config.csv"]
        .as_str()
        .unwrap()
        .lines()
        .filter(|line| {
            !line.starts_with("world.sized_start,") && !line.starts_with("world.prehistory_weeks,")
        })
        .collect::<Vec<_>>()
        .join("\n");
    files["config.csv"] = json!(format!(
        "{config}\nworld.sized_start,0\nworld.prehistory_weeks,0\n"
    ));
    files
}
#[test]
fn valid_slot_survives_restart_and_rejects_stale_writes() {
    let dir = tempfile::tempdir().unwrap();
    let worker = Worker::new(dir.path().into()).unwrap();
    let start = call(
        &worker,
        1,
        "start",
        json!({"files":files(),"seed":"9007199254740993"}),
    );
    assert_eq!(start["ok"], true, "{start}");
    let turn = call(&worker, 2, "turn", json!({}))["value"].clone();
    for i in 0..9 {
        let payload = json!({"slot":"Auto","expected":i.to_string(),"reference":(100+i).to_string(),"turn":turn,"revision":0,"mapSeed":"9007199254740993"});
        #[cfg(all(feature = "ipc-test", debug_assertions))]
        if i == 8 {
            let before = value(&worker, 30, "readSlot", json!({"slot":"Auto"}));
            assert_eq!(before["generation"], "8");
            assert_eq!(before["reference"], "107");
            value(&worker, 31, "testHold", json!({}));
            let ack = worker.send(request(3 + i, "saveSlot", payload.clone()));
            wait_held(&worker, 32);
            let restart = Worker::new(dir.path().into()).unwrap();
            let durable = value(&restart, 1, "readSlot", json!({"slot":"Auto"}));
            value(&worker, 33, "testRelease", json!({}));
            assert!(durable == before, "publication mixed generations");
            drop(ack);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
            let mut poll_id = 1000;
            loop {
                poll_id += 1;
                let status = call(&worker, poll_id, "saveStatus", json!({"reference":"108"}));
                if status["value"]["state"] == "saved" {
                    break;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "write was not committed"
                );
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(value(&worker, 35, "saveSlot", payload)["generation"], "9");
            continue;
        }
        let save = call(&worker, 3 + i, "saveSlot", payload);
        assert_eq!(save["value"]["generation"], (i + 1).to_string(), "{save}");
    }
    let stale = call(
        &worker,
        12,
        "saveSlot",
        json!({"slot":"Auto","expected":"8","reference":"200","turn":turn,"revision":0}),
    );
    assert_eq!(stale["code"], "STALE_SLOT", "{stale}");
    drop(worker);
    let worker = Worker::new(dir.path().into()).unwrap();
    let loaded = call(&worker, 13, "readSlot", json!({"slot":"Auto"}));
    let record = &loaded["value"];
    assert_eq!(record["generation"], "9");
    assert_eq!(record["reference"], "108");
    assert_eq!(record["mapSeed"], "9007199254740993");
    assert_eq!(record["turn"], turn);
    assert!(record["savedAt"].is_u64());
    assert!(call(&worker, 14, "readSlot", json!({"slot":"../Auto"}))["code"] == "INVALID_SLOT");
}
#[cfg(all(feature = "ipc-test", debug_assertions))]
#[test]
fn pressure_does_not_block_status_or_accept_rejected_work() {
    let dir = tempfile::tempdir().unwrap();
    let w = Worker::new(dir.path().into()).unwrap();
    let start = call(&w, 1, "start", json!({"files":files(),"seed":"7"}));
    assert_eq!(start["ok"], true, "{start}");
    let initial = call(&w, 2, "turn", json!({}))["value"].clone();
    let first = call(
        &w,
        3,
        "next",
        json!({"reference":"30","turn":initial,"revision":0}),
    );
    assert_eq!(first["value"]["state"], "committed", "{first}");
    let turn = first["value"]["closedTurn"].clone();
    let revision = first["value"]["revision"].clone();
    let ack = call(&w, 4, "ackBatch", json!({"revision":revision}));
    assert_eq!(ack["ok"], true, "{ack}");
    for (i, op) in ["saveSlot", "next"].into_iter().enumerate() {
        let base = 10 + i as u32 * 100;
        assert_eq!(call(&w, base, "testHold", json!({}))["value"], true);
        let reference = if i == 0 { "31" } else { "32" };
        let mut payload = json!({"reference":reference,"turn":turn,"revision":revision});
        if i == 0 {
            payload["slot"] = json!("Auto");
            payload["expected"] = json!("0");
        }
        let pending = w.send(request(base + 1, op, payload));
        wait_held(&w, base + 2);
        let saved = call(&w, base + 3, "saveStatus", json!({"reference":"31"}));
        let advanced = call(
            &w,
            base + 4,
            "advanceStatus",
            json!({"reference":if i==0 {"30"}else{"32"}}),
        );
        let rejected = call(
            &w,
            base + 5,
            "next",
            json!({"reference":"99","turn":turn,"revision":revision}),
        );
        call(&w, base + 6, "testRelease", json!({}));
        let done = pending.blocking_recv().unwrap();
        assert_eq!(
            saved["value"]["state"],
            if i == 0 { "pending" } else { "saved" },
            "{saved}"
        );
        assert_eq!(
            advanced["value"]["state"],
            if i == 0 { "committed" } else { "pending" },
            "{advanced}"
        );
        assert_eq!(rejected["code"], "BUSY");
        assert_eq!(done["ok"], true, "{done}");
        assert_eq!(
            call(&w, base + 7, "advanceStatus", json!({"reference":"99"}))["code"],
            "UNKNOWN"
        );
    }
}
fn value(w: &Worker, id: u32, op: &str, payload: Value) -> Value {
    let mut answer = call(w, id, op, payload);
    assert_eq!(answer["ok"], true, "{op}: {answer}");
    answer["value"].take()
}

#[test]
fn consent_and_lost_reply_reconcile_one_real_purchase() {
    use fes_sim::client::protocol::Reply;
    let dir = tempfile::tempdir().unwrap();
    let worker = Worker::new(dir.path().into()).unwrap();
    let w = &worker;
    let start = value(
        w,
        1,
        "start",
        json!({"files":files(),"seed":"9007199254740993"}),
    );
    let stocked = value(
        w,
        20,
        "next",
        json!({"turn":start["turn"],"revision":0,"reference":"40"}),
    );
    let purse = value(w, 2, "view", json!({"name":"purse"}));
    let cart = value(w, 3, "view", json!({"name":"cargo"}));
    let mut order = value(
        w,
        4,
        "previewPurchase",
        json!({"command":{"BuyGoods":{"good":161,"quantity":1,"pay_from_deposit":false}}}),
    );
    assert_eq!(order["funding"]["max_debit"], "37");
    assert_eq!(order["site"], 18);
    assert_eq!(
        call(w, 5, "queue", json!({"command":order["command"]}))["code"],
        "CONSENT_REQUIRED"
    );
    let mut raw = order.clone();
    raw["reference"] = json!("8");
    raw["funding"].as_object_mut().unwrap().remove("max_debit");
    assert_eq!(
        call(w, 18, "submit", json!({"order":raw}))["code"],
        "INVALID_REQUEST"
    );
    raw.as_object_mut().unwrap().remove("funding");
    assert_eq!(
        call(w, 6, "submit", json!({"order":raw}))["code"],
        "CONSENT_REQUIRED"
    );
    assert_eq!(
        call(w, 7, "submit", json!({"order":order}))["code"],
        "REFERENCE_REQUIRED"
    );
    assert_eq!(value(w, 8, "revision", json!({})), stocked["revision"]);
    assert_eq!(value(w, 9, "view", json!({"name":"cargo"})), cart);
    assert_eq!(value(w, 10, "view", json!({"name":"purse"})), purse);
    order["reference"] = json!("9007199254740993");

    let submit = json!({"order":order});
    let accepted = value(w, 11, "submit", submit.clone());
    assert_eq!(accepted["reference"], order["reference"]);
    assert_eq!(accepted["queueRevision"], 1);
    assert_eq!(value(w, 12, "submit", submit.clone()), accepted);
    let mut conflict = submit.clone();
    conflict["order"]["funding"]["max_debit"] = json!("0");
    assert_eq!(call(w, 13, "submit", conflict)["code"], "REF_CONFLICT");
    let advance = value(
        w,
        14,
        "next",
        json!({"reference":"41","revision":accepted["revision"],"turn":stocked["closedTurn"]}),
    );
    let row = value(w, 15, "receipt", json!({"reference":order["reference"]}));
    assert_eq!(row["filled"], 1);
    assert_eq!(row["good"], order["command"]["BuyGoods"]["good"]);
    assert_eq!(row["closeTurn"], advance["closedTurn"]);
    let debit = order["funding"]["max_debit"]
        .as_str()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    assert_eq!(
        row["cash"],
        json!([[order["funding"]["currency"], (-debit).to_string()]])
    );
    assert_eq!(value(w, 16, "submit", submit)["receipt"], row);
    let bytes = serde_json::from_value::<Vec<u8>>(value(
        w,
        17,
        "batch",
        json!({"turn":advance["closedTurn"]}),
    ))
    .unwrap();
    let batch = Reply::new(1, 17).receive(&bytes, None).unwrap();
    assert_eq!(batch.seed, 9007199254740993);
    assert_eq!(batch.table.len(), 1);
    assert_eq!(batch.table[0].1, -debit);
}

#[cfg(all(feature = "ipc-test", debug_assertions))]
#[test]
fn direct_scenario_acceptance_and_quarantine() {
    let text = r#"(id: "t", title: "Test", seed: 3, start_node: "aur_n1_r1_c1_v1",
        start_coins: 5000, weeks: 8, objectives: [],
        events: [(id: "offer", trigger: Week(1), effects: [
            OfferContract(id: "c1", good: "grain", quantity: 2,
                node: "aur_n1_r1_c2", reward: 900, deadline_week: 5, text: "")
        ])])"#;
    for broken in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let w = Worker::new(dir.path().into()).unwrap();
        let start = value(&w, 1, "scenario", json!({"files":files(),"text":text}));
        let first = value(
            &w,
            2,
            "next",
            json!({"reference":"1","turn":start["turn"],"revision":0}),
        );
        let offer = value(&w, 3, "scenarioProbe", json!({}));
        assert_eq!(offer["reserved"], "0");
        let accept = json!({"contract":"c1"});
        if broken {
            let fault = call(&w, 4, "injectPartial", json!({"reference":"2"}));
            assert_eq!(fault["code"], "QUARANTINED", "{fault}");
            assert_eq!(call(&w, 5, "accept", accept)["code"], "QUARANTINED");
            assert_eq!(value(&w, 6, "scenarioProbe", json!({})), offer);
            assert_eq!(
                call(&w, 7, "advanceStatus", json!({"reference":"2"}))["code"],
                "QUARANTINED"
            );
            assert_eq!(
                value(&w, 8, "advanceStatus", json!({"reference":"1"}))["closedTurn"],
                first["closedTurn"]
            );
        } else {
            value(&w, 4, "accept", accept.clone());
            let accepted = value(&w, 5, "scenarioProbe", json!({}));
            assert_eq!(accepted["reserved"], "900");
            value(&w, 6, "accept", accept);
            assert_eq!(value(&w, 7, "scenarioProbe", json!({})), accepted);
        }
    }
}
#[cfg(all(feature = "ipc-test", debug_assertions))]
fn wait_held(w: &Worker, id: u32) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while call(w, id, "testHeld", json!({}))["value"] != true {
        assert!(
            std::time::Instant::now() < deadline,
            "worker did not hit barrier"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
