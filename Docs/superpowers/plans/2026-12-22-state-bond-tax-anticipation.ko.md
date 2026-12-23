# 앞당겨 쓰는 세수로서의 국채: 구현 계획

영문 원본: `2026-12-22-state-bond-tax-anticipation.md`. 두 문서가 다르면 영문 원본을 따릅니다.

> **에이전트 작업자에게:** 필수 하위 스킬: 이 계획을 Task 단위로 구현할 때 superpowers:subagent-driven-development 또는 superpowers:executing-plans 를 씁니다. 각 Step은 진행 상황을 적도록 체크박스(`- [ ]`) 문법을 씁니다. 먼저 `AGENTS.md` 와 `Docs/superpowers/agent-rules.md` 를 읽습니다.

**목표:** 국가의 차입을 기대 세수에 묶습니다. 매주 걷힌 세금의 일부를 원리금 기금에 따로 떼어 둡니다. 국채 원리금 지급을 국가가 치르는 다른 모든 지급보다 먼저 합니다. 치르지 못한 금액은 연체금으로 남기고, 연체금은 모든 주화에 대해 첫 번째 청구권을 가집니다. 이 수치들을 보여 줍니다. 그리고 왕실 수입은 따로 된 계정에 둡니다.

**구조:** 새 컴포넌트 `Fiscal` 이 국가별로 기대 세수 `E`, 그 해의 세수, 원리금 기금, 왕실 금고, 공표 수치를 가집니다. 세수는 턴을 마감할 때 그 주의 분개장에서 읽습니다(한 번 훑습니다). 이때 담보 몫(pledge)을 기금으로 옮기고 `E` 를 확정합니다. 국채 원리금 지급은 신용 시스템에서 빠져나와 `SimPhase::Environment` 의 첫 시스템이 되고, 국고 지갑에서 지급하는 모든 시스템보다 먼저 돕니다. 회사채는 지금 자리에 그대로 둡니다. 한도, 발행 여력, 부채 비율, 세수 보상 배율은 한 파일에 모은 순수 함수이고, 월드 없이 테스트합니다.

**기술 스택:** Rust (`engine/fes-sim`, `engine/fes-data`), `i64` 정수 천분율, `stats/journal.rs` 의 분개장. 새 의존성은 없습니다.

**명세:** `Docs/superpowers/specs/2026-12-22-state-bond-tax-anticipation-design.md` (규칙 A1부터 A10까지, 그리고 8절의 첫째 항목과 8a절, 8b절). 이 문서는 `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md` 의 5.1절과 5.1a절을 개정합니다. 두 문서 모두 옆에 한국어 사본이 있습니다. 아래 "명세 수정이 필요한 곳" 절에는 개정안을 적힌 그대로는 만들 수 없는 곳을 적었습니다. **리드는 2026-12-22에 SC1부터 SC7까지와 SC9를 받아들였고, 그에 따라 개정안을 고칩니다. SC8은 사용자가 2026-12-23에 답했고(8a절, 왕실 내탕금), Task 7a와 7b는 그 답과, 채굴권과 주조권에 대한 사용자의 결정인 8b절에 따라 썼습니다. SC10은 받아들여졌습니다. SC11(리드의 판단)은 패키지 C2의 일이며, 파는 쪽이 정한다는 사용자의 규칙(8b절)과 함께 읽습니다.**

**이 계획을 쓰려고 읽은 코드:** 씨앗 창업까지 합쳐진 C1 브랜치, 곧 `origin/claude/plan4c-c1` 의 `a2f8606e`. 아래의 모든 `file:line` 은 그 트리 기준입니다. 경로가 따로 적혀 있지 않으면 `engine/fes-sim/src/` 아래입니다. 처음에는 `d1cba20e` 를 기준으로 썼고, 리뷰 2 뒤에 줄 번호를 `a2f8606e` 로 옮겼습니다. Task 0에서 합쳐진 트리로 다시 확인합니다.

## Global Constraints

- **[User 12-22]** 국채는 기대 세수의 일부를 앞당겨 쓰는 것입니다. 국가는 재정 신용 규칙을 어길 수 없습니다. 국채 원리금 지급을 가장 먼저 합니다. 채무 불이행과 선언된 지급 유예는 없습니다. 국가가 직접 하는 사업과 조폐소는 왕실 자산입니다. 그 수입은 세금이 아니며 어떤 한도도 넓히지 않습니다. 왕실 돈과 세금 돈은 서로 다른 계정에 둡니다.
- **[User 12-23]** 왕실은 국고 지갑 옆에 자기 금고를 가집니다. 조폐소의 이익과 국가가 직접 하는 사업의 수입이 거기에 들어갑니다. 금고는 궁정 비용을 치르고, 나머지는 쌓아 둡니다. 채굴권은 국가에, 주조권은 왕실에 속합니다(8b절). 금속은 국고 지갑이 사고, 보유하고, 팝니다.
- **[User 12-13d]** 국가가 금속**과 세공품**을 팔아 받은 주화는 보통의 지갑 돈입니다. 꼬리표를 달지 않고, 금속이라는 이름의 비용 출처도 두지 않습니다. 이 주화는 지갑의 초과분에 들어 있으며, 일반 지출과 원리금 지급에 쓸 수 있습니다. 받은 금액은 통계로 보여 줍니다(4m `sale_proceeds`). 국가만 팔던 때에 정한 것이며, 국가의 판매에 그대로 적용됩니다.
- **[User 12-23]** 주화가 어디로 갈지는 파는 쪽이 정합니다(8b절). 판매 대금은 파는 쪽의 계정으로 갑니다. 국가의 금속과 세공품이면 국고 지갑으로, 왕실 금고로 산 왕실의 세공품이면 왕실 금고로 갑니다. 주화에 꼬리표를 달지 않습니다. 그래서 세공품의 보유분을 보유자별로, 왕실과 국가를 갈라서 둡니다. 이 패키지는 두 보유분을 갈라 두기만 하고(Task 7b) 판매는 만들지 않습니다. 왕실의 첫 판매는 C2에 있습니다.
- 기준: C1 브랜치(Plan 4c의 Task 0부터 Task 2)가 `origin/claude/plan4a-impl` 에 합쳐진 뒤의 트리입니다. 이 계획을 쓸 때 C1은 네 번째 재작업(청구 열) 중이었습니다. 그래서 여기에 적은 모든 `file:line` 은 Task 0에서 합쳐진 트리를 기준으로 다시 확인합니다. 이 패키지는 C2보다 먼저 만듭니다. 게이트와 패키지는 `2026-12-14-plan4-execution.md` 가 정합니다. 이 계획은 패키지 하나, **C1b** 입니다.
- 개정안 8절의 둘째 항목부터(왕족과 귀족의 대부, 발언권, 우선순위, 요청)는 여기서 만들지 않습니다. 8a절에서 왕가의 성격은 만들지 않습니다. 주간 교부가 그 자리를 대신합니다(리드의 제안).
- 주화는 새로 생기지도 없어지지도 않습니다. 기금과 왕실 금고로 들어가거나 나오는 모든 이동은 분개장 이체입니다. 주화를 만드는 것은 조폐소뿐입니다(DEC-061).
- 산술: `E`, 세수, 원리금 지급, 발행 여력, 잔액은 정수 주화(`i64`)입니다. 몫과 비율은 정수 천분율입니다. 공식은 `i128` 로 곱하고 한 번만 나누며, 따로 적지 않으면 내림합니다.
- [Draft] 로 표시한 설정 값은 밸런스 값입니다. 설정 키로 두며, 사용자의 승인이 있을 때만 바꿉니다.
- 테스트는 기술적 오류를 기계적으로 확인합니다. 주화 보존, 항등식, 저장과 불러오기, 두 번 실행의 동일성입니다. 어떤 테스트도 실행에서 기록한 숫자를 고정하지 않습니다. 테스트는 짧게 둡니다. 30년짜리 단언은 따로 된 테스트가 아니라 `tests/money_long.rs` 에 넣습니다.
- 각본이 있는 테스트는 결과를 단언하기 전에 그 규칙이 읽는 상태(`E`, 발행 여력, 기금, 연체금)를 먼저 단언합니다. 픽스처가 넣거나 빼는 것은 테스트 자신의 계정을 쓴 분개장 이체로 합니다.
- 이 패키지 때문에 깨지는 C1 또는 그 이전의 테스트는 "이 패키지가 깨뜨리는 테스트와 픽스처" 표에 적힌 대로, 거기 적힌 Task에서 고치고, 그 Task의 보고서에 적습니다. 어떤 수리도 더 강하거나 같은 단언을 대신 넣지 않고 단언을 빼지 않습니다.
- 세금이나 통행료 경로에서 닿는 코드는 `try_get::<Fiscal>()` 을 씁니다. 많은 인라인 테스트가 `BondTable`, `Credibility`, `PurseState` 없이 월드를 만들기 때문입니다.
- 픽스처는 마일스톤 M3에서만 다시 기록합니다. 골든 해시가 같은지는 게이트가 아닙니다. 이 패키지 이전의 저장 파일은 불러오지 못합니다.
- 게이트: 패키지를 커밋하기 전에 실행 파일 1절의 패키지 게이트를 돌립니다. 필터에 `fiscal\w*` 를 더합니다. 긴 통합 테스트는 합칠 때까지 기다립니다. **이 패키지에서는 벤치를 돌리지 않습니다**(리드, 2026-12-22). 벤치는 M3에서 합칠 때만 돌립니다.
- 이 패키지가 매 턴에 더하는 일: 마감할 때 그 턴의 분개장 기록만 한 번 더 훑습니다(`Journal::week_start` 로 찾고, 지급자나 수취인이 국고 지갑 또는 왕실 금고인 기록만 봅니다). 국채 행마다 마감에서 52단계 일정 계산을 한 번 합니다. 그 주에 국채를 파는 국가마다 많아야 64단계의 이분 탐색을 한 번 하고, 단계마다 그 판매가 건드릴 행의 일정만 계산합니다(나머지 행은 한 번만 더합니다). 국가마다 마감 때 지갑과 목표액을 한 번 비교합니다. 노드별, 집단별로 늘어나는 일은 없습니다. 행의 원리금 지급은 신용 시스템에서 옮겨 온 것이라 새 일이 아닙니다.
- Task마다 커밋 하나, 경로를 지정해서, 공동 작성자 트레일러를 붙입니다. Antigravity의 리뷰와 사용자의 승낙 없이는 푸시하지 않습니다.
- 보고서: `.superpowers/sdd/plan4c/task-C1b-N-report.md`. 사용자에게 물을 것은 먼저 플래너에게 보냅니다.
- 저장소는 공개입니다. 코드, 테스트, 보고서, 커밋 메시지에 개인 정보를 넣지 않습니다.

## Review Focus

1. **부채가 남아 있는데 세금이 0으로 떨어집니다.** 판매할 때 `E` > 0 이었고, 그 뒤 한 해 동안 세수가 없습니다. 국고 지갑은 0이 되고, 연체금은 이자와 함께 늘며, 다른 어떤 일에도 주화를 쓰지 않고, 패닉이 나지 않으며, 세금이 돌아오면 연체금을 다 갚습니다. 테스트는 Task 5b에 있습니다(`arrears_end_by_themselves_when_tax_returns`).
2. **세금이 전혀 없는 국가(`E` = 0).** 발행 여력은 0이고, 0으로 나누는 일이 없으며, 부채 비율은 부채가 없으면 0이고 부채가 있으면 1000이며, 세수 보상 배율은 보여 주지 않습니다. 테스트는 Task 1(`zero_cases_of_the_ratio`)과 Task 4(`no_bond_before_week_14`)에 있습니다.
3. **그 주의 세금보다 큰 법인세 환급.** 그 주의 순세수가 음수입니다. 그 해의 세수가 줄고, 기금은 아무것도 받지 않으며, 음수 부분은 뒤에 들어오는 세금에서 깎도록 이월하고, 기금에서는 주화가 나가지 않습니다. 테스트는 Task 6에 있습니다(`a_refund_week_pledges_nothing`).
4. **국채를 전부 상환하거나 전부 되팝니다.** 치를 원리금이 0으로 떨어집니다. 기금 잔액은 그 주를 마감할 때 국고 지갑으로 돌아가고, 더는 떼어 두지 않습니다. 테스트는 Task 6에 있습니다(`a_nation_without_debt_sets_nothing_aside`).
5. **한 주의 마감과 다음 원리금 지급 사이에 한 저장.** 기금, 연체금, 이월된 담보 몫(pledge), 지출 보류가 불러온 뒤에도 같습니다. 테스트는 Task 5b(`a_behind_nation_is_saved_and_loaded`)와 Task 5c(`the_hold_is_set_again_after_a_load`)에 있습니다.

---

## 엔진이 지금 하는 일 (C1 트리)

| 주제 | 위치 | 하는 일 |
|---|---|---|
| 한도와 발행 여력 | `agents/credit_system.rs:49` `state_debt_limit`, `:65` `state_debt`, `:75` `state_room` | 한도 = `credit.state_debt_permille` × 대륙 경로 목표액을 국가 수로 고르게 나눈 몫(`agents/money_ledger.rs:38` `path_target`). 발행 여력 = 한도 − 액면. |
| 임금을 위한 판매 | `agents/credit_system.rs:494` `sell_state_bonds` | `state_debt_share` ≤ 0 일 때, 연체 상태일 때, 신용 경색일 때는 건너뜁니다. `bond_desk::raise` 로 `min(shortfall, room)` 만큼을 액면가에 팔고, 그 돈을 도시 임금으로 내보냅니다. |
| 명령에 의한 판매 | `commands/bonds.rs:100` `BuyBond::validate`, `:130` `apply` | 플레이어가 `state_room` 안에서 새 국채를 삽니다. |
| 채권 행 | `agents/credit.rs:37` `BondTable` (`agents.bonds`, 버전 1) | 발행자와 보유자마다 행 하나: `face`, `interest`, `behind_weeks`. 상환 날짜는 없습니다. |
| 원리금 지급 | `agents/credit_system.rs:229` `service_bonds`, `:256` `service_bond` | `CreditSystem`, `SimPhase::Finance`, 순서 `LATE + 28` 에서, 일반 지출(`agents/state_spending.rs:12`, `LATE + 5`) 뒤에 합니다. 매주 행 하나에 `weekly_accrual` (`:101`: 이율, 그리고 국가라면 `:86` `state_spread` 의 가산 금리)이 쌓이고, 그 이자에 `max(face / state_bond_weeks, 1)` 을 더한 금액을 치러야 합니다. 국가는 `BankState::spendable` (`agents/banks.rs:283`: 국고 지갑 전체)에서 치릅니다. 치르지 못한 이자는 `interest` 에 남습니다. 치르지 못한 원금은 기록하지 않습니다. 다음 주에는 다시 한 회분만 치르면 됩니다. |
| 연체 상태 | `agents/credit_system.rs:118` `state_behind`, `:238` 에서 `Credibility::behind_now` 에 씁니다 | 어떤 행이 치러야 할 금액보다 적게 받은 주에 참입니다. 연말에 복사합니다(`economy/fiscal_year.rs:41`). |
| 국고 지갑 | `Account::BankReserve(n)` = `BankState.reserve[n]` (`agents/banks.rs:18`) | 주머니 하나입니다: 세금, 조폐 주화, 판매 대금, 국영 기업 배당, 국립 은행의 대출 자본. 목표액과 초과분: `agents/money_ledger.rs:19` `state_excess` (T1). |
| 부채 비율 | `economy/fiscal_year.rs:12` `debt_ratio`, 스냅샷 `:21` | 액면 ÷ 한도, 많아야 1000, 한도가 0이면 0. 51주차의 `finish_turn` 에서 잡습니다(`pipeline.rs:339`). `credibility.rs:363` (`fiscal_score`)이 읽습니다. |
| 긴급 청구서 (X3) | 만들어지지 않음 | 상태 필드(`economy/credibility.rs:28-31`)와 빈 껍데기(`economy/metal_purchases.rs:63` `purchases_suspended`, 항상 거짓)만 있습니다. Plan 4c의 Task 2A, 패키지 C2이며, 이 패키지 **뒤에** 옵니다. |
| 뷰 | 없음 | 국가의 부채, 발행 여력, 비율, 재정 신용을 보여 주는 뷰가 없습니다. 연 단위 공표 방식은 `views/coinage.rs` 와 `views/publications.rs:200` 입니다. 4c의 뷰는 Task 6(패키지 C4)입니다. |
| 왕실 | 없음 | 왕실 돈을 따로 가르는 계정이나 필드가 없습니다. `Coinage.sale_proceeds` (`economy/coinage.rs:76`)는 흐름을 세는 값입니다. |

주화는 다음 분개장 종류로 국고 지갑에 들어옵니다(받는 쪽 `Account::BankReserve`):

| 종류 | 위치 | 내용 |
|---|---|---|
| `Tax` | `agents/nobles.rs:211`, `:233`; `agents/purses_systems.rs:93-103`; `economy/pricing/foreign.rs:442`; `agents/share_income.rs:167-176`; `agents/income_tax.rs:273`, `:312`; `agents/merchants/job_trip.rs:188-192`; `agents/merchants/flow_requests.rs:439-457`; `agents/intermediation/arrears.rs:124-127`; `commands/travel.rs:411` | 소득세, 사치세, 주식 소득세, 채굴세, 그리고 이 종류로 내는 통행료와 관세 |
| `ShipperToll` | `agents/merchants/flow_job.rs:718-747` (수입 관세도 포함, `flow_job/imports.rs:232`); `agents/merchants/job_freight/payments.rs:226`, `:255`, `:296`; `agents/intermediation/arrears.rs:122-127` | 화물에 붙는 통행료와 관세. 관세 종류는 따로 없습니다. |
| `CompanyTax` | `agents/intermediation/tax/weekly.rs:185-194`; `agents/intermediation/custody/payment.rs:218-225` | 선납분과 잔액. 그 뒤 `Transfer` 로 `Account::CompanyTaxHold` 에 옮깁니다(`tax/allotment.rs:256`) |
| `CompanyTaxDistribution` | `agents/intermediation/tax/allotment.rs:298` | 확정 법인세 가운데 국가 몫, 보관 계정에서 옵니다 |
| `Transfer` | `tax/allotment.rs:270` (보관분 풀림); `agents/bank_system.rs:218` (국제 은행의 잉여금); `agents/private_banks/shares.rs:379` (주식 잔여분) | |
| `Fee` | `commands/licenses.rs:150`, `:228`, `:502` | 플레이어의 면허와 플레이어의 로비 |
| `LobbyFee` | `agents/policy_system.rs:318` | NPC 로비 |
| `MiningRight` | `economy/mining_rights.rs:432` | 채굴권 수수료 |
| `Mint` | `economy/coinage_system.rs:41` | 새 주화 전부 |
| `Purchase`, `MetalPurchase` | `economy/settlement/charges.rs:128-140`, `stats/journal.rs:965`; `agents/purses_systems.rs:224`; `agents/merchants/flow_requests.rs:344`, `flow_job.rs:349`; `agents/production/job/purchase.rs:203`; `economy/settlement.rs:624` | 국가가 가진 금속과 보물 묶음의 판매 대금 |
| `Dividend` | `agents/production/upkeep.rs:347`; `agents/private_banks/shares.rs:379` | 국영 기업의 배당 부담금; 재무부가 받는 우체국 은행 배당 |
| `Interest`, `Repay` | `agents/private_banks/lender.rs:373-374` | 국립 은행의 대출 |
| `Seizure`, `CollateralSeizure` | `agents/bank_seizure.rs:260-270`, `:556-572`; `agents/bank_system.rs:436-449`, `:625-628`; `agents/bank_npc.rs:245`, `:310`; `commands/licenses.rs:269-287` | 국립 은행 대출의 회수 |
| `BondIssue` | `agents/bond_desk.rs:162`; `commands/bonds.rs:138` | 채권 판매 대금, 곧바로 임금으로 나갑니다 |
| `Seeding` | `agents/seeding.rs:138`, `:164` | 시작할 때 넣는 돈 |

`SurplusLevy` (`agents/labor_market.rs:133`, `:215`)와 `RouteFee` (`agents/merchants/job_trip.rs:191` 등)는 가계에 지급되며 국고 지갑에는 닿지 않습니다. `CompanyTaxRefund` 는 국고 지갑에서 나갑니다(`tax/weekly.rs:669`, `:695`).

국고 지갑에 돈을 넣는 기장 함수는 하나가 아니라 여섯 개입니다(`stats/journal.rs`: `transfer` `:886`, `transfer_buffered` `:432`, `transfer_from_buffer` `:649`, `transfer_to_buffer` `:666`, `distribute_proceeds_as` `:965`, `ExchangeLedger::post` `:860`). 그리고 작업이 도는 동안에는 `reserve` 열 전체를 월드에서 꺼내 둡니다(`agents/production/mod.rs:302`, `agents/merchants/state.rs:114`, `agents/merchants/aggregate.rs:303`). 이 함수들은 모두 주는 쪽, 받는 쪽, 금액, 종류가 담긴 `Record` (`stats/journal.rs:109`)를 씁니다.

## 명세 수정이 필요한 곳

**리드, 2026-12-22:** SC1부터 SC7까지와 SC9는 제안대로 받아들였고, 리드가 그에 따라 개정안을 고칩니다. SC8은 사용자가 2026-12-23에 답했습니다. SC10은 리드가 2026-12-23에 받아들였습니다. SC11도 같은 날 리드의 판단으로 "그렇게 한다"는 답을 받았습니다. 패키지 C2의 일이며 여기서는 만들지 않습니다. SC12는 새로 더한 것이며 문구만의 문제입니다. 제안 문구가 곧 Task들이 만드는 내용입니다.

