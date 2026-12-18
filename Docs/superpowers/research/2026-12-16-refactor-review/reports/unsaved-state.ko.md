# 저장하지 않는 값 검토표

범위는 기본 모듈을 사용하고 명령을 넣기 전의 완료된 턴 경계다. LOD 1과 2만 다룬다. 모드 0은 분기 첫 주에 begin_turn이 이전 상세도를 먼저 읽고 불러오기는 현재 위치를 기준으로 재평가할 수 있어 잠재적인 저장 문제로 남는다. 이번 검증으로 모드 0의 결함 여부를 확정할 수 없다.

경로 기준은 engine/fes-sim/src다. Simulation.data_hash는 헤더에 저장한다(simulation.rs:93-101). WorldState의 통계 필드는 stats/save.rs:57-120,257-272에서 저장·복원하며 아래에는 예외를 표시했다. 컨테이너의 derived는 등록 구조를 의미한다. 내부 항목은 각 표에서 따로 판정한다. 사용자 정의 이벤트 구독은 양쪽에 똑같이 등록해야 한다.

비교 시점은 실제 쓰기 이후다. DefenseSystem의 paid, value, carry는 구매 주에만 초기화한다(agents/defense.rs:77-83,141-145). MerchantSystem.scratch.rows는 수집 시 비운 뒤 재구성한다(agents/merchants/job.rs:435-459). 검사 전용 collected_at으로 마지막 수집 턴을 확인한다. 채권 제안은 갱신해서 비교한 뒤 양쪽의 원래 캐시를 복원한다.

