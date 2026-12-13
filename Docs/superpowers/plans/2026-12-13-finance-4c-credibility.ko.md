# 플랜 4c: 신뢰도, 순도 인하, 비축, 재주조 — 구현 계획 (한국어 사본)

영문 원본은 `2026-12-13-finance-4c-credibility.md`이며 원본이 기준이다.

> **에이전트 작업자용:** 필수 하위 스킬: 이 계획을 작업 단위로 구현할 때는 superpowers:subagent-driven-development 또는 superpowers:executing-plans를 사용한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다. 먼저 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 읽는다.

**목표:** 각 국가에 주화 신뢰도와 별개의 재정 신용도를 부여한다. 반드시 지불해야 하는 비상사태로 국가를 압박한다. 몰린 국가가 실제 비용을 치르고 실제 이득을 얻으며 주화의 순도를 낮추고 다시 찍을 수 있게 한다. 가계와 플레이어가 좋은 주화를 비축할 수 있게 한다. 건전한 국가가 재주조할 수 있게 한다. 이 모두를 신문에 보도한다.

**구조:** 새 컴포넌트 `Credibility`가 국가별 주화 신뢰도·재정 신용도·순도·재정 이력과 대륙별 표준 주화·주화 품질·통화 신뢰·카운터를 담는다. 매년 하는 단계는 4b의 `CoinageSystem` 안에서 명세 D0의 고정 순서로 실행한다. 작은 연말 시스템이 마지막 주에 재정 연말 기록을 남긴다. 공식은 한 파일의 순수 함수로 두고 월드 없이 테스트한다. 비축은 계정 종류 두 개와 4b의 주화 장부에 추가하는 비축 열로 구현한다.

