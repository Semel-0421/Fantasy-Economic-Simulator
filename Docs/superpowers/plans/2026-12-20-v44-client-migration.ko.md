# V44 네이티브 클라이언트: 현재 엔진으로 이전

2026-12-20 · 플래너(Claude) · [English](2026-12-20-v44-client-migration.md)

**목표.** Tauri 2 데스크톱 클라이언트(Steam, Windows)를 처음 만들 때 쓴 엔진에서 현재 Rust 엔진으로 옮긴다. 명령과 조회 하나하나에 대해 무엇이 깨지는지, 누가 고치는지, 어떤 순서로 하는지 정해서, 화면 작업이 엔진 작업과 나란히 시작되게 한다.

**담당 (사용자, 2026-12-20; 실행 계획 11절).** 프론트엔드는 Codex가, 백엔드는 Claude가 만든다. 클라이언트는 전부 Codex 몫이다: 셸의 Rust인 `Tools/v44/native/src`, `Cargo.toml`, `Cargo.lock`, 그리고 `Tools/v44/`와 `Tools/v44/native/*.js`, `*.css`의 HTML·CSS·JS, JS 테스트, 문구와 배치. `engine/`은 Claude 몫이다: 클라이언트가 엔진에 필요로 하는 것은 이슈로 요청하고 Claude 세션이 만든다. 누구도 자기 커밋을 검토하지 않는다: 클라이언트 작업은 Claude가, 엔진 작업은 Codex가 읽는다. 이 계획은 처음에 화면 작업을 Claude에게 주었고, 사용자가 2026-12-20에 바로잡았다.

**이 계획에서 고정 (다시 열지 않음).** 네이티브만: wasm, 웹 빌드, 브라우저 다리 없음. D2: 구매는 그 턴 안에 취소할 수 있다. D11: 영수증은 통째로만 취소한다. D12: 여행 중 되돌아가기 없음. DEC-151: 통행료는 출발 때 사는 통행증이며 환불되지 않는다. 다른 마을은 마지막으로 본 시세와 그 경과 주만 보인다. 은행·주화 화면은 UI-M4 단계이며 `privateBanks`(A6)와 `coinage`(B4) 조회를 기다린다.

## 1. 근거

| 무엇 | 어디 |
|---|---|
| 클라이언트 | `D:/FES-work/v44-phase3`, 브랜치 `codex/v44-native-coverage`, `5373a63e`. 클라이언트는 `Tools/v44/`, 셸은 `Tools/v44/native/`. |
| 옛 엔진 (클라이언트가 링크하는 것) | 같은 클론의 `engine/`. 검토 기준 `432a4a8`에 wasm 제거 `701cfbac`를 더한 것(빌드 파일, `parallel.rs`, `pipeline.rs`, `probe.rs`, `replay.rs`, `simulation.rs`, 저장 보조만 바뀜; 명령·조회 변경 없음). |
| 현재 엔진 | `D:/FES-work/plan4-base`, ref `origin/claude/plan4a-impl`, `f814cf83`: V44 교역 핵심 1·2묶음, V44 Plan B, Plan 4 패키지 A5까지. 클라이언트 엔진과의 merge base: `432a4a8`. |
| 문서 | 네이티브 계획 `origin/backup/2026-12-19-v44-native-prep:Docs/superpowers/plans/2026-12-17-v44-native.md`; 인계와 계획 `origin/codex/v44-claude-handoff:…/2026-12-18-v44-claude-{handoff,plan}.md`; 교역 핵심 rev 7.2 `origin/claude/v44-backend-review-plan:…/2026-12-18-v44-trade-core.md`; ref 위: `2026-12-19-v44-plan-b.md`, `2026-12-14-plan4-execution.md` 11절, `AGENTS.md`, `Docs/superpowers/agent-rules.md` 4절. |

클라이언트 클론에는 커밋하지 않은 변경이 하나 있다: 추적하지 않는 `MEMORY.md`(931바이트, 에이전트가 클론 상태를 적은 메모). 건드리지 않는다.

## 2. 기준선: 지금의 클라이언트

**엔진 연결.** 워커도, 다른 프로세스로 가는 전송도 없다. 셸은 엔진을 직접 링크하는 Rust 크레이트다: `Tools/v44/native/Cargo.toml`이 `../../../engine/fes-sim`(기능 `scenario`)과 `../../../engine/fes-data`에 의존한다. 데이터는 빌드 때 `src/trade.rs:16-45`의 `include_str!`로 `data/free`(자유 모드)와 `data/fullscale`(시나리오)에서 박아 넣는다. 엔진은 Tauri 스레드 풀에서 돈다(`src/main.rs:27-40`, `spawn_blocking`).

