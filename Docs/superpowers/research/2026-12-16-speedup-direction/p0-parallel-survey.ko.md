# P0 병렬화 선행 조사 (읽기 전용 설계 조사) · 2026-12-16

대상 계획: `Docs/superpowers/plans/2026-12-17-engine-speedup-integrated.md` 4, 5, 6.2, 6.3, 8.1절.
방법: 코드를 읽기만 했다. 엔진 코드 수정, 빌드, 테스트 실행은 하지 않았다.
표기: 〔코드〕 = 코드에서 직접 확인. 〔재집계〕 = 계획서와 조사 문서의 run B 수치 인용. 〔추정〕 = 계산 또는 추론. 경로는 `engine/fes-sim/src/` 기준이다.

## 0. 요약

- 월드를 스레드 사이에 공유하지 못하게 막는 것은 타입 경계 4곳과 `probe` 계층이다. 저장되는 장기 상태 안에는 `RefCell`·`Cell`·`Rc`가 없다 〔코드〕.
- 경계 4곳만 고치면 `&SimContext`를 여러 스레드가 읽을 수 있다 〔추정: 컴파일로 확인하지 않음〕. 평가 경로 함수 약 150개의 서명은 바꾸지 않아도 된다.
- 고용 큐의 로트 사이 의존은 `assigned` 집합 하나뿐이다 〔코드〕. 작업자가 "행별 최선 후보"를 돌려주면 재계산 없이 같은 결과를 낼 수 있다. 계획서 P4의 위험 평가(높음)는 고용 큐에 한해 낮출 수 있다.
- 원격 판매는 다르다. 판매가 한 번 성공하면 계약, 화물, 진열대, 현금, 장부가 모두 바뀐다. 성공률을 재야 판단할 수 있다.
- 계획서는 P1 단위를 "상품별"로 적었다. 실제 루프는 노드 → 셀 순서다. 자연스러운 단위는 노드다.
- 계약 서명은 "가장 넓은 격차 1개를 고르고 서명"을 반복하는 탐욕 루프다. 쌍 사이 병렬이 아니라 한 라운드 안의 후보 평가만 병렬로 할 수 있다.

## 1. 지금 월드 공유를 막는 것

### 1.1 타입 경계

| # | 위치 | 현재 | 막는 이유 |
|---|---|---|---|
| 1 | `world/mod.rs:38` | `pub trait Component: Any + Send` | `Sync`가 없다. `Vec<Box<dyn Component>>`(`world/mod.rs:50`)를 가진 `WorldState`가 `!Sync`다 |
| 2 | `context.rs:20,33` | `extras: TypeMap<Box<dyn Any + Send>>`, `add<T: Any + Send>` | `Services`가 `!Sync`다 |
| 3 | `events.rs:32,52-54` | `Handler = Box<dyn FnMut(..) + Send>` | `EventBus`가 `!Sync`다. `SimContext`가 이것을 가진다(`context.rs:63-69`) |
| 4 | `probe.rs:105,116-123`, `world/mod.rs:79-80` | `Probe`가 `RefCell` 4개와 `Cell` 1개를 가진다. `ProbeClock = Box<dyn FnMut() -> f64 + Send>` | `probe` 기능을 켜면 `WorldState`가 `!Sync`다. 끄면 `Probe`는 빈 구조체다(`probe.rs:126-128`) |

이미 공유 가능한 것: `Arc<GameDatabase>`, `Arc<MapDef>`(`context.rs:18-19`), `SimEvent: Send + Sync`(`events.rs:16`), `Command: Send + Sync`(`commands/mod.rs:31`), `LodPolicy`·`CurrencyModel: Send + Sync`(`agents/lod_system.rs:17`, `economy/currency_system.rs:11`), `TierSchedule`(배열만 가짐, `schedule.rs:7-9`). `fes-data`와 `fes-save`에는 `RefCell`·`Rc`·`Cell`이 없다 〔코드〕.

### 1.2 `RefCell` / `Cell` / `OnceCell` / `Rc` 전수 목록 (테스트 제외, `fes-sim`·`fes-core`)

분류: (a) `probe` 기능에서만 존재. (b) 패스 또는 그보다 짧은 수명의 캐시. (c) 장기 상태의 일부.

| 위치 | 필드 | 종류 | 분류 | 수명 |
|---|---|---|---|---|
| `probe.rs:117` | `clock` | `RefCell` | (a) | 시뮬레이션 전체. 저장 안 됨 |
| `probe.rs:118` | `open` | `Cell` | (a) | 같음 |
| `probe.rs:119` | `rows` | `RefCell` | (a) | 같음 |
| `probe.rs:121` | `slots` | `RefCell<HashMap>` | (a) | 같음 |
| `probe.rs:122` | `counters` | `RefCell` | (a) | 같음 |
| `agents/facilities/remote_sale/quotes.rs:228` | `Comparison.outside_quotes` | `RefCell` | (b) | 로트 1개 |
| `quotes.rs:229` | `Comparison.local_returns` | `RefCell` | (b) | 로트 1개 |
| `quotes.rs:230` | `Comparison.destinations` | `OnceCell` | (b) | 로트 1개 |
| `quotes.rs:235` | `Comparison.in_direct` | `Cell` | (b) | 로트 1개. 계측 라벨 선택에만 쓴다 |
| `agents/intermediation/carriage/quote/inputs.rs:46-50` | `CarriageQuoteInputs.cargo`, `vehicles`, `capacities`, `routes`, `utilisation` | `RefCell` 5개 | (b) | 비교 패스 1회 |
| `inputs.rs:36,176`, `carriage/quote.rs:495` | `Rc<AggregateRoute>` | `Rc` | (b) | 비교 패스 1회 또는 함수 안 |
| `agents/intermediation/agency/offer.rs:762-763` | `FacilityRetailQuotes.markets`, `shelf` | `RefCell` 2개 | (b) | 패스 1회. 판매 성공 때 버린다 |
| `agents/production/lines.rs:177` | `Builder.output_memo` | `RefCell` | (b) | `build_lines` 1회 |

