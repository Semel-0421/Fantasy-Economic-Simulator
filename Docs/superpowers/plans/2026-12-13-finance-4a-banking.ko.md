# 플랜 4a: 완전지급준비, 국립은행과 민간은행 — 구현 계획 (한국어 사본)

영문 원본은 `2026-12-13-finance-4a-banking.md`이며 원본이 기준이다.

> **구현 에이전트 안내:** 필수 하위 스킬: 이 계획은 superpowers:subagent-driven-development 또는 superpowers:executing-plans로 작업 단위씩 구현한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다. 먼저 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 읽는다.

**목표:** 국가의 현금과 예금을 분리하고, 모든 은행에 완전지급준비를 강제하며, 국가마다 우편은행과 무역은행을 추가한다. 이 은행들은 요구불예금, 만기 맞춤 정기예금, 대출, 공모펀드, 어음 보증, 우편망, 그리고 플레이어가 살 수 있는 주식을 갖는다.

**아키텍처:** 국가 지갑은 계속 `Account::BankReserve(nation)`이다. 고객의 주화는 새 보관 계정으로 옮기며, 어떤 은행도 이를 쓸 수 없다. 민간은행은 이익집단(`GroupTable` 행)이고, 은행 자기자본이 곧 집단의 현금이다. 은행 상태는 새 모듈 `agents/private_banks/`에 둔다. 대주는 국가 번호 대신 `LenderId`로 식별하므로 기존 대출, 어음, 증거금 표는 모양을 유지한다.

