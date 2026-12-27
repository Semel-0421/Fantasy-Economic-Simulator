# 웹 UI와 경제 시스템 · 2026-12-15

로컬 rust-port(HEAD 817874a, 작업 파일 포함)의 웹 계약과 별도 브랜치 작업을 구분한 조사다. 스키마에서 확인되는 것은 데이터 형식까지다. 버튼 노출, 엔진의 주문 수락, 실제 화면 배치는 별도 확인이 필요하다.

## 1. 계획서 구분

Docs/superpowers/plans/의 11월 Rust 이식 계획은 엔진(11-04 Plan 1), 세계 생성과 경제 시스템(11-07 Plan 2–3), 행위자와 금융(11-08 Plan 4), 웹 셸(11-09 Plan 5), 시나리오(11-10 Plan 6), UI(11-09 Plan 7b)를 다룬다. 번호가 겹치는 12월 계획은 아래 날짜로 구분한다. 계획명에서 연도와 확장자는 생략했다.

## 2. 플레이어 결정과 데이터 경계

가운데 열은 web/src/sim/types.ts 계약이다. 실제 화면에서 명령을 만드는지는 따로 표시한다. 두 미리보기는 모두 앞선 대기 주문을 반영한다(web/src/sim/host.ts 45~52행). 변경 후 재확인은 제안이다.

[명령 39개 대조표](2026-12-15-ui-command-audit.ko.md) · [정산·복구 검증안](2026-12-15-ui-order-recovery.ko.md)

| 결정과 근거 | 조회·명령·스키마 | 표시 목표와 공백 |
|---|---|---|
| 매매 · market.ts · 11-22-bulk-trade | market.quotes, BuyGoods, SellGoods, preview.trades | 원시 가격은 65,536으로 나눈다. 매입 제시가는 이미 단위당 코인이다. 수량과 대금은 체결 내역을 쓴다. 시세 행에는 방문일이 없다. |
| 재고 관리 · cargo.ts와 market.ts | consignments, playerBills. ConsignGoods와 WithdrawConsignment는 market.ts 129~130행에서 생성한다. MoveCargo 직접 조작은 미확인이다. | 수레·창고·담보량을 구분하고 담보 재고를 중복 가산하지 않는다. 시장과 품목으로 어음을 구별할 수 없다면 별도 식별 근거가 필요하다. |
| 생산 · **[공백] 관리 화면 미구현** · sim/types.ts 15~20행 · 11-19-forecast-output-market, 11-22-stock-decay | 명령 스키마만 확인 · BuyFacility, ExpandFacility, RepurposeFacility, SetFacilityControl, MoveFacilityCash | 시설 주문만으로 생산 전망을 알 수 없다. 마진 분석에는 회당 재료량, 실제 투입 원가, 손실과 같은 기간의 판매량이 필요하다. 원가가 없으면 미상으로 남긴다. |
| 이동 · travel.ts · 12-06-vehicle-capacity-spread | map.routes, caravans, cargo, Travel | 경로 소요 턴, 도착 턴, 호위와 보험을 구분한다. 상단 행은 출발지·목적지·도착 턴만 제공한다. 선단 적재 한도, 화물 소유권, 운임 견적에는 별도 근거가 필요하다. |
| 납품 · requests.ts · 11-15-economy-flow | requests, TakeRequest, SetFacilityRequests, contracts | 남은 수량, 최소 등급, 단위 보상, 이동 시간과 기한을 비교한다. 수락한 물량과 보증금은 따로 표시한다. 계약 행은 조건을 제공하며 정산 이력은 빠져 있다. |
| 금융 · purse.ts, finance.ts | 주식 매매·채권 매입·면허 구매 경로가 있다. BankTransfer·Exchange·TakeLoan·RepayLoan의 직접 UI는 미확인이다. exchange 조회는 주식 목록이다. | purse.ts 20~23행과 finance.ts 199행은 액면을 합산한다. 환산 전에 통화·기관별 예금·부채·채권을 구분하는 것이 목표다. |
| 통계 · reports.ts · 12-08-statistics-office | statement, companyFilings, newspapers, SetDisclosure | 발표 연도, 보고 분기 또는 연도, 지역 범위를 붙인다. 선택형 경고 3종과 평가액(inputs·ventures·facilities·equity)의 null은 보존하고 미상으로 표시한다. 거짓·0과 구분한다. 기사 논조로 실적을 판정하지 않는다. 수정 동작은 can_adjust를 먼저 확인한다. |
| 시나리오 · results.ts · 11월 Plan 6 | scenario, objectives, scenario_contracts, results | 시작 대륙 통화 기준 순이익은 종료 현금에 보유 자산을 더하고 시작 현금을 뺀 값이다. 주식은 거래소 가격, 채권은 액면가로 평가한다. 자유 모드에는 결과 객체가 없다. |

`web/src/ui/growth.ts`의 gainsOf와 presentGrowth는 주간 수익을 연출한다. requests.ts의 SetFacilityRequests는 의뢰 게시 설정에 한정된다. 마을 생산시설 창구에는 시설 식별자·소유권·인력·투입 재고·산출물 도착지·자금·행동 조건·결과 데이터가 각각 있는지 확인한다. 플레이어 의뢰에서 현지 시설 전체를 추론하지 않는다.

## 3. 표시 전 대조 기준

