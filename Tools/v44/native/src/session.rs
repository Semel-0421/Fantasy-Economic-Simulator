use crate::{
    immediate,
    slot::{GREETING_NODES, Snapshot},
    trade::{FREE_LAST, Game, Side},
};
use fes_sim::{PlayerCommand, SimEventRecord, TurnReport, commands::RejectReason};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Debug, serde::Serialize)]
pub(crate) struct Refusal {
    code: &'static str,
    args: serde_json::Map<String, Value>,
    text: String,
}

impl Refusal {
    pub(crate) fn old_save() -> Self {
        Self {
            code: "old_save",
            args: serde_json::Map::new(),
            text: "이전 버전의 저장 기록은 열 수 없습니다. 파일은 그대로 보관됩니다.".into(),
        }
    }
}

impl From<RejectReason> for Refusal {
    fn from(reason: RejectReason) -> Self {
        Self {
            code: reason.code.as_str(),
            args: reason
                .args
                .into_iter()
                .map(|(key, n)| (key, crate::trade::amount(n)))
                .collect(),
            text: reason.text,
        }
    }
}

impl From<String> for Refusal {
    fn from(text: String) -> Self {
        RejectReason::other(text).into()
    }
}

impl From<&str> for Refusal {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<Refusal> for String {
    fn from(error: Refusal) -> Self {
        error.text
    }
}

#[cfg(test)]
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

// The shell queues one player command per step. Event serde omits its code and args.
pub(crate) fn check_report(report: &TurnReport) -> Result<(), Refusal> {
    for event in &report.events {
        if let SimEventRecord::CommandRejected {
            command: Some(_),
            code,
            args,
            reason,
            ..
        } = event
        {
            return Err(RejectReason {
                code: *code,
                args: args.clone(),
                text: reason.clone(),
            }
            .into());
        }
    }
    Ok(())
}

#[derive(serde::Serialize, Deserialize, Clone, PartialEq)]
pub struct Request {
    session: Option<String>,
    id: u64,
    version: u64,
    op: String,
    payload: Value,
}

impl Request {
    fn start_era(&self) -> Result<u8, &'static str> {
        const INVALID: &str = "시작 시대를 확인하세요.";
        let fields = self.payload.as_object().ok_or(INVALID)?;
        if fields.is_empty() {
            return Ok(1);
        }
        if fields.len() != 1 {
            return Err(INVALID);
        }
        fields
            .get("startEra")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .filter(|n| (1..=FREE_LAST).contains(n))
            .ok_or(INVALID)
    }
}

pub struct Session {
    live: Option<Game>,
    progress: Option<Progress>,
    key: String,
    path: PathBuf,
    last: u64,
    version: u64,
    current: Option<Snapshot>,
    last_reply: Option<(Request, Value)>,
}

pub(crate) const STORY_VILLAGES: [&str; 10] = [
    "k0n2r1c0v3",
    "k1n4r1c0v3",
    "k2n1r1c0v2",
    "k2n2r1c0v4",
    "k2n3r1c0v3",
    "k3n1r1c0v1",
    "k3n3r1c0v0",
    "k4n2r1c0v1",
    "k4n3r1c0v1",
    "k4n4r1c0v3",
];

fn greet(view: &mut Value, payload: &Value) -> Result<bool, &'static str> {
    let key = payload["nodeKey"].as_str().ok_or("마을을 확인하세요.")?;
    let villages: &[&str] = if view["story"].is_null() && view["large"] != true {
        &GREETING_NODES
    } else {
        &STORY_VILLAGES
    };
    if !villages.contains(&key)
        || view["story"]["ended"] == true
        || view["journey"]["active"] == true
        || view["settlement"]["nodeKey"] != key
    {
        return Err("이곳에서는 인사할 수 없습니다.");
    }
    if !view["greetings"][key].is_null() {
        return Ok(false);
    }
    view["greetings"][key] = json!("first");
    Ok(true)
}

impl Session {
    #[cfg(test)]
    pub(crate) fn live_simulation(&self) -> &fes_sim::Simulation {
        &self.live.as_ref().unwrap().0
    }

    pub fn new(path: PathBuf) -> Self {
        Self {
            live: None,
            progress: None,
            key: uuid::Uuid::new_v4().to_string(),
            path,
            last: 0,
            version: 0,
            current: None,
            last_reply: None,
        }
    }

    pub fn handle(&mut self, r: Request) -> Value {
        let mut reply = json!({"id":r.id,"session":self.key,"version":self.version,"ok":false});
        if r.op == "hello" {
            self.key = uuid::Uuid::new_v4().to_string();
            self.last = r.id;
            self.last_reply = None;
            return json!({"id":r.id,"session":self.key,"version":self.version,"ok":true,"value":3});
        }
        if let Some((prior, result)) = &self.last_reply
            && r.session == prior.session
            && r.id == prior.id
            && result["value"]["outcome"].is_object()
        {
            if prior != &r {
                let reason = RejectReason::new(
                    fes_sim::commands::RejectCode::RequestConflict,
                    &[],
                    "This request id was used for another command.",
                );
                reply["error"] = json!(Refusal::from(reason));
                return reply;
            }
            let mut replay = result.clone();
            replay["value"]["outcome"]["replayed"] = json!(true);
            return replay;
        }
        if r.session.as_ref() != Some(&self.key) || r.id <= self.last {
            reply["error"] = json!(Refusal::from("만료되거나 중복된 요청입니다."));
            return reply;
        }
        self.last = r.id;
        if r.op == "lastReply" {
            if let Some((prior, result)) = &self.last_reply
                && r.payload["target"] == prior.id
                && r.payload["op"] == prior.op
            {
                let mut recovered = result.clone();
                recovered["id"] = json!(r.id);
                return recovered;
            }
            reply["missing"] = json!(true);
            return reply;
        }
        let result = if r.version == self.version {
            self.run(&r)
        } else {
            Err("시장 정보가 변경되었습니다.".into())
        };
        match result {
            Ok(mut value) => {
                if self.progress.is_some()
                    && let Some(game) = &self.live
                {
                    crate::crops::chapter_reply(game.0.context(), &mut value);
                }
                reply["ok"] = json!(true);
                reply["value"] = value;
                reply["version"] = json!(self.version);
            }
            Err(error) => reply["error"] = json!(error),
        }
        if matches!(
            r.op.as_str(),
            "start"
                | "startLarge"
                | "loadLarge"
                | "greet"
                | "load"
                | "save"
                | "buy"
                | "sell"
                | "cancelPurchase"
                | "travel"
                | "plannedJourney"
                | "walkTiles"
                | "leaveGoods"
                | "wait"
                | "advance"
                | "take"
                | "business"
                | "show"
                | "counter"
                | "storyStart"
                | "storyResume"
                | "contract"
        ) {
            self.last_reply = Some((r, reply.clone()));
        }
        reply
    }

    fn finish(
        r: &Request,
        previous: &Snapshot,
        game: &Game,
        mut row: Value,
    ) -> Result<Snapshot, String> {
        let mut next = Snapshot::capture(game, previous.view["ledger"].clone())?;
        if game.0.is_scenario() {
            for k in ["id", "intro", "events"] {
                next.view["story"][k] = previous.view["story"][k].clone()
            }
            if let Some(messages) = row.get("messages").and_then(Value::as_array) {
                next.view["story"]["events"]
                    .as_array_mut()
                    .unwrap()
                    .extend(messages.iter().cloned());
            }
        }
        if previous.view["greetings"].is_object() {
            next.view["greetings"] = previous.view["greetings"].clone();
            if (next.view["onTheRoad"]
                .as_bool()
                .unwrap_or(next.view["journey"]["active"] == true)
                || next.view["node"] != previous.view["node"])
                && let Some(key) = previous.view["settlement"]["nodeKey"].as_str()
                && next.view["greetings"][key] == "first"
            {
                next.view["greetings"][key] = json!("return");
            }
        }
        if r.op == "counter" && r.payload.get("bank").is_some() {
            crate::bank::settle(&mut row, &previous.view, &next.view);
        }
        row["requestId"] = json!(r.id);
        row["session"] = json!(r.session);
        row["from"] = previous.view["node"].clone();
        row["at"] = next.view["node"].clone();
        row["orderWeek"] = previous.view["week"].clone();
        row["week"] = next.view["week"].clone();
        row["balance"] = next.view["balance"].clone();
        let lot = &previous.view["board"]["lot"];
        if next.view["board"]["lot"].is_null() && (!lot.is_null() || r.op == "take") {
            row["closedLot"] = if lot.is_null() {
                row["id"].clone()
            } else {
                lot["id"].clone()
            };
        }
        next.view["ledger"].as_array_mut().unwrap().push(row);
        Ok(next)
    }