집계: 필드 17개와 `Rc` 사용 2개 파일. (a) 5개, (b) 12개와 `Rc`, **(c) 0개**. `fes-core`에는 `testing.rs:89`의 `OnceLock`만 있다(스레드 안전, 테스트 기능).

결론: 저장되는 컴포넌트와 서비스에는 내부 가변성이 없다. 막는 것은 트레이트 경계와 `probe`, 그리고 패스 수명 캐시다.

## 2. 읽기 전용 공유를 컴파일시키는 가장 작은 변경

| 변경 | 손대는 곳 | 예상 실패 |
|---|---|---|
| `Component: Any + Send + Sync` | `world/mod.rs:38` 한 줄 | 구현 34개(30개 파일)가 자동으로 `Sync`여야 한다. 검색으로는 실패할 타입을 찾지 못했다 〔추정〕 |
| 서비스 경계에 `Sync` 추가 | `context.rs:20,33` 두 줄 | 등록되는 서비스 약 20종(`world/mod.rs:595-602`, `agents/mod.rs:165-217`, `economy/mod.rs:98`, `hiring/lifecycle.rs:120,272` 등). 모두 일반 데이터 구조체로 보인다 〔추정〕 |
| `Handler`에 `+ Sync` 추가 | `events.rs:32,54` 두 줄 | 테스트 밖에서 `subscribe` 호출을 찾지 못했다 〔코드〕. 테스트의 클로저가 `!Sync` 값을 잡고 있으면 그 테스트만 고친다 |
| `Probe`를 스레드 안전하게 | `probe.rs` 한 파일 | 아래 2.1 |

- 엔진 코드 4개 파일, 약 10줄 + `probe.rs` 개편으로 `SimContext: Sync`가 된다 〔추정〕. 실제 실패 목록은 `cargo check`를 한 번 돌려야 확정된다.
- 대안은 작업자에게 `&WorldState`, `&Services`, `&TierSchedule`만 넘기는 것이다. `retail_queue_at`은 이미 그렇게 되어 있다(`agents/demand_forecast.rs:677-684`). 그러나 평가 경로에서 `ctx: &SimContext`를 받는 함수가 운송 81개, 계약 44개, 원격 판매 13개, 대리 8개, 시장 4개, 수요 예측 2개다 〔코드: 검색 건수〕. 약 150개 서명을 바꿔야 하므로 권하지 않는다.
- 컴포넌트가 `Sync`가 아니게 되는 경우는 `RefCell`·`Cell`·`Rc`·`Send`만 있는 트레이트 객체를 필드로 가질 때뿐이다. 지금은 없다. 5절 원칙 5(색인 안에 `RefCell`을 두지 않는다)를 지키면 앞으로도 없다.
- `Sync` 경계를 넣으면 컴파일러가 그 뒤의 위반을 막아 준다. 이것이 가장 값싼 안전장치다.
- 스코프 스레드는 `&SimContext`를 빌린다. 평가 구간 동안 주 스레드는 `&mut`를 쓸 수 없다. 빌림 검사가 "평가 중 변경 없음"을 강제한다. `Arc::make_mut(&mut ctx.services.database)`(`commands/disclosure.rs:82` 등)와 서비스의 지연 등록(`hiring/lifecycle.rs:119-120`)도 같은 이유로 평가 구간과 겹칠 수 없다.

### 2.1 `probe` 계층에 필요한 것

- 호출 지점은 테스트 밖에 158곳이다 〔코드: `probe()` 검색 건수〕. `ctx.world.probe()` 형태를 유지해야 한다.
- 권장: `Probe`의 기록 메서드(`stop`, `count`, `set`, `sample`)가 스레드 로컬의 "작업자 싱크"를 먼저 본다. 싱크가 있으면 거기에 기록한다. 주 스레드는 `join` 뒤에 작업자 번호 순서로 합친다.
- 카운터는 `u64` 합이라 합치는 순서와 무관하다. 타이머는 `f64` 합이라 순서에 따라 마지막 자리가 달라질 수 있다. 계측 값일 뿐 결과에는 들어가지 않는다.
- `ProbeClock`은 `Fn() -> f64 + Send + Sync`로 바꾼다(`probe.rs:105`). 지금은 `FnMut`를 `RefCell`로 감싼다.
- 작업자 시간의 합은 벽시계 시간보다 크다. 병렬 구간은 "벽시계 행"과 "작업자 합계 행"을 따로 둔다.
- `sample`(`probe.rs:202`)은 카운터 기반 표본이다. 작업자별로 세면 표본이 되는 호출이 달라진다. 계측에만 영향이 있다.
- `Mutex` 하나로 감싸는 방법은 가장 쉽지만 잠금 경합이 측정값을 흐린다. 쓰지 않는다.

## 3. 후보별 루프 구조