- **SC1 (A2, 종류 목록).** 적힌 그대로의 목록에는 국가에 닿지 않는 `SurplusLevy` 와 `RouteFee` 가 들어 있고, 없는 관세 종류가 들어 있으며, `Fee` (플레이어의 면허와 로비, `commands/licenses.rs`)가 빠져 있고, `MiningRight` 가 빠져 있습니다. 또 법인세는 보관 계정을 거쳐 네 번의 이동으로 국고 지갑에 닿는데도 `CompanyTax` 에서 `CompanyTaxRefund` 를 뺀 것이라고만 적혀 있습니다. *제안:* "세금은 `Tax`, `ShipperToll` (통행료와 관세), `Fee` 와 `LobbyFee` (면허와 로비), `MiningRight`, `CompanyTax`, `CompanyTaxDistribution`, 그리고 법인세 보관 계정에서 오는 `Transfer` 로 국고 지갑에 들어오는 모든 주화입니다. 여기서 `CompanyTaxRefund` 로, 또는 법인세 보관 계정으로 가는 `Transfer` 로 국고 지갑에서 나가는 모든 주화를 뺍니다. 세금이 아닌 것: `Mint`, `Purchase` 와 `MetalPurchase` (금속과 보물 판매), `Dividend` (국영 기업, 우체국 은행), `Interest` (국립 은행의 대출). 이것들은 모두 왕실 수입입니다. 그리고 `BondIssue`, 또 되돌아오기만 하는 돈(`Repay`, `Seizure`, `CollateralSeizure`, 그 밖의 `Transfer`)도 세금이 아닙니다." *8b절 이후(2026-12-23):* 이 목록의 "왕실 수입"은 `Dividend`, `Interest`, 조폐소의 이익만 뜻합니다. 국가가 판 금속과 세공품의 대금은 지갑 돈이고(**[User 12-13d]**), 왕실이 판 세공품의 대금은 왕실 금고의 것입니다(8b절). 둘 다 세금이 아니므로 바뀌는 한도는 없습니다.
- **SC2 (A4, "원천에서 뗀다").** 받는 순간에 나누려면 여섯 기장 함수와 병렬 작업의 지갑 칸에 갈고리를 달아야 합니다. *제안:* "한 주에 받은 세금에서 환급을 뺀 금액 가운데 `fiscal.pledge_permille` 만큼이, 그 주를 마감할 때, 다음 주의 어떤 지급보다 먼저 원리금 기금으로 들어갑니다." 그래서 담보 몫은 그 주의 지출이 끝난 뒤에 국고 지갑을 떠납니다. 지갑이 이미 그 주화를 썼다면, 치르지 못한 부분은 담보로 남아 있다가 뒤의 마감 때 지갑에서 가져갑니다(Task 6의 3단계). 그래서 한 주보다 더 늦을 수는 있어도 담보 몫을 잃지는 않습니다. 한 주의 순세금이 음수이면 뒤에 들어오는 세금에서 깎도록 이월합니다.
- **SC3 (A3, A7, "다가오는 모든 해", "정점의 해").** 국채에는 날짜가 없습니다. 매주 이자와, 액면의 `credit.state_bond_weeks` (1040)분의 1을 치릅니다. 이 일정에서는 다가오는 52주가 언제나 원리금 지급이 가장 큰 해입니다. *A3에 더할 제안 문구:* "지금의 채권에서는 다가오는 52주를 그 해로 잡습니다. 규칙 자체는 어떤 일정에도 맞게 적혀 있습니다." 뒤의 해가 결코 더 크지 않다는 것은 테스트로 증명합니다(Task 1).
- **SC4 (A6, 치르지 못한 금액).** 지금은 치르지 못한 원금을 기록하지 않습니다. 한 주 뒤에는 그 행이 다시 한 회분만 치르면 되고, 다 치른 것으로 칩니다. A6에는 그 금액이 필요합니다. *더할 제안 문구:* "기한이 왔는데 치르지 못한 원금은 보유분마다 기록해 두고(`overdue`), 다 치를 때까지 매주 전액을 치러야 합니다. 치르지 못한 이자에는 액면과 마찬가지로 그 채권의 이율로 이자가 붙습니다. 국가는 그 주의 원리금 지급 뒤에도 치르지 못한 이자나 밀린 원금이 남아 있는 바로 그 동안에만 연체 상태입니다." 그리고 "모든 세금 주화가 먼저, 통째로 거기에 간다"에 대해서는: "국가가 연체 상태인 동안에는 아무것도 지출하지 않습니다(지출과 대출의 모든 규칙에 국고 지갑이 빈 것으로 읽힙니다). 그리고 다음 주의 첫 행동인 그 주의 원리금 지급이 국가가 가진 것을 모두 가져갑니다. 국고 지갑을 거쳐 가기만 하는 남의 돈(법인세 보관분, 세금 환급, 압류 뒤 남은 돈)은 지출이 아닙니다."
- **SC5 (A5와 4c 계획의 순서).** 4c 계획(Global Constraints, "Order within a week")은 채권 원리금 지급을 신용 시스템의 `LATE + 28` 에서, 긴급 단계와 일반 지출 뒤에 하고, Task 1A는 "지난주의 `behind_now`" 를 읽습니다. A5는 원리금 지급을 맨 앞에 둡니다. *4c 계획에 대한 제안:* "국채 원리금 지급은 Environment 단계의 첫 시스템이며(`agents.debt_service`), 국고 지갑에서 지급하는 모든 시스템보다 먼저 돕니다. `behind_now` 는 그 지급의 표시이므로, E4의 보관 이동과 X3의 채권 판매를 포함해 그 주의 뒤따르는 모든 단계는 이번 주의 표시를 읽습니다." 4c 계획의 순서 줄, Task 1A의 메모, Task 2A를 이에 맞게 고칩니다(목록은 Task 9).
- **SC6 (A3과 4c 5.7, V2, D1, 4c 계획).** 4c는 한도를 정하는 몫이 바뀌지 않으며 `credit.state_debt_permille` (300)을 바꾸지 않는다고 말합니다. V2는 "한도가 0일 때" 비율을 0으로 줍니다. D1은 "부채 한도가 0인 설정"을 말합니다. *제안:* "`credit.state_debt_permille` 은 더는 한도를 정하지 않습니다. 국채의 스위치로 남습니다. 0이면 국채를 팔지 않고(코드 기본값이며 많은 테스트가 이렇게 둡니다), 다른 값이면 켜진 것입니다. 4c가 '부채 한도 0'이라고 말하는 곳은 그 스위치가 0이라는 뜻입니다." 출하 값 300은 데이터 파일에 그대로 둡니다.
- **SC7 (A1, 첫 해).** *더할 제안 문구:* "`E` 는 13주차를 마감할 때까지 0입니다. 그래서 플레이어가 새 국채를 사는 것을 포함해 모든 판매에서 발행 여력은 0입니다. 연말의 부채 비율은 그 연말에 확정된 `E` 를 씁니다."
- **SC8 (8절, 첫째 항목).** 처음 적힌 그대로는 왕실 돈을 어떤 규칙으로 쓰는지가 없었습니다. **[User 12-23]** 이 개정안 8a절의 왕실 내탕금으로 답했습니다. Task 7a와 7b가 8a절을 만듭니다. 8a절이 요구한 확인("새 주화가 금속을 판 쪽을 거쳐 경제에 닿는지")의 답은 Task 7a 첫머리에 있습니다. 새 주화는 전부 국고 지갑으로 들어오며, 조폐소의 이익만 왕실 금고로 옮깁니다.
- **SC9 (A4, 필요보다 많은 기금).** *더할 제안 문구:* "기금이 다음 52주에 치를 원리금보다 많이 가진 부분은 그 주를 마감할 때 국고 지갑으로 돌아갑니다. 부채가 없어지면 기금 전부가 돌아갑니다."
- **SC10 (4m의 Y2와 W2a가 8a절과 부딪침; 2026-12-23에 받아들임).** 4m Y2(와 4b C5)는 "새 주화는 국가 지갑에 들어간다"고 하고, W2a는 비축 목표를 채운 국가가 "지갑의 주간 초과분"의 `treasure.crown_permille` 를 세공품에 쓴다고 합니다. *Y2 제안:* "새 주화는 조폐소의 이익을 뺀 만큼 국가 지갑에 들어가고, 그 이익은 왕실 금고에 들어갑니다. 조폐소의 손실은 지갑이 집니다." *W2a 제안:* "비축 목표를 채웠고 지갑이 목표액 아래가 아닌 국가는 매주 왕실 금고의 `treasure.crown_permille` 를 세공품에 씁니다." 지갑의 초과분을 그대로 기준으로 두면 궁정 지출이 왕실 자신의 수입이 아니라 세금을 따라가게 됩니다. 값 50은 바꾸지 않습니다.
- **SC11 (4c X3a가 8b절과 부딪침; 2026-12-23에 리드의 판단으로 받아들임, 패키지 C2의 일이며 여기서는 만들지 않음).** X3a는 상한이 걸린 비축 금속으로 다음 긴급 비용을 다 대지 못할 때 왕실의 세공품을 내놓습니다. 국가가 빌리기 전에 먼저 팔게 하려는 규칙입니다. 8b절에서는 왕실의 세공품을 판 주화가 왕실 금고로 가고, 금고는 지갑이 목표액에 모자란 금액에 연체금을 더한 만큼만 줍니다. 그래서 목표액을 채운 지갑은 그 비용에 쓸 돈을 받지 못하고, 비용을 위해 세공품을 팔았는데도 빌리게 됩니다. *X3a 제안:* "긴급 상황에서 왕실 금고는 그 주의 비용 가운데 지갑의 초과분이 대지 못하는 부분을, 국채를 팔기 전에 `CrownGrant` 로 줍니다." 국가 자신의 금속과 세공품을 판 주화는 X3a가 말하는 대로 국고 지갑으로 가므로 교부가 필요 없습니다. 이 패키지의 코드는 여기에 기대지 않습니다. 지금은 왕실의 보물을 내놓는 규칙이 없습니다(`treasure::offer` 는 가계와 귀족에 대해서만 부릅니다, `treasure.rs:271`).
- **SC12 (8a절이 8b절과 부딪침, 문구).** 8a절은 아직 "금속과 보물을 판 주화는 보통의 지갑 돈으로 남는다"고 하는데, 8b절은 왕실 자신의 세공품을 판 주화를 왕실 금고로 보냅니다. *8a절 제안:* "**국가가** 판 금속과 세공품의 주화는 보통의 지갑 돈으로 남습니다. 왕실이 파는 것은 8b절을 봅니다." 이 계획은 8b절에 따라 썼습니다.

만들 것이 없어서 만들지 않는 것: A10의 가격("그 이율로 할인한 이자표와 액면"). 엔진에서 채권은 액면으로 사고팔며, 가격 시계열은 범위 밖입니다(개정안 5절).

## 이 계획의 결정

| 규칙 | 결정 |
|---|---|
| A1 | `Fiscal::expected[n]`. 턴 12를 마감할 때까지 0, 그 뒤 `receipts_year × 4`. 매 51주차를 마감할 때: `expected_receipts(E, R, keep)`, `R` = 그 해의 순세금. 그런 다음 그 해의 집계 값을 지웁니다. 재정 뷰가 공표합니다. |
| A2 | `receipt_class(kind, payer)`. `TransferKind` 에 대한 `match` 에 와일드카드 갈래가 없습니다. 새 종류는 분류를 받을 때까지 컴파일되지 않습니다. `Unexpected` 로 분류된 종류가 국고 지갑에 닿으면 실행 테스트가 실패합니다. |
| A3 | `state_service_due(world, config, nation, extra)`: 연체금에, 그 국가의 행마다 액면에서 연체 원금을 뺀 금액에 대해 엔진이 그 행에 매기는 그대로 엔진 자신의 `weekly_accrual` 로 52주를 모의 계산한 값을 더합니다. `extra` 는 판매가 더할 액면을 보유자별로 적은 것입니다. `state_room` = 창구가 나누는 그대로 사는 쪽에 나누었을 때 원리금 지급이 `pledge_cap(E, pledge)` 안에 머무는 가장 큰 추가 액면. 연체 상태일 때, 지금처럼 판매에 대해 신용 경색일 때, 스위치가 0일 때는 0입니다. |
| A4 | 기금 = `Account::DebtFund(n)`, 잔액 `Fiscal::fund[n]`. 주를 마감할 때 그 주 순세금의 담보 몫(pledge)이 국고 지갑 → 기금으로 옮겨집니다. 기금의 목표액(`state_service_due(.., &[])`)까지만 옮깁니다. 마감은 분기의 분개장이 보관소로 옮겨지기 전(`finish:stats` 앞)에 돕니다. |
| A5 | `DebtServiceSystem`, `core.commands` 앞의 `SimPhase::Commands` (최종 리뷰 1, 지적 4; 처음 계획은 `Environment`), 순서 `i32::MIN`: 생산, 시장, 긴급 단계, 모든 지출보다 앞입니다. 돈의 출처 순서: 기금; 목표액 위의 국고 지갑; 0까지의 국고 지갑. 왕실 금고는 출처가 아닙니다. 그 주화는 국고 지갑에 교부된 뒤에 빚을 치릅니다(8a절). 이 모두를 합쳐도 모자라면, 보유자들은 있는 돈을 그 주에 각자 받아야 할 금액에 비례해 나눕니다(리드, 2026-12-22: 계약은 보유자 사이에 평등합니다). |
| A6 | `BondTable` 에 `overdue` 가 생깁니다. 국가의 연체금 = 원리금 지급 뒤 그 국가 행들의 Σ `interest + overdue`. 연체금이 남아 있는 동안: `behind_now` = 1 이고, `BankState::debt_hold[n]` 이 `spendable` 을 0으로, `state_excess` 를 ≤ 0 으로 만듭니다. 국고 지갑에서 지출하는 모든 규칙이 이 둘 가운데 하나를 읽습니다. 국채를 되팔면 연체 원금도 액면과 함께 옮겨집니다. |
| A7 | 연말 스냅샷에서 `debt_ratio(service_due, expected, pledge)` 가 액면 ÷ 한도를 대신합니다. |
| A8 | X3은 아직 만들어지지 않았습니다. 이 계획은 Task 2A에 입력을 줍니다: `state_room`, `raw_state_excess`, 그리고 SC5의 순서. |
| A9 | `sell_state_bonds` 는 발행 여력 말고는 바뀌지 않습니다. |
| A10 | 국가별 `FiscalView`, 매 해를 마감할 때 확정합니다. |
| 8a절 | `Account::CrownPurse(n)`, 잔액 `Fiscal::crown[n]`. 들어오는 것: 조폐소의 이익, 국영 기업과 우체국 은행의 배당, 국립 은행 대출의 이자. 나가는 것: 궁정의 세공품(W2a)과 주간 교부 `TransferKind::CrownGrant`. 교부는 주를 마감할 때 `min(목표액까지 지갑에 모자란 금액 + 연체금, 금고)` 입니다. |
| 8b절 | 국가마다 세공품의 보유분이 둘입니다. 궁정이 왕실 금고로 산 것은 `Treasure::crown` (`Holder::Crown`, 계정 `CrownPurse(n)`), 국가의 것은 새 `Treasure::state` (`Holder::State`, 계정 `BankReserve(n)`)입니다. 이 패키지에는 어느 쪽에서도 파는 규칙이 없습니다. |

설정 키(모두 [Draft]), 새 `FiscalConfig` (`SimulationConfig::fiscal`) 안에 둡니다:

| 키 | 기본값 | 규칙 |
|---|---|---|
| `fiscal.expect_keep_permille` | 500 | A1, λ |
| `fiscal.pledge_permille` | 250 | A3, A4 |

둘 다 0..=1000 밖이면 거부합니다. `data/free/config.csv` 나 `data/fullscale/config.csv` 에는 적지 않습니다(`credibility.*` 키를 적지 않는 것과 같습니다). 그래서 데이터 해시는 움직이지 않습니다. 키가 아니라 상수인 것: `FIRST_ESTIMATE_WEEKS = 13`, `YEAR_WEEKS = 52`.

저장: 새 섹션 `economy.fiscal` 버전 1; `agents.bonds` 버전 2 (`overdue`); `economy.treasure` 버전 2 (`state`); 계정 태그 23 (`DebtFund`)과 24 (`CrownPurse`), 이체 종류 태그 47 (`CrownGrant`). 21과 22는 4c의 비축분을 위해 남겨 둡니다(`2026-12-14-plan4-execution.md:134`). `economy.credibility` 는 버전 1에 머뭅니다(열이 같고, `year_end_debt_ratio` 는 범위 0..=1000을 유지합니다). `agents.banks` 는 바뀌지 않습니다. `debt_hold` 는 저장하지 않습니다. `FORMAT_VERSION` (`fes-save/src/lib.rs:9`)과 `STATS_VERSION` (`stats/save.rs:35`)은 바꾸지 않습니다(`STATS_VERSION` 은 24 그대로). 계정과 종류의 태그는 통계 섹션에 기록되지만(`wire_enum!`, `stats/save.rs:900-921`), 새 태그는 더하기만 합니다. 옛 태그의 뜻도 바이트도 바뀌지 않으며, 이 패키지 이전의 저장은 `agents.bonds` 버전 2가 거부합니다.

## 파일 지도

| 파일 | 맡은 일 |
|---|---|
| `engine/fes-data/src/config/fiscal.rs` (신규), `config/fields.rs`, `config/defaults.rs`, `config/mod.rs` | `FiscalConfig`, 기본값, 파서와 범위 검사 |
| `engine/fes-sim/src/economy/fiscal_math.rs` (신규) | Task 1의 순수 공식 |
| `engine/fes-sim/src/economy/fiscal.rs` (신규) | `Fiscal` 컴포넌트와 저장 섹션; `receipt_class`; `close_week` |
| `engine/fes-sim/src/agents/debt_service.rs` (신규) | `DebtServiceSystem`: 국채 원리금 지급, 연체금, 보류 |
| `agents/credit_system.rs` | 국가 행이 `service_bonds` 에서 빠집니다; `state_service_due`, `state_room`; `state_debt_limit` 삭제 |
| `agents/credit.rs`, `agents/bond_desk.rs`, `commands/bonds.rs`, `agents/private_banks/invest.rs`, `simulation.rs` | `BondTable::overdue`, 버전 2; 판매를 나누는 규칙(`allotment`); 액면과 연체 원금을 함께 옮기는 되팔기(`move_holding`); 불러올 때의 검사 |
| `agents/state_projects.rs`, `economy/metal_purchases.rs` | 지금은 지갑을 그대로 읽는 두 지출 자리가 보류를 거칩니다 |
| `agents/banks.rs`, `agents/money_ledger.rs` | `debt_hold`, `spendable`; `state_excess`, `raw_state_excess` |
| `stats/account.rs`, `stats/journal.rs`, `stats/save.rs`, `stats/save/validation.rs`, `agents/intermediation/state.rs`, `agents/seeding.rs`, `agents/ledger.rs`, `agents/finance_system.rs`, `stats/write_guard_tests.rs` | 두 계정 종류 |
| `economy/fiscal_year.rs`, `pipeline.rs` | `finish:stats` 앞의 주 마감; 연말 스냅샷의 새 비율 |
| `economy/coinage_system.rs`, `agents/production/upkeep.rs`, `agents/private_banks/shares.rs`, `agents/private_banks/lender.rs`, `economy/treasure_demand.rs`, `stats/cash_tables.rs` | 왕실 수입을 왕실 금고에 넣고 교부의 종류를 둡니다(Task 7a). 궁정의 세공품 값을 거기서 치릅니다(Task 7b) |
| `economy/treasure.rs`, `economy/metal_flows.rs`, `views/metals.rs`, `stats/office/metal_year.rs`, `examples/metals_report.rs` | 왕실의 보유분 옆에 두는 국가의 세공품 보유분(Task 7b) |
| `views/fiscal.rs` (신규), `views.rs`, `views/publications.rs` | `FiscalView` (엔진만. 웹 타입과 샘플은 패키지 C4에서 4c의 다른 뷰와 함께 만듭니다) |
| `engine/fes-sim/tests/fiscal_math.rs`, `fiscal_state.rs`, `fiscal_service.rs`, `fiscal_views.rs`, `tests/common/fiscal.rs` (신규), `tests/main.rs`, `tests/money_long.rs` | Task마다 이름을 적은 테스트 |
| `engine/fes-sim/examples/coinage_report.rs` | `state_debt_limit` 대신 새 비율을 읽습니다 |

---

### Task 0: 기준을 확정하고 이음매를 확인합니다

**목표:** 올바른 트리에서 시작하고, 설계가 기대고 있는 네 가지 사실을 확인합니다.

