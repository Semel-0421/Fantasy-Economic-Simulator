# 상인의 출구: 구현 계획

상태: 2026-12-23 사용자 승인. 구현은 통계 작업이 `claude/plan4a-impl`에 합쳐진 뒤 시작합니다.

영문 원본: `2026-12-23-merchant-exits.md`. 두 문서가 다르면 영문 원본을 따릅니다. 코드 블록은 원본과 같습니다.

> **에이전트 작업자에게:** 필수 하위 스킬: 이 계획을 Task 단위로 구현할 때 superpowers:subagent-driven-development 또는 superpowers:executing-plans 를 씁니다. 각 Step은 진행 상황을 적도록 체크박스(`- [ ]`) 문법을 씁니다. 먼저 `AGENTS.md` 와 `Docs/superpowers/agent-rules.md` 를 읽습니다.

**목표:** 모든 상인 줄이 규칙에 따라 "0주화" 상태를 벗어납니다. 소속 상인은 회사의 자본으로 일하고 이익을 나누거나 해고됩니다. 자기 계정 줄은 갚거나 파산하며, 파산하면 빚이 끝납니다.

**구조:** `agents.contracts` 에 저장되는 장부 둘을 더합니다. `PartnershipBook`(지분, 운영 계정, 자본 빚)과 `ExitBook`(줄별 대기, 파산 재단)입니다. 설계 5.3의 모든 수치는 한 파일의 순수 함수입니다. 회사와 소속 상인 사이의 주화는 모두 함수 하나, `move_coins` 로 움직입니다. 이 함수는 공통 트레이트를 통해 월드와 분리된 상인 작업 안에서 똑같이 동작합니다. E부가 떠나는 동업자의 빚을 B부와 C부(자기 빚, 파산, 재단, 대출)에 넘기므로 B부와 C부를 먼저 만듭니다.

**기술 스택:** Rust (`engine/fes-sim`, `engine/fes-data`), 주화는 `i64` 정수, 곱은 `i128`. 새 의존성은 없습니다.

**명세:** `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md` (2026-12-23 사용자 승인). 아래의 절 번호와 예제 번호는 설계의 것입니다. 설계의 문구가 분명하지 않은 곳에서 여기서 쓴 해석은 "설계에서 찾은 결함"에 있습니다.

**이 계획을 쓰려고 읽은 코드:** `claude/merchant-exits-plan` 의 `d0dc50e`, 곧 `origin/claude/plan4a-impl` 의 `d864b8a` 에 설계를 합친 트리입니다. 모든 `file:line` 은 그 트리 기준이며, 따로 적지 않으면 `engine/fes-sim/src/agents/` 아래입니다. 진행 중인 두 빌드가 합쳐진 뒤 Task 0이 다시 확인합니다.

## 설계에서 찾은 결함 (리드에게)

모델 스크립트와 본문을 규칙별로 비교했습니다(부록). Task는 **쓴 해석**대로 만듭니다. 리드가 2026-12-23에 해석을 확인했습니다. F15는 사용자가 정했고, 설계에는 수정 사항으로 들어 있습니다(설계 16절).

| # | 위치 | 결함 | 쓴 해석 |
|---|---|---|---|
| F1 | 6.4의 ③과 ⑥ | ⑥은 부담하는 쪽으로 "손해배상의 고객"을 들지만, ③은 넘겨받은 것까지 화주와 위탁자의 청구를 모두 담습니다. 운송의 손해배상과 위약금은 화주의 청구입니다(V34, `custody/freight.rs:75`). 빚 하나에 순위가 둘입니다. | ③. ⑥에는 고객에게 줄 것이 없습니다. |
| F2 | 6.3, 5.8 | "한 묶음의 청구가 모두 갚인 뒤에만 잉여가 소유 집단에 간다"와 "잉여는 더 오래된 묶음에 간다"(남겨 둔 회사)가 어긋납니다. 스크립트는 물건이 어느 묶음에서 왔든 목록 순서로 갚습니다. | 대금은 그 재고가 속한 묶음을 먼저, 다음은 청구가 남은 더 오래된 묶음을 오래된 순으로, 다음은 더 새 묶음을 갚고, 마지막에만 소유자에게 갑니다. |
| F3 | 5.8 후계자 | 스크립트는 첫 줄을 고릅니다. 본문은 가장 오래 일한 줄, 다음은 낮은 줄입니다. | 본문. |
| F4 | 5.8 옛 자본 빚 | "회사의 재산이 그때 다른 빚을 넘어 가져오는 만큼까지"인데, 남겨 둔 회사를 닫을 때 스크립트는 재고의 가치만 봅니다. 회사를 남겨 둔 사이 후계자가 파산했으면 그 한도가 여전히 적용되는지 본문에 없습니다. 스크립트는 그때 빚을 전액 넘깁니다. | 두 경우 모두 본문의 한도를 적용합니다. 닫을 때 E + 옛 자본 빚 + 차량의 Σ(딜러 호가 − 장부가)로 잽니다(스크립트의 `brings`). |
| F5 | 5.8 남겨 둔 회사 | "받는 모든 주화로 … 빚을 먼저 갚는다"는 매주로 읽히지만, 지금 `retry_estate` 는 분기 개장에만 돕니다(`hiring/lifecycle.rs:480`). | 매주, 이미 있는 순위별 지급(`settle_memberless_estate`, `custody/close.rs:83`)으로 운영비 체납보다 먼저 갚습니다. 다른 주간 단계는 고객보다 세금을 먼저 내게 되므로 남겨 둔 회사를 건너뜁니다. 폐업은 개장 때 그대로 합니다. |
| F6 | 6.6 | "첫 파산은 바로 재시작할 수 있다"가 스크립트에 없습니다. 모든 파산에 대기를 적용합니다. | 본문. |
| F7 | 5.8 인수 | 본문은 동업자에게 넘어가는 빚의 나이를 유지하고, 스크립트는 0에서 시작합니다. 예제 8은 본문이어야 성립합니다. | 본문. |
| F8 | 5.8 "담보로 잡히지 않은 재고로" | 재고 한 묶음을 나누는 방법이 없습니다. 스크립트는 통째로만 넘깁니다. | 단위로 나누고 내림합니다. 줄은 빚진 것보다 많이 주지 않습니다. 남은 빚은 상계와 인수로 넘어갑니다. |
| F9 | 6.3 | 파산자의 떼어 둔 주화(Z), 곧 주문 예약금, 보증금, 예치금에 대한 말이 없습니다. | 지금처럼(`merchants/bankrupt.rs:46-114`) 주문과 요청을 먼저 취소합니다. Z는 줄로 돌아와 6.4에 따라 쓰입니다. |
| F10 | 5.4 "지금의 호출처" | 회사 소속 줄의 주화를 옮기거나 세는 경로 넷이 빠져 있습니다: `payable_without_reserve_limit`(`hiring.rs:511-563`), `pay_from_estate`(`custody/payment.rs:309-346`), 이전 중인 소속 상인의 주화(`relocation/cash.rs:12`, `:245-261`), 차량 매각(`merchant_vehicles.rs`, `order_system.rs:399-455`). | 넷 모두 Task 8과 9에 있습니다. 순위를 매기거나 예측만 하는 읽기는 Task 8에 "변경 없음"으로 적었습니다. |
| F11 | 8절 개장 1단계 | "퇴사의 값을 매기기 전"인데, `prepare_hires`(`hiring/lifecycle.rs:315`)는 퇴사보다 먼저 고용의 값도 매깁니다. | 정산은 `apply_opening` 의 첫 호출이며 `prepare_hires` 보다 앞입니다. |
| F12 | 10절 옛 저장 | 진행 중인 두 빌드가 합쳐지면 통계 섹션 22~24와 `agents.bonds` 1이 거부되므로, 이 패키지 이전의 저장은 어느 것도 통째로 불러오지 못합니다. | 이관은 없습니다(리드, 2026-12-23). 설계 10절 끝과 다릅니다. 더 오래된 계약 섹션은 버전 오류로 거부합니다. |
| F13 | 6.1 | 스크립트에서는 6.1의 단계가 대출도 갚고 대출의 나이도 `bankrupt_weeks` 에 들어갑니다. | 본문: 대출과 어음은 자기 상환과 한도를 유지합니다. |
| F14 | 6.6 | 스크립트는 휴면 줄을 회사가 고용하지 못하게 합니다. 본문은 허용합니다. | 본문. |
| F15 | 5.8의 3단계 | "그래도 남는 것은 받는 집단이 값을 치르거나 퇴직 처리한다"는 떠나는 줄이 쥔 것보다 많이 빚지면 닫히지 않습니다. 예(스크립트): S가 100씩인 동업자 둘, 회사 0주화, 아직 벌지 않은 예치금 80을 이미 씀: E −80, C −40, 떠나는 줄은 가진 것이 없고, 예치금은 넘겨받을 수 있는 빚이 아닙니다. 아직 매기지 않은 세금도 같은 모양입니다. | **[사용자 12-23]** 값을 매기고 퇴직 처리하는 것은 넘겨준 뒤 줄이 쥔 것까지, 곧 `min(초과분, h)` 이고 h ≤ 0이면 없습니다. 나머지는 떠나는 줄이 회사에 지는 자기 빚입니다(설계 16절). 남는 동업자는 퇴사 때 아무것도 지지 않습니다. |
| F16 | 5.8 폐업, V50 | V50은 돌아가는 줄의 이전 가격을 분사 청구권과 상계합니다. 마지막 동업자에게는 초과분이 없으므로 가격도 없고 상계할 것도 없습니다. 설계는 청구권의 나머지를 탕감한다고만 합니다(V11). | 회사가 순위 ①~④ 다음에 자기 주화로 청구권을 갚고 나머지는 탕감합니다. 상계는 없습니다. |

F3, F6, F7, F13, F14는 스크립트만 벗어난 곳입니다. 본문이 분명하므로 본문을 따릅니다. F1, F2, F4, F5, F8, F16은 해석에 따라 돈을 받는 사람이 달라지며 리드가 확인했습니다. F15는 사용자가 정했습니다. 승인된 값을 바꾸는 것은 없습니다.

## Global Constraints

- **[사용자 12-23]** 회사가 운영 자금을 채우고 이익의 계약 비율을 가져갑니다. 나누기 전에 자본이 먼저 돌아오고 손실은 이월됩니다. 무역회사와 운송회사는 합명회사입니다. 이익은 지분에 따라 나눕니다. 소속 상인에게서의 인출은 회사의 빚에 대한 무한 책임뿐입니다. 파산은 빚을 끝냅니다. 부과금은 소속 상인 자신의 자본에도 닿습니다.
- 어떤 규칙도 주화를 만들거나 없애지 않습니다. 모든 이동은 분개장 이체이고, 탕감은 발생 기록이며 주화를 옮기지 않습니다. 어떤 계정도 0 아래로 가지 않고, 저장되는 수치는 음수가 되지 않습니다.
- **NPC 전용:** E부의 당사자는 NPC뿐입니다(D5). B부와 C부는 플레이어가 소유한 줄에도 적용합니다. 시설의 직접 고용에는 지분도 운영 계정도 없으며 동작이 바뀌지 않습니다.
- 5.3의 공식을 그대로 씁니다. 금액은 `i128` 로 곱하고 한 번 나누며 내림합니다. 나누기는 분배 함수 하나만 씁니다.
- A, K, F, X, P, L, W는 줄 본거지의 통화이고 S, S0, E, G, C는 회사 본거지의 통화입니다.
- 설정 값은 아래 키 뒤의 임시값이며 `data/free/config.csv` 와 `data/fullscale/config.csv` 에 쓰지 않습니다. 그래서 데이터 해시는 움직이지 않습니다.
- **저장 버전:** `agents.contracts` 가 13에서 **14**로 갑니다. **이관 없음:** 14 아래의 섹션은 다른 패키지처럼 버전 오류로 거부합니다. 합류 뒤에는 이 패키지 이전의 저장이 통째로 불러와지지 않으며, 픽스처는 M3 합류 때 다시 기록합니다.
- 테스트는 메커니즘과 기술적 오류를 확인합니다. 실행에서 기록한 숫자를 고정하지 않습니다. 설계의 예제는 손으로 유도한 값이므로 고정합니다. 각본이 있는 테스트는 결과보다 먼저 규칙이 읽는 상태를 단언합니다.
- 옛 테스트를 고칠 때, 같거나 더 강한 단언 없이 단언을 지우지 않습니다.
- 골든 픽스처는 나중 합류 때 다시 기록합니다. 해시가 같은지는 게이트가 아닙니다. 긴 실행과 벤치는 이 패키지에 없습니다.
- Task마다 커밋 하나, 경로를 지정하고 공동 작성자 트레일러를 붙입니다. `git add -A` 와 훅 건너뛰기는 금지입니다. 저장소는 공개이므로 코드, 테스트, 보고서, 커밋에 개인 정보를 넣지 않습니다.
- 보고서: `.superpowers/sdd/merchant-exits/task-N-report.md` (`git add -f`). 사용자에게 물을 것은 먼저 플래너에게 보냅니다.

### 설정 키

새 파일 `engine/fes-data/src/config/merchant_exits.rs`, 구조체 `MerchantExits`, 필드 `config.merchant_exits`.

| 키 | 필드 | 기본값 | 거부 |
|---|---|---|---|
| `merchants.profit_share_trading_permille` | `profit_share_trading: i64` | 500 | 0..=1000 밖 |
| `merchants.profit_share_carrier_permille` | `profit_share_carrier: i64` | 500 | 0..=1000 밖 |
| `merchants.trade_weeks_trading` | `trade_weeks_trading: i32` | 8 | 1 미만 |
| `merchants.trade_weeks_carrier` | `trade_weeks_carrier: i32` | 8 | 1 미만 |
| `merchants.capital_ceiling` | `capital_ceiling: i64` (× W) | 5 | 1 미만 |
| `merchants.loss_limit` | `loss_limit: i64` (× W) | 3 | 1 미만 |
| `merchants.partner_reserve_weeks` | `partner_reserve_weeks: i32` | 13 | 0 미만 |
| `merchants.stall_weeks` | `stall_weeks: i32` | 13 | 1 미만 |
| `merchants.idle_weeks` | `idle_weeks: i32` | 26 | 1 미만 |
| `merchants.loan_default_weeks` | `loan_default_weeks: i32` | 26 | `bank.grace_weeks` 이하 |
| `merchants.bill_default_weeks` | `bill_default_weeks: i32` | 13 | 1 미만 |
| `merchants.exit_wait_weeks` | `exit_wait_weeks: i32` | 13 | 1 미만 |
| `merchants.restart_wait_weeks` | `restart_wait_weeks: i32` | 52 | 0 미만 |
| `merchants.loan_wait_weeks` | `loan_wait_weeks: i32` | 52 | 0 미만 |

`merchants.bankrupt_weeks`(5)는 이름을 유지하며, 이제 가장 오래 못 갚은 빚의 나이를 셉니다(A24).

### 태그

이체 종류 **49 `ProfitShare`, 50 `PartnerDistribution`, 51 `EstateRecovery`** (47 `CrownGrant` 와 48 `RoadToll` 은 진행 중인 빌드의 것). `DebtKind` **11 `OwnUpkeep`, 12 `OwnRouteFee`**. 집단 종류 **11 `KIND_MERCHANT_ESTATE`**. 새 계정 태그는 없습니다. 파산 재단은 집단입니다.

## Review Focus

1. **본거지 통화가 회사와 다른 소속 상인.** 모델에는 통화가 하나뿐입니다. 두 통화에 걸친 청구, 정산, 퇴사는 통화별로 주화를 보존하고, 줄의 몫을 계정에 적고, 수수료를 회사에 남겨야 합니다. 테스트는 Task 9(`a_call_across_currencies_books_the_rows_side`), Task 11, Task 14(`..._across_currencies_...`).
2. **소속 상인이 K, F와 이전 지갑의 주화를 가진 채 이전하는 회사.** 그 주화는 Z로 칩니다. 전후의 수치는 환율과 수수료만큼만 다릅니다. 테스트는 Task 12(`a_relocating_company_keeps_its_figures`).
3. **썩는 재단의 물건.** 담보로 잡힌 재고가 0단위가 되면 담보권은 재고 없는 미지급 청구가 되고, 패닉이 없으며, 재단은 끝날 수 있습니다. 테스트는 Task 4(`a_lien_on_a_spoiled_lot_becomes_an_open_claim`).
4. **더는 없는 채권자.** 재단이 지급할 때 청구에 적힌 은행, 시설, 옛 동업자가 망했거나 닫혔거나 재시작했습니다. 주화는 `Account::canonical` 이나 옛 동업자의 재단에 닿고, 죽은 계정에는 가지 않습니다. 테스트는 Task 5(`a_recovery_for_a_gone_creditor_reaches_its_successor`).
5. **큰 수.** 지분과 이익의 곱이 `i64::MAX` 를 넘습니다. 분배는 정확하고 넘치지 않습니다. 테스트는 Task 2(`the_split_is_exact_for_the_largest_amounts`).

---

## 지금 엔진이 하는 일