### 3.1 P1 도매 입찰

| 항목 | 내용 |
|---|---|
| 루프 | `prepare_wholesale_bids`(`agents/merchants/system.rs:497-518`): `caches.dealer`를 노드 순서로 돈다. 딜러가 있고 그룹 현금이 양수인 노드마다 그 노드의 셀 구간 `start..end`를 돌며 `WholesaleBids::at`을 부른다 |
| 셀 1개의 일 | `for_capacity`(`economy/markets.rs:147-212`) → `RetailProjection::at`(`demand_forecast.rs:528-557`) → `retail_queue_at`(`:677-754`) → `schedule`. 세율은 `wholesale_tax_rates`(`markets.rs:353-383`) |
| 읽는 것 | `MarketStore`, `GroupTable`, `HouseholdCash`, `HouseholdState`, `CurrencyState`, `ContractTable`(세무), `NodeTable`, `RoadDistances`, `MarketFlows`, `TierSchedule`, 설정, 턴 |
| 루프 안에서 바꾸는 것 | `self.scratch.wholesale_bids`에 추가하는 것뿐이다(`system.rs:513-517`). 월드 변경, 난수, 장부, 이벤트가 없다. 가상 지갑과 진열대는 호출마다 지역 `BTreeMap`으로 새로 만든다(`demand_forecast.rs:694-705,772-783`) |
| 독립성 | 셀끼리, 노드끼리 완전히 독립이다 〔코드〕 |
| 자연스러운 단위 | 노드(연속한 셀 구간). 셀 1개는 평균 약 2µs라 너무 작다 〔추정: 15.52초 ÷ 772만 회〕 |
| 패스당 단위 수 | 소매 큐 호출 약 14.8만 회, 일정 계산 약 3.2만 회 〔추정: 772만 ÷ 52턴, 165만 ÷ 52턴〕. 노드 수는 "딜러가 있는 시장 수" 이하다. 실제 값은 측정 필요 |
| 결과 수집 | 작업자는 노드 구간별로 `Vec<(cell, WholesaleBids)>`를 돌려준다. 주 스레드가 노드 순서로 `BTreeMap`에 넣는다. 키가 셀 번호이고 셀은 노드마다 겹치지 않으므로 넣는 순서는 결과에 영향이 없다 |
| 작업자별이어야 하는 것 | 결과 벡터, `descendants`·`shorts` 벡터, `RetailService`의 지갑·진열대 맵, 3단계의 지연 캐시(도달 여부, 노드 공통 항), 계측 싱크 |
| 주 스레드 전용으로 남는 것 | `self.scratch.wholesale_bids`와 `resale_room`. `resale_room`은 여기서 비우기만 한다(`system.rs:500`). 채우는 곳은 작업 실행 쪽이다(`job_sales.rs:240-306`) |
| 부하 균형 | 노드마다 하위 트리 크기가 다르다. 대륙·국가 노드의 소매 큐가 훨씬 무겁다 〔추정〕. 노드를 고정 크기로 자르지 말고, 원자적 카운터로 다음 노드를 가져가게 한다. 결과 칸은 노드 번호로 고정한다 |

### 3.2 P3 계약 서명

구조 〔코드〕:
- 국가마다 `while k < per_nation && s.sign(n)`(`agents/contract_system.rs:189-194`).
- `sign` 1회 = `widest_gap`(`:462-482`)로 순 격차가 가장 큰 쌍 1개를 찾는다 → `plan_pair`를 다시 계산한다(`:379`) → 보증금 지급과 계약 행 추가(`:388-417`) → 달력 재구성(`:419-421`) → `plans.clear()`(`:424`) → 이벤트 발행(`:425`).
- `widest_gap`은 판매 셀 그룹과 구매 대상을 순서대로 훑는다. `beats`(`:520-534`)가 "지금까지의 최선 순 격차보다 원 격차가 큰 쌍"만 통과시킨다. 통과한 쌍만 `plan`을 부른다(`:507`). 계획이 `None`이면 `refused`에 넣는다(`:508-511`).

| 항목 | 내용 |
|---|---|
| 순수 평가 | `plan_pair`(`contract_system/signing.rs:104-168`): 당사자 선정, 조건 합의, 양쪽의 운송 선택지(`side`, `:212-245`), `SigningRows::options`(`carriage_plan.rs:66-74`), `price_options`(`:253-302`), `signing_plan`(`:499-520`). 모두 `&self`와 `&SimContext`만 쓴다. `may_carry`의 난수는 키 기반 무상태다(`contract_system.rs:454-456`) |
| 서명이 뒤 쌍에 주는 영향 | 구매자·판매자 현금(보증금). 당사자 순위는 현금 내림차순이다(`signing.rs:74`). 계약 행과 공급 조건, `linked_shipment`(자가 운송으로 묶인 행은 `self_carriage_booked`로 빠진다, `carriage_plan.rs:98,121-131`), `contracted` 집합, 회사 달력, 환전 예산(`contract_system/payment.rs:158`), 장부, 계약 번호, 이벤트 |
| 무효화 범위 | 현금이 순위를 바꾸고 달력이 회사 전체에 걸치므로 "영향받는 쌍만" 가려내기 어렵다. 지금 코드도 전부 버린다(`plans.clear()`). 이 규칙을 유지한다 |
| 안전한 방식 | 한 라운드 안에서만 병렬로 한다. ① 라운드 시작 때 정적 조건(다른 노드, 원 격차 > 0, `contracted`·`refused`에 없음, 수요 2 이상)을 통과한 쌍을 훑는 순서대로 나열한다. ② 앞에서 K개씩 묶어 `plan_pair`를 병렬 평가한다. ③ 주 스레드가 원래 순서로 `beats`를 다시 적용하며 결과를 조회한다. 직렬이라면 가지치기됐을 쌍의 결과는 버린다. `refused` 추가는 ③에서만 한다. ④ 서명은 지금처럼 주 스레드가 한다 |
| 주의 | 직렬 코드가 평가하지 않았을 쌍의 `None` 결과를 `refused`에 넣으면 결과가 달라진다. `refused`는 연초 상태로 남는다(`contract_system.rs:140,199-207`) |
| 낭비 | 가지치기될 쌍까지 평가한다. 묶음 크기 K와 가지치기 비율에 달려 있다. 측정 필요 |
| 부수 발견 | `sign`의 재계획(`contract_system.rs:377-379`)은 같은 라운드에서 방금 캐시한 `plans[route]`와 입력이 같아 보인다. 그 사이에 월드가 바뀌지 않는다. 단일 스레드에서 줄일 수 있는 중복일 수 있다 〔추정: 섀도 검사로 확인 필요〕 |

