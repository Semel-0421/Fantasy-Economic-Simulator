#![cfg(feature = "scenario")]
use fes_sim::client::transport::{validate_record, Transport};
use serde_json::{json, Value};

fn files() -> Value {
    let mut files = json!({});
    for entry in std::fs::read_dir(fes_core::testing::flat_free_data_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            files[path.file_name().unwrap().to_str().unwrap()] =
                json!(std::fs::read_to_string(path.clone()).unwrap());
        }
    }
    files
}

#[test]
fn serialized_commands_are_fenced_and_saves_match_external_generations() {
    let mut owner = Transport::default();
    let mut id = 0;
    let mut call = |session: u32, op: &str, payload: Value| -> Value {
        id += 1;
        let req = json!({"version":1,"session":session,"id":id,"op":op,"payload":payload});
        serde_json::from_str(&owner.dispatch(&req.to_string())).unwrap()
    };
    let start = call(
        1,
        "start",
        json!({"files":files(),"seed":"9007199254740993"}),
    );
    assert_eq!(start["value"]["turn"], 0, "{start}");
    let raw = json!({"command":{"BuyGoods":{"good":1,"quantity":1,"pay_from_deposit":false}}});
    assert_eq!(call(1, "queue", raw)["code"], "CONSENT_REQUIRED");
    let w =
        json!({"reference":"9007199254740993","expected":"8","slot":"Auto","revision":0,"turn":0});
    let save = call(1, "beginSave", w.clone());
    let mut record = save["value"]["record"].clone();
    assert!(validate_record(&record.to_string()));
    assert_eq!(
        call(1, "saveStatus", w.clone())["value"]["state"],
        "pending"
    );
    assert_eq!(
        call(
            1,
            "finishSave",
            json!({"reference":"9007199254740993","success":true})
        )["value"]["generation"],
        "9"
    );
    assert_eq!(call(1, "beginSave", w)["value"]["state"], "saved");
    let n = json!({"reference":"1","turn":0,"revision":0});
    assert_eq!(call(1, "beginNext", n.clone())["value"]["state"], "pending");
    assert_eq!(
        call(1, "advanceStatus", n.clone())["value"]["state"],
        "pending"
    );
    assert_eq!(call(1, "finishNext", n.clone())["value"]["closedTurn"], 1);
    assert_eq!(call(1, "next", n)["value"]["closedTurn"], 1);
    assert_eq!(
        call(1, "next", json!({"reference":"1","turn":1,"revision":0}))["code"],
        "REF_CONFLICT"
    );
    assert_eq!(
        call(
            2,
            "load",
            json!({"files":files(),"record":record,"branch":"123"})
        )["value"]["turn"],
        0
    );
    assert_eq!(call(1, "turn", json!({}))["code"], "SESSION_CHANGED");
    record["turn"] = json!(1);
    assert!(!validate_record(&record.to_string()));
}

#[test]
fn confirmed_trade_matches_receipt_and_binary_batch() {
    use fes_sim::client::protocol::Reply;
    let mut owner = Transport::default();
    let mut id = 0;
    let mut call = |op: &str, payload: Value| -> Value {
        id += 1;
        let req = json!({"version":1,"session":1,"id":id,"op":op,"payload":payload});
        serde_json::from_str(&owner.dispatch(&req.to_string())).unwrap()
    };
    let seed = "9007199254740993";
    let start = call("start", json!({"files":files(),"seed":seed,"branch":"11"}));
    assert_eq!(start["ok"], true, "{start}");
    assert_eq!(
        call("next", json!({"turn":0,"revision":0,"reference":"3"}))["ok"],
        true
    );
    let node = call("view", json!({"name":"purse"}))["value"]["node"].clone();
    let market = call("view", json!({"name":"market","arg":node}));
    let mut order = market["value"]["quotes"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|q| {
            let command =
                json!({"BuyGoods":{"good":q["good"],"quantity":1,"pay_from_deposit":false}});
            let mut quote = call("previewPurchase", json!({"command":command}));
            (quote["ok"] == true && quote["value"]["position"]["error"].is_null())
                .then(|| quote["value"].take())
        })
        .expect("a purchasable good");
    order.as_object_mut().unwrap().remove("position");
    order["reference"] = json!("91");
    let max = order["funding"]["max_debit"]
        .as_str()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    assert!(max > 0);
    let submit = call("submit", json!({"order":order}));
    assert_eq!(submit["value"]["reference"], "91", "{submit}");
    assert_eq!(
        call("submit", json!({"order":order})),
        json!({"version":1,"session":1,"id":submit["id"].as_u64().unwrap()+1,"ok":true,"value":submit["value"]})
    );
    let result = call("next", json!({"turn":1,"revision":2,"reference":"4"}));
    assert_eq!(result["value"]["closedTurn"], 2, "{result}");
    let row = call("receipt", json!({"reference":"91"}));
    assert_eq!(row["value"]["cash"][0][1], (-max).to_string());
    let batch = call("batch", json!({"turn":2}));
    let bytes: Vec<u8> = serde_json::from_value(batch["value"].clone()).unwrap();
    let decoded = Reply::new(1, id).receive(&bytes, None).unwrap();
    assert_eq!(decoded.seed.to_string(), seed);
    assert_eq!(decoded.table[0].1, -max);
}