**전송.** Tauri 명령 하나 `desktop`(`src/main.rs:27`)이 `{session, version, id, op, payload}`를 받아 `{id, session, version, ok, value|error}`를 돌려준다. 프로토콜 3(`src/session.rs:44-50`): `hello`가 새 UUID로 세션을 연다; id는 늘어나야 한다; 낡은 `version`은 거절된다; 마지막 변경 응답을 보관해 두고 시간 초과 뒤 `receipt`로 다시 읽는다(`adapter.js:39-66`, `session.rs:56-67`). JS 쪽은 `Tools/v44/native/adapter.js`(`window.gamePort`).

**op (23개).** `hello`, `receipt`, `readSlot`, `readStory`, `view`, `save`, `start`, `load`, `storyStart`, `storyResume`, `contract`, `preview`, `buy`, `sell`, `previewTravel`, `travel`, `advance`, `previewTake`, `take`, `previewBusiness`, `business`, `previewCounter`, `counter`(`session.rs:84-99`, `:140-200`, `:225-290`). `save`와 `contract`를 뺀 변경 op는 모두 명령 하나를 대기열에 넣고 한 주를 진행한다.

**셸의 명령 경로.**

| 셸 모듈 | 명령 |
|---|---|
| `src/trade.rs` (`buy`, `sell`, `preview`) | BuyGoods(`pay_from_deposit: false`), SellGoods |
| `src/journey.rs` (`travel`, `advance`) | Travel |
| `src/orders.rs` (`take`) | TakeRequest |
| `src/business.rs` (`business`) | FoundCompany, BuyFacility, MoveFacilityCash, SetFacilityControl, SetFacilityRequests, ExpandFacility, RepurposeFacility, MoveCargo |
| `src/counter.rs:9-115` (`counter`) | ConsignGoods, WithdrawConsignment, JoinGuild, MoveGuildHallCargo, BankTransfer, Exchange, TakeLoan, RepayLoan, BuyPlot, SellPlot, BuyShip, SellShip, BuyLicense, BuyTradeLicense, Bid, BuildRoad, SetDisclosure, Lobby, BuyBond, SellBond, BuyShare, SellShare, BuyVentureShare, SellVentureShare, BuyShortLicence, SellShort, CoverShort |

`commands.csv`의 39행 전부다. CSV의 `screen_source` 열은 옛 컨트롤러(`finance43.js`, `business.js`, `extended.js`, `trade43.js`, `map43.js`, `game43.js`)를 가리킨다; 네이티브 빌드는 그 `<script>` 태그를 뺀다(`build.cjs:14-19`). 실제로 배포되는 화면은 `native/desk.js`(데스크톱, 시장, 장부, 저장), `atlas.js`(육각 지도), `journey.js`(노선 책, 의뢰 게시판), `company.js`(회사 데스크), `counter.js`(업무·금융), `insights.js`(F2 보고서), `story.js`(장), `preferences.js`(F10)다.

**엔진 조회.** 조회 함수 13개: `views::{purse, cargo, map, requests, shares, consignments, exchange, licences, player_bills, caravans, chronicle, company_filings, newspapers}`; `preview::position`; `Simulation::{preview, preview_queued, step, queue, save, load}`; `TurnReport`와 `SimEventRecord`; `stats::office::office_table`. 셸은 엔진 컴포넌트와 보조 함수 약 40개도 직접 읽는다(MarketStore, FacilityTable, PlayerState, CargoTable, GroupTable, LandState, NodeBanks, 자산 가격, `commands::support::*`). 가져오는 이름 150개는 `f814cf83`에 모두 있다.

**저장.** `app_local_data_dir`(디버그: `FES_V44_TEST_DIR`) 안: `profile.lock`(프로세스 하나, `slot.rs:10-24`), `free-v1.slot` = 매직 `FES-V44/free/1`, JSON 머리 `{week, data hash, ledger}`, 엔진 바이트, SHA-256(`slot.rs:46-90`); `story-v1.slot` = 불러올 때 다시 실행하는 명령 기록, 체크섬은 기록과 다시 만든 조회 JSON에 걸린다(`session.rs:365-410`).

**언어.** 화면 문구는 한국어이고 JS와 셸의 오류 문자열에 직접 쓰여 있다. `native/locale/`에는 이름 데이터(`en`, `ko`)와 한국어 시나리오 번역기만 있고 `build.cjs:47-53`이 묶는다. UI 카탈로그는 없다.

**Wasm.** 배포 코드에 wasm은 없다. `isolation.cjs`와 `test.cjs`가 이미 wasm, Worker, IndexedDB, `engine43`에서 실패한다. `Cargo.lock`에 `wasm-bindgen` 크레이트가 있다; Tauri 의존 그래프에서 온 것이며 `isolation.cjs:15`가 Windows 빌드 그래프에 없음을 검사한다(여기서 다시 돌리지 않음). `README.ko.md:5`에 아직 "WASM 제거판"이라는 말이 있다; 문구일 뿐이다.