    fn order(snap: &Snapshot, r: &Request) -> Result<(Side, u32, u32), Refusal> {
        let default = if r.op == "sell" {
            Side::Sell
        } else {
            Side::Buy
        };
        let side = r
            .payload
            .get("side")
            .map(Side::deserialize)
            .transpose()
            .map_err(|_| "거래 방향을 확인하세요.")?
            .unwrap_or(default);
        if r.op != "preview" && side != default {
            return Err("거래 방향을 확인하세요.".into());
        }
        let number = |key: &str| {
            r.payload[key]
                .as_u64()
                .and_then(|x| u32::try_from(x).ok())
                .ok_or("품목과 수량을 확인하세요.")
        };
        let (good, qty) = (number("good")?, number("qty")?);

        if qty == 0
            || !snap.view["goods"]
                .as_array()
                .unwrap()
                .iter()
                .any(|g| g["good"] == good)
        {
            return Err("품목과 수량을 확인하세요.".into());
        }
        Ok((side, good, qty))
    }

    fn immediate(
        snap: &Snapshot,
        r: &Request,
        game: &mut Game,
    ) -> Result<Option<(Value, Value)>, Refusal> {
        let p = &r.payload;
        let (command, row) = match r.op.as_str() {
            "preview" | "buy" | "sell" => {
                let (side, good, qty) = Self::order(snap, r)?;
                let good = i32::try_from(good).map_err(|_| "품목을 확인하세요.")?;
                let quantity = i32::try_from(qty).map_err(|_| "수량을 확인하세요.")?;
                let cmd = match side {
                    Side::Buy => PlayerCommand::BuyGoods {
                        good,
                        quantity,
                        pay_from_deposit: immediate::deposit(p)?,
                    },
                    Side::Sell => PlayerCommand::SellGoods { good, quantity },
                };
                (cmd, json!({}))
            }
            "cancelPurchase" if p.as_object().is_none_or(|obj| obj.len() != 1) => {
                return Err("매입 취소는 영수증 전체에만 적용됩니다.".into());
            }
            "cancelPurchase" => (
                PlayerCommand::CancelPurchase {
                    receipt: immediate::id(p)?,
                },
                json!({}),
            ),
            "counter"
                if matches!(
                    p["op"].as_str(),
                    Some("ConsignGoods" | "WithdrawConsignment")
                ) =>
            {
                Self::require_settlement(game)?;
                let actions = &snap.view["actions"];
                let cmd = crate::counter::selected_command(actions, p)?;
                let mut row = crate::counter::execute(&mut game.0, actions, p, false)?;
                row["action"] = json!("counter");
                (cmd, row)
            }
            "business" if p["kind"] == "MoveCargo" => {
                let cmd = crate::business::parse(p)?;
                let mut row = crate::business::operate(&mut game.0, p, false)?;
                row["committed"] = json!(true);
                (cmd, row)
            }
            _ => return Ok(None),
        };
        // The append-only ledger survives hello and reload. Previews discard the candidate.
        let request = snap.view["ledger"]
            .as_array()
            .ok_or("장부를 확인하세요.")?
            .len() as u64
            + 1;
        immediate::apply(&mut game.0, command, request, row).map(Some)
    }

    fn require_settlement(game: &Game) -> Result<(), Refusal> {
        if fes_sim::views::purse(game.0.context()).on_the_road {
            return Err("이동이 끝난 뒤 이용하세요.".into());
        }
        Ok(())
    }

    fn action(snap: &Snapshot, r: &Request, game: &mut Game) -> Result<Value, Refusal> {
        let turn = game.0.turn();
        let watched = crate::settlements::auctions(game.0.context());
        let mut row = Self::action_row(snap, r, game)?;
        if game.0.turn() != turn && !r.op.starts_with("preview") {
            crate::settlements::append(game.0.context(), &watched, &mut row);
        }
        Ok(row)
    }

