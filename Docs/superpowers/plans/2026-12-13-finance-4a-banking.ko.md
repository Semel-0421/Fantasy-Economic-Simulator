# 플랜 4a: 완전지급준비, 국립은행과 민간은행 — 구현 계획 (한국어 사본)

영문 원본은 `2026-12-13-finance-4a-banking.md`이며 원본이 기준이다.

> **구현 에이전트 안내:** 필수 하위 스킬: 이 계획은 superpowers:subagent-driven-development 또는 superpowers:executing-plans로 작업 단위씩 구현한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다. 먼저 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 읽는다.

**목표:** 국가의 현금과 예금을 분리하고, 모든 은행에 완전지급준비를 강제하며, 국가마다 우편은행과 무역은행을 추가한다. 이 은행들은 요구불예금, 만기 맞춤 정기예금, 대출, 공모펀드, 어음 보증, 우편망, 그리고 플레이어가 살 수 있는 주식을 갖는다.

**아키텍처:** 국가 지갑은 계속 `Account::BankReserve(nation)`이다. 고객의 주화는 새 보관 계정으로 옮기며, 어떤 은행도 이를 쓸 수 없다. 민간은행은 이익집단(`GroupTable` 행)이고, 은행 자기자본이 곧 집단의 현금이다. 은행 상태는 새 모듈 `agents/private_banks/`에 둔다. 대주는 국가 번호 대신 `LenderId`로 식별하므로 기존 대출, 어음, 증거금 표는 모양을 유지한다.

**기술 스택:** Rust(`engine/fes-sim`, `engine/fes-data`), 고정소수점 `Fx`, `stats/journal.rs`의 저널, `data/` 아래 CSV 설정. 새 의존성은 없다.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-4a-banking-design.md` (한국어: `.ko.md`). 아래의 규칙 id(F2, T3, G4 ...)는 명세의 것이다.

## 전역 제약

- 퍼밀 계산: 이 플랜의 `p_permille × x`는 x × p / 1000을 뜻한다. 먼저 곱하고 내림하며 i64로 계산한다. 연 퍼밀에서 주 단위 금액을 낼 때는 마지막에 나눈다: x × p / (1000 × 52).
- **[사용자 12-14]** 작업 순서, 작업을 묶은 패키지, 관문, 장기 테스트, 빼거나 옮긴 것은 `2026-12-14-plan4-execution.md`(한국어: `.ko.md`)가 정한다. 이 계획의 문장이 그와 다르면 그 파일을 따른다.
- 기준: V44 2차 묶음이 끝난 뒤 사용자가 정하는 커밋(사용자, 2026-12-19. U4-1을 대신한다). 플랜 3과 V44 2차 묶음이 모두 들어 있어야 한다. 그 전에는 이 계획의 어떤 것도 시작하지 않는다. 작업 1이 V44의 미룬 정산과 만나는 방식은 실행 파일 9절에 있다.
- 플랜 3의 규칙은 바뀌지 않는다. 플랜 3의 노드 통화 조회와 통화쌍 환전 예산을 쓰고, 새 코드에서 대륙을 직접 읽지 않는다.
- 주화는 발행으로만 생긴다(DEC-061). 모든 지급은 `stats::transfer` 또는 버퍼 변형을 거친다. 대손 처리는 채권자를 명시하는 저널 발생분이며, 주화 이동이 아니다.
- 관문: 패키지를 커밋하기 전에 `2026-12-14-plan4-execution.md` 1절의 패키지 관문을 돌린다. 전체 테스트와 장기 테스트는 그 파일의 마일스톤에서 돌린다. 테스트 실패는 `Docs/superpowers/testing.md`의 목록에 비추어 판정한다. Clippy에는 이제 기준선 목록이 없다.
- 골든 해시 일치는 관문이 아니다. 기준 기록은 실행 파일의 마일스톤에서만 다시 기록한다. 만든 구간을 옛 `start.save` 바이트와 비교하는 테스트(`tests/build.rs`)는 그 바이트를 바꾸는 작업에서 고치고, 보고서에 어느 것인지 적는다.
- 동작 변경은 실패하는 집중 테스트에서 시작한다(에이전트 규칙 15).
- 벤치는 사용자가 요청할 때만 돌린다(에이전트 규칙 16). 아래 단계에 "벤치"라고 적혀 있어도 같다. 1초 예산은 폐지되었다.
- [초안]으로 표시된 설정값은 기획자의 임시값이다. 사용자의 승인을 받아 작업 12에서만 조정할 수 있다.
- 패키지마다 커밋 하나. 경로를 지정해(`git commit -- <paths>`) 공동 저자 꼬리말과 함께 커밋한다. `Packages/`, `ProjectSettings/`, `.serena/`, 빌드 산출물은 절대 스테이지하지 않는다. Antigravity의 검토와 사용자의 승인 없이는 푸시하지 않는다.
- 보고서: `.superpowers/sdd/plan4a/task-N-report.md`.
- 구현자와 모델: 사용자가 플랜 3에 정한 대로 한다(Codex가 통합하고, 작업에 "분할 가능"이라 적힌 곳은 Claude가 병렬 부분을 맡는다). 사용자에게 할 질문은 먼저 기획자에게 보낸다.

## 검토 중점

1. **비례 배분에서의 홀수 금액.** 예금자 셋에게 손실 7을 나누거나 자금원 둘에게 이자 1을 나눌 때도 F2와 주화 보존이 정확히 맞아야 한다. 나머지는 가장 많이 가진 쪽에, 같으면 가장 낮은 id에 간다. 작업 7(`term_loss_remainder_goes_to_largest_holder`)과 작업 3(`split_interest_remainder`)에서 시험한다.
2. **도시 지점이 없는 세계.** 흡수된 세계에서는 은행이 소재지 노드에만 서고, 국가가 없는 대륙이 있을 수 있다. 은행은 여전히 모든 국가마다 세운다. 국가가 없는 대륙에는 은행이 없으며 아무것도 패닉하지 않는다. 작업 2(`absorbed_world_branches_at_seats`, `continent_without_nations_has_no_banks`)에서 시험한다.
3. **돈을 가진 대주가 없을 때.** 지갑에 초과분이 없고 두 은행 모두 빌려줄 돈이 없을 때 부족분이 있는 차입자는 대출을 받지 못하며, 음수 잔액도 오류도 생기지 않는다. 작업 3(`no_lender_has_money`)에서 시험한다.
4. **재자본화되는 은행에 맡긴 플레이어의 돈.** 요구불예금, 정기예금, 펀드 좌는 그대로이고 주식만 바뀐다. 증자로 희석되거나, 자본이 바닥나면 소각된다. 작업 10(`recapitalisation_keeps_customer_accounts`)에서 시험한다.
5. **발행자가 사라지고 만기일에 은행이 하한 아래인 보증 어음.** 소지자는 그래도 보증 준비금에서 액면을 받는다. 작업 6(`holder_paid_when_issuer_bankrupt_and_bank_under_floor`)에서 시험한다.

---

## 파일 지도

새 파일(따로 경로를 적지 않은 것은 모두 `engine/fes-sim/src/agents/private_banks/` 아래):

| 파일 | 책임 |
|---|---|
| `mod.rs` | `PrivateBanks` 컴포넌트: 국가별 우편은행과 무역은행이 어느 집단인지, 국가별 플레이어의 주거래 은행, 은행 정책값; 조회 |
| `lender.rs` | `LenderId`, 대주별 대출 가능액, 대주별 대출 금리, 대주 선택(L5), 자금원 분할(L2) |
| `deposits.rs` | 요구불예금과 국가 보관: `CustodyTable`, 예금, 인출, 예금에서 지급, D4 경로 지정 |
| `term.rs` | `TermBuckets`, `TermDeposits`: 개설, 대출 재원 조달, 상환 수취, 손실 반영, 만기 |
| `postal.rs` | 우체국, 우편 요금, 우편환, 우체국에서 지급하는 어음 |
| `guarantee.rs` | 보증 준비금, 수수료, 지급과 채권 인수 |
| `invest.rs` | 은행이 직접 하는 주식과 채권의 매수와 매도 |
| `fund.rs` | `FundTable`: 좌, 좌당 가치, 청약, 환매, 수수료 |
| `shares.rs` | `BankShareTable`, 장부 자본, 배당, 지배, 정책 한도 |
| `resolution.rs` | 자본 하한, 신규 영업 중지, 재자본화 |
| `../share_capital.rs` | `ShareIssuer`, `ShareChange`, 주식 수 변경 사건(작업 10); 시설과 무역 회사의 주식 수(작업 10A) |
| `system.rs` | `PrivateBankSystem`(재정 단계, 순서 101): 위 모듈들의 주간 순서 |
| `engine/fes-sim/src/commands/private_bank.rs` | 작업 2, 5, 7, 9, 10의 플레이어 명령 |
| `engine/fes-sim/src/views/private_banks.rs` | UI용 읽기 모델 |
| `engine/fes-sim/tests/private_banks_*.rs` | 작업마다 테스트 파일 하나, 이름은 작업에 적음 |
| `engine/fes-sim/tests/common/banks.rs` | 작업 1에 적은 테스트 도우미 |

바뀌는 기존 파일: `stats/account.rs`, `stats/journal.rs`, `stats/save.rs`, `stats/save/validation.rs`, `stats/bond_evidence.rs`, `stats/office.rs`, `event_record.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/bank_npc.rs`, `agents/bank_seizure.rs`, `agents/loans.rs`, `agents/groups.rs`, `agents/ledger.rs`, `agents/seeding.rs`, `agents/money_ledger.rs`, `agents/asset_markets.rs`, `agents/asset_prices.rs`, `agents/bond_desk.rs`, `agents/credit_system.rs`, `agents/credit/secured.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `agents/merchants/job_sales.rs`, `agents/merchants/system.rs`, `agents/production/upkeep.rs`, `commands/bank.rs`, `commands/player_command.rs`, `commands/support.rs`, `commands/trade.rs`, `engine/fes-data/src/config/{fields,defaults}.rs`, `data/{free,fullscale}/config.csv`.

작업 전반에서 쓰는 이름:

```rust
// stats/account.rs — new variants, wire tags 15..=20 in this order
Account::NationalCustody(i32 /*nation*/)
Account::BankVault(i32 /*group*/)       // demand deposits
Account::BankTerm(i32 /*group*/)        // time-deposit coins not out on loan
Account::BankFund(i32 /*group*/)        // the fund's coins
Account::BankGuarantee(i32 /*group*/)   // guarantee reserve
Account::PostalTransit(i32 /*group*/)   // money orders on their way
// all six: Sector::S12. KIND_POSTAL_BANK and KIND_TRADE_BANK groups: Sector::S12.

// agents/groups.rs
pub const KIND_POSTAL_BANK: u8 = 9; // 7과 8은 플랜 3이 썼다
pub const KIND_TRADE_BANK: u8 = 10;
pub fn is_bank(kind: u8) -> bool;

// agents/private_banks/lender.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LenderId(pub i32);            // >= 0: national bank of that nation; < 0: private bank, group = !id
impl LenderId {
    pub fn national(nation: i32) -> Self;
    pub fn bank(group: i32) -> Self;
    pub fn group(self) -> Option<i32>;
    pub fn nation(self, banks: &PrivateBanks) -> i32;
    pub fn capital_account(self) -> Account;   // BankReserve(nation) or Group(group)
}
```

설정 키(`fes-data` 기본값과 두 `config.csv` 파일에 둔다):