| 대상 | 위치 | 하는 일 |
|---|---|---|
| 줄의 고용주 | `intermediation/hiring.rs:29-41` `payroll_employer` | 소속 상인의 회사, 또는 직접 고용의 시설 집단 |
| 소속 상인에게서의 인출 | `intermediation/hiring.rs:74-124` `fund_group_cash_from` | 집단 주화, 다음은 줄 순서로 줄의 모든 주화, `InternalFunding` |
| 개장 회수 | `seeding/opening.rs:98-124` | 운영 현금을 넘는 주화가 집단으로 갑니다. 누구 것이었는지는 남지 않습니다. |
| 나중에 만든 회사 | `intermediation/hiring/succession.rs:228-283` `form_company` | 매수 또는 분사, 무이자 청구권 |
| 분기 개장 | `intermediation/hiring/lifecycle.rs:309-394` `apply_opening` | 고용의 값 매기기, 퇴사의 계획과 적용, 회사 정산, 고용 완료, 역할 적용. 거절되면 `OpeningCheckpoint` 에서 다시 합니다. |
| 퇴사 | `lifecycle.rs:838-921` `release`; `succession.rs:650-688` `close_with_member`, `:690-697` `retain_estate`, `:721-748` `settle_final_estate` | 시장 가격, 퇴직 처리, 폐업. 못 갚은 빚은 `:828-865` 에서 탕감 |
| 강제 해고 | `intermediation/hiring.rs:583-622` `update_dismissals`; `hiring/mandatory.rs` | 밀린 임금만 |
| 자기 계정의 유지비 | `merchants/job.rs:751-778` | 모자란 금액은 분개장의 메모뿐입니다. `negative_weeks` 가 세고, 한 주만 내면 0이 됩니다. |
| 파산 | `merchants/bankrupt.rs:39-114`, `:120-199`, `:201-257` | 대출, 어음, 계약, 다른 대륙, 가난한 집단이 막습니다. |
| 압류 | `bank_npc.rs:265-346` | 다른 대륙이면 그냥 돌아갑니다(`:270-272`). |
| 어음 재시도 | `credit/secured.rs:641-687` `service_bills` | 끝없는 상환 청구 |
| 부과금 | `labor_market.rs:82-150` `pay_wages` | 고용된 줄은 건너뛰고, 임금 지급 뒤에 돕니다. |
| 주말 | `../pipeline.rs:282-346` `finish_turn` | 회사세, 운영비 체납, 통계 |
| 판매 대금 | `../economy/settlement/charges.rs:75-108` `cash_sale_as` → `credit/liens.rs` `settle_liens` | 팔린 재고를 칸과 순번으로 알고 소유자에게 지급하는 한 곳 |

## 이 계획의 결정

설계 15절의 질문과 코드가 열어 둔 것에 대한 답입니다.

| 질문 | 결정 |
|---|---|
| 운영 계정이 없는 소속 상인 | `move_coins` 와 `fund_group_cash_from` 은 지금처럼 다룹니다. 그런 줄은 단위 테스트에만 있습니다. Task 17은 시뮬레이션의 모든 소속 상인에게 계정이 있음을 단언합니다. 그래서 직접 고용과 옛 테스트 장치는 바뀌지 않습니다. |
| 자본 빚을 두는 곳 | `debts` 가 아니라 자기 목록 `PartnershipBook.capital_debts`. 모든 것보다 후순위이고, `debts` 를 읽는 모든 곳이 빼야 하며, 필드 셋이 더 필요하기 때문입니다. |
| 떠나는 줄이 쥔 것보다 많이 빚진 것(F15) | **[사용자 12-23]** 채무자 `Account::Merchant(row)`, 채권자 `Account::Group(company)` 인 `CapitalDebt`. `made` 와 `taken_over` 는 퇴사한 턴이고 통화는 회사의 것입니다. 새 종류는 만들지 않습니다. 이 기록은 어떤 채무자와 채권자도 담고, `PartnershipBook::valid` 는 새 코드라 이 짝을 받아들이며(넘겨받은 자본 빚은 이미 채무자가 상인), 순위 ⑧, `taken_over` 부터의 나이, 수금, D, 탕감이 그대로 적용됩니다. 회사에 갚을 때는 `InternalFunding`(들어오는 자본, 소득 아님), 재단이 갚을 때는 `EstateRecovery` 입니다. `holds_receivables`(`succession.rs:750`)는 이 장부를 읽지 않으므로 청구가 폐업을 막지 않습니다. |
| 줄 자신의 빚 | 채무자가 `Account::Merchant(row)` 인 `debts`, 그리고 줄이 화주인 운송의 통행세. 뒤의 것은 배차와 함께 `carriage_progress[id].toll_arrears` 에 남습니다(`merchants/job_freight/payments.rs:262-284`). 반복자 하나, `own_debts` 가 둘을 모두 읽고, 나이, 수금, D, 탕감이 이것을 씁니다. 줄이 자기 계정이면 `run_payroll`, `collect_arrears`, `collect_operating_arrears` 는 그런 빚을 건너뛰고 6.1의 단계가 처리합니다. 고용된 줄의 퇴직 과세는 `collect_arrears` 에 남습니다. |
| 채무자 둘로 나뉘는 빚 | 채권자, 통화, 종류, 주, 줄이 같은 기록 둘. 합은 그대로입니다. 나뉜 기록은 원래 기록 바로 뒤에 넣습니다. |
| 넘겨받은 고객 청구 | 남은 금액이 `custody.claims` 를 떠나(`CustodyClaim` 의 새 필드 `passed`) 줄을 채무자로 하는 `Shipper` 또는 `Consignor` 로 `debts` 에 들어갑니다. `CustodyLedger::valid` 가 받아들입니다. |
| 지급 단계 안의 K* | K > 0일 때만 계산하고 아니면 0입니다. 재고의 값도 그때만 매깁니다. 지급 단계들은 지급하는 동안 빚을 표에서 꺼내 둡니다(`hiring.rs:446`, `arrears.rs:151`, `:208`, `custody/payment.rs:181`, `:255`, `:358`, `:404`). 그래서 모든 수치는 꺼낸 빚을 인자(`taken`)로 받습니다. 표만 읽으면 D가 0이 되고 K*가 너무 커집니다. `home_market_value`(`hiring/valuation.rs:202-210`)는 컨텍스트 대신 `(world, nodes, …)` 를 받아 지급 함수에서도 부를 수 있습니다. |
| 여러 줄이 계약 하나를 나를 때의 F | 그 정산에서 배달한 단위에 따라 분배 함수로 나눕니다. 상세 계약은 나르는 줄을 적고(`carriage_assignments[&id].row`), 집계 계약은 `Shipment.carrying_row` 의 줄들입니다. 나르는 줄이 없는 정산은 누구에게도 적지 않으며 회사의 수입입니다. |
| 상인 작업 안의 5.4 | `JobState::take_from` 이 계약 표에서 `PartnershipBook` 을 꺼내고 `restore` 가 되돌립니다. `MemberPurse` 는 월드 지갑과 `DetailedJob` 이 구현합니다. |
| 아직 매기지 않은 세금 | `assess_pending`(`intermediation/tax/weekly.rs:479-565`)에서 `pending_assessment(world, group)` 를 순수 함수로 떼어 내고 `assess_pending` 도 그것을 씁니다. |
| 재단의 재고 | 선반에서 `Account::Group(estate)` 의 명의입니다. 재단의 기록은 `PaidLot` 처럼 (칸, 도착 순번)으로 부르므로 `cash_sale_as` 가 어느 청구를 갚는 판매인지 압니다. |
| 선반 없는 물건 | 재단 기록의 `StoredGoods`: 노드, 물품, 단위, 원가, 운임 출처. `stats/inventory.rs:123` `market_inventory` 와 테스트 도구의 물품 보존 검사가 셉니다. |
| 재단이 맡은 고객 물건 | 계약과 소유자를 가진 `ClientGoods`. 재단 집단이 보관자입니다. `CustodyLedger::valid`(`custody.rs:86-122`)와 `valid_carriage_title`(`contracts.rs:288`)이 그 단위를 보관분으로 세고, `retry_returns` 와 `closing_transports`(`custody/close.rs:269-330`)가 나르는 줄과 함께 그곳도 읽습니다. 물건이 소유자 이름으로 선반에 돌아오면 항목이 끝납니다. |
| 막힌 도착 | 새 필드는 없습니다. 막힌 동안 `destination == node` 이고 `arrival_turn` 이 첫 막힌 주입니다(`merchants/job.rs:556-560`). `ExitRecord.waiting_since` 는 보관과 고객 물건에 씁니다. |
| 일하는가, 노는가 | 주말에 줄이 이동 중이거나, 요청 물량, 열린 운송 배정, 예약이 있으면 일하는 것입니다. 진행된 소속 상인이 그중 아무것도 하지 않으면 노는 주가 하나 늘어납니다. 진행되지 않은 줄과 6.2의 대기 중인 줄(막힌 도착, 고객 물건)은 세던 값을 유지합니다. 대기는 세지도, 0으로 만들지도 않습니다. 일한 주는 두 값을 0으로 만듭니다. |
| 표시 | `Dismissal.trigger = Some(turn)`, `last_week = turn`, `weeks = 0` 과 사유. `update_dismissals` 는 `trigger` 가 있는 기록을 다시 시작하지 않습니다. |
| 상인의 `negative_cash_weeks` | 읽는 두 곳은 가장 오래된 빚의 나이로 옮깁니다. 열은 저장 형식에 남고 0을 쓰며 아무도 읽지 않습니다. 그 섹션이 다음에 바뀔 때 없앱니다. |
| 회수금과 끝난 빚의 세금 | 없습니다. 둘 다 줄의 소득이 아닙니다. 소유자에게 간 잉여는 소유자의 처분 대금입니다(A15). |
| 6.1 단계의 퇴직 과세 | 개장 현금 기준을 함께 옮기는 `pay_severance_tax_arrears`(`income_tax.rs:302-325`)로 냅니다. |
| 플레이어 소유 줄 | 다른 줄처럼 `Account::Group(group)` 에서 재시작합니다. 집단이 플레이어의 것이면 `Account::canonical` 이 지갑을 가리킵니다. 테스트는 `owner` 를 넣어 그런 줄을 만듭니다. |
| 정기 예금의 안전 기간 | `term::safety_weeks`(`private_banks/term.rs:292-298`)는 그대로입니다. 화물을 압류할 때까지의 주를 덮습니다. 그 뒤에 남는 것은 무담보이고, 이제 더 일찍이 아니라 더 늦게 잃을 수 있습니다. |
| `private_banks/term.rs:267-290` 의 `split` | 다시 쓰지 않습니다. 나머지를 가장 큰 가중치에 주고, 합이 0이면 아무것도 주지 않습니다. |

**저장.** `agents.contracts` 14는 이전(relocation) 뒤에 `PartnershipBook` 과 `ExitBook` 을 더합니다. `Dismissal` 에 `cause`, `CustodyClaim` 에 `passed` 가 생깁니다. `version()`(`contracts.rs:352`)은 이제 언제나 14를 돌려주고, 형식은 언제나 13의 것(비어 있어도 세금 표시와 이전 포함)에 장부를 더한 것입니다. `reads_version` 은 `agents.private_banks`(`private_banks/mod.rs:92`)처럼 14만 받으므로 `read` 의 옛 형식 분기와 `legacy_fixture` 는 없앱니다. 두 새 필드는 각 `saved_record!` 의 보통 필드입니다. `SupplyTerms.pending_legacy_close` 와 그것을 닫는 단계는 이 패키지의 일이 아니므로 남깁니다. 장부는 `SettlementUndo`(`contracts/settlement_undo.rs:87-110`)에 들어갑니다.

## 파일 지도

| 파일 | 책임 |
|---|---|
| 생성 `engine/fes-data/src/config/merchant_exits.rs` | 키 14개, 기본값, 거부 |
| 생성 `intermediation/partnership.rs` | 모듈 뿌리, `PartnershipBook` 과 조회 |
| 생성 `intermediation/partnership/records.rs` | 저장 기록과 유효성 |
| 생성 `intermediation/partnership/split.rs` | 분배 함수 |
| 생성 `intermediation/partnership/figures.rs` | 5.3의 파생 수치 전부, 순수 |
| 생성 `intermediation/partnership/assets.rs` | 줄과 회사의 주화, 물건, Z, 빚을 월드에서 읽음 |
| 생성 `intermediation/partnership/purse.rs` | `Purpose`, `MemberPurse`, `move_coins` |
| 생성 `intermediation/partnership/entry.rs` | 가입 때의 지분과 계정 |
| 생성 `intermediation/partnership/call.rs` | 동업자에 대한 청구 |
| 수정 `../economy/markets/lots/succession.rs` | 고른 재고나 그 일부를 두 명의 사이에서 옮김 |
| 생성 `intermediation/partnership/quarter.rs` | 정산(5.6)과 배당(5.7) |
| 생성 `intermediation/partnership/week.rs` | 자유 주화와 지급 가능 주화, 표시, 채우기 |
| 생성 `intermediation/partnership/leaving.rs` | 5.8: 상계, 인수, 후계자, 자본 빚 |
| 생성 `intermediation/partnership/rig.rs` (`cfg(test)`) | `Firm`, E부 테스트가 모두 쓰는 장치 하나 |
| 생성 `merchants/exits.rs` | `ExitBook`, `ExitRecord`, `PayRank`, 파산 목록 |
| 생성 `merchants/exits/own_debts.rs` | 자기 빚의 나이, 순위, 수금 |
| 생성 `merchants/exits/estate.rs` | `MerchantEstate`: 물건, 청구, 대금, 끝 |
| 생성 `merchants/exits/dormancy.rs` | 휴면 줄과 재시작 |
| 수정 `merchants/bankrupt.rs` | 6.4와 6.5의 정리 |
| 수정 `merchants/{state,job,job_sales,job_coins,job_trip,system}.rs`, `merchants/job_freight/{payments,settle}.rs` | 메모 대신 빚, 작업 안의 장부, `move_coins` 를 통한 지출 |
| 수정 `intermediation/hiring.rs`, `hiring/{lifecycle,mandatory,succession,valuation}.rs`, `intermediation/{arrears,state,custody}.rs`, `custody/{payment,freight,close}.rs`, `tax/weekly.rs`, `relocation/{cash,schedule}.rs`, `carriage/{dispatch,market_load}.rs` | 5.4, 5.8, 8절의 접점 |
| 수정 `bank_npc.rs`, `credit/{secured,liens}.rs`, `merchants/flow_job.rs`, `production/job/purchase.rs`, `private_banks/lender.rs`, `merchant_vehicles.rs`, `order_system.rs` | C부, 재단의 담보권, 차량 |
| 수정 `labor_market.rs`, `../pipeline.rs` | 부과금과 7단계 |
| 수정 `groups.rs`, `contracts.rs`, `contracts/settlement_undo.rs`, `../stats/{journal,save,cash_tables,inventory}.rs` | 종류, 섹션 14, 되돌리기 |
| 생성 `../stats/merchant_exits.rs` | 10절의 집계 |
| 생성 `engine/fes-sim/tests/merchant_exits.rs` | 저장과 불러오기, 성질 실행 |
| 생성 `engine/fes-sim/examples/merchant_exits_report.rs` | 11절의 측정 |

## 순서

0 기준 · 1 키와 종류 · 2 기록과 수치 · **B/C:** 3 자기 빚 · 4 재단 · 5 끝나는 파산 · 6 대기, 휴면, 재시작 · 7 대출과 어음 · **E:** 8 이동 함수 하나 · 9 청구 · 10 가입 때의 지분 · 11 정산과 배당 · 12 채우기, 차량, 이전 · 13 표시 · 14 퇴사 · 15 마지막 동업자, 후계자, 남겨 둔 회사 · 16 부과금 · 17 집계와 성질 테스트 · 18 측정과 게이트.

리드가 제안한 나누기와 두 가지가 다릅니다. B부와 C부가 먼저입니다. 떠나는 줄의 빚(14)에는 파산할 수 있는 채무자가 필요하고, 지금 고용된 줄은 유지비로는 파산에 이르지 않으므로(`merchants/job.rs:770`) B부만으로는 소속 상인이 바뀌지 않습니다. 청구는 실제 계정이 생기기 전에 옵니다. A만 아는 인출은 A를 0 아래로 밀거나 임금을 못 내게 하기 때문입니다. 그래서 Task 8과 9는 `Firm` 이 만든 계정으로 시험하고, 실제 회사는 Task 10에서 계정을 받습니다.

---

### Task 0: 기준을 정하고 접점을 확인

**파일:** 생성 `.superpowers/sdd/merchant-exits/task-0-report.md`

- [ ] **Step 1:** `claude/state-bond-c1b` 와 `claude/stats-history-build` 가 합쳐진 뒤 `origin/claude/plan4a-impl` 에서 빌드 브랜치를 자릅니다. 커밋을 적습니다.
- [ ] **Step 2:** 이 계획의 `file:line` 마다, 움직였으면 새 기준의 줄을 보고서에 적습니다. 여기 적은 함수가 없으면 멈추고 플래너에게 묻습니다.
- [ ] **Step 3:** 그 뒤에 생긴 호출처를 찾습니다: `rg -n "InternalFunding|fund_group_cash|pay_from_unit|pay_from_unit_with|fund_carriage_row|pay_funded_outlay" engine/fes-sim/src`. Task 8의 목록과 비교해 새것을 더합니다.
- [ ] **Step 4:** "진행 중인 두 빌드와 부딪치는 것"의 충돌을 정리하고, 빈 태그, `agents.contracts` 와 통계 섹션의 버전을 보고서에 적습니다.
- [ ] **Step 5:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(merchant) | test(intermediation) | test(contracts)'`. 기대: PASS. 기준에서 나는 실패는 고치지 않고 보고합니다.
- [ ] **Step 6:** 보고서를 커밋합니다.