### 3.3 P4 고용 큐 (`queue_facility_hires`, `agents/facilities/remote_sale.rs:140-225`)

로트 1개의 순서: `stage` → `plan_direct(&assigned)` → `unstage` → `record_compared_load` → `assigned.insert(row)` → `queue_facility_opening_hire`.

| 뒤 로트가 읽을 수 있는 것 | 앞 로트가 바꾸는가 | 근거 |
|---|---|---|
| `assigned` | 바꾼다 | `remote_sale.rs:198`. 읽는 곳은 `quotes.rs:800` 한 곳이다 |
| `CargoTable` | 로트 안에서 넣고 뺀다. 로트 사이에는 같은 내용이다 | `remote_sale.rs:164,173`, `:299-316`. 행 순서까지 복원되는지는 계획서에서 미확인으로 남아 있다 |
| 관할 비교 주수 | `current`만 더한다. 견적은 `previous`를 읽는다 | `carriage/utilisation.rs:53-64,147-155` |
| `OpeningRequests.hires` | 뒤에 붙이기만 한다. 이 루프는 읽지 않는다 | `hiring/lifecycle.rs:147-153` |
| `retail`, `inputs`의 캐시 | 채우기만 한다. 월드가 고정이면 순수 캐시다 | `remote_sale.rs:153,158-160`. `&inputs`로만 넘긴다 |
| 계약, 현금, 장부, 이벤트, 번호 | 바꾸지 않는다 〔코드: 이 루프 안에 해당 호출 없음〕 | |

**로트 사이 의존은 `assigned` 하나다.** 그리고 `assigned`는 "이 행의 후보를 건너뛴다"에만 쓰인다. `compared`(비교 기록)는 그 검사 앞에서 계산한다(`quotes.rs:795-799`).

재계산이 필요 없는 방식:
1. 작업자는 `assigned`를 보지 않고 평가한다. 범주(기존 고용 / 신규)별로 "행마다 최선의 `(gain, row, hire)`"를 행 순서대로 돌려준다. `incumbent`, `compared`도 함께 돌려준다.
2. 주 스레드가 로트 순서대로, 현재 `assigned`에 없는 행만 골라 같은 "엄격히 큰 값" 접기를 한다(`quotes.rs:812-817`). 그 뒤 `employed_choice.or(new_choice)`, `travel_weeks`, 고용 여부 판정(`:843-861`)을 그대로 한다.
3. (행, 목적지) 순서의 엄격 최대 접기는 "행 안에서 먼저 접고 행 순서로 다시 접기"와 같은 승자를 낸다. 행이 연속 구간이기 때문이다 〔추정: 섀도 검사로 증명 필요〕.

비용: 지금은 배정된 행에서 `compare_direct`를 건너뛴다. 새 방식은 그 행도 계산한다. 추가 일의 양은 "`assigned` 때문에 건너뛴 횟수"로 잰다(7절).

가상 적재 오버레이가 흉내 내야 하는 것:
- `stage`는 `facility_market_holder(origin)` 보유자에게 소유권 붙은 로트 1개를 넣는다(`remote_sale.rs:299-307`, `agents/cargo.rs:494-513`). 수량, 원가, 원가 통화, 소유자가 들어간다.
- 평가 쪽은 `ctx.world.get::<CargoTable>()`로 읽는다. 운송·대리·시설·경제 모듈에서 24곳, 11개 파일이다 〔코드: 검색 건수〕.
- 방법 A: 작업자마다 `CargoTable` 사본을 두고 거기에 넣고 뺀다. 표는 수천 행이라 복사는 싸다 〔추정: 조회당 3,150행 상한〕. 그러나 `ctx.world.get`이 사본을 가리키게 할 수단이 없다. 24곳을 "화물 뷰" 인자로 바꿔야 한다.
- 방법 B: `CargoView { base: &CargoTable, staged: Option<로트> }`를 만들고 `collect`, `quantity_of`, `load_of`, 소유권 조회가 가상 로트를 마지막 행으로 보이게 한다. 역시 24곳을 바꾼다. 5절의 화물 보조 색인과 같이 설계하는 것이 좋다.
- 어느 쪽이든 "가상 로트가 표의 마지막 행에 있다"는 직렬 코드의 행 순서를 똑같이 내야 한다.
- `CarriageQuoteInputs`는 미리 만든 불변 부분(`active`, `agencies`, `reserved`, `pending`, `traits`, `inputs.rs:41-45`)과 작업자별 지연 캐시(`RefCell` 5개)로 나눈다. `Rc<AggregateRoute>`는 작업자 캐시 안에 두거나 `Arc`로 바꾼다. `FacilityRetailQuotes`는 작업자별로 둔다.