| 키 | 값 | 출처 |
|---|---|---|
| `bank.private_start_capital_permille` | 100 | 명세 5.2 |
| `bank.term_weeks` | 26,52,104 | 명세 T2 |
| `bank.term_safety_weeks` | -1 (= `bank.loan_grace_weeks` + 경매 주수) | 명세 T3 |
| `bank.min_capital_permille` | 100 | 명세 B1 |
| `bills.guarantee_fee_min_permille` / `_max_permille` | 10 / 50 | 명세 12, 인수 은행 |
| `bank.term_margin_permille` | 200 | [초안] |
| `bank.policy_loan_share_permille` | 500 | [초안] |
| `bank.invest_share_permille` | 20 | [초안] |
| `bank.liquidity_floor_permille` | 500 | [초안] |
| `bank.fund_fee_permille` | 10 | [초안] |
| `bank.dividend_permille` | 500 | [초안] |
| `bank.shares` | 10000 | 명세 O2 |
| `share.regroup_ratio` | 10 | 명세 O7a, O8, K6 |
| `facility.max_outside_permille` | 490 | 명세 K4; `facility.max_listed_shares`를 대체한다 |
| `share.buyback_cash_permille` | 2000 | [초안] |
| `share.buyback_permille` | 500 | [초안] |
| `bank.buyback_above_permille` | 1500 | [초안] |
| `bank.buyback_permille` | 200 | [초안] |
| `bank.resolution_weeks` | 13 | [초안] |
| `post.postage_per_1000_people` | 2 | [초안] |
| `post.postage_per_unit` | 1 | [초안] |
| `post.order_fee_permille` | 10 | [초안] |
| `bills.guarantee_required_face` | 1000 | [초안] |

---

### 작업 0: 기준을 확정하고 기준선을 기록한다

> **[사용자 12-14]** 패키지 A1. 작업 1과 함께 한다. 3·5단계는 `claude/plan4-prep`에 있다. 4단계는 보고서와 패키지 관문만 돌린다. 같은 커밋에서 돈 플랜 3의 최종 관문이 기준선 실패 목록이다.

**목표:** 이 계획이 출발하는 정확한 커밋과 그 시점의 경제와 테스트 묶음의 상태를 알아 두어, 이후의 모든 변경을 그 기준과 견주고 옛 실패를 새 실패로 세지 않게 한다. 기준 커밋, 기준선 실패 목록, 기준선 보고서가 기록되면 끝난다.

**파일:**
- 생성: `.superpowers/sdd/plan4a/baseline.md`
- 생성: `engine/fes-sim/tests/common/banks.rs`, `engine/fes-sim/examples/finance_report.rs`

**인터페이스:**
- 제공: `finance_report` 예제: `cargo run --release --example finance_report -- --data ../data/free --seeds 1,2,3 --years 30`은 시드마다 명세 8절의 열로 표 하나를 출력한다(대주별 대출, 정기예금과 펀드 잔액, 은행 자본, 재자본화, 시설 파산, 충족된 가계 소비, 부담 주체별 대손 처리). 아직 없는 열은 0을 출력한다.

- [ ] **1단계:** 플랜 3이 끝난 커밋을 기획자와 확인한다. 그 커밋에서 브랜치 `claude/plan4a-impl`(Codex가 만들면 `codex/`)을 만들고 `claude/plan4-prep`을 들여온다. `baseline.md` 맨 위에 커밋 id를 적는다.
- [ ] **2단계:** 명세 9절의 모든 `file:line`을 그 커밋에서 다시 확인하고, 고친 목록을 `baseline.md`에 적는다. 이 계획의 파일 지도에 적힌 이음새가 더는 없으면 멈추고 기획자에게 보고한다.
- [ ] **3단계**(`claude/plan4-prep`에서 끝남)**:** 기존 상태만으로 `finance_report.rs`를 쓴다(`NpcLoanTable`, `LoanTable`, `AssetMarkets.debt`, `FinanceState`, 파산 사건, 충족된 가계 소비).
- [ ] **4단계:** 이를 실행하고 전체 관문도 돌린다. 표 세 개와 관문 결과 줄을 `baseline.md`에 붙인다.
- [ ] **5단계**(`claude/plan4-prep`에서 끝남)**:** `examples/finance_report.rs`와 `tests/common/banks.rs`(문서 주석만 있는 빈 모듈)를 커밋한다.

### 작업 1: 지갑 분리

**목표:** 국가가 소유한 주화와 남을 위해 맡아 둔 주화를 갈라, 국립은행이 예금자의 돈을 쓰거나 빌려줄 수 없게 한다. 보관이 국가마다 별도 계정에 있고, 국가가 쓸 수 있는 돈이 지갑 잔액뿐이며, 플레이어가 회사를 세우기 전에는 국립은행에서 거절되면 끝난다.

명세: 5.1, F2, D1, D2, D5, O5, E1, E4.

**파일:**
- 수정: `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `agents/asset_markets.rs`, `agents/money_ledger.rs`, `agents/seeding.rs`, `commands/bank.rs`, `commands/support.rs`, `commands/trade.rs`, `agents/shorts.rs`, `agents/roads.rs`, 설정 파일. 2026-12-19에 찾은 것으로, 다음도 예금을 옮기거나 읽는다: `agents/bank_seizure.rs`, `agents/credit_system.rs`, `agents/production/upkeep.rs`, `agents/ventures.rs`, `agents/state_projects.rs`, `agents/balance_sheet.rs`, `agents/receipts/validation.rs`, `views/receipt.rs`, `commands/securities.rs`, `commands/reject.rs`, `stats/bond_evidence.rs`
- 테스트: `tests/private_banks_wallet.rs`, `tests/common/banks.rs`

**인터페이스:**
- 제공:
  - `Account::NationalCustody(nation)`; `BankState.player_deposit[nation]`은 청구권으로 남고, 이제 항상 보관 계정의 잔액과 같다.
  - `BankState::spendable(n) -> i64`는 `reserve[n]`을 반환한다(차감 없음).
  - `commands::support::player_has_company(world) -> bool`. 이미 있는 `commands::facility::player_company(groups)` 위에 만든다.
  - `tests/common/banks.rs`의 테스트 도우미: `assert_full_reserve(sim: &Simulation, what: &str)`(지금까지 존재하는 모든 보관 계정에 F2를 단언하며, 이후 작업이 확장한다), `found_player_company(sim: &mut Simulation)`, `player_at_branch(sim: &mut Simulation, nation: usize)`.
- 삭제: 예금 이자(`bank_system.rs`의 단계와 `bank.deposit_interest*` 사용), `BANK_RUN`(종류 1은 시작되지 않으며, `bank_run_drain`, `support.rs`의 인출 상한, `judge()`의 `finance.run_cover_permille`), `payable_deposit`.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn custody_coins_equal_deposit_every_turn()          // 104 turns with a deposit of 500: assert_full_reserve each turn
#[test] fn state_spending_cannot_touch_custody()             // wallet 0, custody 500: state wages paid == 0, custody still 500
#[test] fn withdrawal_never_refused_for_lack_of_bank_coins() // wallet drained to 0, deposit 500: BankTransfer{-500} succeeds
#[test] fn deposit_earns_nothing()                           // 52 turns: player_deposit unchanged
#[test] fn national_bank_refuses_player_without_company()    // BankTransfer / TakeLoan → Err(RejectCode::NeedsCompany)
#[test] fn national_bank_accepts_player_company()            // after found_player_company: BankTransfer{+500} ok
#[test] fn bank_run_never_starts()                           // finance.event_chance_permille 1000, 40 quarters: no event of kind 1
```

- [ ] **2단계:** `tests/main.rs`에 `mod private_banks_wallet;`을 넣고 `cargo test -p fes-sim --all-features --test integration private_banks_wallet::`을 실행한다. 일곱 개가 모두 실패한다.
- [ ] **3단계:** `Account`, `sector`, `node`, `balances`, `balance_mut`, 저장 태그, 검증에 계정 변형(태그 15)을 추가한다.
- [ ] **4단계:** 모든 예금 이동을 주화로 라우팅한다. 예금은 `Player → NationalCustody`, 인출과 예금으로 하는 구매는 `NationalCustody → Player/seller`, 예금으로 하는 분할 상환은 `NationalCustody → BankReserve`. 지금은 "지급준비금과 예금" 양쪽에 들어가는 입금(배당, 쿠폰, 임대료)은 `payer → NationalCustody`로 보낸다(민간은행으로의 라우팅은 작업 2에서 한다).
- [ ] **5단계:** `spendable`을 지갑 잔액으로 만들고 호출자를 고친다. `continent_money`와 `MoneyTotals`에 `NationalCustody`를 추가한다.
- [ ] **6단계:** 예금 이자와 뱅크런을 제거한다. `RejectCode::NeedsCompany`(`"needs_company"`, `commands/reject.rs`)를 추가하고, 국립 지점에서의 `BankTransfer`, `TakeLoan`, `RepayLoan`에 회사 검사를 넣는다.
- [ ] **7단계:** 이 변경으로 영향받는 바이트 고정 테스트를 고치고, 보고서에 목록을 적는다.
- [ ] **8단계:** 관문과 벤치를 돌린다. 기대: 일곱 개 테스트가 통과하고 `coin_conservation`과 `identity_tests`가 통과한다.
- [ ] **9단계:** 커밋한다.

### 작업 2: 민간은행의 등장 — 설립, 자본, 지점, 요구불예금

> **[사용자 12-14]** 패키지 A2는 작업 2와 3을 한 커밋으로 만들고, 실행 파일 6절의 뼈대로 끝낸다.

**목표:** 모든 국가에 경쟁하는 민간은행 둘을 두고, 플레이어에게 첫 주부터 주화를 맡길 안전한 곳을 준다. 국가마다 우편은행과 무역은행이 시작 자본과 모든 도시의 지점을 갖추고, 요구불예금을 언제든 넣고 전액 뺄 수 있으며 그 예금이 대출되지 않으면 끝난다.

명세: 5.2, D2–D5, N2(지점만), O2(시작 시 보유자).

**파일:**
- 생성: `agents/private_banks/{mod,deposits,system}.rs`, `commands/private_bank.rs`
- 수정: `agents/groups.rs`, `agents/ledger.rs`, `agents/seeding.rs`, `agents/mod.rs`, `agents/module.rs`, `stats/account.rs`(+ 저장, 검증), `agents/bond_desk.rs`, `agents/policy_system.rs`, `agents/credit_system.rs`, `agents/subsidies.rs`, `agents/state_projects.rs`, `agents/production/upkeep.rs`, `agents/asset_markets.rs`, `agents/ventures.rs`, `commands/player_command.rs`, `commands/trade.rs`, 설정 파일
- 테스트: `tests/private_banks_founding.rs`

**인터페이스:**
- 사용: 작업 1의 보관 라우팅과 도우미.
- 제공:

```rust
// mod.rs
pub struct PrivateBanks {            // component "agents.private_banks", version 1
    pub postal: Vec<i32>,            // per nation: group id
    pub trade: Vec<i32>,             // per nation: group id
    pub start_capital: Vec<i64>,     // per group id of a bank, else 0
    pub player_main_bank: Vec<i32>,  // per nation: group id, default postal
}
impl PrivateBanks {
    pub fn of_nation(&self, nation: i32) -> [i32; 2];           // [postal, trade]
    pub fn nation_of(&self, group: i32) -> i32;                 // -1 if not a bank
    pub fn has_branch(&self, world: &WorldState, group: i32, node: i32) -> bool; // NodeBanks::is_branch && node's nation == bank's nation
}
// deposits.rs
pub struct CustodyTable { holder: Vec<Account>, bank: Vec<i32>, amount: Vec<i64> }  // "agents.custody", version 1; demand deposits at private banks
pub fn deposit(world: &mut WorldState, holder: Account, bank: i32, amount: i64) -> i64;
pub fn withdraw(world: &mut WorldState, holder: Account, bank: i32, amount: i64) -> i64;
pub fn player_account_in(world: &WorldState, nation: i32) -> Account; // D4: NationalCustody, else BankVault(main bank), else Player
// commands
PlayerCommand::PrivateBankTransfer { bank: i32, amount: i64 }
PlayerCommand::SetMainBank { nation: i32, bank: i32 }
```