**기술 스택:** Rust (`engine/fes-sim`, `engine/fes-data`), 고정소수점 `Fx`, `stats/journal.rs`의 저널. 새 의존성은 없다.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md` (한국어: `.ko.md`). 아래의 규칙 id(V3, D3, H5 ...)는 명세의 것이다.

## 전역 제약

- 기준: 플랜 4b가 끝나는 커밋. 작업 0이 이를 확정한다. 그 전에는 아무것도 시작하지 않는다.
- 주화는 조폐국만 만든다(DEC-061). 다시 찍기의 추가 주화는 `transfer(world, Account::Genesis, Account::BankReserve(nation), extra, TransferKind::Mint)`로 낸다. 재주조와 비축 이동은 주화를 만들지 않는다.
- 표준 순도의 주조는 경로의 여유분 안에서만 한다. 주화 공급량 = 시작 공급량 + 주조한 표준 주화 + 추가 주화이며, 매년 성립한다.
- 소유자의 규칙이 요구한 저널 이체 없이 지갑에서 주화를 빼가는 규칙은 없다. 재주조는 어떤 지갑도 바꾸지 않는다.
- 국채 규칙은 명세 T1(경로 목표를 기준으로 하는 목표와 한도)과 X3(비상 지출을 위한 매각)로만 바뀐다. 이미 출시된 `credit.state_debt_permille`(300)은 바꾸지 않는다.
- 순도 인하나 재주조에 대한 로비나 명령은 없다.
- 모든 작업의 관문. `engine/`에서 실행한다. `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`(알려진 기준선 목록 밖의 진단이 없어야 한다); `cargo test --all-features`(`.superpowers/sdd/plan3/known-baseline-failures.md` 밖의 실패가 없어야 한다); `cargo check -p fes-sim --target wasm32-unknown-unknown`; `bash scripts/check_file_length.sh`.
- 골든 해시 일치는 관문이 아니다. 기준 기록(fixture)은 작업 7에서만 다시 기록한다. 바이트 고정 테스트는 바이트를 바꾸는 작업에서 갱신하고 그 보고서에 나열한다.
- 동작 변경은 실패하는 집중 테스트에서 시작한다(에이전트 규칙 15). 엔진 작업마다 벤치를 돌려 보고하되 관문으로 삼지 않는다(에이전트 규칙 16).
- 아래의 모든 설정값은 [초안]이다. 작업 7에서 사용자의 승인을 받아야만 바꾼다.
- 작업당 커밋 하나. 경로를 지정해(`git commit -- <paths>`) 공동 저자 트레일러와 함께 커밋한다. Copilot의 관문과 사용자의 승인 없이는 푸시하지 않는다.
- 보고서: `.superpowers/sdd/plan4c/task-N-report.md`. 사용자에게 할 질문은 먼저 기획자에게 간다.

## 검토 초점

1. **전부 비축된 행.** 다시 찍기는 유통 주화의 20%를 회수한다. 유통이 0이면 0을 회수하고 0을 지급하며 어떤 수도 음수가 되지 않는다. 작업 3에서 테스트한다(`remint_skips_hoarded_coins`).
2. **플레이어가 재주조되는 행을 보유한 경우.** 보유분은 1대 1로 그 국가의 표준 행으로 옮겨가며 계속 팔 수 있다. 작업 5에서 테스트한다(`players_hoard_follows_the_recoinage`).
3. **은행이 지급할 수 없는 경우.** 무역은행이 자금을 댈 수 없는 비축 매수나 매도는 통째로 거절한다. 어느 쪽으로도 주화가 이동하지 않는다. 작업 4에서 테스트한다(`refused_trade_moves_nothing`).
4. **최저 순도인데 여전히 몰린 국가.** 다시 순도를 낮추지 않으며 패닉도 없다. 작업 3에서 테스트한다(`no_debasement_below_the_floor`).
5. **국가가 없는 대륙.** 주화 품질 1.0, 표준 행 발행국 −1, 신뢰도 행을 읽지 않고, 0으로 나누지 않는다. 작업 2에서 테스트한다(`nationless_continent_has_quality_one`).

---

## 파일 지도

| 파일 | 책임 |
|---|---|
| `engine/fes-sim/src/economy/credibility.rs` (신규) | `Credibility` 컴포넌트와 그 저장 섹션 |
| `engine/fes-sim/src/economy/credibility_math.rs` (신규) | 작업 1과 이후 작업에 나열한 순수 공식 |
| `engine/fes-sim/src/economy/fiscal_year.rs` (신규) | `FiscalYearEndSystem`: 연말 기록 (V0, V2) |
| `engine/fes-sim/src/economy/emergency.rs` (신규) | 비상사태: 시작, 주간 비상 지출, 지급 재원 (X1–X6) |
| `engine/fes-sim/src/economy/debasement.rs` (신규) | 결정 (D1), 낮은 순도로 주조 (D2), 다시 찍기 (D3) |
| `engine/fes-sim/src/economy/standard_coin.rs` (신규) | 표준 주화, 주화 품질, 웃돈 (S1–S5) |
| `engine/fes-sim/src/economy/hoards.rs` (신규) | 비축 계좌, 가계의 규칙, 장부 이동 (H1–H4, H7) |
| `engine/fes-sim/src/economy/recoinage.rs` (신규) | R1–R7 |
| `engine/fes-sim/src/commands/hoard.rs` (신규) | 플레이어의 명령 두 개 (H5) |
| `economy/coinage.rs`, `coinage_system.rs` | 비축 열, 카운터, 매년의 순서 D0 |
| `economy/currency.rs` | `update_rates`가 주화 품질을 받는다 (S4) |
| `agents/credit_system.rs`, `agents/money_ledger.rs` | 국채 가산 금리 (V5); 경로 목표를 기준으로 하는 목표와 한도 (T1); 비상 지출을 위한 국채 매각 (X3) |
| `agents/finance_system.rs` | 공표하는 통화 총량에서 비축을 뺀다 (H1) |
| `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs` | 계정 종류 두 개 |
| `stats/news.rs`, `news_hook.rs`, `news_save.rs`, `web/src/sim/types.ts` | 기사 종류 여섯 개 (N1, N2) |
| `views.rs`, `stats/publications.rs` | 명세 6절의 수치 |
| `engine/fes-sim/tests/credibility_*.rs`, `tests/common/credibility.rs` (신규) | 작업별로 이름 붙인 테스트 |

설정 키 (모두 [초안]):

| 키 | 값 | 규칙 |
|---|---|---|
| `coinage.deep_deficit_permille` | 500 | V0 |
| `credibility.rise_permille` | 20 | V3 |
| `credibility.fall_permille` | 200 | V3 |
| `credibility.bonus_step_permille` | 5 | V4 |
| `credibility.bond_spread_permille` | 100 | V5 |
| `coinage.standard_min_share_permille` | 50 | S1 |
| `coinage.standard_margin_permille` | 50 | S2 |
| `coinage.debase_step_permille` | 100 | D1 |
| `coinage.debase_deficit_years` | 2 | D1 |
| `coinage.min_fineness_permille` | 400 | D1 |
| `coinage.remint_share_permille` | 200 | D3 |
| `hoard.household_permille` | 500 | H2 |
| `hoard.release_years` | 2 | H4 |
| `hoard.fee_permille` | 10 | H5 |
| `hoard.bank_share_permille` | 100 | H5 |
| `hoard.risk_permille` | 100 | H5 |
| `hoard.risk_debt_permille` | 800 | H5 |
| `emergency.chance_permille` | 50 | X1 |
| `emergency.years` | 3 | X1 |
| `emergency.cost_permille` | 300 | X2 |
| `recoin.sound_years` | 2 | R1 |
| `recoin.min_cover_permille` | 250 | R1 |
| `recoin.restored_permille` | 700 | R5 |

공유 이름:

```rust
// economy/credibility.rs — 컴포넌트 키 "economy.credibility", 버전 1
pub struct Credibility {
    // 국가 인덱스별
    pub base: Vec<Fx>, pub bonus: Vec<Fx>,   // 주화 신뢰도 (V1)
    pub fiscal: Vec<Fx>,                     // 재정 신용도 (V1)
    pub fineness: Vec<i32>,            // 현재 주조 순도, 퍼밀
    pub deficit_years: Vec<i32>, pub sound_years: Vec<i32>, pub clean_years: Vec<i32>,
    pub recoining: Vec<u8>,
    pub emergency_kind: Vec<u8>,       // 0 없음, 1 전쟁, 2 재해
    pub emergency_weeks_left: Vec<i32>,
    pub behind_at_year_end: Vec<u8>,   // V2a
    pub year_end_excess: Vec<i64>, pub year_end_target: Vec<i64>, pub year_end_debt_ratio: Vec<Fx>, // 연말 기록
    pub remint_gain: Vec<i64>, pub recoin_metal: Vec<i64>,   // 누적, 통계용
    // 대륙별
    pub standard_issuer: Vec<i32>, pub standard_fineness: Vec<i32>,
    pub quality: Vec<Fx>,
    pub trust: Vec<Fx>,                // S3b, 환율용
    pub risk_markup: Vec<u8>,          // H5, 그해에는 고정
    pub start_supply: Vec<i64>, pub standard_minted: Vec<i64>, pub extra_pieces: Vec<i64>,
}
impl Credibility { pub fn coin(&self, nation: usize) -> Fx; /* base + bonus */ }

// stats/account.rs — 비어 있는 다음 와이어 태그 두 개, 이 순서로
Account::HouseholdHoard(i32 /*node*/)
Account::PlayerHoard(i32 /*continent*/)
// 둘 다 Sector::S14