    fn action_row(snap: &Snapshot, r: &Request, game: &mut Game) -> Result<Value, Refusal> {
        match r.op.as_str() {
            "contract" => {
                let id = r.payload["contract"].as_str().ok_or("계약을 선택하세요.")?;
                game.0
                    .accept_contract(id)
                    .map_err(|_| "계약을 수락할 수 없습니다.")?;
                Ok(json!({"action":"contract","contract":id}))
            }
            "previewShow" | "show" => {
                if game.0.is_scenario() {
                    return Err("시나리오에서는 전시할 수 없습니다.".into());
                }
                Self::require_settlement(game)?;
                crate::civic::operate(&mut game.0, &r.payload, r.op == "show")
            }
            "previewTravel"
            | "travel"
            | "wait"
            | "advance"
            | "previewTake"
            | "take"
            | "business"
            | "previewBusiness"
            | "counter"
            | "previewCounter"
            | "previewPlannedJourney"
            | "plannedJourney"
            | "walkTiles"
            | "leaveGoods" => {
                if matches!(
                    r.op.as_str(),
                    "previewCounter" | "counter" | "previewTake" | "take"
                ) || (matches!(r.op.as_str(), "previewBusiness" | "business")
                    && matches!(
                        r.payload["kind"].as_str(),
                        Some("SetFacilityControl" | "SetFacilityRequests")
                    ))
                {
                    Self::require_settlement(game)?;
                }
                let mut row = match r.op.as_str() {
                    "previewCounter" | "counter" => {
                        let commit = r.op == "counter";
                        let result = if r.payload.get("bank").is_some() {
                            crate::bank::execute(
                                &mut game.0,
                                &snap.view["privateBanks"],
                                &r.payload,
                                commit,
                            )?
                        } else {
                            crate::counter::execute(
                                &mut game.0,
                                &snap.view["actions"],
                                &r.payload,
                                commit,
                            )?
                        };
                        if !commit {
                            return Ok(result);
                        }
                        result
                    }
                    "previewTravel" => {
                        return crate::journey::travel(&mut game.0, &r.payload, false);
                    }
                    "previewTake" => return crate::orders::take(&mut game.0, &r.payload, false),
                    "previewBusiness" => {
                        return crate::business::operate(&mut game.0, &r.payload, false);
                    }
                    "business" => crate::business::operate(&mut game.0, &r.payload, true)?,
                    "previewPlannedJourney" => {
                        return crate::journey::planned(&mut game.0, &r.payload, false);
                    }
                    "plannedJourney" => crate::journey::planned(&mut game.0, &r.payload, true)?,
                    "walkTiles" | "leaveGoods" => {
                        crate::journey::road_order(&mut game.0, &r.op, &r.payload)?
                    }
                    "travel" => crate::journey::travel(&mut game.0, &r.payload, true)?,
                    "take" => crate::orders::take(&mut game.0, &r.payload, true)?,
                    "wait" => crate::journey::wait(&mut game.0)?,
                    _ => crate::journey::advance(&mut game.0)?,
                };
                row["action"] = json!(r.op);
                Ok(row)
            }
            "preview" | "buy" | "sell" => {
                let (side, good, qty) = Self::order(snap, r)?;
                game.trade(side, r.op != "preview", good, qty)
            }
            _ => Err("지원하지 않는 요청입니다.".into()),
        }
    }
    fn run(&mut self, r: &Request) -> Result<Value, Refusal> {
        let path = self.path.with_file_name("story-p4-v2.slot");
        let large_path = self.path.with_file_name("large-p4-v2.slot");
        let active = || self.current.as_ref().ok_or("게임을 먼저 시작하세요.");
        let mut outcome = None;
        let next = match r.op.as_str() {
            "freeEras" => return Ok(json!((1..=FREE_LAST).collect::<Vec<_>>())),
            "readLarge" => {
                return Ok(json!(crate::slot::exists(&crate::slot::readable_path(
                    &large_path
                )?)?));
            }
            "readSlot" => {
                return Ok(json!(crate::slot::exists(&crate::slot::readable_path(
                    &self.path
                )?)?));
            }
            "readStory" => {
                return Ok(json!(crate::slot::exists(&crate::slot::readable_path(
                    &path
                )?)?));
            }
            "tilesInReach" => {
                let snap = active()?;
                if let Some(game) = &self.live {
                    return crate::journey::reachable(game.0.context(), &r.payload);
                }
                return crate::journey::reachable(snap.game()?.0.context(), &r.payload);
            }
            "view" => return Ok(active()?.view.clone()),
            "geography" | "atlasState" | "mapListings" | "mapRoutes" | "macroReports"
            | "research" => {
                let read = |ctx: &fes_sim::context::SimContext| match r.op.as_str() {
                    "geography" => crate::atlas::geography(ctx),
                    "atlasState" => crate::atlas::state(ctx),
                    "mapListings" => crate::atlas::listings(ctx),
                    "macroReports" => crate::insights::macro_reports(ctx, &r.payload),
                    "research" => crate::research::view(ctx),
                    _ => crate::atlas::plans(ctx, &r.payload),
                };
                let snap = active()?;
                if r.op == "research" && !snap.view["story"].is_null() {
                    return Err("시나리오에서는 연구소를 이용할 수 없습니다.".into());
                }
                if let Some(game) = &self.live {
                    return Ok(read(game.0.context()));
                }
                return Ok(read(snap.game()?.0.context()));
            }
            "splendour" => {
                let snap = active()?;
                let read = |ctx: &fes_sim::SimContext| {
                    crate::insights::splendour(ctx, &r.payload).map_err(Refusal::from)
                };
                if let Some(game) = &self.live {
                    return read(game.0.context());
                }
                return read(snap.game()?.0.context());
            }
            "community" => {
                let snap = active()?;
                if !snap.view["story"].is_null() {
                    return Err("자유 모드에서 지역 현황을 확인하세요.".into());
                }
                if let Some(game) = &self.live {
                    return Ok(crate::community::community(&game.0));
                }
                return Ok(crate::community::community(&snap.game()?.0));
            }
            "securities" => {
                let snap = active()?;
                if let Some(game) = &self.live {
                    return Ok(crate::invest::publication(game.0.context()));
                }
                return Ok(crate::invest::publication(snap.game()?.0.context()));
            }
            "greet" => {
                let snap = self.current.as_mut().ok_or("게임을 먼저 시작하세요.")?;
                if greet(&mut snap.view, &r.payload)?
                    && let Some(log) = &mut self.progress
                {
                    log.steps.push(r.clone());
                }
                self.version += 1;
                return Ok(snap.view.clone());
            }
            "save" => {
                let snap = self.current.as_mut().ok_or("게임을 먼저 시작하세요.")?;
                let route: Option<crate::slot::Itinerary> =
                    serde_json::from_value(r.payload["itinerary"].clone())
                        .map_err(|_| "경로 정보를 확인하세요.")?;
                if route
                    .as_ref()
                    .is_some_and(|trip| !trip.valid_for(&snap.view))
                {
                    return Err("현재 위치와 경로가 맞지 않습니다.".into());
                }
                if let Some(log) = &mut self.progress {
                    log.itinerary = route;
                    log.save(&path, &snap.view)?;
                } else {
                    snap.itinerary = route;
                    snap.save(if snap.view["large"] == true {
                        &large_path
                    } else {
                        &self.path
                    })?
                }
                return Ok(snap.view.clone());
            }
            "startLarge" | "loadLarge" => {
                let (snap, game) = if r.op == "startLarge" {
                    let mut game = Game::free(true, r.start_era()?)?;
                    immediate::open(&mut game.0)?;
                    (Snapshot::capture(&game, json!([]))?, game)
                } else {
                    Snapshot::load_free(&crate::slot::readable_path(&large_path)?, true)?
                };
                self.live = Some(game);
                self.progress = None;
                snap
            }
            "start" | "load" => {
                let snap = if r.op == "start" {
                    let mut game = Game::free(false, r.start_era()?)?;
                    immediate::open(&mut game.0)?;
                    Snapshot::capture(&game, json!([]))?
                } else {
                    Snapshot::load(&crate::slot::readable_path(&self.path)?)?
                };
                self.live = None;
                self.progress = None;
                snap
            }
            "storyStart" | "storyResume" => {
                let (progress, game, snap) = if r.op == "storyResume" {
                    Progress::load(&crate::slot::readable_path(&path)?)?
                } else {
                    let id = r.payload["id"]
                        .as_u64()
                        .and_then(|id| u8::try_from(id).ok())
                        .ok_or("시나리오를 선택하세요.")?;
                    let log = Progress {
                        itinerary: None,
                        id,
                        steps: Vec::new(),
                    };
                    let (game, snap) = log.restore()?;
                    (log, game, snap)
                };
                self.live = Some(game);
                self.progress = Some(progress);
                snap
            }
            _ => {
                let snap = active()?;
                if snap.view["story"]["ended"] == true {
                    return Err("종료된 시나리오입니다.".into());
                }
                let mut game = match &self.progress {
                    Some(log) => match self.live.take() {
                        Some(g) => g,
                        None => log.restore()?.0,
                    },
                    None => match self.live.take() {
                        Some(g) => g,
                        None => snap.game()?,
                    },
                };
                // Rebuilding a large world from its bytes takes seconds. Reads keep the live one.
                let large = snap.view["large"] == true;
                let result = if self.progress.is_none() {
                    let read = match r.op.as_str() {
                        "tradeBoard" => Some(immediate::board(&game.0, &r.payload)),
                        "receipt" => Some(
                            immediate::id(&r.payload).map(|id| immediate::receipt(&game.0, id)),
                        ),
                        _ => None,
                    };
                    if let Some(read) = read {
                        self.live = large.then_some(game);
                        return read;
                    }
                    if let Some((mut row, applied)) = Self::immediate(snap, r, &mut game)? {
                        if r.op == "preview" {
                            row["balance"] = snap.view["balance"].clone();
                            row["holding"] = snap.view["goods"]
                                .as_array()
                                .and_then(|goods| {
                                    goods.iter().find(|g| g["good"] == r.payload["good"])
                                })
                                .ok_or("품목을 확인하세요.")?["holding"]
                                .clone();
                            row.as_object_mut().unwrap().remove("receipt");
                        }
                        outcome = Some(applied);
                        Ok(row)
                    } else {
                        Self::action(snap, r, &mut game)
                    }
                } else {
                    Self::action(snap, r, &mut game)
                };
                if r.op.starts_with("preview") {
                    // Only an order preview applies its command to the candidate.
                    if self.progress.is_some() || (large && r.op != "preview") {
                        self.live = Some(game)
                    }
                    return result;
                }
                let row = result?;
                if self.progress.is_none() && outcome.is_none() {
                    immediate::open(&mut game.0)?;
                }
                let next = Self::finish(r, snap, &game, row)?;
                if let Some(log) = &mut self.progress {
                    log.steps.push(r.clone());
                }
                if self.progress.is_some() || next.view["large"] == true {
                    self.live = Some(game);
                }
                next
            }
        };
        self.version += 1;
        let mut view = next.view.clone();
        // Keep the optional load response out of the scenario replay view.
        let route = match r.op.as_str() {
            "storyResume" => self.progress.as_ref().and_then(|p| p.itinerary.as_ref()),
            "load" | "loadLarge" => next.itinerary.as_ref(),
            _ => None,
        };
        if let Some(route) = route.filter(|trip| trip.valid_for(&view)) {
            view["itinerary"] = json!(route);
        }
        self.current = Some(next);
        Ok(match outcome {
            Some(outcome) => json!({"outcome":outcome,"view":view}),
            None => view,
        })
    }
}

// A scenario snapshot cannot be loaded by the free-mode loader. Reapply only
// validated native commands, then verify the resulting player-visible state.
#[derive(serde::Serialize, Deserialize)]
struct Progress {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    itinerary: Option<crate::slot::Itinerary>,
    id: u8,
    steps: Vec<Request>,
}
const BAD_STORY: &str = "시나리오 기록이 손상됐거나 현재 데이터와 맞지 않습니다.";
const STORY_HEADER: &[u8] = b"FES-P4/story/2\0";
const MAX_STORY: usize = 1_048_576;

// Detect truncation and damaged commands before reconstructing a large world.
fn story_body(bytes: &[u8]) -> Result<&[u8], Refusal> {
    use sha2::{Digest, Sha256};
    // The first format was a JSON command log followed by a view checksum.
    if bytes.starts_with(b"FES-V44/story/")
        || bytes.starts_with(b"FES-P4/story/1\0")
        || (bytes.starts_with(b"{")
            && bytes.len() > 32
            && serde_json::from_slice::<Progress>(&bytes[..bytes.len() - 32]).is_ok())
    {
        return Err(Refusal::old_save());
    }
    let (expected, body) = bytes
        .strip_prefix(STORY_HEADER)
        .and_then(|b| b.split_at_checked(32))
        .ok_or(BAD_STORY)?;
    if Sha256::digest(body)[..] != *expected {
        return Err(BAD_STORY.into());
    }
    Ok(body)
}
fn story_checksum(body: &[u8], view: &Value) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::new()
        .chain_update(body)
        .chain_update(view.to_string())
        .finalize()
        .into()
}