- 시드 배정: 대륙마다 `private_start_capital_permille × coin_supply`를 그 대륙의 은행들에 균등 분할한다. 무역은행의 자본과 우편은행 자본의 절반은 가계 몫에서 나오고, 우편은행 자본의 나머지 절반은 그 국가의 지갑 시드에서 나온다. 저널: `Genesis → Group(bank)`, `TransferKind::Seeding`.
- 은행 집단은 다음에서 제외한다: 시설 소유와 설립, 집단의 채권 매수 제안(`bond_desk.rs`), 운영 현금용 채권 발행과 주식 상장, 로비, 보조금, 국가 사업, 길드 가입. `group_start_cash`는 두 종류 모두 0을 반환한다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn each_nation_has_a_postal_and_a_trade_bank()
#[test] fn start_capital_matches_config_and_supply_is_unchanged()   // sum over continent == permille × supply (± remainder to the international reserve); assert_conserved at turn 0
#[test] fn postal_bank_capital_is_half_from_the_wallet()            // wallet seed == old seed − half the postal bank's capital
#[test] fn absorbed_world_branches_at_seats()
#[test] fn continent_without_nations_has_no_banks()
#[test] fn bank_groups_take_no_part_in_ordinary_group_rules()       // 104 turns: owns 0 facilities, issued 0 bonds, no lobby fee paid, no subsidy received
#[test] fn player_deposits_at_a_private_bank_from_the_start()       // no company: PrivateBankTransfer{+300} at a city branch ok; assert_full_reserve
#[test] fn private_bank_refused_in_a_village()
#[test] fn dividends_reach_the_main_bank_without_a_company()        // player share dividend lands in BankVault(main bank)
#[test] fn bank_capital_cannot_pay_from_the_vault()                 // capital 0, vault 300: a bank payment of 10 pays 0
```

- [ ] **2단계:** 실행한다. 모두 실패한다.
- [ ] **3단계:** 종류, `is_bank`, 부문 매핑, 제외 규칙을 추가한다.
- [ ] **4단계:** `Account::BankVault`(태그 16)와 나머지 변형 네 개(태그 17–20)를 지금 추가해, 저장 배치가 한 번만 바뀌게 한다.
- [ ] **5단계:** 설립과 시드 배정, `PrivateBanks`, `CustodyTable`, 명령 둘, `player_account_in`을 구현한다. 작업 1의 입금을 `player_account_in`으로 바꾼다.
- [ ] **6단계:** `assert_full_reserve`를 `BankVault`까지 확장한다. 새 계정을 모두 `continent_money`에 추가한다.
- [ ] **7단계:** 관문, 벤치, 바이트 고정 테스트 수정과 목록 작성. 커밋한다.

### 작업 3: 대주 — 누가, 어떤 금리로, 누구에게 빌려주는가

**목표:** 대출을 빌려줄 돈이 있는 쪽의 문제로 만든다. 대주마다 자기 자금과 자기 금리가 있어, 대주가 바닥나면 그곳의 신용이 조여진다. 모든 대출이 대주를 명시하고, 차입자는 돈이 있고 닿는 거리에 지점이 있는 가장 싼 대주에게서 빌리며, 정책 대출은 국고의 잉여만 쓰면 끝난다.

명세: 5.1(정책 대출), L1, L2(자본 부분), L5, L6, L7, E2, E3.

**파일:**
- 생성: `agents/private_banks/lender.rs`
- 수정: `agents/loans.rs`, `agents/banks.rs`(`LoanTable`), `agents/bank_npc.rs`, `agents/bank_system.rs`, `agents/bank_seizure.rs`, `agents/production/bankruptcy.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `commands/bank.rs`, `commands/player_command.rs`, `commands/facility.rs`, `stats/bond_evidence.rs`
- 테스트: `tests/private_banks_lending.rs`

**인터페이스:**
- 사용: `LenderId`, `PrivateBanks`.
- 제공:

```rust
pub fn lendable(world: &WorldState, lender: LenderId, last_instalment_week: Option<i32>) -> i64;
//   national: policy_loan_share × state_excess (never below 0)
//   private:  capital above the floor of Task 10 (until then: all capital) + eligible term money (Task 7; until then 0)
pub fn loan_rate(world: &WorldState, lender: LenderId) -> Fx;   // today's formula with ratio = lendable / (lendable + lent by this lender)
pub fn choose_lender(world: &WorldState, borrower_node: i32, amount: i64, last_instalment_week: Option<i32>, allow_national: bool) -> Option<LenderId>;
//   cheapest rate among lenders with lendable >= amount and a branch in the borrower's nation; tie: private before national, then lower id
pub struct Funding { pub from_capital: i64, pub from_term: i64 }
pub fn pay_out_loan(world: &mut WorldState, lender: LenderId, borrower: Account, amount: i64, last_instalment_week: Option<i32>) -> Funding;
pub fn take_repayment(world: &mut WorldState, lender: LenderId, payer: Account, amount: i64, funding: Funding, interest_part: i64) -> i64;
pub fn book_loss(world: &mut WorldState, lender: LenderId, amount: i64, funding: Funding);
PlayerCommand::TakeLoan { lender: i32 /*LenderId.0*/, amount: i64 }
PlayerCommand::RepayLoan { lender: i32, amount: i64 }
```

- `LoanTable.nation`과 `NpcLoanTable.nation`은 `lender: i32`(`LenderId`)가 되고, 두 표에 `capital_part: i64`를 추가한다(잔액의 나머지는 정기예금으로 조달한 몫이다). 표 버전은 하나씩 올린다.
- `allow_national`은 NPC 시설, NPC 상인 행, 회사를 가진 플레이어에게는 true이고, 개인으로서의 플레이어에게는 false이다.
- 한 국가의 신용경색은 그 국가의 대주 셋을 모두 막는다. 국가별 `FinanceRecord`는 세 대주의 합이며, 대주별 기록을 그 옆에 추가한다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn npc_borrows_from_the_cheapest_lender_with_money()
#[test] fn tie_goes_private_before_national_then_lower_id()
#[test] fn no_lender_has_money()                                    // no loan row, no negative balance, no error
#[test] fn policy_loan_stops_at_the_share_of_the_wallet_excess()    // excess 1000, share 500: lends 500, then 0
#[test] fn individual_player_cannot_take_a_policy_loan()            // Err(NeedsCompany); a private bank loan succeeds
#[test] fn loan_coins_leave_the_lenders_capital()                   // Group(bank).cash down by the amount, borrower up by it
#[test] fn write_off_reduces_the_lenders_book_capital_not_coins()   // assert_conserved; accrual names Group(bank)
#[test] fn split_interest_remainder()                               // interest 1, funding 1:1 → the capital side gets it
#[test] fn crunch_blocks_all_three_lenders()
```

- [ ] **2단계:** 실행한다. 모두 실패한다.
- [ ] **3단계:** `lender.rs`를 구현한다. 두 대출 표를 바꾼다. `lend_to_npcs`, 상환 처리, 압류 대금, 경매 잉여, 시설 매각 상환, 플레이어 명령을 이를 거치게 한다.
- [ ] **4단계:** `finance_system.rs`에 대주별 금리와 기록을 넣는다.
- [ ] **5단계:** 관문, 벤치, 보고서(기준선 옆에 `finance_report`를 포함한다). 커밋한다.

### 작업 4: 증거금 대출, 어음 할인, 가격 보험이 민간은행으로 옮겨간다

> **[사용자 12-14]** 두 패키지로 나눈다. 어음과 가격 보전은 작업 5, 6과 함께 패키지 A3으로, 신용 거래는 작업 7, 8, 9와 함께 패키지 A4로 간다.

**목표:** 국가 지갑이 상업은행처럼 움직이는 일을 멈춘다. 가계 증거금 대출, 어음 할인, 가격 보험을 민간은행이 자기 자본으로 하고 국립은행은 어느 것도 하지 않으면 끝난다.

명세: L3, L4, C1, 5.1("포기한다"). 분할 가능: 증거금 대출(Codex)과 어음 및 가격 보험(Claude). 공유 파일 `lender.rs`는 통합자의 몫이다.

**파일:**
- 수정: `agents/asset_markets.rs`, `agents/credit_system.rs`, `agents/credit/secured.rs`, `agents/merchants/job_sales.rs`, `agents/merchants/system.rs`, `agents/finance_system.rs`
- 테스트: `tests/private_banks_products.rs`

**인터페이스:**
- 사용: `lendable`, `pay_out_loan`, `take_repayment`, `book_loss`, `PrivateBanks::of_nation`.
- 제공:
  - `AssetMarkets.debt_by_bank: Vec<[i64; 2]>`(시장마다, 우편은행과 무역은행). `debt[m]`은 그 합으로 남는다. 새 세계에서는 옛 국가 부채가 0이다.
  - `SecuredBill.lender`는 `Account::Group(bank)`일 수 있다. `lendable_bill_coins(world, lender: LenderId) -> i64`.
  - `cover_seller(world: &WorldState, home_nation: i32, premium_room: i64) -> Option<i32>`(은행 집단).

- 증거금 인출: 각 은행은 자본만으로 빌려준다(`last_instalment_week = None`은 정기예금 재원을 선택하지 않는다. `i32::MAX` 같은 주 번호 표식은 쓰지 않는다). 빌려줄 수 있는 자본에 비례한다. 상환과 대손 처리는 `debt_by_bank`로 나눈다.
- 가격 보험: 은행별 주간 한도 = `hedge_bank_share × Group(bank).cash`.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn margin_credit_comes_from_bank_capital_only()      // wallet unchanged by a draw; BankTerm unchanged
#[test] fn margin_debt_is_split_by_what_each_bank_lent()
#[test] fn margin_write_off_hits_each_bank_by_its_share()
#[test] fn national_wallet_discounts_no_bill()                // 104 turns: no SecuredBill with a BankReserve lender
#[test] fn bill_advance_leaves_the_banks_capital()
#[test] fn cover_premium_and_claim_use_bank_capital()         // BankReserve untouched by Premium/Claim
#[test] fn merchant_takes_cover_from_the_bank_with_room()
```

- [ ] **2단계:** 실행한다. 모두 실패한다. **3단계:** 구현한다. **4단계:** 관문, 벤치, 보고서. 커밋한다.

### 작업 5: 우편망

**목표:** 우편은행에 자신이 서비스하는 영토와 사람을 따라가는 수입을 주고, 모두에게 주화를 들고 다니지 않고 옮길 방법을 준다. 우편 요금이 매주 우편은행에 들어가고, 우편환이 지급될 때까지 전액 묶여 있으며, 어음을 우체국에서 추심할 수 있으면 끝난다.

명세: 6.12 N1–N5.

**파일:**
- 생성: `agents/private_banks/postal.rs`
- 수정: `agents/private_banks/system.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `agents/credit/secured.rs`
- 테스트: `tests/private_banks_postal.rs`

**인터페이스:**
- 제공:

```rust
pub fn has_post_office(world: &WorldState, node: i32) -> bool;   // population > 0 and inside a nation
pub fn collect_postage(world: &mut WorldState);                   // weekly: households per 1000 people, groups per facility or merchant row → Group(postal bank), TransferKind::Fee
pub struct MoneyOrders { from: Vec<Account>, to_node: Vec<i32>, amount: Vec<i64>, due_turn: Vec<i32> }  // "agents.money_orders", version 1
pub fn send_order(world: &mut WorldState, payer: Account, from_node: i32, to_node: i32, amount: i64) -> Result<(), OrderError>;
//   same nation only; fee = amount × order_fee_permille / 1000 → Group(postal); amount → PostalTransit(postal); paid out next turn at to_node
PlayerCommand::SendMoneyOrder { to_node: i32, amount: i64 }       // the player collects it when at to_node
SecuredBill.payable_at: i32                                       // node of a post office, or -1
```

- `payable_at >= 0`인 어음은 만기일에 우편은행이 수금한다. 발행자 → 소지자로 액면이 가고, 발행자가 우편은행에 우편환 수수료를 낸다. 이는 아무것도 보증하지 않는다. 발행자가 지급하지 못한 것은 지급되지 않는다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn village_has_a_post_office_but_no_bank_branch()
#[test] fn postage_follows_population()                       // two nations, populations 2:1 → postage 2:1 (± 1)
#[test] fn postage_is_capped_by_what_the_payer_holds()
#[test] fn money_order_holds_the_coins_in_full()              // between send and payout: PostalTransit == sum of open orders; assert_full_reserve
#[test] fn money_order_across_nations_is_refused()
#[test] fn order_fee_is_income_of_the_postal_bank()
#[test] fn bill_payable_at_the_post_is_collected_not_guaranteed()
```