---

### Task 1: 설정 키와 이체 종류

**목표:** 키가 있고 검증됩니다. 새 종류 셋을 쓰고 읽고 분류합니다. 명세 10, 12.

**파일:** 생성 `engine/fes-data/src/config/merchant_exits.rs`. 수정 `engine/fes-data/src/config/{mod,fields,defaults,parity}.rs`, `../stats/{journal,save,cash_tables}.rs`, 컴파일러가 알려 주는 `TransferKind` 의 모든 전수 match. 테스트: `engine/fes-data/tests/config.rs`, `../stats/cash_tables.rs`.

**인터페이스: 제공**

```rust
pub struct MerchantExits { /* the 14 fields of the table "Config keys" */ }
impl MerchantExits {
    pub fn trade_weeks(&self, carrier: bool) -> i32;
    pub fn profit_share(&self, carrier: bool) -> i64;   // permille
}
// TransferKind: ProfitShare = 49, PartnerDistribution = 50, EstateRecovery = 51
```

- [ ] **Step 1: 실패하는 테스트.** `FAILURES`(`tests/config.rs:264`)에 키 표의 거부마다 한 행. 예: `("merchants.trade_weeks_trading,0", "merchants.trade_weeks_trading must be >= 1.")`, `("merchants.loan_default_weeks,4", "merchants.loan_default_weeks must be above bank.grace_weeks.")`. 그리고:

```rust
#[test] fn merchant_exit_defaults() { let c = load_rows("").unwrap().merchant_exits; assert_eq!((c.profit_share_trading, c.trade_weeks_trading, c.capital_ceiling, c.loss_limit, c.loan_default_weeks), (500, 8, 5, 3, 26)); }
#[test] fn partnership_kinds_are_internal_and_recovery_is_not() { /* group consolidation */ assert!(is_internal(ProfitShare) && is_internal(PartnerDistribution) && !is_internal(EstateRecovery)); }
#[test] fn the_new_kinds_survive_a_save() { for k in [ProfitShare, PartnerDistribution, EstateRecovery] { assert_eq!(kind_from_tag(tag_of(k)), k); } }
```

  `is_internal`, `kind_from_tag`, `tag_of` 는 `../stats/aggregate.rs:478` 과 `../stats/save.rs:910-921` 에 있는 접근자를 뜻합니다. 아직 함수가 아니면 함수로 만듭니다.
- [ ] **Step 2:** 실행: `cargo nextest run -p fes-data -E 'test(config)'` 와 `cargo nextest run -p fes-sim --all-features -E 'test(kinds)'`. 기대: FAIL.
- [ ] **Step 3:** 구현합니다. `loan_default_weeks` 검사는 `bank.grace_weeks` 를 읽은 뒤에 합니다. `cash_tables.rs` 의 이름은 "이익 분배", "출자자 배당", "파산 회수"입니다. 앞의 둘은 `InternalFunding` 처럼 `Adjustment` 이고, 셋째는 `WriteOff` 의 반대편, 곧 일해서 번 소득이 아니라 되찾은 손실입니다.
- [ ] **Step 4:** 둘을 다시 실행합니다. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 1: config keys and transfer kinds`.

---

### Task 2: 저장 기록과 수치

**목표:** 장부가 있고 섹션 14에 저장되며, 파생 수치마다 순수 함수 하나가 있습니다. 아직 아무도 쓰지 않습니다. 명세 5.2, 5.3, 10.

**파일:** 생성 `intermediation/partnership.rs`, `partnership/{records,split,figures,assets,rig}.rs`, `merchants/exits.rs`. 수정 `contracts.rs:16-24`, `:352-412`, `contracts/settlement_undo.rs:87-110`, `intermediation/state.rs:241-300`, `intermediation/custody.rs:44-60`, `intermediation/hiring/valuation.rs:202-210`, `intermediation/tax/weekly.rs:479-565`. 테스트: `figures.rs` 와 `split.rs` 안, `contracts/contracts_tests.rs`, `engine/fes-sim/tests/old_save.rs`.

**인터페이스: 제공**

```rust
// partnership/records.rs — saved_record! / saved_enum!
enum StakeForm { Closed = 0, Traded = 1 }
enum Liability { Unlimited = 0, Limited = 1 }
struct Stake { company: i32, stake: i64 /*S*/, base: i64 /*S0*/, currency: i32, liability: Liability }
struct WorkingAccount { company: i32, capital: i64 /*A*/, own: i64 /*K*/, held: i64 /*F*/, lost: i64 /*X*/,
    share: i64 /*permille*/, currency: i32, since: i32, stalled: i32, idle: i32 }
struct CapitalDebt { debtor: Account, creditor: Account, currency: i32, made: i32, taken_over: Option<i32>,
    before_successor: bool, outstanding: i64 }
struct PartnershipBook { forms: BTreeMap<i32, StakeForm>, stakes: BTreeMap<i32, Stake>,
    accounts: BTreeMap<i32, WorkingAccount>, capital_debts: Vec<CapitalDebt> }
impl PartnershipBook { fn partners(&self, company: i32) -> Vec<i32>;  /* row order */ fn members(&self, company: i32) -> Vec<i32>; fn valid(&self, world: &WorldState) -> bool; }

// intermediation/state.rs
enum DismissalCause { Wage = 0, Loss = 1, Stall = 2, Idle = 3, Loan = 4, Bill = 5 }   // Dismissal.cause

// merchants/exits.rs
struct ExitRecord { dormant_since: Option<i32>, bankrupt_week: Option<i32>, restart_from: Option<i32>,
    credit_lost_week: Option<i32>, waiting_since: Option<i32> }
struct ExitBook { rows: BTreeMap<i32, ExitRecord> }   // Task 4 adds `estates`; section 14 is not released before the package ends

// partnership/split.rs
fn split(amount: i64, weights: &[i64]) -> Vec<i64>;

// partnership/figures.rs — pure, row's currency
struct RowAssets { coins: i64, lots: i64, lots_at_cost: i64, set_aside: i64, vehicle: i64, own_debts: i64, tagged_debts: i64 }
struct RowFigures<'a> { account: &'a WorkingAccount, assets: &'a RowAssets }
impl RowFigures<'_> { fn debts(&self) -> i64; /*D*/ fn left(&self) -> i64; /*N*/ fn own_left(&self) -> i64; /*K**/
    fn profit(&self) -> i64; /*P*/ fn loss(&self) -> i64; /*L*/ fn holding(&self) -> i64; /*h*/ }
struct CompanyFigures { coins: i64, lots: i64, set_aside: i64, claims: i64 /* what former partners owe it, F15 */, rows: i64 /* Σ(h − K*) converted */, debts: i64,
    capital_debts: i64, spin_off: i64, deposits: i64, tax_due: i64 }
impl CompanyFigures { fn equity(&self) -> i64; fn gain(&self, stakes: &[&Stake]) -> i64; fn parts(&self, stakes: &[&Stake]) -> Vec<i64>; }

// partnership/assets.rs
// `taken`: debts a payment pass holds outside the table; empty elsewhere
fn row_assets(world: &WorldState, nodes: &NodeTable, taken: &[Debt], row: i32) -> RowAssets;
fn company_figures(world: &WorldState, nodes: &NodeTable, taken: &[Debt], company: i32) -> CompanyFigures;
fn own_debts<'a>(world: &'a WorldState, taken: &'a [Debt], row: i32) -> impl Iterator<Item = &'a Debt>; // both stores
fn working_cash(world: &WorldState, config: &SimulationConfig, row: i32) -> i64;   // W
fn weekly_upkeep(world: &WorldState, config: &SimulationConfig, row: i32) -> i64;  // merchants/job.rs:780-787 calls it too

// intermediation/tax/weekly.rs
fn pending_assessment(world: &WorldState, group: i32) -> BTreeMap<(i32 /*nation*/, i32 /*currency*/), i64>; // tax less advances

// partnership/rig.rs, cfg(test)
struct Firm { ctx: SimContext, company: i32, rows: Vec<i32> }
impl Firm { fn trading() -> Self; fn carrier() -> Self; fn company_coins(self, coins: i64) -> Self;
    fn partner(self, coins: i64, s: i64, a: i64, k: i64) -> Self; /* S0 = S */ fn hire(self, coins: i64, a: i64, k: i64) -> Self;
    fn lots(self, row: usize, cost: i64) -> Self; fn wages(self, coins: i64) -> Self; /* open wage debt */
    fn cash(&self, row: usize) -> i64; fn account(&self, row: usize) -> &WorkingAccount; fn stake(&self, row: usize) -> &Stake;
    fn figures(&self) -> CompanyFigures; fn total_coins(&self) -> i64; }