## 3. 차이표: 명령

엔진 경로는 `f814cf83` 기준, `engine/fes-sim/src/commands/` 아래다. "같음"은 구조체, 필드, validate 규칙이 화면에 보이는 식으로 바뀌지 않았다는 뜻이다(구조체와 `impl Command`를 `432a4a8`과 diff해서 확인). 이제 모든 명령이 코드가 붙은 거절(`CommandResult::Rejected`, X1행)을 돌려줄 수 있다.

| # | 클라이언트 이름 | 엔진 (경로::심볼) | 차이 | 담당 | 크기 |
|---|---|---|---|---|---|
| 1 | BankTransfer | `bank.rs::BankTransfer` | 바뀜: 국립은행은 회사만 상대한다(`company_branch`, 코드 `NeedsCompany`); 인출은 진행 중 구매를 뺀 예금(`free_deposit`)에서. 회사가 없는 플레이어는 `PrivateBankTransfer`(A6)로 예금한다. | Codex | M |
| 2 | Exchange | `bank.rs::Exchange` | 같음 | — | — |
| 3 | TakeLoan | `bank.rs::TakeLoan` | 바뀜: 새 필드 `lender: i32`(`LenderId`: 국가, 또는 민간은행이면 `!group`); 국립 대출은 회사만. `counter.rs:44`가 컴파일되지 않는다. | Codex | M |
| 4 | RepayLoan | `bank.rs::RepayLoan` | 바뀜: TakeLoan과 같다. `counter.rs:45`, `services.rs:109`(`nation`으로 대출을 찾음)는 `lender`를 써야 한다. | Codex | M |
| 5 | Bid | `bank.rs::Bid` | 같음 | — | — |
| 6 | BuyBond | `bonds.rs::BuyBond` | 필드 같음; 매물은 이제 `bond_desk::resale_offered`에서 나온다. 화면 영향 미검증. | Codex | S |
| 7 | SellBond | `bonds.rs::SellBond` | 같음 | — | — |
| 8 | MoveFacilityCash | `facility.rs::MoveFacilityCash` | 같음 | — | — |
| 9 | SetFacilityControl | `facility.rs::SetFacilityControl` | 같음 | — | — |
| 10 | BuyFacility | `facility.rs::BuyFacility` | 같음(거절에 `NoFunds` 코드) | — | — |
| 11 | FoundCompany | `facility.rs::FoundCompany` | 같음 | — | — |
| 12 | ExpandFacility | `facility.rs::ExpandFacility` | 같음 | — | — |
| 13 | RepurposeFacility | `facility.rs::RepurposeFacility` | 같음 | — | — |
| 14 | JoinGuild | `places.rs::JoinGuild` | 같음(`NoFunds` 코드) | — | — |
| 15 | MoveGuildHallCargo | `places.rs::MoveGuildHallCargo` | 같음 | — | — |
| 16 | BuyPlot | `places.rs::BuyPlot` | 같음(`Travelling`, `NoFunds` 코드) | — | — |
| 17 | SellPlot | `places.rs::SellPlot` | 같음 | — | — |
| 18 | BuyLicense | `licenses.rs::BuyLicense` | 같음 | — | — |
| 19 | BuyTradeLicense | `licenses.rs::BuyTradeLicense` | 같음 | — | — |
| 20 | BuyShip | `licenses.rs::BuyShip` | 같음 | — | — |
| 21 | SellShip | `licenses.rs::SellShip` | 필드 같음; 압류 선박 대출은 이제 그 `LenderId`에 갚는다. 화면 변경 없음. | — | — |
| 22 | Lobby | `licenses.rs::Lobby` | 같음 | — | — |
| 23 | BuildRoad | `places.rs::BuildRoad` | 같음 | — | — |
| 24 | BuyShare | `securities.rs::BuyShare` | 필드 같음; 상한이 설정값 대신 `share_capital::outside_cap`. `exchange` 조회의 `room`도 따라간다. | — | — |
| 25 | SellShare | `securities.rs::SellShare` | 같음 | — | — |
| 26 | BuyShortLicence | `securities.rs::BuyShortLicence` | 필드 같음; 예금 검사가 `free_deposit`. | — | — |
| 27 | SellShort | `securities.rs::SellShort` | 필드 같음; 대여 한도는 `lent_share_limit`. | — | — |
| 28 | CoverShort | `securities.rs::CoverShort` | 같음 | — | — |
| 29 | BuyGoods | `trade.rs::BuyGoods` | 바뀜: 자유 모드에서는 그 주 입력 창 안의 즉시 거래다(`Simulation::apply_now`, `turn_opening.rs:272`); 대금을 맡겨 두고 `ReceiptId`를 돌려주며, 그 턴 안에 취소할 수 있다(D2, D11). 대기열 경로도 컴파일되고 바로 정산되지만 설계가 아니다. 구매로 주가 넘어가지 않는다. | Codex | L |
| 30 | SellGoods | `trade.rs::SellGoods` | 바뀜: 즉시 거래; 이번 턴에 산 물량은 `CancelInstead`로 거절(D2); 매수 호가는 가격 단계로 온다; `NoBidder`/`NoDemand` 코드. | Codex | M |
| 31 | ConsignGoods | `trade/consignment.rs::ConsignGoods` | 바뀜: 자유 모드에서 즉시 거래; 영수증 묶음이 위탁까지 추적된다. | Codex | S |
| 32 | WithdrawConsignment | `trade/consignment.rs::WithdrawConsignment` | 바뀜: ConsignGoods와 같다. | Codex | S |
| 33 | MoveCargo | `trade.rs::MoveCargo` | 바뀜: 자유 모드에서 즉시 거래(주가 넘어가지 않음). | Codex | S |
| 34 | Travel | `travel.rs::Travel` | 필드·규칙 같음. 화면 문구가 바뀐다: 통행료는 출발 때 사는 통행증이며 환불되지 않는다(DEC-151); 되돌아가기 없음(D12); 견적은 이제 `views::trip_quote`에서. | Codex | S |
| 35 | BuyVentureShare | `securities.rs::BuyVentureShare` | 필드 같음; `household_shares`가 이제 `&WorldState`를 받는다(`invest.rs:105`가 컴파일되지 않음). | Codex | S |
| 36 | SellVentureShare | `securities.rs::SellVentureShare` | 같음 | — | — |
| 37 | TakeRequest | `requests.rs::TakeRequest` | 같음(파일 변경 없음) | — | — |
| 38 | SetDisclosure | `disclosure.rs::SetDisclosure` | 같음(파일 변경 없음; 기본값은 여전히 꺼짐) | — | — |
| 39 | SetFacilityRequests | `requests.rs::SetFacilityRequests` | 같음 | — | — |
| X1 | (전체) | `mod.rs::CommandResult::Rejected(RejectReason)`, `CommandResult::reject()` | 새 변형. `business.rs:140`, `counter.rs:163`, `journey.rs:89`, `orders.rs:63`의 `if let CommandResult::Error(..) = preview(..)`는 컴파일은 되지만 코드가 붙은 거절을 Ok로 통과시킨다. `.reject()`를 써야 한다. 거절 코드(`reject.rs`, 26개)는 영어 문구 대신 화면까지 가야 한다. | Codex | M |