| 값 | 마지막 작성 | 다음 참조 | 판정 | 근거 |
|---|---|---|---|---|
| `Simulation.ctx` | 빌더 생성 | 턴 진행 | derived | simulation.rs:32-51, context.rs:61-84 |
| `Simulation.pipeline` | 모듈 등록 | 순서대로 실행 | derived | pipeline.rs:31-50,69-85,186-197 |
| `TurnPipeline.systems[].id` | 모듈 등록 | 순서대로 실행 | derived | pipeline.rs:31-50,69-85,186-197 |
| `TurnPipeline.systems[].phase` | 모듈 등록 | 순서대로 실행 | derived | pipeline.rs:31-50,69-85,186-197 |
| `TurnPipeline.systems[].order` | 모듈 등록 | 순서대로 실행 | derived | pipeline.rs:31-50,69-85,186-197 |
| `Simulation.scenario` | 도착 시에만 생성 | 진행 가능 여부 확인 | empty | builder.rs:279-284, simulation.rs:44-49,135-141 |
| `SimContext.world` | 컨텍스트 생성 | 턴 시작 | derived | context.rs:61-85, pipeline.rs:203-231 |
| `SimContext.services` | 컨텍스트 생성 | 턴 시작 | derived | context.rs:61-85, pipeline.rs:203-231 |
| `SimContext.events.handlers` | 모듈 구독 | 이벤트 전달 | derived | events.rs:52-64,126-143 |
| `SimContext.events.pending` | 턴 말 비움 | 단계별 전달 | empty | pipeline.rs:270-275, events.rs:100-111 |
| `SimContext.events.turn_log` | 턴 시작 초기화 | 턴 보고서 | rebuilt | events.rs:86-89, simulation.rs:49-56 |
| `SimContext.commands.queue` | 명령 단계 비움 | 명령 단계 처리 | empty | commands/mod.rs:79-89,102-105,129-143 |
| `SimContext.commands.applied` | 명령 단계 초기화 | 적용 내역 조회 | rebuilt | commands/mod.rs:97-109 |
| `SimContext.schedule.cadence[].period` | 생성 시 설정 | 실행 주기 판단 | derived | schedule.rs:13-30,42-54 |
| `SimContext.schedule.cadence[].offset` | 생성 시 설정 | 실행 주기 판단 | derived | schedule.rs:13-30,42-54 |
| `WorldState.components` | 모듈 등록 | 구성 요소 조회 | derived | world/mod.rs:373-400,423-450 |
| `WorldState.by_type` | 모듈 등록 | 구성 요소 조회 | derived | world/mod.rs:373-400,423-450 |
| `WorldState.by_key` | 모듈 등록 | 구성 요소 조회 | derived | world/mod.rs:373-400,423-450 |
| `WorldState.household_core` | 지도 등록 | 계정 위치 조회 | derived | world/mod.rs:352-370,560-590 |
| `WorldState.nation_start` | 지도 등록 | 계정 위치 조회 | derived | world/mod.rs:352-370,560-590 |
| `WorldState.continent_start` | 지도 등록 | 계정 위치 조회 | derived | world/mod.rs:352-370,560-590 |
| `WorldState.international_bank` | 지도 등록 | 계정 위치 조회 | derived | world/mod.rs:352-370,560-590 |
| `WorldState.exchange_budget.turn` | 첫 정산 | 해당 턴인지 먼저 확인 | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.free` | 첫 정산 | 해당 턴인지 먼저 확인 | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.held[].source` | 첫 정산 | 해당 턴인지 먼저 확인 | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.held[].destination` | 첫 정산 | 해당 턴인지 먼저 확인 | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.exchange_budget.held[].amount` | 첫 정산 | 해당 턴인지 먼저 확인 | rebuilt | economy/settlement/exchange.rs:28-46,57-92, pipeline.rs:251-270 |
| `WorldState.contract_cash[].node` | 도착 후 계약 | 잔액 조회 | empty | stats/journal.rs:674-697, stats/account.rs:221, builder.rs:282 |
| `WorldState.contract_cash[].amount` | 도착 후 계약 | 잔액 조회 | empty | stats/journal.rs:674-697, stats/account.rs:221, builder.rs:282 |
| `WorldState.opening_reserve` | 준비 기간 전 | 잔액과 구매 | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Hold.buyer` | 준비 기간 전 | 잔액과 구매 | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Hold.currency` | 준비 기간 전 | 잔액과 구매 | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Hold.coins` | 준비 기간 전 | 잔액과 구매 | carry | builder.rs:264-269, scenario/rules.rs:91-151,170-185 |
| `WorldState.opening_reserve.Bid.buyer` | 도착 후 보호 구매 | 보호 매수 | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.sponsor` | 도착 후 보호 구매 | 보호 매수 | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.continent` | 도착 후 보호 구매 | 보호 매수 | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.base_price` | 도착 후 보호 구매 | 보호 매수 | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.floor` | 도착 후 보호 구매 | 보호 매수 | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.opening_reserve.Bid.quantity` | 도착 후 보호 구매 | 보호 매수 | empty | scenario/rules.rs:68-86,223-254 |
| `WorldState.journal.external_inventory_costs[].basis.tax.group` | 판매 기록 | 장부 가치만 보고 | unread | stats/save/intermediation.rs:166-179, stats/inventory.rs:20-43 |
| `WorldState.journal.external_inventory_costs[].basis.tax.raw` | 판매 기록 | 장부 가치만 보고 | unread | stats/save/intermediation.rs:166-179, stats/inventory.rs:20-43 |
| `WorldState.journal.player_consignments[].market` | 턴 말 비움 | 이벤트 전달 | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].good` | 턴 말 비움 | 이벤트 전달 | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].filled` | 턴 말 비움 | 이벤트 전달 | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].proceeds` | 턴 말 비움 | 이벤트 전달 | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].operator_fee` | 턴 말 비움 | 이벤트 전달 | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].continent` | 턴 말 비움 | 이벤트 전달 | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `WorldState.journal.player_consignments[].turn` | 턴 말 비움 | 이벤트 전달 | empty | stats/journal.rs:604, pipeline.rs:240-244 |
| `Simulation.preview_scratch.sold_owned` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.deposited_owned` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.stock` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.supply` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.demand` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.cash` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.saved_year` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.cells` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.custody` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pending_intake.units` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pending_intake.sequences` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.foreign_sales` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.next_sequence` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pledges` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.pledges_by_cell` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |
| `Simulation.preview_scratch.lots.reservations` | 미리보기 전 덮어쓰기 | 미리보기 복원에만 사용 | unread | preview.rs:69-77,88-117,159-175, economy/markets/lots.rs:161-171 |

## 서비스

경로 기준은 `engine/fes-sim/src`다. 동일한 정의와 빌더 설정을 사용한다. 첫 독자는 해당 경로가 실행될 때의 진입점이다. `begin_turn`은 모든 단계보다 앞선다(pipeline.rs:195-224). 불변 정의, 계정 ID, 금액은 입력값으로 취급한다. 서비스 등록은 world/mod.rs:592-599, economy/mod.rs:98-100, agents/mod.rs:165-219, builder.rs:184,198,257과 아래의 지연 등록을 포함한다.

- LOD 1·2는 상수다. 모드 0은 위치에 따라 달라진다. 분기 시작 견적이 Lod 단계 전 값을 읽어 로드 직후 재평가와 달라질 수 있는 잠재적 결함으로 범위에서 제외한다.
- Environment의 사건 변경 후 배율을 합산한다(economy/world_events.rs:37-67). 이후 스크립트 변경은 도착 전에는 없다(scenario/script.rs:507). 통행료는 저장된 정책과 기준 요율로 복원한다.
- 시나리오는 사전 역사가 있으면 로드 때 규칙을 등록하지 않는다. 전체 옵션을 보존한다. 첫 거래의 대기 상태와 강제 습격도 포함한다. Free에서는 규칙이 없다.
- 채권 제안은 양쪽에서 명시적으로 갱신한다. 그룹 배열 뒤의 0은 여분 공간이다(agents/bond_desk.rs:34-37). 분기 요청은 인출한 뒤 내부 계획만 변경한다. 빈 서비스와 미등록 상태는 동일하게 처리한다. 결과 카운터는 제외한다.

| 값 | 마지막 기록 단계 | 다음 첫 독자 | 판정 | 근거 |
|---|---|---|---|---|
| `Services.database` | 생성 또는 로드 | begin_turn 시설 견적 | derived | builder.rs:178, agents/facilities/remote_sale/opening.rs:525 |
| `Services.map` | 생성 또는 로드 | 매주 읽지 않음, 도로 복원 때 사용 | derived | builder.rs:178, agents/start/history.rs:105-129 |
| `Services.extras` | 모듈 등록 및 지연 삽입 | begin_turn 계약 분기 | derived | context.rs:17-45, pipeline.rs:202 |
| `ContractsRemoved` | 빌더 설정 | begin_turn 계약 분기 | derived | builder.rs:196-198, pipeline.rs:202 |
| `OpeningAssigned` | 사전 역사 시작 전 초기 배정 | 턴 중 미사용, 초기 배정 중복 방지 | unread | builder.rs:164, agents/seeding/opening.rs:27-101 |
| `CurrencyModelService.0` | 생성 또는 로드 | Finance 통화 | derived | economy/mod.rs:100, economy/currency_system.rs:71 |
| `LodPolicyService.0` | 생성 또는 로드 | Lod 평가 | derived | agents/mod.rs:219, agents/lod_system.rs:71-77 |
| `LodState.detail` | Lod 및 로드 | 분기 시작 운송 견적 | rebuilt | agents/lod_system.rs:33-40,96-103, agents/intermediation/carriage/quote.rs:61 |
| `MarketFlows.category_count` | 생성 또는 로드 | Environment 합산 또는 앞선 견적 | derived | economy/mod.rs:93, economy/modifier_fold.rs:41, agents/facilities/remote_sale/opening.rs:527 |
| `MarketFlows.multipliers` | Environment/LATE 및 로드 | begin_turn 시설 견적 | rebuilt | economy/modifier_fold.rs:40-71, agents/facilities/remote_sale/opening.rs:527 |
| `NodeTable.level` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.parent` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.continent` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.core` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.core_strength` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.child_start` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.child_count` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.children` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.tag_mask` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.level_start` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.level_count` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.absorbed` | 생성 또는 로드 | begin_turn에서 필요에 따라 노드 조회 | derived | world/mod.rs:564-568, world/nodes.rs:40-140, agents/facilities/remote_sale/opening.rs:162-193 |
| `NodeTable.keys` | 생성 또는 로드 | 키 또는 이름 조회 시 | derived | world/nodes.rs:75-110,319 |
| `NodeTable.names` | 생성 또는 로드 | 키 또는 이름 조회 시 | derived | world/nodes.rs:75-110,319 |
| `NodeTable.index_by_key` | 생성 또는 로드 | 키 또는 이름 조회 시 | derived | world/nodes.rs:75-110,319 |
| `RouteTable.from` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.to` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.travel_turns` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.cost_per_unit` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.base_fee` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.terrain` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.out_start` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.out_count` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RouteTable.route_index` | 지도와 저장된 도로 이력 | 분기 시작 경로 및 운송 견적 | derived | world/mod.rs:569, agents/start/history.rs:105-129, agents/intermediation/carriage/quote.rs:620 |
| `RoadDistances.start` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.entries` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.entries[].0` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.entries[].1` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node[].0` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node[].1` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.by_node[].2` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.costs` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `RoadDistances.max_turns` | 지도와 저장된 도로 이력 | 분기 시작 도달 범위 조회 | derived | world/road_distance.rs:41-88, agents/start/history.rs:105-129, agents/facilities/remote_sale/opening.rs:264 |
| `NodeSpecialties.start` | 생성 또는 로드 | 분기 시작 통행료 | derived | world/extras.rs:40-67, agents/intermediation/carriage/quote.rs:622 |
| `NodeSpecialties.count` | 생성 또는 로드 | 분기 시작 통행료 | derived | world/extras.rs:40-67, agents/intermediation/carriage/quote.rs:622 |
| `NodeSpecialties.base_good` | 생성 또는 로드 | 분기 시작 통행료 | derived | world/extras.rs:40-67, agents/intermediation/carriage/quote.rs:622 |
| `NodeTolls.tariff` | Finance 정책 변경 및 로드 | 분기 시작 통행료 | rebuilt | agents/policy_system.rs:75-84,106-107,492-494, agents/intermediation/carriage/quote.rs:621 |
| `NodeTolls.specialty_surcharge` | Finance 정책 변경 및 로드 | 분기 시작 통행료 | rebuilt | agents/policy_system.rs:75-84,106-107,492-494, agents/intermediation/carriage/quote.rs:621 |
| `NodeTolls.base_tariff` | 생성 또는 로드 | Finance 재조정 또는 로드 | derived | world/extras.rs:86-145 |
| `NodeTolls.base_surcharge` | 생성 또는 로드 | Finance 재조정 또는 로드 | derived | world/extras.rs:86-145 |
| `NodeBanks.international_bank` | 생성 또는 로드 | 은행 조회 시 | derived | world/extras.rs:159-185,225-230, world/mod.rs:583 |
| `RouteHazards.base_danger` | 생성 또는 로드 | 분기 시작 운송 위험 | derived | world/extras.rs:243, agents/intermediation/carriage/quote.rs:700, commands/travel.rs:121 |
| `NodePorts.is_port` | 생성 또는 로드 | 항구 명령 또는 Finance 사업 | derived | world/extras.rs:283-307, commands/support.rs:145, agents/state_projects.rs:79 |
| `MoneyTotals.nation_cash` | Finance 분기 말 | 재계산 직후 record | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.nation_reserve` | Finance 분기 말 | 재계산 직후 record | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.nation_deposits` | Finance 분기 말 | 재계산 직후 record | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.continent_total` | Finance 분기 말 | 재계산 직후 record | rebuilt | agents/finance_system.rs:152-161 |
| `MoneyTotals.continent_loose` | Finance 분기 말 | 재계산 직후 record | rebuilt | agents/finance_system.rs:152-161 |
| `BondOffers.turn` | Finance 무효화 또는 첫 요청 | offers_of 턴 검사; 명령 미리보기는 끝난 뒤 캐시 전체를 원래대로 되돌림 (simulation.rs `preview`, preview.rs `preview_queued`) | rebuilt | agents/credit_system.rs:97,122, agents/bond_desk.rs:19-28 |
| `BondOffers.houses` | 첫 요청 후 배분 | offers_of 이후 채권 배분 | rebuilt | agents/bond_desk.rs:28-75,140-166,258-274,312-360 |
| `BondOffers.groups` | 첫 요청 후 배분 | offers_of 이후 채권 배분 | rebuilt | agents/bond_desk.rs:28-75,140-166,258-274,312-360 |
| `BondOffers.nations` | 첫 요청 후 배분 | offers_of 이후 채권 배분 | rebuilt | agents/bond_desk.rs:28-75,140-166,258-274,312-360 |
| `CreditStats.bills_sold` | 생성 또는 로드 | 누계 또는 미리보기 복사만 | unread | agents/mod.rs:173, preview.rs:133 |
| `CreditStats.bills_sold_face` | 생성 또는 로드 | 누계 또는 미리보기 복사만 | unread | agents/mod.rs:173, preview.rs:133 |
| `CreditStats.shares_listed` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit_system.rs:386, preview.rs:133 |
| `CreditStats.bills_issued` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit/secured.rs:272, preview.rs:133 |
| `CreditStats.bills_discounted` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit/secured.rs:273, preview.rs:133 |
| `CreditStats.bills_paid` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit/secured.rs:308, preview.rs:133 |
| `CreditStats.bills_lost` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit/secured.rs:532, preview.rs:133 |
| `CreditStats.state_raised` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit_system.rs:436, preview.rs:133 |
| `CreditStats.company_raised` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit_system.rs:357, agents/investment.rs:171, preview.rs:133 |
| `CreditStats.groups_topped_up` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit_system.rs:329, preview.rs:133 |
| `CreditStats.bonds_paid` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit_system.rs:197, preview.rs:133 |
| `CreditStats.bonds_lost` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit_system.rs:227, preview.rs:133 |
| `CreditStats.defaults` | 신용 거래 또는 Finance | 누계 또는 미리보기 복사만 | unread | agents/credit_system.rs:238, preview.rs:133 |
| `MerchantTripStats.trips` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.guarded` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.insured` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.encounters` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.loss_sales` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.loss_amount` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.carried_on` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.forced_sales` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.sold` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_goods` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_fees` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_tolls` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_guards` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_cover` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_upkeep` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_stolen` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.cover_refunds` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_discount` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_hedge` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.hedge_paid` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.forced_trips` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/system.rs:365-387, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.lost_with_groups` | Agents 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchants/bankrupt.rs:98, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_wages` | Finance 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/labor_market.rs:59,136, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_tax` | Finance 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/income_tax.rs:167,225, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_fees_to_associations` | Finance 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/merchant_membership.rs:82, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_loans` | Finance 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/bank_system.rs:137, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `MerchantTripStats.spent_vehicles` | Finance 집계 | 분기 시작 롤백 복사 또는 누계만 | unread | agents/order_system.rs:98, agents/intermediation/hiring/lifecycle.rs:307,331 |
| `ScenarioRules` | 사전 역사 종료 후 시나리오 설정 | 분기 시작 운송 위험 또는 시나리오 판정 | carry | builder.rs:181-184,255-257, agents/intermediation/carriage/quote.rs:705, scenario/rules.rs:273 |
| `ScenarioRules.active` | 사전 역사 종료 후 시나리오 설정 | 분기 시작 운송 위험 또는 시나리오 판정 | carry | builder.rs:181-184,255-257, agents/intermediation/carriage/quote.rs:705, scenario/rules.rs:273 |
| `ScenarioRules.encounters_off` | 사전 역사 종료 후 시나리오 설정 | 분기 시작 운송 위험 또는 시나리오 판정 | carry | builder.rs:181-184,255-257, agents/intermediation/carriage/quote.rs:705, scenario/rules.rs:273 |
| `ScenarioRules.random_events_off` | 사전 역사 종료 후 시나리오 설정 | Environment 사건 | carry | scenario/rules.rs:53-61, economy/world_events.rs:42 |
| `ScenarioRules.licences_anywhere` | 사전 역사 종료 후 시나리오 설정 | 면허 명령 | carry | scenario/rules.rs:53-61, commands/licenses.rs:121 |
| `ScenarioRules.pending_raids` | 초기화 또는 습격 스크립트 | 이동 명령 | carry | scenario/rules.rs:58, scenario/script.rs:482-483, commands/travel.rs:556-557 |
| `ScenarioRules.pending_raids[].0` | 초기화 또는 습격 스크립트 | 이동 명령 | carry | scenario/rules.rs:58, scenario/script.rs:482-483, commands/travel.rs:556-557 |
| `ScenarioRules.pending_raids[].1` | 초기화 또는 습격 스크립트 | 이동 명령 | carry | scenario/rules.rs:58, scenario/script.rs:482-483, commands/travel.rs:556-557 |
| `ScenarioRules.opening` | 도착 또는 첫 거래 | 첫 입찰 또는 매입 | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.opening.Bought.good` | 도착 또는 첫 거래 | 첫 입찰 또는 매입 | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.opening.Bought.price` | 도착 또는 첫 거래 | 첫 입찰 또는 매입 | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.opening.Bought.quantity` | 도착 또는 첫 거래 | 첫 입찰 또는 매입 | carry | builder.rs:281, scenario/rules.rs:156,235-258 |
| `ScenarioRules.stored_delivery` | 초기화 또는 첫 인도 | 인도 중복 검사 또는 미리보기 복사 | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.market` | 초기화 또는 첫 인도 | 인도 중복 검사 또는 미리보기 복사 | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.buyer` | 초기화 또는 첫 인도 | 인도 중복 검사 또는 미리보기 복사 | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.good` | 초기화 또는 첫 인도 | 인도 중복 검사 또는 미리보기 복사 | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `ScenarioRules.stored_delivery.units` | 초기화 또는 첫 인도 | 인도 중복 검사 또는 미리보기 복사 | carry | scenario/rules.rs:60, scenario/mod.rs:47-54, preview.rs:135 |
| `OpeningRequests.hires` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].employer` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].row` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].departure` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].available_again` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].trip_cost` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.shipper` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.source_holder` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.origin` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.destination` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.intake` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.intake.FacilityInput` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.intake.FacilityWarehouse` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.good` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.units` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.unit_value` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].load.latest_deadline` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.shipper` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.source_holder` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.origin` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.destination` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.intake` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.intake.FacilityInput` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.intake.FacilityWarehouse` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.good` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.units` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.unit_value` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load.latest_deadline` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.load` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.mode` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.issued` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.currency` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.deadline` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.shipper` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.carrier` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.row` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.source_holder` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.destination` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.intake` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.intake.FacilityInput` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.intake.FacilityWarehouse` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.good` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.units` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.unit_price` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.freight` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.allowance_permille` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.replacement_weeks` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.weekly_penalty_permille` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.agency_penalty_permille` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.deadline_margin` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.hires[].loads[].outside.order.risk.agency_weeks` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:136,149, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.releases` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:155, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].turn` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].row` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].formation` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].formation.SelfBuyout.working_cash` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips[].row` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips[].travel_weeks` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.trips[].route_cost` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.rate_permille` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.loss_risk` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.revenue` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.purchase_cost` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.operating_costs` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.purchase_borrowing` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.trading_company.economics.incremental_interest` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.rate_permille` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.loss_risk` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.revenue` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.purchase_cost` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.operating_costs` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.purchase_borrowing` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.roles[].forecasts.carrier.base.economics.incremental_interest` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:67, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits[].turn` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits[].row` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.company_exits[].receiver` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/succession.rs:85, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.used_loads` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.used_loads[].0` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.used_loads[].1` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.shipper_cash` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.purchases` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.role_reservations.sales` | 분기 시작 전 대기열 또는 내부 계획 | open_quarter 인출 또는 기본값 | empty | agents/intermediation/hiring/lifecycle.rs:288, agents/intermediation/hiring/lifecycle.rs:193-210 |
| `OpeningRequests.outcome` | 분기 시작 | opening_employment 진단 전용 | unread | agents/intermediation/hiring/lifecycle.rs:160-163,263-267 |
| `OpeningRequests.outcome.forced_releases` | 분기 시작 | opening_employment 진단 전용 | unread | agents/intermediation/hiring/lifecycle.rs:160-163,263-267 |
| `OpeningRequests.outcome.insolvent_pending` | 분기 시작 | opening_employment 진단 전용 | unread | agents/intermediation/hiring/lifecycle.rs:160-163,263-267 |
| `OpeningRequests` | 분기 시작 전 또는 시작 시 지연 생성 | requests 또는 open_quarter 기본값 | derived | agents/intermediation/hiring/lifecycle.rs:117-120,207-210,260-263 |

