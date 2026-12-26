# 플레이어 명령 39개 전수 대조

2026-12-15 · rust-port 817874a의 로컬 변경 포함 기준이다. 표의 행 번호는 TypeScript 스키마 키, Rust 변환 분기, 웹 화면에서 직접 명령을 만드는 위치다. 실행 시 허용 여부와 출시 범위는 별도다.

**스키마 키 39개, Rust 변환 분기 39개, 웹 UI 직접 생성 13개, 직접 생성 미확인 26개.** 모두 PlayerCommand에 속한다. 생성 코드를 찾지 못했다는 이유로 NPC 전용·실행 불가·출시 필수 중 어느 쪽도 단정하지 않는다.

TS는 web/src/sim/types.ts, Rust는 engine/fes-sim/src/commands/player_command.rs의 into_command, 화면 경로는 web/src/ui/ 기준이다. 마지막 열은 검증 제안이다. 대시는 화면 TypeScript에서 명령 식별자를 찾지 못했다는 뜻이다.

| 명령 | TS | Rust | 화면 | 경로 | 행동 / 확인할 결과 |
|---|---:|---:|---|---|---|
| `BankTransfer` | 8 | 184 | — | — | 입출금 / 은행·예금 증감 |
| `Exchange` | 9 | 185 | — | — | 환전 / 통화 쌍·양쪽 금액·비용 |
| `TakeLoan` | 10 | 194 | — | — | 차입 / 대주·원금·만기 |
| `RepayLoan` | 11 | 195 | — | — | 상환 / 원금·비용 충당액 |
| `Bid` | 12 | 196 | — | — | 입찰 / 시설·금액·낙찰 여부 |
| `BuyBond` | 13 | 197 | finance.ts:176 | F | 채권 매입 / 발행자·액면·현금 |
| `SellBond` | 14 | 198 | — | — | 채권 매도 / 발행자·수취액 |
| `MoveFacilityCash` | 15 | 199 | — | — | 시설 자금 이동 / 소유자·시설 계정 |
| `SetFacilityControl` | 16 | 202 | — | — | 시설 운영 변경 / 적용 방식 |
| `BuyFacility` | 17 | 205 | — | — | 시설 매입 / 소유자·취득가 |
| `FoundCompany` | 18 | 214 | — | — | 창업 / 본사·자본금 |
| `ExpandFacility` | 19 | 223 | — | — | 시설 확장 / 생산 능력·비용 |
| `RepurposeFacility` | 20 | 224 | — | — | 시설 전환 / 생산법·비용 |
| `JoinGuild` | 21 | 227 | — | — | 길드 가입 / 자격·회비 |
| `MoveGuildHallCargo` | 22 | 228 | — | — | 길드 화물 이동 / 회관·수레 수량 |
| `BuyPlot` | 23 | 239 | — | — | 토지 매입 / 소유권·비용 |
| `SellPlot` | 24 | 240 | — | — | 토지 매각 / 소유권·수취액 |
| `BuyLicense` | 25 | 241 | finance.ts:235 | F | 상품 면허 / 품목·지역·만료일 |
| `BuyTradeLicense` | 26 | 242 | finance.ts:231 | F | 교역 면허 / 범위·만료일 |
| `BuyShip` | 27 | 243 | — | — | 선박 구입 / 소유권·정박지 |
| `SellShip` | 28 | 244 | — | — | 선박 매각 / 수취액·화물 |
| `Lobby` | 29 | 245 | — | — | 로비 / 국가·정책·지출 |
| `BuildRoad` | 30 | 265 | — | — | 도로 건설 / 양 끝점·비용 |
| `BuyShare` | 31 | 266 | finance.ts:120 | F | 주식 매입 / 시설·보유량 |
| `SellShare` | 32 | 267 | finance.ts:120 | F | 주식 매도 / 보유량·수취액 |
| `BuyShortLicence` | 33 | 268 | — | — | 공매도 면허 / 허용 범위·비용 |
| `SellShort` | 34 | 269 | — | — | 공매도 / 포지션·증거금 |
| `CoverShort` | 35 | 278 | — | — | 공매도 청산 / 잔여 포지션·현금 |
| `BuyGoods` | 36 | 287 | market.ts:127 | M | 매입 / 체결량·결제 계정 |
| `SellGoods` | 37 | 296 | market.ts:128 | M | 판매 / 체결량·수취액 |
| `ConsignGoods` | 38 | 297 | market.ts:129 | M | 위탁 / 보관 주체·미판매량 |
| `WithdrawConsignment` | 39 | 298 | market.ts:130 | M | 위탁 회수 / 반환량·담보량 |
| `MoveCargo` | 40 | 301 | — | — | 재고 이동 / 창고·수레 수량 |
| `Travel` | 41 | 312 | travel.ts:55 | T | 출발 / 노선·비용·도착 주차 |
| `BuyVentureShare` | 42 | 321 | — | — | 사업체 지분 매입 / 보유량·비용 |
| `SellVentureShare` | 43 | 322 | — | — | 사업체 지분 매도 / 보유량·수취액 |
| `TakeRequest` | 44 | 323 | requests.ts:28 | R | 의뢰 수락 / 수량·기한·보증금 |
| `SetDisclosure` | 45 | 324 | reports.ts:186 | F | 공시 변경 / 기업·적용 방식 |
| `SetFacilityRequests` | 46 | 333 | requests.ts:31 | S | 의뢰 게시 설정 / 시설·적용 상태 |

## 입력부터 대기열까지

- **M** market.ts 185~204행은 previewOrder와 확인 후 접수를 거친다. GoodsTraded와 ConsignmentChanged 및 이후 PlayerConsignmentSettled를 구분한다.
- **F** finance.ts 48~86행에서 reports.ts와 미리보기·확인 양식을 공유한다. 이후 지갑·지분·면허·공시 조회를 확인한다. exchange 뷰는 주식 목록이며 환전 명령은 별도 Exchange다.
- **T** travel.ts 55~61행은 미리보기 후 대기열에 넣는다. 도착은 이후 위치로 확인한다. **R** requests.ts 60~63행은 수락 물량을 미리 확인한다. 수락과 납품은 별개다. **S** requests.ts 90~93행은 스위치 변경을 직접 접수한다. 반복 입력 뒤 최종 상태를 확인한다.

재검증 시 playerCommandSchema 키를 추출하고 into_command의 P:: 분기와 대조한 뒤 web/src/ui의 TypeScript에서 단어 단위로 검색한다. 주석·표시 문구를 제외하도록 명령 생성 문맥을 확인한다. 화면 일정을 잡기 전에 통합 버전의 두 클라이언트와 대조한다.

[결과와 복구 검증안](2026-12-15-ui-order-recovery.ko.md)