fn story_matches(body: &[u8], view: &Value, expected: &[u8]) -> bool {
    if story_checksum(body, view) == expected {
        return true;
    }
    // Earlier v2 snapshots did not include the derived journal entries.
    let mut legacy = view.clone();
    let Some(rows) = legacy["ledger"].as_array_mut() else {
        return false;
    };
    for row in rows.iter_mut().filter_map(Value::as_object_mut) {
        row.remove("audit");
        row.remove("settlements");
    }
    story_checksum(body, &legacy) == expected
}

impl Progress {
    fn too_many_steps(&self) -> bool {
        self.steps.len() > 64 + STORY_VILLAGES.len()
            || self.steps.iter().filter(|r| r.op != "greet").count() > 64
    }
    fn restore(&self) -> Result<(Game, Snapshot), String> {
        if self.too_many_steps() {
            return Err(BAD_STORY.into());
        }
        let mut game = Game(crate::story::start(self.id)?);
        let mut snap = Snapshot::capture(&game, json!([]))?;
        snap.view["story"]["id"] = json!(self.id);
        snap.view["story"]["intro"] = json!(crate::story::intro(self.id));
        snap.view["story"]["events"] = json!([]);
        for r in &self.steps {
            // Reapply first introductions at their original location without advancing the economy.
            if r.op == "greet" {
                if !greet(&mut snap.view, &r.payload).map_err(|_| BAD_STORY)? {
                    return Err(BAD_STORY.into());
                }
                continue;
            }
            if !matches!(
                r.op.as_str(),
                "buy"
                    | "sell"
                    | "travel"
                    | "advance"
                    | "take"
                    | "counter"
                    | "business"
                    | "contract"
            ) || game.0.scenario_ended()
            {
                return Err(BAD_STORY.into());
            }
            let row = Session::action(&snap, r, &mut game)?;
            snap = Session::finish(r, &snap, &game, row)?;
        }
        Ok((game, snap))
    }
    fn save(&self, path: &std::path::Path, v: &Value) -> Result<(), String> {
        use sha2::{Digest, Sha256};
        if crate::slot::exists(path)? {
            story_body(&std::fs::read(path).map_err(|_| BAD_STORY)?)?;
        }
        let mut bytes = serde_json::to_vec(self).map_err(|_| BAD_STORY)?;
        if bytes.len() + 32 > MAX_STORY || self.too_many_steps() {
            return Err(BAD_STORY.into());
        }
        bytes.extend(story_checksum(&bytes, v));
        let mut envelope = STORY_HEADER.to_vec();
        envelope.extend(Sha256::digest(&bytes));
        envelope.extend(bytes);
        crate::slot::replace(path, &envelope).map_err(|_| "시나리오를 저장할 수 없습니다.".into())
    }
    fn load(path: &std::path::Path) -> Result<(Self, Game, Snapshot), Refusal> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|file| {
                file.take((MAX_STORY + STORY_HEADER.len() + 33) as u64)
                    .read_to_end(&mut bytes)
            })
            .map_err(|_| BAD_STORY)?;
        let bytes = story_body(&bytes)?;
        if !(33..=MAX_STORY).contains(&bytes.len()) {
            return Err(BAD_STORY.into());
        }
        let (body, expected) = bytes.split_at(bytes.len() - 32);
        let log: Self = serde_json::from_slice(body).map_err(|_| BAD_STORY)?;
        let (game, snap) = log.restore()?;
        if !story_matches(body, &snap.view, expected) {
            return Err(
                "시나리오 진행 상태가 저장 당시와 달라 불러올 수 없습니다. 파일은 그대로입니다."
                    .into(),
            );
        }
        Ok((log, game, snap))
    }
}