- [ ] **Step 1:** 합쳐진 트리에서 브랜치를 만듭니다: C1이 합쳐진 뒤의 `origin/claude/plan4a-impl` 입니다. 그 커밋을 보고서에 적습니다. 이 계획의 줄 번호는 `a2f8606e` 기준입니다. 코드를 쓰기 전에 이 Task를 합쳐진 트리에 대고 다시 읽습니다. 개정안은 C1 트리에 없습니다. 합쳐진 트리에 `Docs/superpowers/specs/2026-12-22-state-bond-tax-anticipation-design.md` 가 없으면, `origin/claude/stats-formulas-design` 에서 그 파일을 고친 마지막 커밋으로 읽고(`git log -1 origin/claude/stats-formulas-design -- <파일>`. 이 글을 쓸 때는 `b799dd46` 입니다), 그 커밋도 적습니다.
- [ ] **Step 2:** 다음을 확인하고, 파일과 줄을 보고서에 적습니다. (a) `finish:operating_arrears` 뒤, `finish:stats` (`pipeline.rs:327`) 앞에는 분개장에 그 턴의 모든 `Record` 가 아직 남아 있습니다. `close_week` 가 들어갈 자리입니다. 분기 말(`turn % 13 == 12`)에는 `finish:stats` 가 분개장을 보관소로 옮기고 비웁니다(`stats/aggregate.rs:1093-1112`, `stats/save/journal_archive.rs:326`). 그리고 `finish:stats` 부터 뒤에 도는 것(`finish:dispatch`, `finish:news`, `finish:utilisation_quarter`, 스냅샷, `sync_group_claims`, `turn_opening::reset`)은 국고 지갑의 주화를 옮기지 않습니다. (b) `SimPhase::Environment` 의 첫 시스템 앞에서 국고 지갑이 치르는 것은 다음뿐입니다: 국채를 판 돈을 임금으로 넘기는 것(`BuyBond::apply`, `commands/bonds.rs:153-162`), 압류한 배를 팔고 남은 돈(`commands/licenses.rs:331`), 플레이어가 국립 은행에서 받는 정책 대출(`commands/bank.rs:275`, `state_excess` 로 막힙니다), 각본의 이자 지급(`scenario/script.rs:561`, `spendable` 로 막힙니다), 플레이어가 산 국가 소유 물건에 붙는 시장 요금(`MarketCommission`, `StorageFee`. `turn_opening::start_systems` 가 열려 있는 구매를 정산합니다. `agents/receipts/window.rs:97`, `economy/settlement/charges.rs:104-125`). 이 요금은 바로 그 판매의 대금에서 뗍니다. `Environment` 보다 먼저 도는 시스템은 `SimPhase::Commands` (`commands/mod.rs:157`, `agents/travel.rs:25`)와 `SimPhase::Lod` (`agents/lod_system.rs:89`)의 것이고, 여기 적은 명령 말고는 어느 것도 국고 지갑에서 지급하지 않습니다. `begin_turn` 은 모든 시스템보다 먼저 돕니다. (c) 위에 적은 모든 기장 함수가 국고 지갑에 돈이 들어올 때 `Record` 를 씁니다. (d) 이 계획의 모든 `file:line` 을 합쳐진 트리에 대고 확인합니다. 자리가 옮겨졌거나 코드가 바뀐 것은 새 위치와 함께 모두 적습니다. `agents/banks.rs`, `agents/credit_system.rs`, `economy/credibility.rs`, `economy/fiscal_year.rs`, `tests/common/credibility.rs` 의 변경이 여기 Task가 딛고 서는 부분을 건드리면, 그 Task를 시작하기 전에 플래너에게 알립니다.
- **최종 리뷰 1, 지적 4로 변경 (2026-12-23):** `agents.debt_service` 는 `SimPhase::Commands`, 순서 `i32::MIN` 으로 `core.commands` 앞에서 실행됩니다. 따라서 원리금 지급은 (b)에 적힌 플레이어 명령보다도 앞섭니다. 이 계획에서 이 시스템을 `SimPhase::Environment` 라고 한 곳은 `Commands` 로 읽습니다.
- [ ] **Step 3:** (a)나 (c)가 맞지 않거나, (b)에서 목록에 없는 지급이 나오면 멈추고 플래너에게 보고합니다. Task 3, 5b, 5c, 6, 7a, 7b가 거기에 기대고 있습니다.

### Task 1: 설정 키와 순수 공식

**목표:** A1, A3, A4, A7, A10의 모든 수치를 월드 없는 함수로 만듭니다.

명세: A1, A3, A4, A7, A10.

**파일:**
- 새로 만듦: `engine/fes-data/src/config/fiscal.rs`, `engine/fes-sim/src/economy/fiscal_math.rs`
- 수정: `fes-data/src/config/fields.rs` (`CredibilityConfig` 옆, `:40-64`, 멤버는 `:427`), `config/defaults.rs` (본보기 `:562`), `config/mod.rs` (`apply` 호출, 본보기 `:162`), `fes-sim/src/economy/mod.rs`
- 테스트: `engine/fes-sim/tests/fiscal_math.rs` (`tests/main.rs` 에 `mod` 줄을 넣습니다), `engine/fes-data/tests/config.rs`

**인터페이스:**
- 제공:

```rust
// fes-data
pub struct FiscalConfig { pub expect_keep_permille: i64, pub pledge_permille: i64 }   // 500, 250

// economy/fiscal_math.rs
pub const FIRST_ESTIMATE_WEEKS: i32 = 13;
pub const YEAR_WEEKS: i64 = 52;
pub fn first_estimate(received_13_weeks: i64) -> i64;                     // max(received, 0) × 4
pub fn expected_receipts(prev: i64, received: i64, keep: i64) -> i64;     // (prev × keep + max(received, 0) × (1000 − keep)) / 1000
pub fn pledge_cap(expected: i64, pledge: i64) -> i64;                     // expected × pledge / 1000
/// 줄어드는 보유분의 한 해: 매주 이자 `accrual(face)` 와 원금 `max(face / weeks, 1)`
/// (액면이 0이면 0). (52주의 원리금 지급, 남은 액면)을 돌려줍니다.
pub fn service_year(face: i64, weeks: i64, accrual: impl Fn(i64) -> i64) -> (i64, i64);
/// `service(extra) <= cap` 인 가장 큰 추가 액면. `service` 는 인자가 커질 때 줄어들면 안 됩니다. service(0) > cap 이면 0.
pub fn largest_face(cap: i64, upper: i64, service: impl Fn(i64) -> i64) -> i64;   // 0..=upper 에서 이진 탐색
pub fn debt_ratio(service_due: i64, expected: i64, pledge: i64) -> i64;   // service_due <= 0 이면 0; cap 이 0이면 1000; 아니면 min(1000, service_due × 1000 / cap)
pub fn tax_cover(service_due: i64, expected: i64, pledge: i64) -> Option<i64>;   // service_due <= 0 이면 None; 아니면 cap × 1000 / service_due, 천분율
/// 그 주의 담보 몫: `pending` 은 지금까지 이월된, 아직 담보로 떼지 않은 순세금(음수일 수 있음), `net` 은 그 주의 순세금.
/// (기금에 넣을 주화, 다음으로 이월할 pending, 다음으로 이월할 천분율 나머지)를 돌려줍니다.
pub fn pledge_part(pending: i64, net: i64, pledge: i64, remainder: i64, fund_need: i64) -> (i64, i64, i64);
/// `available` 주화로 `owed` 를 치를 때 각 보유분이 받는 금액: 충분하면 전부. 아니면
/// `available × owed[i] / Σ owed` 를 내림한 값이고, 남는 주화는 그 나눗셈의 나머지가 가장 큰 보유분부터
/// 하나씩 줍니다. 나머지가 같으면 번호가 낮은 쪽이 먼저입니다. 몫의 합은 min(available, Σ owed) 이고,
/// Σ owed 가 0이면 모두 0입니다.
pub fn share_shortfall(owed: &[i64], available: i64) -> Vec<i64>;
```

- `pledge_part`: `pool = pending + net`. `pool <= 0` 이면 → `(0, pool, remainder)`. 아니면 `raw = pool × pledge + remainder`; `want = raw / 1000`; 주화 = `min(want, max(fund_need, 0))`; 새 나머지는 `want` 전부를 가져갔을 때 `raw % 1000` 이고 그렇지 않으면 0입니다. 다음으로 이월하는 pending은 0입니다.
- `share_shortfall` 은 `i128` 로 곱합니다. `available × owed[i]` 가 `i64` 를 넘을 수 있습니다.

- [ ] **Step 1: 실패하는 순수 테스트를 씁니다** (`tests/fiscal_math.rs`)

```rust
#[test] fn first_estimate_is_four_quarters()       { assert_eq!(first_estimate(250), 1000); assert_eq!(first_estimate(-5), 0); }
#[test] fn expectation_is_adaptive()               { assert_eq!(expected_receipts(1000, 2000, 500), 1500); assert_eq!(expected_receipts(1000, 2000, 1000), 1000); assert_eq!(expected_receipts(1000, 2000, 0), 2000); assert_eq!(expected_receipts(1000, -300, 500), 500); }
#[test] fn pledge_cap_is_a_quarter_of_e()          { assert_eq!(pledge_cap(4000, 250), 1000); assert_eq!(pledge_cap(0, 250), 0); }
#[test] fn service_year_sums_interest_and_parts()  { let (s, left) = service_year(1040, 1040, |_| 0); assert_eq!((s, left), (52, 988)); assert_eq!(service_year(0, 1040, |f| f).0, 0); }
#[test] fn a_later_year_is_never_larger() {        // SC3, 액면 1, 37, 1040, 5200, 1_000_000 과 이율 0, 40, 140 천분율에 대해
    // accrual = |f| f * rate / 1000 / 52; (y1, left) = service_year(face, 1040, accrual); (y2, _) = service_year(left, 1040, accrual); assert!(y2 <= y1);
}
#[test] fn service_grows_with_the_face()           // 같은 격자에 대해: service_year(f + 1, ..).0 >= service_year(f, ..).0
#[test] fn largest_face_fits_and_one_more_does_not() {   // service = |x| service_year(500 + x, 1040, accrual).0, cap 은 0부터 2000까지 97씩
    // let f = largest_face(cap, cap * 1040, service); assert!(service(f) <= cap || f == 0); assert!(service(f + 1) > cap);
}
#[test] fn largest_face_is_zero_when_already_over() { assert_eq!(largest_face(10, 10_400, |x| 11 + x), 0); }
#[test] fn zero_cases_of_the_ratio()               { assert_eq!(debt_ratio(0, 0, 250), 0); assert_eq!(debt_ratio(0, 4000, 250), 0); assert_eq!(debt_ratio(1, 0, 250), 1000); assert_eq!(debt_ratio(500, 4000, 250), 500); assert_eq!(debt_ratio(5000, 4000, 250), 1000); assert_eq!(debt_ratio(1, 4000, 0), 1000); }
#[test] fn tax_cover_is_shown_only_with_debt()     { assert_eq!(tax_cover(0, 4000, 250), None); assert_eq!(tax_cover(500, 4000, 250), Some(2000)); assert_eq!(tax_cover(500, 0, 250), Some(0)); }
#[test] fn pledge_takes_its_share_and_carries_the_rest() {
    assert_eq!(pledge_part(0, 10, 250, 0, 1_000), (2, 0, 500));   // 2.5 주화: 지금 2, 반 주화는 이월
    assert_eq!(pledge_part(0, 10, 250, 500, 1_000), (3, 0, 0));
    assert_eq!(pledge_part(0, 1000, 250, 0, 100), (100, 0, 0));   // 기금에 100만 필요합니다
    assert_eq!(pledge_part(0, 1000, 250, 0, 0), (0, 0, 0));       // 부채 없음: 아무것도 떼어 두지 않습니다
    assert_eq!(pledge_part(0, -40, 250, 7, 1_000), (0, -40, 7));  // 환급이 있는 주
    assert_eq!(pledge_part(-40, 100, 250, 0, 1_000), (15, 0, 0)); // 환급을 먼저 상계합니다
}
#[test] fn a_shortfall_is_shared_in_proportion() {
    assert_eq!(share_shortfall(&[30, 20, 10], 30), vec![15, 10, 5]);
    assert_eq!(share_shortfall(&[5, 3], 100), vec![5, 3]);          // 충분함: 각자 전액을 받습니다
    assert_eq!(share_shortfall(&[1, 1, 1], 2), vec![1, 1, 0]);      // 나머지가 같음: 낮은 행이 먼저
    assert_eq!(share_shortfall(&[10, 10, 1], 2), vec![1, 1, 0]);    // 20/21 과 20/21 이 2/21 보다 큽니다
    assert_eq!(share_shortfall(&[0, 7], 3), vec![0, 3]);
    assert_eq!(share_shortfall(&[4, 4], 0), vec![0, 0]);
    assert_eq!(share_shortfall(&[0, 0], 5), vec![0, 0]);            // 받을 것이 없음: 0으로 나누지 않습니다
    assert!(share_shortfall(&[], 5).is_empty());
}
#[test] fn shares_never_exceed_what_is_owed_and_use_every_coin()   // 보유분 3개에서 6개, available 0..=Σ owed + 3 의 격자: part[i] <= owed[i]; Σ part == min(available, Σ owed)
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features -E 'test(/^fiscal_math::/)'` 를 돌립니다. 기대 결과: 컴파일되지 않습니다(`fiscal_math` 없음).
- [ ] **Step 3:** 위 시그니처대로 `fiscal_math.rs` 를 구현합니다. 다시 돌립니다. 기대 결과: 모두 통과합니다.
- [ ] **Step 4:** `fes-data/tests/config.rs` 에 `credibility_config_out_of_range_is_refused` (`fes-sim/tests/credibility_state.rs:468`)를 본보기로 삼아 다음을 더합니다. `fiscal_config_out_of_range_is_refused` (각 키가 −1과 1001이면 오류이고, 0과 1000은 불러와집니다)와 `fiscal_keys_default_when_absent` (500, 250). `FiscalConfig`, 그 기본값, `config/fiscal.rs` 를 구현합니다. `cargo nextest run -p fes-data --all-features -E 'test(/fiscal/)'` 를 돌립니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 커밋합니다(`fes-data/src/config/{fiscal,fields,defaults,mod}.rs`, `fes-data/tests/config.rs`, `fes-sim/src/economy/{fiscal_math,mod}.rs`, `fes-sim/tests/{fiscal_math,main}.rs`).

### Task 2: `Fiscal` 컴포넌트와 두 계정

**목표:** 기금과 왕실 금고가 주화를 담는 계정으로 존재하고, 주화의 모든 합계에 들어가며, 저장됩니다. 아직은 아무것도 거기에 돈을 넣지 않습니다.

명세: A4 (따로 된 계정으로서의 기금), 8절 첫째 항목.

**파일:**
- 새로 만듦: `economy/fiscal.rs`, `tests/fiscal_state.rs`, `tests/common/fiscal.rs`
- 수정: `stats/account.rs` (`:14` enum; `sector` `:81-106` → S13; `node` `:110-157` 은 `:125` 의 `BankReserve` 처럼; `spendable` `:175` → `None`, 이 주화는 `Account::spendable` 을 통해서는 결코 쓰지 않습니다; `balances` `:240-313`), `stats/journal.rs` (`balance_mut` `:801-848`), `stats/save.rs` (`wire_enum!(Account)` `:900-907`: 23, 24), `stats/save/validation.rs` (`:36-66`, 범위는 `:44` 의 `BankReserve` 처럼), `agents/intermediation/state.rs` (`:82` 쓰기, `:112` 읽기), `agents/seeding.rs` (`other_money` `:57-108`), `agents/ledger.rs` (`:60-80`), `agents/finance_system.rs` (`:94`: `BankReserve` 와 같은 갈래; 그리고 `nation_reserve` 를 더하는 곳 `:117-128` 에 기금과 왕실 금고를 더합니다. 그래서 국고 지갑 → 기금 이동은 어떤 공표 합계도 바꾸지 않습니다), `stats/write_guard_tests.rs` (`CASH_FIELDS` `:4-15`: `fund`, `crown`), `agents/mod.rs` (`:185`: `BondTable` 옆에 `Fiscal` 추가), `lib.rs` (`TURN0_KEYS` `:56`: `"economy.fiscal"`)

**인터페이스:**
- 제공:

```rust
// stats/account.rs
Account::DebtFund(i32),     // 태그 23: 국가가 채권 원리금 지급을 위해 떼어 둔 주화
Account::CrownPurse(i32),   // 태그 24: 왕실 자산의 수입

// economy/fiscal.rs: 키 "economy.fiscal", 버전 1; 모든 열은 국가별
pub struct Fiscal {
    pub fund: Vec<i64>,              // DebtFund 의 잔액
    pub crown: Vec<i64>,             // CrownPurse 의 잔액
    pub expected: Vec<i64>,          // E (A1)
    pub receipts_year: Vec<i64>,     // 진행 중인 해의 순세금; 한 해 안에서는 음수일 수 있습니다
    pub last_receipts: Vec<i64>,     // 방금 끝난 해의 R
    pub pending: Vec<i64>,           // 이월된, 아직 담보로 떼지 않은 순세금 (pledge_part)
    pub remainder: Vec<i64>,         // 이월된 천분율 나머지, 0..=999
    pub arrears: Vec<i64>,           // 마지막 원리금 지급 뒤 그 국가 행들의 Σ interest + overdue
    pub paid_from_fund: Vec<i64>,    // 올해 치, 뷰를 위한 값; 다음 다섯도 같습니다
    pub paid_from_excess: Vec<i64>,
    pub paid_under_target: Vec<i64>,
    pub crown_received: Vec<i64>,    // CrownPurse 에 들어온 금액
    pub crown_granted: Vec<i64>,     // 국고 지갑으로 간 CrownGrant
    pub crown_spent: Vec<i64>,       // 궁정 비용
    pub published: Vec<FiscalYear>,  // 국가마다 하나, 해를 마감할 때 확정합니다 (Task 8)
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FiscalYear {
    pub year: i32,                 // 수치를 확정한 해; 첫 공표 전에는 −1
    pub expected: i64,             // E
    pub receipts: i64,             // 방금 끝난 해에 받은 세금 (첫 공표 때는 처음 13주)
    pub service_due: i64,          // state_service_due(.., &[]): 연체금과 다가오는 52주
    pub pledge_cap: i64,
    pub fund: i64,
    pub tax_cover: Option<i64>,    // 천분율; 부채가 없으면 None
    pub room: i64,
    pub debt_ratio: i64,           // 천분율
    pub arrears: i64,
    pub weeks_behind: i32,         // Credibility::last_behind_weeks
    pub paid_from_fund: i64, pub paid_from_excess: i64, pub paid_under_target: i64,
    pub crown_received: i64, pub crown_granted: i64, pub crown_spent: i64,
}
impl Fiscal { pub fn new(nations: usize) -> Self; pub fn nation_count(&self) -> usize; }
// new: 모든 열은 0이고 published[n] = FiscalYear { year: -1, ..Default::default() }.
// 저장 형식: 모든 열을 펼쳐서 국가마다 값 하나; `published` 는 FiscalYear 의 필드마다 펼친 열 하나, 구조체의 순서대로,
// `tax_cover` 는 i64 이고 None 은 -1.
// read 가 거부하는 것: 1이 아닌 버전; 음수인 fund, crown, expected, arrears, paid_*, crown_*; 0..=999 밖의 remainder;
// published 에서는 -1 보다 작은 year 나 tax_cover, 0..=1000 밖의 debt_ratio, `receipts` 말고 음수인 필드

// tests/common/fiscal.rs
pub fn give_expected(sim: &mut Simulation, nation: usize, expected: i64);              // Fiscal::expected 를 설정합니다
pub fn fund_of(sim: &Simulation, nation: usize) -> i64;
pub fn wallet_of(sim: &Simulation, nation: usize) -> i64;
pub fn drain_wallet(sim: &mut Simulation, nation: usize) -> i64;                       // 분개장 이체 국고 지갑 → 테스트 자신의 그룹, 그 주화를 돌려줍니다
pub fn pay_tax(sim: &mut Simulation, nation: usize, coins: i64);                       // 돈을 넣어 둔 테스트 그룹 → 국고 지갑 분개장 이체, TransferKind::Tax
pub fn add_state_bond(sim: &mut Simulation, nation: usize, holder: i32, face: i64);    // BondTable::add(!nation, holder, face)
pub fn state_rows(sim: &Simulation, nation: usize) -> Vec<(i64, i64, i64)>;            // (face, interest, overdue)
```

- [ ] **Step 1: 실패하는 테스트를 씁니다** (`tests/fiscal_state.rs`)

```rust
#[test] fn the_fund_and_the_purse_start_empty()            // 모든 국가: fund 0, crown 0, expected 0, arrears 0
#[test] fn coins_in_the_fund_and_the_purse_are_counted() { // transfer(wallet → DebtFund(0), 70, InternalFunding) 과 (wallet → CrownPurse(0), 30, InternalFunding):
    // 각각 그 금액을 돌려줍니다; assert_conserved 가 성립합니다; Account::balances 가 둘 다 70과 30으로 내놓습니다; 국가의 공표 통화 합계는 바뀌지 않습니다
}
#[test] fn the_fund_is_not_spendable()                     // Account::DebtFund(0).spendable(world) == None; 국가 0의 state_excess 가 정확히 70 + 30 만큼 줄었습니다
#[test] fn fiscal_is_saved_and_loaded()                    // 모든 열을 범위 안의 서로 다른 값으로 설정: assert_saved_and_loaded; 불러온 뒤 구조체 전체가 같습니다
#[test] fn a_save_with_a_bad_fiscal_section_is_refused()   // fund −1, remainder 1000, arrears −1: 각각 거부됩니다; 망가뜨리지 않은 저장은 불러와집니다
#[test] fn the_new_accounts_round_trip_in_the_journal()    // 각 계정을 받는 쪽으로 한 레코드가 태그 23과 24로 저장되고 불러와집니다
```

- [ ] **Step 2:** `cargo nextest run -p fes-sim --all-features -E 'test(/^fiscal_state::/)'` 를 돌립니다. 기대 결과: 컴파일되지 않습니다.
- [ ] **Step 3:** 계정과 컴포넌트를 구현합니다. 컴파일러가 강제로 짚어 주는 곳이 있습니다(`sector`, `node`, `balance_mut`, `wire_enum!`, validation, `intermediation/state.rs:82`). 강제되지 **않는** 곳은 `intermediation/state.rs:112`, `Account::spendable`, `Account::balances`, `seeding.rs`, `ledger.rs`, `finance_system.rs`, `CASH_FIELDS` 입니다. 위 목록대로 하나씩 합니다.
- [ ] **Step 4:** Step 1의 테스트를 돌리고, 이어서 `-E 'test(/^(coin_conservation|credibility_properties|start_money|world_state|serde_roundtrip)::/) | test(/write_guard_tests/) | test(/identity_tests/)'` 를 돌립니다. 기대 결과: 통과합니다(`start_money.rs:60-117` 은 손으로 합계를 냅니다. 두 계정이 0으로 시작하므로 그대로 성립합니다).
- [ ] **Step 5:** 커밋합니다.