**클라이언트에 없는 새 명령.** `CancelPurchase { receipt }`(`trade/cancel.rs`), `WaitOnRoad`(`travel.rs`), 민간은행 명령 9개(`private_bank.rs`: PrivateBankTransfer, SetMainBank, SendMoneyOrder, OpenTermDeposit, BuyFundUnits, RedeemFundUnits, BuyBankShare, SellBankShare, SetBankPolicy), `TakeUpRight`(`securities.rs`).

## 4. 차이표: 조회와 읽기

| 클라이언트가 읽는 것 | `f814cf83`의 엔진 | 차이 | 담당 | 크기 |
|---|---|---|---|---|
| `views::purse` | `views.rs::purse` | 바뀜: `deposits`가 이제 쓸 수 있는 예금(진행 중 구매 제외); `LoanView`에 `lender` 추가. | Codex | S |
| `views::shares` | `views.rs::shares` | 바뀜: `HoldingView`에 `outstanding`, `change`, `right`, `right_price` 추가(덧붙임); `room`은 `outside_cap`에서. | Codex | S |
| `views::exchange` | `views.rs::exchange` | 바뀜: `room`이 `outside_cap`에서. | Codex | S |
| `preview::position` | `preview.rs::position` | 바뀜: `stock`이 `settlement::shelf_stock`(교역판처럼 자기 위탁분 포함). | Codex | S |
| `SimEventRecord` | `event_record.rs` | 바뀜: `CommandRejected`에 `code`, `args` 추가(serde에서는 생략); 새 `PurchaseCancelled`, `ShareCountChanged`. 셸이 이벤트로 매칭한다(`counter.rs:216`, `journey.rs:100`). | Codex | S |
| `views::cargo`, `map`, `requests`, `consignments`, `licences`, `player_bills`, `caravans`, `chronicle`, `company_filings`, `newspapers` | `views.rs` | 같음(서명과 본문 변경 없음) | — | — |
| `stats::office::office_table`, `aggregate::Scope` | `stats/office.rs`, `stats/aggregate.rs` | 서명과 열거형 같음; `aggregate.rs` 내부는 새로 썼다(575줄). 보고서 합계 미검증. | Codex | S |
| `Simulation::{preview, preview_queued, step, queue, save, load}`, `TurnReport` | `simulation.rs`, `preview.rs` | 서명 같음. `load`가 이제 영수증, 알려진 시세, 민간은행을 검증한다. | — | — |
| 컴포넌트 직접 읽기(타입과 보조 함수 약 40개) | `agents/*`, `economy/*`, `world/*` | 이름은 모두 있다. `markets.rs`, `player.rs`, `cargo.rs`에서 지워진 공개 필드는 없다. 나머지 필드 사용: 미검증(컴파일 안 함). | Codex | M |
| 저장 `free-v1.slot`, `story-v1.slot` | `TURN0_KEYS`에 14개 구역 추가; `data/free/config.csv`, `data/fullscale/config.csv` 변경 | 옛 자유 슬롯은 데이터 해시 검사에서 실패한다(`slot.rs:80`). 옛 시나리오 슬롯도 실패한다: 체크섬이 바뀌는 조회 JSON에 걸려 있고, 기록된 `TakeLoan`에 `lender`가 없다. | Codex | S |