크기 〔재집계·추정〕: 고용 로트 1,300,262개 ÷ 개시 4회 ≈ 패스당 32.5만 개. 로트당 평균 약 29µs(37.25초 ÷ 130만). 로트 1개는 너무 작으므로 수백~수천 개씩 묶는다. 읽기 전용 비중은 `plan_direct` 37.25 ÷ 43.92 = 85%다. 오버레이로 넣고 빼기(5.54초)가 없어지면 직렬 부분은 약 1.1초다.

### 3.4 P4 원격 판매 (`FacilityRemoteSale::execute`, `remote_sale.rs:41-68`; `sell`, `:255-296`)

로트 1개: `with_staged(best_sale)` → `sell_choice`. 판매가 성공하면(`true`):

| 바뀌는 것 | 근거 |
|---|---|
| 계약과 운송 약정, 계약 번호 | `remote_sale.rs:289-296` (`next_contract_id`, `add_commitments`) |
| 화물 표 | `ship`(`:318-361`) |
| 진열대 로트 | `withdraw_named_lot`(`:356-359`), 도매 수락은 진열대를 직접 소비한다(`:279-281`) |
| 현금, 장부, 환전 예산 | 운송 수락과 도매 수락 내부 〔추정: 세부는 읽지 않음〕 |
| 소매 견적 캐시 | 새로 만든다(`:63-65`) |

- 뒤 로트의 입력은 앞 로트의 성공 여부에 넓게 걸린다. 같은 행의 용량, 같은 목적지 시장의 진열대 대기열과 수요, 같은 운송 그룹의 약정, 구매자 현금.
- 충돌 감지(거친 규칙): 묶음을 스냅숏에서 평가한다. 주 스레드가 순서대로 적용한다. 판매가 한 번 성공하면 그 묶음의 남은 결과를 모두 버리고 다음 로트부터 다시 평가한다.
- 충돌 감지(세밀한 규칙): 로트별 읽기 집합(본 행, 목적지 시장, 운송 그룹)을 기록하고 성공한 판매의 쓰기 집합과 겹칠 때만 다시 평가한다. 읽기 집합을 빠뜨리면 틀린 결과가 조용히 나온다. 권하지 않는다.
- 이득은 "성공 사이에 연속으로 실패하는 로트 수"로 결정된다. 대부분이 팔리면 이득이 0이다. 측정 전에는 판단할 수 없다.
- `sell_planned_loads`(`:91-136`)는 첫 분기에만 돌고 같은 구조다. 대상에서 뺀다.

### 3.5 P2 장부 압축

- 압축은 `ArchivedPeriod::compress`(`stats/save/journal_archive.rs:111-125`) 한 곳이다. 호출은 `JournalArchive::close`의 `:282`다. 입력은 소유한 `Vec<u8>`(`out.into_inner()`)이고 `tag`는 압축 전에 정해진다(`:273`).
- 압축 뒤 `world.journal.clear()`(`:293`)가 돌지만 입력은 이미 복사본이다. 다른 스레드로 넘기는 데 월드 공유가 필요 없다. `std::thread::spawn`과 `JoinHandle`이면 된다.

압축된 바이트를 읽는 곳 전부 〔코드〕:

| 읽는 곳 | 경로 | 합류 필요 |
|---|---|---|
| `ArchivedPeriod::write`(`journal_archive.rs:60-82`) ← `JournalArchive::write`(`:426-427`) ← `save_section`(`stats/save.rs:83`) | 세이브 `Simulation::save`(`simulation.rs:144`) | 필요 |
| 같은 경로 | 개시 체크포인트 `OpeningCheckpoint::capture`(`hiring/checkpoint.rs:27`) | 6단계 전에는 필요. 6단계 뒤에는 불필요 |
| `raw_bytes`(`:152-198`) ← `read_period`(`:344`) | 공개 API. 테스트 밖 호출은 찾지 못했다(`agents/seeding/measure.rs`는 `#[cfg(test)]`) | 필요 |
| `links_version`, `has_*`(`:301-323`), `stats_version`(`save.rs:35-46`) | `tag`만 읽는다 | 불필요. 대기 중 항목도 `tag`를 가져야 한다 |
| `valid_reconciliation`(`:333-340`), `closing_turns` | 키만 읽는다 | 불필요 |
| 불러오기와 체크포인트 복원(`save.rs:201,268`, `checkpoint.rs:56-63`) | 보관소 전체를 바꾼다 | 대기 작업을 먼저 합류시키거나 버린다 |