### Task 3: 무엇이 세금인가, 그 해의 세수, 그리고 `E`

**목표:** 국고 지갑에 들어오는 모든 주화에 결정된 분류가 있습니다. 그 해의 순세금을 셉니다. `E` 는 첫 해 규칙으로, 그리고 새해마다 확정합니다.

명세: A1, A2 (SC1, SC7대로).

**파일:**
- 수정: `economy/fiscal.rs`, `pipeline.rs` (`fiscal::close_week` 를 `finish:fiscal_week` 라는 따로 된 단계로 넣습니다. `finish:operating_arrears` 로 끝나는 블록 뒤, 그 `if let Some(nodes)` 바깥, `finish:stats` `:327` 앞입니다. `snapshot_year_end` 는 지금 자리에 둡니다)
- 테스트: `tests/fiscal_state.rs`

**인터페이스:**
- 사용: `Fiscal`, `first_estimate`, `expected_receipts`, `FIRST_ESTIMATE_WEEKS` (Task 1, 2).
- 제공:

```rust
// economy/fiscal.rs
pub enum ReceiptClass { Tax, Crown, Sale, Debt, Return, Opening, Unexpected }
/// 국가의 국고 지갑에 들어오는 주화의 분류. `match kind` 에는 와일드카드 갈래가 없습니다.
pub fn receipt_class(kind: TransferKind, payer: Account) -> ReceiptClass;
/// 국고 지갑에서 나가는 주화 가운데, 되돌려 주거나 보관되는 세금인 것.
pub fn is_tax_outflow(kind: TransferKind, payee: Account) -> bool;   // CompanyTaxRefund; CompanyTaxHold 로 가는 Transfer
/// 국가별로, 이번 턴의 레코드만 봅니다: 순세금 = 국고 지갑에 들어온 Tax 분류 금액의 Σ − 세금 유출의 Σ,
/// 그리고 왕실 금고에 들어온 금액 (Task 7a 전에는 0).
pub struct WeekReceipts { pub net_tax: Vec<i64>, pub crown: Vec<i64> }
pub fn week_receipts(world: &mut WorldState) -> WeekReceipts;
pub fn week_net_tax(world: &mut WorldState) -> Vec<i64>;   // week_receipts(world).net_tax
/// 주의 마감. finish_turn 에서 통계가 분개장을 보관소로 옮기기 전에 부릅니다. `Fiscal` 이 없으면 곧바로 돌아옵니다.
pub(crate) fn close_week(ctx: &mut SimContext);
```

`receipt_class`, 종류별(SC1): `Tax`, `ShipperToll`, `Fee`, `LobbyFee`, `MiningRight`, `CompanyTax`, `CompanyTaxDistribution` → `Tax`. `Transfer` → 주는 쪽이 `CompanyTaxHold` 이면 `Tax`, 아니면 `Return`. `Dividend`, `Interest` → `Crown`. `Purchase`, `MetalPurchase` → `Sale` (판 금속과 세공품: 지갑 돈, **[User 12-13d]**, 세금이 아님). `Mint` → `Return`: 국고 지갑에 닿는 것은 금속의 비용입니다(Task 7a). `BondIssue` → `Debt`. `Repay`, `Seizure`, `CollateralSeizure`, `InternalFunding` → `Return`. `Seeding` → `Opening`. 그 밖의 모든 종류 → `Unexpected`. 하나하나를 `match` 에 이름으로 적습니다.

이 Task에서의 `close_week`: `net = week_receipts(world).net_tax`; `receipts_year[n] += net[n]`. 턴 `FIRST_ESTIMATE_WEEKS − 1` (턴 12)을 마감할 때: `expected[n] = first_estimate(receipts_year[n])`. 매 51주차를 마감할 때: `last_receipts[n] = receipts_year[n]`; `expected[n] = expected_receipts(expected[n], last_receipts[n], keep)`; `receipts_year[n] = 0`. Task 6, 7a, 8이 여기에 더합니다. `Fiscal`, `BankState`, `NodeTable`, `NodeBanks` 가 모두 있지 않으면 곧바로 돌아갑니다. `if let Some(nodes)` 블록(`pipeline.rs:305`) 바깥에 있고, Task 6부터는 넷이 모두 필요하기 때문입니다. `finish:stats` 뒤에는 아무것도 기록하지 않으므로, 이 턴 번호를 단 레코드가 다음 분기의 분개장에 들어가지 않습니다.

- [ ] **Step 1: 실패하는 테스트를 씁니다**

```rust
#[test] fn every_kind_has_a_decided_class() {
    // 저장 표가 아는 모든 TransferKind 에 대해 (태그 0.. 을 실패할 때까지 디코드, stats/save.rs:910-921):
    // Group 이 주는 쪽일 때 Tax 로 분류되는 집합은 정확히 {Tax, ShipperToll, Fee, LobbyFee, MiningRight, CompanyTax, CompanyTaxDistribution} 입니다;
    // Crown 으로 분류되는 집합은 정확히 {Dividend, Interest} 이고, Sale 로 분류되는 집합은 정확히 {Purchase, MetalPurchase} 입니다.
    // receipt_class(Transfer, CompanyTaxHold(0)) == Tax; receipt_class(Transfer, Group(0)) == Return.
}
#[test] fn no_undecided_kind_reaches_a_wallet() {
    // free 데이터, 시드 1, 104턴: 매 턴 뒤에, turn_records(sim) 에서 받는 쪽이 BankReserve 인 모든 레코드에 대해:
    // assert!(receipt_class(kind, payer) != ReceiptClass::Unexpected, "{kind:?} from {payer:?}");
    // 그리고 턴 12, 25, 38, 51, 64, 77, 90, 103에서 turn_records 가 비어 있지 않았습니다.
}
#[test] fn receipts_are_tax_net_of_refunds() {
    // pay_tax(0, 100); Mint 종류의 입금은 각본으로 만들 수 없으므로: transfer(group → wallet, 40, Dividend);
    // transfer(wallet → group, 30, CompanyTaxRefund); 조용한 한 스텝으로 close_week 를 돌립니다.
    // receipts_year[0] 이, 세 이체가 없는 같은 스텝과 비교해 정확히 70만큼 더 올랐습니다 (두 월드, 같은 시드).
}
#[test] fn two_weeks_of_one_quarter_are_each_counted_once() {
    // 같은 분기의 어느 주에 pay_tax(0, 100), 그 다음 주에 pay_tax(0, 60), 이것이 없는 쌍둥이 월드와 비교합니다:
    // receipts_year[0] 이 첫 주 뒤에 100, 둘째 주 뒤에 160 더 큽니다.
}
#[test] fn the_week_that_closes_a_quarter_is_counted() {
    // 턴 12에 pay_tax(0, 100), 쌍둥이 월드와 비교: expected[0] 이 정확히 400 더 큽니다 (둘 다 receipts_year > 0 임을 단언);
    // 턴 51에도 같게: last_receipts[0] 이 정확히 100 더 큽니다. 두 경우 모두 그 뒤 살아 있는 분개장에 그 턴의 레코드가 없습니다.
}
#[test] fn the_first_estimate_is_thirteen_weeks_times_four() {
    // 12턴을 돌립니다: 모든 국가에서 expected == 0. 13번째를 돌립니다: expected[n] == max(receipts_year[n], 0) * 4.
}
#[test] fn e_is_fixed_at_each_new_year() {
    // 턴 51의 마감까지 돌립니다. E0 = 그 앞의 expected, R = 그 앞의 receipts_year 일 때:
    // expected == expected_receipts(E0, R, 500); last_receipts == R; receipts_year == 0.
}
#[test] fn e_does_not_move_inside_a_year()   // 턴 14..50: 매 턴 expected 가 바뀌지 않습니다
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 컴파일되지 않고, 그다음에는 실패합니다.
- [ ] **Step 3:** 구현합니다. 분개장은 분기 전체를 담고 있으므로 `week_receipts` 는 이번 턴만 읽습니다: `let start = world.journal.week_start(turn)` (`stats/journal/week.rs:98`, `agents/intermediation/tax_books/postings.rs:94-96` 이 하는 대로), 그다음 `start.records.rows(world.journal.records())` 이고, 그래도 `r.turn != turn` 인 레코드는 건너뜁니다. 한 번 훑어 두 수치를 냅니다. `tests/common/fiscal.rs` 에 `turn_records(&Simulation) -> Vec<Record>` 를 더합니다. 방금 돈 턴의 레코드를 살아 있는 분개장에서, 분기 말이면 `journal_archive.read_period(turn)` 에서(`tests/coinage_policy.rs:102` 처럼) 돌려주고, 분기 말인데 보관된 기간이 없으면 패닉을 냅니다. 온전한 한 스텝 뒤에 분개장을 읽는 이 패키지의 모든 테스트가 이것을 씁니다.
- [ ] **Step 4:** Step 1의 테스트를 돌립니다. 기대 결과: 통과합니다. `no_undecided_kind_reaches_a_wallet` 이 어떤 종류를 짚으면, 판단으로 그것을 `Unexpected` 에서 빼지 **않습니다**. 그 종류와 위치를 플래너에게 보고합니다(A2의 결정 사항입니다).
- [ ] **Step 5:** 커밋합니다.

### Task 4: 원리금 지급의 한도, 발행 여력, 부채 비율

**목표:** 채권은 원리금 지급이 `E` 의 담보 몫 안에 들어가는 액면만큼만 팝니다. 연말의 부채 비율은 원리금 지급을 담보 몫으로 나눈 값입니다.

명세: A3, A7, A9, A10 (발행 여력), SC3, SC6, SC7.

**파일:**
- 수정: `agents/credit_system.rs` (`:49-83`, `:494-541`), `agents/bond_desk.rs` (`raise_as`, `:445-530`), `commands/bonds.rs` (`:100-128`), `economy/fiscal_year.rs`, `examples/coinage_report.rs` (`:11`, `:93-113`)
- 테스트: `tests/fiscal_state.rs`

**인터페이스:**
- 사용: `service_year`, `largest_face`, `pledge_cap`, `debt_ratio` (Task 1); `Fiscal::expected`, `Fiscal::arrears` (Task 2); `close_week` (Task 3).
- 제공:

```rust
// agents/credit_system.rs
/// 국채를 파는지 여부: credit.state_debt_permille > 0 (SC6).
pub fn state_bonds_on(config: &SimulationConfig) -> bool;
/// A3: 국가의 연체금에, 그 국가의 행마다 다가오는 52주의 원리금 지급을 더한 값. service_year 에 발행자 !nation 에 대한
/// 엔진의 weekly_accrual (이율과 오늘의 가산 금리)을 넣어 계산합니다. `extra` = 판매가 더할 (보유자, 액면):
/// `add_issued` 처럼 그 보유자의 마지막 행에 더하거나 새 행으로 둡니다.
pub fn state_service_due(world: &WorldState, config: &SimulationConfig, nation: i32, extra: &[(i32, i64)]) -> i64;
/// A3: `split(x)` 를 더한 원리금 지급이 아직 들어맞는 가장 큰 액면 x; 국채가 꺼져 있을 때, 국가에 연체금이 있을 때,
/// Fiscal 이 없을 때는 0. x 가 커질 때 `split(x)` 에서 어떤 보유자의 몫도 줄어들면 안 됩니다.
pub fn state_room(world: &WorldState, config: &SimulationConfig, nation: i32, split: impl Fn(i64) -> Vec<(i32, i64)>) -> i64;
// 삭제: state_debt_limit. state_debt 는 남습니다.

// agents/bond_desk.rs
/// `amount` 를 발행하면 누가 얼마를 가져가는지, (보유자, 주화) 로. `raise_as` 가 따르는 나누는 규칙을 거기서 꺼낸 것입니다.
/// `resale` 과 `payee` 는 지금의 `raise_as` 처럼 사는 쪽을 정합니다: 받는 쪽을 뺀 `bond_buyers(.., resale)`, 그리고 우체국 은행은
/// 국가가 새로 발행할 때만 먼저입니다. 그 주의 제안은 부르는 쪽이 먼저 만들어 둡니다 (`offers_of`).
pub fn allotment(world: &WorldState, offers: &BondOffers, config: &SimulationConfig, (issuer, nation): (i32, i32), (payee, amount): (Account, i64), resale: bool) -> Vec<(i32, i64)>;

// economy/fiscal_year.rs: 스냅샷이 저장하는 값
// year_end_debt_ratio[n] = fiscal_math::debt_ratio(state_service_due(.., n, &[]), expected[n], pledge)
// 자유 함수 fiscal_year::debt_ratio(debt, limit) 는 삭제합니다.
```

- 이 수치는 행마다 더합니다. 행마다 따로 매기기 때문입니다: `max(face / weeks, 1)`, 그리고 행별로 내림한 이자. 연체금은 `Fiscal::arrears` 에서 읽습니다(Task 5b가 쓰기 전에는 0입니다. Task 5a는 일정을 계산하는 액면에서 `overdue` 도 뺍니다).
- 판매가 더할 부분도 정확합니다. `allotment` 가 판매로 생길 행을 알려 줍니다. `raise_as` 의 나누는 규칙(우체국 은행이 `Buyer::available` 까지 먼저, 그다음 제안에 비례한 몫)을 그리로 옮기고 `raise_as` 가 새 발행이든 되팔기든 그에 따라 치르므로, 규칙은 하나이고 되팔 때 파는 쪽에 채권이 배정되는 일이 없습니다. 사는 쪽은 자기 몫보다 적게 낼 수 있을 뿐입니다. 행의 원리금 지급은 액면이 커질 때 줄지 않으므로(Task 1), 판매 뒤의 원리금 지급은 발행 여력을 계산할 때의 값을 넘지 않습니다. 나중에 되팔면 행이 갈라져 수치가 행 하나에 주마다 많아야 원금 주화 하나와 이자 주화 하나씩 늘 수 있습니다. A3은 판매를 묶는 규칙이고, 그 나머지는 A5가 국고 지갑에서 치릅니다.
- `state_room` 은 `largest_face(pledge_cap(E, pledge), cap.saturating_mul(state_bond_weeks), |x| state_service_due(.., &split(x)))` 를 부릅니다. `sell_state_bonds` 는 나누는 규칙으로 `allotment` 를 넘기고(받는 쪽은 `BankReserve(n)`, `resale` 은 거짓), `BuyBond` 와 뷰는 보유자 하나, `|x| vec![(BOND_PLAYER_HOLDER, x)]` 를 넘깁니다. 판매 뒤에는 `debug_assert!(state_service_due(.., &[]) <= pledge_cap(E, pledge))` 가 성립하며, 테스트 프로필에서 이 단언이 켜져 있습니다. 그 국가가 실제로 판 곳에만 둡니다. `sell_state_bonds` 에서는 반복문 안의 `raised <= 0` 검사 뒤이고, `BuyBond::apply` 에서는 발행자가 국가이고 `paid > 0` 일 때입니다. 아무것도 팔지 않은 국가는 새해에 `E` 가 떨어진 뒤 규칙대로도 상한 위에 있을 수 있습니다. `state_room` 은 더는 노드 표와 은행 표를 받지 않습니다. 부르는 곳을 모두 바꿉니다(`credit_system.rs:506`, `commands/bonds.rs:113`, `tests/credibility_state.rs:40`).
- `sell_state_bonds`: `config.state_debt_share.raw() <= 0` 이 `!state_bonds_on(config)` 로 바뀝니다. 나머지는 그대로입니다(A9). `BuyBond::validate` 는 새 발행 여력으로 같은 메시지를 유지합니다.
- `snapshot_year_end` 는 51주차의 `close_week` 뒤에 돕니다. 그래서 그 연말에 확정된 `E` 를 읽습니다(SC7).

- [ ] **Step 1: 실패하는 테스트를 씁니다**

```rust
#[test] fn no_bond_before_week_14() {
    // credit.state_debt_permille 300 인 출하 샘플, 준비 단계에서 임금 돈이 모자라게 만든 도시 하나.
    // 턴 0..=12: 모든 국가에서 state_room == 0, state_debt == 0, 그리고 BuyBond { issuer: !0, amount: 1 } 이 검증에서 실패합니다.
    // 턴 12가 마감된 뒤: expected[0] > 0 이면 state_room(0) > 0.
}
#[test] fn the_room_follows_expected_tax() {
    // give_expected(0, 40_000): r1 = state_room(0); give_expected(0, 80_000): r2 = state_room(0); assert!(r2 > r1 && r1 > 0);
    // give_expected(0, 0): state_room(0) == 0.
}
#[test] fn service_never_exceeds_the_pledge_when_a_bond_is_sold() {
    // give_expected(0, 40_000); 도시의 부족분은 발행 여력보다 훨씬 큽니다; 사는 쪽에는 분개장으로 돈을 넣습니다.
    // 사는 쪽이 20 이상이고, 일부는 제안이 작아 주화 1,040 미만씩 가져갑니다. 30턴마다 CreditSystem 만 돌립니다.
    // state_debt(0) 이 오른 모든 실행 바로 뒤에: 행마다 손으로 더한 service_year(face, 1040, weekly_accrual).0 의 Σ
    // <= pledge_cap(expected[0], 250). 판매가 있었고 1,040 미만인 행이 있다고 단언합니다.
}
#[test] fn one_more_coin_would_not_fit() {
    // give_expected(0, 40_000), add_state_bond(0, holder, 7_000): 새 보유자 h 하나에 대해 let r = state_room(0);
    // state_service_due(.., 0, &[(h, r)]) <= cap && state_service_due(.., 0, &[(h, r + 1)]) > cap.
}
#[test] fn one_more_coin_would_not_fit_with_the_desks_split() {
    // 위와 같되 split = 우체국 은행을 포함한 여러 사는 쪽에 대한 allotment, 이들의 제안을 합치면 발행 여력보다 훨씬 큽니다:
    // r = state_room(0) > 0; split(r + 1) 의 몫을 더하면 0보다 큽니다; 원리금 지급은 split(r) 이면 <= cap, split(r + 1) 이면 > cap.
}
#[test] fn a_nation_over_the_cap_sells_nothing_and_does_not_panic() {
    // 국가 0은 채권이 있고 E 를 낮춰 원리금 지급이 상한 위, 국가 1은 발행 여력이 있고 돈이 모자란 도시 하나; CreditSystem 만 돌리면:
    // state_debt(0) 은 그대로, state_debt(1) 은 올랐고, 어떤 단언도 터지지 않습니다.
}
#[test] fn the_schedule_matches_what_the_engine_charges() {
    // 플레이어 몫으로 넣은 104_000, 700, 30, 1 짜리 국가 행 (보유자가 겹쳐도 되고, 플레이어는 아무것도 팔지 않습니다), 국고 지갑에는
    // 필요보다 훨씬 많은 돈, 가산 금리 0 으로 한 번, 재정 신용 500 으로 한 번: d = 턴 0 전의 state_service_due(.., 0, &[]); 52턴을 돌립니다;
    // turn_records 에서 플레이어에게 지급된 Interest + BondRedeem == d.
}
#[test] fn many_small_rows_cost_more_than_one_large_one() {
    // 10짜리 행 100개와 1_000짜리 행 하나를 비교: state_service_due 는 1_000 에 행마다 따로 계산한 이자를 더한 값이고, 행 하나일 때보다 큽니다;
    // 행이 100개인 국가의 state_room 이 더 작습니다.
}
#[test] fn the_switch_at_zero_sells_nothing()     // credit.state_debt_permille 0, give_expected(0, 1_000_000): state_room(0) == 0
#[test] fn the_year_end_ratio_is_service_over_pledge() {
    // 51주차에서 준비: 마감 뒤의 E 를 알 수 있게 give_expected (이 테스트의 설정에서 keep 은 1000), 액면을 아는 채권 하나:
    // year_end_debt_ratio[0] == debt_ratio(state_service_due(.., 0, &[]), expected[0], 250), 그리고 1..=1000 안에 있습니다.
    // 부채 없음: 0. 부채가 있고 expected 가 0: 1000.
}
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 컴파일되지 않고, 그다음에는 실패합니다.
- [ ] **Step 3:** 구현합니다. `examples/coinage_report.rs` 가 치를 원리금, 담보 몫 상한, `fiscal_math::debt_ratio` 의 비율을 찍도록 고칩니다. 그 파일 자체의 테스트 `debt_ratio_is_zero_without_a_limit` (`:113`)는 새 함수를 쓰는 `debt_ratio_is_zero_without_debt` 가 됩니다.
- [ ] **Step 4:** 아래 표가 Task 4에 맡긴 테스트를 고칩니다. Step 1의 테스트와 `-E 'test(/^(systems_credit|credibility_state|credibility_math|player_commands_b|private_banks_invest|private_banks_founding)::/)'` 를 돌립니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 커밋합니다.

### Task 5a: 채권 표의 연체 원금

**목표:** 채권 행이 연체 원금을 담을 수 있고, 되팔 때 그것이 액면과 함께 옮겨지며, 수치가 틀린 저장은 거부됩니다. 아직 이 열에 쓰는 곳은 없습니다. Task 5b가 씁니다.

명세: A5 (SC4대로).