```

빌더가 정할 수 없는 결정:

- `lots` 는 재고마다 세무 원가와 본거지 시장 가치 중 낮은 값이고, `lots_at_cost` 는 세무 원가입니다. 둘 다 자기 화물(`scans::owned_cargo`)과 줄 명의의 선반 재고를 셉니다.
- 줄의 `set_aside`: `RequestBoard` 보증금(`requests/lots.rs:67`), 주문 예약금(`order_system.rs:122`), 구매자일 때의 `prepaid`, 낸 에스크로, 이전 목록 중 자기 몫. 회사는 `Account::Group` 으로 같습니다.
- `tagged_debts`: `debt.row == Some(row)` 이고 채무자가 회사인 열린 `EmployerUpkeep`, `EmployerRouteFee`, `Toll`, 그리고 줄이 나르는 계약에서 갚을 때가 되었으나 못 낸 손해배상과 위약금(`carriage_progress`). 임금에는 꼬리표가 없습니다.
- `deposits`: 판매자가 회사인 계약의 `prepaid` 에서 이미 적은 `AdvanceRefund` 빚을 뺀 것.
- `Firm` 은 유지비를 주 5, 준비 12주, 장사 8주, 중립 성격과 차량, 임금 0으로 두어 **W = 100** 입니다. `Firm::trading` 이 그것을 단언합니다.
- 새 기록 넷은 두 장부의 복사본으로 `SettlementUndo::begin` 과 `apply` 에 들어갑니다.

- [ ] **Step 1: 실패하는 테스트.**

```rust
#[test] fn a_split_adds_up_and_favours_the_largest_remainder() { assert_eq!(split(60, &[300, 100]), [45, 15]); assert_eq!(split(100, &[1, 1, 1]), [34, 33, 33]); assert_eq!(split(5, &[0, 0]), [3, 2]); }
#[test] fn the_split_is_exact_for_the_largest_amounts() { let w = [i64::MAX, i64::MAX - 1, 1]; assert_eq!(split(i64::MAX, &w).iter().map(|&p| i128::from(p)).sum::<i128>(), i128::from(i64::MAX)); }
#[test] fn example_6_loss_and_equity() { /* R1 A 230 K 40 coins 30 lots 70; R2 A 100 coins 100; S 165 each */ assert_eq!((r1.loss(), r1.own_left()), (130, 0)); assert_eq!((c.equity(), c.gain(&s)), (200, -130)); assert_eq!(c.parts(&s), [100, 100]); }
#[test] fn example_6_goods_are_not_a_loss() { /* A 300, coins 60, lots at cost 250 */ assert_eq!(row.loss(), -10); }
#[test] fn example_10_a_trading_loss_falls_on_the_own_capital_first() { /* A 0 K 300 coins 100 */ assert_eq!(row.own_left(), 100); }
#[test] fn example_11_a_deficit_is_shared_by_the_first_stake() { /* S 180, 100; S0 100, 100; E −120 */ assert_eq!(c.parts(&s), [-20, -100]); }
#[test] fn dead_stock_counts_at_its_market_value() { /* cost 90, home price 40 */ assert_eq!((a.lots, a.lots_at_cost), (40, 90)); }
#[test] fn a_bond_and_a_deposit_count_as_coins_set_aside() { assert_eq!(a.set_aside, bond + prepaid); }
#[test] fn pending_assessment_equals_what_the_assessment_posts() { let before = pending_assessment(&world, g); assess(&mut world); assert_eq!(before, posted_net_tax(&world, g)); }
#[test] fn debts_held_by_a_payment_pass_still_count() { let taken = take_debts(&mut world); assert_eq!(row_assets(&world, nodes, &taken, row), before); }
#[test] fn section_14_round_trips_both_books() { assert_eq!(reread(&table).partnership, table.partnership); assert_eq!(reread(&table).exits, table.exits); }
#[test] fn a_contracts_section_before_the_books_is_refused() { /* tests/old_save.rs, as for `agents.private_banks` */ for v in 11..=13 { assert!(load_error(v).contains(&format!("agents.contracts section version {v}"))); } }
#[test] fn the_settlement_undo_restores_both_books() { let bytes = section(&table); let undo = begin(&mut table); touch_books(&mut table); undo.apply(&mut table); assert_eq!(section(&table), bytes); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(partnership) | test(contracts)'`. 기대: FAIL (모듈 없음).
- [ ] **Step 3:** 구현합니다. `assess_pending` 에서 `pending_assessment` 를 떼어 냅니다. 기존 세금 테스트가 움직인 것이 없음을 증명합니다.
- [ ] **Step 4:** 같은 것을 실행하고 이어서 `-E 'test(tax)'`. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 2: saved books and figures`.

---

### Task 3: 자기 빚이 빚이 됨

**목표:** 자기 계정 줄이 못 낸 것은 저장되는 빚이 되고, 줄이 움직인 바로 뒤에 걷으며, 그 나이가 주 세기를 대신합니다. 명세 6.1, A22, A24, 8(2단계).

**파일:** 생성 `merchants/exits/own_debts.rs`. 수정 `merchants/job.rs:751-778`, `merchants/job_sales.rs:197-201`, `merchants/state.rs:93`, `:149`, `merchants/system.rs:467-484`, `merchants/job_coins.rs:449-475`, `merchants/job_freight/payments.rs:135-180`, `intermediation/hiring.rs:447-453`, `intermediation/arrears.rs:13-99`, `:140-179`, `merchants/bankrupt.rs:182`.

**인터페이스: 제공**

```rust
enum PayRank { Wage = 2, Client = 3, Tax = 4, Operating = 6, Credit = 7, Capital = 8 }   // merchants/exits.rs
fn on_own_account(world: &WorldState, row: i32) -> bool;                   // no payroll employer
fn rank_of(kind: DebtKind) -> PayRank;                                     // Shipper, Consignor, AdvanceRefund → Client (F1)
fn oldest_age(world: &WorldState, row: i32) -> i32;                        // 0 without an open own debt; capital debts from `taken_over`
enum BankruptcyCause { OwnDebt, Loan, Bill }                               // Loan and Bill from Task 7
fn list_bankrupts(ctx: &SimContext) -> Vec<(i32, BankruptcyCause)>;        // row order, own-account rows only
fn collect_own_debts(ctx: &mut SimContext, budget: &mut ExchangeBudget);   // rows in order; oldest week, then rank, then creditor
// JobState: debt_age: Vec<i32>, filled in take_from, read by lasts_the_trip and by the list of bankrupts
```

- `pay_upkeep` 와 `pay_linked_carriage_cost` 는 자기 계정 줄에서 `unpaid(…)` 대신 `accrue_job_debt` 를 씁니다. 종류는 `OwnUpkeep`(지금처럼 `Wage` 로 지급)과 `OwnRouteFee`. 분개장의 발생 기록은 남으므로 통계는 바뀌지 않습니다.
- `record_job_debts` 는 소속 상인일 때만 통행세를 집단으로 옮깁니다.
- 목록은 여전히 지금의 `go_bankrupt_all` 이 처리합니다. `recapitalize` 가 성공하면 그 자리에서 줄 자신의 빚을 탕감합니다(`WriteOff`). 그러지 않으면 새 시작 자본이 옛 빚을 갚습니다. Task 5가 둘을 대신합니다.
- 화주 통행세의 배차 연결은 수금 뒤에도 남습니다(`restore_linked_tolls`, `arrears.rs:219`).

- [ ] **Step 1: 실패하는 테스트** (`own_debts.rs`):

```rust
#[test] fn unpaid_upkeep_is_owed_with_its_week() { assert_eq!(debts, [(OwnUpkeep, turn, 10)]); }
#[test] fn a_row_that_can_pay_is_not_bankrupt() { /* 6.7: five weeks of 10, sells for 500 */ assert_eq!(oldest_age, 5); collect(); assert_eq!((cash, open_debts), (450, 0)); assert!(list_bankrupts().is_empty()); }
#[test] fn part_payment_takes_the_oldest_weeks() { /* sells for 30 */ assert_eq!((cash, open), (0, 20)); assert_eq!(oldest_age, 2); assert!(list_bankrupts().is_empty()); }
#[test] fn one_paid_week_does_not_reset_the_age() { /* week 1 unpaid, weeks 2–5 paid, nothing left over */ assert_eq!(oldest_age, 5); assert_eq!(list_bankrupts(), [row]); }
#[test] fn equal_ages_are_paid_by_rank() { /* wage taken over 10, tax 10, upkeep 10; coins 15 */ assert_eq!(left, [(Tax, 5), (OwnUpkeep, 10)]); }
#[test] fn payroll_and_arrears_leave_an_own_account_debt_alone() { run_payroll(); collect_arrears(); collect_operating_arrears(); assert_eq!(debts, before); }
#[test] fn a_shippers_toll_is_collected_aged_and_written_off() { /* toll_arrears of a carriage shipped by an own-account row */ assert_eq!(oldest_age, 5); collect_part(); assert_eq!(link, dispatch); bankrupt(); assert_eq!(toll_arrears, []); }
#[test] fn severance_tax_keeps_the_opening_cash_reference() { assert_eq!(merchant_start_after, merchant_start_before - paid_from_opening); }
#[test] fn the_age_decides_whether_a_row_lasts_a_trip() { /* age 3, route 1, limit 5 */ assert!(lasts); /* route 2 */ assert!(!lasts); }
```

  퇴직 과세 테스트는 `income_tax.rs:302-325` 의 규칙을 읽고, 직접 호출과 같은 관계를 단언합니다.
- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(own_debts)'`. 기대: FAIL.
- [ ] **Step 3:** 구현합니다. `run_job` 에서 `accept_supply_arrivals` 바로 뒤에 `collect_own_debts` 를 부릅니다.
- [ ] **Step 4:** 아래 표에서 이 Task의 테스트를 고칩니다. 실행: `-E 'test(own_debts) | test(merchant) | test(arrears) | test(payment_tests)'`. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 3: own debts of a merchant are saved and collected`.

---

### Task 4: 파산 재단

**목표:** 저장되는 재단이 물건과 청구를 갖고, 보통 선반으로 팔며, 재고와 순위에 따라 청구를 갚습니다. 명세 6.3, 6.4, 6.5(회수).

**파일:** 생성 `merchants/exits/estate.rs`. 수정 `groups.rs:24-26`, `:123-127`, `credit/liens.rs`, `../economy/markets/storage.rs:200-250`, `../stats/inventory.rs:123`, `private_banks/lender.rs`, `intermediation/tax/scope.rs:47`(납세자가 아님), `policy_system.rs:304`(닫힌 회사처럼 제외), `../world/mod.rs:307`.

**인터페이스: 제공**

```rust
struct Lien { cell: i32, sequence: u64, units: i32 }
struct EstateClaim { rank: PayRank, creditor: Account, liens: Vec<Lien> /* a bill can hold parts of several lots */, open: i64, currency: i32 }
struct EstateBatch { owner: i32 /*group*/, week: i32, lots: Vec<(i32, u64)>, claims: Vec<EstateClaim> }
struct StoredGoods { batch: i32 /*week*/, node: i32, good: i32, lot: CargoLot }
struct ClientGoods { contract: i32, owner: Account, node: i32, good: i32, lot: CargoLot }
struct MerchantEstate { group: i32, batches: Vec<EstateBatch>, stored: Vec<StoredGoods>, client: Vec<ClientGoods>, receipts: Vec<(i32, u64, i64)> }
fn open_batch(ctx: &mut SimContext, row: i32) -> i32 /*estate group*/;                 // creates or reuses the row's group
fn take_shelf_lots(ctx: &mut SimContext, row: i32);                                    // retitle, keep sequence, move storage balance
fn store_goods(ctx: &mut SimContext, row: i32, goods: StoredGoods);
fn note_receipt(world: &mut WorldState, seller: Account, lot: &PaidLot);                // called by settle_liens
fn pay_estates(ctx: &mut SimContext, budget: &mut ExchangeBudget);                      // weekly: shelve stored goods, pay, end
fn move_storage_account(&mut self, from: Account, to: Account);                         // MarketStore
fn book_recovery(world: &mut WorldState, owed: Owed, from: Account, amount: i64);       // lender.rs, mirror of book_loss
```

- `ExitBook` 에 `estates: BTreeMap<i32, MerchantEstate>` 가 생깁니다.
- 담보권은 자기 단위의 값을 가져갑니다. 자유 단위가 먼저 팔리고 비용도 자유 단위가 먼저 집니다. `Liens::legs`(`credit/liens.rs:102-112`)와 같습니다.
- 모든 판매 경로는 일찍 돌아가기 전에 대금을 알립니다. 월드의 `settle_liens`(`credit/liens.rs`)와, 지금은 상인이나 시설이 아닌 판매자면 그냥 돌아가는 작업들의 것(`merchants/state.rs:236-241`, `merchants/flow_job.rs`, `production/job/purchase.rs`)입니다.
- 대금 한 번의 순서: 그 재고의 담보권, 그 묶음의 청구를 순위대로(⑦과 ⑧ 안에서는 `split` 으로 비례), 다른 묶음(F2), 마지막으로 묶음의 소유 집단에 `Transfer`.
- 재단이 판매 밖에서 받는 주화(가진 어음이나 자본 빚)는 그 청구를 가져온 묶음의 것입니다.
- 썩어서 단위가 줄어든 재고는 담보권을 남은 단위로 낮춥니다. 0이면 항목이 없어지고 청구는 담보권 없이 ⑦에 남습니다.
- 재고, 물건, 자기 채권, 고객 물건, 주화가 모두 없으면 재단이 끝납니다. 남은 청구는 손실이 이미 적혔으므로 그때 버립니다. 집단은 남아 다시 씁니다.
- 재단 집단은 `KIND_COMPANY_ESTATE` 가 빠지는 모든 곳(`blocks_new_business`), 대출, 정책, 계약 체결, 유지비에서 빠집니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_6_7_receipts_follow_lien_then_rank() { /* claims: ⑥ 25 and 10; ⑦ bank 140, bill 40 with lien on the lot */
    sell_cart(45); assert_eq!(paid_to([households, treasury, bank, holder]), [25, 10, 8, 2]);
    sell_lot(50);  assert_eq!(paid_to([bank, holder]), [20, 40]); assert_eq!(open(bank), 120); assert_eq!(coins(owner), 0); }
#[test] fn a_lien_takes_only_its_own_units() { /* lot of 10, 4 pledged, 8 sold at 5 */ assert_eq!((holder_got, rest_by_rank), (10, 30)); }
#[test] fn a_sale_inside_a_job_pays_the_estate_too() { for buyer in [Market, MerchantJob, FlowJob, Production] { assert_eq!(receipts(buyer), price); } }
#[test] fn an_estate_survives_a_load() { /* pledged lot, stored goods, client goods */ assert_eq!(payouts_after_load(), payouts_straight()); }
#[test] fn a_surplus_goes_to_the_owner_only_after_every_batch() { /* newer batch paid in full, older owes 30, receipt leaves 50 */ assert_eq!((older_open, coins(owner)), (0, 20)); }
#[test] fn a_lien_on_a_spoiled_lot_becomes_an_open_claim() { spoil_all(); pay_estates(); assert_eq!(claim.liens, []); assert_eq!(claim.open, 40); }
#[test] fn storage_owed_moves_with_the_lots_and_is_capped_by_proceeds() { assert_eq!(storage_owed(estate), 12); sell(10); assert_eq!((operator_got, claims_paid), (10, 0)); }
#[test] fn goods_without_a_shelf_wait_and_are_counted() { assert_eq!(goods_total(), before); free_room(); pay_estates(); assert_eq!((stored, on_shelf), (0, units)); }
#[test] fn an_empty_estate_ends_and_is_used_again() { assert!(!exists(row)); open_batch(row); assert_eq!(estate_group(row), first_group); }
#[test] fn an_estate_borrows_nothing_and_signs_nothing() { assert!(blocks_new_business(KIND_MERCHANT_ESTATE)); }
#[test] fn a_recovery_is_shared_as_the_loss_was() { /* loss 100: capital 60, deposits 40; recovery 10 */ assert_eq!((capital, deposits), (6, 4)); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(estate)'`. 기대: 새 테스트 FAIL, `hiring/estate_tests.rs` PASS.
- [ ] **Step 3:** 구현합니다. 판매자가 재단 집단이면 `settle_liens` 가 `note_receipt` 를 부릅니다. 상인 작업 안에서는 어음 지급처럼 `Liens` 에 모았다가 `Liens::restore` 가 적습니다.
- [ ] **Step 4:** 실행: `-E 'test(estate) | test(lien) | test(storage) | test(inventory)'`. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 4: the estate of a bankrupt merchant`.

---

### Task 5: 끝나는 파산

**목표:** 목록에 오른 줄은 그 주에 정리됩니다. 물건은 팔거나 재단으로 옮기고, 주화는 순위대로 지급하고, 나머지는 한 번 탕감합니다. 명세 6.1(목록), 6.2(더는 기다리지 않는 것), 6.4, 6.5.

**파일:** 수정 `merchants/bankrupt.rs:39-114`, `:201-350`, `merchants/bankrupt/titles.rs`, `merchants/system.rs:476-481`, `credit/secured.rs:609-613`, `bank_npc.rs:106-121`, `intermediation/hiring/succession.rs:817-822`(통행세가 `LIQUIDATED` 에 들어감), `intermediation/state.rs:851-880`(탕감이 상인을 가리킬 수 있음).

**인터페이스**

- 사용: `open_batch`, `take_shelf_lots`, `store_goods`, `rank_of`, `split`, `move_storage_account`.
- 제공:

```rust
fn go_bankrupt_all(ctx: &mut SimContext, rows: impl IntoIterator<Item = (usize, BankruptcyCause)>);
fn settle_bankruptcy(ctx: &mut SimContext, row: i32, cause: BankruptcyCause); // no return value: it always ends
struct EndedBill { holder: Account, guarantor: i32, balance: i64, liens: Vec<Lien> }
fn end_bills_of(ctx: &mut SimContext, borrower: Account) -> Vec<EndedBill>;   // secured.rs: guarantor pays, pledge and reserve released, default noted
```

`settle_bankruptcy` 안의 순서: 주문과 요청 취소(F9). 공급 계약을 닫고 배달하지 않은 선금은 ③의 `AdvanceRefund`. 고객 물건 반환(`custody::close` 의 물건 부분만. 지금은 지급 부분이 청구의 나머지를 바로 탕감해 재단에 남는 것이 없으므로 둘을 나눕니다). 줄이 있는 곳에서 화물, 자기 선반 재고, 차량을 딜러 가격으로 팔고, 화물에는 대출의 담보권. 나머지는 재단으로. 에스크로 ①. ②~⑧ 지급. 탕감. 청구를 재단의 묶음에 넣음. 집단의 청구(이 줄의 임금, V34, 집단 세금)에는 지금처럼 줄 다음 집단 순서가 남습니다. 채무자가 줄인 빚은 줄만 갚습니다(지금 `pay_from_estate` 는 집단으로 넘어갑니다, `custody/payment.rs:337-340`). 외국 주화는 `ExchangeBudget` 으로 바꾸고 수수료는 대금에서 냅니다. 그 주의 환전 한도가 모자라면 주화는 재단에 남아 나중에 바뀌므로 줄은 이번 주에 끝납니다. 줄이 가진 어음과 자본 채권은 재단의 것이 됩니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_6_7_a_bankruptcy() { /* coins 5, cart, cargo bid 60, pledged lot, upkeep 30, toll 10, loan 200, bill 40, group 50, start 100 */
    settle(); assert_eq!(written_off([households, treasury, bank, holder]), [25, 10, 140, 40]);
    assert_eq!((cash(row), debts_of(row), loan(row), bills_of(row)), (0, 0, None, 0)); assert_eq!(estate_lots(row), 2); assert_eq!(coins(group), 50); }
#[test] fn a_loan_a_bill_a_contract_or_a_poor_group_no_longer_waits() { for block in [Loan, Bill, HeldBill, Contract, PoorGroup, NoBid] { assert_eq!(completed(rig(block)), 1); } }
#[test] fn foreign_goods_are_settled_where_the_row_stands() { assert_eq!(coins_by_currency(), before); assert_eq!(open_debts, 0); }
#[test] fn the_group_does_not_pay_the_rows_own_debts() { /* group 50, own upkeep 30 */ assert_eq!(coins(group), 50); }
#[test] fn a_debt_is_written_off_once() { settle(); settle_next_week(); assert_eq!(write_offs(creditor), 1); }
#[test] fn a_taken_over_capital_debt_is_written_off_to_the_former_partner() { /* rank ⑧, 60 owed, nothing left */ assert_eq!(written_off(partner), 60); assert!(capital_debts.is_empty()); }
#[test] fn a_guarantor_pays_the_holder_and_takes_its_place() { assert_eq!((holder_got, claim.creditor), (40, guarantor)); }
#[test] fn a_recovery_for_a_gone_creditor_reaches_its_successor() { close(creditor); sell(20); assert_eq!(coins(canonical(creditor)), 20); }
#[test] fn an_employed_row_is_never_listed() { /* member with old debts */ assert!(list_bankrupts().is_empty()); }
#[test] fn a_player_owned_row_goes_bankrupt_by_the_same_rule() { agents.owner[row] = player; settle(); assert_eq!(open_debts, 0); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(bankrupt)'`. 기대: FAIL.
- [ ] **Step 3:** 구현합니다. `recapitalize` 는 계속 부를 수 있습니다. 집단이 낼 수 없는 줄은 빚 없이 남아 Task 6에서 처리합니다(그때까지는 지금처럼 매주 다시 시도). 명의가 제자리에서 바뀌므로 `take_shelf_lots` 뒤에 `BankruptTitles` 를 다시 만듭니다.
- [ ] **Step 4:** 아래 표에서 이 Task의 행을 고칩니다. 실행: `-E 'test(bankrupt) | test(insolvency) | test(custody) | test(consignment_bills) | test(merchant_below_zero)'`. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 5: bankruptcy completes and ends the debts`.

---

### Task 6: 끝이 있는 대기, 휴면, 재시작

**목표:** 명세 6.2, 6.6, 9.

**파일:** 생성 `merchants/exits/dormancy.rs`. 수정 `merchants/job.rs:299-343`, `:541-603`, `merchants/system.rs:391-406`, `:476-481`, `merchants/bankrupt.rs:120-199`, `:201-217`, `intermediation/hiring/mandatory.rs`, `intermediation/custody/close.rs:269-330`, `merchant_generation.rs`(점수), `seeding/opening/opportunities.rs:153-161`, `intermediation/hiring/lifecycle.rs:607-631`(`mark_hire` 가 휴면을 끝냄), `merchant_membership.rs`(이전).

**인터페이스: 제공**

```rust
fn is_dormant(world: &WorldState, row: i32) -> bool;
fn enter_dormancy(ctx: &mut SimContext, row: i32);
fn revive_dormant(ctx: &mut SimContext);        // weekly, row order, before this week's bankruptcies
fn end_dormancy(world: &mut WorldState, row: i32); // hire or transfer
fn wait_is_over(world: &WorldState, row: i32, turn: i32, limit: i32) -> bool; // held arrival: arrival_turn; else waiting_since
fn hold_client_goods(ctx: &mut SimContext, row: i32); // rest of the load to the estate as custodian, delay claim ③
```

- 휴면 줄은 본거지에 있고(`node == home`) 짐말을 가지며 주화를 유지합니다. `execute`, 신용, 파산, 성격 점수가 건너뜁니다. 유지비를 내지 않습니다.
- 파산 때 `restart_from` 은 **앞선** 파산의 주 + `restart_wait_weeks` 이고(두 번째 전에는 없음), 그다음에야 `bankrupt_week` 가 이번 턴이 됩니다. 첫 파산은 바로 재시작하고, 앞선 파산에서 대기보다 더 지난 파산도 그렇습니다.
- 이전은 새 집단이 시작 자본을 낼 수 있을 때만 휴면을 끝내며, 그때 재시작처럼 시작 자본을 냅니다.
- 소속 상인의 보류된 해고도 같은 방식으로 대기가 끝나고, 퇴사는 다음 개장에 돕니다.
- 도착한 줄이 대기 뒤에도 내리지 못한 것은 소유자 이름으로 재단에 갑니다. 줄은 도착한 것입니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn a_first_bankruptcy_restarts_in_the_same_week() { assert_eq!((cash(row), is_dormant(row)), (start, false)); assert_eq!(coins(households), before); }
#[test] fn an_unfunded_row_is_dormant_and_costs_nothing() { run_weeks(20); assert_eq!((debts_of(row), upkeep_paid), (0, 0)); assert!(is_dormant(row)); }
#[test] fn a_restart_waits_52_weeks_from_the_earlier_bankruptcy() { bankrupt(10); bankrupt(20); assert!(is_dormant_at(61)); assert!(!is_dormant_at(62)); bankrupt(100); assert!(!is_dormant_at(100)); }
#[test] fn dormancy_ends_when_the_group_can_pay() { fund(group, start); revive_dormant(); assert!(!is_dormant(row)); }
#[test] fn a_dormant_row_can_be_hired_and_transferred() { assert!(eligible_hire(row)); hire(row); assert!(!is_dormant(row)); transfer(other, poor); assert!(is_dormant(other)); transfer(other, funded); assert_eq!((is_dormant(other), cash(other)), (false, start)); }
#[test] fn a_generation_change_leaves_debts_and_waits() { assert_eq!((exit_record, debts), before); }
#[test] fn a_held_arrival_ends_after_the_wait() { /* full shelf from week 10 */ assert!(held_at(22)); step_to(23); assert_eq!((arrived, estate_client_units), (true, load)); }
#[test] fn client_goods_in_an_estate_pass_the_load_checks() { assert!(reload(&world).is_ok()); }
#[test] fn client_goods_go_to_the_estate_and_back_to_their_owner() { assert_eq!(client_units(estate), 7); free_room(); pay_estates(); assert_eq!((client_units(estate), units_of(owner)), (0, 7)); }
#[test] fn a_pending_dismissal_ends_after_the_wait_and_the_next_opening() { assert_eq!(released_week, next_opening_after(first_wait + 13)); }
#[test] fn waits_and_dormancy_survive_a_load() { assert_eq!(run_after_load(30), run_straight(30)); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(dorman) | test(held_arrival) | test(client_goods)'`. 기대: FAIL.
- [ ] **Step 3:** 구현.
- [ ] **Step 4:** 고친 뒤 실행: `-E 'test(bankrupt) | test(dorman) | test(custody) | test(hiring) | test(requests_merchants)'`. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 6: every wait ends; dormant rows`.

---

### Task 7: 끝나는 대출과 어음

**목표:** 명세 6.1(차량 낮추기, 새 신용 없음), 7.

**파일:** 수정 `bank_npc.rs:163-220`, `:265-346`, `:423-499`, `credit/secured.rs:641-687`, `:794-864`, `credit_system.rs:152-187`, `merchant_vehicles.rs`, `merchants/exits.rs`.

**인터페이스: 제공**

```rust
fn may_take_credit(world: &WorldState, config: &SimulationConfig, row: i32) -> bool; // not listed, not waiting, not dormant, loan wait over
fn step_down_vehicle(ctx: &mut SimContext, row: i32) -> bool;                       // at age bankrupt_weeks − 2, only with a dealer bid
fn note_credit_loss(world: &mut WorldState, row: i32);                              // sets credit_lost_week
fn credit_overdue(world: &WorldState, config: &SimulationConfig, row: i32) -> Option<BankruptcyCause>; // also used by Task 13
```

- `step_down_vehicle` 은 주의 2단계에서 `collect_own_debts` 뒤, 목록 앞에 돕니다. 그래서 대금은 다음 주 수금까지 줄에 있습니다.
- `seize_merchant_cargo` 에서 대륙 검사를 없앱니다. 대금은 외국의 `cargo_bid` 판매처럼 바꿉니다. 약정된 화물의 제외는 그대로입니다.
- 대출: `overdue_weeks > loan_default_weeks`. 어음: 상환 청구가 있고 `turn − due > bill_default_weeks`. 둘 다 `list_bankrupts` 에 들어가므로 파산은 다음 주 2단계에 옵니다.
- `lend_to_npcs`, `draw_bill`, `finance_lot`, `finance_consignments` 는 상인 차입자에게 `may_take_credit` 을 묻습니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn cargo_abroad_is_seized() { assert!(balance_after < balance_before); assert_eq!(coins_by_currency(), before); }
#[test] fn a_loan_ends_one_week_after_its_limit() { /* overdue 26 */ assert!(list().is_empty()); /* 27 */ assert_eq!(list(), [(row, Loan)]); }
#[test] fn a_recourse_bill_ends_one_week_after_its_limit() { /* due + 13 */ assert!(list().is_empty()); /* due + 14 */ assert_eq!(list(), [(row, Bill)]); }
#[test] fn a_non_recourse_bill_ends_as_before() { assert!(list().is_empty()); assert_eq!(bills_lost, balance); }
#[test] fn no_credit_for_52_weeks_after_a_loss_even_when_hired() { hire(row); assert!(!may_take_credit(at 51)); assert!(may_take_credit(at 52)); }
#[test] fn a_listed_row_draws_no_bill_on_its_cart() { assert_eq!(bills_of(row), 0); }
#[test] fn a_player_owned_rows_loan_ends_too() { assert_eq!(list(), [(row, Loan)]); }
#[test] fn a_cart_steps_down_two_weeks_before_the_limit() { /* age 3 of 5, bid 35 */ assert_eq!((vehicle, cash), (PACK, 35)); /* no bid */ assert_eq!((vehicle, cash), (CART, 0)); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(bank_npc) | test(secured) | test(exits)'`. 기대: FAIL.
- [ ] **Step 3:** 구현. **Step 4:** 같은 것에 `| test(systems_banks) | test(consignment_bills)` 를 더해 실행. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 7: merchant loans and bills end`.

---

### Task 8: 주화를 옮기는 함수 하나

**목표:** 회사와 소속 상인 사이의 모든 이동이 `move_coins` 를 지납니다. 아직 계정이 있는 줄이 없으므로 결과는 모두 그대로입니다. 명세 5.4(첫 표).

**파일:** 생성 `partnership/purse.rs`. 수정: 아래의 호출처와 `merchants/state.rs:62-226`.

**인터페이스: 제공**

```rust
enum Purpose { Capital, CapitalReturn, Unshared, ContractFreight, ProfitShare, HeldPaid, OwnCalled, Payout, CargoProtection, Levy }
trait MemberPurse {
    fn book(&mut self) -> &mut PartnershipBook;
    fn post(&mut self, from: Account, to: Account, coins: i64, kind: TransferKind) -> i64; // coins moved
}
struct WorldPurse<'a> { world: &'a mut WorldState }            // DetailedJob implements the trait too
/// Same currency: posts the coins, then books them.
fn move_coins(purse: &mut impl MemberPurse, company: i32, row: i32, coins: i64, purpose: Purpose) -> i64;
/// Books only, `coins` in the row's currency: for callers that moved the coins by an exchange or with a carriage link.
fn book_move(book: &mut PartnershipBook, company: i32, row: i32, coins: i64, purpose: Purpose);
fn credit_freight(book: &mut PartnershipBook, shares: &[(i32, i64)]);       // F rises; the coins went shipper → company
fn tagged_debt_ended(book: &mut PartnershipBook, company: i32, row: i32, coins: i64);  // A rises
```

목적별 방향, 종류, 계정은 5.4의 표입니다. `ProfitShare` 와 `HeldPaid` 는 `TransferKind::ProfitShare` 를, `Payout` 은 `PartnerDistribution` 을 적고, `Levy` 는 K만 바꾸며(주화는 부과금이 적음), 나머지는 `InternalFunding` 을 적습니다. 목적이 적을 것을 정하고 호출하는 쪽이 금액을 정합니다. 계정이 없으면 주화만 움직입니다. `company` 가 그 줄의 계정에 적힌 회사가 아니면 장부는 바뀌지 않습니다. 운송은 계약의 집단이 댈 수 있기 때문입니다(`merchants/job_freight/payments.rs:143-178`).

**이 Task에서 옮기는 호출처**

| 호출처 | 목적 |
|---|---|
| `seeding/opening.rs:114-121` 회수 | 그때는 아직 계정이 없습니다. 주화는 Task 10에서 S가 됩니다. |
| `hiring.rs:74-124` `fund_group_cash_from`, 그리고 `pay_from_unit(_with)`: `tax/weekly.rs:194`, `arrears.rs:127`, `:169`, `income_tax.rs:273`, `:312`, `relocation/schedule.rs:404`, `succession.rs:506`, `hiring.rs:137`, `:263`, `:265`, `:342` | `CapitalReturn` (Task 9가 청구의 단계로 나눔) |
| `hiring.rs:219-243` `pay_from_wage_currency_rows`, 집단의 빚을 위한 `custody/payment.rs:309-346` `pay_from_estate` | 회사로 옮긴 뒤 회사가 지급합니다. 기록이 하나에서 둘이 됩니다. |
| `hiring.rs:328-404` 연결된 임금과 `gather_carriage_wage_shortfall` | 줄 → 회사 → 줄, `CapitalReturn` 다음 `Capital` |
| `custody/payment.rs:287-307` | `CapitalReturn` |
| `merchants/job_coins.rs:355-392` `pay_funded_outlay`, `job_freight/payments.rs:104-122`, `:166-173` | `Capital`, 남는 부분은 `CapitalReturn` |
| `merchants/job_freight/settle.rs:475-498`, `custody/freight.rs:222-262` | `credit_freight` |
| `merchants/job_trip.rs:392-413` | `CargoProtection` |
| `carriage/dispatch.rs:343-358`, `carriage/market_load.rs:296-306` | 없음: Z뿐입니다. 아무도 "고치지" 않도록 적어 둡니다. |
| `relocation/cash.rs:12`, `:245-261` | 없음: Z뿐 |
| 소속 상인의 꼬리표가 붙은 빚의 지급: `arrears.rs:104-128`, `:140-179`, `merchants/job_freight/settle.rs:198-255`(손해배상, 위약금), `custody/payment.rs:174-285` | 낸 주화만큼 `tagged_debt_ended` |
| `succession.rs:867-896` `sweep_company` | Task 15 |
| `payable_without_reserve_limit` `hiring.rs:511-563`, `cash_after_senior` `succession.rs:551-583` | 읽기만 함, Task 9 |
| `intermediation/relocation.rs:225-233`, `relocation/forecast.rs:135-258`, `contract_system/signing.rs:83`, `succession.rs:198`, `:246`, `opportunities.rs:158`, `:278`, `:416`, `:452`, `:877` | 없음: 순위를 매기거나 예측하거나 옮겨 갈 것을 잴 뿐 인출하지 않습니다. 바뀌지 않을 것으로 예상하며 Step 4가 하나씩 확인합니다. |

- [ ] **Step 1: 실패하는 테스트** (`purse.rs`, `account` 는 손으로 만듦):

```rust
#[test] fn each_purpose_books_what_the_design_says() { /* A 100 K 50 F 10, 20 coins each */ for (p, dA, dK, dF) in [(Capital, 20, 0, 0), (CapitalReturn, -20, 0, 0), (Unshared, 0, 0, 20), (HeldPaid, 0, 0, -10), (ProfitShare, 0, 0, 0), (OwnCalled, 0, -20, 0), (Payout, 0, 20, 0), (CargoProtection, 0, 0, 0), (Levy, 0, -20, 0)] { assert_eq!(delta(p), (dA, dK, dF)); } }
#[test] fn an_own_coin_called_raises_the_stake() { move_coins(.., company, row, 20, OwnCalled); assert_eq!((stake.stake, stake.base), (120, 100)); }
#[test] fn a_row_without_an_account_only_moves_coins() { assert_eq!(moved, 20); assert!(book.accounts.is_empty()); }
#[test] fn the_job_and_the_world_book_the_same() { assert_eq!(in_job(script), in_world(script)); }
#[test] fn an_outlay_on_the_road_is_company_capital() { /* bonded fee 30, row has 10 */ assert_eq!((account.capital, coins(company)), (20, before - 20)); }
#[test] fn a_tagged_debt_paid_shows_no_profit() { for debt in [Toll, EmployerUpkeep, EmployerRouteFee, Damages, Penalty] { assert_eq!(profit_after(debt), profit_before(debt)); } }
#[test] fn freight_funded_by_another_group_books_nothing() { assert_eq!(book, before); }
#[test] fn freight_of_one_contract_is_split_by_units_carried() { /* 30 coins, units 2 and 1 */ assert_eq!((f(0), f(1)), (20, 10)); }
```

  `HeldPaid` 는 20주화를 주어도 F까지만, 곧 10만 옮깁니다.
- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(purse)'`. 기대: FAIL.
- [ ] **Step 3:** 구현하고 호출처를 옮깁니다. 그 뒤로는 다른 파일이 회사와 소속 상인 사이에 `InternalFunding` 을 적을 수 없습니다. Task 0의 검색으로 확인합니다.
- [ ] **Step 4:** 표의 마지막 행에 있는 읽기를 하나씩 읽습니다. `relocation/forecast.rs`, `contract_system/signing.rs`, `opportunities.rs` 가 먼저입니다. 물음: Task 9 뒤에는 회사가 청구할 수 없는 소속 상인의 주화(지분 없는 소속 상인의 K*)를 회사의 것으로 세는가? 고치거나, 결과가 바뀔 수 없는 이유를 읽기마다 Task 보고서에 적습니다.
- [ ] **Step 5:** 실행: `-E 'test(hiring) | test(custody) | test(payment) | test(carriage) | test(relocation) | test(arrears)'`. 기대: 아래에 적은 수리 뒤 PASS. 단언된 주화 합은 바뀌지 않습니다.
- [ ] **Step 6:** 커밋: `merchant exits 8: one function moves coins between company and member`.

