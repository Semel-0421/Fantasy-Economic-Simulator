# V44 화면별 시스템 점검표

[작업 계획](../plans/2026-12-27-v44-frontend-design.ko.md) · [English](2026-12-27-v44-design-inventory.md)

클라이언트 기준 `d7a2425e`. 화면을 만드는 `Tools/v44/native/` 파일과 사용자가 확인해야 할 정보·행동을 대조했다. 한 명령이 여러 곳에 나오는 경우 대표 화면에 한 번만 적었다. `command-links.ko.tsv`에 있던 52종과 추가로 확인한 여정·도보·화물·주화 명령 5종을 포함한다. 도착·계약·저장과 조회는 별도 흐름이다. 표는 구현 위치를 추적하기 위한 자료이며 개별 명령의 성공 기록은 검증 보고서에서 구분한다.

| 화면 | 렌더링 파일 | 확인 대상 | 명령 |
|---|---|---|---|
| 시작·저장 | `desk.js` | 일반·대형 자유 모드, 시나리오, 슬롯 구분, 복원과 덮어쓰기, 로딩·실패 | — |
| 시나리오 | `story.js` | 세 장, 목표, 계약 제안·수락, 사건과 종료, 복귀 | — |
| 공통 상태 | `desk.js` | 현재지·출발지, 주차, 두 단위 현금, 화물, 다음 주, 저장, 길 위 제한 | — |
| 월드맵 | `world-map.js` | 엔진 육각 타일, 지형, 강, 해안, 국경·지역, 도로·공사, 확대·이동 | — |
| 목적지 찾기 | `atlas.js` | 거점·시설·특산물·인물 검색, 현재지와 열람지 구분, 시세 관측 시점 | — |
| 항로 장부 | `atlas.js` | 구간과 전체 견적, 비용·시간·안전, 호위·보험, 통행료, 경로 유지와 재견적 | `Travel`, `PlannedJourney` |
| 길 위 | `desk.js` | 주간 이동·대기, 도보 범위, 적재 제한, 화물 버리기, 도착 | `WaitOnRoad`, `WalkTiles`, `LeaveGoods` |
| 마을·도시 | `atlas.js` | 정착지와 시설, 현지인, 공사, 시장 진입, 공시·지역 정보 | — |
| 시장 | `desk.js` | 상품 검색·정렬, 재고·보유, 매입·매도, 예금 보충, 수량 한도, 호가와 미리보기 | `BuyGoods`, `SellGoods` |
| 영수증·장부 | `desk.js` | 주문량·체결량, 수수료·세금·순액, 잔액·잔량, 같은 주 전체 취소, 비상품 기록 | `CancelPurchase` |
| 납품 의뢰 | `journey.js` | 검색, 잔여량, 단가, 기한·거리, 인수, 납품지 지도, 진행 계약 | `TakeRequest` |
| 상회·시설 | `company.js` | 설립, 매물, 보유·회수, 운영비, 관리, 의뢰, 창고, 증축·전환, 광업권 | `FoundCompany`, `BuyFacility`, `MoveFacilityCash`, `SetFacilityControl`, `SetFacilityRequests`, `MoveCargo`, `ExpandFacility`, `RepurposeFacility`, `BuyMiningRight` |
| 위탁·길드 | `counter.js` | 판매 위탁·회수, 길드 가입과 창고 이동 | `ConsignGoods`, `WithdrawConsignment`, `JoinGuild`, `MoveGuildHallCargo` |
| 국립은행·환전 | `counter.js` | 상회 자격, 보관 예금, 환전, 대출·상환, 주화 비축 | `BankTransfer`, `Exchange`, `TakeLoan`, `RepayLoan`, `BuyHoard`, `SellHoard` |
| 우체국·민간은행 | `counter.js` | 지점, 주거래, 우편환, 예금, 펀드, 은행주, 정책, 대출·상환 | `PrivateBankTransfer`, `SetMainBank`, `SendMoneyOrder`, `OpenTermDeposit`, `BuyFundUnits`, `RedeemFundUnits`, `BuyBankShare`, `SellBankShare`, `SetBankPolicy` |
| 토지·선박 | `counter.js` | 토지·선박 매매, 항구와 자금 조건 | `BuyPlot`, `SellPlot`, `BuyShip`, `SellShip` |
| 면허·정책 | `counter.js` | 면허·무역 면허, 로비, 도로 건설 | `BuyLicense`, `BuyTradeLicense`, `Lobby`, `BuildRoad` |
| 경매·공시 | `counter.js` | 대상, 입찰, 기업 공개 설정 | `Bid`, `SetDisclosure` |
| 채권·주식 | `counter.js` | 거래 자격, 채권·시설주 매매, 신주인수권, 주문 결과 | `BuyBond`, `SellBond`, `BuyShare`, `SellShare`, `TakeUpRight` |
| 선단·공매도 | `counter.js` | 선단주, 공매도 면허와 차입·환매, 제한 사유 | `BuyVentureShare`, `SellVentureShare`, `BuyShortLicence`, `SellShort`, `CoverShort` |
| 자산·부채와 장소 | `counter.js` | 통화별 지갑, 예금과 채무, 회사, 미상환 공매도, 현지 업무 연결 | — |
| 통계청·거래 | `insights.js` | 주·월·연 체결 집계, 현지 체결가, 지역 비교, 통화와 관측 시점 | — |
| 통계청·공표 | `insights.js` | 경제 지표, 화폐·신용, 공표 범위·기간·단위, 분기와 연간, 결측 | — |
| 정보·소식 | `insights.js` | 기업 공시, 신문, 연대기, 공개된 상단 이동 | — |
| 상담·길잡이 | `preferences.js` | 상태별 상담, 첫 거래 순서, 도움말 다시 보기 | — |
| 환경 설정 | `preferences.js` | 인물 외형, 소리, 전환, 언어, 해상도, 단축키, 키보드 복귀 | — |