**기술 스택:** Rust(`engine/fes-sim`, `engine/fes-data`), 고정소수점 `Fx`, `stats/journal.rs`의 저널, `data/` 아래 CSV 설정. 새 의존성은 없다.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-4a-banking-design.md` (한국어: `.ko.md`). 아래의 규칙 id(F2, T3, G4 ...)는 명세의 것이다.

## 전역 제약

- 기준: 플랜 3이 끝나 병합된 커밋. 작업 0이 그 커밋을 확정한다. 그 전에는 이 계획의 어떤 것도 시작하지 않는다.
- 플랜 3의 규칙은 바뀌지 않는다. 플랜 3의 노드 통화 조회와 통화쌍 환전 예산을 쓰고, 새 코드에서 대륙을 직접 읽지 않는다.
- 주화는 발행으로만 생긴다(DEC-061). 모든 지급은 `stats::transfer` 또는 버퍼 변형을 거친다. 대손 처리는 채권자를 명시하는 저널 발생분이며, 주화 이동이 아니다.
- 모든 작업의 관문은 `engine/`에서 실행한다. `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`(알려진 기준선 목록 외 진단 없음); `cargo test --all-features`(`.superpowers/sdd/plan3/known-baseline-failures.md` 외 실패 없음); `cargo check -p fes-sim --target wasm32-unknown-unknown`; `bash scripts/check_file_length.sh`.
- 골든 해시 일치는 관문이 아니다. 기준 기록은 작업 12에서만 다시 기록한다. 만든 구간을 옛 `start.save` 바이트와 비교하는 테스트(`tests/agents_finance.rs`, `tests/build.rs`)는 그 바이트를 바꾸는 작업에서 고치고, 보고서에 어느 것인지 적는다.
- 동작 변경은 실패하는 집중 테스트에서 시작한다(에이전트 규칙 15).
- 엔진 작업마다 벤치(에이전트 규칙 16)를 돌려 평균과 최악값을 보고한다. 1초 예산은 폐지되었다. 수치는 보고만 하고 관문으로 쓰지 않는다.
- [초안]으로 표시된 설정값은 기획자의 임시값이다. 사용자의 승인을 받아 작업 12에서만 조정할 수 있다.
- 작업마다 커밋 하나. 경로를 지정해(`git commit -- <paths>`) 공동 저자 꼬리말과 함께 커밋한다. `Packages/`, `ProjectSettings/`, `.serena/`, 빌드 산출물은 절대 스테이지하지 않는다. Copilot의 관문과 사용자의 승인 없이는 푸시하지 않는다.
- 보고서: `.superpowers/sdd/plan4a/task-N-report.md`.
- 구현자와 모델: 사용자가 플랜 3에 정한 대로 한다(Codex가 통합하고, 작업에 "분할 가능"이라 적힌 곳은 Claude가 병렬 부분을 맡는다). 사용자에게 할 질문은 먼저 기획자에게 보낸다.

## 검토 중점

1. **비례 배분에서의 홀수 금액.** 예금자 셋에게 손실 7을 나누거나 자금원 둘에게 이자 1을 나눌 때도 F2와 주화 보존이 정확히 맞아야 한다. 나머지는 가장 많이 가진 쪽에, 같으면 가장 낮은 id에 간다. 작업 7(`term_loss_remainder_goes_to_largest_holder`)과 작업 3(`split_interest_remainder`)에서 시험한다.
2. **도시 지점이 없는 세계.** 흡수된 세계에서는 은행이 소재지 노드에만 서고, 국가가 없는 대륙이 있을 수 있다. 은행은 여전히 모든 국가마다 세운다. 국가가 없는 대륙에는 은행이 없으며 아무것도 패닉하지 않는다. 작업 2(`absorbed_world_branches_at_seats`, `continent_without_nations_has_no_banks`)에서 시험한다.
3. **돈을 가진 대주가 없을 때.** 지갑에 초과분이 없고 두 은행 모두 빌려줄 돈이 없을 때 부족분이 있는 차입자는 대출을 받지 못하며, 음수 잔액도 오류도 생기지 않는다. 작업 3(`no_lender_has_money`)에서 시험한다.
4. **재자본화되는 은행에 맡긴 플레이어의 돈.** 요구불예금, 정기예금, 펀드 좌는 그대로이고 주식만 소각된다. 작업 10(`recapitalisation_keeps_customer_accounts`)에서 시험한다.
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
| `system.rs` | `PrivateBankSystem`(재정 단계, 순서 101): 위 모듈들의 주간 순서 |
| `engine/fes-sim/src/commands/private_bank.rs` | 작업 2, 5, 7, 9, 10의 플레이어 명령 |
| `engine/fes-sim/src/views/private_banks.rs` | UI용 읽기 모델 |
| `engine/fes-sim/tests/private_banks_*.rs` | 작업마다 테스트 파일 하나, 이름은 작업에 적음 |
| `engine/fes-sim/tests/common/banks.rs` | 작업 1에 적은 테스트 도우미 |

바뀌는 기존 파일: `stats/account.rs`, `stats/journal.rs`, `stats/save.rs`, `stats/save/validation.rs`, `stats/bond_evidence.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/bank_npc.rs`, `agents/bank_seizure.rs`, `agents/loans.rs`, `agents/groups.rs`, `agents/ledger.rs`, `agents/seeding.rs`, `agents/money_ledger.rs`, `agents/asset_markets.rs`, `agents/asset_prices.rs`, `agents/bond_desk.rs`, `agents/credit_system.rs`, `agents/credit/secured.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `agents/merchants/job_sales.rs`, `agents/merchants/system.rs`, `agents/production/upkeep.rs`, `commands/bank.rs`, `commands/player_command.rs`, `commands/support.rs`, `commands/trade.rs`, `engine/fes-data/src/config/{fields,defaults}.rs`, `data/{free,fullscale}/config.csv`.

작업 전반에서 쓰는 이름:

```rust
// stats/account.rs — new variants, wire tags 13..=18 in this order
Account::NationalCustody(i32 /*nation*/)
Account::BankVault(i32 /*group*/)       // demand deposits
Account::BankTerm(i32 /*group*/)        // time-deposit coins not out on loan
Account::BankFund(i32 /*group*/)        // the fund's coins
Account::BankGuarantee(i32 /*group*/)   // guarantee reserve
Account::PostalTransit(i32 /*group*/)   // money orders on their way
// all six: Sector::S12. KIND_POSTAL_BANK and KIND_TRADE_BANK groups: Sector::S12.

// agents/groups.rs
pub const KIND_POSTAL_BANK: u8 = 7;
pub const KIND_TRADE_BANK: u8 = 8;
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
| `bank.resolution_weeks` | 13 | [초안] |
| `post.postage_per_1000_people` | 2 | [초안] |
| `post.postage_per_unit` | 1 | [초안] |
| `post.order_fee_permille` | 10 | [초안] |
| `bills.guarantee_required_face` | 1000 | [초안] |

---

### 작업 0: 기준을 확정하고 기준선을 기록한다

**파일:**
- 생성: `.superpowers/sdd/plan4a/baseline.md`
- 생성: `engine/fes-sim/tests/common/banks.rs`, `engine/fes-sim/examples/finance_report.rs`

**인터페이스:**
- 제공: `finance_report` 예제: `cargo run --release --example finance_report -- --data ../data/free --seeds 1,2,3 --years 30`은 시드마다 명세 8절의 열로 표 하나를 출력한다(대주별 대출, 정기예금과 펀드 잔액, 은행 자본, 재자본화, 시설 파산, 충족된 가계 소비, 부담 주체별 대손 처리). 아직 없는 열은 0을 출력한다.

- [ ] **1단계:** 플랜 3이 끝난 커밋을 기획자와 확인한다. 그 커밋에서 브랜치 `codex/plan4a-impl`을 만든다. `baseline.md` 맨 위에 커밋 id를 적는다.
- [ ] **2단계:** 명세 9절의 모든 `file:line`을 그 커밋에서 다시 확인하고, 고친 목록을 `baseline.md`에 적는다. 이 계획의 파일 지도에 적힌 이음새가 더는 없으면 멈추고 기획자에게 보고한다.
- [ ] **3단계:** 기존 상태만으로 `finance_report.rs`를 쓴다(`NpcLoanTable`, `LoanTable`, `AssetMarkets.debt`, `FinanceState`, 파산 사건, 충족된 가계 소비).
- [ ] **4단계:** 이를 실행하고 전체 관문도 돌린다. 표 세 개와 관문 결과 줄을 `baseline.md`에 붙인다.
- [ ] **5단계:** `examples/finance_report.rs`와 `tests/common/banks.rs`(문서 주석만 있는 빈 모듈)를 커밋한다.

### 작업 1: 지갑 분리

명세: 5.1, F2, D1, D2, D5, O5, E1, E4.

**파일:**
- 수정: `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `agents/asset_markets.rs`, `agents/money_ledger.rs`, `agents/seeding.rs`, `commands/bank.rs`, `commands/support.rs`, `commands/trade.rs`, `agents/shorts.rs`, `agents/roads.rs`, 설정 파일
- 테스트: `tests/private_banks_wallet.rs`, `tests/common/banks.rs`

**인터페이스:**
- 제공:
  - `Account::NationalCustody(nation)`; `BankState.player_deposit[nation]`은 청구권으로 남고, 이제 항상 보관 계정의 잔액과 같다.
  - `BankState::spendable(n) -> i64`는 `reserve[n]`을 반환한다(차감 없음).
  - `commands::support::player_has_company(world) -> bool`.
  - `tests/common/banks.rs`의 테스트 도우미: `assert_full_reserve(sim: &Simulation, what: &str)`(지금까지 존재하는 모든 보관 계정에 F2를 단언하며, 이후 작업이 확장한다), `found_player_company(sim: &mut Simulation)`, `player_at_branch(sim: &mut Simulation, nation: usize)`.