- [ ] **2단계:** 실행한다. 모두 실패한다. **3단계:** 구현한다. `assert_full_reserve`를 `PostalTransit`까지 확장한다. **4단계:** 관문, 벤치, 보고서. 커밋한다.

### 작업 6: 무역은행의 어음 보증

**목표:** 화폐를 만들어 내지 않고 큰 어음이 무역은행의 이름으로 유통되게 한다. 모든 보증은 주화 한 닢까지 뒷받침된다. 보증 준비금이 매 턴 보증된 액면을 덮고, 부도난 어음을 은행이 만기일에 그 준비금에서 갚고 채권을 넘겨받으면 끝난다.

명세: 6.13 G1–G7.

**파일:**
- 생성: `agents/private_banks/guarantee.rs`
- 수정: `agents/credit/secured.rs`, `agents/credit_system.rs`, `agents/private_banks/lender.rs`
- 테스트: `tests/private_banks_guarantee.rs`

**인터페이스:**
- 제공:

```rust
SecuredBill.guarantor: i32                                         // trade bank group, or -1
pub fn guarantee_fee(world: &WorldState, issuer: Account, face: i64) -> i64;
//   permille = min + (max − min) × defaults_of_issuer.min(4) / 4, minus (max − min)/2 when collateral cover >= 2 × face; never below min
pub fn guarantee(world: &mut WorldState, bank: i32, bill: usize) -> bool;  // false when free capital < face; moves face Group(bank) → BankGuarantee(bank); fee issuer → Group(bank), TransferKind::Fee
pub fn settle_guarantee(world: &mut WorldState, bill: usize, paid_by_issuer: i64);
//   releases paid_by_issuer back to capital; pays the holder the unpaid rest from BankGuarantee; the bank becomes the creditor of the rest with the bill's recourse and collateral
```

- `issue_bill`은 액면이 `bills.guarantee_required_face`를 넘는데 보증인이 없는 어음을 거부한다. 보증된 어음은 할인 때 차입자의 담보 검사를 건너뛴다.
- 무역은행의 `lendable`은 `BankGuarantee`를 절대 포함하지 않는다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn guarantee_moves_the_full_face_into_the_reserve()
#[test] fn reserve_is_never_below_guaranteed_face()                       // 104 turns, every turn
#[test] fn guarantee_refused_when_free_capital_is_short()
#[test] fn large_bill_needs_a_guarantee()                                 // face 1001 without guarantor: refused; face 1000: issued
#[test] fn fee_rises_with_past_defaults_and_falls_with_collateral()       // 0 defaults, cover ≥ 2×: 10‰; 4 defaults, no cover: 50‰
#[test] fn paid_bill_returns_the_reserve_to_capital()
#[test] fn holder_paid_when_issuer_bankrupt_and_bank_under_floor()
#[test] fn bank_takes_over_the_claim_with_recourse()
#[test] fn postal_bank_never_guarantees()
```

- [ ] **2단계:** 실행한다. 모두 실패한다. **3단계:** 구현한다. `assert_full_reserve`에 준비금 검사를 추가한다. **4단계:** 관문, 벤치, 보고서. 커밋한다.

### 작업 7: 만기 맞춤 정기예금

**목표:** 주화를 두 번 빌려주거나 일찍 갚겠다고 약속하는 일 없이 저축자가 대출을 대게 한다. 대출이 자기보다 늦게 만기가 오는 예금만 쓰고, 손실은 그 묶음의 예금자가 비례해 지며, 이자는 대출이 낸 돈에서 은행의 마진을 뺀 것이고, 어떤 예금도 만기 전에 나가지 않으면 끝난다.

명세: T1–T9, L2(정기예금 부분), L4.

**파일:**
- 생성: `agents/private_banks/term.rs`
- 수정: `agents/private_banks/{lender,system}.rs`, `agents/bond_desk.rs`, `commands/private_bank.rs`, `commands/player_command.rs`
- 테스트: `tests/private_banks_term.rs`

**인터페이스:**
- 제공:

```rust
pub struct TermBuckets { bank: Vec<i32>, matures: Vec<i32>, idle: Vec<i64>, lent: Vec<i64>, interest: Vec<i64>, open_claims: Vec<i32> }  // "agents.term_buckets", v1
pub struct TermDeposits { bucket: Vec<i32>, holder: Vec<Account>, principal: Vec<i64> }                                                  // "agents.term_deposits", v1
pub fn open_deposit(world: &mut WorldState, holder: Account, bank: i32, term_weeks: i32, amount: i64) -> i64;
pub fn eligible(world: &WorldState, bank: i32, last_instalment_week: Option<i32>) -> i64;   // None → 0 (capital only); Some(w) → Σ idle of buckets with matures >= w.saturating_add(safety)
pub fn draw(world: &mut WorldState, bank: i32, last_instalment_week: Option<i32>, amount: i64) -> Vec<(i32 /*bucket*/, i64)>;  // earliest eligible bucket first
pub fn repay(world: &mut WorldState, bucket: i32, principal: i64, interest: i64);   // margin share of interest → Group(bank)
pub fn lose(world: &mut WorldState, bucket: i32, amount: i64);                      // pro rata over the bucket's deposits; remainder to the largest holder, lowest row on a tie
pub fn mature(world: &mut WorldState, turn: i32);                                   // pays idle + interest pro rata; a bucket with open_claims > 0 stays for those claims only
pub fn advertised_rate(world: &WorldState, bank: i32, term_weeks: i32) -> Fx;       // loan_rate × (1 − margin) × average lent share of that term over the last 13 weeks; 1.0 share with no history
PlayerCommand::OpenTermDeposit { bank: i32, term_weeks: i32, amount: i64 }
```

- `assert_full_reserve`에 추가되는 불변식: `BankTerm(bank)` 잔액 == 그 은행 만기 묶음들의 Σ(`idle` + `interest`), 그리고 한 만기 묶음의 예금들의 Σ 원금 == 그 묶음의 `idle + lent`.
- 각 대출 행은 어느 만기 묶음들이 얼마씩 재원을 댔는지 기록한다(작은 보조 표 `TermFunding { loan_kind: u8, loan_row: i32, bucket: i32, amount: i64 }`). 그래야 상환과 손실이 올바른 묶음으로 돌아간다.
- NPC 예금자는 매주 다음과 같이 한다. 집단은 자기 채권 제안의 규칙을 따르고, 가계 노드는 놀고 있는 돈으로 한다. 각자 52주 만기에서 `advertised_rate`가 더 높은 은행을 고르며, 같으면 낮은 id다.
- 중도 인출은 없다. 이를 위한 명령도 함수도 없다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn loan_uses_only_buckets_that_mature_after_it_ends()       // bucket matures week 30, loan ends week 26, safety 6 → not eligible; matures week 32 → eligible
#[test] fn margin_draw_never_uses_term_money()                       // 정기예금이 놀고 자본이 0: 증거금 인출은 아무것도 받지 못한다; eligible(bank, None) == 0
#[test] fn earliest_eligible_bucket_is_drawn_first()
#[test] fn repaid_coins_can_be_lent_again_within_the_window()
#[test] fn maturity_pays_everything_due_on_the_date()               // all loans repaid: depositors get principal + interest − margin on the maturity turn
#[test] fn depositors_bear_the_loss_pro_rata()                      // principals 600 and 400, loss 100 → 540 and 360
#[test] fn term_loss_remainder_goes_to_largest_holder()             // principals 3,2,2, loss 1 → 2,2,2 ... and loss 7 over 3,2,2 → 0,0,0
#[test] fn unresolved_loan_keeps_the_bucket_open_for_that_claim_only()
#[test] fn bank_never_owes_more_than_the_coins_received()           // 30 years, 3 seeds: assert_full_reserve each turn   // [사용자 12-14] 따로 만들지 않는다. 장기 테스트 파일의 단언으로 넣는다(실행 파일 3절)
#[test] fn there_is_no_early_withdrawal()                           // no PlayerCommand variant withdraws a term deposit
#[test] fn households_and_groups_pick_the_higher_advertised_rate()
```

- [ ] **2단계:** 실행한다. 모두 실패한다. **3단계:** `term.rs`를 구현한다. `lendable`, `pay_out_loan`, `take_repayment`, `book_loss`가 이를 쓰게 한다(정기예금 재원 먼저, 그다음 자본, L2). **4단계:** 관문, 벤치, 보고서. 커밋한다.

### 작업 8: 은행의 자체 투자

**목표:** 예금자의 주화나 지급 능력을 건드리지 않고, 은행이 자기 자본의 일부로 수익을 올리게 한다. 유동성 하한을 넘는 자본만 투자하고, 우편은행이 자기 국가의 국채를 먼저 사면 끝난다.

명세: I1–I3, I2a, N6.

**파일:**
- 생성: `agents/private_banks/invest.rs`
- 수정: `agents/bond_desk.rs`, `agents/asset_prices.rs`, `agents/production/upkeep.rs`, `agents/credit_system.rs`
- 테스트: `tests/private_banks_invest.rs`

**인터페이스:**
- 제공:

```rust
pub fn weekly_offer(world: &WorldState, bank: i32) -> i64;   // invest_share × max(cash − liquidity_floor × start_capital, 0)
pub fn sell_for_liquidity(world: &mut WorldState, bank: i32); // only when cash < floor: bonds by the path of the player's SellBond, shares by the path of sell_shares_above
```