- 월드 해시(`world/mod.rs:531-547`)는 컴포넌트만 돈다. 통계 구역은 들어가지 않는다 〔코드〕. 턴별 상태 다이제스트 도구가 통계 구역을 포함하면 거기도 합류 지점이다 〔미확인〕.
- 체크포인트와의 관계: 분기 마감(`finish:stats`, `stats/aggregate.rs:991`) 바로 다음 턴의 `begin:open_quarter`가 `save_section`을 부른다. 6단계 전에는 다음 턴 시작에서 바로 합류하므로 이득이 거의 없다. 계획서의 "6단계 먼저"가 맞다.
- 6단계 뒤에는 압축 1회(약 2.2초 〔추정: 8.95초 ÷ 4회〕)가 다음 개시 턴의 일과 겹쳐 돈다.
- 복원은 보관소를 체크포인트 바이트에서 다시 읽는다. 6단계가 "보관 기간은 복원 때 그대로 둔다"로 바뀌면 대기 중 항목도 그대로 남는다. 이 경우를 6단계 검증 목록에 넣어야 한다.
- 작업자가 죽으면 `join`에서 오류가 난다. 그때 같은 입력으로 직렬 압축을 다시 하면 결과가 같다(압축은 결정적이다).

## 4. 결정론 위험

| 위험 | 엔진의 현재 상태 | 닿는 후보 |
|---|---|---|
| 해시 맵 순회 순서 | `IntMap`·`IntSet`·`TypeMap`은 "조회만, 순회 안 함" 규약이다(`type_map.rs:1-3,46-50`). 선언은 `production/lines.rs:146,177,180`, `production/upkeep.rs:26`, `agents/facilities.rs:98`, `agents/groups.rs:240-242`, `agents/policy_system.rs:181`, `contract_system.rs:140,280,284`, `world/nodes.rs:35`, `world/mod.rs:52`, `events.rs:36`. 결과로 가는 순회는 찾지 못했다. `refused.iter()`는 정렬 뒤 테스트 값으로만 쓴다(`contract_system.rs:202-203`) | P3은 `contracted`·`refused`·`plans`를 조회만 한다. 후보 목록을 맵 순회로 만들면 안 된다 |
| 로트 순번 `next_sequence` | `economy/markets/lots.rs:742` | P4 판매의 적용 단계(도매 수락, 진열대 변경). 평가 단계는 할당하지 않는다 〔추정〕 |
| 계약 번호 `next_contract_id` | `remote_sale.rs:289-296`, 서명의 `table.add`(`contract_system.rs:397-405`) | P4 판매 적용, P3 적용 |
| 주문 번호 `next_id` | `agents/orders.rs:79` | 후보 루프에 없음 |
| 장부 추가 순서 | `world.journal` | P3 적용(보증금), P4 판매 적용. P1과 고용 큐는 쓰지 않는다. P2는 복사본만 본다 |
| 이벤트 발행 순서 | `events.rs:67` | P3 적용(`contract_system.rs:425`). 고용 큐와 P1에는 없다. P4 판매 적용 내부는 미확인 |
| 환전 예산 소진 | `world.exchange_budget`(`world/mod.rs:56`), `ExchangeBudget::take`(`settlement/exchange.rs:30-45`) | P3 적용(`payment.rs:158`). 평가는 `available_in_world`로 읽기만 한다(`payment.rs:118`, `settlement.rs:276`) |
| 난수 | 키 기반 무상태 `DetRandom::for_key(seed, turn, stream, entity, salt)`(`context.rs:121-122`). 공유되는 난수 상태를 찾지 못했다 | P3 `may_carry`(순수). P1·P4 평가에는 없다 |
| 부동소수점 | 계산은 고정소수점이다. `f64`는 `probe` 시계뿐이다 | 없음 |
| 계측 | `sample`, 타이머 합 | 전부. 결과에는 들어가지 않는다 |
| 작업자 수에 따른 분할 | 새로 생기는 위험 | 전부. 결과 칸을 원래 순번으로 고정하고, "먼저 끝난 것" 방식의 선택을 쓰지 않는다 |

## 5. 그 밖의 평상 턴 시스템

- **가격(`economy/pricing/reprice.rs:205-228`).** 3패스다. `serve_own`(`:232-268`)은 시장별 루프다. 자기 셀의 수요·대기 수량·진열대를 바꾼다. 가계 현금은 `household_account_node`(`world/mod.rs:355-361`)의 지불 계정에서 빠진다. 지불 계정을 여러 시장이 같이 쓸 수 있다. `consumption_sales`는 시장 순서로 쌓인다(`reprice.rs:156`). 외화 소유 로트는 `reserve_fill`로 공유 환전 예산을 쓴다(`:147-149`). 그래서 시장별 독립은 "지불 계정이 겹치지 않고 외화 로트가 없는 시장"에서만 성립한다. 평가와 적용이 한 함수에 섞여 있어 나누기 어렵다. `buy_up_chain`은 상위 시장을 공유하므로 순차다. 병렬보다 4단계의 지연 순회가 먼저다.
- **생산(`agents/production/mod.rs:153-247`, `job.rs:225-236`).** 시설 순서 루프다. 시장, 시설·그룹·상인·가계 현금, 화물, 장부를 통째로 꺼내 `&mut`로 쓴다(`mod.rs:157-173`). 시설들은 같은 시장 셀의 투입물을 놓고 순서대로 경쟁한다. 시설끼리 독립이 아니다. `build_lines`는 순수 구성이라 따로 재 볼 만하다.
- **임금(`agents/labor_market.rs:82-150`).** 행마다 초과 현금을 계산하는 부분은 읽기 전용이고 독립이다. 그러나 `transfer`가 현금과 장부를 바꾸고, 국가별 묶음 지급이 뒤따른다. 무거운 부분은 `fund_group_cash`의 전체 스캔(`intermediation/hiring.rs:59-95`)이다. 병렬보다 4단계의 고용주 색인이 먼저다.
- **운영 체납(`agents/intermediation/arrears.rs:134-171`).** 부채를 발생 턴 순으로 정렬해 차례로 지급한다. 지급마다 현금, 장부, 환전(`Conversion`)을 바꾼다. 같은 채무자의 부채가 여러 개면 앞의 지급이 뒤의 잔액을 정한다. 독립이 아니다. 4단계 색인 대상이다.
- 넷 모두 "평가는 가볍고 적용이 무겁다". P 단계 후보로 올리지 않는다. 4단계가 끝난 뒤 남은 시간을 다시 잰다.