**파일:**
- 수정: `agents/credit.rs` (`:37-47`: `overdue: i64`, 버전 2), `agents/bond_desk.rs` (`:321` `push_holding`: `overdue` 0; `move_holding`; `raise`, `resell`, `raise_as`, `:432-530`), `commands/bonds.rs` (`:238-251`)와 `agents/private_banks/invest.rs` (`:56-72`) (파는 쪽의 행을 넘기고, 자기 몫의 `face -= sold` 를 없앱니다), `agents/credit_system.rs` (`state_arrears`; `state_service_due` 를 `face − overdue` 로 계산합니다), `economy/fiscal.rs` (`validate`), `simulation.rs` (`:287`: 불러올 때의 검사)
- 테스트: `tests/fiscal_state.rs`

**인터페이스:**
- 사용: `Fiscal::arrears` (Task 2), `state_service_due`, `allotment` (Task 4).
- 제공:

```rust
// agents/bond_desk.rs
impl BondTable {
    /// `from` 행의 액면 `face` 를 `buyer` (그 발행자에 대한 마지막 행, 없으면 새 행)에게 연체 원금의 몫과 함께 옮깁니다:
    /// overdue × face / 그 행의 액면, i128 로 곱하고 올림합니다. `face` 는 그 행의 액면을 넘지 못합니다. 치르지 못한 이자는 지금처럼 파는 쪽에 남습니다.
    pub(crate) fn move_holding(&mut self, from: usize, buyer: i32, face: i64, rows: &mut BTreeMap<i32, usize>);
}

pub fn resell(world: &mut WorldState, offers: &mut BondOffers, config: &SimulationConfig, (turn, issuer, nation): (i32, i32, i32), payment: (Account, i64), from: usize) -> i64;
fn raise_as(world, offers, config, (turn, issuer, nation), (payee, amount): (Account, i64), from: Option<usize>) -> i64;   // None: 새 발행

// agents/credit_system.rs
/// 국가의 국가 행 전체에 대한 Σ interest + overdue.
pub fn state_arrears(world: &WorldState, nation: i32) -> i64;

// economy/fiscal.rs
/// 불러올 때: 모든 국가 행은 0 <= overdue <= face, 모든 회사 행은 overdue 0. Task 5b가 Fiscal::arrears[n] == state_arrears(n) 을 더합니다.
pub(crate) fn validate(world: &WorldState) -> Result<(), SimError>;
```

**되팔 때 연체 원금은 액면과 함께 옮겨집니다.** 지금은 `raise_as` 에서 사는 쪽의 행이 늘고, 부른 쪽 두 곳이 나중에 파는 쪽의 `face` 를 줄입니다. 이제 파는 쪽의 행을 부를 때 함께 넘깁니다.

- `raise` 는 시그니처를 그대로 두고 새 발행에만 씁니다. 받는 쪽이 `Player` 인지 보고 되팔기라고 짐작하던 것(`bond_desk.rs:441`)을 없앱니다. 다른 부르는 곳에는 그런 경우가 없습니다(`credit_system.rs:449`, `:518`, `investment.rs:323`).
- `resell` 은 마지막 인자로 행을 받습니다. `SellBond` 는 `raise` 대신 `resell` 을 플레이어의 첫 행(`bond_row`)으로 부르고, `sell_holdings` 는 지금 보고 있는 행으로 부릅니다. `(issuer, face)` 대신 `(행, issuer, face)` 를 모으고(`invest.rs:56-59`), 같은 발행자의 앞 행 액면을 마지막 행에서 빼던 `rposition` 은 없앱니다. 행이 없으면 아무것도 팔지 않습니다.
- `raise_as` 는 `resale: bool` 대신 `from: Option<usize>` 를 받고, `resale` 은 `from.is_some()` 입니다. 행이 있으면 `add_issued` 대신, 사는 쪽마다 한 번씩 그 쪽이 낸 금액으로 `move_holding` 을 부릅니다. 그 사이 행은 뒤에 더해지기만 하므로 `from` 은 계속 맞습니다. 받는 쪽은 지금처럼 사는 쪽에서 뺍니다.

부를 때마다 두 행 모두 `0 <= overdue <= face` 가 성립하고, 전부 팔면 연체 원금도 전부 옮겨집니다. 그 국가의 Σ `overdue` 와 Σ `interest` 가 바뀌지 않으므로, `Fiscal::arrears` 는 두 원리금 지급 사이에도 맞습니다.

**일정.** `state_service_due` 는 이제 행마다 `face − overdue` 로 일정을 계산하고 `Fiscal::arrears` 를 한 번 더합니다. 연체 원금은 연체금에만 들어 있고 두 번 세지 않습니다. 연체금 자체에 붙는 한 주의 이자는 이 수치에 없습니다. 그때 발행 여력은 어차피 0입니다. 원리금 지급 단계는 한 주 몫을 `face − overdue` 가 아니라 액면 전체로 계산합니다. 둘은 국가가 연체 상태인 동안에만 다르고, 그때 이 수치는 한 주에 많아야 `overdue / weeks` 만큼 낮습니다. 기금의 목표액과 비율도 이를 따르며, 따로 바로잡지 않습니다.

**저장.** `agents.bonds` 는 버전 2이고 `reads_version` 은 2만 받습니다(기본은 모든 버전을 받습니다, `world/mod.rs:53`. 본보기는 `securities.rs:63`). 매크로의 `since` 형식은 쓰지 않습니다. 옛 저장의 `overdue` 를 0으로 채우기 때문입니다. `native_table!` 은 열의 길이만 검사하므로, 불러올 때 `fiscal::validate` 를 `validate_secured_bills` 옆(`simulation.rs:287`), `notify_loaded` 앞에서 돌립니다.

- [ ] **Step 1: 실패하는 테스트를 씁니다** (`tests/fiscal_state.rs`; `overdue` 와 `Fiscal::arrears` 는 손으로 설정합니다)

```rust
#[test] fn overdue_moves_with_the_face_sold() {
    // overdue 7, interest 3 인 1_000 짜리 플레이어 행. SellBond 로 일부를 세 곳에 팔고 이어서 나머지를 팝니다: 매번 Σ overdue == 7, Σ interest == 3,
    // 모든 행에서 0 <= overdue <= face, Fiscal::arrears == state_arrears; 전부 판 뒤 파는 쪽의 face 와 overdue 는 0입니다.
    // 현금이 모자란 은행의 sell_holdings 로도 같습니다. 발행자가 같은 행 둘(1_000 과 50, 첫 행만 overdue 7)로 합니다: 행마다 자기 액면만
    // 줄고, 0 아래로 내려가는 행이 없습니다.
}
#[test] fn overdue_principal_is_counted_once() {
    // overdue 300, interest 40 인 104_000 짜리 행 하나, arrears 도 맞춰 둠: state_service_due(.., 0, &[]) == 340 + service_year(103_700, 1040, accrual).0
}
#[test] fn a_save_with_bad_overdue_is_refused()   // overdue −1, overdue == face + 1, 회사 행의 overdue 1: 각각 거부됩니다; 망가뜨리지 않은 저장은 불러와집니다
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 컴파일되지 않고, 그다음에는 실패합니다.
- [ ] **Step 3:** 구현합니다.
- [ ] **Step 4:** 아래 표가 Task 5a에 맡긴 테스트를 고칩니다. Step 1의 테스트와 `-E 'test(/^(systems_credit|credibility_state|player_commands_b|private_banks\w*|save_load_run|old_save)::/)'`, 그리고 `bond_desk.rs` 의 인라인 테스트를 돌립니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 커밋합니다.

### Task 5b: 원리금 지급 먼저, 그리고 연체금

**목표:** 국채 원리금 지급은 시스템이 하는 다른 모든 지급보다 앞섭니다. 결정을 거치지 않고 기금에서, 그다음 국고 지갑에서 치릅니다. 치르지 못한 것은 이자와 함께 빚으로 남습니다. 다른 지출의 보류는 Task 5c입니다.

명세: A5, A6 (SC4, SC5대로).

**파일:**
- 새로 만듦: `agents/debt_service.rs`, `tests/fiscal_service.rs`
- 수정: `economy/fiscal.rs` (`validate`), `agents/credit_system.rs` (`service_bonds` 가 국가 행을 건너뜁니다; `state_behind` 임시 값과 `:195` 의 실제 값은 `Credibility::behind_now` 에서 읽습니다; `pay_bond_holder` `:339` 는 주는 쪽 계정을 받고, 두 시스템이 모두 부를 수 있는 곳으로 옮깁니다), `agents/money_ledger.rs` (`:19`: `raw_state_excess`), `agents/mod.rs` (등록), `tests/build.rs` (`:138`: 상태를 바꾸는 시스템 목록)

**인터페이스:**
- 사용: `Fiscal` (Task 2), `BondTable::overdue`, `state_arrears`, `fiscal::validate` (Task 5a), `weekly_accrual` (`credit_system.rs:101`).
- 제공:

```rust
// agents/debt_service.rs: id "agents.debt_service", SimPhase::Environment, 순서 i32::MIN
pub struct DebtServiceSystem;

// agents/money_ledger.rs
pub fn raw_state_excess(world, nodes, banks, config, nation) -> i64;   // 오늘의 state_excess 에 새 이름을 붙인 것; Task 5c 전까지 state_excess 는 이것을 부르기만 합니다
```

이 단계는 국가별로, 국가 순서대로 합니다(이것은 알고리즘입니다. 시그니처로는 정해지지 않습니다):

1. 그 국가의 국가 행마다, 행 순서대로: `interest += weekly_accrual(world, config, issuer, face + interest)`; `part = min(max(face / state_bond_weeks, 1), face − overdue).max(0)`; `overdue += part`. 그 행이 받아야 할 금액은 `interest + overdue` 입니다.
2. `available` = 기금 + 국고 지갑(0 아래로는 보지 않음). 각 행의 몫 = `share_shortfall(행 순서대로 각 행이 받아야 할 금액, available)`: 충분하면 모든 행이 전액을 받고, 아니면 이번 주에 각자 받아야 할 금액에 비례해 받으며, 남는 주화는 나머지가 가장 큰 행부터 주고, 같으면 낮은 행이 먼저입니다. 각 행에 그 몫을, 원금보다 이자를 먼저, 다음 지급 계정에서 순서대로, 각 계정이 빌 때까지 치릅니다: `Account::DebtFund(n)`; `Account::BankReserve(n)` 을 목표액까지(`raw_state_excess`, 0 아래로는 내려가지 않음); `Account::BankReserve(n)` 을 0까지. 종류는 지금과 같습니다: `Interest` 와 `BondRedeem`. 원금으로 치른 금액은 `face` 와 `overdue` 를 함께 줄입니다. 금액을 `paid_from_fund`, `paid_from_excess`, `paid_under_target` 에 더합니다. `service_bond` 가 하는 것처럼 `bond_evidence::record(.., Change::Redemption, to_face)` 를 부르고(`credit_system.rs:302`), `CreditStats::bonds_paid` 도 똑같이 늘립니다(`:291`).
3. 행의 `behind_weeks` 는 전액을 받았으면 0, 아니면 + 1 입니다. `face`, `interest`, `overdue` 가 모두 0인 행은 지웁니다.
4. `Fiscal::arrears[n] = state_arrears(n)`; `Credibility::behind_now[n] = (arrears > 0)`.

**저장.** `fiscal::validate` (Task 5a)가 이제 `Fiscal::arrears[n] == state_arrears(n)` 도 요구합니다. 이 수치를 처음 쓰는 것이 원리금 지급 단계이므로 여기서 더합니다.

- [ ] **Step 1: 실패하는 테스트를 씁니다** (`tests/fiscal_service.rs`)

```rust
#[test] fn service_is_the_first_payment_of_the_week() {
    // Commands 단계 뒤에 시스템이 하는 첫 지급이라는 뜻입니다. 채권이 있고 국고 지갑이 목표액 위인 국가, 대기 중인 명령 없음:
    // turn_records 에서 주는 쪽이 BankReserve(0) 또는 DebtFund(0) 인 첫 레코드의 종류가 Interest 또는 BondRedeem 입니다.
}
#[test] fn service_draws_the_fund_before_the_wallet() {
    // 국고 지갑에서 분개장 이체로 기금을 10으로 만들고, 이번 주에 25를 받아야 하는 행 하나: 보유자가 25를 받습니다;
    // 10은 주는 쪽 DebtFund(0), 15는 주는 쪽 BankReserve(0); paid_from_fund == 10.
}
#[test] fn the_wallet_goes_under_its_target_for_service() {
    // 국고 지갑을 목표액 − 5 로 (raw_state_excess == −5), 그리고 받아야 할 금액보다는 많게, 기금 0: 그 행은 전액을 받습니다,
    // paid_under_target == 치른 금액, arrears == 0, behind_now == 0.
}
#[test] fn a_shortfall_is_carried_with_interest() {
    // 104_000 짜리 행 하나; drain_wallet; 기금 0; 왕실 금고 0. 한 턴 뒤: 아무것도 치르지 않았습니다; state_rows == [(104_000, i, 100)] 이고 i > 0;
    // Fiscal::arrears == i + 100; behind_now == 1. 국고 지갑이 여전히 빈 채로 두 번째 턴 뒤:
    // overdue == 200 이고 interest == i + weekly_accrual(world, config, !0, 104_000 + i): 치르지 못한 이자에 이자가 붙었습니다.
}
#[test] fn no_payment_is_skipped_while_the_state_holds_a_coin() {
    // free 데이터 시드 1, 한 국가에 주간 원리금 지급이 주간 세금의 약 두 배인 채권을 줍니다; 60턴.
    // 매 DebtServiceSystem 단계 뒤: Fiscal::arrears[n] > 0 이면 fund_of(n) == 0 && wallet_of(n) == 0.
}
#[test] fn holders_share_a_shortfall_in_proportion() {
    // 보유자 셋이 60_000, 30_000, 10_000 의 행을 가집니다. 국고 지갑에는 이번 주에 셋이 받아야 할 금액의 절반이 있고, 기금 0, 왕실 금고 0:
    // 각 보유자가 받은 금액 == 행 순서의 share_shortfall(&[owed0, owed1, owed2], wallet); 그 뒤 wallet_of(0) == 0;
    // 각 행에 남은 interest + overdue == owed − received.
}
#[test] fn arrears_end_by_themselves_when_tax_returns() {
    // a_shortfall_is_carried_with_interest 를 한 다음, 뒤의 턴에 pay_tax(0, 연체금의 두 배): 다음 원리금 지급에서
    // 모든 행의 overdue == 0 이고 interest == 0, arrears == 0, behind_now == 0, 그리고 보유자는 정확히
    // 연체금에 그 주의 이자와 한 회분을 더한 금액을 받았습니다.
}
#[test] fn a_behind_nation_sells_no_bond()        // arrears > 0, give_expected 를 아주 크게, 도시들은 돈이 모자람: state_debt 가 오르지 않습니다; state_room == 0
#[test] fn coins_are_conserved_through_arrears() { // no_payment_is_skipped… 의 월드: 매 턴 assert_conserved
}
#[test] fn the_arrears_figure_matches_the_bond_table()   // 매 턴: Fiscal::arrears[n] == state_arrears(world, n)
#[test] fn company_bonds_are_served_as_before()   // 회사 행 하나: CreditSystem 의 LATE + 28 에서 원리금을 치르고, overdue 는 0으로 남으며, company_default_weeks 뒤에 불이행이 됩니다
#[test] fn a_behind_nation_is_saved_and_loaded() {
    // arrears > 0 이고 overdue > 0 인 행이 있는 턴에 저장: assert_saved_and_loaded;
    // 다음 5턴의 월드 해시가 저장하지 않은 실행과 같습니다.
}
#[test] fn a_save_with_wrong_arrears_is_refused()   // Fiscal::arrears 가 어느 쪽으로든 1만큼 틀림: 거부됩니다; 망가뜨리지 않은 저장은 불러와집니다
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 컴파일되지 않고, 그다음에는 실패합니다.
- [ ] **Step 3:** 구현합니다.
- [ ] **Step 4:** 아래 표가 Task 5b에 맡긴 테스트를 고칩니다. Step 1의 테스트와 `-E 'test(/^(systems_credit|credibility\w*|private_banks\w*|build|save_load_run|old_save)::/)'` 를 돌립니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 커밋합니다.

### Task 5c: 보류와 지출하는 자리들

**목표:** 연체금이 남아 있는 동안 국가는 아무것도 지출하지 않으며, 보류는 연체금을 다 치른 그 주에 끝납니다.

명세: A6 (SC4대로).

**파일:**
- 수정: `agents/debt_service.rs` (보류를 설정합니다), `agents/banks.rs` (`debt_hold: Vec<bool>`, 저장하지 않음; `spendable` `:283`), `agents/money_ledger.rs` (`:19`: `state_excess`), `economy/fiscal_year.rs` (`:33`: `raw_state_excess` 를 읽습니다), `agents/state_projects.rs` (`:142-159` `start_next`, `:187-193` `plan`, `:474` `finish`), `economy/metal_purchases.rs` (`:118` `need`)
- 테스트: `tests/fiscal_service.rs`

**인터페이스:**
- 사용: `DebtServiceSystem`, `raw_state_excess` (Task 5b), `Fiscal::arrears` (Task 2).
- 제공:

```rust
// agents/banks.rs
pub debt_hold: Vec<bool>,                 // 국가별, 저장하지 않음; 원리금 지급 단계가 설정하고, DebtServiceSystem::initialize 와 ::on_loaded 가 Fiscal::arrears > 0 으로 채웁니다
pub fn held(&self, nation: usize) -> bool;       // debt_hold.get(nation).copied().unwrap_or(false)
pub fn spendable(&self, nation: usize) -> i64;   // held(nation) 인 동안 0; 아니면 reserve.max(0)

// agents/money_ledger.rs
pub fn state_excess(world, nodes, banks, config, nation) -> i64;       // held(nation) 인 동안 raw.min(0); 아니면 raw
```

**보류를 설정하는 곳.** 원리금 지급 단계가 시작할 때 `debt_hold[n]` 을 지우고, 끝날 때 `arrears > 0` 으로 설정합니다. `BankState` 는 `Component` 라서 자기 갈고리가 없습니다(`world/mod.rs:44-61`). 그래서 `DebtServiceSystem::initialize` 와 `::on_loaded` (`System` 의 갈고리, `pipeline.rs:43`, `:47`. 불러올 때는 `simulation.rs:291` 에서 부릅니다)가 `Fiscal::arrears` 로 국가 수만큼 이 열을 채웁니다. 연말 스냅샷은 `raw_state_excess` 를 읽습니다(V0은 국고 지갑을 있는 그대로 잽니다). 보류하지 않는 것이 있습니다. 거쳐 가는 남의 돈이기 때문입니다: `tax/allotment.rs:256` (보관 계정으로), `tax/weekly.rs:669`, `:695` (환급), 압류 뒤 남은 돈(`bank_seizure.rs:227-300`, `:584`, `commands/licenses.rs:331`). 이 자리들은 지금도 `spendable` 이나 `state_excess` 를 읽지 않으며, 바꾸지 않습니다.

**보류는 지출하는 모든 자리에 닿습니다.** 지금 지갑을 그대로 읽는 두 자리를 바꿉니다.

- **국가 사업** (`agents/state_projects.rs`). `start_next` 는 `bank.reserve[n]` 대신 `bank.spendable(n) < cost` 를 봅니다. `finish` 는 국가가 보류 중이면 `done_turn` 이 된 농지나 광산 사업을 목록에 그대로 둡니다. 여는 데 가문의 밑천과 시설의 시작 현금이 들기 때문입니다(`open_facility`). 보류가 끝난 뒤 첫 Finance 단계에서 엽니다. 보류 검사는 지갑을 그대로 읽는 `opening_seed` (`:516-532`)보다 앞에 둡니다. **새해를 넘길 때(리드의 판단):** `plan` 은 새해마다 그 국가의 `done_turn < turn` 인 사업을 버립니다(`:190-193`). `held(nation)` 인 동안에는 끝난 사업(`done_turn >= 0`)을 남기고, 시작하지 않은 사업만 버립니다. `finish` 가 `plan` 보다 먼저 돌므로, 새해 첫 주에 보류가 끝나면 버리기 전에 엽니다. 보류 중이 아닌 국가는 지금처럼 버리므로 `a_waiting_farm_gives_up_at_the_new_year` 는 그대로 맞습니다. 보류가 끝난 뒤에도 씨앗을 구하지 못한 농장은 다음 새해에 포기합니다. 도로와 항구는 끝날 때 드는 돈이 없으므로 지금처럼 끝납니다.
- **금속** (`economy/metal_purchases.rs:118` `need`). `held(nation)` 인 동안 `gap_value`, `spendable`, `excess`, `floor` 를 모두 0으로 돌려줍니다. 그러면 모두 `need` 를 읽는 선매, 광산에서 왕실이 가져갈 몫, 시장 입찰, 궁정의 구매가 멈춥니다. 그 밖에는 바뀌지 않습니다.

이미 `state_excess` 로 막히는 것: 보조금과 원조, `state_spending`, 사업의 계획, 정책 대출, 국고의 주식 매입. 이미 `spendable` 로 막히는 것: 도로, 국방, 국제 은행 보충, 각본의 이자 지급. `Account::spendable(BankReserve)` (`stats/account.rs:189`)는 계속 잔액을 그대로 읽습니다. 국가가 써도 되는 금액이 아니라 계정이 치를 수 있는 금액을 답하는 함수입니다.