- 은행의 제안은 집단 보유자(`!group`)로서 `BondOffers`에 들어간다. 은행이 사는 주식은 `holder = group`인 `ShareTable` 행이다(그런 행의 첫 기록자). 우편은행의 제안은 다른 무엇보다 먼저 자기 국가의 국채에 배정된다.
- 은행의 제안은 자기 채권이나 주식 발행, 또는 다른 은행의 주식과 만나지 않는다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn bank_invests_only_capital_above_the_floor()
#[test] fn customer_accounts_are_never_invested()             // BankVault, BankTerm, BankFund, BankGuarantee unchanged by the invest step
#[test] fn coupons_and_dividends_reach_the_banks_capital()
#[test] fn postal_bank_buys_state_bonds_first()
#[test] fn bank_sells_only_under_the_liquidity_floor()
```

- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

### 작업 9: 공모펀드

> **[사용자 12-14]** 명세 P3b: 새 주식은 펀드가 인수한다. 펀드의 주식은 보유자가 `fund_holder(bank)`인 `ShareTable` 행이다. `households_holder(nation)` 옆에 새로 두는 보유자 id다. 펀드가 가진 은행 주식은 같은 보유자의 `BankShareTable` 행이고, 무역 회사 주식은 `FundVentureShares { fund, venture, shares }`("agents.fund_venture_shares", v1)의 행이다. 무역 회사의 `household_shares`는 발행 주식에서 플레이어와 펀드의 몫을 뺀 것이다. `unit_value`는 셋을 모두 센다(무역 회사 주식은 `venture_price`로). 이들에 대한 배당, 분배금, 잔여금은 `BankFund`로 간다. 작업 10과 10A는 이 행에 발행한다.

**목표:** 가계 투자자를 펀드로 모아, 저축이 하나의 창구를 거쳐 주식과 채권에 닿고 위험은 보유자가 지게 한다. 가계의 새 매수가 펀드를 거치고, 좌의 가치가 펀드 자산을 발행 좌수로 나눈 값이며, 환매는 들어온 만큼만 지급하고, 은행은 수수료만 벌면 끝난다.

명세: P1–P6, P3a.

**파일:**
- 생성: `agents/private_banks/fund.rs`
- 수정: `agents/bond_desk.rs`, `agents/asset_prices.rs`, `agents/asset_markets.rs`, `commands/private_bank.rs`, `commands/player_command.rs`
- 테스트: `tests/private_banks_fund.rs`

**인터페이스:**
- 제공:

```rust
pub struct FundTable { bank: Vec<i32>, units: Vec<i64>, value_last_year: Vec<Fx> }             // "agents.funds", v1; one row per bank
pub struct FundUnits { fund: Vec<i32>, holder: Vec<Account>, units: Vec<i64> }                 // "agents.fund_units", v1; households per node
pub fn unit_value(world: &WorldState, fund: usize) -> Fx;   // (BankFund coins + bonds at remaining face + shares at share_price × exchange premium) / units; 1.0 when units == 0
pub fn subscribe(world: &mut WorldState, fund: usize, holder: Account, coins: i64) -> i64;
pub fn redeem(world: &mut WorldState, fund: usize, holder: Account, units: i64) -> i64;        // pays at most the fund's coins this week, after selling by the I2a paths
PlayerCommand::BuyFundUnits { bank: i32, coins: i64 }
PlayerCommand::RedeemFundUnits { bank: i32, units: i64 }
```

- 좌당 가치는 그 주의 청약과 환매 전에 주 1회 구한다.
- 가계의 주간 증권 매수(`take_for_security`, `raise`)는 방향이 바뀐다. 노드의 제안은 펀드에 청약하고, 이후 펀드가 제안을 낸다. 가계는 수수료가 낮은 펀드를 고르고, 같으면 `unit_value / value_last_year`가 높은 펀드를 고르며, 그래도 같으면 낮은 id다. 가계가 이미 직접 가진 채권과 주식은 건드리지 않는다.
- 가계 노드는 현금이 `bond_keep_weeks × desired` 아래일 때 `min(units, shortfall / unit_value)`를 환매한다.
- 수수료: 매주 펀드 가치 × `fund_fee_permille` / (1000 × 52), 내림(`fund_fee_permille / 52`를 먼저 계산하면 0이므로 그렇게 하지 않는다), `BankFund → Group(bank)`, `TransferKind::Fee`, 펀드가 가진 주화로 상한을 둔다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn households_buy_no_security_directly_after_4a()     // 104 turns: no new BondTable row with a household holder, no growth of households' ShareTable rows but by an I2a sale or a short sale to them; a paid issue adds rows to the funds only
#[test] fn existing_direct_holdings_stay()
#[test] fn units_are_bought_at_the_value_before_the_weeks_trades()
#[test] fn redemption_pays_only_coins_the_fund_has()          // fund coins 10, redemption worth 50 → pays 10, 40 worth of units remain
#[test] fn the_bank_takes_only_the_fee()                      // Group(bank) gains == fee; nothing else leaves BankFund to the bank
#[test] fn fund_coins_are_counted_in_conservation()
#[test] fn households_pick_the_cheaper_then_the_faster_growing_fund()
```

- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

### 작업 10: 주식, 배당, 지배, 재자본화

> **[사용자 12-14]** 패키지 A5는 작업 10과 10A를 한 커밋으로 만든다. 패키지 A4 뒤에 한다. 새 주식은 펀드가 인수한다(명세 P3b).

> **[빌더, 플래너 12-20 승인]** 은행의 휴면은 주간 집계부터 따른다: 집계로 하한 밑이 된 주의 다음 주부터 쉰다(`weeks_under` > 0). 휴면의 금리 가산은 곱한다: 금리 × (1000 + 가산) / 1000. `SetBankPolicy`와 `TakeUpRight`는 지점을 묻지 않는다: 플레이어는 어디서나 낼 수 있다.

**목표:** 은행을 플레이어가 소유하고, 그로부터 이익을 얻고, 조종할 수 있는 것으로 만들며, 자본 하한 아래로 떨어진 은행의 처리를 정한다. 주식이 그 국가의 가계와 거래되고, 배당이 주식 수대로 지급되며, 발행 주식 수의 절반을 넘게 가진 보유자가 한도 안에서 정책을 정하고(우편은행에서는 제외), 주식 수는 유상증자, 무상증자, 주식 병합, 소각으로만 바뀌며 각각 자기 사건을 내고, 하한 아래의 은행이 명세 6.9의 규칙대로 처리되면 끝난다.

명세: O1–O9, 5.2(보유자, 장부 자본), B1, B2, N7, N8, G7.

**파일:**
- 생성: `agents/private_banks/{shares,resolution}.rs`, `agents/share_capital.rs`
- 수정: `agents/private_banks/{mod,lender,system}.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `event_record.rs`
- 테스트: `tests/private_banks_ownership.rs`

**인터페이스:**
- 제공:

```rust
// PrivateBanks gains: pub shares_outstanding: Vec<i64>   // 은행의 집단 번호마다, 그 밖은 0; 설립 때 `bank.shares`
pub const HOLDER_TREASURY: i32 = i32::MIN + 1;
pub struct BankShareTable { bank: Vec<i32>, holder: Vec<i32>, count: Vec<i64> }   // holders: PLAYER_HOLDER, households_holder(nation), fund_holder(bank), HOLDER_TREASURY; "agents.bank_shares", v1
pub fn book_capital(world: &WorldState, bank: i32) -> i64;
//   cash + BankGuarantee + capital_part of loans, bills and margin debt + bonds at remaining face + shares at share_price (no premium)
pub fn fundamental_price(world: &WorldState, bank: i32) -> Fx;   // max(book_capital, 0) / shares_outstanding
pub fn share_price(world: &WorldState, bank: i32) -> Fx;         // fundamental_price × 그 국가 주식 거래소의 프리미엄; 거래의 코인은 수 × 가격이며 플레이어에게 불리하게 반올림한다
pub fn pay_dividends(world: &mut WorldState, turn: i32);      // quarter end: dividend_share × max(book_capital − book_capital at the last quarter end + dividends paid, 0), capped by cash above the liquidity floor
pub struct BankPolicy { pub term_margin_permille: i32, pub loan_rate_offset_permille: i32, pub dividend_permille: i32, pub invest_share_permille: i32 }
pub fn controller_is_player(world: &WorldState, bank: i32) -> bool;   // 플레이어가 shares_outstanding의 절반을 넘게 가진다
pub fn under_floor(world: &WorldState, bank: i32) -> bool;            // book_capital < start_capital × min_capital_permille / 1000
pub fn issue_shares(world: &mut WorldState, bank: i32, count: i64, price: Fx) -> i64;   // O7 유상증자: 가계에(우편은행: 절반은 국고에), 그들의 돈이 닿는 만큼; 배정된 주식 수를 돌려준다
pub fn bonus_issue_shares(world: &mut WorldState, bank: i32, ratio: i64);               // O7a: 모든 보유량 × ratio, 코인은 움직이지 않는다
pub fn consolidate_shares(world: &mut WorldState, bank: i32, ratio: i64);               // O8: 나머지는 fundamental_price로 코인 지급
pub fn cancel_shares(world: &mut WorldState, bank: i32, holder: i32, count: i64);       // O9
pub fn buy_back(world: &mut WorldState, turn: i32);                                     // O9, 분기 말 pay_dividends 뒤; 무역은행만
pub fn recapitalise(world: &mut WorldState, bank: i32);                                 // B2: 필요하면 병합 뒤 증자; 또는 전량 소각 뒤 새 증자
// agents/share_capital.rs, 이 작업에서 새로 만든다(작업 10A가 여기에 더한다):
pub enum ShareIssuer { Bank(i32), Facility(i32), Venture(i32) }
#[repr(u8)] pub enum ShareChange { PaidIssue = 1, BonusIssue = 2, Consolidation = 3, BuyBack = 4, WriteOff = 5 }
pub struct ShareCountChanged { pub issuer_kind: u8, pub issuer: i32, pub change: u8, pub count: i64, pub player_coins: i64, pub turn: i32 }
//   issuer_kind 0 은행, 1 시설, 2 무역 회사; count는 더해진 주식 수이며 줄면 음수; player_coins는 그 변경이 플레이어에게 지급한 코인이며 플레이어가 냈으면 음수; SimEventRecord::ShareCountChanged로 전달된다
PlayerCommand::BuyBankShare { bank: i32, count: i64 }
PlayerCommand::SellBankShare { bank: i32, count: i64 }
PlayerCommand::SetBankPolicy { bank: i32, policy: BankPolicy }
```

- 정책 한도(천분율): 마진 0–500, 금리 오프셋 −200~+200, 배당 0–1000, 투자 비율 0–100. 이 범위 밖이면 명령은 거부된다.
- 거래는 그 은행의 지점에서 그 국가의 가계와 한다. 매수는 가계가 가진 주식 한도 안에서만 되고, 매도는 그 주에 가계의 놀고 있는 돈이 닿는 만큼만 체결되며 나머지는 거부된다. 플레이어의 우편은행 보유는 발행 주식 수의 절반으로 제한된다. 우편은행에 대한 `SetBankPolicy`는 거부된다.
- 국고 배당은 `BankReserve(nation)`으로 간다.
- 하한 아래의 은행은 신규 대출, 증거금 인출, 어음 선대, 보증, 보험 판매, 투자를 하지 않는다. 연속 `resolution_weeks`주 동안 하한 아래이면 `recapitalise`가 돈다. 장부 자본이 0보다 크면: `fundamental_price`가 `start_capital / bank.shares`의 10분의 1 미만일 때 `share.regroup_ratio`로 병합하고, 그다음 `fundamental_price`로 장부 자본이 `start_capital`로 돌아가는 만큼의 주식을 증자한다. 장부 자본이 0 이하이면: 모든 주식을 대가 없이 소각하고 `start_capital`을 받고 새 주식 `bank.shares`를 증자한다. 무역은행의 새 주식은 가계가 가져가며, 가계의 놀고 있는 돈이 닿는 만큼 지급한다. 우편은행의 새 주식은 절반은 국고(지갑 초과분에서 지급)가, 절반은 가계가 가져간다. 카운터는 다시 시작한다.
- 항등식: `tests/common`의 `assert_shares_identity`가 매 턴 검증한다. 은행마다 `BankShareTable`의 보유량 합이 `shares_outstanding`과 같다.
- 주간 은행 단계에서 `fundamental_price`가 `share.regroup_ratio` × `start_capital / bank.shares` 이상인 은행은 무상증자를 한다.
- `SimEventRecord`에 변형이 하나 늘어나므로 `web/src/sim/types.ts`와 그 기준 기록도 함께 바뀐다(작업 11의 주석 참조).
- `lendable`은 이제 작업 3의 주석대로 민간은행에서 유동성 하한을 뺀다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn book_capital_ignores_the_exchange_premium()
#[test] fn player_controls_the_trade_bank_with_more_than_half()                 // 10,000 중 5,000은 아니고 5,001은 그렇다
#[test] fn player_cannot_hold_more_than_half_of_the_postal_shares()
#[test] fn policy_outside_bounds_is_refused()
#[test] fn sale_is_filled_only_by_households_idle_money()                       // the player's sale at a branch; a paid issue of the bank is filled by the funds (spec P3b)
#[test] fn treasury_dividend_goes_to_the_wallet()
#[test] fn dividend_never_takes_cash_under_the_liquidity_floor()
#[test] fn bank_under_floor_stops_new_business_but_serves_customers()   // withdraw, maturity payout and redemption still work
#[test] fn recapitalisation_keeps_customer_accounts()                   // vault, term deposits, fund units unchanged
#[test] fn postal_recapitalisation_is_paid_half_by_the_wallet()
#[test] fn one_share_costs_about_a_ten_thousandth_of_the_capital()
#[test] fn issue_dilutes_but_keeps_the_players_shares()                // 이전 10,000 중 1,200; 2,000 증자 뒤에도 1,200이며 12,000 중 (작업 10A가 인수권을 더하고 이 테스트를 고친다)
#[test] fn consolidation_moves_no_share_of_the_bank()                  // 1,205주가 비율 10에서 120주가 되고, 옛 5주는 코인으로 지급
#[test] fn consolidation_comes_before_an_issue_when_the_price_is_low()
#[test] fn buy_back_cancels_household_shares_and_raises_the_players_part()
#[test] fn postal_bank_never_buys_back()
#[test] fn write_off_cancels_every_share_when_the_capital_is_gone()
#[test] fn bonus_issue_multiplies_every_holding_and_moves_no_coin()     // 10,000 중 1,200이 100,000 중 12,000이 되고 주가는 10분의 1
#[test] fn each_change_of_the_share_count_emits_its_own_event()
```

- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

### 작업 10A: 시설과 무역 회사의 주식 수

> **[사용자 12-14]** 명세 P3b: 모든 유상증자(`paid_issue_facility`, `paid_issue_venture`, 작업 10의 `issue_shares`. 집단에 가는 `refill_as_paid_issue`는 제외)와 소멸한 인수권은 펀드에 판다. 코인이 많은 펀드가 먼저이고 각 펀드는 `BankFund`만큼 산다. 주식은 그 펀드의 행(작업 9)으로 간다. 증자로 `households_holder(nation)`에 더해지는 것은 없다. 이 작업에서 새 주식이 "가계에" 간다고 적은 곳은 펀드로 읽는다.

> **[빌더, 플래너 12-20 승인]** 주주의 가치가 0 이하인 동안에는 무상증자도 주식 병합도 하지 않는다: 시설은 `asking_price`에서 `facility_debt`를 뺀 값, 벤처는 현금, 지분, `venture_value_years`년의 이익이다. `TakeUpRight`는 지점을 묻지 않는다.

**목표:** 일반 회사에 은행과 같은 주식 자본 규칙을 주어, 자금 조달, 주식 분할, 주식 축소가 보유자에게 서로 다른 효과를 내는 별개의 사건이 되게 한다. 시설의 운전 자금 공모와 무역 회사의 자본 조달이 그 가격에 새 주식을 만들고, 무상증자와 주식 병합이 모든 보유자의 지분율을 지키며, 시설이 자사주를 사서 소각하고, 파산으로 잃은 시설은 잔여금을 지급하고 모든 주식을 소각하며 공매도자의 이익이 보유자의 손실 옆에 기록되고, 공시 재무제표가 모든 변경을 싣고, 매 턴 보유 주식의 합이 발행 주식 수와 같으면 끝난다.

명세: 6.14(K1–K11), O7a, O8, L7.

**파일:**
- 수정: `agents/share_capital.rs`, `agents/securities.rs`, `agents/asset_prices.rs`, `agents/credit_system.rs`, `agents/asset_markets.rs`, `agents/ventures.rs`, `agents/production/upkeep.rs`, `agents/production/bankruptcy.rs`, `agents/bank_system.rs`, `agents/shorts.rs`, `stats/disclosure.rs`, `views/publications.rs`, `commands/securities.rs`, `views.rs`, `lib.rs`, `fes-data`의 설정 구조체, `tests/web_fixtures.rs`, `web/src/sim/types.ts`
- 테스트: `tests/share_capital.rs`

**인터페이스:**
- 사용: `ShareIssuer`, `ShareChange`, `ShareCountChanged`(작업 10); 지금의 `list_shares`, `share_fundamental`, `share_price`, `venture_fundamental`, `venture_price`, `household_shares`, `take_from_households`, `ShareTable`, `ShortTable`, `VentureTable`.
- 제공:

```rust
pub struct ShareCapital {                      // "agents.share_capital", v1
    pub facility_shares: Vec<i32>,             // 발행 주식 수; 시작과 설립 때 facility.shares
    pub facility_reference: Vec<i64>,          // K3
    pub facility_change: Vec<(u8, i32)>,       // 가장 최근의 ShareChange(0은 없음)와 그 턴
    pub venture_shares: Vec<i32>,              // 시작 때 venture.shares
    pub venture_change: Vec<(u8, i32)>,
}
pub fn outstanding(world: &WorldState, issuer: ShareIssuer) -> i64;
pub fn paid_issue_facility(world: &mut WorldState, offers: &mut BondOffers, r: Refs, turn: i32, f: usize, nation: i32, payment: (Account, i64)) -> i64;
//   K4: credit_system.rs가 list_shares 대신 부른다; 조달한 코인을 돌려준다
pub fn paid_issue_venture(world: &mut WorldState, offers: &mut BondOffers, config: &SimulationConfig, turn: i32, v: usize, want: i64) -> i64;
//   K5: Voyages::fit_out이 take_from_households 대신 부른다
pub fn bonus_issue(world: &mut WorldState, issuer: ShareIssuer, ratio: i32);          // K6
pub fn consolidate(world: &mut WorldState, issuer: ShareIssuer, ratio: i32) -> bool;  // K6: 나머지를 지급할 수 없으면 false이며 아무것도 바뀌지 않는다
pub fn regroup_due(world: &mut WorldState, r: Refs, turn: i32);                       // 매주, 그리고 그 회사의 유상증자 전에
pub fn buy_back_facilities(world: &mut WorldState, offers: &mut BondOffers, r: Refs, turn: i32);   // K8, 분기 말
pub fn working_cash_need(world: &WorldState, r: Refs, f: usize) -> i64;               // 시설이 내놓기 전에 credit_system.rs가 그 시설의 현금과 견주는 수치
// HoldingView gains: pub outstanding: i64, pub change: u8   // 올해의 ShareChange, 없으면 0
pub struct ShareChangeRecord {                 // 변경마다 하나, 공시 재무제표를 보관하는 동안 보관한다
    pub issuer_kind: u8, pub issuer: i32, pub group: i32, pub change: u8, pub turn: i32,
    pub shares: i64,                           // 더해진 주식 수, 줄면 음수
    pub coins: i64,                            // 회사가 조달한 코인, 회사가 지급했으면 음수
    pub proceeds: i64, pub loan_repaid: i64, pub residual: i64,     // 전량 소각에만 쓰고 아니면 0
    pub price_before: i64,                     // 압류나 인수가 있던 주 초의 가격
    pub holders_loss: i64,                     // (price_before − 주당 잔여금) × (발행 주식 수 + short_shares)
    pub short_shares: i64, pub short_gain: i64,
}
// ShareCapital gains: pub records: Vec<ShareChangeRecord>, pub bankruptcy_price: Vec<i64>   // 시설마다: 압류나 인수가 있던 턴 초의 가격, 전량 소각까지 보관한다
pub fn write_off_facility(world: &mut WorldState, events: &mut EventBus, r: Refs, turn: i32, f: usize, proceeds: i64, loan_repaid: i64, new_group: i32) -> ShareChangeRecord;
//   K9, K9a: 잔여금을 지급하고, 공매도를 닫고, 모든 주식을 소각하고, new_group을 위해 주식 수를 다시 시작한다
pub fn refill_as_paid_issue(world: &mut WorldState, r: Refs, turn: i32, f: usize, group: i32, coins: i64);   // K9, 세 번째 경우
pub fn facility_debt(world: &WorldState, f: usize) -> i64;                           // K3a: NPC 대출만: 주식은 NPC 시설에만 있고, 플레이어의 대출은 한 시설을 담보로 하지 않는다
pub struct IssueRight { pub issuer_kind: u8, pub issuer: i32, pub count: i64, pub price: Fx, pub lapses_turn: i32 }   // K4a: 유상증자에서 플레이어의 몫
// ShareCapital gains: pub rights: Vec<IssueRight>
pub fn lapse_rights(world: &mut WorldState, offers: &mut BondOffers, r: Refs, turn: i32);   // 매주: 턴이 지난 인수권은 펀드에 내놓는 유상증자가 된다
// command TakeUpRight { issuer_kind: u8, issuer: i32, count: i64 }                   // 증자와 같이 발행인에게 대금을 지급한다
// HoldingView gains: pub right: i64, pub right_price: Fx
// ShortTable gains: pub proceeds: Vec<i64>                                          // K9a: 열린 주식을 판 코인
// ShareChangeRecord gains: pub short_realised: i64                                  // 공매도로 들어온 코인 − 청산에 지급한 코인
// Balance gains: pub outside_equity: Option<i64>                                   // K11
// CompanyFilingView gains: pub quarterly_share_changes: Option<Vec<ShareChangeRecord>>
```