#[cfg(test)]
#[path = "era_tests.rs"]
mod era_tests;
#[cfg(test)]
#[path = "research_tests.rs"]
mod research_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn community_and_equity_reads_leave_the_current_turn_untouched() {
        use super::era_tests::request;
        let path = tempfile::tempdir().unwrap();
        let mut s = Session::new(path.path().join("free.slot"));
        let start = request(&mut s, "start", json!({}));
        let version = s.version;
        let register = request(&mut s, "community", json!({}));
        assert_eq!(register["settlement"]["node"], start["node"]);
        assert!(register["houses"].is_array() && register["groups"].is_array());
        assert!(register["works"]["sites"].is_array());
        assert_eq!(register["works"]["show"]["place"], start["node"]);
        let stocks = request(&mut s, "securities", json!({}));
        assert!(stocks["companies"].is_array() && stocks["markets"].is_array());
        for op in ["previewShow", "show"] {
            let bad = Request {
                session: Some(s.key.clone()),
                version,
                id: s.last + 1,
                op: op.to_owned(),
                payload: json!({"kind":"ShowGoods","good":0,"quantity":0}),
            };
            assert_eq!(s.handle(bad)["ok"], false);
        }
        assert_eq!(s.version, version);
        assert_eq!(request(&mut s, "view", json!({})), start);
    }
    #[test]
    fn story_greeting_requires_local_visit_and_logs_only_once() {
        let key = STORY_VILLAGES[0];
        let mut v = json!({"story":{"ended":false},"settlement":{"nodeKey":key}});
        let p = json!({"nodeKey":key});
        assert!(greet(&mut v, &json!({"nodeKey":STORY_VILLAGES[1]})).is_err());
        assert!(greet(&mut v, &p).unwrap());
        assert!(!greet(&mut v, &p).unwrap());
        assert_eq!(v["greetings"][key], "first");
        v["story"] = Value::Null;
        assert!(greet(&mut v, &p).is_err());
    }
    #[test]
    fn queued_refusal_keeps_fields_skipped_by_event_serde() {
        let report = TurnReport {
            turn: 2,
            events: vec![SimEventRecord::CommandRejected {
                command: Some(fes_sim::PlayerCommand::TakeLoan {
                    lender: 0,
                    amount: 100,
                }),
                code: fes_sim::commands::RejectCode::NoFunds,
                args: vec![("available".into(), 20)],
                reason: "Not enough cash.".into(),
                turn: 2,
            }],
        };
        assert_eq!(
            json!(check_report(&report).unwrap_err()),
            json!({"code":"no_funds","args":{"available":20},"text":"Not enough cash."})
        );
    }

    #[test]
    fn refusal_arguments_keep_large_amounts_exact() {
        let reason = RejectReason::new(
            fes_sim::commands::RejectCode::NoDemand,
            &[("room", 0), ("amount", i64::MAX)],
            "No demand",
        );
        assert_eq!(
            json!(Refusal::from(reason)),
            json!({"code":"no_demand","args":{"room":0,"amount":"9223372036854775807"},"text":"No demand"})
        );
    }

    #[test]
    fn trade_business_and_counter_reject_bad_selection_without_mutation() -> Result<(), String> {
        use std::collections::BTreeSet;
        let mut game = Game::new()?;
        let snap = Snapshot::capture(&game, json!([]))?;
        let before = game.bytes()?;
        let mut cases = vec![
            (
                "Travel",
                "travel",
                json!({"destination":-1,"guards":false,"insurance":false}),
            ),
            (
                "PlannedJourney",
                "plannedJourney",
                json!({"destination":-1,"way":"time","guards":false,"insurance":false}),
            ),
            (
                "WalkTiles",
                "walkTiles",
                json!({"tiles":[-1],"guards":false}),
            ),
            ("LeaveGoods", "leaveGoods", json!({"good":-1,"quantity":0})),
            (
                "TakeRequest",
                "take",
                json!({"request":"invalid","qty":"0"}),
            ),
            ("BuyGoods", "buy", json!({"good":0,"qty":0})),
            ("SellGoods", "sell", json!({"good":0,"qty":0})),
        ];
        for kind in [
            "FoundCompany",
            "BuyFacility",
            "MoveFacilityCash",
            "SetFacilityControl",
            "SetFacilityRequests",
            "ExpandFacility",
            "ChangeMethod",
            "FoundResearchHouse",
            "RaiseResearchHouse",
            "StartResearch",
            "StopResearch",
            "SellRight",
            "BuyUse",
            "RepurposeFacility",
            "BuyMiningRight",
            "MoveCargo",
        ] {
            cases.push((kind, "business", json!({"kind":kind,"facility":-1})));
        }
        for kind in ["ShowGoods", "TakeBackTreasure"] {
            cases.push((kind, "show", json!({"kind":kind,"good":-1,"quantity":1})));
        }
        // The opening town may have no listed companies.
        let counters = snap.view["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["op"].as_str().unwrap())
            .chain(["BuyCompanyShare", "SellCompanyShare"])
            .collect::<BTreeSet<_>>();
        for name in counters {
            cases.push((
                name,
                "counter",
                json!({"op":name,"index":999999,"value":"1"}),
            ));
        }
        let listed = include_str!("../commands.csv")
            .lines()
            .skip(1)
            .map(|line| line.split(',').next().unwrap().trim_matches('"'))
            .chain([
                "BuyMiningRight",
                "TakeUpRight",
                "BuyHoard",
                "SellHoard",
                "PlannedJourney",
                "WalkTiles",
                "LeaveGoods",
            ])
            .collect::<BTreeSet<_>>();
        assert_eq!(
            cases.iter().map(|item| item.0).collect::<BTreeSet<_>>(),
            listed
        );
        for (name, op, payload) in cases {
            let r = Request {
                op: op.to_owned(),
                payload,
                id: 1,
                session: None,
                version: 0,
            };
            assert!(
                Session::action(&snap, &r, &mut game).is_err(),
                "{name} accepted an invalid selection"
            );
            assert_eq!(game.bytes()?, before, "{name} changed a rejected state");
        }
        Ok(())
    }

    #[test]
    fn story_v2_accepts_added_journal_details_but_rejects_changed_history() {
        let mut view = json!({"ledger":[{"price":30},{"week":2}]});
        let old = story_checksum(b"steps", &view);
        view["ledger"][0]["audit"] = json!({"paid":"30"});
        view["ledger"][1]["settlements"] = json!([{"kind":"sale"}]);
        let current = story_checksum(b"steps", &view);
        assert!(story_matches(b"steps", &view, &old));
        assert!(story_matches(b"steps", &view, &current));
        view["ledger"][0]["audit"]["paid"] = json!("29");
        assert!(!story_matches(b"steps", &view, &current));
        view["ledger"][0]["price"] = json!(29);
        assert!(!story_matches(b"steps", &view, &old));
    }

    #[test]
    fn story_corruption_is_detected_before_replay() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("story-p4-v2.slot");
        let log = Progress {
            itinerary: None,
            id: 1,
            steps: vec![],
        };
        log.save(&path, &json!({})).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        let legacy = story_body(&bytes).unwrap();
        assert!(legacy.starts_with(b"{"));
        assert!(bytes.starts_with(STORY_HEADER));
        assert_eq!(story_body(legacy).unwrap_err().code, "old_save");
        assert_eq!(story_body(b"{").unwrap_err().code, "other");
        assert!(story_body(&bytes[..bytes.len() - 1]).is_err());
        assert!(story_body(&bytes[..12]).is_err());
        *bytes.last_mut().unwrap() ^= 1;
        assert!(story_body(&bytes).is_err());
        std::fs::write(&path, &bytes).unwrap();
        assert!(Progress::load(&path).is_err());
    }

    fn call(s: &mut Session, op: &str, payload: Value) -> Value {
        let reply = s.handle(Request {
            session: Some(s.key.clone()),
            id: s.last + 1,
            version: s.version,
            op: op.into(),
            payload,
        });
        assert_eq!(reply["ok"], true, "{op}: {}", reply["error"]);
        reply["value"].clone()
    }

    #[test]
    fn old_slots_keep_files_and_live_session() {
        use sha2::{Digest, Sha256};
        use std::fs;
        let dir = tempfile::tempdir().unwrap();
        let new_free = dir.path().join("free-p4-v2.slot");
        let free = dir.path().join("free-p4-v1.slot");
        let story = dir.path().join("story-p4-v1.slot");
        let mut s = Session::new(new_free.clone());
        let live = call(&mut s, "start", json!({}));
        call(&mut s, "save", json!({}));
        let mut bytes = fs::read(&new_free).unwrap();
        fs::remove_file(&new_free).unwrap();
        bytes.truncate(bytes.len() - 32);
        let header = b"FES-P4/free/1\0";
        bytes[..header.len()].copy_from_slice(header);
        bytes.extend(Sha256::digest(&bytes));
        fs::write(&free, &bytes).unwrap();
        Progress {
            itinerary: None,
            id: 1,
            steps: vec![],
        }
        .save(&story, &json!({}))
        .unwrap();
        let mut chapter = fs::read(&story).unwrap();
        let header = b"FES-P4/story/1\0";
        chapter[..header.len()].copy_from_slice(header);
        fs::write(&story, &chapter).unwrap();

        let large = dir.path().join("large-p4-v1.slot");
        fs::copy(&free, &large).unwrap();
        let snapshot = s.current.as_ref().unwrap();
        assert!(snapshot.save(&free).is_err());
        assert!(snapshot.save(&large).is_err());
        assert!(
            Progress {
                itinerary: None,
                id: 1,
                steps: vec![]
            }
            .save(&story, &live)
            .is_err()
        );
        assert_eq!(fs::read(&free).unwrap(), bytes);
        assert_eq!(fs::read(&large).unwrap(), bytes);
        assert_eq!(fs::read(&story).unwrap(), chapter);
        for (path, read, op) in [
            (&free, "readSlot", "load"),
            (&large, "readLarge", "loadLarge"),
            (&story, "readStory", "storyResume"),
        ] {
            let before = fs::read(path).unwrap();
            assert_eq!(call(&mut s, read, json!({})), true);
            let version = s.version;
            let reply = s.handle(Request {
                session: Some(s.key.clone()),
                id: s.last + 1,
                version,
                op: op.into(),
                payload: json!({}),
            });
            assert_eq!(reply["ok"], false, "{op}");
            assert_eq!(reply["error"]["code"], "old_save");
            assert_eq!(reply["error"]["args"], json!({}));
            assert_eq!(s.version, version);
            assert_eq!(call(&mut s, "view", json!({})), live);
            assert!(fs::read(path).unwrap() == before);
        }
        call(&mut s, "save", json!({}));
        assert!(new_free.is_file());
        assert_eq!(call(&mut s, "load", json!({})), live);
        assert_eq!(fs::read(&free).unwrap(), bytes);
    }

    #[test]
    fn private_bank_preview_is_read_only_and_commit_advances_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new(dir.path().join("manual.slot"));
        let mut start = call(&mut s, "start", json!({}));
        for kind in ["fund", "deposit"] {
            let bank = &start["privateBanks"][0];
            let index = bank["orders"]
                .as_array()
                .unwrap()
                .iter()
                .position(|o| o["op"] == "SetMainBank" && o["account"]["kind"] == kind)
                .unwrap();
            let account = &bank["orders"][index]["account"];
            let payload = json!({"bank":bank["bank"],"index":index});
            let quote = call(&mut s, "previewCounter", payload.clone());
            assert_eq!(quote["kind"], "SetMainBank");
            assert_eq!(quote["mainAccount"], *account);
            assert_eq!(call(&mut s, "view", json!({})), start);
            let end = call(&mut s, "counter", payload);
            assert_eq!(end["week"], start["week"].as_i64().unwrap() + 1);
            let row = end["ledger"].as_array().unwrap().last().unwrap();
            assert_eq!(row["bank"], bank["bank"]);
            assert_eq!(row["mainAccount"], *account);
            assert_eq!(end["privateBanks"][0]["mainAccount"], *account);
            assert_eq!(end["privateBanks"][0]["main"], kind == "deposit");
            start = end;
        }
    }

    #[test]
    fn immediate_purchase_survives_restart_and_cancels_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("manual.slot");
        let mut s = Session::new(path.clone());
        let start = call(&mut s, "start", json!({}));
        let order = json!({"good":4,"qty":1});
        let board = call(&mut s, "tradeBoard", json!({"good":4}));
        assert_eq!(board["weekOpen"], true);
        assert_eq!(
            call(&mut s, "receipt", json!({"receipt":999999})),
            Value::Null
        );
        let bought = call(&mut s, "buy", order.clone());
        assert_eq!(bought["view"]["week"], start["week"]);
        let receipt = bought["outcome"]["receipt"].as_u64().unwrap();
        assert_eq!(bought["view"]["ledger"][0]["receipt"], receipt);
        let details = call(&mut s, "receipt", json!({"receipt":receipt}));
        assert_eq!(details["status"], "open");
        assert!(details["tax"].is_i64());
        assert_eq!(bought["view"]["ledger"][0]["tax"], details["tax"]);
        assert_eq!(bought["outcome"]["events"][0]["kind"], "goodsTraded");
        call(&mut s, "save", json!({}));
        let mut s = Session::new(path);
        assert_eq!(call(&mut s, "load", json!({})), bought["view"]);
        let cancel = json!({"receipt":receipt});
        let partial = s.handle(Request {
            session: Some(s.key.clone()),
            id: s.last + 1,
            version: s.version,
            op: "cancelPurchase".into(),
            payload: json!({"receipt":receipt,"qty":1}),
        });
        assert_eq!(partial["ok"], false);
        assert_eq!(call(&mut s, "view", json!({})), bought["view"]);
        let cancelled = call(&mut s, "cancelPurchase", cancel.clone());
        assert_eq!(cancelled["view"]["week"], start["week"]);
        assert_eq!(cancelled["view"]["balance"], start["balance"]);
        assert_eq!(
            cancelled["outcome"]["events"][0]["kind"],
            "purchaseCancelled"
        );
        assert_eq!(call(&mut s, "receipt", cancel)["status"], "cancelled");
        let again = call(&mut s, "buy", order);
        let next = again["outcome"]["receipt"].as_u64().unwrap();
        assert_ne!(next, receipt);
        assert_eq!(again["view"]["balance"], bought["view"]["balance"]);
        let now = call(&mut s, "tradeBoard", json!({"good":4}));
        assert_eq!(now["cancellable"][0]["receipt"], next);
        assert_eq!(now["cartOrdinary"], 0);
        assert_eq!(
            call(&mut s, "receipt", json!({"receipt":next}))["status"],
            "open"
        );
        let advanced = call(&mut s, "advance", json!({}));
        assert_eq!(advanced["week"], start["week"].as_i64().unwrap() + 1);
        let after = call(&mut s, "tradeBoard", json!({"good":4}));
        assert_eq!(after["weekOpen"], true);
        assert_eq!(after["cartOrdinary"], 1);
        assert_eq!(
            call(&mut s, "receipt", json!({"receipt":next}))["status"],
            "closed"
        );
    }

    fn first_trip(view: &Value) -> Value {
        let route = view["atlas"]["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["from"] == view["node"] && r["turns"] == 1)
            .unwrap();
        json!({"destination":route["to"],"guards":false,"insurance":false})
    }

    #[test]
    fn free_tile_orders_run_through_the_session() {
        let dir = tempfile::tempdir().unwrap();
        let mut session = Session::new(dir.path().join("manual.slot"));
        let start = call(&mut session, "start", json!({}));
        let good = start["goods"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["stock"].as_i64().is_some_and(|n| n > 0))
            .expect("a good in stock")["good"]
            .clone();
        call(&mut session, "buy", json!({"good":good,"qty":1}));
        let loaded = call(&mut session, "view", json!({}));
        let rows = call(&mut session, "tilesInReach", json!({"guards":false}));
        assert_eq!(call(&mut session, "view", json!({})), loaded);
        let mut game = session.current.as_ref().unwrap().game().unwrap();
        let map = game.0.context().services.map.tiles.as_ref().unwrap();
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|row| {
                row["affordable"] == true
                    && map.node_key[row["tile"].as_u64().unwrap() as usize].is_none()
            })
            .expect("a reachable road tile without a settlement");
        assert_eq!(row["makers"], json!(0));
        let place = &loaded["journey"]["place"];
        assert_eq!(place["queuedSteps"], json!([]));
        assert_eq!(place["queuedLeftPermille"], place["leftPermille"]);
        game.0.queue(Box::new(fes_sim::commands::walk::WalkTiles {
            tiles: serde_json::from_value(row["way"].clone()).unwrap(),
            guards: false,
        }));
        let queued = crate::journey::tile_place(game.0.context());
        assert_eq!(queued["leftPermille"], place["leftPermille"]);
        assert_eq!(queued["queuedSteps"], row["way"]);
        assert_eq!(queued["queuedLeftPermille"], row["leftPermille"]);
        let walked = call(
            &mut session,
            "walkTiles",
            json!({"tiles":row["way"],"guards":false}),
        );
        assert_eq!(walked["week"], loaded["week"]);
        assert_eq!(
            walked["journey"]["place"]["leftPermille"],
            row["leftPermille"]
        );
        assert_eq!(walked["journey"]["place"]["tile"], row["tile"]);
        assert_eq!(walked["journey"]["place"]["onTheRoad"], true);
        assert_eq!(walked["journey"]["active"], false);
        assert_eq!(walked["onTheRoad"], true);
        assert_eq!(walked["board"]["onTheRoad"], true);
        assert_eq!(walked["board"]["requests"], json!([]));
        assert_eq!(walked["actions"], json!([]));
        assert!(
            walked["holdings"]["facilities"]
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row["ask"].is_null())
        );
        assert!(
            walked["privateBanks"]
                .as_array()
                .unwrap()
                .iter()
                .all(|bank| bank["local"] == false
                    && bank["branch"] == false
                    && bank["orders"] == json!([]))
        );
        assert_eq!(walked["bankHere"]["onTheRoad"], true);
        for key in ["nation", "postal", "trade", "mainBank"] {
            assert_eq!(walked["bankHere"][key], -1, "bank field {key} on the road");
        }
        assert!(walked["settlement"].is_null());
        assert!(walked["goods"].as_array().unwrap().is_empty());
        assert_eq!(
            walked["ledger"].as_array().unwrap().last().unwrap()["events"][0]["kind"],
            "walk"
        );
        assert!(walked["journey"]["arrivalWeek"].is_null());
        let destination = loaded["atlas"]["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|edge| edge["from"] == loaded["node"])
            .unwrap()["to"]
            .clone();
        assert_eq!(
            call(
                &mut session,
                "mapRoutes",
                json!({"destination":destination})
            ),
            json!([])
        );

        let version = session.version;
        for (op, payload) in [
            (
                "previewCounter",
                json!({"op":"BankTransfer","index":0,"value":"1"}),
            ),
            (
                "counter",
                json!({"op":"BankTransfer","index":0,"value":"1"}),
            ),
            (
                "previewBusiness",
                json!({"kind":"SetFacilityControl","facility":0,"mode":0}),
            ),
            (
                "business",
                json!({"kind":"SetFacilityRequests","facility":0,"on":true}),
            ),
            ("previewTake", json!({"request":0,"qty":"1"})),
            ("take", json!({"request":0,"qty":"1"})),
            (
                "counter",
                json!({"op":"ConsignGoods","index":0,"value":"1"}),
            ),
            (
                "counter",
                json!({"op":"WithdrawConsignment","index":0,"value":"1"}),
            ),
        ] {
            let response = session.handle(Request {
                session: Some(session.key.clone()),
                id: session.last + 1,
                version,
                op: op.into(),
                payload,
            });
            assert_eq!(response["ok"], false, "{op}: {response}");
            assert_eq!(
                response["error"]["text"], "이동이 끝난 뒤 이용하세요.",
                "{op}: {response}"
            );
            assert_eq!(session.version, version, "{op}");
        }
        assert_eq!(call(&mut session, "view", json!({})), walked);

        assert_eq!(walked["journey"]["waitLimit"], "carrying_goods");
        let discarded = call(
            &mut session,
            "leaveGoods",
            json!({"good":good,"quantity":1}),
        );
        assert!(
            discarded["journey"]["roadCargo"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            discarded["ledger"].as_array().unwrap().last().unwrap()["events"][0]["kind"],
            "discard"
        );
        let waited = call(&mut session, "wait", json!({}));
        assert_eq!(waited["journey"]["place"]["tile"], row["tile"]);
        assert_eq!(
            waited["week"].as_i64().unwrap(),
            discarded["week"].as_i64().unwrap() + 1
        );
        call(&mut session, "save", json!({}));
        assert_eq!(
            call(&mut session, "load", json!({}))["journey"],
            waited["journey"]
        );
    }

    #[test]
    fn free_planned_departure_uses_the_selected_criterion() {
        let dir = tempfile::tempdir().unwrap();
        let mut session = Session::new(dir.path().join("manual.slot"));
        let start = call(&mut session, "start", json!({}));
        let game = session.current.as_ref().unwrap().game().unwrap();
        let destination = start["atlas"]["routes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["from"] == start["node"])
            .filter_map(|r| r["to"].as_i64().and_then(|id| i32::try_from(id).ok()))
            .find(|&id| {
                fes_sim::views::journey_quote(
                    game.0.context(),
                    id,
                    fes_sim::world::Criterion::ALL,
                    false,
                    false,
                )
                .is_ok_and(|q| q.ways[2].affordable)
            })
            .expect("an affordable planned destination");
        let mut payload = json!({"destination":destination,"guards":false,"insurance":false});
        let quoted = call(&mut session, "previewPlannedJourney", payload.clone());
        assert_eq!(call(&mut session, "view", json!({})), start);
        let way = &quoted["ways"][2];
        payload["way"] = way["way"].clone();
        let departed = call(&mut session, "plannedJourney", payload);
        assert_eq!(departed["journey"]["place"]["way"], way["tiles"]);
        assert_eq!(departed["journey"]["arrivalWeek"], way["arrivalWeek"]);
        let receipt = departed["ledger"].as_array().unwrap().last().unwrap();
        assert_eq!(receipt["makers"], way["makers"]);
        assert_eq!(receipt["insurer"], way["insurer"]);
        let total: i64 = ["baseFee", "carriage", "guards", "insurance", "makers"]
            .map(|key| way[key].as_i64().unwrap())
            .iter()
            .sum();
        assert_eq!(receipt["departureCost"], total);
    }

    #[test]
    fn greeting_survives_save_and_load_after_walking_onto_a_bare_tile() {
        use fes_sim::{
            CommandResult, SimContext, agents::PlayerState, commands::Command, world::NodeTable,
        };

        #[derive(Debug)]
        struct StartAtVillage(i32);

        impl Command for StartAtVillage {
            fn validate(&self, _: &SimContext) -> CommandResult {
                CommandResult::Ok
            }

            fn apply(&self, ctx: &mut SimContext) {
                let player = ctx.world.get_mut::<PlayerState>();
                player.node = self.0;
                player.coins.fill(1_000_000);
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let slot = dir.path().join("manual.slot");
        let mut session = Session::new(slot.clone());
        let key = GREETING_NODES[0];
        let mut game = Game::new().unwrap();
        let node = game
            .0
            .context()
            .services
            .get::<NodeTable>()
            .try_find(key)
            .unwrap()
            .0;
        game.0.queue(Box::new(StartAtVillage(node)));
        let staged = game.0.step().unwrap();
        check_report(&staged).unwrap();
        crate::immediate::open(&mut game.0).unwrap();
        let map = game.0.context().services.map.tiles.as_ref().unwrap();
        let rows = crate::journey::reachable(game.0.context(), &json!({"guards":true})).unwrap();
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| {
                row["affordable"] == true
                    && row["way"].as_array().unwrap().len() == 1
                    && map.node_key[row["tile"].as_u64().unwrap() as usize].is_none()
            })
            .min_by_key(|r| r["timePermille"].as_u64().unwrap())
            .expect("a reachable bare tile outside the greeting village");
        session.current = Some(Snapshot::capture(&game, json!([])).unwrap());
        session.live = Some(game);

        let greeted = call(&mut session, "greet", json!({"nodeKey":key}));
        assert_eq!(greeted["settlement"]["nodeKey"], key);
        assert_eq!(greeted["greetings"][key], "first");

        let road = call(
            &mut session,
            "walkTiles",
            json!({"tiles":row["way"],"guards":true}),
        );
        assert_eq!(road["node"], node);
        assert_eq!(road["journey"]["active"], false);
        assert_eq!(road["journey"]["place"]["tile"], row["tile"]);
        assert_eq!(road["journey"]["place"]["onTheRoad"], true);
        assert!(road["settlement"].is_null());
        call(&mut session, "save", json!({}));

        let mut resumed = Session::new(slot);
        let restored = call(&mut resumed, "load", json!({}));
        assert_eq!(restored["journey"]["place"], road["journey"]["place"]);
        assert_eq!(restored["greetings"][key], "return");
        let home = greeted["journey"]["place"]["tile"].clone();
        let choices = call(&mut resumed, "tilesInReach", json!({"guards":true}));
        let back = choices
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["tile"] == home)
            .expect("time for the return step");
        assert_eq!(back["guards"], json!(0), "guards are already paid");
        let home = call(
            &mut resumed,
            "walkTiles",
            json!({"tiles":back["way"],"guards":true}),
        );
        assert_eq!(home["week"], greeted["week"]);
        assert_eq!(home["settlement"]["nodeKey"], key);
        assert_eq!(
            home["journey"]["place"]["leftPermille"],
            back["leftPermille"]
        );
        let next = call(&mut resumed, "advance", json!({}));
        assert_eq!(next["journey"]["place"]["leftPermille"], 1000);

        assert_eq!(road["greetings"][key], "return");

        let old = dir.path().join("old-walk.slot");
        let snapshot = session.current.as_mut().unwrap();
        snapshot.view["greetings"][key] = json!("first");
        snapshot.save(&old).unwrap();
        let old_bytes = std::fs::read(&old).unwrap();
        let mut resumed = Session::new(old.clone());
        let restored = call(&mut resumed, "load", json!({}));
        assert_eq!(restored["journey"]["place"], road["journey"]["place"]);
        assert_eq!(restored["greetings"][key], "return");
        assert_eq!(std::fs::read(&old).unwrap(), old_bytes);
        snapshot.view["greetings"]["unknown-greeting-place"] = json!("first");
        snapshot.save(&old).unwrap();
        assert!(Snapshot::load(&old).is_err());
    }

    #[test]
    fn greeting_changes_only_after_departure_and_survives_reload() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new(dir.path().join("manual.slot"));
        let mut expected = call(&mut s, "start", json!({}));
        let key = GREETING_NODES[0];
        let payload = json!({"nodeKey":key});
        // Exercise the village dialogue independently of the starting town.
        s.current.as_mut().unwrap().view["settlement"]["nodeKey"] = json!(key);
        expected["settlement"]["nodeKey"] = json!(key);
        expected["greetings"][key] = json!("first");
        assert_eq!(call(&mut s, "greet", payload.clone()), expected);
        assert_eq!(call(&mut s, "greet", payload), expected);
        let road = call(&mut s, "travel", first_trip(&expected));
        assert_eq!(road["greetings"][key], "return");
        call(&mut s, "save", json!({}));
        assert_eq!(
            call(&mut s, "load", json!({}))["greetings"],
            road["greetings"]
        );
    }

    #[test]
    fn wait_twice_in_arrival_week_ages_only_the_seen_quotes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("manual.slot");
        let mut s = Session::new(path.clone());
        let start = call(&mut s, "start", json!({}));
        let trip = first_trip(&start);
        assert_eq!(start["journey"]["waitLimit"], "not_travelling");
        assert_eq!(start["settlement"]["market"], true);
        assert!(start["settlement"]["places"].is_array());
        let quotes = start["knownQuotes"].as_array().unwrap();
        let home = quotes.iter().find(|q| q["node"] == start["node"]).unwrap();
        assert_eq!(home["weeksAgo"], 0);
        assert_eq!(home["seenWeek"], start["week"]);
        assert!(home["prices"][0]["price"].is_number());
        let quote = call(&mut s, "previewTravel", trip.clone());
        assert_eq!(quote["to"], trip["destination"]);
        assert_eq!(quote["weeks"], 1);
        assert_eq!(quote["affordable"], true);
        assert_eq!(quote["refusal"], Value::Null);
        assert!(quote.get("encounterPercent").is_none());
        let mut road = call(&mut s, "travel", trip.clone());
        assert_eq!(road["week"], quote["arrivalWeek"]);
        for age in [2, 3] {
            assert_eq!(road["journey"]["waitLimit"], Value::Null);
            let week = road["week"].as_i64().unwrap();
            road = call(&mut s, "wait", json!({}));
            assert_eq!(road["week"], week + 1);
            assert_eq!(road["journey"]["arrivalWeek"], week + 1);
            assert_eq!(road["journey"]["remaining"], 1);
            assert_eq!(road["settlement"], Value::Null);
            assert_eq!(road["goods"], json!([]));
            assert_eq!(
                road["ledger"].as_array().unwrap().last().unwrap()["action"],
                "wait"
            );
            let seen = road["knownQuotes"].as_array().unwrap();
            assert_eq!(seen.len(), quotes.len());
            let old = seen.iter().find(|q| q["node"] == start["node"]).unwrap();
            assert_eq!(old["weeksAgo"], age);
            assert_eq!(old["prices"], home["prices"]);
            assert_eq!(old["seenWeek"], home["seenWeek"]);
        }
        call(&mut s, "save", json!({}));
        let mut resumed = Session::new(path);
        assert_eq!(call(&mut resumed, "load", json!({})), road);
        let arrived = call(&mut resumed, "advance", json!({}));
        assert_eq!(arrived["node"], trip["destination"]);
        assert!(arrived["settlement"]["nodeKey"].is_string());
        assert_eq!(arrived["journey"]["waitLimit"], "not_travelling");
    }

    #[test]
    fn wait_with_goods_refuses_without_stepping() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new(dir.path().join("manual.slot"));
        let start = call(&mut s, "start", json!({}));
        call(&mut s, "buy", json!({"good":4,"qty":1}));
        let road = call(&mut s, "travel", first_trip(&start));
        assert_eq!(road["journey"]["waitLimit"], "carrying_goods");
        let version = s.version;
        let reply = s.handle(Request {
            session: Some(s.key.clone()),
            id: s.last + 1,
            version,
            op: "wait".into(),
            payload: json!({}),
        });
        assert_eq!(reply["error"]["code"], "carrying_goods");
        assert_eq!(s.version, version);
        assert_eq!(call(&mut s, "view", json!({})), road);
    }

    #[test]
    fn consign_and_withdraw_keep_the_week_open() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new(dir.path().join("manual.slot"));
        call(&mut s, "start", json!({}));
        call(&mut s, "buy", json!({"good":4,"qty":1}));
        let base = call(&mut s, "advance", json!({}));
        for (op, change) in [("ConsignGoods", 1), ("WithdrawConsignment", -1)] {
            let p = json!({"op":op,"index":0,"value":"1"});
            call(&mut s, "previewCounter", p.clone());
            let reply = call(&mut s, "counter", p);
            assert_eq!(reply["view"]["week"], base["week"]);
            assert_eq!(reply["outcome"]["events"][0]["change"], change);
            assert_eq!(reply["outcome"]["receipt"], Value::Null);
        }
        assert_eq!(call(&mut s, "view", json!({}))["goods"], base["goods"]);
    }

    #[test]
    fn buy_then_sell_without_bids_preserves_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new(dir.path().join("manual.slot"));
        let token = s.key.clone();
        let req = |id, version, op: &str, payload| Request {
            session: Some(token.clone()),
            id,
            version,
            op: op.into(),
            payload,
        };
        let start = s.handle(req(1, 0, "start", json!({})));
        assert_eq!(start["ok"], true);
        let good = 4;
        let order = json!({"good":good,"qty":1,"side":"sell"});
        assert_eq!(s.handle(req(2, 1, "sell", order.clone()))["ok"], false);
        let buy = s.handle(req(3, 1, "buy", json!({"good":good,"qty":1})));
        assert_eq!(buy["value"]["view"]["ledger"][0]["side"], "buy");
        assert_eq!(
            s.handle(req(4, 2, "preview", order.clone()))["error"]["code"],
            "cancel_instead"
        );
        let advanced = call(&mut s, "advance", json!({}));
        let quote = s.handle(req(6, 3, "preview", order.clone()));
        assert_eq!(quote["ok"], false);
        assert_eq!(quote["version"], 3);
        assert!(matches!(
            quote["error"]["code"].as_str(),
            Some("no_demand" | "no_bidder")
        ));
        let args = if quote["error"]["code"] == "no_demand" {
            json!({"room":0})
        } else {
            json!({})
        };
        assert_eq!(quote["error"]["args"], args);
        assert_eq!(
            quote["error"]["text"],
            "No funded buyer is bidding for this good here."
        );
        let sell = req(7, 3, "sell", order);
        let rejection = s.handle(sell.clone());
        assert_eq!(rejection["ok"], false);
        assert_eq!(quote["error"], rejection["error"]);
        assert_eq!(
            s.handle(sell)["error"],
            json!({"code":"other","args":{},"text":"만료되거나 중복된 요청입니다."})
        );
        let recovered = s.handle(req(8, 3, "lastReply", json!({"target":7,"op":"sell"})));
        assert_eq!(recovered["error"], rejection["error"]);
        assert_eq!(s.version, 3);
        assert_eq!(s.current.as_ref().unwrap().view, advanced);
        s.current.as_ref().unwrap().save(&s.path).unwrap();
        assert_eq!(Snapshot::load(&s.path).unwrap().view, advanced);
    }
    #[test]
    fn one_charge_and_atomic_restore() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("manual.slot");
        let mut s = Session::new(path.clone());
        let token = s.key.clone();
        let req = |id, version, op: &str, payload| Request {
            session: Some(token.clone()),
            id,
            version,
            op: op.into(),
            payload,
        };
        let start = s.handle(req(1, 0, "start", json!({})));
        assert_eq!(start["ok"], true, "{start}");
        let goods = start["value"]["goods"].as_array().unwrap();
        let good = goods
            .iter()
            .find(|g| g["stock"].as_i64().unwrap() > 0)
            .unwrap();
        let order = json!({"good":good["good"],"qty":1});
        let invalid = req(2, 1, "buy", json!({"good":good["good"],"qty":0}));
        assert_eq!(s.handle(invalid)["ok"], false);
        assert_eq!(s.version, 1);
        let buy = req(3, 1, "buy", order.clone());
        let done = s.handle(buy.clone());
        assert_eq!(done["ok"], true, "{done}");
        let mut conflict = buy.clone();
        conflict.payload["qty"] = json!(2);
        assert_eq!(s.handle(conflict)["error"]["code"], "request_conflict");
        let replay = s.handle(buy);
        assert_eq!(replay["value"]["outcome"]["replayed"], true);
        assert_eq!(replay["value"]["view"], done["value"]["view"]);
        let recovered = s.handle(req(4, 1, "lastReply", json!({"target":3,"op":"buy"})));
        assert_eq!(recovered["value"], done["value"]);
        assert_eq!(s.handle(req(5, 1, "buy", order))["ok"], false);
        assert_eq!(s.version, 2);
        let mut stale = req(6, 2, "start", json!({}));
        stale.session = None;
        assert_eq!(s.handle(stale)["ok"], false);
        for id in [7, 8] {
            assert_eq!(s.handle(req(id, 2, "save", json!({})))["ok"], true);
        }
        let bytes = std::fs::read(&path).unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let locked = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap();
            assert!(s.current.as_ref().unwrap().save(&path).is_err());
            drop(locked);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        assert_eq!(Snapshot::load(&path).unwrap().view, done["value"]["view"]);
        std::fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(s.handle(req(9, 2, "load", json!({})))["ok"], false);
        assert_eq!(s.current.unwrap().view, done["value"]["view"]);
    }
}
#[cfg(test)]
mod route_tests {
    use super::*;