**저장.** `debt_hold` 는 `BankState` 의 파생 `PartialEq` 에 그대로 둡니다. `initialize` 와 `on_loaded` 가 모두 국가 수만큼 채우므로, 불러온 월드는 저장한 월드와 같습니다. 월드 해시는 기록한 바이트로 계산하므로(`world/mod.rs:655-665`) 어떤 해시 테스트도 `debt_hold` 를 보지 못합니다. `the_hold_is_set_again_after_a_load` 의 명시적인 단언만이 이것을 지키며, 그 단언은 반드시 있어야 합니다.

- [ ] **Step 1: 실패하는 테스트를 씁니다** (`tests/fiscal_service.rs`)

```rust
#[test] fn a_behind_state_spends_nothing() {
    // no_payment_is_skipped… (Task 5b)의 월드. arrears[n] > 0 으로 시작한 모든 턴에 걸쳐: 원리금 지급 단계부터, turn_records 에서 주는 쪽이
    // BankReserve(n) 인 모든 레코드는 다음 가운데 하나이고 다른 것은 없습니다:
    //   Interest, BondRedeem: 보유자에게;
    //   CompanyTaxRefund; CompanyTaxHold 로 가는 Transfer;
    //   압류된 물건의 전 주인에게 가는 Transfer (Player, 플레이어의 예금을 맡은 금고나 보관 계정, 또는 Group), 또는 압류된 시설의
    //     주주에게 가는 Transfer (pay_share_holder, share_capital/companies.rs:134-152: 위와 같은 쪽, Households, BankFund);
    //   MarketCommission, StorageFee: 국가 자신의 판매에 붙어 그 대금에서 떼는 요금;
    //   DebtFund(n) 으로 가는 InternalFunding (담보 몫, Task 6).
    // 원리금 지급 뒤에도 연체금이 남은 턴만 셉니다. 그런 턴이 있고, 그 가운데 하나는 분기 말이라고 단언합니다.
}
#[test] fn a_behind_state_starts_no_project() {
    // 예약된 사업 하나, 원리금 지급 단계 뒤 arrears > 0, 같은 주에 pay_tax(0, 사업 비용의 두 배): StateProjectSystem 만 돌리면
    // 국고 지갑에서 나가는 레코드가 없고 done_turn 은 −1 그대로입니다. 연체금이 없는 같은 월드에서는 시작합니다.
}
#[test] fn a_finished_project_waits_while_the_state_is_behind() {
    // done_turn 이 된 광산 사업, 다시 채운 지갑, 보류 중: 시설도 가문도 생기지 않고, Subsidy 레코드가 없으며, 사업은 그대로 남습니다;
    // 보류가 풀리면 다음 실행에서 시작 현금 전액으로 엽니다.
}
#[test] fn a_finished_project_is_kept_across_a_new_year_while_held() {
    // 보류 중인 국가 0에 끝난 농장 사업(done_turn 50, 씨앗은 어느 진열대에도 없음)과 시작하지 않은 사업 하나; 보류 중이 아닌 국가 1에도 같은 둘.
    // 새해(턴 52)에 StateProjectSystem 만 돌리면: 국가 0은 농장을 done_turn, 땅, 자리와 함께 그대로 두고, 국가 1은 잃습니다; 시작하지 않은
    // 사업은 둘 다 잃습니다. 씨앗을 팔 물건으로 내놓고 지갑을 채우고 보류를 풀면: 다음 Finance 단계에서 국가 0의 농장이 열립니다.
}
#[test] fn a_behind_state_buys_no_metal() {
    // 비축이 목표 아래, 입찰 가격보다 싼 금속이 진열대에 있고 생산이 있는 광산 하나, 원리금 지급 뒤 다시 채운 지갑, 보류 중:
    // 생산 작업과 시장 입찰 어느 쪽에서도 MetalPurchase 레코드가 없고, crown_shares 는 모두 0입니다. 연체금이 없으면 둘 다 일어납니다.
}
#[test] fn the_hold_ends_in_the_week_the_arrears_are_paid() {
    // 먼저 arrears > 0 이고 spendable(n) == 0; 그다음 연체금과 지갑의 목표액보다 훨씬 많은 pay_tax. 같은 주,
    // DebtServiceSystem 바로 뒤에: arrears == 0, spendable(n) == wallet_of(n) > 0, state_excess == raw_state_excess > 0.
}
#[test] fn the_hold_is_set_again_after_a_load() {
    // arrears > 0 이고, 원리금 지급 뒤에 낸 세금으로 지갑에 주화가 있을 때 저장: 불러온 바로 뒤, 턴을 돌리기 전에
    // held(n), spendable(n) == 0, wallet_of(n) > 0; 연체금이 없는 국가는 spendable(m) == wallet_of(m).
}
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 컴파일되지 않고, 그다음에는 실패합니다.
- [ ] **Step 3:** 구현합니다. 국고 지갑에서 지급하는 자리들을 뒤져서, 치른 금액이 미리 계산한 금액과 같다고 하는 단언을 찾습니다(`BankReserve` 가 주는 쪽인 곳 가까이의 `assert_eq!(paid,`). 지급을 결정하려고 `reserve[` 나 `bank_reserve[` 를 읽는 자리도 모두 찾습니다. 그런 자리는 저마다 금액을 `spendable` 이나 `state_excess` 로 계산하거나, 보류하지 않는 이동의 목록에 있어야 합니다. 찾은 것을 보고서에 적습니다. 어느 쪽에도 없는 지출은 플래너에게 보냅니다.
- [ ] **Step 4:** Step 1의 테스트, Task 5b의 테스트를 다시, 그리고 `-E 'test(/^(systems_credit|credibility\w*|private_banks\w*|metals\w*|coinage\w*|save_load_run)::/) | test(/state_projects/)'` 를 돌립니다. `state_projects_seed_tests.rs` 의 인라인 테스트도 여기에 들어갑니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 커밋합니다.

### Task 6: 담보 몫을 기금으로

**목표:** 매주 마감할 때 그 주 순세금의 담보 몫이 기금으로 옮겨지며, 기금이 다가오는 52주의 원리금 지급을 담을 때까지 계속합니다. 부채가 없는 국가는 아무것도 떼어 두지 않습니다.

명세: A4 (SC2, SC9대로).

**파일:**
- 수정: `economy/fiscal.rs` (`close_week`)
- 테스트: `tests/fiscal_state.rs`, `tests/money_long.rs`

**인터페이스:**
- 사용: `pledge_part` (Task 1); `week_net_tax`, `close_week` (Task 3); `state_service_due` (Task 4).
- 제공: `close_week` 가, 세수를 더한 뒤 그리고 `E` 를 확정하기 전에, 국가별로:

1. 국가에 국가 행이 있으면 `target = state_service_due(world, config, n, &[])`, 없으면 0.
2. `(coins, pending, remainder) = pledge_part(pending[n], net[n], pledge, remainder[n], target − fund[n])`.
3. `transfer(BankReserve(n) → DebtFund(n), coins, InternalFunding)`. 국고 지갑이 치르지 못한 부분은 `pending` 에 남습니다(치르지 못한 부분을 되돌려 더합니다: `pending += unpaid × 1000 / pledge`, `i128` 로 곱하고, 담보 몫이 0이면 0). 그래서 담보로 뗀 주화는 하나도 잃지 않습니다.
4. `fund[n] > target` 이면: `transfer(DebtFund(n) → BankReserve(n), fund[n] − target, InternalFunding)`.

3단계의 이체는 `spendable` 을 거치지 않고 분개장 함수로 직접 합니다. 보류는 담보 몫을 막지 않습니다.

- [ ] **Step 1: 실패하는 테스트를 씁니다**

```rust
#[test] fn a_nation_without_debt_sets_nothing_aside() {
    // free 데이터, 시드 1, 국채 꺼짐, 60턴: 매 턴 모든 국가에서 fund_of(n) == 0 이고, 받는 쪽이 DebtFund 인 분개장 레코드가 없습니다.
    // 그다음: 기금 500과 행 하나를 가진 국가; 그 행이 없어집니다 (돈이 있는 국고 지갑이 전액 상환):
    // 다음 마감에서 fund_of(n) == 0 이고 국고 지갑이 500 올랐습니다.
}
#[test] fn a_quarter_of_the_weeks_tax_goes_to_the_fund() {
    // 치를 원리금이 낸 세금보다 훨씬 큰 행 하나; 조용한 주에 pay_tax(0, 1000) (다른 세금 없음: week_net_tax == 1000 을 단언):
    // 마감할 때 기금이 250, 국고 지갑이 750 올랐습니다.
}
#[test] fn the_fund_stops_at_a_years_service() {
    // 여러 주 동안 필요보다 훨씬 많이 pay_tax: 매 마감에서 fund_of(0) <= state_service_due(.., 0, &[]);
    // 마지막에는 같습니다.
}
#[test] fn a_refund_week_pledges_nothing() {
    // pay_tax(0, 100) 과 국고 지갑에서 나가는 CompanyTaxRefund 140 이 있는 주: 기금은 그대로, pending == −40;
    // 다음 주 pay_tax(0, 100): 기금이 15 오릅니다.
}
#[test] fn a_pledge_the_wallet_cannot_pay_is_not_lost() {
    // 위의 행, 기금 0, 왕실 금고 0; week_net_tax == 1000 이고 마감 전에 drain_wallet 로 지갑이 0이 된 주: 기금 0, pending == 1000.
    // 다음 주에는 세금이 없고 (week_net_tax == 0 을 단언), 세금이 아닌 이체로 지갑을 받아야 할 금액 + 250 보다 많이 채웁니다:
    // 마감 때 기금이 250을 담고 pending == 0.
}
#[test] fn coins_are_conserved_through_the_fund() {
    // free 데이터 시드 1, 국채 켜짐, 모든 국가에 give_expected, 104턴: 매 턴 assert_conserved,
    // 그리고 실행 전체에 걸친, 분기 말 턴까지 포함한 turn_records 의 Σ (DebtFund 입금 − DebtFund 출금) == 모든 국가의 fund_of(n).
}
#[test] fn two_runs_are_equal()                    // 같은 월드를 두 번 만들어 104턴: 매 턴 월드 해시가 같습니다
#[test] fn a_run_is_the_same_after_a_load()        // 턴 30과 턴 60에 저장 (하나는 기금 > 0): 불러온 실행이 저장하지 않은 실행과 턴 104까지 같습니다
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 실패합니다.
- [ ] **Step 3:** 구현합니다.
- [ ] **Step 4:** `tests/money_long.rs` 에, 매 턴, 모든 국가에 대해 다음을 더합니다: `fund >= 0`; `arrears == state_arrears`; `arrears > 0 ⇒ debt_hold`; 모든 국가 행에서 `0 <= overdue <= face`. 판매의 한도는 Task 4의 `debug_assert!` 가 확인합니다. 긴 파일은 돌리지 않습니다(합칠 때 돕니다). Task 5b에 적은 원리금 지급의 4단계를 주석으로 막으면 연체금에 대한 새 단언이 실패한다는 것을 한 번 보이고, 보고서에 그렇게 적습니다.
- [ ] **Step 5:** Step 1의 테스트와 패키지 게이트를 돌립니다. 커밋합니다.

`two_runs_are_equal`, `a_run_is_the_same_after_a_load`, 그리고 주화 보존 실행 셋(Task 5b, 6, 7a)은 지키는 테스트입니다. 규칙을 만들지 않아도 통과하므로, 보고서에서 규칙의 증거로 들지 않습니다.

### Task 7a: 왕실 수입과 교부

**목표:** 조폐소의 이익과 왕실 자산의 수입이 왕실 자신의 금고에 들어갑니다. 금고는 목표액 아래로 내려간 국고 지갑을 기록된 교부로 채우고, 나머지는 가지고 있습니다. 궁정이 사는 것은 Task 7b가 더합니다.

명세: 8절 첫째 항목, 8a절과 8b절 **[User 12-23]**; SC8. **리드의 판단이며, 틀렸으면 사용자가 고칩니다:** 교부의 규칙(성격의 규칙이 생길 때까지 씁니다), 거기에 더하는 연체금, 그리고 Task 7b의 궁정 예산. 두 Task에서 답을 기다리는 것은 없습니다. 두 Task 어디에서도 세공품을 팔지 않습니다.

**지금의 모습(Task 7a와 7b에 함께 해당):**

- **새 주화는 한 해에 한 번, 전부 국고 지갑으로 들어옵니다.** `coinage_system::mint` (`economy/coinage_system.rs:30-52`)가 찍은 주화 전부를 `Mint`, `Genesis` → `BankReserve(n)` 으로 기록합니다. 금속을 판 쪽은 새 주화를 받지 않습니다. 그 전에 이미 있던 주화로 국고 지갑에서 값을 받았습니다(`MetalPurchase`, `agents/production/job/output.rs:205`, `economy/metal_purchases.rs:530`).
- **"조폐소의 이익"은 `Coinage::mint_gain[n]` 입니다** (`economy/coinage.rs:343`, 4m Y2). 찍은 주화에서 그 금속에 든 평균 비용을 뺀 값입니다. 주조는 한 해에 한 번이고, 이 수치는 새해 첫 주를 열 때(`metal_purchases.rs:211`), 곧 주조 전에 지워집니다. 음수일 수 있습니다.
- **금속의 비용은 이미 기록되어 있으므로, 멈추고 물을 일이 아닙니다.** `Coinage::cost[metal][n]` (`economy/coinage.rs:70`)은 국가가 보유하거나 내놓은 금속 전부에 치른 주화를 금속별로 담습니다. 실제로 치른 금액만큼 늘어납니다. 광산의 선매 가격, 시장 가격, 녹인 세공품에 치른 주화입니다(`add_fine`, `:140-157`). 묶음별이 아니라 이동 평균으로 읽습니다. `take_cost` (`:184`)는 `비용 × 단위 / 보유 단위` 를 내림해 돌려주고, 남는 금속이 없으면 전부 돌려줍니다. 치른 값이 없는 것은 시작 비축뿐이며, 주조 평가로 적습니다(`:284-285`). `strike` 는 이 비용을 빼내고 `주화 − 비용` 을 장부에 올립니다. 그래서 8b절의 "금속의 비용"은 `주화 − mint_gain` 이고, 새로 기록할 것은 없습니다.
- **그래서 금고는 주화 전부가 아니라 이익만 받습니다.** 대륙의 경로 1,000,000 주화마다 숫자로 보면, 한 해의 새 주화는 30,000입니다(`currency.k_permille` 30). 광산에서 거두거나 목표를 채운 국가에 나온 금속의 비용은 주조 평가의 800‰입니다(`mint.preempt_permille`). 그래서 이익은 약 200‰, 곧 금고에 6,000, 국고 지갑에 24,000입니다. 비축이 모자랄 때 조폐소가 시장에서 사는 금속은 시장 가격이 들고, 많아도 주조 평가의 950‰입니다(`mint.market_bid_permille`). 이때 이익은 적어도 50‰이고, 시장이 선매 가격보다 쌀 때만 200‰를 넘습니다. 시작 비축은 1년 반 치 주조분이고, 주조 평가로 장부에 올라 있어 이익이 없습니다. 새 주화 전부가 금고로 가는 일은 없으므로, 8a절의 확인에서 멈출 일은 아닙니다.
- **금고가 붙잡아 둘 수 있는 돈은 적고, 다시 나갑니다.** 국고 지갑이 목표액 아래인 동안 금고는 가진 것을 모두 줍니다. 한 대륙의 국고 지갑들의 목표액을 합치면 1,000,000마다 200,000으로(`bank.state_reserve_target_permille`, 기본값 2 × `bank_initial_reserve_share` 100‰), 한 해의 이익보다 훨씬 큽니다. 목표액 위에서는 궁정이 매주 금고의 50‰를 씁니다. 그래서 살 세공품이 나와 있으면(그리고 되팔지 않으면) 금고는 약 20주 치 수입 근처에서 멈춥니다. 나와 있지 않으면 8a절대로 쌓입니다. 금고의 주화도 주화 공급량에 들어 있으므로 경로와 여유분은 바뀌지 않습니다.
- **궁정 비용.** 국고 지갑이 치르는 것은 하나입니다. 왕실의 장신구와 식기, W2a입니다(`economy/treasure_demand.rs:22` `crown_purchases`, 지급 계정은 `treasure.rs:164`). 국가가 사는 다른 것 가운데 궁정을 위한 것은 없습니다(무기, 도로, 사업, 보조금, 금속, 임금은 국가의 것입니다). 왕가의 살림 비용은 그 국가 노드의 `Account::Noble` 에서, 곧 소득세와 법인세의 왕가 몫에서 나갑니다(`agents/nobles.rs:61`, `:182`). 이것은 세금 돈이므로 금고와 섞지 않고 건드리지 않습니다. 새 비용은 더하지 않습니다.

**파일:**
- 수정: `economy/coinage_system.rs` (`:30-52`), `agents/production/upkeep.rs` (`:340-352`), `agents/private_banks/shares.rs` (`:379`, `Dividend` 만; 국고로 가는 다른 종류는 지갑 돈으로 남습니다), `agents/private_banks/lender.rs` (`:373`, `Interest` 부분), `economy/fiscal.rs` (`close_week`, `receipt_class`), `stats/journal.rs` (`TransferKind::CrownGrant`), `stats/save.rs` (`wire_enum!(TransferKind)`: 47), `stats/cash_tables.rs` (`LINES`: `(CrownGrant, "왕실 교부금", Adjustment)`)
- 테스트: `tests/fiscal_service.rs`, `tests/fiscal_state.rs`

**인터페이스:**
- 사용: `Account::CrownPurse`, `Fiscal::crown`, `crown_received`, `crown_granted` (Task 2); `week_receipts`, `close_week` (Task 3, Task 6); `raw_state_excess` (Task 5b).
- 제공:

```rust
// stats/journal.rs
TransferKind::CrownGrant,   // 태그 47: 왕실 금고가 국고 지갑에 거저 주는 돈

// agents/private_banks/lender.rs
impl LenderId { pub fn interest_account(self) -> Account; }   // 민간 은행: capital_account 처럼 Group(g); 국립 은행: CrownPurse(nation)

// economy/fiscal.rs
/// 8a절, 8b절, 리드의 판단: 국고 지갑이 목표액에 모자란 금액에 연체금을 더한 만큼을 금고가 닿는 데까지 줍니다. 준 주화를 돌려줍니다.
pub(crate) fn grant_from_purse(ctx: &mut SimContext, nation: i32) -> i64;
```

규칙:

1. **주조.** `mint` 는 `strike` 앞뒤로 `mint_gain[n]` 을 읽습니다. `gain = (after − before).max(0)`. `Genesis` 에서 나가는 `Mint` 이체는 둘입니다. `coins − gain` 은 `BankReserve(n)` 으로, `gain` 은 `CrownPurse(n)` 으로 갑니다. 0인 몫은 레코드를 만들지 않습니다. 손실은 금속 값을 치른 국고 지갑이 집니다. 다시 찍기로 더 나온 주화(4c D3, 아직 만들지 않음)는 여기에 들지 않습니다. 긴급 상황에 쓰는 돈이므로 4c 계획대로 지갑 돈으로 남습니다.
2. **배당.** `pass_on_dividends` 는 `state_account` 가 `BankReserve(n)` 을 줄 때 국영 기업의 몫을 `CrownPurse(n)` 에 냅니다. 국가 밖에서는 `InternationalReserve` 그대로입니다. 우체국 은행이 국고에 내는 배당은 `CrownPurse` 로 갑니다.
3. **이자.** `take_repayment` 는 이자를 `lender.interest_account()` 에 냅니다. 원금은 `capital_account()` 로 돌아갑니다. 손실은 국고 지갑이 집니다.
4. **교부.** `close_week` 에서 국가별로, 담보 몫(Task 6) 다음, `E` 와 연말 스냅샷 전에: `short = (arrears[n] − raw_state_excess).max(0)`, 연체금이 없으면 목표액까지 모자란 금액입니다; `transfer(CrownPurse(n) → BankReserve(n), min(short, crown[n]), CrownGrant)`; 0이면 아무것도 기록하지 않습니다. `crown_granted[n]` 에 더합니다. 그래서 51주차의 스냅샷은 교부가 들어간 지갑을 봅니다.
5. **분류.** `receipt_class(CrownGrant)` = `Crown`: 세금이 아니므로 `E`, 담보 몫, 발행 여력에 들어가지 않습니다. `every_kind_has_a_decided_class` 에서 `Crown` 으로 분류되는 집합에 더합니다.
6. **수치.** `close_week` 는 이번 턴에 `CrownPurse(n)` 에 들어온 금액인 `week_receipts(world).crown` 을 `crown_received[n]` 에 더합니다.

교부는 준 순간부터 지갑 돈입니다. 다음 주의 원리금 지급이 A5의 순서로 그것을 쓰고, 연체 상태인 국가는 그것을 지출하지 않습니다(보류).

- [ ] **Step 1: 실패하는 테스트를 씁니다**