- 삭제: 예금 이자(`bank_system.rs`의 단계와 `bank.deposit_interest*` 사용), `BANK_RUN`(종류 1은 시작되지 않으며, `bank_run_drain`, `support.rs`의 인출 상한, `judge()`의 `finance.run_cover_permille`), `payable_deposit`.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn custody_coins_equal_deposit_every_turn()          // 104 turns with a deposit of 500: assert_full_reserve each turn
#[test] fn state_spending_cannot_touch_custody()             // wallet 0, custody 500: state wages paid == 0, custody still 500
#[test] fn withdrawal_never_refused_for_lack_of_bank_coins() // wallet drained to 0, deposit 500: BankTransfer{-500} succeeds
#[test] fn deposit_earns_nothing()                           // 52 turns: player_deposit unchanged
#[test] fn national_bank_refuses_player_without_company()    // BankTransfer / TakeLoan → Err(CommandError::NeedsCompany)
#[test] fn national_bank_accepts_player_company()            // after found_player_company: BankTransfer{+500} ok
#[test] fn bank_run_never_starts()                           // finance.event_chance_permille 1000, 40 quarters: no event of kind 1
```

- [ ] **2단계:** `cargo test --test private_banks_wallet`을 실행한다. 일곱 개가 모두 실패한다.
- [ ] **3단계:** `Account`, `sector`, `node`, `balances`, `balance_mut`, 저장 태그, 검증에 계정 변형(태그 13)을 추가한다.
- [ ] **4단계:** 모든 예금 이동을 주화로 라우팅한다. 예금은 `Player → NationalCustody`, 인출과 예금으로 하는 구매는 `NationalCustody → Player/seller`, 예금으로 하는 분할 상환은 `NationalCustody → BankReserve`. 지금은 "지급준비금과 예금" 양쪽에 들어가는 입금(배당, 쿠폰, 임대료)은 `payer → NationalCustody`로 보낸다(민간은행으로의 라우팅은 작업 2에서 한다).
- [ ] **5단계:** `spendable`을 지갑 잔액으로 만들고 호출자를 고친다. `continent_money`와 `MoneyTotals`에 `NationalCustody`를 추가한다.
- [ ] **6단계:** 예금 이자와 뱅크런을 제거한다. `CommandError::NeedsCompany`를 추가하고, 국립 지점에서의 `BankTransfer`, `TakeLoan`, `RepayLoan`에 회사 검사를 넣는다.
- [ ] **7단계:** 이 변경으로 영향받는 바이트 고정 테스트를 고치고, 보고서에 목록을 적는다.
- [ ] **8단계:** 관문과 벤치를 돌린다. 기대: 일곱 개 테스트가 통과하고 `coin_conservation`과 `identity_tests`가 통과한다.
- [ ] **9단계:** 커밋한다.

### 작업 2: 민간은행의 등장 — 설립, 자본, 지점, 요구불예금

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
- [ ] **4단계:** `Account::BankVault`(태그 14)와 나머지 변형 네 개(태그 15–18)를 지금 추가해, 저장 배치가 한 번만 바뀌게 한다.
- [ ] **5단계:** 설립과 시드 배정, `PrivateBanks`, `CustodyTable`, 명령 둘, `player_account_in`을 구현한다. 작업 1의 입금을 `player_account_in`으로 바꾼다.
- [ ] **6단계:** `assert_full_reserve`를 `BankVault`까지 확장한다. 새 계정을 모두 `continent_money`에 추가한다.
- [ ] **7단계:** 관문, 벤치, 바이트 고정 테스트 수정과 목록 작성. 커밋한다.

### 작업 3: 대주 — 누가, 어떤 금리로, 누구에게 빌려주는가

명세: 5.1(정책 대출), L1, L2(자본 부분), L5, L6, L7, E2, E3.

**파일:**
- 생성: `agents/private_banks/lender.rs`
- 수정: `agents/loans.rs`, `agents/banks.rs`(`LoanTable`), `agents/bank_npc.rs`, `agents/bank_system.rs`, `agents/bank_seizure.rs`, `agents/production/bankruptcy.rs`, `agents/finance_system.rs`, `agents/finance.rs`, `commands/bank.rs`, `commands/player_command.rs`, `commands/facility.rs`, `stats/bond_evidence.rs`
- 테스트: `tests/private_banks_lending.rs`

**인터페이스:**
- 사용: `LenderId`, `PrivateBanks`.
- 제공:

```rust
pub fn lendable(world: &WorldState, lender: LenderId, last_instalment_week: i32) -> i64;
//   national: policy_loan_share × state_excess (never below 0)
//   private:  capital above the floor of Task 10 (until then: all capital) + eligible term money (Task 7; until then 0)
pub fn loan_rate(world: &WorldState, lender: LenderId) -> Fx;   // today's formula with ratio = lendable / (lendable + lent by this lender)
pub fn choose_lender(world: &WorldState, borrower_node: i32, amount: i64, last_instalment_week: i32, allow_national: bool) -> Option<LenderId>;
//   cheapest rate among lenders with lendable >= amount and a branch in the borrower's nation; tie: private before national, then lower id
pub struct Funding { pub from_capital: i64, pub from_term: i64 }
pub fn pay_out_loan(world: &mut WorldState, lender: LenderId, borrower: Account, amount: i64, last_instalment_week: i32) -> Funding;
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

