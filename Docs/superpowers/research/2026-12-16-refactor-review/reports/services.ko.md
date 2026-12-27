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
| `BondOffers.turn` | Finance 무효화 또는 첫 요청 | offers_of 턴 검사 | rebuilt | agents/credit_system.rs:97,122, agents/bond_desk.rs:19-28 |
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