---

### Task 9: 청구

**목표:** 회사의 빚을 5.4의 네 단계로 갚습니다. 분사 청구권의 상환은 회사 주화만 세고 씁니다. 명세 5.4, A5.

**파일:** 생성 `partnership/call.rs`. 수정 `intermediation/hiring.rs:74-124`, `:219-268`, `:328-404`, `:511-563`, `intermediation/hiring/succession.rs:467-583`, `intermediation/custody/payment.rs:287-346`.

**인터페이스: 제공**

```rust
/// Coins the company has for `due` after calling its members; what it already holds comes first.
fn call_members(purse: &mut WorldPurse, nodes: &NodeTable, taken: &[Debt], company: i32, currency: i32, due: i64) -> i64;
/// The same sum without moving a coin.
fn callable(world: &WorldState, nodes: &NodeTable, taken: &[Debt], company: i32, currency: i32) -> i64;
```

- 집단이 계정을 가진 무역회사나 운송회사이면 `fund_group_cash_from` 이 이것을 부릅니다. 다른 집단과 계정 없는 줄은 지금의 인출을 유지합니다.
- `fund_group_cash_from`, `pay_from_unit(_with)`, `pay_from_estate` 는 인자 `taken` 을 받아 그 단계가 꺼내 둔 빚을 넘깁니다. 지금 갚는 빚도 남은 금액으로 들어 있습니다.
- `payable_without_reserve_limit` 는 `callable` 을 씁니다. `cash_after_senior` 와 `succession.rs:506` 의 지급은 회사 주화만 씁니다.
- 회사에 없는 통화의 지급은 그 통화를 쓰는 줄들 사이에서 같은 네 단계를 돕니다.
- 줄 자신의 빚(퇴직 과세, 넘겨받은 빚)은 회사에 청구하지 않습니다. 채우기, 배당, 자본 빚, 분사 청구권은 줄에 청구하지 않습니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_4_a_call_by_the_first_stake() { /* wages 260 */ assert_eq!((coins(r1), k(r1), s(r1)), (5, 5, 345)); assert_eq!((coins(r2), k(r2), s(r2)), (15, 15, 115)); assert_eq!((s0(r1), s0(r2), wage_debt), (300, 100, 0)); }
#[test] fn example_4_what_one_cannot_pay_the_other_does() { /* wages 300 */ assert_eq!((coins(r1), coins(r2), wage_debt), (0, 0, 20)); }
#[test] fn example_9_unshared_coins_are_called_before_own_ones() { assert_eq!((a, f, coins, wage_debt), (0, 60, 0, 0)); }
#[test] fn example_11_a_call_does_not_raise_the_payers_loss() { assert_eq!((s(r1), s0(r1), equity), (180, 100, -120)); assert_eq!(parts, [-20, -100]); }
#[test] fn a_call_changes_neither_profit_nor_gain() { assert_eq!((profits_after, gain_after), (profits_before, gain_before)); }
#[test] fn a_pass_that_holds_the_debts_calls_the_same() { /* row with an own toll debt 40 */ for pass in [run_payroll, collect_arrears, collect_operating_arrears] { assert_eq!(called_by(pass), called_directly()); } }
#[test] fn a_member_without_a_stake_keeps_its_own_coins() { /* hire K 80, coins 80 */ assert_eq!((coins(hire), wage_debt), (80, due)); }
#[test] fn a_limited_stake_is_loaded_and_not_called() { let c = reload(firm_with(Limited)); pay(); assert_eq!(coins(limited), k(limited)); }
#[test] fn a_spin_off_claim_calls_nobody() { assert_eq!((coins(r1), claim_paid), (150, coins_of_company)); }
#[test] fn a_call_across_currencies_books_the_rows_side() { assert_eq!(coins_by_currency_and_fee(), before); assert_eq!(k(foreign), k0 - row_side); assert_eq!(s(foreign), s0 + converted(row_side)); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(call)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 실행: `-E 'test(call) | test(hiring) | test(custody) | test(tax)'`. 표대로 고칩니다. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 9: calls on partners`.

---

### Task 10: 가입 때의 지분

**목표:** 들어오는 소속 상인마다 계정을, 창립자마다 지분을 받습니다. 회사의 속성을 저장합니다. 명세 5.2, 5.3(가입), A11, A12.

**파일:** 생성 `partnership/entry.rs`. 수정 `seeding/opening.rs:98-142`, `intermediation/hiring/succession.rs:206-283`, `intermediation/hiring/lifecycle.rs:550-631`, `:653`, `:959-965`.

**인터페이스: 제공**

```rust
fn found_partner(ctx: &mut SimContext, row: i32, company: i32, brought: i64 /*book value before the sweep or buyout*/);
fn enter_hire(ctx: &mut SimContext, row: i32, company: i32);
fn may_enter(ctx: &SimContext, row: i32, company: i32) -> bool;   // book value not negative
fn leave_book(world: &mut WorldState, row: i32);                   // account and stake end
```