## 5. 현재 엔진에 있고 클라이언트에 없는 것

| 기능 | 엔진 | 첫 출시? |
|---|---|---|
| 주 열기와 즉시 거래 | `Simulation::open_week`, 재전송에 안전한 요청 id를 받는 `apply_now(cmd, request)`, `ApplyOutcome`(`turn_opening.rs:240-330`) | 예 |
| 품목별 교역판 | `views::trade_board(sim, good, pay_from_deposit)`: 가격, 재고, `buy_max` + `buy_limit`, `cart_ordinary`, 취소 가능한 영수증 `cancellable`, `saleable`, 매수 호가 단계, `sell_limit`, `week_open` | 예 |
| 영수증 | `views::receipt(sim, id)`: 체결, 총액, 구매자 비용, 판매자 부담, 세금, 순액, 지갑, 예금, 원가, 상태 Open/Cancelled/Closed. 아직 serde derive 없음. | 예 |
| 구매 취소 | `CancelPurchase { receipt }`, 영수증 통째로(D11), 열린 창 안에서만(D2) | 예 |
| 여행 견적 | `views::trip_quote(sim, to, guards, insurance)`: 주 수, 수수료, 뱃삯, 호위, 보험, 통행료와 각 통화, `affordable` | 예 |
| 길 위에서 기다리기 | `WaitOnRoad`: 주에 한 번, 출발 주에는 안 됨, 수레에 물건이 있으면 안 됨(코드 `NotTravelling`, `CarryingGoods`, `WeekSpent`) | 예 |
| 알려진 시세 | `views::known_quotes(sim)`: 시장 노드별 `seen_turn`, `weeks_ago`, 가격; 플레이어가 있는 마을은 실시간 | 예 |
| 마을 | `views::settlement(sim)`: 은행 지점, 장소, 지금 `validate`가 주는 코드가 붙은 행동 | 예, 마을 패널용 |
| 코드가 붙은 거절 | `RejectCode`(26), `RejectReason { code, args, text }` | 예 |
| 민간은행 | `views::private_banks`(A6가 채움)와 명령 9개 | 나중, UI-M4 |
| 주화 | `f814cf83`에 조회 없음(B4) | 나중, UI-M4 |
| 신주 인수권 | `TakeUpRight`, `HoldingView::right` | 나중 |

## 6. 작업 순서

C*와 S*는 Codex의 일이다. S0(작성됨)과 C5(엔진)만 예외다. "지금"은 엔진 이전 없이 S0의 모의 자료로 시작할 수 있다는 뜻이다.