```rust
#[test] fn the_mints_gain_goes_to_the_purse_and_the_rest_to_the_wallet() {
    // 국가 0의 비축을 100단위로, 비용을 주조 평가의 800 천분율로 두고, 경로에 여유를 둡니다. 주조 때: BankReserve(0) 로 간 Mint
    // + CrownPurse(0) 로 간 Mint == NationMinted 의 주화; CrownPurse(0) 의 몫 == mint_gain[0] > 0; BankReserve(0) 의 몫 > 0
}
#[test] fn a_loss_at_the_mint_leaves_the_purse_alone()   // 비용이 주조 평가보다 큼: mint_gain < 0, 주화 전부 지갑으로, CrownPurse 로 간 Mint 레코드 없음
#[test] fn the_crowns_assets_pay_the_purse() {
    // 국영 기업의 배당 한 번과 국립 은행 상환 한 번: Dividend 와 Interest 의 받는 쪽은 CrownPurse(n), Repay 는 BankReserve(n);
    // 그다음 무료 데이터 104턴의 turn_records: 받는 쪽이 BankReserve 인 Dividend 나 Interest 레코드가 없고, 받는 쪽이 CrownPurse 인 Tax 분류 레코드가 없습니다
}
#[test] fn the_purse_gives_what_the_wallet_is_short() {
    // 마감 때 지갑이 목표액 − 500. 금고 800: CrownGrant 하나 500, 금고 300, raw_state_excess == 0.
    // 금고 200: CrownGrant 하나 200, 금고 0. 준비 단계에서 마감 직전의 모자란 금액을 단언합니다.
}
#[test] fn a_nation_behind_is_given_its_arrears_too() {
    // 원리금 지급 뒤 연체금 300, 마감 때 지갑이 목표액 − 500. 금고 2_000: CrownGrant 하나 800; 다음 지급이 받아야 할 금액을 모두 치르고
    // arrears == 0. 금고 600: CrownGrant 하나 600, 금고 0. 그래서 매 마감 뒤: arrears > 0 이고 crown > 0 이면 raw_state_excess >= arrears 입니다.
}
#[test] fn the_year_end_sees_the_grant() {
    // 51주차, 연체금 0, 마감 직전 지갑이 목표액 − 500, 금고 800: 그 턴 뒤에 turn_records 에 CrownGrant 500 하나가 있고,
    // year_end_excess[0] == 0, year_end_target[0] == wallet_of(0). 금고가 빈 쌍둥이 월드에서는 year_end_excess[0] == −500.
}
#[test] fn a_full_wallet_receives_nothing()              // 연체금 0, raw_state_excess >= 0, 금고 800: CrownGrant 레코드 없음, 금고는 그대로 800
#[test] fn the_grant_never_counts_in_e() {
    // 같은 시드의 두 월드; 한쪽은 금고에 주화가 있고 지갑이 목표액 아래라 CrownGrant > 0 입니다(단언):
    // 그 주의 week_net_tax, receipts_year, pending 이 둘에서 같습니다; 연말에 expected == expected_receipts(E0, R, 500), R 은 세금 레코드에서만 구합니다
}
#[test] fn a_grant_serves_the_debt_next_week()           // 금고가 있는 연체 상태 국가: 마감 때 교부, 다음 주에 paid_from_excess + paid_under_target 이 그만큼 오르고, 그 전에 지갑에서 나가는 다른 지급이 없습니다
#[test] fn coins_are_conserved_across_purse_wallet_and_fund() {
    // 무료 데이터, 시드 1, 국채 켬, 104턴: 매 턴 assert_conserved, 그리고 모든 국가에서, 분기 말 턴까지 포함한 turn_records 의 Σ 들어온 금액 − 나간 금액이
    // CrownPurse 는 crown[n], DebtFund 는 fund[n] 과 같습니다
}
#[test] fn the_purse_is_saved_and_loaded()               // crown > 0 이고 분개장에 CrownGrant 가 있는 주에 저장: assert_saved_and_loaded; 다음 5턴이 저장하지 않은 실행과 같습니다
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 컴파일되지 않고, 그다음에는 실패합니다.
- [ ] **Step 3:** 구현합니다. 마감을 지나며 지갑의 정확한 잔액을 단언하는 Task 5b, 5c, 6의 테스트는 먼저 `Fiscal::crown == 0` 을 단언합니다. 아래 표에서 Task 7a에 맡긴 테스트를 고칩니다.
- [ ] **Step 4:** Step 1의 테스트와 `-E 'test(/^(coinage\w*|private_banks\w*|bank_commands|consignment_bills|coin_conservation)::/) | test(/identity_tests/)'` 를 돌립니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 104턴 실행에서 1년과 2년 끝에 각 국가의 금고와 지갑이 경로의 얼마인지를 참고 정보로 보고합니다. 이 값에 단언을 걸지 않습니다. 커밋합니다.

### Task 7b: 궁정이 사는 것과 그 주인

**목표:** 궁정의 세공품 값은 왕실 금고에서 치릅니다. 산 것은 국가의 보유분과 갈라진 왕실의 보유분에 들어갑니다. 그래서 C2가 저장 형식을 바꾸지 않고 저마다 자기 계정으로 팔 수 있습니다(**[User 12-23]**, 8b절). 여기서 판매는 만들지 않습니다.

명세: 8a절과 8b절; SC10. 지금의 모습은 Task 7a 첫머리에 있습니다.

**파일:**
- 수정: `economy/treasure_demand.rs` (`crown_purchases`, `buy`), `economy/treasure.rs` (`Holder` `:23-27`, `Treasure` `:30-51`, `new` `:82`, `row`, `change`, `keep`, `location`, `offer`, `cells`, 섹션 `:275-318`), `economy/metal_flows.rs` (`:68`), `views/metals.rs` (`:64`, `:176-210`), `stats/office/metal_year.rs` (`:99`), `examples/metals_report.rs` (`:612`), `tests/common/metals.rs` (`:18-25`)
- 테스트: `tests/fiscal_service.rs`, `tests/metals_treasure.rs`

**인터페이스:**
- 사용: `Fiscal::crown`, `crown_spent` (Task 2); `raw_state_excess` (Task 5b); `BankState::held` (Task 5c).
- 제공:

```rust
// economy/treasure.rs
pub enum Holder { Households(i32), Noble(i32), Crown(i32), State(i32) }   // Crown: 왕실 금고로 산 것; State: 국가 자신의 것
pub struct Treasure { /* 지금과 같음 */ pub state: Vec<i64> }                // 국가 × 품목, `crown` 옆; 섹션 버전 2
```

**두 보유분.** 지금은 국가의 보유자가 `Holder::Crown` 하나뿐이고, 이것이 국고 지갑을 대신합니다. 보유분은 `Treasure::crown` 이고, `location` 은 `BankReserve(n)` 을 줍니다(`treasure.rs:164`).

- `Holder::State` 가 지금 `Holder::Crown` 이 계정 `BankReserve(n)` 으로 하는 일을 모두 넘겨받습니다. `offer`, `take_back`, `wealth`, 세공품만 가진다는 것, 진열대의 가공하지 않은 금속은 비축 금속이라는 것입니다. 보유분은 새 열입니다.
- `Holder::Crown` 은 열 `crown` 을 그대로 쓰고, `location` 은 같은 시장에서 `CrownPurse(n)` 을 줍니다. C2 전까지 `offer` 는 이 보유자에게 0을 돌려줍니다. `is_sovereign` (`markets/lots/sovereign.rs:16`)과 매물의 소유자 코드(`markets/lots.rs:210-240`)가 아직 `CrownPurse` 의 매물을 모르기 때문입니다. `State` 와 마찬가지로 세공품만 가집니다.
- `state` 는 `crown` 처럼 0에서 시작합니다. 이 패키지에는 이것을 채우는 규칙이 없습니다. 이 Task부터 국가가 사는 세공품은 모두 왕실 금고가 치르기 때문입니다. 이 규칙 전에 지갑으로 산 세공품은 옛 저장에만 있을 수 있는데, 옛 저장은 거부합니다.
- **저장.** `economy.treasure` 는 버전 2이고, `state` 는 `crown` 다음에 씁니다. 버전 1은 거부합니다. 두 열 모두 음수와 가공하지 않은 금속을 거부합니다.
- 보유분을 더하는 모든 곳에 `state` 를 넣습니다. `metal_flows.rs:68`, `views/metals.rs:176` (`holder_kind` 3 = 국가, 2는 그대로 왕실. 진열대에 있는 국가의 안 팔린 세공품은 3에 셉니다), 그리고 연간 금속 수치의 범위 `holder_kind < 3` (`metal_year.rs:99`)은 `< 4` 가 됩니다.

**구매.** `crown_purchases` 는 두 조건(중단되지 않음, 비축 목표를 채움)을 그대로 두고 둘을 더합니다. `!held(n)` 과 `raw_state_excess >= 0`, 곧 국가가 먼저입니다. 주중에 다시 채워진 지갑은 연체금이 남아 있어도 목표액 위일 수 있습니다. 그때 금고는 교부할 주화를 남겨 둡니다. 예산 = `permille_of(crown[n], treasure.crown_permille)` (SC10). `buy` 에서 매물은 그 국가의 매물을 소유한 **국고 지갑** 계정(`Holder::State(n)` 의 `location`)으로 조회합니다. 그래서 왕실은 자기 국가가 내놓은 것을 사지 않습니다. `GoodsRecord` 의 지급 계정은 `CrownPurse(n)` 입니다. 세공품은 `keep(Holder::Crown(n))` 으로 `Treasure::crown` 에 들어갑니다. 치른 만큼 `crown_spent[n]` 이 늘어납니다.

- [ ] **Step 1: 실패하는 테스트를 씁니다**

```rust
#[test] fn the_court_is_paid_from_the_purse() {
    // 비축 목표를 채움, 금고 2_000, 귀족의 세공품 하나가 100: 주는 쪽이 CrownPurse(n) 인 Purchase, 지갑 그대로, crown_spent == 100;
    // 같은 진열대에 있는 자기 국가의 세공품은 사지 않습니다; 지갑이 목표액보다 주화 하나라도 모자라면 아무것도 사지 않습니다
}
#[test] fn a_court_purchase_lands_in_the_crowns_stock() {
    // keep 으로 State(n) 에 접시 3, Crown(n) 에는 없음; 궁정이 귀족의 접시 하나를 왕실 금고로 삽니다: 그 품목과 국가의 Treasure::crown 이 1 오르고,
    // Treasure::state 는 3 그대로이며, 다른 행은 바뀌지 않습니다; fine_outside_coins 는 앞뒤가 같습니다.
}
#[test] fn the_two_stocks_are_saved_apart() {   // tests/metals_treasure.rs
    // State(0) 에 접시 3, Crown(0) 에 5: 저장하고 불러온 뒤 두 수치와 금속 뷰 (종류 3: 3단위, 종류 2: 5단위)가 같습니다.
    // 거부되는 것: 버전 1의 섹션, `state` 의 음수 단위, `state` 에 든 가공하지 않은 argen.
}
#[test] fn the_court_buys_nothing_while_the_nation_is_behind() {
    // 원리금 지급 뒤 arrears > 0, 같은 주에 pay_tax 로 지갑이 목표액 위로 올라감 (raw_state_excess >= 0 을 단언), 비축 목표를 채움,
    // 금고 2_000, 나와 있는 세공품 하나: 주는 쪽이 CrownPurse(n) 인 Purchase 가 없고 crown_spent == 0. 연체금이 없는 같은 월드에서는 삽니다.
}
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 컴파일되지 않고, 그다음에는 실패합니다.
- [ ] **Step 3:** 구현합니다. `GoodsRecord::buyer` 를 읽으면서 `BankReserve` 를 가르는 곳을 모두 찾아, 레코드에 `CrownPurse` 가 올 수 있게 된 곳에 갈래를 만들고, 보고서에 목록을 적습니다. 아래 표에서 Task 7b에 맡긴 테스트를 고칩니다.
- [ ] **Step 4:** Step 1의 테스트, Task 7a의 테스트를 다시, 그리고 `-E 'test(/^(coinage\w*|metals\w*|coin_conservation)::/) | test(/sovereign/) | test(/identity_tests/)'` 를 돌립니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 커밋합니다.

### Task 8: 공표 수치와 뷰

**목표:** 각 국가의 재정 수치를 해를 마감할 때 확정하고, 클라이언트가 읽을 수 있게 합니다.

명세: A10, A4 ("따로 된 수치로 보여 준다"), 8절 ("각각 보여 준다").

**파일:**
- 새로 만듦: `views/fiscal.rs`, `tests/fiscal_views.rs`
- 수정: `economy/fiscal.rs` (`close_week`, 51주차와 턴 12), `views.rs`, `views/publications.rs` (`coinage` 옆, `:200`), `tests/serde_roundtrip.rs` (`:231`)
- 여기서 하지 않는 것(리드, 2026-12-22): `web/src/sim/types.ts` 와 `tests/web_fixtures.rs` 의 샘플. 패키지 C4가 4c의 다른 뷰와 함께 한 번의 웹 변경으로 더합니다.

**인터페이스:**
- 사용: `FiscalYear`, `Fiscal::published` (Task 2).
- 제공:

```rust
// views/fiscal.rs
pub struct FiscalView { pub nations: Vec<NationFiscal> }
pub struct NationFiscal { pub nation: i32, pub published: FiscalYear, pub fund_now: i64, pub crown_now: i64, pub behind_now: bool }
// views/publications.rs
pub fn fiscal(ctx: &SimContext) -> FiscalView;
```

`close_week` 는 턴 12와 매 51주차를 마감할 때, `E` 다음에 `published[n]` 을 확정합니다. 여섯 개의 연간 집계 값은 51주차를 마감할 때만 지우고 턴 12에는 지우지 않습니다. 그래서 첫 연말 수치가 0년 전체를 담습니다. `tax_cover` 와 `debt_ratio` 는 같은 `service_due`, `expected`, 담보 몫을 넣은 `fiscal_math` 에서 나옵니다. 그래서 둘 다 보여 줄 때는 언제나 `debt_ratio × tax_cover ≤ 1_000_000` 입니다.

- [ ] **Step 1: 실패하는 테스트를 씁니다** (`tests/fiscal_views.rs`)

```rust
#[test] fn a_nation_without_debt_shows_no_tax_cover()  // published.tax_cover == None, service_due == 0, debt_ratio == 0
#[test] fn the_view_shows_what_the_state_uses() {      // 해를 마감한 뒤, 채권이 있을 때: published.expected == Fiscal::expected;
    // published.room == 새 보유자 하나에 대한 state_room(..), 곧 BuyBond 가 받아들이는 금액; published.service_due == state_service_due(.., &[]);
    // published.tax_cover == tax_cover(service_due, expected, 250); published.fund == fund_of(n)
}
#[test] fn the_figures_do_not_move_inside_a_year()     // 1..50주차의 턴: `published` 는 바뀌지 않습니다; fund_now 는 계정을 따라갑니다
#[test] fn the_sources_of_service_sum_to_what_was_paid() { // 0년과 1년, 둘 다 원리금 지급이 있음: paid_from_fund + paid_from_excess + paid_under_target
    // == 그 해에 그 국가 채권의 보유자에게 지급된, turn_records 의 Interest + BondRedeem 의 Σ
}
#[test] fn closed_figures_survive_a_save()             // coinage_views.rs:46 처럼
#[test] fn the_fiscal_view_round_trips()               // serde, views_of_a_running_world_round_trip 안에서
```

- [ ] **Step 2:** 돌립니다. 기대 결과: 실패합니다.
- [ ] **Step 3:** 뷰를 serde 파생과 함께 구현합니다(`CoinageView` 처럼 `#[cfg_attr(feature = "serde", ..)]`). `web/` 아래의 파일은 바꾸지 않습니다.
- [ ] **Step 4:** Step 1의 테스트를 돌립니다. 기대 결과: 통과합니다.
- [ ] **Step 5:** 커밋합니다.

### Task 9: 패키지 게이트, 보고서, 4c 계획

- [ ] **Step 1:** 필터에 `fiscal\w*` 를 더해 패키지 게이트(실행 파일, 1절)를 돌립니다. 모든 실패는 아래 표에 있어서 고친 것이거나, `Docs/superpowers/testing.md` 의 알려진 목록에 있거나, 진행을 막는 문제입니다.
- [ ] **Step 2:** `.superpowers/sdd/plan4c/task-C1b-report.md` 를 씁니다: 커밋, 게이트 출력, 고친 모든 테스트와 그 이전 단언과 새 단언, Task 0의 답, Task 5c의 Step 3에서 찾은 것, 그리고 M3에서 달라질 픽스처(`fixtures/build/systems.json` 에 `agents.debt_service` 가 생깁니다; `fixtures/runs/*`; `fixtures/data/config_*.json` 에 두 키가 생깁니다; 턴 0 키에 `economy.fiscal` 이 생깁니다). 여기서는 어떤 픽스처도 다시 기록하지 않습니다.
- [ ] **Step 3 (빌더가 아니라 플래너):** `2026-12-13-finance-4c-credibility.md` 와 그 한국어 사본을 고칩니다: Global Constraints의 순서 줄(SC5); "State bond rules change only by spec T1 and X3" 줄(이제 이 개정안도 포함); Task 1A의 "지난주의 `behind_now` 를 읽는다"; Task 2A(이 패키지가 돌릴 수 없는 A8의 테스트: 긴급 청구서는 `state_room` 을 넘겨 국채를 팔지 않습니다. 청구서는 원리금 지급 뒤에 치르고, 그 채권 판매는 이 계획의 `state_room` 과 `raw_state_excess` 를 쓰며, 계정 태그); Task 3의 D1 문구(SC6); Task 6의 수치(엔진의 `FiscalView` 가 이미 있습니다. 그 웹 타입과 샘플은 거기, 곧 C4에서 더합니다). 실행 파일 4절에 패키지 C1b를 더합니다.

---

## 이 패키지가 깨뜨리는 테스트와 픽스처

읽어서 찾은 것입니다. 합칠 때 기본 테스트 묶음을 전부 돌리면 더 나올 수 있으며, 그것들에도 같은 규칙이 적용됩니다.