## 시스템 내부 필드

경로는 fes-sim/src 기준이다. pipeline.rs:134-141,203에서 begin_turn은 컨텍스트만 받는다. 각 행은 해당 조건을 만족하는 다음 실행의 쓰기와 첫 읽기 위치를 순서대로 나타낸다. 열의 파일 위치가 증거다.

필드가 없는 구현은 다음과 같다. BankSystem (agents/bank_system.rs:100), CommandSystem (commands/mod.rs:120), CurrencySystem (economy/currency_system.rs:51), FacilityRemoteSale (agents/facilities/remote_sale.rs:31), FinanceSystem (agents/finance_system.rs:132), GroupSystem (agents/groups.rs:325), GuidanceSystem (agents/guidance.rs:69), HomeSurplusSystem (agents/purses_systems.rs:258), HouseholdGrowthSystem (agents/household_growth.rs:24), HouseholdSpendingSystem (agents/purses_systems.rs:29), IncomeTaxSystem (agents/income_tax.rs:128), LicenseSystem (agents/licenses.rs:60), LodSystem (agents/lod_system.rs:83), ModifierFoldSystem (economy/modifier_fold.rs:52), NobleSystem (agents/nobles.rs:269), OrderSystem (agents/order_system.rs:48), PolicySystem (agents/policy_system.rs:88), ProductionSystem (agents/production/mod.rs:279), RoadSystem (agents/roads.rs:39), ShortSystem (agents/shorts.rs:184), StateSpendingSystem (agents/state_spending.rs:17), TravelSystem (agents/travel.rs:19), VentureSystem (agents/ventures.rs:53), WorldEventSystem (economy/world_events.rs:24)