- `brought` 는 주화가 움직이기 전의 `row_transfer_values().book` 에서 그 줄을 위해 만든 분사 청구권을 뺀 것이며 최소 0입니다. **[12-24 수정, 리드]** 자기 매수로 이전 소유자에게 낸 주화도 뺍니다(설계 5.3).
- 유상 고용은 계정만 받습니다. `may_enter` 를 통과하지 못한 줄은 고용(`eligible_hire` 에 추가)과 역할에서 거절합니다.
- 무역과 운송 사이의 `apply_roles` 는 지분도 계정도 바꾸지 않습니다. `share` 도 계약의 값을 유지합니다.
- Task 14 전까지는 `finish_exit` 가 `leave_book` 을 부릅니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_1_opening_records_the_swept_coins_as_stake() { /* 300 and 100, working cash 100 */ assert_eq!((stake(0), stake(1)), (300, 100)); assert_eq!((a(0), a(1), coins(company)), (100, 100, 200)); assert_eq!(figures.gain(&stakes), 0); }
#[test] fn example_3_cargo_counts_as_stake_and_capital() { assert_eq!((s, a, k), (100, 100, 0)); }
#[test] fn example_3_an_old_loan_lowers_both() { /* coins 100, loan 60 */ assert_eq!((s, a, profit), (40, 40, 0)); repay(60); assert_eq!(profit, 0); }
#[test] fn a_spin_off_claim_is_not_a_stake() { /* brings 150, claim 105 */ assert_eq!(s, 45); }
#[test] fn a_paid_hire_has_an_account_and_no_stake() { assert!(accounts.contains_key(&row) && !stakes.contains_key(&row)); }
#[test] fn a_row_with_negative_worth_is_refused() { /* coins 10, loan 60 */ assert!(!may_enter(partner) && !may_enter(hire)); }
#[test] fn a_new_company_is_unlimited_and_closed() { assert_eq!((form, liability), (Closed, Unlimited)); }
#[test] fn a_change_of_role_keeps_stakes_and_accounts() { assert_eq!(book_after, book_before); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(entry) | test(succession)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 다음을 더해 실행: `| test(opening) | test(contracts)`. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 10: stakes and accounts at entry`.

---

### Task 11: 분기 개장의 정산과 배당

**목표:** 명세 5.5(자유 주화와 지급 가능 주화), 5.6, 5.7, 8(1단계와 6단계), A21.

**파일:** 생성 `partnership/quarter.rs`, `partnership/week.rs` 를 시작. 수정 `intermediation/hiring/lifecycle.rs:197-279`, `:309-394`.

**인터페이스: 제공**

```rust
struct CompanyCoins { free: i64, payable: i64 }                                    // week.rs
fn company_coins(world: &WorldState, services: &Services, company: i32) -> CompanyCoins;
fn settle_members(ctx: &mut SimContext);                                            // 5.6: all rows, then every company pays F
fn settle_row(ctx: &mut SimContext, row: i32);                                      // steps 1 to 4
fn pay_out(ctx: &mut SimContext);                                                   // 5.7 for continuing companies
fn largest_payout(distributable: impl Fn(i64) -> i64, surplus: i64) -> i64;         // B
```

- `settle_members` 는 `apply_opening` 의 첫 호출이고, `pay_out` 은 `settle_continuing_companies` 와 `complete_hires` 사이에 있습니다. 둘 다 체크포인트 안이므로 다시 하면 함께 반복됩니다. 소속 상인만 있고 고용, 역할, 퇴사가 없어도 `open_quarter` 는 체크포인트를 만듭니다.
- `settle_members` 는 기록을 남기므로 `lifecycle.rs:77-110` 의 대기열을 읽은 뒤에 돕니다.
- B: `distributable(b)` = 지급 가능 − b − 줄마다 `max(0, W − 주화 − 몫(b))` 의 합 − 준비 주수 × 임금. 최대 나머지 규칙에서는 총액이 늘 때 한 몫이 1주화 줄 수 있어 고르게 내려가지 않습니다. 그래서 `0..=surplus` 의 이분 탐색은 유효한 b를 찾지만 언제나 최대는 아닙니다. 스크립트처럼 탐색이 0을 돌려줄 때까지 남은 잉여로 배당을 되풀이하며, 반올림이 남긴 주화(5.7)도 이것으로 지급합니다. **[2026-12-25 고침(결함 수리: 되풀이가 빌려줄 돈으로 떼어 둔 것을 이익으로 나눠 줌), 사용자 확인 대기]** 스크립트도 이제 그렇듯 배당은 한 번만 합니다. 그 뒤에도 줄이 W에 모자란 만큼은 회사에 떼어 두고, 개장 뒤 검사는 반올림이 남긴 몇 닢(동업자 한 명당 1닢 미만)을 허용합니다(5.7).
- `Payout` 은 K를 올리기 바로 전에 X = `max(0, K* − N)` 을 넣습니다.
- 동업자의 몫은 회사의 환전으로 통화를 넘어 줄에 갑니다. 반올림이나 환전 한도로 남는 것은 회사에 있습니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_1_profit_for_work_and_for_the_stake() { assert_eq!((coins(company), coins(r1), k(r1), coins(r2), k(r2)), (240, 130, 70, 110, 10)); }
#[test] fn example_2_a_loss_is_earned_back_first() { /* after quarter 1 */ assert_eq!(paid_out, 0); /* after quarter 2 */ assert_eq!((coins(company), coins(row), k), (220, 120, 40)); }
#[test] fn example_3_top_up_and_sale_share_only_the_profit() { /* state after the top-up is preset: A 190 */ assert_eq!((k, a, coins), (10, 90, 100)); }
#[test] fn example_5_an_unpaid_cost_is_no_profit() { assert_eq!((k, a, coins), (15, 55, 100)); pay_upkeep_debt(30); assert_eq!((a, d), (85, 0)); }
#[test] fn example_9_open_f_is_settled_after_the_call() { assert_eq!((k, f, equity), (30, 30, -30)); }
#[test] fn nothing_payable_is_left_by_rounding() { /* S 3, 10, 9; lacks 0, 5, 2; payable 7 */ pay_out(); assert_eq!(largest_payout(distributable, surplus), 0); }
#[test] fn example_7_a_carrier_is_paid_from_its_freight() { assert_eq!((coins(company), coins(row), a, f), (300, 170, 0, 0)); }
#[test] fn example_13_a_payout_does_not_fill_the_hole_twice() { assert_eq!((x, own_left, equity), (50, 50, 600)); next_opening(); assert_eq!((coins(r1), own_left, equity, paid_out), (100, 50, 600, 0)); }
#[test] fn a_deposit_is_never_paid_out() { /* company 80, all prepaid, surplus 80 */ assert_eq!(paid_out, 0); }
#[test] fn open_f_comes_before_profit() { assert_eq!((f, paid_out), (30, 0)); }
#[test] fn a_settlement_across_currencies_conserves_both() { assert_eq!(coins_by_currency_and_fee(), before); assert_eq!((k_gain, company_gain), (row_part, converted(company_part))); }
#[test] fn an_idle_partner_draws_by_its_stake() { assert_eq!(paid(idle), paid(working)); }
#[test] fn every_stake_at_zero_shares_equally() { assert_eq!((paid(0), paid(1)), (5, 5)); }
#[test] fn capital_debts_are_paid_without_a_surplus() { /* E below ΣS, distributable 40, debt 100 */ assert_eq!((open_capital_debt, equity), (60, equity_before)); }
#[test] fn coins_plus_f_equal_a_plus_k_plus_d_after_a_profit() { for case in cases { assert_eq!(coins + f, a + k + d); } }
#[test] fn a_repeated_opening_settles_once() { /* a declined hire replays the opening */ assert_eq!(world_bytes, world_bytes_without_the_decline); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(quarter)'`. 기대: FAIL. **Step 3:** 구현.
- [ ] **Step 4:** `| test(rollback) | test(lifecycle)` 을 더해 실행하고 표대로 고칩니다. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 11: settlement and payout`.

---

### Task 12: 채우기, 차량, 이전

**목표:** 명세 5.5, 5.3(차량), 8(7단계의 마지막), 10("계정의 주인이 바뀔 때").

**파일:** 수정 `partnership/week.rs`, `../pipeline.rs:326`, `order_system.rs:399-455`, `merchant_vehicles.rs`, `intermediation/relocation/cash.rs:153-261`.

**인터페이스: 제공**

```rust
fn close_merchant_week(ctx: &mut SimContext) -> Result<(), SimError>;            // step 7 after the levy (16): marks (13), then top_up
fn plan_top_ups(ctx: &SimContext) -> BTreeMap<i32, i64>;                 // what each row would get now; moves nothing
fn top_up(ctx: &mut SimContext);                                         // companies in group order, rows in row order
fn vehicle_delivered(world: &mut WorldState, row: i32, price: i64);      // A falls as far as it goes, the rest to F
fn vehicle_sold(world: &mut WorldState, row: i32, coins: i64);           // A rises
fn convert_accounts(world: &mut WorldState, company: i32, rate: Fx, fees: &[(i32, i64)]);
```

`close_merchant_week` 는 운영비 체납 뒤, `finish:stats` 앞, `if contracts` 안에서 돕니다. 같은 자리에서 그보다 먼저 남겨 둔 회사의 주간 지급(Task 15)이 돕니다. 자유 주화는 줄마다 다시 읽습니다. 줄이 진행되는지는 `merchants/job.rs:377-397` 의 검사를 두 곳이 쓰는 함수로 옮겨 판단합니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn a_member_is_filled_to_its_working_cash() { /* coins 30, W 100, free 500 */ assert_eq!((coins, a), (100, a0 + 70)); }
#[test] fn the_next_payroll_and_open_debts_are_kept() { /* company 100, wages 60, debts 25 */ assert_eq!(given, 15); }
#[test] fn the_ceiling_stops_capital() { /* A 480, ceiling 500 */ assert_eq!(given, 20); }
#[test] fn a_deposit_may_fund_a_top_up() { assert_eq!(given, 70); }
#[test] fn no_top_up_on_the_road_when_marked_or_unstepped() { for s in [Travelling, Marked, Unstepped] { assert_eq!(given(s), 0); } }
#[test] fn example_12_the_company_owes_what_the_own_coins_paid() { order(100); assert_eq!((z, own_left), (100, 100)); deliver(); assert_eq!((a, f, profit), (0, 40, 0)); }
#[test] fn a_vehicle_sold_returns_as_capital() { assert_eq!(a, a0 + 35); }
#[test] fn a_relocating_company_keeps_its_figures() { /* K 50, F 20, coins in the wallet; rate 2, fee 3 */ assert_eq!(in_transit.own_left(), before.own_left()); assert_eq!((k, f), (100, 40)); assert_eq!(a, 2 * a0 - 3); /* A = 0: */ assert_eq!(f, 43); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(week) | test(relocat)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 같은 필터에 `test(pipeline) | test(order_settlement)` 를 더함. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 12: weekly working capital`.

---

### Task 13: 표시

**목표:** 손실 한도, 정체, 놀고 있음, 연체된 신용이 소속 상인을 표시합니다. 명세 5.8(첫 부분), A19.

**파일:** 수정 `partnership/week.rs`, `intermediation/hiring.rs:583-622`, `intermediation/state.rs:257-300`.

**인터페이스: 사용** `credit_overdue`(Task 7), `RowFigures::loss`, `working_cash`. **제공**

```rust
fn count_weeks(ctx: &mut SimContext);                 // stalled and idle of every stepped member
fn mark_members(ctx: &mut SimContext);                // between the levy and the top-up
fn mark(table: &mut ContractTable, row: i32, employer: i32, turn: i32, cause: DismissalCause); // first cause stays
```

8절은 표시를 채우기보다 앞에 두는데, 정체는 이번 주 채우기가 줄 수 있는 것에 달려 있습니다. 그래서 `mark_members` 는 `plan_top_ups`(Task 12)를 읽습니다. 진행되었으나 일하지 않았고, W보다 아래이며, 계획된 금액을 받아도 여전히 아래인 소속 상인은 정체 주가 하나 늘고, 그 수가 `stall_weeks` 에 이르면 같은 단계에서 표시됩니다. 따라서 정체 13주는 13주째에 표시되고 다음 개장이 내보냅니다. 그다음 `top_up` 은 방금 표시된 줄을 빼고 다시 계획합니다. 한 주에 사유가 여럿이면 열거형의 순서를 따릅니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_6_the_loss_limit_marks() { /* limit 1 × W, L 130 */ assert_eq!(cause, Some(Loss)); }
#[test] fn goods_and_bonds_are_no_loss() { /* A 300, coins 60, goods 250 */ assert_eq!(cause, None); }
#[test] fn thirteen_stalled_weeks_mark() { assert_eq!((cause_after(12), cause_after(13)), (None, Some(Stall))); }
#[test] fn twenty_six_idle_weeks_mark_a_rich_member() { assert_eq!((cause_after(25), cause_after(26)), (None, Some(Idle))); }
#[test] fn a_trip_resets_and_an_unstepped_week_pauses() { assert_eq!((idle_after_trip, idle_after_aggregate), (0, 12)); }
#[test] fn a_wait_pauses_both_counts() { for wait in [HeldArrival, ClientGoods] { assert_eq!(counts_after(wait), counts_before(wait)); } }
#[test] fn a_member_with_an_old_loan_is_marked_not_bankrupt() { assert_eq!((cause, list_bankrupts().len()), (Some(Loan), 0)); }
#[test] fn a_missed_wage_after_a_gap_keeps_the_mark() { mark(week 10); miss_wage(week 14); assert_eq!(trigger, Some(10)); }
#[test] fn a_marked_member_leaves_at_the_next_opening() { assert_eq!(employer_after_opening, None); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(mark) | test(dismissal)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 같은 것에 `test(lifecycle)` 을 더함. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 13: marks for dismissal`.

---

### Task 14: 소속 상인이 떠남

**목표:** 마지막이 아닌 소속 상인의 상계, 지급, 빚의 인수, 자본 빚. 명세 5.8(1~4단계), A7, A13, A18.

**파일:** 생성 `partnership/leaving.rs`. 수정 `intermediation/hiring/lifecycle.rs:838-921`, `intermediation/hiring/succession.rs:353-407`, `:924-943`, `intermediation/custody.rs:44-60`, `:86-122`.

**인터페이스: 제공**

```rust
struct Leaving { excess: i64 /* h above C + K* that nothing covered */, holding: i64 /* h after the hand-over */ } // row's currency
fn settle_leaving(ctx: &mut SimContext, company: i32, row: i32) -> Leaving;   // steps 1 to 4, then leave_book
fn take_over_debts(ctx: &mut SimContext, company: i32, row: i32, amount: i64) -> i64; // V44 order, oldest first, then capital debts
fn owe_capital(ctx: &mut SimContext, company: i32, row: i32, amount: i64);
fn owe_shortfall(ctx: &mut SimContext, company: i32, row: i32, amount: i64);  // F15: debtor the row, creditor the company
// economy/markets/lots/succession.rs, beside transfer_company_stock; keeps the owner index and refreshes foreign sales in an opening
fn move_titled(&mut self, from: Account, to: Account, chosen: &[(usize /*cell*/, u64 /*sequence*/, i32 /*units*/)]);
```