    #[test]
    fn departure_is_atomic_and_reopens_in_transit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("manual.slot");
        let mut s = Session::new(path.clone());
        let key = s.key.clone();
        let req = |id, version, op: &str, payload| Request {
            session: Some(key.clone()),
            id,
            version,
            op: op.into(),
            payload,
        };
        let start = s.handle(req(1, 0, "start", json!({})))["value"].clone();
        let route = start["atlas"]["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["from"] == start["node"])
            .unwrap();
        let payload = json!({"destination":route["to"],"guards":false,"insurance":false});
        let quote = s.handle(req(2, 1, "previewTravel", payload.clone()));
        assert_eq!(quote["ok"], true, "{quote}");
        assert_eq!(s.current.as_ref().unwrap().view, start);
        let go = req(3, 1, "travel", payload);
        let departed = s.handle(go.clone());
        assert_eq!(departed["ok"], true, "{departed}");
        assert_eq!(s.handle(go)["ok"], false);
        assert_eq!(
            s.handle(req(4, 1, "lastReply", json!({"target":3,"op":"travel"})))["value"],
            departed["value"]
        );
        assert_eq!(s.handle(req(5, 2, "save", json!({})))["ok"], true);
        assert_eq!(Snapshot::load(&path).unwrap().view, departed["value"]);
        assert_eq!(departed["value"]["journey"]["active"], true);
        assert_eq!(
            s.handle(req(6, 2, "buy", json!({"good":4,"qty":1})))["ok"],
            false
        );
        let arrived = s.handle(req(7, 2, "advance", json!({})));
        assert_eq!(arrived["value"]["node"], route["to"]);
        assert_eq!(arrived["value"]["journey"]["active"], false);
    }
}