Finance에서 계약·투자·상인 생성·가입·차량·이주·국가 사업·보조금은 연초, 수요 예측은 분기 초, idle과 people은 분기 말에 갱신한다. rooms는 bond_desk.rs:407-432에서 여분을 0으로 채운다. fed_cells의 이전 목록은 is_fed를 지우는 용도로만 읽는다. 방위 구매와 임금 항목은 실행 후 비어 있다.

상인 캐시는 길의 양 끝점과 정의를 사용한다(agents/merchants/statics.rs:106-138). 이주 대상은 운송사와 무역회사뿐이므로 길드와 도매상 위치는 유지된다(agents/intermediation/relocation.rs:114, agents/groups.rs:226). 이전 stocked_count는 stocked_start가 유효할 때만 사용하고, route_budget은 출발지별로 덮어쓴다. room을 읽는 명령은 별도 스케줄을 만든다(commands/trade/resale.rs:141).

| 값 | 쓰기 단계 | 쓰기 근거 | 첫 읽기 근거 | 판정 |
|---|---|---|---|---|
| AssetMarketSystem.value | Finance | agents/asset_markets.rs:312-350 | agents/asset_markets.rs:255 | rebuilt |
| AssetMarketSystem.lender | Finance | agents/asset_markets.rs:312-350 | agents/asset_markets.rs:255 | rebuilt |
| AssetMarketSystem.idle | Finance | agents/asset_markets.rs:640-656 | agents/asset_markets.rs:580 | rebuilt |
| ContractSystem.refused | Finance | agents/contract_system.rs:165,372,491 | agents/contract_system.rs:513 | rebuilt |
| CreditSystem.state_behind | Finance | agents/credit_system.rs:164-165,221 | agents/credit_system.rs:416 | rebuilt |
| CreditSystem.rooms | Finance | agents/credit_system.rs:312,371 | agents/credit_system.rs:361 | rebuilt |
| CreditSystem.rooms.value | Finance | agents/credit_system.rs:312,371 | agents/credit_system.rs:361 | rebuilt |
| CreditSystem.rooms.debt | Finance | agents/credit_system.rs:312,371 | agents/credit_system.rs:361 | rebuilt |
| DefenseSystem.spend | Finance | agents/defense.rs:75 | agents/defense.rs:52,148 | rebuilt |
| DefenseSystem.paid | Finance | agents/defense.rs:143,180 | agents/defense.rs:217,83 | rebuilt |
| DefenseSystem.value | Finance | agents/defense.rs:142,152 | agents/defense.rs:164 | rebuilt |
| DefenseSystem.carry | Finance | agents/defense.rs:144,211-213 | agents/defense.rs:212 | rebuilt |
| DefenseSystem.nation_routes | Finance | agents/defense.rs:123-135 | agents/defense.rs:67 | derived |
| DefenseSystem.purchases | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].0 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.seller | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.buyer | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.good | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.qty | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.value | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].1.turn | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.sequence | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.owner | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.units | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.intake_price | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.book | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.group | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.group.0 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.group.1 | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.tax | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.tax.group | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis.tax.raw | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.basis_currency | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.agency | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.agency.contract | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DefenseSystem.purchases[].2.agency.custodian | Finance | agents/defense.rs:181,85 | agents/defense.rs:85-89 | empty |
| DemandForecastSystem.makers | Finance | agents/demand_forecast.rs:301,352 | agents/demand_forecast.rs:314,139 | rebuilt |
| DemandForecastSystem.makers[].cell | Finance | agents/demand_forecast.rs:301,352 | agents/demand_forecast.rs:314,139 | rebuilt |
| DemandForecastSystem.makers[].recipe | Finance | agents/demand_forecast.rs:352-358 | agents/demand_forecast.rs:314-316 | rebuilt |
| DemandForecastSystem.makers[].first_line | Finance | agents/demand_forecast.rs:352-358 | agents/demand_forecast.rs:314-316 | rebuilt |
| DemandForecastSystem.makers[].runs | Finance | agents/demand_forecast.rs:352-363 | agents/demand_forecast.rs:318 | rebuilt |
| DemandForecastSystem.makers[].plan | Finance | agents/demand_forecast.rs:415 | agents/demand_forecast.rs:139 | rebuilt |
| DemandForecastSystem.lines | Finance | agents/demand_forecast.rs:302,368,379 | agents/demand_forecast.rs:383,316 | rebuilt |
| DemandForecastSystem.fed_cells | Finance | agents/demand_forecast.rs:306,388 | agents/demand_forecast.rs:303,394 | rebuilt |
| DemandForecastSystem.cell_purse | Finance | agents/demand_forecast.rs:226-231 | agents/demand_forecast.rs:223,472 | derived |
| DemandForecastSystem.makers_at | Finance | agents/demand_forecast.rs:307,351 | agents/demand_forecast.rs:348 | rebuilt |
| DemandForecastSystem.is_fed | Finance | agents/demand_forecast.rs:235,304,387 | agents/demand_forecast.rs:384 | rebuilt |
| DemandForecastSystem.households | Finance | agents/demand_forecast.rs:270 | agents/demand_forecast.rs:461 | rebuilt |
| DemandForecastSystem.ordered | Finance | agents/demand_forecast.rs:256,288 | agents/demand_forecast.rs:468 | rebuilt |
| DemandForecastSystem.industry | Finance | agents/demand_forecast.rs:120,420 | agents/demand_forecast.rs:439 | rebuilt |
| DemandForecastSystem.next_industry | Finance | agents/demand_forecast.rs:437,395,497 | agents/demand_forecast.rs:448 | rebuilt |
| DemandForecastSystem.capacity | Finance | agents/demand_forecast.rs:308,318 | agents/demand_forecast.rs:477 | rebuilt |
| DemandForecastSystem.need | Finance | agents/demand_forecast.rs:275,475 | agents/demand_forecast.rs:279,484 | rebuilt |
| DemandForecastSystem.unmet | Finance | agents/demand_forecast.rs:434,477 | agents/demand_forecast.rs:223,486 | rebuilt |
| DemandForecastSystem.spare | Finance | agents/demand_forecast.rs:435,478 | agents/demand_forecast.rs:487 | rebuilt |
| DemandForecastSystem.surplus | Finance | agents/demand_forecast.rs:436,476 | agents/demand_forecast.rs:486 | rebuilt |
| InvestmentSystem.facilities_at | Finance | agents/investment.rs:216-222,523 | agents/investment.rs:339 | rebuilt |
| InvestmentSystem.groups_at | Finance | agents/investment.rs:217-219,232 | agents/investment.rs:530 | rebuilt |
| InvestmentSystem.groups_listed | Finance | agents/investment.rs:224,233 | agents/investment.rs:230 | rebuilt |
| InvestmentSystem.rooms | Finance | agents/investment.rs:226,305,330 | agents/investment.rs:276 | rebuilt |
| InvestmentSystem.rooms.value | Finance | agents/investment.rs:226,305,330 | agents/investment.rs:276 | rebuilt |
| InvestmentSystem.rooms.debt | Finance | agents/investment.rs:226,305,330 | agents/investment.rs:276 | rebuilt |
| LaborMarketSystem.wages | Finance | agents/labor_market.rs:129,194,206 | agents/labor_market.rs:140-145 | empty |
| LaborMarketSystem.wages[][].0 | Finance | agents/labor_market.rs:129,194,206 | agents/labor_market.rs:140-145 | empty |
| LaborMarketSystem.wages[][].1 | Finance | agents/labor_market.rs:129,194,206 | agents/labor_market.rs:140-145 | empty |
| LaborMarketSystem.people | Finance | agents/labor_market.rs:152-156 | agents/labor_market.rs:164 | rebuilt |
| MerchantGenerationSystem.capital | Finance | agents/merchant_generation.rs:102,118 | agents/merchant_generation.rs:161 | rebuilt |
| MerchantGenerationSystem.count | Finance | agents/merchant_generation.rs:103,119 | agents/merchant_generation.rs:159 | rebuilt |
| MerchantMembershipSystem.open_at | Finance | agents/merchant_membership.rs:124-131 | agents/merchant_membership.rs:113 | rebuilt |
| MerchantVehicleSystem.ordering | Finance | agents/merchant_vehicles.rs:67-71 | agents/merchant_vehicles.rs:129 | rebuilt |
| MigrationSystem.jobs | Finance | agents/migration_system.rs:69-74 | agents/migration_system.rs:85,190 | rebuilt |
| StateProjectSystem.count | Finance | agents/state_projects.rs:219-224 | agents/state_projects.rs:355 | rebuilt |
| StrategicSubsidySystem.levels | Finance | agents/strategic_subsidy.rs:95-107 | agents/strategic_subsidy.rs:82 | rebuilt |
| SubsidySystem.count | Finance | agents/subsidies.rs:286-291,282 | agents/subsidies.rs:328 | rebuilt |
| PricingSystem.curve | Markets | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| PricingSystem.curve.params | Markets | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| PricingSystem.curve.ratio | Markets | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| PricingSystem.curve.valid | Markets | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| PricingSystem.curve.factor | Markets | economy/pricing/demand.rs:104,114 | economy/pricing/demand.rs:116 | derived |
| RequestSystem.curve | Production | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| RequestSystem.curve.params | Production | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| RequestSystem.curve.ratio | Production | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| RequestSystem.curve.valid | Production | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| RequestSystem.curve.factor | Production | economy/pricing/demand.rs:104,114 | economy/pricing/demand.rs:116 | derived |
| MerchantSystem.curve | Agents | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| MerchantSystem.curve.params | Agents | economy/pricing/demand.rs:101-105 | economy/pricing/demand.rs:100 | derived |
| MerchantSystem.curve.ratio | Agents | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| MerchantSystem.curve.valid | Agents | economy/pricing/demand.rs:102-103,112-113 | economy/pricing/demand.rs:111 | derived |
| MerchantSystem.curve.factor | Agents | economy/pricing/demand.rs:104,114 | economy/pricing/demand.rs:116 | derived |
| MerchantSystem.idle | Agents | agents/module.rs:87 | agents/merchants/system.rs:86 | derived |
| MerchantSystem.statics | Agents | agents/merchants/system.rs:367 | agents/merchants/system.rs:366,406 | derived |
| MerchantSystem.statics.category_count | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.category_specialty | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.node_port | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.route_toward | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.license_row | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels[].max_weight | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels[].max_size | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.levels[].upkeep | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_capacity | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_cost | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_unit | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_danger | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.statics.vehicle_premium | Agents | agents/merchants/statics.rs:42-100 | agents/merchants/system.rs:406-407,569-578,716-721 | derived |
| MerchantSystem.caches | Agents | agents/merchants/system.rs:375-376,393 | agents/merchants/system.rs:407 | rebuilt |
| MerchantSystem.caches.route_cost | Agents | agents/merchants/system.rs:449-457 | agents/merchants/system.rs:587-589 | rebuilt |
| MerchantSystem.caches.route_danger | Agents | agents/merchants/system.rs:449-457 | agents/merchants/system.rs:587-589 | rebuilt |
| MerchantSystem.caches.route_expected_loss | Agents | agents/merchants/system.rs:449-457 | agents/merchants/system.rs:587-589 | rebuilt |
| MerchantSystem.caches.coin_rate | Agents | agents/merchants/system.rs:467-475 | agents/merchants/system.rs:576,580 | rebuilt |
| MerchantSystem.caches.continent_index | Agents | agents/merchants/system.rs:467-475 | agents/merchants/system.rs:576,580 | rebuilt |
| MerchantSystem.caches.node_insurer | Agents | agents/merchants/system.rs:544-546 | agents/merchants/system.rs:579 | derived |
| MerchantSystem.caches.dealer | Agents | agents/merchants/system.rs:547-550 | agents/merchants/system.rs:490 | derived |
| MerchantSystem.caches.insurers_for_groups | Agents | agents/merchants/system.rs:553 | agents/merchants/system.rs:540 | derived |
| MerchantSystem.pool | Agents | agents/merchants/system.rs:95 | agents/merchants/system.rs:102 | rebuilt |
| MerchantSystem.pool.capacity | Agents | agents/merchants/aggregate.rs:52-60,114 | agents/merchants/aggregate.rs:120 | rebuilt |
| MerchantSystem.pool.carriers | Agents | agents/merchants/aggregate.rs:69-70,115 | agents/merchants/aggregate.rs:227 | rebuilt |
| MerchantSystem.pool.carriers[][].0 | Agents | agents/merchants/aggregate.rs:69-70,115 | agents/merchants/aggregate.rs:227 | rebuilt |
| MerchantSystem.pool.carriers[][].1 | Agents | agents/merchants/aggregate.rs:69-70,115 | agents/merchants/aggregate.rs:227 | rebuilt |
| MerchantSystem.pool.spend | Agents | agents/merchants/aggregate.rs:52-60,116-117,125-129 | agents/merchants/aggregate.rs:124-129 | rebuilt |
| MerchantSystem.pool.min_margin | Agents | agents/merchants/aggregate.rs:52-60,116-117,125-129 | agents/merchants/aggregate.rs:124-129 | rebuilt |
| MerchantSystem.pool.vehicles | Agents | agents/merchants/aggregate.rs:52-60,104,113 | agents/merchants/aggregate.rs:105,125 | rebuilt |
| MerchantSystem.pool.groups | Agents | agents/merchants/aggregate.rs:52-60,104,113 | agents/merchants/aggregate.rs:105,125 | rebuilt |
| MerchantSystem.pool.vehicle_cost | Agents | agents/merchants/aggregate.rs:62-68,106-112,126-128 | agents/merchants/aggregate.rs:126-128 | rebuilt |
| MerchantSystem.pool.vehicle_unit | Agents | agents/merchants/aggregate.rs:62-68,106-112,126-128 | agents/merchants/aggregate.rs:126-128 | rebuilt |
| MerchantSystem.pool.vehicle_danger | Agents | agents/merchants/aggregate.rs:62-68,106-112,126-128 | agents/merchants/aggregate.rs:126-128 | rebuilt |
| MerchantSystem.pool.route_budget | Agents | agents/merchants/flow_job.rs:353,378 | agents/merchants/flow_job.rs:369 | rebuilt |
| MerchantSystem.scratch | Agents | agents/merchants/system.rs:377-394 | agents/merchants/system.rs:418 | rebuilt |
| MerchantSystem.scratch.first_row | Agents | agents/merchants/job.rs:308,318 | agents/merchants/job.rs:316 | rebuilt |
| MerchantSystem.scratch.next_row | Agents | agents/merchants/job.rs:309-316 | agents/merchants/job.rs:446 | rebuilt |
| MerchantSystem.scratch.rows | Agents | agents/merchants/job.rs:436-459 | agents/merchants/job.rs:453-455 | rebuilt |
| MerchantSystem.scratch.board | Agents | agents/merchants/job.rs:322,431 | agents/merchants/job.rs:423 | rebuilt |
| MerchantSystem.scratch.board[].slots | Agents | agents/merchants/job.rs:322,431 | agents/merchants/job.rs:423 | rebuilt |
| MerchantSystem.scratch.board[].next | Agents | agents/merchants/job.rs:322,431 | agents/merchants/job.rs:423 | rebuilt |
| MerchantSystem.scratch.stocked_start | Agents | agents/merchants/job.rs:302 | agents/merchants/job_search.rs:184 | rebuilt |
| MerchantSystem.scratch.stocked_count | Agents | agents/merchants/job_search.rs:194 | agents/merchants/job_search.rs:85 | rebuilt |
| MerchantSystem.scratch.stocked_cells | Agents | agents/merchants/job.rs:304 | agents/merchants/job_search.rs:187,86 | rebuilt |
| MerchantSystem.scratch.bid_best | Agents | agents/merchants/job_bids.rs:106,116 | agents/merchants/job_bids.rs:116 | rebuilt |
| MerchantSystem.scratch.bid_linked | Agents | agents/merchants/job_bids.rs:107,136-143 | agents/merchants/job_bids.rs:148 | rebuilt |
| MerchantSystem.scratch.bid_bound | Agents | agents/merchants/job_bids.rs:165,176 | agents/merchants/job_bids.rs:176,61 | rebuilt |
| MerchantSystem.scratch.bid_top_price | Agents | agents/merchants/job_bids.rs:108,117 | agents/merchants/job_bids.rs:117,93 | rebuilt |
| MerchantSystem.scratch.cell_bits | Agents | agents/merchants/job.rs:785,792 | agents/merchants/job.rs:797,772 | rebuilt |
| MerchantSystem.scratch.cells_before | Agents | agents/merchants/job.rs:796 | agents/merchants/job.rs:778 | rebuilt |
| MerchantSystem.scratch.household_need | Agents | agents/merchants/system.rs:392 | agents/merchants/job_bids.rs:114 | rebuilt |
| MerchantSystem.scratch.resale_room | Agents | agents/merchants/system.rs:483 | agents/merchants/job_sales.rs:240,287 | rebuilt |
| MerchantSystem.scratch.wholesale_bids | Agents | agents/merchants/system.rs:484-499 | agents/merchants/job_coins.rs:28-30 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].dealer | Agents | agents/merchants/system.rs:484-499 | agents/merchants/job_coins.rs:28-30 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].room | Agents | economy/markets.rs:273 | economy/markets.rs:207-208 | unread |
| MerchantSystem.scratch.wholesale_bids[].bands | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].bands[].end | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].bands[].price | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.wholesale_bids[].filled | Agents | economy/markets.rs:253-281 | economy/markets.rs:236-248 | rebuilt |
| MerchantSystem.scratch.hedge_room | Agents | agents/merchants/system.rs:525-532 | agents/merchants/job_sales.rs:107 | rebuilt |
| MerchantSystem.scratch.trip_stats | Agents | agents/merchants/system.rs:605 | agents/merchants/job.rs:390 | rebuilt |
| MerchantSystem.scratch.bankrupt | Agents | agents/merchants/system.rs:521,425 | agents/merchants/job.rs:697 | rebuilt |
| MerchantSystem.scratch.insolvent | Agents | agents/merchants/system.rs:383-390 | agents/merchants/job.rs:286 | rebuilt |
| MerchantSystem.scratch.relocating_rows | Agents | agents/merchants/system.rs:378-382 | agents/merchants/job.rs:364 | rebuilt |
| MerchantSystem.live_route_origins | Agents (testing) | agents/merchants/system.rs:104-106 | agents/merchants/system.rs:104,223 | derived |