집단·통화·분기를 고정하고 기말 현금에서 기초 현금을 뺀 값과 같은 범위의 영업·투자·재무·미분류 현금 흐름 합계를 대조한다. 발생액은 분리한다. 평가액이 모두 있을 때만 자산 = 부채 + 자본을 검증한다. unknown_units, missing_basis, unmatched를 각각 보존한다. 문자열로 온 재고 원가는 정밀도를 유지한다. 대륙별 코인을 그대로 합산하지 않는다. 12-08-statistics-office의 계정 지도·리뷰 중점과 filing 스키마를 참고한다.

## 4. 통합 순서와 승인 범위

- 12-14-pixel-ui의 목표와 상태는 초안이다. 과거 판매 기회는 그때 본 매입 제시가에 도시·품목·통화·방문 턴을 붙여 기록한다. 경과 턴은 현재 턴에서 방문 턴을 뺀 값이다. 미방문 도시는 미상으로 표시한다. 저장 게임별로 기록을 분리한다. 과거 가격 차이에는 운송비와 체결 위험이 반영되지 않는다.
- codex/plan3-impl의 12-11-intermediation-and-transport D5와 11–14단계를 기준으로 공급 발송·정산 f6b080d, 분기 진입·퇴출 aa11298, 개장 2cd2ed6이 f26bd28에 선행한다. 별도 브랜치 작업이다. 신규 계약, 회사세와 본사 이전은 NPC 대상이다. 플레이어는 기존 규칙을 유지한다.
- 해당 작업 트리의 .superpowers/sdd/plan3/task-14-report.ko.md는 f26bd28 기준 승인 전 측정과 별도 R-80 실험을 기록한다. 시드 1의 두 관측 시점에서 본사 등록 차량 486행 중 즉시 가용한 행은 5개였다. 등록 정보만으로 가용 여부를 판정할 수 없다. 14단계 승인은 확인되지 않았다. 로컬 12-15-request-board-repair 계획(817874a)도 승인 뒤 시작하며 5단계에서 사용자가 고른 규칙만 변경한다.
- origin/rust-port d32552d의 12-14-plan4-execution §§3–5, 8이 12-13-finance-ui보다 우선한다. Plan 3 승인 뒤 U1은 A2 조회 구조체와 견본이 필요하다. U2는 A6(privateBanks), U3는 B4, U4는 C4(credibility) 뒤에 진행한다. 엔진 패키지가 Wasm 조회·스키마·견본을 맡는다. B2는 보조재 재설계 병합도 기다린다. 은행 명령은 previewOrder를 사용하고 화폐 카드는 읽기 전용이다. 별도 준비 커밋 10fae3e, dba3151, ece3d23, bdfa4ab만으로 UI 준비 완료를 판단할 수 없다.
## 5. 세계·경제주체와 기존 설계의 적용 범위

이 표의 GDD 근거는 `Docs/GDD/03_Decisions.md`와 `Docs/GDD/systems/`다. 대상 브랜치에서 대조할 규칙으로 분류한다. 기존 기록을 근거로 새 플레이어 명령을 확정하지 않는다.

| 근거 | 화면에서 읽을 정보 | 적용 한계 |
|---|---|---|
| DEC-010·116·137, 11-14-goods-and-tags-design §5 | 국가·대륙·현지 면허·특산품·등급은 다른 조건이다. 지도 표식과 판매 재고를 구분한다. | 산지 태그는 이번 주 공급량과 수익성을 보장하지 않는다. |
| DEC-050·070·077·082·091, SYS_PRODUCTION Rules | 가계·임금·고용·원료 부족·실제 생산량은 거점과 주차를 맞춘다. | 생산 중단이 투입재·인력·자금 중 무엇 때문인지 확인한다. 직접 고용 조작은 미확정이다. |
| DEC-072·135·143, SYS_STATE_ECONOMY·SYS_INFRASTRUCTURE | 공공 시설·국가 지출·세금·민간 잔고와 지급 주체·귀속 지역을 구분한다. | 국고를 플레이어 가용 현금에 포함하지 않는다. |
| DEC-132~134, SYS_LICENSES·SYS_INTEREST_GROUPS | 회사와 소유자, 투자 잔고와 현금, 면허와 실제 공매도 가능 여부를 나눈다. | 제안·수락·정산을 구분하고 미리보기로 제한을 확인한다. |
| DEC-139, 11-16-living-start-design §5.3~5.5 | 선사 기록·현재 뉴스·관측 시세·개인 영수증을 분리한다. 경제 사건은 시장과 적용 주차를 밝힌다. | 선사 기록을 플레이어 거래 실적으로 세지 않는다. |
| DEC-144, d32552d의 12-13-finance-4a/4b/4c/4m 설계 | 예금·대출 조건·담보는 은행 창구에서 다룬다. 주화 발행·귀금속 공급·국가 신뢰도는 화폐 상황의 배경이다. | 은행 유동성·통화량·귀금속 재고를 나눈다. 화폐 카드는 정보 조회용이다. |
| SYS_AUTOMATION·SYS_PROGRESSION·SYS_ROUTE_HAZARDS·SYS_TRAVEL_COSTS | 위임·해금 조건·노선 위험·운임·보험은 개별 조사 대상이다. | 과거 설계이므로 현행 조회에 없는 사고·확률·해금을 만들어 표시하지 않는다. |

Unity의 `Assets/_Game/Unity/SimulationRunner.cs`와 `Assets/_Game/Simulation/SimulationView.cs`는 시뮬레이션과 표시 정보의 경계를 참고할 자료다. DEC-136의 이식 기준은 4bf3804다. 시스템별 Unity implementation notes만으로 Unity 화면 완성이나 현행 Rust판과의 동등성을 단정할 수 없다.