## 6. 위험을 늘리지 않는 스레드 방식

| 항목 | `std::thread::scope` | `rayon` |
|---|---|---|
| 의존성 | 없음 | 새 의존성(소유자 승인 필요). `rayon-core`, `crossbeam` 계열이 따라온다 |
| 순서 보장 | 직접 만든다. 결과를 순번 칸에 쓴다 | 색인 있는 `collect`는 순서를 지킨다. `reduce`, `find_any`, `fold`는 분할이 비결정적이다 |
| 부하 균형 | 원자적 카운터로 "다음 단위"를 가져가게 직접 만든다(수십 줄) | 작업 훔치기가 내장돼 있다 |
| 스레드 생성 | 구간마다 만든다. 패스가 수백 ms 이상이면 무시할 만하다 〔추정: Windows에서 측정 필요〕 | 풀을 계속 쓴다 |
| 작업자별 임시 상태 | 스레드 시작 때 만들어 클로저가 가진다 | `map_init` 등을 쓴다 |
| 작업자 수 제어 | 인자로 넘긴다 | 전역 풀 설정 또는 전용 풀 |

- 권장: `std::thread::scope`로 시작한다. 도우미 하나를 둔다. `par_map_ordered(workers, items, make_scratch, f) -> Vec<R>`. 병렬 구간은 패스당 1~2개뿐이라 풀이 꼭 필요하지 않다. P1의 평상 턴 구간이 너무 짧게 측정되면 그때 상주 작업자 또는 `rayon`을 소유자에게 올린다.
- **작업자 1명도 같은 경로.** 도우미는 `workers == 1`일 때 스레드를 만들지 않고 호출 스레드에서 같은 `f`, 같은 묶음 규칙, 같은 수집·적용 코드를 돈다. "병렬 전용 코드"와 "직렬 전용 코드"를 따로 두지 않는다. 옛 직렬 구현은 `testing` 기능의 섀도 검사로만 남긴다(8.1절).
- 묶음 경계는 작업자 수가 아니라 입력 순번으로만 정한다. P3과 P4 판매처럼 묶음 크기가 평가 횟수를 바꾸는 곳도 최종 결과는 묶음 크기와 무관해야 한다.
- 작업자가 패닉하면 `scope`가 전파한다. 적용은 모든 작업자가 끝난 뒤에만 시작하므로 부분 반영이 없다.
- **게임용 전용 시뮬레이션 스레드.** 화면 스레드가 멈추지 않도록 `Simulation`을 전용 스레드에 두고 명령과 뷰를 채널로 주고받는다. 평가 작업자는 그 스레드가 `scope`로 만든다. 작업자 수는 `available_parallelism()`에서 화면용 1개를 뺀 값으로 하고 8로 상한을 둔다. 설정으로 바꿀 수 있게 한다. `Simulation` 전체가 `Send`인지는 확인하지 못했다(9절).

## 7. 측정해야 할 것 (계획 담당이 나중에 실행)

새 카운터는 `probe.rs`의 `Counter` 목록에 넣는다. 히스토그램은 구간별 카운터 5개로 만든다(10µs 미만, 100µs 미만, 1ms 미만, 10ms 미만, 그 이상).

| 대상 | 이미 있는 것 | 추가할 것 | 답하려는 질문 |
|---|---|---|---|
| P1 | `merchants/wholesale_bids`, `wholesale_bids/retail_queue`, `wholesale_bids/schedule` | `WholesaleBidNodes`, `WholesaleBidCells`, `RetailQueueDescendants`(하위 노드 수 합), 노드별 시간 히스토그램, 가장 무거운 노드 1개의 시간 | 단위 크기 분포. 가장 무거운 노드가 패스의 몇 %인가(8코어 이득의 상한) |
| P3 | `contracts/gap_scan`, `replan`, `sign`, `signing_calendar_rebuild`, `signing_bookkeeping`, `gap_pair_plan`, `carriage_sides` | `SignRounds`, `PairPlansEvaluated`, `PairPlansNone`, `PairsStaticCandidates`(정적 조건 통과 수), `PairsPrunedByBest`(가지치기된 수), 쌍별 시간 히스토그램 | 라운드당 평가 수. 가지치기 비율(추측 평가의 낭비). `gap_scan` 안의 평가 시간 비중 |
| P4 고용 | `lot_loop/stage`, `plan_direct`, `unstage`, `record_compared_load`, `opening_hire`, `plan_direct/*` | `PlanDirectAssignedSkips`(`quotes.rs:800`이 건너뛴 횟수), `HireLotsWithChoice`, `HireAssignedRows`, 로트별 시간 히스토그램, (출발지, 상품)별 로트 수 분포 | 평가 대 적용 비중(지금 85%). 새 방식의 추가 일 = 건너뛴 횟수 × `compare_direct` 평균 시간 |
| P4 판매 | `facility_remote_sale/best_sale`, `sell`, `non_direct`, `direct` | `SaleLots`, `SaleLotsSold`, 방법별 성공 수(직송, 외부, 대리, 도매), 성공 사이의 연속 실패 길이 히스토그램, 같은 (출발지)·같은 행에서 연속 성공한 수 | 충돌률. 묶음 크기별 기대 재평가 수. 이득이 0인지 아닌지 |
| P2 | `quarter_close/archive_serialise`, `archive_compress` | `ArchiveRawBytes`, `ArchiveCompressedBytes`, 구현 뒤 `archive_join_wait` 타이머 | 압축이 다음 턴과 겹칠 수 있는 시간. 합류 대기 |
| 공통 | 시스템별 타이머 | 병렬 구간마다 벽시계 행과 작업자 합계 행, 작업자 수 1·2·4·8별 시간, 스레드 생성 시간, 최대 메모리 | 실제 배율과 Amdahl 예측의 차이. 4코어 값 |