| 작업 | 담당 | 파일 | 완료 조건 | 검사 | 기다리는 것 |
|---|---|---|---|---|---|
| **S0** JSON 계약과 모의 자료 | Claude가 2026-12-20에 작성(`claude/s0-contract`의 `d5616e3`, 엔진 타입에서 읽은 초안). 그 뒤로는 Codex가 맡아 셸에 맞게 고친다 | 새 `Tools/v44/native/contract.md`, `Tools/v44/native/fixtures/*.json` | 새 op와 조회마다 JSON 모양 하나: `tradeBoard`, `receipt`, `tripQuote`, `knownQuotes`, `settlement`, 거절 `{code, args}`, `applyOutcome`, `wait`, `cancelPurchase`. 모양은 `f814cf83`의 엔진 구조체를 필드 단위로 따른다. Codex가 이슈에서 승인. | 모든 모의 자료를 `node`가 읽음; 필드 이름이 구조체와 같음 | **지금** |
| **C0** 기준선 | Codex | 없음 | 7절의 엔진 검사를 `f814cf83`에서 돌려 결과를 기록, 실패는 목록만, 고치지 않음 | 7절 | 사용자 결정 D-1(소스 위치) |
| **C1** 현재 엔진에서 컴파일 | Codex | `Tools/v44/native/{Cargo.toml,Cargo.lock}`, `src/counter.rs`, `src/services.rs`, `src/invest.rs`, 필드 수정이 필요한 파일 | 셸이 옛 동작 그대로 현재 엔진에 맞춰 빌드된다: TakeLoan/RepayLoan의 `lender`(국립 대출 = 국가), `household_shares(&world, …)`, 대출을 `lender`로 찾기. 클라이언트가 본 트리의 `Tools/v44/native`에 있으면 경로 의존은 `../../../engine/*` 그대로. | 셸의 `cargo build --locked`, `cargo clippy --locked --no-deps -- -D warnings`, `cargo test --locked` | C0 |
| **C2** 거절 코드를 프로토콜로 | Codex | `src/session.rs`, `business.rs`, `counter.rs`, `journey.rs`, `orders.rs`, `trade.rs` | 모든 미리보기가 `CommandResult::reject()`를 쓴다; 응답에 `error: {code, args, text}`; `Rejected` 미리보기가 거절됨을 테스트가 보인다 | 셸 테스트; `adapter.test.cjs` | C1, S0 |
| **C3** 즉시 거래 | Codex | `src/trade.rs`, `src/session.rs`, `src/counter.rs`, `src/business.rs`, `src/slot.rs` | 자유 모드: 시작, 불러오기, `advance` 뒤마다 `open_week`; `buy`, `sell`, ConsignGoods, WithdrawConsignment, MoveCargo는 프로토콜 id를 요청 id로 `apply_now`를 거치고 주를 넘기지 않는다; 새 op `tradeBoard`, `cancelPurchase`, `receipt`(조회; 프로토콜의 다시 읽기 op는 `lastReply`로 이름을 바꿈); `advance`가 주를 넘긴다. 시나리오는 대기열 + 진행을 유지. 창이 열린 채 저장된다. | 새 셸 테스트: 구매, 취소, 재구매, 옛 화물 판매, 창 안에서 저장·불러오기, 재전송은 보관된 결과 | C2 |
| **C4** 여행, 시세, 마을 | Codex | `src/journey.rs`, `src/session.rs`, `src/trade.rs`(조회) | `previewTravel`이 `views::trip_quote`를 돌려준다; 새 op `wait`(WaitOnRoad, 주를 넘김); `view`에 `knownQuotes`와 `settlement` | 셸 테스트: 도착 주의 기다림, 두 번 기다림, 물건 있는 기다림 거절, 기다린 뒤 시세 경과 | C2 |
| **C5** 셸에 필요한 엔진 보조 | Claude, Codex가 이슈로 요청한 것 | `engine/fes-sim/src/views/receipt.rs` | `ReceiptView`에 `TradeBoard`처럼 `serde` derive | 엔진 검사, `serde_roundtrip::` | C0 |
| **C6** 저장 | Codex | `src/slot.rs`, `src/session.rs` | 새 매직 `FES-V44/free/2`와 새 시나리오 머리; 옛 슬롯은 코드 `old_save`로 거절하고 디스크에 남긴다 | 옛 슬롯 모의 파일로 셸 테스트 | C1, 결정 D-2 |
| **S1** 즉시 거래용 시장 화면 | Codex | `native/desk.js`, `desk.css`, `desk.test.cjs` | 사고팔아도 주가 넘어가지 않는다; 교역판에 구매 한도, 팔 수 있는 수량, 매수 호가 단계, 0일 때의 이유; 따로 "다음 주" 컨트롤 | S0 모의 자료로 `node desk.test.cjs` | **지금**(S0); 실제 연결은 C3 뒤 |
| **S2** 영수증과 취소 | Codex | `native/desk.js`, `insights.js`, `reports.test.cjs` | `receipt`에서 영수증 패널; 취소는 영수증 통째로(D11), 이번 턴에만(D2); 이번 턴 산 물건을 팔려 하면 "취소하세요" 안내; 장부는 수수료·세금·순액을 현금 변화가 아니라 영수증에서 가져온다 | `reports.test.cjs`, `desk.test.cjs` | **지금**; 실제 연결은 C3 뒤 |
| **S3** 거절 문구 | Codex | 새 `native/reasons.js`, `adapter.js`, `adapter.test.cjs` | 코드 26개(+ `old_save`)를 인자와 함께 한국어 문구로 바꾸는 표 하나; 모르는 코드는 일반 안내; 셸의 영어는 절대 보이지 않는다 | `adapter.test.cjs` | **지금**; 실제 연결은 C2 뒤 |
| **S4** 노선 책과 길 | Codex | `native/journey.js`, `atlas.js`, `desk.test.cjs` | 견적에 주 수, 수수료, 뱃삯, 호위, 보험, 그리고 출발 때 사며 환불되지 않는 통행증으로서의 통행료; 길 위에서 "한 주 기다리기" 컨트롤, 수레에 물건이 있거나 이번 주 이미 기다렸으면 비활성; 되돌아가기 컨트롤 없음 | `desk.test.cjs` | **지금**; 실제 연결은 C4 뒤 |
| **S5** 알려진 시세 | Codex | `native/atlas.js`, `insights.js` | 다른 마을은 마지막으로 본 가격과 "N주 전"; 지금 마을은 실시간 가격; 지역 비교는 플레이어 자신의 거래가 아니라 알려진 시세를 쓴다 | `reports.test.cjs` | **지금**; 실제 연결은 C4 뒤 |
| **S6** 마을 패널 | Codex | `native/desk.js`, `counter.js` | `settlement`의 장소와 행동, 코드를 비활성 이유로 | `desk.test.cjs` | S0; 실제 연결은 C4 뒤 |
| **S7** 대출자 기준 금융 창구 | Codex | `native/counter.js` | 대출을 대출자별로 표시; 회사 없는 플레이어에게 국립은행 행동은 `NeedsCompany`로 비활성; 민간은행 항목은 UI-M4까지 숨김 | `desk.test.cjs` | **지금**; 실제 연결은 C1-C2 뒤 |
| **S8** 저장 안내 | Codex | `native/desk.js`, `story.js` | 옛 슬롯은 "옛 저장은 열 수 없습니다"를 분명히 보이고 파일은 남긴다 | `desk.test.cjs` | C6 |
| **S9** 정리 | Codex | `native/README.md`, `README.ko.md`, `commands.csv` | README가 즉시 거래, 영수증, 기다리기, 통행증을 설명; wasm 문구 삭제; `commands.csv`에 새 엔진 상태 열을 더하고 옛 열은 기록으로 둔다 | 검토 | C3, C4 |
| **J1** 공동 시험 플레이 | Codex. Claude 상위 세션이 결과를 읽는다 | 없음 | 7절의 시험 플레이가 PC에서 디버그·릴리스 빌드로 통과 | 7절 | C3-C6, S1-S8 |
| 나중 | Claude(엔진 뷰) 다음 Codex(화면) | — | 은행 화면(`privateBanks`, A6), 주화(B4), 신주 인수권, V44 Plan C(증권은 다음 턴 정산) | — | UI-M4, Plan C |