- 증거금 인출: 각 은행은 자본만으로 빌려준다(`last_instalment_week = i32::MAX`는 정기예금 재원을 선택하지 않는다). 빌려줄 수 있는 자본에 비례한다. 상환과 대손 처리는 `debt_by_bank`로 나눈다.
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
//   same nation only; fee = order_fee_permille × amount → Group(postal); amount → PostalTransit(postal); paid out next turn at to_node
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
pub fn eligible(world: &WorldState, bank: i32, last_instalment_week: i32) -> i64;   // Σ idle of buckets with matures >= last_instalment_week + safety
pub fn draw(world: &mut WorldState, bank: i32, last_instalment_week: i32, amount: i64) -> Vec<(i32 /*bucket*/, i64)>;  // earliest eligible bucket first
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
#[test] fn earliest_eligible_bucket_is_drawn_first()
#[test] fn repaid_coins_can_be_lent_again_within_the_window()
#[test] fn maturity_pays_everything_due_on_the_date()               // all loans repaid: depositors get principal + interest − margin on the maturity turn
#[test] fn depositors_bear_the_loss_pro_rata()                      // principals 600 and 400, loss 100 → 540 and 360
#[test] fn term_loss_remainder_goes_to_largest_holder()             // principals 3,2,2, loss 1 → 2,2,2 ... and loss 7 over 3,2,2 → 0,0,0
#[test] fn unresolved_loan_keeps_the_bucket_open_for_that_claim_only()
#[test] fn bank_never_owes_more_than_the_coins_received()           // 30 years, 3 seeds: assert_full_reserve each turn
#[test] fn there_is_no_early_withdrawal()                           // no PlayerCommand variant withdraws a term deposit
#[test] fn households_and_groups_pick_the_higher_advertised_rate()
```

- [ ] **2단계:** 실행한다. 모두 실패한다. **3단계:** `term.rs`를 구현한다. `lendable`, `pay_out_loan`, `take_repayment`, `book_loss`가 이를 쓰게 한다(정기예금 재원 먼저, 그다음 자본, L2). **4단계:** 관문, 벤치, 보고서. 커밋한다.

### 작업 8: 은행의 자체 투자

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
- 수수료: 매주 펀드 가치의 `fund_fee_permille / 52`, `BankFund → Group(bank)`, `TransferKind::Fee`, 펀드가 가진 주화로 상한을 둔다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn households_buy_no_security_directly_after_4a()     // 104 turns: no new BondTable row with a household holder, no growth of households' ShareTable rows
#[test] fn existing_direct_holdings_stay()
#[test] fn units_are_bought_at_the_value_before_the_weeks_trades()
#[test] fn redemption_pays_only_coins_the_fund_has()          // fund coins 10, redemption worth 50 → pays 10, 40 worth of units remain
#[test] fn the_bank_takes_only_the_fee()                      // Group(bank) gains == fee; nothing else leaves BankFund to the bank
#[test] fn fund_coins_are_counted_in_conservation()
#[test] fn households_pick_the_cheaper_then_the_faster_growing_fund()
```

- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

### 작업 10: 주식, 배당, 지배, 재자본화

명세: O1–O5, 5.2(보유자, 장부 자본), B1, B2, N7, N8, G7.

**파일:**
- 생성: `agents/private_banks/{shares,resolution}.rs`
- 수정: `agents/private_banks/{mod,lender,system}.rs`, `commands/private_bank.rs`, `commands/player_command.rs`
- 테스트: `tests/private_banks_ownership.rs`

**인터페이스:**
- 제공:

```rust
pub const BANK_SHARES: i64 = 100;
pub const HOLDER_TREASURY: i32 = i32::MIN + 1;
pub struct BankShareTable { bank: Vec<i32>, holder: Vec<i32>, count: Vec<i64> }   // holders: PLAYER_HOLDER, households_holder(nation), HOLDER_TREASURY; "agents.bank_shares", v1
pub fn book_capital(world: &WorldState, bank: i32) -> i64;
//   cash + BankGuarantee + capital_part of loans, bills and margin debt + bonds at remaining face + shares at share_price (no premium)
pub fn share_price(world: &WorldState, bank: i32) -> i64;    // max(book_capital, 0) / 100 × the nation's stock-exchange premium
pub fn pay_dividends(world: &mut WorldState, turn: i32);      // quarter end: dividend_share × max(book_capital − book_capital at the last quarter end + dividends paid, 0), capped by cash above the liquidity floor
pub struct BankPolicy { pub term_margin_permille: i32, pub loan_rate_offset_permille: i32, pub dividend_permille: i32, pub invest_share_permille: i32 }
pub fn controller_is_player(world: &WorldState, bank: i32) -> bool;   // player holds > 50
pub fn under_floor(world: &WorldState, bank: i32) -> bool;            // book_capital < min_capital_permille × start_capital
pub fn recapitalise(world: &mut WorldState, bank: i32);
PlayerCommand::BuyBankShare { bank: i32, count: i64 }
PlayerCommand::SellBankShare { bank: i32, count: i64 }
PlayerCommand::SetBankPolicy { bank: i32, policy: BankPolicy }
```