- 설정의 `facility_shares`나 `venture_shares`로 나누거나 그것과 견주는 곳은 모두 `ShareCapital`을 읽는다: `share_fundamental`, `venture_fundamental`, `venture_price`, `household_shares`, `upkeep.rs`의 배당, `ventures.rs`의 지급, `commands/securities.rs`의 공매도 여유.
- `BuyShare`, `asset_markets.rs`의 집단 자체 공모, `views.rs`에서 집단 외 보유자의 한도는 이제 집단 외 주식이 발행 주식 수의 `facility.max_outside_permille` 이하라는 것이다. `asset_markets.rs`의 집단 자체 공모와 자사주 매입은 기존 주식을 옮길 뿐 주식 수를 바꾸지 않는다.
- 유상증자는 지금의 `list_shares`처럼 받은 코인 / 가격만큼의 주식을 증자 전의 가격으로 발행한다. 시설은 그 주식이 `ShareTable`에서 인수한 펀드의 `fund_holder(bank)` 행에 더해지고, 무역 회사는 `venture_shares`와 그 펀드의 `FundVentureShares` 행이 늘며 `player_shares`는 그대로이다.
- 무상증자나 주식 병합은 그 시설의 `ShareTable` 행 전부, 발행 주식 수(따라서 집단 자신의 지분), 무역 회사의 `player_shares`, 그 자산의 `ShortTable` 행 전부를 바꾼다. 나머지는 명세 K6과 K7을 따른다. 주식 병합 뒤 발행 주식 수는 새 보유 주식의 합이다. 집단 외 보유자의 나머지는 집단이 지급하고, 집단 자신의 나머지는 지급 없이 버린다.
- 빌려준 주식의 한도는 `short_max_lent_shares` × 발행 주식 수 / 시작 주식 수이다.
- `assert_shares_identity`(작업 10)는 시설마다 0 ≤ 외부 주식 − 공매도된 주식 ≤ `facility_shares`(지금은 공매도하면 팔린 주식이 가계의 행에 더해진다), 무역 회사마다 0 ≤ `player_shares` ≤ `venture_shares`도 검사한다.
- 파산(명세 K9): `bank_system.rs`의 `distribute_auction_proceeds`는 남은 돈을 이전 집단에 지급하는 대신 경매 대금과 갚은 대출을 넣어 `write_off_facility`를 부른다. `go_bankrupt`에서 플레이어의 파산한 시설은 가문의 인수 대신 경매에 부치므로(`seize_facility_in`이 대출 행 없이도 그 시설이 속한 국가에서 작동하게 한다) 그 소각도 `distribute_auction_proceeds`에서 나오며, 그 시설을 담보로 한 대출이 없으면 갚을 대출이 없다. `go_bankrupt`에서 집단이 다시 채우는 경우는 단순 이전 대신 `refill_as_paid_issue`를 부른다.
- 주당 잔여금은 잔여금을 발행 주식 수로 나눈 값이다. 이는 모든 `ShareTable` 행과 집단 자신의 주식(발행 주식 수 − 외부 주식 + 공매도된 주식)에 지급한다. 경매 대금은 발행 주식 수의 몫을 지급하고, 공매도자의 예치금은 공매도된 주식의 몫을 지급하며, 예치금이 모자라면 `shorts::buy_back`처럼 자금 조달이 허용될 때 은행이 모자란 만큼을 빌려준다. 그다음 `ShortTable` 행을 매입 없이 지운다. 반올림 나머지는 가장 큰 보유자가 받는다.
- 배당: `upkeep.rs`의 `pay_holders`는 공매도된 주식의 배당을 시설 소유자가 아니라 공매도자의 예치금에서 낸다(명세 K7).
- 가격(명세 K3a): `share_fundamental`은 (`asking_price` − `facility_debt`)를 발행 주식 수로 나눈 값이며 최소 1이다. `asking_price`는 시설을 사는 데와 경매에 쓰는 값을 그대로 유지한다.
- 우선 인수권(명세 K4a): `paid_issue_facility`, `paid_issue_venture`, 작업 10의 `issue_shares`는 먼저 새 주식 × 플레이어의 주식 / 발행 주식 수(내림)를 발행 가격의 `IssueRight`로 따로 두며, 이는 다음 턴 끝에 소멸하고 나머지를 판다. `TakeUpRight`는 플레이어의 돈이 닿는 데까지 `count`만큼 인수한다. 인수권은 주식이 아니므로 인수하기 전에는 어떤 보유에도 어떤 항등식에도 들어가지 않는다.
- 작업 10의 `issue_dilutes_but_keeps_the_players_shares`를 여기서 고친다: 증자 턴에는 발행 주식 11,760주이고 플레이어의 1,200주 옆에 인수권 240주가 있다. 인수권이 소멸해 펀드에 팔린 뒤에는 12,000주 중 1,200주다.
- 공매도 대금(명세 K9a): `SellShort`는 받은 코인을 `proceeds`에 더하고, `shorts::buy_back`은 환매한 주식 수의 비율만큼 덜어내며, 무상증자나 주식 병합은 이를 그대로 둔다.
- `disclosure_eligibility`는 집단의 시설 주식이 전량 소각된 뒤 네 분기 동안에도 그 집단을 공시 대상으로 둔다.
- 이 작업 이전에 만들어진 세계는 그 절이 처음 만들어질 때 시작 주식 수와 K3의 기준 가격을 받는다.
- `HoldingView`가 바뀌므로 웹 타입 테스트도 함께 바뀐다(작업 11의 주석 참조).

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn working_cash_listing_creates_new_shares()                     // 발행 100주에서 10주를 팔면 110주이며 집단 자신의 수는 그대로 100
#[test] fn paid_issue_at_premium_one_keeps_the_fundamental_price()       // 1 코인 이내
#[test] fn outside_holders_never_pass_the_cap()                          // 발행 주식 수의 490 permille에서 증자가 멈춘다
#[test] fn groups_own_listing_changes_no_count()
#[test] fn venture_capital_raising_issues_shares()                       // 난파 뒤 플레이어의 100주 중 20주는 100주를 넘는 수 중 20주가 된다
#[test] fn venture_payout_goes_by_shares_outstanding()
#[test] fn bonus_issue_keeps_every_part_and_the_total_value()            // 가격 ≥ 기준 가격 × 10: 수 × 10, 각 보유의 가치는 1 코인 이내
#[test] fn consolidation_keeps_every_part_and_pays_remainders()          // 25주가 비율 10에서 2주가 되고, 옛 5주는 코인으로 지급
#[test] fn consolidation_waits_when_a_remainder_cannot_be_paid()
#[test] fn short_positions_follow_a_bonus_issue_and_a_consolidation()
#[test] fn lent_share_limit_scales_with_the_count()
#[test] fn facility_buy_back_cancels_and_raises_the_other_parts()        // 시설의 현금으로 지급
#[test] fn venture_never_buys_back()
#[test] fn auction_residual_goes_to_every_holder_by_share()                // 집단 60, 가계 30, 플레이어 10(100주 중); 잔여금 1,000: 600, 300, 100
#[test] fn residual_remainder_goes_to_the_largest_holder()
#[test] fn every_share_is_cancelled_and_the_buyer_holds_the_new_ones()
#[test] fn players_bankrupt_facility_is_auctioned_and_pays_its_residual() // 대출 없음: 잔여금은 가격 전부이며 플레이어는 자신이 가진 주식만큼 받는다
#[test] fn groups_refill_is_a_paid_issue_to_the_group()                   // 소각되는 것은 없고, 외부 주주의 지분율은 줄어든다
#[test] fn short_closes_at_the_residual_and_gains_what_its_holders_lose() // 10주 공매도, 이전 가격 80, 주당 잔여금 12: 120을 지급; short_gain 680은 그 10주의 손실과 같다
#[test] fn write_off_conserves_coins()
#[test] fn dividend_on_shares_sold_short_is_paid_by_the_short_seller()
#[test] fn share_price_takes_the_facilitys_loans_off()                    // 매도 호가 10,000, 대출 4,000, 100주: 60; 매도 호가보다 큰 대출: 1
#[test] fn player_may_take_up_their_part_of_a_paid_issue()                // 100주 중 20주 보유; 10주 증자: 발행 가격의 인수권 2주, 8주는 곧바로 판다
#[test] fn right_not_taken_up_goes_to_the_funds_next_week()
#[test] fn paid_issue_adds_nothing_to_the_households_row()                 // facility, venture and bank: the new shares are in the funds' rows
#[test] fn bank_paid_issue_gives_the_player_a_right()                     // 10,000주 중 1,200주 보유; 2,000주 증자: 인수권 240주
#[test] fn short_record_gives_the_realised_gain()                         // 10주를 950에 팔고 120에 청산: short_realised 830
#[test] fn uncollected_margin_debt_is_written_off_against_the_lender()
#[test] fn filing_lists_the_write_off_with_residual_loss_and_short_gain()
#[test] fn group_publishes_for_four_quarters_after_a_write_off()
#[test] fn balance_shows_the_outside_holders_part()
#[test] fn shares_identity_holds_for_two_years()                         // 시드 1, 매 턴
#[test] fn holding_view_gives_outstanding_and_this_years_change()
```

- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

### 작업 11: 뷰와 통계

> **[사용자 12-14]** 패키지 A6. 작업 12의 1~3단계, 5단계와 함께 한다. 이 뷰를 웹으로 옮기는 일(UI 계획 작업 1)도 함께 한다. 구조체는 패키지 A2의 뼈대에서 이미 만든다.

**목표:** 은행이 하는 모든 일을 플레이어의 화면, 통계국, 측정 보고서에 보이게 한다. 뷰 하나가 은행 화면에 나오는 모든 수치를 담고, 그 합계가 계정과 맞으며, 국가별 계열이 대주들의 합이면 끝난다.

명세: 7, E3.

**파일:**
- 생성: `views/private_banks.rs`
- 수정: `views.rs`(`statement`, 국가별 연간 수치), `stats/bond_evidence.rs`, `stats/office.rs`(새 계열마다 `Table` 변형 하나), `agents/finance.rs`(`FinanceState`와 저장되는 `agents.finance` 절), `agents/private_banks/mod.rs`(`agents.private_banks` 버전 3), `agents/private_banks/shares.rs`, `agents/private_banks/resolution.rs`, `examples/finance_report.rs`, `web/src/sim/types.ts`(`statement`, `privateBanks`), `tests/web_fixtures.rs`, `web/tests/fixtures/statement.json`, 두 절이 바꾸는 `tests/build.rs`의 바이트 고정값
- 테스트: `tests/private_banks_views.rs`(`engine/fes-sim/tests/main.rs`의 `mod` 줄과 함께), `tests/old_save.rs`

**인터페이스:**
- 제공: 은행 화면이 읽는 뷰. 금리는 `Fx`이고 모든 금액은 주화 단위이다.

```rust
// views/private_banks.rs
pub struct PrivateBanksView {
    pub here: BankHere,
    pub banks: Vec<BankView>,            // 모든 민간은행, 국가별로, 우편은행이 무역은행보다 앞
}
pub struct BankHere {                    // 플레이어가 있는 노드
    pub node: i32,
    pub nation: i32,                     // 노드가 어느 국가에도 속하지 않으면 -1. 그때 아래 모든 필드는 false, 0, -1 또는 빈 값
    pub national_branch: bool,           // 이곳에 국립은행 지점이 있다
    pub national_open: bool,             // O5: 플레이어에게 회사가 있다
    pub custody: i64,                    // 이 국가에 있는 플레이어의 보관 예금
    pub policy_rate: Fx,
    pub policy_room: i64,                // 플레이어의 회사가 지금 정책 대출로 빌릴 수 있는 최대액
    pub postal: i32, pub trade: i32,     // 이 국가의 두 은행의 집단 번호
    pub postal_branch: bool, pub trade_branch: bool,
    pub post_office: bool,               // N2: 국가의 사람이 사는 모든 노드에서 true
    pub main_bank: i32,                  // D4
    pub pay_bank: Option<i32>,           // D5: 여기서 물건값을 낼 수 있는 예금의 LenderId.0(0 이상이면 국립 보관, 0 미만이면 은행), 없으면 None
    pub order_fee_permille: i32,
    pub order_destinations: Vec<i32>,    // N4: 여기서 우편환을 보낼 수 있는 노드. 우체국이 없으면 비어 있다
}
pub struct BankView {
    pub bank: i32,                       // 집단 번호
    pub kind: u8,                        // KIND_POSTAL_BANK 또는 KIND_TRADE_BANK
    pub nation: i32,
    pub lender: i32,                     // LenderId.0
    pub capital: i64, pub book_capital: i64,
    pub share_price: Fx,
    pub shares_outstanding: i64,
    pub share_event: u8,                 // 올해 가장 최근의 ShareChange: 0 없음, 1 유상증자, 2 무상증자, 3 주식 병합, 4 자사주 매입, 5 전량 소각. `PrivateBanks`에 저장된 (종류, 턴)에서 읽는다
    pub holders: Vec<(i32, i64)>,        // (보유자, 주식 수)
    pub last_dividend: i64,              // 마지막 배당, 모든 보유자 합계: 주당 주화 × 주식 수. `PrivateBanks`에 저장된 (주당 주화, 턴)에서 읽는다
    pub share_cap: i64,                  // 플레이어가 가질 수 있는 최대 주식 수: 우편은행은 shares_outstanding의 절반(N7), 무역은행은 전부
    pub loan_rate: Fx,
    pub lendable: i64, pub loans_out: i64, // lendable: 기간을 `None`으로 둔 `lender::lendable`(자본만), `FinanceRecord.lender_lendable`과 같다
    pub lending: u8,                     // 0 대출 중, 1 신용 경색으로 중지, 2 자본 하한 아래라 중지
    pub under_floor_weeks: i32,
    pub loan_room: i64,                  // 플레이어가 지금 여기서 빌릴 수 있는 최대액: 오늘의 규칙에 따른 담보와 대출 기간에 걸친 대출 여력(선택 5: 대출보다 늦게 만기되는 정기예금을 세므로 lendable을 넘을 수 있고, 신용 한도는 넘지 않는다). 차입 명령이 거절하는 곳에서는 0과 그 명령의 사유
    pub demand_deposits: i64,
    pub terms: Vec<(i32, Fx)>,           // (주, 공시 금리), `bank.term_weeks`마다 하나
    pub term_lent_permille: i32,         // 전체 정기예금 중 지금 대출로 나가 있는 몫
    pub buckets: Vec<(i32, i64, i64)>,   // (만기, 유휴, 대출)
    pub fund_value: i64, pub fund_units: i64, pub unit_value: Fx,
    pub fund_fee_permille: i32,
    pub guarantee_reserve: i64, pub guaranteed_face: i64,
    pub policy: BankPolicy,
    pub policy_min: BankPolicy, pub policy_max: BankPolicy,   // O4: 설정의 한계
    pub player: PlayerAtBank,
}
pub struct PlayerAtBank {
    pub deposit: i64,
    pub term_deposits: Vec<(i32, i64)>,  // (만기, 원금)
    pub units: i64, pub units_value: i64,
    pub shares: i64,
    pub right: i64, pub right_price: Fx, // 명세 K4a: 플레이어가 아직 인수할 수 있는 새 주식과 그 가격, 없으면 0
    pub last_dividend: i64,              // 은행의 마지막 배당에서 플레이어가 받은 금액, `PrivateBanks`에 저장된다
    pub orders: Vec<(i32, i64)>,         // (도착 노드, 금액) 찾아가기를 기다리는 우편환. 우편은행만
}
pub fn private_banks(ctx: &SimContext) -> PrivateBanksView;   // `views.rs`의 모든 뷰가 받는 것과 같다
```
- 증거 계열은 `stats/bond_evidence.rs`에 있는 그대로다. 노드와 종류로 구분하며, 종류는 `BONDS = 0`, `DEPOSITS = 1`, `NPC_LOANS = 2`, `PLAYER_LOANS = 3`이고, 각각 `office::Table` 변형 하나로 보인다. `DEPOSITS`는 A2부터 보관 예금과 민간 금고를 함께 세며 그대로 둔다. 대출은 각 대주의 자본 노드에서 관측한다. 흐름 기록 함수(`record_deposit`, `record_npc_loan`, `record_player_loan`)는 국가를 받으며 그대로 둔다. 새 계열은 번호를 다시 매기지 않고 추가한다(기존 네 종류는 번호를 유지한다). 종류 4~8로 `TERM_DEPOSITS`(예금자에게 갚을 금액), `FUND_UNITS`, `CUSTODY`(국립 보관 예금만), `LOANS_BY_LENDER`(두 종류의 대출 모두), `GUARANTEES`(보증한 액면)이며, 각각 그 대주의 노드에서 관측하고 새 `Table` 변형으로 보인다.
- 뷰를 위해 저장하는 것: `PrivateBanks`는 은행마다 마지막 주식 수 변경(종류, 턴)을 얻는다. 은행 주식 수의 모든 변경(`shares.rs`, `resolution.rs`)이 이를 쓴다. 또 마지막 배당(주당 주화, 턴)과 그 배당에서 플레이어가 받은 금액을 얻으며, `pay_dividend`가 이를 쓴다. `agents.private_banks` 절은 버전 3이 된다. 버전 2 절은 새 열을 빈 채로 불러온다. 불러온 게임은 저장 전과 같은 `share_event`와 `last_dividend` 수치를 보여 준다.
- `FinanceState`와 `views::statement`에 국가별로 매년 공시: 대주별 대출, 정기예금(예금자에게 갚을 금액: 정기예금 묶음의 유휴 원금과 대출된 원금), 펀드 가치(`fund_value`), 은행 자본(은행의 집단 계정, 명세 7). 이것은 저장되는 `agents.finance` 절과 `tests/build.rs`의 그 바이트 고정값, 웹 `statement` 스키마와 `statement.json`을 바꾼다.
- `finance_report`는 명세 8절의 모든 열을 채운다.

- [ ] **1단계:** 실패하는 테스트: `view_totals_match_the_accounts`, `nation_series_are_the_sum_of_its_lenders`(국가마다 새 계열인 정기예금, 펀드 좌수, 보관 예금, 보증을 대주들에 걸쳐 더하면 그 국가의 수치와 같다. 대출은 A2부터 이미 그렇다), `view_is_the_same_after_save_and_load`(진행한 게임을 저장하고 불러온 뒤의 뷰가 그 전의 뷰와 같다. 준비 상태에는 0이 아닌 은행 수치인 주식 수 변경과 배당, 0이 아닌 플레이어 수치인 예금, 정기예금, 좌수, 주식, 받은 배당이 있다. A2의 `the_private_banks_view_round_trips`는 남긴다), `a_version_2_private_banks_section_loads`(`tests/old_save.rs`), `here_lists_the_counters_of_the_players_node`(도시에서는 `national_branch`, `postal_branch`, `trade_branch`, `post_office`가 나오고, 마을에서는 `post_office`만 나오며, 어느 국가에도 속하지 않은 노드에서는 아무것도 나오지 않는다), `national_custody_opens_with_a_company`(`national_open`은 시작할 때 false이고 `FoundCompany` 뒤에 true이다), `loan_room_is_the_lendable_room_over_the_loan_term`, `no_loan_room_while_travelling_with_the_command_reason`, `share_cap_is_half_at_the_postal_bank`.
- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

새 명령용 웹 화면은 별도 계획(`2026-12-13-finance-ui.md`)에서 만든다. 배치는 사용자가 정할 몫이기 때문이다(명세 10절). 다만 이 작업에서 웹 타입 테스트는 통과 상태로 유지한다. 4a가 추가하거나 바꾸는 모든 명령과 이벤트에 맞춰 `web/src/sim/types.ts`와 `engine/fes-sim/tests/web_fixtures.rs`를 고치고 `web/`에서 `npm test`를 실행한다. `PrivateBanksView`의 웹 스키마도 여기 패키지 A6에서 만든다(UI 계획의 작업 1).

### 작업 12: 측정, 조정, 기준 기록, 문서

> **[사용자 12-14]** 패키지 A6의 일부다. 4·6·7단계는 마일스톤 M2에서 4a, 4b, 4m을 합쳐 한 번 한다.

**목표:** 4a가 긴 실행에서도 유지됨을 증명하고, 사용자에게 [Draft] 값에 필요한 수치를 건넨다. 긴 테스트가 매 턴 완전지급준비와 주화 보존을 지키고, 측정 보고서가 사용자에게 가 있으며, 승인된 값이 적용되고, 기준 기록이 다시 만들어지고, 문서가 갱신되면 끝난다.

명세: 8.

**파일:**
- 수정: `examples/finance_report.rs`. 2단계의 이벤트를 위해 `agents/private_banks/resolution.rs`, `agents/private_banks/fund.rs`, `agents/private_banks/term.rs`, 상각을 기록하는 곳들, `event_record.rs`. `engine/.config/nextest.toml`(`[profile.long]`), `engine/fes-sim/tests/main.rs`(`mod` 줄). `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`. M2에서: `engine/fixtures` 아래 기준 기록
- 생성: `tests/private_banks_long.rs`, `tests/unpriced_inventory_finance.rs`, `.superpowers/sdd/plan4a/measurement.md`(+ 사용자용 `.ko.md`)

- [ ] **1단계:** `tests/private_banks_long.rs`를 추가한다. 30년, 시드마다(1, 2, 3) 테스트 하나, 매 턴 `assert_full_reserve`, `assert_conserved`, `assert_shares_identity`. 실행 파일 2절이 요구하는 대로 각 테스트에 `#[ignore = "long gate: …"]`를 달고, `engine/.config/nextest.toml`의 `[profile.long]`에 올리며, 파일은 `engine/fes-sim/tests/main.rs`에 `mod` 줄을 둔다. 이 작업의 다른 어떤 것보다 먼저 통과해야 한다. 실행 장소: 이 단계와 2단계의 30년 실행은 빌더의 클라우드 세션에서, 빌더가 푸시한 자기 브랜치로 돌린다. A6를 사용자 PC에서 빌드하면 긴 파일을 먼저 쓰고, ignore를 달지 않은 짧은 형태가 먼저 통과한다. 그때 30년 실행은 마일스톤 M2의 클라우드 실행을 기다린다.
- [ ] **1a단계(2026-12-13 사용자 요청):** 장부 원가를 모르는 재고(시작 재고, 다른 대륙에서 가져온 투입물, 투입물이 모자란 생산의 산출물. 플랜 3 R-21에 따라 장부 원가는 모름으로 둔 채 세무 원가를 가질 수 있다)를 다루는 `tests/unpriced_inventory_finance.rs`를 `mod` 줄과 함께 추가한다. 시드 1로 다음을 확인한다. (a) 이런 재고를 민간 은행에 담보로 잡으면 다른 재고와 똑같이 입고 가격과 시장 가격 중 낮은 값으로 평가되고, 담보가 풀리거나 대출을 갚은 뒤에도 세무 원가와 장부 원가 미상 상태가 그대로다. (b) 압류해 경매하면 원가 오류 없이, 장부 원가를 지어내지 않고 매각을 기록한다. (c) 재고를 읽는 4a의 모든 재무제표와 판단(작업 8의 은행 투자, 작업 10의 지분 가치와 자본 확충, 작업 11의 화면과 통계)은 그 장부 원가를 모름으로 보고하며, 0이나 지어낸 값으로 보고하지 않는다. **[기획자 12-20]** 지금 구현에서는 작업 8, 10, 11의 어느 것도 재고를 읽지 않으므로 (c)는 쓰자마자 통과한다. 그래도 지킴이 검사로 남기며, 원가 미상 재고가 있어도 그 작업들의 수치가 달라지지 않는지를 본다. 2단계보다 먼저 통과해야 한다.
- [ ] **2단계:** 세 시드에서 `finance_report`를 돌리되, 발행 주체 종류별 `ShareChange`의 연간 횟수를 함께 낸다. 작업 0의 기준선(`baseline.md`)을 옆에 둔 `measurement.md`를 쓴다. 합격선이 아니라 관찰이다. 은행 자본은 공시 수치(집단 계정)이고 그 옆에 장부 자본을 둔다. 정기예금은 예금자에게 갚을 금액이다. 펀드 잔액은 `fund_value`이다. 그리고 펀드 가치 중 무역 회사 주식으로 가진 부분(`FundVentureShares` × 무역 회사 주가)과 전액을 지급하지 못한 환매를 더한다. 측정에만 필요한 수치는 이벤트에서 얻으며, 새로 저장하는 상태에서 얻지 않는다. 이 작업이 추가하는 이벤트: 자본 확충, 이것은 자기 이벤트이며 권리에 의한 `PaidIssue`와 구별된다. 상각, 그 부담자(NPC 대출, 예금자의 손실, 은행의 상각)와 함께. 펀드가 전액을 지급하지 못한 환매(청구한 좌수와 지급한 좌수), `fund::redeem`과 `fund::step` 안의 가계 환매에서.
- [ ] **3단계: 사용자 관문.** 기획자가 측정 결과와 [초안] 값 변경 제안을 사용자에게 가져간다. 사용자가 승인한 것만 적용하고, 변경 뒤에는 1, 2단계를 다시 실행한다.
- [ ] **4단계:** 기준 기록을 다시 기록한다(`fes-golden record`). 보고서에 모든 파일과 이유를 적는다.
- [ ] **5단계:** DEC-129(주식은 더 이상 파산과 경매를 거쳐도 남지 않는다. 명세 K9. 주가는 시설의 대출을 뺀다. K3a. 유상증자에서 플레이어의 우선 인수권. K4a. 플레이어의 파산한 시설은 경매에 부친다)와 DEC-133(공매도는 잔여금에서 닫힌다. 명세 K9a)을 수정한다. DEC-145를 쓴다(명세 4~6절에 있는 2026-12-13 사용자 결정, 기획자의 값에는 [초안] 표시). `SYS_BANKING.md`에서 DEC-131의 대주와 대체된 규칙을 고치고, `02_Data_Formats.md`에 새 절과 키를 추가하고, CHANGELOG에 한 줄을 추가한다. DEC-145는 A5에 대한 리드 검토에서 받아들인 선택도 기록한다(`.superpowers/sdd/plan4a/lead-review-builder-choices.md`의 1, 2, 3, 6번: 은행은 주간 집계부터 쉰다. 금리 가산은 곱한다. `SetBankPolicy`와 `TakeUpRight`는 지점을 요구하지 않는다. 보유자의 가치가 0 이하인 동안에는 주식을 병합하지 않는다). 무역 회사 발행가의 하한은 다시 들이지 않는다.
- [ ] **6단계:** 에이전트 규칙 4절의 전체 관문, Antigravity의 푸시 전 검토. 기획자가 명세에 맞춰 `.superpowers/sdd/plan4a/review.md`를 쓴다.
- [ ] **7단계:** 커밋한다. 사용자의 승인이 있을 때만 푸시한다. 그다음 기획자는 4b와 4c가 끝난 뒤에야 플랜 2 기준선 목록을 사용자와 다시 논의한다.