| 테스트 (`a2f8606e` 의 file:line) | 깨지는 이유 | 수리 (결코 더 약하게 하지 않음) | Task |
|---|---|---|---|
| `tests/systems_credit.rs:92` `state_bonds_move_idle_money_to_short_towns` | 턴 0에 1,000을 팝니다. 14주차 전에는 발행 여력이 0입니다 | 준비 단계에서 `give_expected` 를 불러 발행 여력이 1,000을 넘게 합니다. 테스트는 먼저 `state_room >= 1000` 을 단언하고, 그다음 예전 단언은 그대로 둡니다 | 4 |
| `tests/player_commands_b.rs:841` `the_player_buys_a_state_bond_and_earns_in_the_account` | 같음 | 같은 준비와 같은 첫 단언; 예전 단언은 그대로 | 4 |
| `tests/credibility_state.rs:40` 도우미 `room`; `:333` `targets_follow_the_path_not_the_supply` | `state_room` 의 시그니처가 새로 바뀌고 더는 경로를 읽지 않습니다 | 도우미가 새 시그니처를 받습니다. 테스트는 `state_excess` 에 대한 단언을 유지하고, 발행 여력 쪽 절반을 다음으로 바꿉니다: 공급이 10% 늘어도 발행 여력은 바뀌지 않고, **그리고** `E` 를 두 배로 하면 오릅니다 | 4 |
| `examples/coinage_report.rs:93-113` | `state_debt_limit` 을 씁니다 | Task 4 Step 3 | 4 |
| `tests/credibility_state.rs:430` 과 `year_end_debt_ratio` 를 손으로 설정하는 다른 테스트들 | 없음: 열과 그 범위는 그대로입니다 | 바꾸지 않음 | - |
| `tests/systems_credit.rs:117` `state_bonds_pay_interest_and_a_part_and_stop_while_the_state_is_behind` | 국고 지갑이 0일 때 이제 행에 `overdue` 도 쌓입니다 | 예전 단언 유지(액면은 9,000에 머물고, 이자 > 0, 새 채권 없음; 기금이 0이므로 앞 절반에서는 여전히 국고 지갑이 치릅니다). 추가: `overdue` > 0 이고 `Fiscal::arrears == interest + overdue` | 5b |
| `tests/credibility_custody.rs:276` `arrears_drain_custody_at_the_flight_pace`, `:288` `arrears_lower_the_years_figure` | `behind_now` 를 손으로 설정합니다. 이제는 원리금 지급 단계가 주를 시작할 때 그것을 씁니다 | 국가를 실제로 연체 상태로 만듭니다: 큰 액면으로 `add_state_bond` 를 하고 매주 `drain_wallet` 을 합니다. 테스트는 먼저 원리금 지급 단계 뒤에 `behind_now == 1` 을 단언하고, 그다음 예전 단언을 합니다 | 5b |
| `tests/credibility_state.rs:356`, `:369` (지급 누락, 연말의 복사) | `:369` 는 1e12 짜리 채권이 국가를 연체 상태로 만든다는 데 기댑니다: 여전히 참입니다. `:356` 은 스냅샷 뒤에 `behind_at_year_end` 를 손으로 설정합니다: 여전히 읽힙니다 | 돌려 봅니다. 실패할 때만, 윗줄의 규칙대로 바꿉니다 | 5b |
| `tests/common/credibility.rs:115` `served_interest`, `:139` `state_interest_to_player` | 주는 쪽이 `BankReserve(!issuer)` 인 `Interest` 를 셉니다 | 국가 발행자이면 `CreditSystem` 대신 `DebtServiceSystem` 을 돌리고, 그 국가의 `BankReserve` 와 `DebtFund` 가 주는 쪽인 것을 셉니다. 이것으로 `credibility_state.rs:307`, `:446`, `credibility_custody.rs:500`, `:617` 이 한꺼번에 고쳐집니다. 그 테스트들이 기대하는 숫자는 바뀌지 않습니다 | 5b |
| 채권 행을 열마다 직접 넣는 곳: `tests/common/credibility.rs:101` `add_player_bond`, `tests/credibility_state.rs:90` `add_bond`, `agents/bond_desk.rs:750` (인라인) | 표의 열이 하나 늘었습니다 | `overdue` 0도 넣습니다. 다른 것은 바꾸지 않습니다 | 5a |
| `resell` 을 직접 부르는 곳: `tests/private_banks_fund.rs:191` (`no bond bought back by the seller`), `agents/bond_desk.rs:721` (인라인, `Group(0)` 의 몫을 되팝니다) | `resell` 이 파는 쪽의 행을 받아 스스로 줄입니다 | 앞의 것은 우체국 은행의 마지막 행을 넘깁니다. 마지막 단언은 `own_rows == 5000 - sold` 가 되며, 파는 쪽이 되산 것이 없음을 여전히 보여 줍니다. 뒤의 것은 준비 단계에서 팔 행을 `add(0, group_holder(0), 100)` 으로 더하고 그 행을 넘깁니다. 예전 단언은 그대로입니다 | 5a |
| `raise` 를 직접 부르는 곳: `tests/private_banks_invest.rs:201`, `agents/bond_desk.rs:639` (인라인) | 없음: 둘 다 새 발행이고 `raise` 의 시그니처는 그대로입니다 | 바꾸지 않음. 돌려 봅니다 | 5a |
| 원리금 지급 단계가 돌기 전에, 이자가 있는 국가 행을 가진 월드를 저장하는 테스트 | 불러올 때의 검사가 `Fiscal::arrears` 와 Σ(interest + overdue)가 같기를 요구합니다 | 읽어서는 찾지 못했지만 몇 개 나올 수 있습니다. 준비 단계에서 원리금 지급 단계를 돌리거나 `Fiscal::arrears` 를 `state_arrears` 로 맞춥니다. 검사는 결코 느슨하게 하지 않습니다 | 5b |
| `tests/build.rs:138` `step_without_state_changing_systems_only_advances_the_clock` | 상태를 바꾸는 시스템이 새로 생깁니다 | 그 목록에 `agents.debt_service` 를 더합니다 | 5b |
| `lib.rs:56` `TURN0_KEYS`, `tests/build.rs:106`, `:129` | 새 섹션 | 키는 Task 2에서 더합니다. 두 해시 테스트는 M3에서 픽스처를 다시 기록할 때까지 기본 프로필 밖에 있습니다 | 2 |
| `tests/old_save.rs:19-148` | `agents.bonds` 가 버전 2입니다 | `agents.bonds` 버전 1인 저장은 거부됩니다. 그 경우를 기존 경우들 옆에 더합니다. 기존 경우는 그대로입니다 | 5a |
| `tests/credibility_state.rs:230` `week_51_arrears_that_refill_the_wallet_make_a_sound_year` | 그 국가가 국채를 가지고 있으면, 51주차를 마감할 때 통행료의 4분의 1이 기금으로 가고 국고 지갑은 덜 오릅니다 | 테스트는 준비 단계에서 그 국가에 대해 `state_debt == 0` 을 단언하고(샘플이 채권을 주면 그것을 없앱니다), 정확한 단언은 그대로 둡니다. 채권이 있는 쌍둥이 테스트는 국고 지갑 증가 + 기금 증가 == 통행료를 단언합니다 | 6 |
| 세금, 통행료, 수수료 뒤의 국고 지갑 잔액을 정확한 값으로 단언하는 인라인 테스트(`agents/intermediation/tax/weekly/tests.rs:67-516`, `arrears.rs:328`, `merchants/system/payment_tests.rs:371-483`, `hiring/succession_tests.rs:210`, `stats/account.rs:378`, `tests/systems_finance_b.rs:272`, `tests/policy_commands.rs:98`) | 깨질 것으로 보지 않습니다: 나누는 일은 주를 마감할 때 하고, 세금 종류의 둘째 레코드를 만들지 않으며, 이 월드들에는 국가 부채가 없거나 `Fiscal` 이 없습니다 | 돌려 봅니다. 실패한다면 `close_week` 가 부채 없이 또는 `try_get` 없이 돌았다는 뜻이며, 테스트가 아니라 이 패키지의 버그입니다 | 6 |
| `tests/systems_securities.rs:529` `money_totals_count_cash_where_it_is_and_deposits_only_once` | 국가의 합계에 기금과 금고가 들어가야 합니다 | 그 항등식에 두 잔액이 더해집니다. Task 2의 테스트가 이동이 어떤 합계도 바꾸지 않는다는 것을 증명합니다 | 2 |
| `tests/private_banks_wallet.rs:65` `state_spending_cannot_touch_custody` | 임금을 주는 쪽의 목록 | 기금과 왕실 금고가 보관 계정과 함께 금지된 쪽에 들어갑니다: 어떤 `Wage` 레코드도 둘 가운데 하나를 주는 쪽으로 갖지 않습니다 | 5b |
| `tests/coinage_mint.rs:120` `new_coins_land_in_the_minting_nations_wallet` | 조폐소의 이익은 이제 받는 쪽이 `CrownPurse` 입니다 | 국가별로: `BankReserve` 로 간 `Mint` + `CrownPurse` 로 간 `Mint` == `m.coins`, 그리고 `CrownPurse` 로 간 몫 == `max(mint_gain, 0)`; 다른 받는 쪽은 없습니다 | 7a |
| `tests/private_banks_ownership.rs:373` `treasury_dividend_goes_to_the_wallet`; 빌려주는 쪽이 국립 은행일 때의 `tests/bank_commands.rs:334`, `tests/consignment_bills.rs:215`, `:298` | 받는 쪽이 이제 `CrownPurse` 입니다 | 배당 테스트는 국고 지갑 대신 왕실 금고를 읽고, 정확한 금액은 그대로이며, 지갑이 움직이지 않았음을 단언합니다. 나머지는 `Interest` 부분의 받는 쪽만, 국립 은행일 때만 바뀝니다 | 7a |
| `tests/metals_pieces.rs:124` `noble_and_crown_buy_each_others_pieces_only_once`, `:157` `crown_buys_pieces_only_at_its_bullion_target` | 왕실의 지급 계정이 왕실 금고이고, 예산이 금고의 일부입니다 | 준비 단계에서 분개장 이체로 금고에 주화 2,000을 넣습니다(예산은 전과 같이 100). 정확한 금액은 그대로이며, 왕실이 치르는 곳에서는 금고를 읽습니다. 테스트가 `BankReserve(n)` 으로 내놓는 매물은 국가의 것이므로 그 주화는 그대로 국고 지갑에 들어가고, 테스트는 전과 같이 지갑을 읽습니다. 산 세공품은 그대로 `Treasure::crown` 에서 읽습니다 | 7b |
| `tests/metals_treasure.rs:75` `crown_treasure_excludes_bullion` | 계정 `BankReserve(n)` 은 이제 `Holder::State` 의 것입니다 | `Holder::State` 를 씁니다. 수치는 모두 그대로입니다. 한 줄을 더합니다: `offer(Holder::Crown(n), ..) == 0` 이고 왕실의 보유분은 움직이지 않습니다 | 7b |
| `tests/metals_treasure.rs:350`, `tests/metals_flows.rs:73`, `:106` (`Holder::Crown(0)` 에 둔 접시 30) | 없음: 열 `crown` 은 그대로입니다 | 바꾸지 않음. `tests/common/metals.rs:18` 이 `state` 도 읽습니다 | 7b |
| `tests/coinage_mint.rs:303-307`, `tests/coinage_policy.rs:106` | 없음: 보충은 지갑을 읽고, 금속 값은 그대로 지갑이 치릅니다 | 바꾸지 않음 | - |
| `tests/private_banks_founding.rs` 2년 실행(`issued_to_funds > 0`, `:182`) | 국가의 발행이 14주차에 시작합니다 | 돌려 봅니다. 실패하면 준비 단계에서 첫 줄처럼 `E` 를 줍니다. 단언은 바꾸지 않습니다 | 4 |
| `tests/coin_conservation.rs`, `tests/credibility_properties.rs:61`, `tests/money_long.rs`, `tests/private_banks_long.rs` | 두 계정이 모든 합계에 들어가야 합니다 | Task 2가 두 계정을 `Account::balances`, `seeding.rs`, `ledger.rs` 에 넣습니다. 테스트는 바뀌지 않습니다 | 2 |
| `tests/replay.rs`, `fes-golden check`, `fes-data/tests/config.rs:36-61`, `database.rs` 해시 테스트 | 기록된 바이트 | 기본 프로필 밖에 있습니다. Task 9 Step 2의 이유를 붙여 M3에서 다시 기록합니다 | M3 |

## 리드의 답, 2026-12-22

위 Task들에 반영했습니다.

- **명세 수정.** SC1부터 SC7까지와 SC9는 제안대로 받아들였습니다. SC5: 국채 원리금 지급은 국고 지갑에서 지급하는 모든 시스템보다 먼저 돌고, `behind_now` 는 이번 주의 표시입니다.
- **분류(SC1).** `MiningRight` 는 세금입니다. 플레이어의 `Fee` 와 `LobbyFee` 는 세금입니다. 국립 은행 대출의 이자는 세금이 아니라 왕실 수입입니다.
- **치르지 못한 이자에 붙는 이자(SC4).** 치르지 못한 이자에는 그 채권의 이율로 이자가 붙습니다. 보유자는 손해 없이 돌려받습니다. 채무 불이행은 없고, 늦어지면 그 값을 치릅니다.
- **`credit.state_debt_permille` (SC6).** 출하 값 그대로 켜고 끄는 스위치로 남깁니다. 이 때문에 고치는 테스트는 없습니다.
- **보유자 사이의 순서.** 모자라는 부분은 그 주에 각 보유자가 받아야 할 금액에 비례해 정수로 나눕니다. 남는 주화는 나머지가 가장 큰 쪽부터 주고, 같으면 행 순서를 따릅니다(`share_shortfall`, Task 1과 Task 5b). "마지막 행부터"는 코드의 우연이었습니다.
- **벤치.** 이 패키지에서는 돌리지 않습니다. 벤치는 M3에서 합칠 때만 돌립니다. 매 턴에 늘어나는 일은 Global Constraints에 적었습니다.
- **웹 타입.** 여기서 하지 않습니다. 뷰의 웹 타입은 한 번의 변경으로 C4로 옮깁니다(Task 8).

## 사용자와 리드의 답, 2026-12-23

- **SC8(사용자).** 8a절의 왕실 내탕금입니다. 금고는 새 주화 전부가 아니라 조폐소의 이익을 받습니다. Task 5b에서 원리금 지급의 출처가 아닙니다. 궁정의 세공품 값을 치르고, 모자란 국고 지갑을 채웁니다.
- **채굴과 주조(사용자).** 8b절입니다. 채굴권은 국가의 것입니다(`MiningRight` 는 세금으로 남고, 국고 지갑이 금속을 선매하고 보유하고 팔며, 4m P1과 4c X3a는 그대로입니다). 주조권은 왕실의 것입니다(조폐소의 이익만).
- **판 보물(사용자).** 파는 쪽이 정합니다. 왕실의 세공품을 판 주화는 왕실 금고로, 국가의 금속과 세공품을 판 주화는 국고 지갑으로 가며, 주화에 꼬리표를 달지 않습니다(8b절). 리드의 이전 판단을 대신합니다. 이 패키지는 두 보유분을 갈라 둡니다(Task 7b). 판매는 C2의 일입니다.
- **연체 상태인 국가(리드의 판단).** 교부는 목표액까지 모자란 금액에 연체금을 더한 만큼입니다. Task 7a의 규칙 4입니다.
- **궁정의 예산(리드의 판단).** 금고의 일부입니다. 지갑이 목표액 아래인 동안 궁정은 아무것도 사지 않습니다. Task 7b, SC10입니다.

- **긴급 비용을 위해 판 보물(리드의 판단, SC11).** 왕실 금고는 그 주의 긴급 비용 가운데 지갑의 초과분이 대지 못하는 부분을, 국채를 팔기 전에 줍니다. 이 패키지가 아니라 패키지 C2가 만듭니다.

## 리뷰 1에 대한 답

`.superpowers/sdd/state-bond/plan-review-1.md` (판정 REVISE)을 C1 브랜치의 `fecc7ff2` 와 대조했습니다. 모든 항목이 맞습니다. 거절한 것은 없고, 개정안의 규칙도 바뀌지 않습니다.

| 항목 | 이제 계획이 말하는 것 |
|---|---|
| B1 | `close_week` 는 `finish:stats` 앞에서 돕니다. 이 패키지는 그 뒤에 아무것도 기록하지 않습니다. Task 0, 3 |
| B2 | `week_receipts` 는 이번 턴만 읽습니다. 한 분기의 두 주에 걸친 테스트를 둡니다. Task 3 |
| B3 | `start_next` 와 `need` 가 보류를 거치고, 저마다 테스트가 있습니다. 자리를 하나 더 찾았습니다. 끝난 사업이 `open_facility` 에서 밑천과 시작 현금을 치릅니다. 이제 기다립니다. Task 5c |
| B4 | 액면의 주인은 `move_holding` 으로만 바뀝니다. 연체 원금이 올림으로 함께 가고, 잘못된 `overdue` 는 불러올 때 거부합니다. Task 5a |
| B5 | 원리금 지급 앞에 허용되는 지급을 적었습니다. 둘을 더 찾았고, 둘 다 이미 막혀 있습니다(플레이어가 받는 정책 대출, 각본의 이자 지급). Task 0 |
| S1 | 예외를 종류와 받는 쪽으로 적었습니다. Task 5c부터 테스트에 들어 있으므로 Task 6에서 고칠 것이 없습니다. Task 5c |
| S2 | 원리금 지급을 행마다 더합니다. 새 행에는 상한이 필요 없습니다. 판매를 어떻게 나눌지 미리 알므로 수치가 정확합니다. Task 4 |
| S3 | 일정은 `face − overdue` 로 계산하고 연체금은 한 번 더합니다. 그 열을 더하는 Task 5a |
| S4 | 궁정도 `!held(n)` 이어야 삽니다. Task 7b |
| S5 | `turn_records` 가 분기 말에는 보관된 기간을 읽습니다. Task 3부터 8까지 |
| S6 | 연간 집계 값을 턴 12에 지우지 않습니다. Task 8 |
| S7 | `held` 의 기본은 거짓입니다. `debt_hold` 는 `PartialEq` 에 남고, 시작할 때와 불러올 때 채웁니다. Task 5c |
| S8 | `agents.bonds` 버전 1은 거부합니다. `since` 는 쓰지 않습니다. Task 5a |
| S9 | Task 7을 7a와 7b로 나눴습니다 |
| 참고 | `share_shortfall` 과 되돌려 더하는 식은 `i128`; `bonds_paid` 는 계속 국채도 셉니다; A8의 테스트는 C2로 갑니다 |

## 리뷰 2에 대한 답

`.superpowers/sdd/state-bond/plan-review-2.md` 를 `a2f8606e` 와 대조했습니다. 모든 항목을 받아들였습니다.

| 항목 | 이제 계획이 말하는 것 |
|---|---|
| N1 | 플레이어가 산 국가 소유 물건에 붙는 시장 요금을 목록 (b)에 넣었습니다. Task 0 |
| N2 | 리드의 판단 (ii): 보류 중인 국가의 끝난 사업은 새해를 넘겨도 남고, 보류가 끝나면 엽니다. 보류 중이 아닌 국가는 지금처럼 버립니다. 보류 검사는 `opening_seed` 보다 앞에 둡니다. Task 5c |
| F1 | `allotment` 가 받는 쪽과 `resale` 을 받습니다. Task 4 |
| F2 | `resell` 이 파는 쪽의 행을 받습니다. `raise` 는 새 발행에만 쓰고 시그니처는 그대로입니다. 직접 부르는 곳을 표에 적었습니다. Task 5a |
| F3 | 압류된 시설의 주주를 허용 목록에 넣었습니다. Task 5c |
| F4 | Task 5를 5a와 5b로 나눴습니다(리뷰 3에서 5c를 더 나눴습니다). `Fiscal::arrears` 를 불러올 때 검사하는 것은 그 수치를 처음 쓰는 5b에서 더합니다 |
| 참고 | 원리금 지급 전에 이자를 저장하는 준비 단계: 표에 한 줄로 적었습니다 |

## 리뷰 3에 대한 답

`.superpowers/sdd/state-bond/plan-review-3-fresh.md` 를 `a2f8606e` 와 대조했습니다. 모든 항목을 받아들였고, N5는 바꿀 것이 없었습니다.

| 항목 | 이제 계획이 말하는 것 |
|---|---|
| B1 | 꼬리표와 반환을 뺐습니다. 파는 쪽이나 부르는 곳은 바뀌지 않습니다. 그 뒤 사용자가 파는 쪽의 계정이 받는다고 정했으므로(8b절), Task 7b가 왕실의 세공품과 국가의 세공품을 갈라 둡니다. Global Constraints, Task 7b, SC11 |
| S1 | `FiscalYear` 와 그 저장 형식이 Task 2에 있습니다 |
| S2 | `STATS_VERSION` 은 24로 두며, 이유를 적었습니다. "이 계획의 결정" 절 |
| S3 | 단언은 그 국가가 판 곳에만 있고, 상한 위에 있는 국가의 테스트를 더했습니다. Task 4 |
| S4 | `sell_holdings` 는 지금 보고 있는 행을 넘깁니다. `move_holding` 은 그 행의 액면을 넘지 못합니다. 테스트에 발행자가 같은 행 둘이 있습니다. Task 5a |
| S5 | 갈고리는 `DebtServiceSystem` 의 것입니다. 불러온 뒤의 `spendable` 단언은 따로 된 테스트입니다. Task 5c |
| S6 | `close_week` 는 필요한 넷이 모두 있지 않으면 돌아갑니다. Task 3 |
| S7 | Task 5b를 5b(원리금 지급, 연체금)와 5c(보류와 지출하는 자리들)로 나눴습니다 |
| S8 | 더한 것: 지갑이 치르지 못한 담보 몫(Task 6), 받을 것이 없는 경우(Task 1), 창구의 나누는 규칙으로 본 꼭 맞는 발행 여력(Task 4), 보류의 끝(Task 5c), 스냅샷 앞의 교부(Task 7a). 동일성과 보존 실행은 지키는 테스트라고 적었습니다(Task 6) |
| N1 | `Commands` 와 `Lod` 의 시스템을 목록 (b)에 넣었고, "그 주의 첫 시스템"이라는 말을 정확하게 고쳤습니다. Task 0 |
| N2 | 규칙은 바꾸지 않습니다. "알려진 영향" 절 |
| N3 | 크기와 함께 적었습니다. Task 5a |
| N4 | `saturating_mul`. Task 4 |
| N5 | 이미 거부합니다. `fes-data/src/config/credit.rs:32` 가 `state_bond_weeks < 1` 을 받지 않습니다 |
| N6 | Task 0이 개정안이 있는 브랜치와 커밋을 적습니다 |
| N7 | SC2의 문구를 고쳤습니다. 담보 몫은 한 주보다 더 늦을 수 있지만 잃지는 않습니다 |

## 알려진 영향

밸런스 작업을 위한 기록입니다. 이 때문에 여기서 바꾸는 규칙은 없습니다.

- **왕실 금고가 치를 수 있는데도 한 주 동안 연체 상태가 됩니다.** 연체금은 w주의 원리금 지급에서 생기고, 금고는 w주를 마감할 때 교부하며, 연체금은 w + 1주의 원리금 지급에서 갚습니다. 금고는 원리금 지급의 출처가 아니므로(8a절), 금고가 가득한 국가도 한 주 동안 연체 상태일 수 있습니다. w가 51주차이면 `behind_at_year_end` 가 1이 되고(`economy/fiscal_year.rs:41`), 그 국가의 그해 재정 점수는 0입니다.

## 다른 작업과 맞물리는 곳

- **상인의 도로 통행료(통계 계획).** 통계 계획은 지금 `Tax` 로 기록하는 상인의 도로 통행료(`agents/merchants/flow_requests.rs:453`, `agents/merchants/job_trip.rs:179`)를 별도의 종류로 나눌 수 있습니다. 그러면 A2의 목록에 새 종류가 들어가야 합니다. `receipt_class` 는 그것을 `Tax` 로 분류하고, `every_kind_has_a_decided_class` 의 집합에도 더합니다. 그러지 않으면 세금 수입이 통행료만큼 줄고, 담보 몫과 발행 여력도 함께 줄어듭니다. `receipt_class` 는 `_` 갈래 없이 모든 종류를 `match` 에 이름으로 적으므로, 새 종류는 분류하기 전에는 컴파일되지 않습니다. 두 계획 모두 태그를 하나 더합니다. 나중에 들어가는 쪽이 46 다음의 비어 있는 태그를 쓰고, 다른 쪽의 47을 다시 쓰지 않습니다.

- **세공품과 금속의 판매(패키지 C2).** 왕실은 자기 보유분(`Holder::Crown`)에서 팔고, 사는 쪽은 `CrownPurse(n)` 에 치릅니다. 국가는 자기 금속과 자기 세공품(`Holder::State`)을 팔고, 사는 쪽은 국고 지갑에 치릅니다. C2가 `CrownPurse` 의 매물을 더합니다. `is_sovereign`, `markets/lots.rs:210-240` 의 새 소유자 코드(더하기만 하므로 이 패키지가 저장하는 것은 바뀌지 않습니다), 국가나 귀족 같은 판매자에게 치르는 모든 곳의 `CrownPurse` 갈래, `Holder::Crown` 의 `offer` 입니다. 이 판매의 주화는 세금이 아니며 `crown_received` 에 셉니다. X3a와 SC11은 이 규칙과 함께 읽습니다. 국가가 긴급 비용을 위해 판 것은 지갑의 초과분에 들어 있고, 왕실이 판 것은 왕실 금고의 `CrownGrant` 로만 그 비용에 닿습니다. 국가의 보유분은 비어서 시작하고 여기서 채우는 것이 없으므로, 긴급 상황에서 내놓을 수 있는 세공품은 왕실의 것입니다.

## 리드에게 묻는 열린 질문

없습니다. 보물에 대한 질문은 사용자가 2026-12-23에 답했습니다. 파는 쪽이 정합니다(8b절).