Codex는 PC에서 한 번에 한 갈래만 돌린다: C0 → C1 → C2 → C3 → C4 → C6, C5(Claude)는 C0 뒤 아무 때나. S1-S5와 S7은 셸 이전 전에 S0의 모의 자료로 시작할 수 있고, C 작업과의 순서는 Codex가 정한다.

## 7. 검사

**클라이언트 (`Tools/v44/native` 안).** `node isolation.cjs`; `node build.cjs`; `npm test`(`adapter.test.cjs`, `reports.test.cjs`, `desk.test.cjs`, `test.cjs`); `cargo fmt --check`; `cargo clippy --locked --no-deps -- -D warnings`; `cargo test --locked`; `cargo build --locked`; 격리 프로필로 `node smoke.cjs target/debug/fes-v44-shell.exe`. `npm run verify`가 전부 돌린다; 무거운 작업 하나다. 시나리오 테스트 `cargo test --locked campaigns:: -- --test-threads=1`은 길다.

**엔진 (`engine/` 안, 에이전트 규칙 4절).** `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`; 푸시 전 검사로 `cargo nextest run --workspace --all-features`; 작업 중에는 `cargo nextest run -p fes-sim --all-features -E 'test(immediate_trade::) | test(purchase_cancel::) | test(trade_board::) | test(trip_quote::) | test(known_quotes::) | test(wait_on_road::)'` 같은 패키지 필터. 0개를 돌린 필터는 통과가 아니다. 골든 픽스처는 작업이 엔진 상태를 바꿀 때만(C5는 바꾸지 않음).

**시험 플레이 (J1).** 자유 모드, 시드 1: 주 열기; 구매; 구매 취소; 다시 구매; 그것을 팔아 보기(취소 안내); 옛 화물 판매; 위탁과 회수; 다음 주; 여행 견적; 출발; 한 주 기다리기; 두 번째 기다리기 시도; 도착; 떠난 마을의 시세와 경과 주 확인; 저장, 종료, 다시 열기; 잔액과 화물을 영수증과 맞춰 보기. 다음은 장 하나: 시작, 주간 행동 하나, 저장, 이어하기. 한국어 IME, 1280×720과 1280×800.