- `release` 는 `pay_exit_consideration` 앞에서 `settle_leaving` 을 부릅니다. 받는 집단은 `sold = min(excess, holding)` 의 값만 냅니다. 가격 = 시장 가치 × sold ÷ holding, 장부가 = 장부 가치 × sold ÷ holding. 둘 다 넘겨준 뒤의 줄을 기준으로 하고 내림합니다. `sold` ≤ 0이면 없습니다. 남는 것, `short = excess − max(0, sold)` 는 `settle_leaving` 안에서 `owe_shortfall` 이 적습니다(F15, [사용자 12-23]). 동업자에게만 생깁니다. 지분이 없으면 `C + K*` 가 0 아래로 가지 않습니다.
- 계정이 있는 줄의 강제가 아닌 퇴사는 받는 집단이 정해져 있어도 언제나 체크포인트를 엽니다(`lifecycle.rs:885` 의 `guard`). 받는 집단이 낼 수 없으면 되돌립니다. 그러지 않으면 줄은 소속으로 남는데 주화와 빚은 옮겨진 채가 됩니다.
- `C + K* > h`: `payable` 에서 `PartnerDistribution` 으로 지급하고 나머지는 `owe_capital`.
- `C + K* < h`: 주화, 다음은 담보로 잡히지 않은 재고를 낮은 값으로 단위를 내림해(F8) 아래의 `LotBook::move_titled` 로(은행 대출이 열려 있으면 없음), 다음은 회사가 줄에 진 자본 빚과 상계, 다음은 동업자이면 `take_over_debts`.
- `move_titled`: 통째로 옮기는 재고는 순번을 유지합니다. 나눈 재고에서 옮긴 단위는 칸의 끝에 새 순번의 재고가 되고, 원가는 원가 × 단위 ÷ 재고 단위를 내림하며, 나머지 원가는 남습니다. 담보로 잡힌 단위는 옮기지 않습니다.
- 넘겨받은 빚은 채권자, 통화, 주, `row` 를 유지합니다. 남는 줄의 꼬리표가 붙은 빚이면 `tagged_debt_ended` 가 그 줄의 A를 올립니다. 자본 빚은 `taken_over = Some(turn)` 을 받습니다.
- E에서 `pending_assessment` 를 뺍니다. 그래서 아직 매기지 않은 세금 중 떠나는 줄의 몫도 `short` 에 들어갑니다.
- `CompanyFigures.claims` 는 채권자가 회사인 열린 자본 빚이고 `equity` 가 더합니다. 갚으면 청구가 주화로 바뀌고 E는 그대로입니다. 줄이 파산해 탕감하면 E에서 한 번 빠지고 적자는 S0으로 나눕니다. 청구는 주화가 아니므로 자유 주화도, 지급 가능 주화도, 청구할 주화도 아닙니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_6_a_dismissed_partner_bears_its_own_loss() { assert_eq!((coins(r1), lots(r1)), (30, 70)); assert_eq!(equity, 100); }
#[test] fn example_8_the_first_leaver_takes_over_wages() { assert_eq!(debts_of(r1), [(Wage, 170)]); assert_eq!(debts_of(company), [(Wage, 30), (Tax, 40)]); assert_eq!(age(r1), 13); }
#[test] fn example_10_a_leaver_is_paid_its_part() { assert_eq!((coins(company), coins(r1), coins(r2)), (100, 100, 100)); }
#[test] fn example_11_each_bears_the_same() { assert_eq!((taken(r1), taken(r2)), (20, 100)); }
#[test] fn example_12_f_is_not_paid_twice() { /* no stake, company 0 coins */ assert_eq!((coins, vehicle_book, debts), (0, 100, 0)); assert!(no_account(row)); }
#[test] fn example_14_a_deposit_is_not_paid_to_a_leaver() { assert_eq!((coins(company), capital_debt(r1), equity), (80, 100, 100)); }
#[test] fn a_debt_tagged_with_another_row_shows_no_profit() { assert_eq!((profit(stayer), own_left(stayer)), before); }
#[test] fn a_leaver_with_a_loan_gives_no_lots() { assert_eq!(lots_given, 0); }
#[test] fn a_leaving_across_currencies_conserves_both() { assert_eq!(coins_by_currency_and_fee(), before); assert_eq!(coins(r1), converted(c) + own_left); }
#[test] fn dead_stock_buys_nothing() { /* cost 90, market 0 */ assert_eq!(set_off_by_lots, 0); }
#[test] fn a_leaver_bears_tax_not_yet_assessed() { /* tax 20, two equal stakes */ assert_eq!(paid(r1), without_tax - 10); }
#[test] fn a_split_debt_keeps_its_sum_week_and_row() { assert_eq!((sum, weeks, rows), before); }
#[test] fn a_severance_is_owed_on_the_excess_only() { assert_eq!(severance_book, book * excess / holding); }
#[test] fn example_17_a_leaver_owes_its_deficit() { /* S 100 each, company 0, spent 80: once a deposit, once tax not yet assessed */ for spent in [Deposit, TaxDue] { assert_eq!((equity, worth(r2)), (-80, -40)); leave(r1); assert_eq!((price, severance, debts_of(r1)), (0, 0, vec![(Capital, 40, Account::Group(company))])); assert_eq!((equity, worth(r2)), (-40, -40)); } }
#[test] fn example_17_the_leaver_earns_and_pays() { earn(r1, 40); collect_own_debts(); assert_eq!((coins(r1), debts_of(r1).len(), coins(company), equity), (0, 0, 40, -40)); }
#[test] fn example_17_the_leaver_goes_bankrupt() { assert_eq!(oldest_age(r1), 0); after(5); assert_eq!(list_bankrupts(), [(r1, OwnDebt)]); settle(); assert_eq!((written_off(Account::Group(company)), equity, worth(r2)), (40, -80, -80)); }
#[test] fn a_leaver_sells_what_it_holds_and_owes_the_rest() { /* as example 17, r1 with a vehicle of 100: E 20, G -180, C 10 */ assert_eq!((sold, short), (90, 0)); /* deposit 280: C -90 */ assert_eq!((sold, short), (100, 90)); }
#[test] fn a_leaver_pays_with_part_of_a_lot() { /* owes 25, lot 10 units at 10 */ assert_eq!((units_given, taken), (2, 5)); }
#[test] fn own_capital_in_lots_stays_with_the_leaver() { /* A 0, K 70, all in lots; C 0 */ assert_eq!((lots(r1), paid, taken), (70, 0, 0)); }
#[test] fn a_declined_release_changes_nothing() { /* unforced, named receiver without coins, book below 0 */ assert_eq!(world_bytes, before); }
#[test] fn a_client_claim_passes_without_a_write_off() { assert_eq!((claim.passed, claim.written_off, debts_of(r1)), (15, 0, [(Shipper, 15)])); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(leav)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 실행: `-E 'test(leav) | test(lifecycle) | test(severance) | test(custody)'`. 표대로 고칩니다. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 14: a member leaves with its part`.

---

### Task 15: 마지막 동업자, 후계자, 남겨 둔 회사

**목표:** 명세 5.8("마지막 동업자가 떠나고"부터), A14, F4, F5.

**파일:** 수정 `partnership/leaving.rs`, `intermediation/hiring/succession.rs:588-908`, `intermediation/hiring/lifecycle.rs:653-775`(회사를 남겨 둔 동안 고용 거절), `:893-918`.

**인터페이스: 제공**

```rust
fn name_successor(ctx: &mut SimContext, company: i32);         // longest service (`since`), then lowest row; S = S0 = 0; marks capital debts
fn property_above_debts(ctx: &SimContext, company: i32) -> i64; // E + old capital debts + Σ(bid − vehicle book), at least 0; A in the row's lots is in E
fn pay_retained(ctx: &mut SimContext);                         // weekly: settle_memberless_estate for every KIND_COMPANY_ESTATE
fn pass_company(ctx: &mut SimContext, company: i32, heir: Heir); // coins, lots and debts in one step
enum Heir { Row(i32), Estate(i32) }                             // Estate when the row went bankrupt after the week it left
fn retained_company_of(world: &WorldState, row: i32) -> Option<i32>;
```

- `settle_final_estate` 는 순서(환급, 세금, 보관, V51)를 유지합니다. `close_with_member` 와 `retry_estate` 는 더는 받는 집단에게 값을 요구하지 않습니다(`settle_consideration`, `succession.rs:364-407`). 물건과 빚은 마지막 동업자에게 가며, 집단이 가난하다고 회사가 열려 있으면 안 됩니다(F16). 계정이 없는 줄은 지금의 경로를 유지합니다.
- `collect_arrears` 와 `collect_operating_arrears` 는 남겨 둔 회사를 건너뛰고, `pay_retained` 가 순위대로 갚습니다.
- 넘어가는 자본 빚은 줄이 자기 주화가 닿는 만큼 바로 갚고, 나머지는 `taken_over = Some(turn)` 을 받습니다.
- `pass_company` 에서 실패할 수 있는 단계는 모두 `try_closing` 의 `settle` 에서 돕니다. 커밋은 체크포인트가 닫힌 뒤에 돌며 `move_titled` 로 명의만 줄이나 재단의 집단으로 옮깁니다. `write_off_liquidation_debts` 는 `pass_company` 로 바뀌고, 분사 청구권만 탕감합니다.
- `before_successor` 로 표시된 자본 빚은 폐업 때 잰 `property_above_debts` 까지만 넘어가고, 나머지는 옛 동업자의 손실로 탕감합니다.
- `retain_estate`: 소속 상인이 먼저 빚진 것을 주화와 재고로 회사에 냅니다. 빚은 넘어가지 않습니다. `eligible_hire` 는 `retained_company_of` 가 있는 줄을 거절합니다.
- 그사이 파산한 상속 줄은 자기 재단에 따로 된 묶음을 받습니다.
- `pass_company` 는 옛 동업자가 회사에 진 것(F15)도 넘깁니다. 열린 빚과 재단에서 이미 탕감한 청구 모두 채권자가 상속 줄이나 그 재단으로 바뀝니다. 채무자가 상속 줄 자신이면 그 빚은 끝납니다. `property_above_debts` 는 E처럼 열린 청구를 액면으로 셉니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn example_8_the_last_partner_takes_the_rest_and_nothing_is_written_off() { assert_eq!(debts_of(r2), [(Wage, 30), (Tax, 40)]); assert_eq!(write_offs, 0); assert_eq!(kind(company), KIND_CLOSED_COMPANY); }
#[test] fn example_8_creditors_reach_the_members() { next_week(); assert_eq!(households_got, 35 + 20); assert_eq!(written_off(Wage), [135, 10]); assert_eq!(written_off(Tax), [40]); }
#[test] fn example_15_goods_and_debts_stay_together() { client_pays(30); assert_eq!(wage_debt, 70); opening(); assert_eq!((lots(row), debts_of(row)), (100, [(Wage, 70)])); }
#[test] fn example_15_with_a_bankrupt_heir() { sell_lots(90); assert_eq!((paid_to_households_by_the_estate, coins(owner_group)), (70, 20)); }
#[test] fn example_16_a_successor_is_not_liable_for_an_older_capital_debt() { assert_eq!((coins(r2), coins(r1), written_off(r1)), (40, 40, 60)); }
#[test] fn a_successors_capital_in_goods_counts_for_the_limit() { /* old debt 100, A 50 in lots */ assert_eq!(property_above_debts, 50); }
#[test] fn a_retained_company_pays_clients_before_tax() { /* client 20, tax 20, receives 30 */ assert_eq!((client_open, tax_open), (0, 10)); }
#[test] fn a_retained_company_closes_when_its_receiver_is_poor() { assert_eq!(kind(company), KIND_CLOSED_COMPANY); }
#[test] fn the_longest_serving_member_succeeds() { /* rows 3 since 10, 5 since 4, 7 since 4 */ assert_eq!(partners, [5]); assert_eq!(stake(5), 0); }
#[test] fn a_capital_debt_taken_over_counts_from_the_takeover() { assert_eq!(oldest_age(row), 0); after(5); assert_eq!(list_bankrupts(), [(row, OwnDebt)]); }
#[test] fn a_row_of_a_retained_company_is_not_hired() { assert!(!eligible_hire(row)); close(); assert!(eligible_hire(row)); }
#[test] fn a_claim_on_a_former_partner_passes_at_the_closure() { /* r1 owes 40, r2 leaves as the last */ assert_eq!(kind(company), KIND_CLOSED_COMPANY); assert_eq!(creditor_of(debt), Account::Merchant(r2)); /* r2 bankrupt while retained: its estate */ assert_eq!(creditor_of(debt), Account::Group(estate)); }
#[test] fn a_retained_company_survives_a_load() { assert_eq!(close_after_load(), close_straight()); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(succession) | test(estate_tests) | test(leaving)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 표대로 고치고 `| test(rollback) | test(opening)` 을 더해 실행. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 15: closure passes debts to the last partner`.

---

### Task 16: 부과금

**목표:** 명세 5.9, A20, 8(7단계의 첫 부분).

**파일:** 수정 `labor_market.rs:42-150`, `partnership/week.rs`.

**인터페이스: 제공** `labor_market.rs` 의 `pub(crate) fn levy_surplus(ctx: &mut SimContext)`. `LaborMarketSystem::execute` 는 더는 `pay_wages` 를 부르지 않습니다. `finish_turn` 이 `close_merchant_week` 앞, `if contracts` 밖에서 부르므로 계약이 없는 월드도 부과금을 유지합니다. 기준: 자기 계정은 `coins`, 소속 상인은 `min(K*, coins)`, 직접 고용은 없음. 완충분, 비율, 모아서 지급하는 방식은 그대로입니다. 소속 상인이면 이체 뒤에 `move_coins(…, Purpose::Levy)` 가 따릅니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn the_levy_takes_a_part_of_the_own_capital() { /* A 100 K 400 coins 500 buffer 300 rate 10% */ levy(); assert_eq!((k, coins, a), (390, 490, 100)); assert_eq!((s, s0), before); }
#[test] fn no_levy_after_a_loss() { /* coins 300, K* 200 */ levy(); assert_eq!((k, coins), (400, 300)); }
#[test] fn a_direct_hire_pays_no_levy() { assert_eq!(levied, 0); }
#[test] fn creditors_come_before_the_levy() { /* own debt 100, coins 350, buffer 300 */ run_week(); assert_eq!((debt_open, levied), (0, 0)); }
#[test] fn the_levy_is_in_the_weeks_statistics() { assert_eq!(stats_week(SurplusLevy), 10); }
```

- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(levy)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 실행: `-E 'test(levy) | test(labor)'`. 기대: PASS.
- [ ] **Step 5:** 커밋: `merchant exits 16: the levy reaches own capital`.

---

### Task 17: 집계와 성질 테스트

**목표:** 명세 10(통계), 11(성질, 저장과 불러오기).

**파일:** 생성 `../stats/merchant_exits.rs`(섹션 `stats.merchant_exits`, 버전 1), `engine/fes-sim/tests/merchant_exits.rs`(`tests/main.rs` 에 `mod` 줄).

**인터페이스: 제공**

```rust
struct MerchantExitStats { bankruptcies: [i64; 3] /*by cause*/, dismissals: [i64; 6] /*by cause*/, written_off: BTreeMap<(PayRank, Bearer), i64>,
    recovered: i64, dormant_weeks: i64, calls: i64, distributions: i64, working_shares: [i64; 2] /*trading, carrier*/ }