- 충돌률과 가지치기 비율은 직렬 실행에서 카운터만으로 잴 수 있다. 병렬 구현 전에 얻는다.
- 측정은 1~3단계 뒤에 한 번 더 한다. 직렬 최적화가 평가 시간을 줄이면 병렬 비중이 달라진다.

## 8. 권고 순위

| 순위 | 단계 | 난이도 | 선행 조건 | 이유 |
|---:|---|---|---|---|
| 0 | 공유 기반: `Sync` 경계 4곳, `probe` 작업자 싱크, `par_map_ordered` 도우미 | 낮음~중간 | `cargo check` 1회로 실패 목록 확정 | 모든 P 단계의 전제다. 결과를 바꾸지 않는다 |
| 1 | P1 도매 입찰 | 낮음 | 순위 0, 3단계(공유 가능한 불변 색인으로 구현) | 충돌이 없다. 오버레이가 없다. 적용이 맵 삽입뿐이다. 병렬 도구의 첫 검증 대상으로 적당하다 |
| 2 | P2 장부 압축 | 낮음 | 6단계. 순위 0과 무관 | 월드 공유가 필요 없다. 합류 지점이 적다. 6단계 전에는 이득이 없다 |
| 3 | P4 고용 큐 | 중간~높음 | 순위 0, 1단계, 화물 뷰(오버레이), `CarriageQuoteInputs` 분리 | 남는 시간이 가장 크다. 로트 사이 의존이 `assigned`뿐이라 재계산이 없다. 일의 대부분은 오버레이와 캐시 분리다 |
| 4 | P3 계약 서명 | 중간~높음 | 순위 0, 5단계 | 이득이 작다(2.0~2.6초 〔계획서 추정〕). 가지치기 재현이 까다롭다. 측정에서 가지치기 비율이 낮을 때만 한다 |
| 5 | P4 원격 판매 | 높음 | 순위 3, 판매 성공률 측정 | 성공할 때마다 뒤 결과가 무효다. 성공률이 높으면 하지 않는다 |

- 계획서 6.2절의 P4는 "고용 큐(P4a)"와 "원격 판매(P4b)"로 나누는 것이 맞다. 위험과 이득이 서로 다르다.
- 계획서 6.2절의 P1 설명 "상품별 병렬"은 "노드별 병렬"로 고친다.

## 9. 읽기만으로는 알 수 없었던 것

1. 컴포넌트 34개와 서비스 약 20종이 모두 자동으로 `Sync`인지. 검색으로는 반례가 없으나 컴파일하지 않았다.
2. `Simulation` 전체가 `Send`인지(`TurnPipeline`, `ScenarioRun`, `preview::Scratch` 포함, `simulation.rs:24-31`). `Module` 트레이트에는 `Send` 경계가 없다(`module.rs:9`).
3. `unstage`가 화물 표의 행 순서를 정확히 되돌리는지. 계획서 4.1절에서도 미확인이다. 오버레이 설계의 기준이 된다.
4. `CarriageQuoteInputs`의 지연 캐시(`cargo`, `capacities`)가 가상 적재 보유자를 키로 담는 경우가 있는지. 있다면 로트마다 무효화해야 한다.
5. 고용 큐에서 "행별 최선으로 접기 = 원래 접기"가 모든 분기에서 성립하는지. 구조상 맞아 보이나 섀도 검사로 확인해야 한다.
6. `sign`의 재계획이 캐시된 계획과 항상 같은지.
7. 패스당 실제 단위 수: 딜러가 있는 노드 수, 라운드당 `plan_pair` 수, 원격 판매 성공률, 로트의 (출발지, 상품) 분포.
8. `accept_facility_wholesale`가 `false`를 돌려줄 때와 `sell_choice`의 다른 실패 경로에서 월드가 전혀 바뀌지 않는지. 원격 판매 적용 내부의 이벤트 발행 여부.
9. 턴별 상태 다이제스트 도구가 통계 구역(보관 기간 바이트)을 포함하는지.
10. Windows에서 스코프 스레드 7개를 만드는 비용, 그리고 메모리 대역폭 때문에 8코어 배율이 얼마나 깎이는지.
11. 가격 패스에서 지불 계정을 여러 시장이 실제로 같이 쓰는 빈도(`household_core`가 비어 있지 않은 경우).
12. `agents.labor`의 7.31초가 `pay_wages`와 고용주 급여 중 어디에 얼마나 있는지.