**어디서 도는가.** PC에서는 한 번에 무거운 작업 하나: 클라이언트 검사(Windows, WebView2, Tauri 빌드가 필요), 시험 플레이, 설치 파일. 클라우드 세션에서는: 엔진 검사와 긴 테스트, 그리고 이미지에 Tauri Linux 의존성이 있으면 셸의 `cargo test`(미검증). 클라우드 세션은 소스가 원격에 있어야 한다(결정 D-1).

## 8. 클라이언트 소스의 위치

클라이언트 소스는 공개되지 않았다. 푸시할지는 사용자의 결정이다(D-1).

- **푸시하면:** `Tools/v44/`를 ref(나중에는 rust-port)에서 딴 브랜치로 옮긴다. `*.log`, 타이틀 스크린샷, `node_modules`, `target`, `dist`는 뺀다. 셸의 경로 의존은 그대로 풀린다. Codex는 거기서 일하고, 클라우드 세션이 엔진 검사를 돌릴 수 있다; 지시와 보고는 패키지당 GitHub 이슈 하나에.
- **로컬에 두면:** Codex가 `D:/FES-work/v44-phase3`의 새 브랜치에서 일하고, `engine/`을 ref의 엔진으로 바꾼다(서브트리, 또는 ref를 새로 체크아웃해 `Tools/v44`를 복사). 모든 검사는 PC에서; 클라우드 도움 없음; 이슈에는 코드 링크 없이 글만.

## 9. 위험과 열린 결정

| # | 질문 | 선택지 | 추천 |
|---|---|---|---|
| D-1 | 클라이언트 소스를 푸시할까? | (a) 공개 저장소의 브랜치로 푸시; (b) 비공개 저장소; (c) 로컬 유지 | 비공개 저장소가 괜찮으면 (b). 아니면 그림의 배포 권리를 확인한 뒤에만(네이티브 계획이 미해결로 표시), 로그와 스크린샷을 빼고 (a). (c)는 모든 검사를 PC에 지운다. |
| D-2 | 옛 저장 | 이미 정해짐, 열린 결정 아님 | **[사용자 12-16]** 공개 전에는 저장 변환을 만들지 않는다. 옛 슬롯은 분명한 안내와 함께 거절한다(작업 C6, S8). 옛 시나리오 슬롯은 어차피 체크섬을 통과할 수 없다. **[Planner 12-20]** |
| D-3 | 자유 모드의 주간 명령(회사, 금융, 여행) | (a) 확인 = 명령 하나를 대기열에 넣고 주를 넘김, 지금처럼; (b) 여러 개를 대기열에 넣고 "다음 주"에 실행 | 첫 출시는 (a). 무엇이든 대기열에 들어가면 엔진이 즉시 거래를 거절하고(`QueueNotEmpty`), 두 번째 대기 명령의 미리보기는 첫 번째를 보지 못한다. Plan C 때 다시 본다. |
| D-4 | 언어 | 이미 정해짐: 출시 언어는 Steam 설문 상위 20개 **[사용자 12-19]**. 열린 것은 카탈로그를 묶는 시점뿐 | **[Planner 12-20]** 화면은 먼저 한국어와 영어로 옮긴다. `web/src/i18n` 카탈로그를 esbuild로 클라이언트에 묶는 일(웹 빌드 없음)은 S9 뒤의 별도 화면 작업이다. `f814cf83`의 `web/src/i18n`에는 카탈로그 20개(en + 19)가 있다. 클라이언트의 `locale`은 `web/`에서 이름 데이터와 시나리오 번역기만 복사한다. |

결정이 필요 없는 위험:
- 셸이 엔진 컴포넌트 약 40개를 직접 읽는다. 필드가 옮겨지거나 비공개가 되면 빌드가 늦게 깨진다. C1이 찾아내며, 해법은 `pub`을 넓히는 것이 아니라 공개 조회다.
- ref는 rust-port가 아니라 갈래 브랜치다. 갈래 브랜치의 알려진 빨간 테스트와 Clippy 오류(Plan 2 기준선, M2까지 빨간 테스트)는 C0에서 기록만 하고 고치지 않는다. M2 뒤 rust-port 위로 다시 올린다.
- 증권, 채권, 대출은 V44 Plan C까지 주간 대기열을 유지한다; 가격은 README가 이미 말하듯 참고용이다.

## 10. 확인하지 못한 것

- 빌드나 테스트는 돌리지 않았다(읽기 전용 작업). 컴포넌트 직접 읽기 약 40개의 필드 사용, `aggregate.rs` 재작성 뒤 보고서 합계, BuyBond 매물 변경은 미검증.
- `Cargo.lock`의 `wasm-bindgen`이 Windows 그래프 밖에 있는지 다시 돌리지 않았다.
- 클라우드 이미지가 Tauri 셸을 빌드할 수 있는지.
- 언어 카탈로그 21개라는 수.