enum Bearer { Households, Treasury, Client, Lender, Partner }
struct ExitSnapshot { dormant: i32, estates: i32, estate_lots: i32, stakes: i64, capital: [i64; 2], own: [i64; 2] } // derived, not saved
fn exit_snapshot(world: &WorldState) -> ExitSnapshot;
```

**성질** (모델 스크립트의 `check_all` 과 `Sequence` 안의 검사를 옮긴 것, `2026-12-23-merchant-exits-model.py:932-962`). 테스트는 시드가 고정된 무작위 단계로 `Firm` 을 움직입니다: 벌기, 잃기, 채우기, 임금, 청구, 차량 주문과 배달, 주, 개장, 고용, 퇴사, 표시, 파산, 고객의 지급, 재단 판매. 단계마다 `check(&firm)`:

1. 통화별 주화 보존. 2. 잔액과 저장 수치는 0 아래로 가지 않음. 3. 소속 상인이 있는 회사에는 동업자가 있음. 4. Σ C = E. 5. 0 ≤ K* ≤ K. 6. 청구를 낸 사람은 적자의 더 큰 몫을 지지 않음. 7. 모든 빚은 종류별로 한 번 갚거나, 열려 있거나, 탕감됨. 그리고 사건 그 자리에서: 8. 청구는 P도 G도 바꾸지 않음. 9. 청구 뒤에 못 갚은 빚이 있으면 청구할 주화가 없음. 10. 이익이 난 정산 뒤 `coins + F = A + K + D`. 11. 배당은 E를 ΣS 아래로 내리지 않음. 12. 예치금은 지급되지 않음. 13. 떠나는 줄은 `C + K*` 를 한 번 받음. 14. 퇴사로 남는 사람이 반올림, 수수료, 퇴직 처리를 넘어 잃지 않음. 15. 탕감 전의 파산자에게는 주화가 남지 않고, 그 뒤에는 빚이 남지 않음. 16. 떠난다고 적자를 떨칠 수 없음: 퇴사 뒤의 E는 퇴사 전의 E에서 떠난 줄의 C와 퇴직 처리를 뺀 것이고, 그 줄이 회사에 진 빚은 탕감할 때만, 한 번 E를 낮춤. 스크립트의 다른 검사는 이것들의 일부입니다. 빌더는 "스크립트 검사 → 번호" 표를 보고서에 쓰고, 빠진 것이 있으면 번호를 더합니다.

- [ ] **Step 1: 실패하는 테스트:**

```rust
#[test] fn random_companies_keep_every_property() { for seed in 0..64 { run(seed, 40); } }
#[test] fn the_properties_catch_a_broken_rule() { for broken in [SkipX, CallsByS, TaggedDebtUnbooked, PayoutBeforeF] { assert!(fails(broken)); } }
#[test] fn every_member_of_a_running_world_has_an_account() { /* data/free, 27 weeks */ assert!(members_without_account(&sim).is_empty()); }
#[test] fn a_run_split_by_a_save_equals_a_straight_run() { /* save at weeks 5, 13, 20 of 27 */ assert_eq!(split, straight); }
#[test] fn coins_are_conserved_over_two_openings() { assert_eq!(coins_by_currency(27), minted_and_opening); }
#[test] fn counters_survive_a_load() { assert_eq!(reloaded, stats); }
```

  `the_properties_catch_a_broken_rule` 은 엔진의 스위치가 아니라 테스트 안에서 규칙을 깹니다(단계 뒤에 장부를 고침).
- [ ] **Step 2:** 실행: `cargo nextest run -p fes-sim --all-features -E 'test(merchant_exits)'`. 기대: FAIL. **Step 3:** 구현. **Step 4:** 기대: 2분 안에 PASS. 넘으면 시드보다 주수를 먼저 줄입니다.
- [ ] **Step 5:** 커밋: `merchant exits 17: counters and properties`.

---

### Task 18: 측정, 문서, 패키지 게이트

**파일:** 생성 `engine/fes-sim/examples/merchant_exits_report.rs`, `.superpowers/sdd/merchant-exits/measurement.md`. 수정: 수정 표(A1~A29)의 문서와 `Docs/GDD/02_Data_Formats.md`(키, 섹션 14), 그리고 한국어본.

- [ ] **Step 1:** 예제는 `data/free`, 시드 1과 2, 86주를 돌려 다음을 출력합니다: 0주화인 줄, 시도한 파산과 완료된 파산, 가장 긴 대기, 휴면 줄과 주수, 재단과 재고, 부담자별 탕감, 사유별 해고. "이전"은 Task 0의 기준 커밋에서 앞의 두 줄을 센 것입니다.
- [ ] **Step 2:** 11절의 "반드시 지킬 것" 목록도 확인하고, 어긴 것마다 줄과 주를 출력합니다. 어긴 것은 결함이므로 플래너에게 보고합니다. 다른 수치에는 목표가 없습니다.
- [ ] **Step 3:** 실행: `cargo run --release -p fes-sim --all-features --example merchant_exits_report`. 두 표를 `measurement.md` 에 씁니다. 보고서이지 게이트가 아닙니다.
- [ ] **Step 4:** 설계 4절에 적힌 그대로 문서를 고칩니다.
- [ ] **Step 5:** `engine/` 에서 게이트: `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo nextest run -p fes-data -p fes-sim --all-features -E 'test(merchant) | test(partnership) | test(exits) | test(intermediation) | test(contracts) | test(credit) | test(bank) | test(labor) | test(old_save) | test(save)'`. 기대: PASS. 워크스페이스 전체 실행은 합류 때 합니다.
- [ ] **Step 6:** 커밋: `merchant exits 18: measurement, documents, gate`.

---

## 이 패키지가 깨뜨리는 테스트와 픽스처

따로 적지 않으면 `engine/fes-sim/src/agents/` 아래의 파일입니다. 일부러 바꾸지 않는 것: 고용주가 `KIND_COMPANY` 인 모든 테스트(`intermediation/hiring.rs:662-903`). 직접 고용은 지금의 인출을 유지합니다.

| Task | 테스트 | 이유 | 수리 |
|---|---|---|---|
| 1 | `../stats/cash_tables.rs` 의 범위 테스트 | 새 종류 | 세 줄 추가 |
| 2 | `contracts/contracts_tests.rs:24`, `:236` | 버전 3 섹션을 읽음 | 같은 공급 줄을 `pending_legacy_close` 와 함께 지금 형식으로 만듦. 선금 48, 환급 12, 빚 36, 다시 불러오기의 단언은 유지 |
| 2 | `contracts/contracts_tests.rs:119` `version_ten_dismissals_load_without_succession_data` | 버전 10은 거부됨 | 해고 기록을 섹션 14로 저장하고 다시 읽음. 거부는 `tests/old_save.rs` 의 새 테스트가 단언 |
| 2 | `intermediation/tax/tests.rs:145`, `:167` | 각각 일부가 `legacy_fixture(4)` 나 `(6)` 을 읽음 | 그 부분의 옛 바이트만 없앰: 빈 표와 세무 장부 없는 표를 섹션 14로 저장하고 다시 읽음. 단언은 같음 |
| 2 | `intermediation/tax/weekly/tests.rs:50` `reload_contract_table` | 버전 12를 단언하고 읽음 | 두 곳 모두 `version()` |
| 2 | `Dismissal {…}` 과 `CustodyClaim {…}` 의 모든 리터럴 | 새 필드 | `cause: Wage`, `passed: 0` |
| 3 | `tests/systems_merchants.rs:183` `merchant_below_zero_cash_is_replaced_at_home` | 현금 −1과 0 아래 주수를 씀 | 나이가 `bankrupt_weeks` 인 자기 빚. 빚을 먼저 단언하고, 파산 한 번, 시작 자본, 빚 없음 |
| 3 | `tests/requests_merchants.rs:275` `bankrupt_merchant_releases_its_lot` | `negative_cash_weeks` 를 넣음 | 그 나이의 자기 빚. 물량에 대한 단언은 유지 |
| 3 | `tests/merchant_sales.rs:324`, `:347` | `lasts_the_trip` 이 0 아래 주수를 읽음 | 날짜가 있는 빚. 두 결과 유지 |
| 3 | `merchants/system/payment_tests.rs:276`(도우미), `:306` | 같음 | 날짜가 있는 빚 |
| 3 | `merchants/system/payment_tests.rs:189`, `:418`, `:483`; `intermediation/tax/severance.rs:210` | `collect_arrears` 가 자기 계정 상인의 빚을 갚기를 기대함(6, 6, 5, 6 다음 1) | `collect_own_debts` 를 부름. 합, 순서, 다시 불러오기, `merchant_start` 유지 |
| 3 | `intermediation/arrears.rs:245`, `:328` | 자기 계정의 빚은 더는 그곳에서 걷지 않음 | 고용된 채무자로 바꾸거나 `collect_own_debts` 를 부름. 합 유지 |
| 5 | `merchants/system/custody_transit_tests/insolvency_tests.rs:46`, `:153`, `:254`, `:296`, `:354` | 운송회사의 소속 상인에게 `go_bankrupt_all` 을 부르지만 소속 상인은 파산하지 않음 | 줄이 먼저 회사를 떠나거나(자기 계정) 강제 퇴사를 돌림. 명의, 청구(15 지급, 25 탕감), 다시 불러오기의 단언은 모두 유지 |
| 5 | `merchants/system/custody_transit_tests.rs:76`; `intermediation/agency/transport_tests/bankruptcy_tests.rs:7`, `:38`, `:86`(제외된 긴 게이트), `:77` 의 도우미를 통해 | 같음 | 같음. 도우미를 한 번 고침 |
| 5 | `go_bankrupt_all` 을 직접 부르는 모든 곳 | `(row, cause)` 를 받음 | `BankruptcyCause::OwnDebt` 추가 |
| 5 | `merchants/system/carriage_tests.rs:583`, `:653` | 음수 현금. 안 팔린 물건이 상인 명의로 남음 | −1과 −100 대신 빚. 물건은 재단 명의. 딜러가 낸 값은 유지 |
| 5 | `merchants/bankrupt/tax_tests.rs:15` | 차량이 상인 명의로 오름 | 재단 명의. 세무 장부 50을 한 번 처분하는 것은 유지 |
| 6 | `merchants/system/carriage_tests.rs:742` `named_owner_alone_funds_a_replacement` | 집단이 가난해도 줄이 −1과 빈 분개장으로 남지 않음 | 첫 호출: 빚 없음, 휴면, 집단과 가계 그대로. 1주화를 더하고 `revive_dormant`: 집단만 시작 자본을 냄 |
| 6 | `tests/systems_merchants.rs:183` | 재시작은 집단만 댐 | 집단에 자금을 줌. 가계가 내지 않음을 추가 |
| 7 | `bank_npc.rs:573`, `:611` | 외국의 압류, 한도 | 유지하고 외국 경우 추가 |
| 7 | 상환 청구 어음을 13주 넘게 못 갚는 `tests/consignment_bills.rs` 의 테스트 | 파산이 끝냄 | 기간을 줄이거나 끝을 단언. 하나씩 확인 |
| 8 | `intermediation/custody/payment.rs:546` `row_payer_matches_the_per_debt_lookups` | 집단의 빚을 회사를 거쳐 갚음 | 채권자별 합을 비교. 분개장 기록은 둘 |
| 8 | `merchants/system/detailed_freight_tests.rs:371`, `:444`, `:518`, `merchants/system/payment_tests.rs:306`, `:371` | 자금 이동의 분개장 순서 | 계정 없는 줄이므로 그대로일 것. 바뀌면 이동 함수가 틀린 것 |
| 9 | `intermediation/hiring.rs:724`, `:903` | 무역회사의 소속 상인 | 계정이 없으므로 그대로. Task 9의 계정 있는 변형 추가 |
| 9 | `hiring/succession_tests.rs:210`, `:336` | 분사 상환이 더는 줄의 주화를 가져가지 않음 | 주화를 회사에 둠. 갚은 원금 유지 |
| 11 | `hiring/rollback_tests.rs:65`, `:161`, `:183`, `:217`, `:248`, `:299`, `:456`, `:513`, `:539`, `:553` | 이제 개장이 거절 전에 기록을 남김 | 이 장치의 줄에는 계정이 없어 분개장이 비어 있음. 되돌린 뒤 바이트가 같은, 계정 있는 경우 하나 추가 |
| 11 | `hiring/succession_tests.rs:336` `p6_profit_cap_applies_only_to_ordinary_quarter_service` | 상환 뒤에 배당 | 청구권을 먼저, 배당은 따로 된 기록으로 단언 |
| 14 | `hiring/lifecycle_tests.rs:243`, `:411`, `:479` | 퇴사의 가격과 퇴직 처리 | 직접 고용이면 그대로. 고용주가 회사이면 기대값은 초과분 규칙을 따름 |
| 15 | `merchants/system/custody_transit_tests/insolvency_tests.rs:192` | 남겨 둔 회사의 구매와 판매 | 그대로일 것으로 예상. 실행해 확인 |
| 15 | `hiring/succession_tests.rs:288` `v50_…` | 회수는 순자산의 일부. 가격이 없어 상계도 없음(F16) | 줄은 `pass_company` 를 통해 전처럼 30을 받음. 청구권은 회사가 못 갚은 만큼의 탕감으로 닫히고 한 번만 단언 |
| 15 | `hiring/succession_tests.rs:367` `v52_…` | 폐업 때 임금과 세금을 더는 탕감하지 않음 | 이름 변경. 줄이 임금 15와 세금 4를 지고 분사 청구권 50만 탕감. 그다음 파산이 15와 4를 한 번 탕감 |
| 15 | `hiring/succession_tests.rs:622`, `:649` | 새 지분 | S와 A 추가. 나머지 유지 |
| 15 | `hiring/estate_tests.rs:147`, `:181` | 폐업이 빚을 넘김 | 주화는 전과 같음. 잃은 빚이 없음을 추가 |
| 16 | `tests/merchant_wage_levy.rs:67`, `:73` | 부과금이 주말로 옮겨 감 | 독립한 줄이므로 그대로일 것 |
| 17 | `intermediation/relocation/tests.rs:312`, `:360`, `:396`, `:464`, `:540` | 계정을 환산함(Task 12부터) | 계정이 없으면 그대로. Task 12에서 실행 |

픽스처: 골든 기록과 웹 픽스처가 움직이며 나중 합류 때 다시 기록합니다. `tests/old_save.rs` 는 섹션 버전으로 거부하며 그대로이고, Task 2의 계약 섹션 경우를 더합니다. 옛 계약 섹션이 든 기록된 저장은 그 합류 전까지 불러오지 못합니다. Task 보고서마다 고친 테스트를 모두, 옛 단언과 새 단언과 함께 적습니다.

## 진행 중인 두 빌드와 부딪치는 것

| 대상 | `claude/state-bond-c1b` (`c34ed2b`) | `claude/stats-history-build` (`28286e9`) | 이 패키지를 자를 때의 해결 |
|---|---|---|---|
| 이체 종류 | 47 `CrownGrant` | 48 `RoadToll` | 이 패키지는 49~51을 씁니다. `rg "=> \w+," ../stats/save.rs` 로 비어 있는지 확인합니다. |
| 전수 match | `economy/fiscal.rs:340` `receipt_class` 에 와일드카드가 없음 | `../stats/macro_accounts/lines.rs:77` `boundary_line` 에 와일드카드가 없음 | `ProfitShare`, `PartnerDistribution` → `Unexpected`. `EstateRecovery` → 세금이나 통행세를 잃은 국고와 국립은행이면 `Return`. `boundary_line` 에서는 셋 다 `InternalFunding` 과 `Repay` 처럼 `None`. |
| 순 세수 | `week_receipts` 가 그 주의 분개장을 읽음 | 없음 | 국고로 가는 `EstateRecovery` 는 그 주의 세금이 아닙니다. `Return` 분류가 빼 줍니다. |
| 자기 통행세 | 없음 | `job_trip.rs` 가 자기 계정 줄의 통행세를 `RoadToll` 로 냄. `arrears.rs` | 자기 통행세 빚은 관문에서와 같은 종류로 냅니다. |
| 계정 태그 | 23, 24 (21, 22 예약) | 없음 | 여기서는 필요 없습니다. |
| 저장 | `agents.bonds` 2, 새 섹션 | 통계 25, 22~24 거부 | `agents.contracts` 14. 종류로 색인된 저장 표가 있을 때만 통계 버전이 26이 됩니다. Task 0이 확인합니다. 집계는 자기 섹션을 가집니다. |
| `pipeline.rs` | `finish:stats` 앞의 `fiscal::close_week` | 없음 | 둘을 구별하려고 우리 단계의 이름은 `close_merchant_week` 이고 그보다 먼저 돕니다. 세수와 통계를 읽을 때 부과금이 그 주의 분개장에 있어야 합니다. 우리 단계는 국고 지갑에 지급하지 않습니다. |
| `credit_system.rs`, `bond_desk.rs`, `credit.rs` | 국채 상환이 시스템을 떠남, `BondTable` 2 | 판매자별 흐름 | Task 7은 `service_bills` 와 `finance_consignments` 만 건드립니다. 손으로 합칩니다. |
| `private_banks/lender.rs` | 건드림 | 없음 | Task 4가 `book_recovery` 를 더합니다. 겹치는 줄은 없을 것으로 봅니다. |
| `intermediation/state.rs`, `tax_books/postings.rs`, `payment_tests.rs` | 건드림 | 건드림 | 더하기뿐입니다. 양쪽을 유지합니다. |

## 리드에게 묻는 것

없습니다. F1~F14와 F16은 리드가, F15는 사용자가 답했습니다(2026-12-23).

---

## 부록: 모델 스크립트와 설계의 비교 (0단계)

`2026-12-23-merchant-exits-model.py` 를 돌렸습니다. 예제 19개를 다시 계산했고, 9절의 상태 20개, 무작위 순서 6000개를 통과했으며, 규칙 하나를 뺀 실행 10개는 모두 마땅히 실패했습니다. 줄 번호는 스크립트의 것입니다.

| 설계 | 규칙 | 스크립트 |
|---|---|---|
| 5.3 | 분배, D, N, K*, P, L, h | `split` 32; `Row.D` 165; `Row.cover` 170; `Row.own_left` 174; `Row.profit` 178; `Row.loss` 182; `Row.holding` 186 |
| 5.3 | X | `Row.receive_own` 189 |
| 5.3 | E; G; C | `Company.equity` 236; `gain` 242; `parts` 245 |
| 5.3 | 차량, 가입 | `Sequence.vehicle` 774; `enter` 880, `hire` 891 |
| 5.3 | W, 통화, 재고의 낮은 값, 매길 세금 | 상수이거나 주어진 수 하나. 계산하지 않음 |
| 5.4 | 지출, 반환, 청구, 순위 | `outlay` 274; `return_capital` 281; `call` 287; `pay_ranked` 131 |
| 5.5 | 자유, 지급 가능, 채우기 | `free` 254; `payable` 258; `top_up` 324 |
| 5.6 | 줄, 다음 회사 | `settle` 344; `pay_unshared` 371 |
| 5.7 | 분배 가능, 자본 빚, 이익 | `left_after` 263; `pay_capital_debts` 383; `distribute` 392; 그 뒤의 검사 411 |
| 5.8 | 표시 | `Sequence.week` 826 (손실만); 정체, 놀기, 신용은 `Life` 977 |
| 5.8 | 퇴사, 재고, 인수, 계정 닫기 | `leave` 420; `hand_over` 496; `take_over` 507, `uncounted` 527, `brings` 534; `close_books` 538 |
| 16 | 떠나는 줄이 쥔 것보다 많이 빚진 것 | `leave` 420; `Company.expected`, `Company.pass_claims`; 탕감은 `fall` 628 |
| 5.8 | 후계자, 남겨 둔 회사, 폐업 | `succeed` 578, `assess` 584; `retain` 591; `finish` 600 |
| 5.9 | 부과금 | `levy` 334 |
| 6.1, 6.4, 6.5 | 수금, 목록, 정리 | `Sequence.outside` 900; `fall` 628 |
| 6.3 | 재단 | `Estate.pay_out` 123 |
| 6.2, 6.6, 7.2, 9 | 대기, 휴면, 한도 | `Life` 977, `check_states` 1066 에만 |
| 7.1, 7.3, 차량 낮추기, 보관료, 고객 물건, 유한 지분, 분사, 이전, 이관, 집계 방식, 호위 | | 스크립트에 없음 |
| 8 | 주, 개장 | `week` 826; `opening` 838 |
| 11 | 성질 | `check_all` 932 과 사건마다의 검사 |

**스크립트가 본문에 없는 일을 하는 곳**

1. 후계자가 첫 줄입니다(F3).
2. 넘겨받은 빚의 나이가 0에서 시작합니다. 회사의 빚은 나이를 먹지 않습니다(F7).
3. 옛 자본 빚의 한도가 재고의 가치입니다. 파산한 상속 줄에는 한도가 없습니다(F4).
4. `Life` 에서 재시작 대기가 첫 파산에도 적용됩니다. `fall` 과 `outside` 에는 대기가 없습니다(F6).
5. 대금이 묶음을 목록 순서로 갚습니다. 남겨 둔 회사의 묶음이 맨 앞입니다(F2).
6. 6.1의 단계가 대출도 갚고 그 나이도 `bankrupt_weeks` 에 셉니다. 나이는 단계마다 3씩 늘어납니다. 나이가 같을 때의 순위가 없습니다(F13).
7. `Life` 는 정체와 놀기의 수를 0으로 되돌리지 않습니다. 본문은 "연달아"입니다.
8. 물건을 재고 통째로 넘깁니다(F8).
9. `call` 은 모든 빚을 순위대로 한 번에 갚습니다. 엔진은 주의 여러 단계에서 종류별로 갚습니다.
10. 파산자의 Z가 줄로 돌아옵니다(F9).
11. 한 개장의 모든 퇴사가 줄 순서 하나로 돕니다. 본문은 강제 퇴사가 먼저입니다.
12. 예제 12를 빼면 차량의 주문과 배달이 한 단계입니다.
13. 휴면 줄을 고용할 수 없습니다(F14).
14. 고용의 가격이 장부가입니다. 본문과 코드는 시장 가치입니다.

**본문에는 있으나 스크립트가 하지 않는 것:** 위에서 "스크립트에 없음"으로 적은 것, W의 공식, 분사 청구권을 뺀 S, 회사의 Z, ②~④에서의 집단 주화, 자기 계정 줄의 못 낸 유지비, 무작위 순서 속의 담보권, 남겨 둔 회사의 주간 지급(F5).

이것들에 대해 스크립트는 아무것도 증명하지 않습니다. 증명은 본문의 숫자를 쓰는 Task 4~7, 9, 12, 14, 15의 테스트입니다.