- 정책 한도(천분율): 마진 0–500, 금리 오프셋 −200~+200, 배당 0–1000, 투자 비율 0–100. 이 범위 밖이면 명령은 거부된다.
- 거래는 그 은행의 지점에서 그 국가의 가계와 한다. 매수는 가계가 가진 주식 한도 안에서만 되고, 매도는 그 주에 가계의 놀고 있는 돈이 닿는 만큼만 체결되며 나머지는 거부된다. 플레이어의 우편은행 보유는 50으로 제한된다. 우편은행에 대한 `SetBankPolicy`는 거부된다.
- 국고 배당은 `BankReserve(nation)`으로 간다.
- 하한 아래의 은행은 신규 대출, 증거금 인출, 어음 선대, 보증, 보험 판매, 투자를 하지 않는다. 연속 `resolution_weeks`주 동안 하한 아래이면 그 은행의 모든 주식이 소각된다. 무역은행의 새 주식 100은 `start_capital`에 가계가 사며, 가계의 놀고 있는 돈이 닿는 만큼 지급한다. 우편은행의 새 주식은 절반을 지갑 초과분이, 절반을 가계가 각각 50주씩 낸다. 카운터는 다시 시작한다.
- `lendable`은 이제 작업 3의 주석대로 민간은행에서 유동성 하한을 뺀다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn book_capital_ignores_the_exchange_premium()
#[test] fn player_controls_the_trade_bank_with_51_shares()
#[test] fn player_cannot_hold_more_than_50_postal_shares()
#[test] fn policy_outside_bounds_is_refused()
#[test] fn sale_is_filled_only_by_households_idle_money()
#[test] fn treasury_dividend_goes_to_the_wallet()
#[test] fn dividend_never_takes_cash_under_the_liquidity_floor()
#[test] fn bank_under_floor_stops_new_business_but_serves_customers()   // withdraw, maturity payout and redemption still work
#[test] fn recapitalisation_keeps_customer_accounts()                   // vault, term deposits, fund units unchanged; player's shares gone
#[test] fn postal_recapitalisation_is_paid_half_by_the_wallet()
```

- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

### 작업 11: 뷰와 통계

명세: 7, E3.

**파일:**
- 생성: `views/private_banks.rs`
- 수정: `views.rs`, `stats/bond_evidence.rs`, `stats/publications.rs`, `agents/finance.rs`, `examples/finance_report.rs`
- 테스트: `tests/private_banks_views.rs`, `tests/serde_roundtrip.rs` 확장

**인터페이스:**
- 제공: `PrivateBanksView { banks: Vec<BankView> }`. 은행별로 종류, 국가, 자본, 장부 자본, 주가, 보유자, 대출 금리, 대출 가능액, 나간 대출, 요구불예금, 만기 묶음(만기, 유휴, 대출), 만기별 공시 금리, 펀드 가치, 좌와 좌당 가치, 보증 준비금과 보증 액면, 하한 아래 주수, 정책을 담는다. 플레이어에 대해서는 예금, 정기예금, 좌, 주식, 열려 있는 우편환을 담는다.
- 증거 계열 추가: `TERM_DEPOSITS`, `FUND_UNITS`, `CUSTODY`, `LOANS_BY_LENDER`, `GUARANTEES`. 국가별 계열은 인덱스와 의미를 유지한다.
- 국가별로 매년 공시: 대주별 대출, 정기예금, 펀드 가치, 은행 자본.
- `finance_report`는 명세 8절의 모든 열을 채운다.

- [ ] **1단계:** 실패하는 테스트: `view_totals_match_the_accounts`, `nation_series_are_the_sum_of_its_lenders`, `view_round_trips_through_serde`.
- [ ] **2~4단계:** 실패 확인, 구현, 관문과 보고서. 커밋한다.

새 명령용 웹 화면은 별도 계획(`2026-12-13-finance-ui.md`)에서 만든다. 배치는 사용자가 정할 몫이기 때문이다(명세 10절). 다만 이 작업에서 웹 타입 테스트는 통과 상태로 유지한다. 4a가 추가하거나 바꾸는 모든 명령과 이벤트에 맞춰 `web/src/sim/types.ts`와 `engine/fes-sim/tests/web_fixtures.rs`를 고치고 `web/`에서 `npm test`를 실행한다. `PrivateBanksView`의 웹 스키마, wasm 조회 이름, 위 목록 외에 화면에 필요한 필드는 UI 계획의 작업 1이 맡는다.

### 작업 12: 측정, 조정, 기준 기록, 문서

명세: 8.

**파일:**
- 수정: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, `engine/fixtures` 아래 기준 기록, 벤치 상한이 움직이면 `web/bench/ceiling.json`
- 생성: `.superpowers/sdd/plan4a/measurement.md`(+ 사용자용 `.ko.md`)

- [ ] **1단계:** `tests/private_banks_long.rs`를 추가한다. 30년, 시드 1, 2, 3, 매 턴 `assert_full_reserve`와 `assert_conserved`. 이 작업의 다른 어떤 것보다 먼저 통과해야 한다.
- [ ] **1a단계(2026-12-13 사용자 요청):** 장부 원가를 모르는 재고(시작 재고, 다른 대륙에서 가져온 투입물, 투입물이 모자란 생산의 산출물. 플랜 3 R-21에 따라 장부 원가는 모름으로 둔 채 세무 원가를 가질 수 있다)를 다루는 `tests/unpriced_inventory_finance.rs`를 추가한다. 시드 1로 다음을 확인한다. (a) 이런 재고를 민간 은행에 담보로 잡으면 다른 재고와 똑같이 입고 가격과 시장 가격 중 낮은 값으로 평가되고, 담보가 풀리거나 대출을 갚은 뒤에도 세무 원가와 장부 원가 미상 상태가 그대로다. (b) 압류해 경매하면 원가 오류 없이, 장부 원가를 지어내지 않고 매각을 기록한다. (c) 재고를 읽는 4a의 모든 재무제표와 판단(작업 8의 은행 투자, 작업 10의 지분 가치와 자본 확충, 작업 11의 화면과 통계)은 그 장부 원가를 모름으로 보고하며, 0이나 지어낸 값으로 보고하지 않는다. 2단계보다 먼저 통과해야 한다.
- [ ] **2단계:** 세 시드에서 `finance_report`를 돌리고, 작업 0의 기준선을 옆에 둔 `measurement.md`를 쓴다. 합격선이 아니라 관찰이다.
- [ ] **3단계: 사용자 관문.** 기획자가 측정 결과와 [초안] 값 변경 제안을 사용자에게 가져간다. 사용자가 승인한 것만 적용하고, 변경 뒤에는 1, 2단계를 다시 실행한다.
- [ ] **4단계:** 기준 기록을 다시 기록한다(`fes-golden record`). 보고서에 모든 파일과 이유를 적는다.
- [ ] **5단계:** DEC-145를 쓴다(명세 4~6절에 있는 2026-12-13 사용자 결정, 기획자의 값에는 [초안] 표시). `SYS_BANKING.md`에서 DEC-131의 대주와 대체된 규칙을 고치고, `02_Data_Formats.md`에 새 절과 키를 추가하고, CHANGELOG에 한 줄을 추가한다.
- [ ] **6단계:** 에이전트 규칙 4절의 전체 관문, 벤치, Copilot의 푸시 전 관문. 기획자가 명세에 맞춰 `.superpowers/sdd/plan4a/review.md`를 쓴다.
- [ ] **7단계:** 커밋한다. 사용자의 승인이 있을 때만 푸시한다. 그다음 기획자는 4b와 4c가 끝난 뒤에야 플랜 2 기준선 목록을 사용자와 다시 논의한다.