// economy/coinage.rs
pub ledger_hoarded: Vec<i64>   // 장부 행별; 유통 = ledger_coins − ledger_hoarded
```

---

### 작업 0: 기준을 확정하고 기준선을 기록한다

**목표:** 이 계획이 시작하는 정확한 커밋과 그 시점의 각 국가의 화폐와 예산 상태를 알아 둔다. 기준 커밋, 기준선 실패 목록, 기준선 보고서(4c가 더하는 항목의 열은 0으로 둔다)가 기록되면 끝난다.

**파일:**
- 생성: `.superpowers/sdd/plan4c/baseline.md`, `engine/fes-sim/tests/common/credibility.rs`
- 수정: `engine/fes-sim/examples/coinage_report.rs`

**인터페이스:**
- 제공: `coinage_report`가 국가·연도별로 다음을 추가로 출력한다. 연말 지갑 초과분, 국채 ÷ 한도, 연속 적자 연도 수(예제 안에서 기존 상태로 계산). 작업 6에서 추가하는 열은 지금은 0을 출력한다.

- [ ] **1단계:** 플랜 4b가 끝나는 커밋을 기획자와 확인한다. 브랜치 `codex/plan4c-impl`을 만들고 커밋 id를 `baseline.md` 맨 위에 적는다.
- [ ] **2단계:** 그 커밋에서 다음을 확인해 `baseline.md`에 적는다. `agents/credit_system.rs`의 `state_room`과 `service_bond`; `agents/money_ledger.rs`의 `state_excess`; `economy/currency.rs`의 `update_rates`; `agents/finance_system.rs`의 `MoneyTotals::recompute`; 가계의 보유 주 수 규칙(`bond_keep_weeks`); `stats/news.rs`의 `Article`과 `ArticleKind`; 4b의 `Coinage`, `CoinageSystem`, `coin_value`. 하나라도 없으면 멈추고 기획자에게 보고한다.
- [ ] **3단계:** 예제를 확장한다. 시드 1, 2, 3으로 30년을 돌리고 관문을 실행한다. 표를 `baseline.md`에 붙인다. 4c 규칙이 하나도 없는 상태에서 적자 연도인 국가-연도가 몇 개이고 그중 D1의 조건을 충족하는 것이 몇 개인지 적는다.
- [ ] **4단계:** 커밋한다.

### 작업 1: 신뢰도, 가치 함수, 국채 가산 금리

**목표:** 각 국가에 서로 다른 이유로 움직이는 두 가지 평판을 준다. 주화 신뢰도는 순도 기록에서, 재정 신용도는 부채, 적자, 지급 불이행에서 움직인다. 둘 다 해마다 목표를 향해 한 걸음씩 움직이고, 주화의 가치는 순도 비율에 주화 신뢰도를 곱한 값이며, 국채 가산 금리는 재정 신용도에서만 나오고, 국가의 목표가 경로 목표를 기준으로 측정되면 끝난다.

명세: V0–V6, V2a, T1.

**파일:**
- 생성: `economy/credibility.rs`, `economy/credibility_math.rs`, `economy/fiscal_year.rs`
- 수정: `economy/mod.rs`, `economy/coinage.rs` (`coin_value`), `economy/coinage_system.rs`, `agents/credit_system.rs`, 시스템 등록, 설정 파일
- 테스트: `tests/credibility_math.rs`, `tests/credibility_state.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn fiscal_score(debt_ratio: Fx, deficit_years: i32, behind: bool) -> Fx;   // 지급 연체면 0 (V2a); 아니면 1 − ½·debt_ratio.min(1) − ½·deficit_years.min(4)/4
pub fn coin_target(fineness: i32, standard: i32) -> Fx;                   // fineness/standard; 재정 신용도의 목표는 fiscal_score
pub fn step_base(base: Fx, target: Fx, rise: Fx, fall: Fx) -> Fx;         // 목표를 향해, 양쪽 방향 모두 상한이 있다
pub fn bond_spread(fiscal: Fx, spread: Fx) -> Fx;                         // (1 − fiscal).max(0) × spread, 연 금리
// coinage.rs — 4b의 상수를 대체한다
pub fn coin_value(credibility: &Credibility, issuer: i32, fineness: i32, standard: i32) -> Fx; // fineness/standard × 주화 신뢰도; 발행국 −1 → fineness/standard
// fiscal_year.rs — id "economy.fiscal_year_end", SimPhase::Finance, 지갑에서 지급하는 모든 시스템 뒤; 해의 마지막 주에 실행
pub struct FiscalYearEndSystem;
// credibility.rs
pub fn update_credibility(world: &mut WorldState, config: &SimulationConfig);   // V3, V4; 매년 순서 D0의 첫 단계
```

- 연말 기록은 지갑의 초과분과 목표, 부채 비율(그 국가 국채의 액면 ÷ 한도, 한도가 0이면 0)을 저장한다. `update_credibility`는 `year_end_excess < 0`이면 `deficit_years`를 올리고, 아니면 0으로 되돌리고 `sound_years`를 올린다.
- T1: `state_excess`(지갑 목표), `state_room`(부채 한도), 지출 하한은 지금 `coin_supply[continent]`를 읽는 곳에서 `Coinage::path_target[continent]`를 읽는다. 연말 기록은 `state_behind`에서 가져온 `behind_at_year_end`도 저장한다. V2a는 가산점을 0으로 만든다.
- `service_bond`는 국채 행에만 `(state_bond_interest + bond_spread(fiscal credit of the issuer)) × face / 52`를 발생시킨다.

- [ ] **1단계: 실패하는 순수 테스트 작성** (`tests/credibility_math.rs`)

```rust
#[test] fn sound_nation_scores_one()        { assert_eq!(fiscal_score(Fx::ZERO, 0, false), Fx::ONE); }
#[test] fn worst_nation_scores_zero()       { assert_eq!(fiscal_score(Fx::ONE, 4, false), Fx::ZERO); }
#[test] fn score_mixes_debt_and_deficits()  { assert_eq!(fiscal_score(Fx::from_permille(900), 2, false), Fx::from_permille(300)); }
#[test] fn deficits_beyond_four_count_as_four() { assert_eq!(fiscal_score(Fx::ZERO, 9, false), Fx::from_permille(500)); }
#[test] fn a_nation_behind_scores_zero()    { assert_eq!(fiscal_score(Fx::ZERO, 0, true), Fx::ZERO); }
#[test] fn target_scales_with_fineness()    { assert_eq!(coin_target(900, 1000), Fx::from_permille(900)); }
#[test] fn base_falls_fast()                { assert_eq!(step_base(Fx::ONE, Fx::from_permille(270), Fx::from_permille(20), Fx::from_permille(200)), Fx::from_permille(800)); }
#[test] fn base_rises_slowly()              { assert_eq!(step_base(Fx::from_permille(500), Fx::ONE, Fx::from_permille(20), Fx::from_permille(200)), Fx::from_permille(520)); }
#[test] fn base_stops_at_the_target()       { assert_eq!(step_base(Fx::from_permille(990), Fx::ONE, Fx::from_permille(20), Fx::from_permille(200)), Fx::ONE); }
#[test] fn spread_is_five_points_at_half()  { assert_eq!(bond_spread(Fx::from_permille(500), Fx::from_permille(100)), Fx::from_permille(50)); }
#[test] fn full_credit_pays_no_spread()     { assert_eq!(bond_spread(Fx::ONE, Fx::from_permille(100)), Fx::ZERO); }
```

- [ ] **2단계:** 실행해 실패를 확인한다. `credibility_math.rs`를 구현하고 통과시킨다.
- [ ] **3단계: 실패하는 월드 테스트 작성** (`tests/credibility_state.rs`)

```rust
#[test] fn every_nation_starts_fully_credible()                 // base 1.0, bonus 0, 재정 신용도 1.0, fineness 1000
#[test] fn snapshot_is_taken_before_the_new_years_mint()        // 마지막 주에 지갑을 target − 10으로 설정: 새해의 조폐가 지갑을 채워도 새해가 지나면 deficit_years == 1
#[test] fn deficit_run_resets_on_a_sound_year()
#[test] fn clean_years_earn_the_bonus_up_to_a_tenth()           // 건전한 해 30년: bonus == min(30 × 5‰, 100‰)
#[test] fn coin_value_is_fineness_times_credibility()           // fineness 900, base 0.8 → 0.72
#[test] fn bond_interest_carries_the_spread()                   // face 5200, 재정 신용도 0.5: 주간 발생액 9 (4% + 5포인트)
#[test] fn company_bonds_carry_no_spread()
#[test] fn targets_follow_the_path_not_the_supply()             // 준비 단계에서 coin_supply를 10% 올려도 경로는 그대로: 모든 국가의 state_excess와 state_room은 불변
#[test] fn missed_payment_zeroes_the_fiscal_score()             // 연말에 state_behind: 재정 신용도는 0.2 하락; 주화 신뢰도는 불변
#[test] fn debt_alone_leaves_the_coin_at_full_value()           // 부채 비율 1.0, 적자 연도 4년, 순도 1000: 주화 신뢰도 1.0, coin_value 1.0, 재정 신용도는 1 미만
#[test] fn debasement_alone_leaves_the_spread_at_zero()          // 순도 900, 부채 없음, 적자 없음: 재정 신용도 1.0, 주간 발생액은 평범한 4%
#[test] fn credibility_is_saved_and_loaded()
```

- [ ] **4단계:** 실행해 실패를 확인한다. 컴포넌트, 연말 시스템, `update_credibility`, 가산 금리를 구현한다. 관문, 벤치, 보고서. 커밋한다.

### 작업 2: 표준 주화, 주화 품질, 환율

**목표:** 각 대륙의 표준 주화를 정하고, 그 화폐가 얼마나 좋은지 재고, 잃어버린 신뢰가 환율에 드러나게 한다. 표준 주화, 주화 품질, 통화 신뢰가 해마다 한 번 확정되고, 환율이 순도를 빼고 통화 신뢰에 대한 물가 지수를 쓰면 끝난다.

명세: S1–S5, S3b.

**파일:**
- 생성: `economy/standard_coin.rs`
- 수정: `economy/currency.rs`, `economy/currency_system.rs`, `economy/coinage_system.rs`, `economy/credibility_math.rs`
- 테스트: `tests/credibility_standard.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn quality(rows: &[(i64 /*circulating*/, Fx /*value*/)]) -> Fx;   // 가중 평균; 유통 주화가 없으면 Fx::ONE
pub fn premium(value: Fx, quality: Fx) -> Fx;                          // (value / quality).max(Fx::ONE)
// standard_coin.rs
pub fn refresh_standard(world: &mut WorldState, config: &SimulationConfig); // S1, S2, S3, S3b와 H5의 위험 가산 표시; 그해의 마지막 주조 단계 (S3a); StandardCoinChanged를 공표한다
pub struct StandardCoinChanged { pub continent: i32, pub issuer: i32, pub fineness: i32, pub year: i32 }
// currency.rs
pub fn trust(rows: &[(i64 /*유통*/, Fx /*발행국의 주화 신뢰도*/)]) -> Fx;   // credibility_math.rs; 가중 평균, Fx::ONE로 상한; 유통 주화가 없으면 Fx::ONE
pub fn update_rates(state: &mut CurrencyState, trust: &[Fx]);          // 유효 지수 = price_index / trust; 환율 = average(유효 지수) / 유효 지수
```

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn quality_is_the_weighted_value()          { /* (600, 1.0), (400, 0.72) → 0.888 */ }
#[test] fn empty_circulation_has_quality_one()
#[test] fn premium_never_under_one()                { /* value 0.72, quality 0.888 → 1.0; value 1.0, quality 0.9 → 1.111 */ }
#[test] fn standard_starts_at_the_lowest_numbered_nation()
#[test] fn standard_needs_a_minimum_share()         // 가치 1.1에 유통 주화의 4%인 행은 선택되지 않는다
#[test] fn standard_changes_only_past_the_margin()  // 경쟁 행의 가치가 40‰ 높으면 변화 없음; 60‰ 높으면 변화와 이벤트
#[test] fn trust_is_the_weighted_credibility()     { /* (600, 1.0), (400, 0.5) → 0.8; (100, 1.1) → 1.0 */ }
#[test] fn lost_trust_weakens_the_exchange_rate()   // 대륙 둘, 물가지수 둘 다 1.0, 통화 신뢰 1.0과 0.8 → 환율 1.125와 0.9
#[test] fn fineness_alone_does_not_move_the_rate()  // 순도 900인 행인데 발행국의 주화 신뢰도는 1.0, 주화 수 같음: 환율 불변
#[test] fn full_trust_leaves_rates_as_before()      // 통화 신뢰가 모두 1.0이면 환율은 4c 이전 공식과 같다
#[test] fn nationless_continent_has_quality_one()
#[test] fn standard_and_quality_hold_for_the_year() // 한 해 중간에 행의 비축 수가 바뀌어도 이들은 움직이지 않는다
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 2A: 비상 지출

**목표:** 순도 인하에 이유가 생기도록 실제 재정 수요를 만든다. 국가가 청구서를 치러야 하는 전쟁과 재해가 그것이다. 비상 사태가 확률로 시작해 그 햇수만큼 이어지고, 해마다 청구서가 초과분, 국채, 지갑의 순서로 치러지며, 남은 금액은 버려지고 기록되면 끝난다.

명세: X1–X6.

**파일:**
- 생성: `economy/emergency.rs`
- 수정: `economy/coinage_system.rs` (매년의 추첨), `agents/credit_system.rs` (매각), `agents/state_spending.rs` (순서), 시스템 등록, 설정 파일, `tests/common/credibility.rs`
- 테스트: `tests/credibility_emergency.rs`

**인터페이스:**
- 제공:

```rust
// emergency.rs
pub const EMERGENCY_STREAM: &str = "economy.emergency";
pub fn weekly_bill(target: i64, cost: Fx) -> i64;                              // target × cost / 52, 내림
pub fn split_bill(bill: i64, excess: i64, room: i64, wallet: i64) -> (i64, i64, i64, i64);
//   (초과분에서, 국채에서, 목표 아래로 내려가는 지갑에서, 지급하지 못한 몫); excess와 room은 max(_, 0)으로 취한다;
//   지갑 지급 <= wallet − 초과분 지급; 네 부분의 합은 bill이다
pub fn draw_emergencies(world: &mut WorldState, config: &SimulationConfig, year: i32);   // X1, 새해에 신뢰도보다 먼저; EmergencyStarted를 공표한다
pub fn pay_emergency_bills(...);                                               // X2–X4, 매주, 일반 국가 지출보다 먼저; weeks_left가 0이 되면 EmergencyEnded를 공표한다
pub struct EmergencyStarted { pub nation: i32, pub kind: u8, pub year: i32 }
pub struct EmergencyEnded { pub nation: i32, pub kind: u8, pub year: i32 }
// tests/common/credibility.rs
pub fn start_emergency(sim: &mut Simulation, nation: usize, weeks: i32);       // 테스트 준비: kind를 1로, weeks_left를 설정한다
```

- 국채 몫은 `sell_state_bonds`가 쓰는 호출(`BankReserve(nation)`로의 `raise`)로 조달한다. 매각이 모자라 조달하지 못한 몫은 지갑 몫으로 넘어간다. 매각이 막혀 있으면(신용 경색, `state_behind`) 한도는 0으로 센다. 지급되는 세 몫은 모두 `transfer_to_nation_town_wages`로 나간다.
- 국가별 통계: 초과분에서, 국채에서, 지갑에서 지급한 비상 지출과 지급하지 못한 몫(누적).

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn bill_examples()               { assert_eq!(weekly_bill(52_000, Fx::from_permille(300)), 300); }
#[test] fn split_examples() {
    assert_eq!(split_bill(300, 500, 0, 900), (300, 0, 0, 0));
    assert_eq!(split_bill(300, 100, 500, 900), (100, 200, 0, 0));
    assert_eq!(split_bill(300, 100, 50, 900), (100, 50, 150, 0));
    assert_eq!(split_bill(300, -40, 0, 120), (0, 0, 120, 180));
    assert_eq!(split_bill(300, 0, 0, 0), (0, 0, 0, 300));
}
#[test] fn rich_nation_pays_from_excess_and_sells_no_bond()
#[test] fn bonds_are_sold_before_the_wallet_goes_under_target()
#[test] fn blocked_sale_sends_the_bill_to_the_wallet()        // state_behind 설정: 국채 몫 0
#[test] fn bill_reaches_the_towns_and_conserves_coins()       // 도시의 임금 현금이 지급한 만큼 늘어난다; assert_conserved
#[test] fn emergency_ends_after_its_weeks_and_publishes_both_events()
#[test] fn no_second_emergency_while_one_lasts()
#[test] fn draws_use_their_own_stream()                       // 같은 시드, emergency.chance 0 대 50: 첫 해 동안 다른 모든 스트림의 추첨은 같다
#[test] fn sound_nation_survives_an_emergency_without_debasing()   // 지갑이 가득하고 부채 없음, 3년: 순도는 1000으로 유지된다 (작업 3이 만들어진 뒤에 사용한다; 그 전에는 deficit_years == 0만 확인한다)
#[test] fn poor_nation_reaches_deficit_years_and_full_debt()  // 빈 지갑으로 start_emergency: 2년 뒤 deficit_years == 2이고 국채가 시작 때보다 많다
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다(시드 1, 2, 3으로 30년 동안 비상사태가 얼마나 자주 시작되는지 포함). 커밋한다.

### 작업 3: 순도 인하와 다시 찍기

**목표:** 재정이 어려운 국가가 추가 주화를 얻으려고 주화의 순도를 낮출 수 있게 하되, 주화 신뢰도에 오래가는 대가를 치르게 한다. 순도 인하가 D1의 조건에서만 일어나고 하한 아래로는 내려가지 않으며, 옛 주화의 일부가 해마다 다시 찍혀 지갑으로 들어가고, 모든 단계 뒤에 공급 항등식이 성립하면 끝난다.

명세: D0–D8.

**파일:**
- 생성: `economy/debasement.rs`
- 수정: `economy/coinage_system.rs`, `economy/coinage.rs`, `economy/credibility_math.rs`, `tests/common/credibility.rs`
- 테스트: `tests/credibility_debasement.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn should_debase(deficit_years: i32, debt_ratio: Fx, limit_is_zero: bool, last_year_deep: bool, need_years: i32) -> bool;
//   deficit_years >= need_years && (debt_ratio >= 0.9 || (limit_is_zero && last_year_deep))
pub fn extra_pieces(coins: i64, old_fineness: i32, new_fineness: i32) -> i64;   // coins × old / new − coins, 내림
pub fn metal_value_for(share: i64, fineness: i32, standard: i32) -> i64;        // share × fineness / standard, 올림
// debasement.rs
pub fn decide(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D1, D7; 가산점을 0으로 만든다 (V4)
pub fn remint(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D3, D6
pub struct Debased { pub nation: i32, pub old_fineness: i32, pub new_fineness: i32, pub year: i32 }
// tests/common/credibility.rs
pub fn assert_supply_accounts(sim: &Simulation, what: &str);  // D4: 대륙별로 공급량 == 시작 + standard_minted + extra_pieces
pub fn press_nation(sim: &mut Simulation, nation: usize);     // 테스트 준비: 지갑을 비우고 작업 2A의 start_emergency를 3년간 호출한다
```

- `CoinageSystem`은 D0의 순서로 매년 단계를 실행한다. 4b의 주조는 `standard_minted`에 더한다. 표준 순도보다 낮은 국가는 자기 몫에 `metal_value_for(share, fineness, standard)`만큼의 금속을 쓴다(D2). 긴 테스트에서 4b의 `assert_on_or_under_path`는 `assert_supply_accounts`와 "표준 주조는 여유분 안에서만"으로 대체한다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn extra_pieces_examples()          { assert_eq!(extra_pieces(1000, 1000, 900), 111); assert_eq!(extra_pieces(1000, 900, 800), 125); assert_eq!(extra_pieces(5, 1000, 900), 0); }
#[test] fn debased_share_uses_less_metal()  { assert_eq!(metal_value_for(100, 900, 1000), 90); assert_eq!(metal_value_for(7, 900, 1000), 7); }
#[test] fn debase_rule_examples()           // (2, 0.9, false, false, 2) → true; (1, 1.0, ..) → false; (2, 0.89, false, true, 2) → false; (2, 0, true, true, 2) → true; (2, 0, true, false, 2) → false
#[test] fn pressed_nation_debases_one_step()                 // press_nation, 2년: 순도 1000 → 900, Debased가 한 번 공표된다
#[test] fn sound_nation_never_debases()                      // 30년, 몰아붙이지 않음: 모든 순도가 1000으로 유지된다 (시드 1; 도움 없이 순도를 낮추면 보고하고 준비 단계에서 지갑을 보충한다)
#[test] fn no_debasement_below_the_floor()                   // 20년간 몰아붙임: 순도는 400에서 멈춘다
#[test] fn remint_pays_the_extra_into_the_wallet()           // 자국 행 10_000 유통, 순도 1000, 새 순도 900: 2_000 회수, 지갑 +222, 새 행 +2_222, 옛 행 −2_000
#[test] fn remint_skips_hoarded_coins()                      // 같은 행인데 전부 비축: 회수 0, 지갑 불변
#[test] fn remint_leaves_other_nations_rows_alone()
#[test] fn supply_passes_the_path_only_by_extra_pieces()     // 몰린 국가 하나로 10년: 매년 assert_supply_accounts
#[test] fn nobody_mints_standard_coin_over_the_path()        // 공급량 > 목표인 동안: standard_minted 불변, 모든 국가의 비축 금속은 채굴한 만큼 늘어난다
#[test] fn debasement_drops_the_bonus_and_then_the_base()    // 가산점 0.1, 기본값 1.0, 900으로 한 단계: 가산점은 즉시 0; 기본값은 다음 새해에 0.9; 재정 신용도는 그 단계 자체로는 불변
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다(몰린 국가 스크립트로 `coinage_report` 포함). 커밋한다.

### 작업 4: 비축

**목표:** 화폐가 나빠질 때 가계와 플레이어가 좋은 주화를 유통에서 빼 두게 하고, 그것을 값이 있는 거래로 만든다. 비축이 자기 계정에 놓이고(주화 보존에는 세고 화폐 총량에서는 뺀다), 가계가 저축하기 전에 비축하며, 플레이어가 그해의 프리미엄에 수수료와 위험 가산을 더한 값으로 거래 은행에서 사고팔면 끝난다.

명세: H1–H6. 나눌 수 있다. 가계(Codex)와 플레이어의 명령(Claude)으로 나누고, `economy/hoards.rs`는 통합자의 몫이다.

**파일:**
- 생성: `economy/hoards.rs`, `commands/hoard.rs`
- 수정: `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs`, `economy/coinage.rs`, `economy/coinage_system.rs`, `agents/finance_system.rs`, `agents/ledger.rs` (보존 총량), `commands/player_command.rs`, `tests/common/credibility.rs`
- 테스트: `tests/credibility_hoards.rs`

**인터페이스:**
- 제공:

```rust
// hoards.rs
pub fn idle_money(world: &WorldState, config: &SimulationConfig, node: i32) -> i64;      // (가계의 현금 − bond_keep_weeks × desired).max(0)
pub fn household_hoarding(world: &mut WorldState, config: &SimulationConfig);            // H2–H4, 매주, 4a의 가계 정기예금과 펀드 투자보다 먼저
pub fn hoard_in(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;  // 저널 이체 + ledger_hoarded += ; 행의 유통 주화로 상한
pub fn hoard_out(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;
pub struct PlayerHoards { continent: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }   // "economy.player_hoards", 버전 1
pub struct HouseholdHoards { node: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }     // "economy.household_hoards", 버전 1
// 명령
PlayerCommand::BuyHoard { bank: i32, coins: i64 }                                   // 그 대륙의 표준 주화
PlayerCommand::SellHoard { bank: i32, issuer: i32, fineness: i32, coins: i64 }
// tests/common/credibility.rs
pub fn assert_hoard_identity(sim: &Simulation, what: &str);   // H1a: 대륙별로 Σ ledger_hoarded == Σ 비축 계좌 잔액 == Σ 보유분
```

- `BuyHoard`는 플레이어 노드의 무역은행 지점에서 이루어진다. 가격 = coins × 웃돈 × (`risk_markup[continent]`가 켜져 있으면 1 + 위험 가산), 둘 다 그해에는 고정; 수수료 = 가격 × 수수료 퍼밀. 다음 경우 통째로 거절한다. 행의 유통 주화가 coins보다 적을 때, coins가 은행의 자유 자본에 `hoard.bank_share_permille`을 곱한 값에서 이번 주에 이미 판 양을 뺀 값보다 클 때, 플레이어가 지불할 수 없을 때. 이체: `Player → Group(bank)`로 가격 + 수수료; 이어서 `hoard_in(Group(bank) → PlayerHoard)`.
- `SellHoard`: 은행의 자유 자본이 지급액보다 적으면 통째로 거절한다. 이체: `hoard_out(PlayerHoard → Group(bank))`; 이어서 `Group(bank) → Player`로 coins × 웃돈 − 수수료.
- `MoneyTotals::recompute`는 두 비축 계좌를 건너뛴다. `continent_money`(보존)는 이를 센다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn households_hoard_when_quality_is_low()          // 여윳돈 1000, 주화 품질 0.9, 500‰ → 50이 HouseholdHoard(node)로 이동
#[test] fn hoarding_runs_before_deposits_and_funds()       // 같은 주: 정기예금과 펀드 투자는 비축한 몫을 뺀 여윳돈을 본다
#[test] fn hoarding_lowers_new_lending_money()             // 주화 품질 0.8 대 1.0, 1년: 가계에서 오는 만기 구간 유입이 더 낮다
#[test] fn no_hoarding_at_full_quality()
#[test] fn best_rows_are_hoarded_first()
#[test] fn hoard_never_exceeds_a_rows_circulating_coins()
#[test] fn short_households_take_coins_back()              // 현금이 보유 기준보다 30 모자라고 비축이 50: 30이 돌아온다, 가치가 가장 낮은 행부터
#[test] fn hoards_empty_within_two_years_of_recovery()
#[test] fn hoards_are_conserved_but_not_published()        // assert_conserved; 공표하는 통화 총량은 비축한 만큼 줄어든다
#[test] fn hoard_identity_holds_every_turn()               // 몰린 국가 하나로 10년
#[test] fn player_buys_standard_coin_at_the_premium()      // 웃돈 1.111, 900 주화, 수수료 10‰: 999 + 9를 지불; PlayerHoard +900, 행의 비축 +900
#[test] fn near_debasement_adds_the_risk_markup()          // 적자 연도가 있고 부채 비율 0.8, 순도 1000인 국가: 매수 가격 × 1.1, 매도 가격은 불변
#[test] fn no_markup_when_nobody_can_debase()              // 몰린 국가가 최저 순도 하나뿐: 위험 가산 없음
#[test] fn buy_and_sell_in_one_year_loses_two_fees()
#[test] fn hoard_keeps_value_through_a_debasement()        // 웃돈 1.0에 매수; 순도 인하 뒤 매도하면 지불한 것보다 많이 받는다
#[test] fn refused_trade_moves_nothing()                   // 은행 자본 0: SellHoard → Err, PlayerHoard와 장부 불변
#[test] fn bank_sells_at_most_its_weekly_share()
#[test] fn hoard_trade_never_touches_the_guarantee_reserve()
#[test] fn player_without_a_company_may_hoard()
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 5: 재주조

**목표:** 국가에 되돌아갈 길을 준다. 국가가 자기 비용으로 나쁜 주화를 사들여 주화를 회복한다. 재주조가 충분한 준비를 갖춘 건전한 해가 지난 뒤에만 시작되고, 재주조된 행을 일대일로 교환하며(비축 포함), 주화 신뢰도가 회복된 수준에서 끝나면 끝난다.

명세: R1–R7, H7.

**파일:**
- 생성: `economy/recoinage.rs`
- 수정: `economy/coinage_system.rs`, `economy/credibility_math.rs`, `economy/hoards.rs`
- 테스트: `tests/credibility_recoinage.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn metal_needed(coins: i64, fineness: i32, standard: i32) -> i64;          // coins × (standard − fineness) / standard, 올림
pub fn coins_covered(metal_value: i64, fineness: i32, standard: i32) -> i64;   // metal_value × standard / (standard − fineness), 내림
// recoinage.rs
pub fn recoin(world: &mut WorldState, config: &SimulationConfig, year: i32);   // R1–R6; 매년의 세 번째 단계 (D0)
pub struct RecoinageStarted { pub nation: i32, pub year: i32 }
pub struct RecoinageCompleted { pub nation: i32, pub year: i32 }
```

- 금속은 4b의 `metal_for`로 비축 금속에서 꺼내 그 국가의 `minted_*` 카운터에 더한다. 그래서 4b의 금속 항등식이 유지된다. 주화는 순도가 낮아진 행에서 그 국가의 표준 행으로 옮겨가며, 비축된 주화와 그에 대응하는 보유분도 함께 간다(H7). `standard_minted`와 `extra_pieces`는 변하지 않는다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn metal_examples()                         { assert_eq!(metal_needed(1000, 900, 1000), 100); assert_eq!(metal_needed(7, 900, 1000), 1); assert_eq!(coins_covered(100, 900, 1000), 1000); assert_eq!(coins_covered(99, 900, 1000), 990); }
#[test] fn recoinage_waits_for_two_sound_years()
#[test] fn recoinage_waits_for_a_quarter_of_the_metal()
#[test] fn fineness_returns_to_standard_at_the_start()
#[test] fn lowest_fineness_is_recoined_first()
#[test] fn recoinage_changes_no_wallet_and_no_supply()       // 단계 전후로 모든 계정 잔액과 coin_supply가 같다
#[test] fn metal_identity_holds_through_a_recoinage()         // 4b assert_metal_identity
#[test] fn short_bullion_spreads_the_recoinage_over_years()
#[test] fn completion_restores_coin_credibility_to_seven_tenths()  // 기본값 0.4 → 0.7; 기본값 0.8은 그대로; clean_years 0
#[test] fn deficit_pauses_the_recoinage()
#[test] fn players_hoard_follows_the_recoinage()              // (nation, 900)의 보유분이 같은 수로 (nation, 1000)이 되고 팔 수 있다
#[test] fn pressed_then_sound_nation_goes_full_circle()       // 명세 7절의 스크립트: Debased → 지갑 이득 → 기본값 하락 → 가계 비축 → StandardCoinChanged → RecoinageStarted → RecoinageCompleted, 이 순서로
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 6: 신문, 통계, 뷰

**목표:** 화폐에 무슨 일이 일어나는지 플레이어에게 알린다. 일어난 달에 소식을 전하고 화면에 쓸 수치를 준다. 화폐 사건마다 국가 이름을 밝히는 제 종류의 기사가 하나씩 나오고, 화폐 카드와 비축 계수기가 보여 주는 모든 수치를 뷰 하나가 담으면 끝난다.

명세: N1, N2, 6.

**파일:**
- 생성: `views/credibility.rs`
- 수정: `stats/news.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts`, `views.rs`, `economy/credibility.rs`, `stats/publications.rs`, `examples/coinage_report.rs`
- 테스트: `tests/credibility_news.rs`, `tests/credibility_views.rs`, `tests/serde_roundtrip.rs` 확장

**인터페이스:**
- 제공:
  - `ArticleKind::Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`를 기존 종류 뒤에 덧붙여 저장된 번호의 의미가 유지되게 한다. 감정: 부정, 긍정, 긍정, 중립, 부정, 긍정. `Article`에 `nation: Option<i32>`를 추가한다. 이 여섯 종류는 값을 채우고(표준 주화 변경은 발행국), 다른 종류는 `None`으로 둔다.
  - 화폐 카드와 비축 계수기가 읽는 뷰. 수치는 명세 6절의 것이며, 비율에는 `Fx`를 쓴다.

```rust
// views/credibility.rs
pub struct CredibilityView {
    pub nations: Vec<NationCredibility>,
    pub continents: Vec<ContinentMoney>,
    pub player_hoards: Vec<HoardRow>,
    pub hoard_fee_permille: i32,
    pub risk_permille: i32,              // `risk_markup`이 true일 때 가산 폭
}
pub struct NationCredibility {
    pub nation: i32, pub continent: i32,
    pub coin: Fx, pub coin_target: Fx,   // 주화 신뢰도(기본 + 보너스)와 그 목표
    pub bonus: Fx,
    pub fiscal: Fx, pub fiscal_score: Fx,
    pub bond_spread: Fx,
    pub fineness: i32,
    pub deficit_years: i32, pub clean_years: i32,
    pub debased_this_year: bool,
    pub recoining: bool,
    pub emergency_kind: u8,              // 0 없음, 1 전쟁, 2 재해
    pub emergency_year: i32,             // 첫해는 1, 비상 사태가 없으면 0
    pub bill_from_excess: i64, pub bill_from_bonds: i64, pub bill_from_wallet: i64, pub bill_dropped: i64,   // 지난해 비상 청구서를 출처별로 나눈 값 (X3–X6)
    pub remint_gain: i64, pub recoin_metal: i64,   // 누적
}
pub struct ContinentMoney {
    pub continent: i32,
    pub standard_issuer: i32, pub standard_fineness: i32,
    pub standard_premium: Fx,            // 표준 주화 행의 그해 웃돈 (H5)
    pub quality: Fx, pub trust: Fx,
    pub risk_markup: bool,
    pub rows: Vec<MoneyRow>,
    pub over_path: i64,                  // 공급 − 경로 목표, 경로 이하이면 0
}
pub struct MoneyRow { pub issuer: i32, pub fineness: i32, pub circulating: i64, pub hoarded: i64, pub premium: Fx }
pub struct HoardRow { pub continent: i32, pub issuer: i32, pub fineness: i32, pub coins: i64, pub premium: Fx, pub value: i64 }   // value = 수수료를 떼기 전에 올해 판매가 치르는 값
pub fn credibility(ctx: ViewContext) -> CredibilityView;   // 다른 뷰가 받는 것과 같은 컨텍스트 타입
```

  - `Credibility`는 뷰에 필요하지만 상태에 없는 것을 더한다. 국가별로 `debased_this_year: Vec<u8>`과 지난해 청구서의 네 부분이다. 4c가 이 구역을 만들므로 구역 버전은 1로 둔다.
  - 매년 공표: 명세 6절의 국가별·대륙별 수치.
  - `coinage_report`는 작업 0에서 0으로 둔 열을 채운다. 주화 신뢰도, 재정 신용도, 순도, 추가 주화, 비축, 표준 주화, 주화 품질.

- [ ] **1단계:** 실패하는 테스트: `each_money_event_makes_one_article_of_its_kind`, `article_names_the_nation`, `old_article_kinds_keep_their_numbers`, `view_matches_the_state`, `hoard_value_uses_the_years_premium`, `emergency_year_counts_from_one`, `over_path_is_zero_on_or_under_the_path`, `view_round_trips_through_serde`.
- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 웹 타입 검사(`web/`에서 `npm run typecheck`)를 포함한 관문을 돌리고, 보고한다. 커밋한다.

웹 화면은 이 계획에 들어 있지 않다. 4a, 4b와 함께 쓰는 UI 계획에 넣는다.

### 작업 7: 측정, 조정, 기준 기록, 문서

**목표:** 4c가 긴 실행에서도 성립함을 증명하고, 건전한 국가는 벌받지 않고 압박받는 국가는 벌받음을 보이며, [Draft] 값 23개에 필요한 수치를 사용자에게 준다. 긴 테스트와 시나리오 테스트가 통과하고, 측정 보고서가 사용자에게 전달되고, 승인된 값이 적용되고, 기준 기록이 다시 만들어지고, 문서가 갱신되면 끝난다.

명세: 7.

**파일:**
- 수정: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, `engine/fixtures` 아래의 기준 기록
- 생성: `.superpowers/sdd/plan4c/measurement.md` (사용자용 `.ko.md` 포함), `engine/fes-sim/tests/credibility_long.rs`

- [ ] **1단계:** `tests/credibility_long.rs`: 시드 1, 2, 3으로 30년. 매 턴 `assert_conserved`, 4b의 `assert_ledger_matches_supply`, `assert_hoard_identity`; 매 새해 `assert_supply_accounts`와 4b의 `assert_metal_identity`. 이 작업의 나머지에 앞서 통과해야 한다.
- [ ] **2단계:** 세 시드로 스크립트 없이 `coinage_report`와 4a의 `finance_report`를 실행한다. 작업 0의 기준선 옆에 `measurement.md`를 쓴다. 시드와 국가별 비상사태·순도 인하·재주조 횟수, 순도 인하 없이 끝난 비상사태; 가계가 비축하는 동안 가계의 정기예금과 펀드 투자의 감소; 각각의 전후 물가 상승률, 주화 품질, 환율; 대륙의 표준 주조가 멈춰 있던 연수; 가계의 비축; 비축 거래에서 무역은행의 손익; 지급한 국채 가산 금리. 합격선이 아니라 관찰이다.
- [ ] **3단계: 사용자 관문.** 기획자가 측정 결과를, [초안] 값이나 `credit.state_debt_permille`을 바꾸자는 제안과 함께 사용자에게 가져간다. 사용자가 승인한 것만 적용한다. 변경이 있으면 1단계와 2단계를 다시 실행한다.
- [ ] **4단계:** 기준 기록을 다시 기록한다(`fes-golden record`). 모든 파일과 그 이유를 나열한다.
- [ ] **5단계:** 4c의 새 결정을 쓴다(DEC 번호는 4b 다음). 모든 값에 [초안]을 붙인다. 4b의 "경로를 넘지 않는다"가 이제 표준 주조에만 성립한다고 적는다. 시스템 문서, 데이터 형식(섹션 둘, 계정 종류 둘, 기사 종류 여섯, 키 스물세 개), CHANGELOG를 갱신한다.
- [ ] **6단계:** 에이전트 규칙 4절의 전체 관문, 벤치, Copilot의 푸시 전 관문. 기획자가 명세에 맞춰 `.superpowers/sdd/plan4c/review.md`를 쓴다. 이로써 플랜 4가 끝난다. 기획자가 플랜 2 기준선 목록(테스트 6개, Clippy 오류 81개)을 사용자와 논의한다.
- [ ] **7단계:** 커밋한다. 사용자의 승인이 있을 때만 푸시한다.