| MerchantSystem.scratch.collected_at | Agents | agents/merchants/job.rs:435-441 | agents/merchants/system.rs:253-257 | rebuilt |

## 컴포넌트 필드

engine/fes-sim/src에서 직접 구현 34개와 native_table! 선언 13개를 확인했다. 매크로는 모든 열을 기록한다(agents/columns.rs:136–139). 경로 기준은 src다. 조건부 조회의 첫 호출은 턴과 거래에 따라 달라진다. 생성에는 로드 전 생성도 포함한다. 화물의 소유권과 대체 여부는 계약 구역에 저장한다. 주문·담보 물량은 저장한 순번으로 소유자와 가격을 찾으며 대리 보관품을 제외하고 원가는 실물 묶음에 둔다. 자본화 표시는 완료한 턴에 유효한 항목만 비교한다. subsidy_left에서 쓰지 않는 뒷부분은 0을 유지한다(agents/production/mod.rs:88–89).

| 값 | 마지막 기록자 / 단계 | 첫 조회 | 판정 | 근거 |
|---|---|---|---|---|
| `AssetMarkets.nation_count` | new (생성) | main / read_range | derived | agents/securities.rs:176,207,288 |
| `AssetMarkets.node_count` | new (생성) | main / read_range | derived | agents/securities.rs:176,207,288 |
| `AssetMarkets.burst_nation` | Finance LATE +9 (분기 말) | Finance LATE +10 (분기 말) | rebuilt | agents/asset_markets.rs:33,238,453,711; agents/finance_system.rs:26,152,247 |
| `DevelopmentState.subsidy_rate` | Production refresh_subsidy_rates / open_subsidies | Production run_production | rebuilt | agents/production/mod.rs:88,295,304; agents/production/job/output.rs:277,281 |
| `DevelopmentState.subsidy_left` | Production refresh_subsidy_rates / open_subsidies | Production run_production | rebuilt | agents/production/mod.rs:88,295,304; agents/production/job/output.rs:277,281 |
| `FinanceState.nation_count` | new (생성) | FinanceRecord::new (로드 / Finance) | derived | agents/finance.rs:134,167; agents/finance_system.rs:189 |
| `FinanceState.continent_count` | new (생성) | FinanceRecord::new (로드 / Finance) | derived | agents/finance.rs:134,167; agents/finance_system.rs:189 |
| `NobleState.city_holder` | new (생성) | fief_purse / 세금 | derived | agents/nobles.rs:111,126,384,65 |
| `NobleState.lord` | new (생성) | fief_purse / 보호금 | derived | agents/nobles.rs:128,137,393,337 |
| `PlayerState.node_count` | new (생성) | read (로드 전용) | derived | agents/player.rs:25,96 |
| `PolicyState.nation_count` | new (생성) | 면허 조회 / 운송 견적 | derived | agents/policy.rs:40; agents/contract_system.rs:416,421; agents/intermediation/carriage/quote.rs:440 |
| `PolicyState.base_good_count` | new (생성) | 면허 조회 / 운송 견적 | derived | agents/policy.rs:40; agents/contract_system.rs:416,421; agents/intermediation/carriage/quote.rs:440 |
| `PolicyState.continent_count` | new (생성) | PolicySystem | derived | agents/policy.rs:40; agents/policy_system.rs:345 |
| `PurseState.nation_count` | new (생성) | count / 채권 창구 | derived | agents/purses.rs:21,56; agents/bond_desk.rs:62 |
| `PurseState.continent_count` | new (생성) | count / 채권 창구 | derived | agents/purses.rs:21,56; agents/bond_desk.rs:62 |
| `PurseState.node_float` | new (생성) | 채권 창구 | derived | agents/purses.rs:31,41; agents/bond_desk.rs:66,72 |
| `PurseState.nation_nodes` | new (생성) | 채권 창구 | derived | agents/purses.rs:31,41; agents/bond_desk.rs:66,72 |
| `PurseState.continent_of_float` | new (생성) | continent_of | derived | agents/purses.rs:24,61 |
| `PurseState.float` | new (생성) / v3 영값 | version / v2 0이 아닌 경우 | derived | agents/purses.rs:47,70,78,87 |
| `RequestBoard.index.open` | update / push (로드) | 공개 의뢰 조회 | derived | agents/requests/mod.rs:178,479; agents/requests/lookup.rs:44,99 |
| `RequestBoard.index.live` | update / push (로드) | find | derived | agents/requests/mod.rs:178,479; agents/requests/lookup.rs:26,50 |
| `RequestBoard.index.posters` | update / push (로드) | rows_of | derived | agents/requests/mod.rs:178,479; agents/requests/lookup.rs:30,38 |
| `HouseholdState.demand_scale` | new / absorb_classes (생성) | necessity_weight / luxury_weight | derived | economy/households.rs:30,81,118,126 |
| `HouseholdCash.reach_in` | Markets LATE +1 초기화 | 없음 (누적 전용) | unread | economy/pricing/reprice.rs:169; agents/purses_systems.rs:45 |
| `HouseholdCash.reach_out` | Markets LATE +1 초기화 | Markets reserve_for_consumption / settle_spending | rebuilt | agents/purses_systems.rs:46,67; economy/household_cash.rs:99 |
| `HouseholdCash.before_harvest` | Markets pricing | Markets HomeSurplusSystem | rebuilt | economy/pricing/mod.rs:76; agents/purses_systems.rs:298 |
| `MarketStore.market_cell_start` | layout (생성) | begin_turn / market_for_cell / try_find_cell | derived | economy/layout.rs:54,55,163; economy/markets.rs:459,471; pipeline.rs:213 |
| `MarketStore.market_cell_count` | layout (생성) | begin_turn / market_for_cell / try_find_cell | derived | economy/layout.rs:54,55,163; economy/markets.rs:459,471; pipeline.rs:213 |
| `MarketStore.cell_good` | layout (생성) | begin_turn / market_for_cell / try_find_cell | derived | economy/layout.rs:54,55,163; economy/markets.rs:459,471; pipeline.rs:213 |
| `MarketStore.cell_specialty` | layout (생성) | Markets 소비 | derived | economy/layout.rs:164; economy/pricing/consumption.rs:97 |
| `MarketStore.good_base_price` | layout (생성) | Production / Markets 수요 | derived | economy/layout.rs:141,143,148; agents/production/mod.rs:294; economy/pricing/consumption.rs:87,165,166 |
| `MarketStore.good_base_demand` | layout (생성) | Production / Markets 수요 | derived | economy/layout.rs:141,143,148; agents/production/mod.rs:294; economy/pricing/consumption.rs:87,165,166 |
| `MarketStore.good_category` | layout (생성) | Production / Markets 수요 | derived | economy/layout.rs:141,143,148; agents/production/mod.rs:294; economy/pricing/consumption.rs:87,165,166 |
| `MarketStore.good_weight` | layout (생성) | cargo load_of | derived | economy/layout.rs:149,150; agents/contract_system/carriage_plan.rs:284 |
| `MarketStore.good_size` | layout (생성) | cargo load_of | derived | economy/layout.rs:149,150; agents/contract_system/carriage_plan.rs:284 |
| `MarketStore.good_raw` | layout (생성) | 도매 견적 / Markets 감모 | derived | economy/layout.rs:151; economy/markets.rs:187; economy/pricing/reprice.rs:351 |
| `MarketStore.commission_permille` | layout (생성) | 수수료 확인 | derived | economy/layout.rs:49; economy/markets/commissions.rs:13,53 |
| `MarketStore.storage_permille_per_week` | layout (생성) | storage_enabled | derived | economy/layout.rs:50; economy/markets/storage.rs:94 |
| `MarketStore.cleared_demand` | Markets reprice / finish_turn 초기화 | Markets 누적 / 가격 통계 | rebuilt | economy/pricing/reprice.rs:232,327; stats/prices.rs:139; stats/aggregate.rs:933 |
| `MarketStore.lots.cells[].units` | CellLots::read (로드) | consign_room / physical_units | derived | economy/markets/lots.rs:649,784; economy/markets/lots/intake.rs:27 |
| `MarketStore.lots.foreign_sales` | refresh_sale_currencies (로드 / begin_turn) | units / 판매자 필터 | derived | simulation.rs:201; pipeline.rs:213,225; economy/markets/lots.rs:200,772,781 |
| `MarketStore.lots.pledges_by_cell` | insert_pledge (로드) | cell_pledges | derived | economy/markets/lots/pledges.rs:142,150,204 |
| `MarketStore.lots.pending_intake.units` | Agents accept_supply_arrivals / release_intake_room | consign_room / consign_sequence_room | empty | agents/merchants/system.rs:183; agents/contract_system/accept.rs:117; economy/markets/lots/intake.rs:26,31,49,51 |
| `MarketStore.lots.pending_intake.sequences` | Agents accept_supply_arrivals / release_intake_room | consign_room / consign_sequence_room | empty | agents/merchants/system.rs:183; agents/contract_system/accept.rs:117; economy/markets/lots/intake.rs:26,31,49,51 |
| `ContractTable.company_tax.capitalized.turn` | mark_capitalized / accrue_week (finish_turn) | extend_at / cash_postings (현재 턴 전용) | rebuilt | agents/intermediation/tax/save.rs:34; agents/intermediation/tax_books/postings.rs:43,60,97,194 |
| `ContractTable.company_tax.capitalized.indices` | mark_capitalized / accrue_week (finish_turn) | extend_at / cash_postings (현재 턴 전용) | rebuilt | agents/intermediation/tax/save.rs:34; agents/intermediation/tax_books/postings.rs:43,60,97,194 |
| `CargoTable.basis[].title.0` | restore_titles (로드) | 소유권 조회 | derived | world/mod.rs:86,111; agents/cargo.rs:113,506,526; agents/contracts.rs:138 |
| `CargoTable.basis[].title.1` | restore_titles (로드) | 소유권 조회 | derived | world/mod.rs:86,111; agents/cargo.rs:113,506,526; agents/contracts.rs:138 |
| `CargoTable.basis[].replacement` | restore_titles (로드) | 소유권 조회 | derived | world/mod.rs:86,111; agents/cargo.rs:113,506,526; agents/contracts.rs:138 |
| `ContractTable.loaded_titles[].holder` | restore_titles + 비우기 (로드) | 로드 후 없음 | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].good` | restore_titles + 비우기 (로드) | 로드 후 없음 | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].ordinal` | restore_titles + 비우기 (로드) | 로드 후 없음 | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].units` | restore_titles + 비우기 (로드) | 로드 후 없음 | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].owner` | restore_titles + 비우기 (로드) | 로드 후 없음 | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].contract_id` | restore_titles + 비우기 (로드) | 로드 후 없음 | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `ContractTable.loaded_titles[].replacement` | restore_titles + 비우기 (로드) | 로드 후 없음 | empty | agents/contracts.rs:375; world/mod.rs:111,112 |
| `HouseholdCash.consumption_sales` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].buyer` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].seller` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].market` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].good` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].quantity` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].value` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].exchange.0` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].exchange.1` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.book` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.group.0` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.group.1` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.tax.group` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis.tax.raw` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].basis_currency` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].agency` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].agency.contract` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.consumption_sales[].agency.custodian` | Markets settle_spending | Markets settle_spending | empty | economy/household_cash.rs:17; economy/pricing/reprice.rs:156; economy/pricing/mod.rs:104; agents/purses_systems.rs:58,62 |
| `HouseholdCash.spoilage` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].market` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].cell` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].remaining_consigned` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].sequence` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].owner` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].units` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].intake_price` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.book` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.group.0` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.group.1` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.tax.group` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis.tax.raw` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].basis_currency` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].agency` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].agency.contract` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `HouseholdCash.spoilage[].lots[].agency.custodian` | Markets close_spoilage | Markets close_spoilage | empty | stats/losses.rs:101; economy/pricing/reprice.rs:369; economy/pricing/mod.rs:112,125; economy/markets/lots.rs:61 |
| `MarketStore.lots.pledges[].fills` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].owner` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].intake_price` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.book` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.group.0` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.group.1` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.tax.group` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis.tax.raw` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].basis_currency` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].agency` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].agency.contract` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.pledges[].fills[].agency.custodian` | read_pledged_units (로드) | consume_pledge | derived | economy/markets/lots/pledges.rs:71,77,113,219,229 |
| `MarketStore.lots.reservations[].fills` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].owner` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].intake_price` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.book` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.group.0` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.group.1` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.tax.group` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis.tax.raw` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].basis_currency` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].agency` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].agency.contract` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
| `MarketStore.lots.reservations[].fills[].agency.custodian` | read_order_fills (로드) | release_order | derived | economy/markets/lots/reservations.rs:66,71,86,211,218 |
