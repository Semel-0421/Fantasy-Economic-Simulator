# 플랜 4b: 국가 주화, k% 경로, 귀금속 비축 — 구현 계획 (한국어 사본)

영문 원본은 `2026-12-13-finance-4b-coinage.md`이며 원본이 기준이다.

> **에이전트 작업자용:** 필수 하위 스킬: 이 계획을 작업 단위로 구현하려면 superpowers:subagent-driven-development 또는 superpowers:executing-plans를 사용한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다. 먼저 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 읽는다.

**목표:** 각 대륙의 주화 공급량이 고정된 k% 경로를 따르게 한다. 국가는 solith와 argen을 비축 금속으로 보유하고, 경로의 여유분만큼 주조하며, 나머지는 그대로 둔다. 주화는 발행국과 순도별 장부에 기록한다.

**구조:** 새 컴포넌트 `Coinage`가 국가별 금속, 대륙별 경로 목표, 주화 장부를 보관한다. 새 `CoinageSystem`은 `CurrencySystem` 바로 뒤에서 해마다 한 번 실행된다. `CurrencySystem`은 환율만 맡는다. 여유분의 분배와 금속 선택은 별도 파일의 순수 함수로 두며, 월드 없이 테스트한다. 주조 정책과 국제은행을 통한 신규 주화 배분은 삭제한다. 금속은 함수 하나, `Coinage::add_bullion`을 통해 국가의 비축에 들어온다. 4b에서 금속을 주는 것은 세계 설정뿐이며, 광산, 왕실의 선매, 구매가 이를 부르도록 더하는 것은 플랜 4m이다.

**기술 스택:** Rust(`engine/fes-sim`, `engine/fes-data`), 고정소수점 `Fx`, `stats/journal.rs`의 저널. 새 의존성은 없다.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-4b-coinage-design.md` (한국어: `.ko.md`). 아래의 규칙 id(M4, K2, C2a ...)는 명세의 것이다. `Docs/superpowers/specs/2026-12-13-finance-4m-precious-metals-design.md`(규칙 U1, U2, P4, P5, Y1, Y4)가 이를 수정한다. 금속은 solith와 argen이다.

## 전역 제약

- **[사용자 12-14]** 작업 순서, 작업을 묶은 패키지, 관문, 장기 테스트, 빼거나 옮긴 것은 `2026-12-14-plan4-execution.md`(한국어: `.ko.md`)가 정한다. 이 계획의 문장이 그와 다르면 그 파일을 따른다.
- 기준: 실행 파일의 패키지 A1(4a의 지갑 분리). 4b와 4m은 4a의 나머지와 나란히 한 브랜치에서 만든다. 작업 0에서 커밋을 고정한다.
- 4b에는 시작 보유 금속 뒤에 금속의 공급원이 없다. 그것은 플랜 4m이다. 주조가 계속되어야 하는 테스트는 설정 단계에서 비축 금속을 정한다. 배포 데이터는 그 때문에 바꾸지 않는다.
- 주조만이 주화를 만든다(DEC-061): `transfer(world, Account::Genesis, Account::BankReserve(nation), coins, TransferKind::Mint)`.
- 가격, 장부, 통계는 대륙 단위를 그대로 쓴다. `node_currency`는 바꾸지 않는다.
- 어떤 규칙, 이벤트, 명령, 반올림도 대륙의 주화 공급량을 경로 목표 위로 올려서는 안 된다.
- 산술: k, 비축 연수와 그 밖의 모든 비율은 정수 퍼밀(`i64`)이다. 공식은 `i128`로 곱하고 한 번만 나누며 내림한다. `coinage_split.rs`에는 `Fx`를 쓰지 않는다. `Fx::from_permille`은 1/65536 단위로 반올림하고 `Fx::mul_int`는 가장 가까운 값으로 반올림하므로, 그 뒤에 내림을 하면 1이 어긋난다(45,000이 44,997이 된다).
- 관문: 패키지를 커밋하기 전에 `2026-12-14-plan4-execution.md` 1절의 패키지 관문을 돌린다. 전체 테스트와 장기 테스트는 그 파일의 마일스톤에서 돌린다. 테스트 실패는 `Docs/superpowers/testing.md`의 목록에 비추어 판정한다. Clippy에는 이제 기준선 목록이 없다.
- 골든 해시 일치는 관문이 아니다. 기준 기록(fixture)은 실행 파일의 마일스톤에서만 다시 기록한다. 바이트를 고정한 테스트는 그 바이트를 바꾸는 작업에서 고치며, 보고서에 목록을 적는다.
- 동작 변경은 실패하는 집중 테스트에서 시작한다(에이전트 규칙 15). 벤치는 사용자가 요청할 때만 돌린다(에이전트 규칙 16). 아래 단계에 "벤치"라고 적혀 있어도 같다.
- [초안]으로 표시한 값은 사용자의 승인을 받아 작업 5에서만 바꾼다.
- `Assets/`, `Packages/`, `ProjectSettings/`는 건드리지 않는다. C# 패리티는 2026-11-15에 끝났다.
- 패키지마다 커밋 하나. 경로를 지정해(`git commit -- <paths>`) 공저자 트레일러와 함께 커밋한다. Antigravity의 검토와 사용자의 승인 없이는 푸시하지 않는다.
- 보고서: `.superpowers/sdd/plan4b/task-N-report.md`. 사용자에게 할 질문은 먼저 기획자에게 보낸다.

## 검토 초점

1. **국가가 없는 대륙.** 그곳에서는 주조가 없고, 비축 금속이 없으며, 경로 목표는 오르지 않고, 시작 주화는 발행국 −1로 기록되고, 0으로 나누는 일이 없다. 작업 1(`continent_without_nations_mints_nothing`)과 작업 2(`nationless_continent_is_booked_to_issuer_minus_one`)에서 테스트한다.
2. **solith만 있고 몫이 한 단위에 못 미치는 국가.** 몫이 70주화이고 argen이 없으면 주조하지 않고 다음으로 넘기지도 않는다. 비축 금속이 남은 채 공급량은 경로 아래에서 끝난다. 작업 1(`solith_only_nation_leaves_the_odd_coins_unminted`)에서 테스트한다.
3. **비축 금속 고갈.** 모든 국가의 비축 금속을 다 썼다면, 그 해의 주조량은 0이다. 경로 목표는 그래도 오르고, 가중치 합 0으로 나누지 않는다. 작업 1(`exhausted_metal_mints_nothing_and_does_not_panic`)에서 테스트한다.
4. **국가가 하나뿐인 대륙.** min(여유분, 자기 비축 금속의 주화 가치)를 받는다. 작업 1(`single_nation_takes_what_its_metal_allows`)에서 테스트한다.
5. **쓸 수 있는 지갑이 없을 때의 국제은행 보충.** 모든 국가의 사용 가능액이 0이면 아무것도 가져오지 않고 패닉도 없다. 작업 1(`refill_with_empty_wallets_takes_nothing`)에서 테스트한다.

---

## 파일 맵

| 파일 | 책임 |
|---|---|
| `engine/fes-sim/src/economy/coinage.rs` (신규) | `Coinage` 컴포넌트, 저장 섹션, `coin_value`, `add_bullion`(세계 시작 뒤 국가가 금속을 얻는 유일한 곳) |
| `engine/fes-sim/src/economy/coinage_split.rs` (신규) | 순수 함수: `split_room`, `metal_for`, `bullion_target`, `start_bullion` |
| `engine/fes-sim/src/economy/coinage_system.rs` (신규) | `CoinageSystem`: 해마다 경로 단계 진행, 주조; `NationMinted` |
| `engine/fes-sim/src/economy/currency.rs`, `currency_system.rs` | 금속 비축, 배수, `mint_year`를 잃는다. 환율은 유지 |
| `engine/fes-sim/src/agents/banks.rs`, `bank_system.rs` | `distributed_supply`와 `distribute_minted`를 잃는다. 보충은 비례 배분 |
| `engine/fes-sim/src/agents/policy.rs`, `policy_system.rs`, `commands/licenses.rs`, `event_record.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts` | 주조 정책을 잃는다 |
| `engine/fes-sim/src/agents/seeding.rs`, `agents/mod.rs` | `seed_money` 뒤에 주화 체계를 설정한다 |
| `engine/fes-data/src/config/{fields,defaults,prices_and_currency,parity}.rs` | 새 키 다섯 개; `mint_rate_per_year`, `initial_gold_reserve`, `initial_silver_reserve`, `coins_per_gold_unit`, `coins_per_silver_unit`은 제거하고, 다른 곳에서 읽지 않으면 `currency_endowment_spread_permille`도 제거 |
| `engine/fes-sim/src/views.rs`, `views/publications.rs`, `stats/office.rs` | 명세 6절의 수치 |
| `engine/fes-sim/tests/coinage_*.rs`, `tests/common/coinage.rs` (신규) | 작업별로 이름 붙인 테스트 |

설정 키:

| 키 | 값 | 출처 |
|---|---|---|
| `currency.k_permille` | 30 | [초안] |
| `coinage.coins_per_solith` | 100 | [초안], 명세 M1 |
| `coinage.coins_per_argen` | 80 | [초안], 명세 M1 |
| `mint.bullion_years_permille` | 1500 | [초안], 명세 M2 |
| `currency.standard_fineness_permille` | 1000 | 명세 L4 |

공유 이름:

```rust
// economy/coinage.rs — 컴포넌트 키 "economy.coinage", 버전 1
pub struct Coinage {
    // 국가 인덱스별; 금속 0 = solith, 1 = argen
    pub start: [Vec<i64>; 2],      // 세계 시작 시 비축 금속 (M2)
    pub bullion: [Vec<i64>; 2],
    pub received: [Vec<i64>; 2],   // add_bullion으로 들어온 금속
    pub struck: [Vec<i64>; 2],     // 주화로 주조한 금속
    pub struck_last_year: [Vec<i64>; 2], pub minted_last_year: Vec<i64>,
    // 대륙별
    pub path_target: Vec<i64>,
    // 주화 장부 행 (작업 2)
    pub ledger_continent: Vec<i32>, pub ledger_issuer: Vec<i32>, pub ledger_fineness: Vec<i32>, pub ledger_coins: Vec<i64>,
}
pub const NO_ISSUER: i32 = -1;
pub const SOLITH: usize = 0;
pub const ARGEN: usize = 1;
```

---

### 작업 0: 기준 고정과 기준선 기록

> **[사용자 12-14]** 패키지 B1. 작업 1~3과 함께 한다. 예제는 패키지의 첫 단계로, 주화 코드를 쓰기 전에 쓰고 한 번 돌린다. 전체 테스트는 돌리지 않는다.

**목표:** 이 계획이 시작하는 정확한 커밋과 그 시점의 화폐 증가 방식을 알아 두어, 경로의 효과를 측정할 수 있게 한다. 기준 커밋, 기준선 실패 목록, 기준선 보고서(4b가 더하는 항목의 열은 0으로 둔다)가 기록되면 끝난다.

**파일:**
- 생성: `.superpowers/sdd/plan4b/baseline.md`, `engine/fes-sim/examples/coinage_report.rs`, `engine/fes-sim/tests/common/coinage.rs`

**인터페이스:**
- 제공: `cargo run --release --example coinage_report -- --data ../data/free --seeds 1,2,3 --years 30`은 시드, 대륙, 연도별로 주화 공급량, 그해의 증가량, 발표된 인플레이션, 연말 각 국가의 지갑(`BankReserve`)을 출력한다. 작업 4에서 더하는 열(경로 목표, 격차, 비축 금속, 발행국별 주화)은 지금은 0으로 출력한다.

- [ ] **1단계:** 플랜 4a가 끝난 커밋을 기획자와 확인한다. 그 커밋에서 `claude/plan4b-impl` 브랜치(Codex가 만들면 `codex/`)를 만들고, 커밋 id를 `baseline.md` 맨 위에 적는다.
- [ ] **2단계:** 명세 8절의 모든 심볼을 그 커밋에서 다시 확인하고, 바로잡은 목록을 `baseline.md`에 쓴다. 파일 맵에 적힌 이음새가 사라졌다면 멈추고 기획자에게 보고한다.
- [ ] **3단계:** 기존 상태로 `coinage_report.rs`를 쓴다. 이것과 관문을 실행하고, 표와 관문 결과 줄을 `baseline.md`에 붙인다.
- [ ] **4단계:** 예제와 빈 헬퍼 모듈을 커밋한다.

### 작업 1: 국가별 금속, 경로, 주조

> **[사용자 12-14]** 패키지 B1은 작업 0~3을 한 커밋으로 만든다. `mint_rate_multiplier`는 읽기를 멈추는 그 커밋에서 없앤다.

**목표:** 재량에 따른 주조를 고정 경로로 바꾼다. 한 대륙의 주화 공급은 각 국가가 보유한 비축 금속으로 해마다 k만큼만 늘 수 있고 그보다 빠르게는 늘 수 없다. 주조가 연 1회 실행되고, 경로 목표와 비축 금속까지만 찍으며, 새 주화가 주조한 국가의 지갑으로 들어가면 끝난다.

명세: M1–M5, K1–K4, C1–C7, R3.

**파일:**
- 생성: `economy/coinage.rs`, `economy/coinage_split.rs`, `economy/coinage_system.rs`
- 수정: `economy/mod.rs`, `economy/currency.rs`, `economy/currency_system.rs`, `agents/banks.rs`, `agents/bank_system.rs`, `agents/seeding.rs`, `agents/mod.rs`, `pipeline.rs` 또는 시스템을 등록하는 모듈, `fes-data` 설정 파일 네 개
- 테스트: `tests/coinage_split.rs`, `tests/coinage_mint.rs`, `tests/common/coinage.rs`; `tests/systems_banks.rs`(주조된 주화의 배분)와 `tests/start_money.rs`(`distributed_supply`)를 다시 쓴다

**인터페이스:**
- 제공:

```rust
// coinage_split.rs
/// C2a. 항목마다 몫 하나를 돌려준다. Σ 몫 <= room; share[i] <= caps[i]; 가중치 0은 0을 받는다.
pub fn split_room(room: i64, weights: &[i64], caps: &[i64]) -> Vec<i64>;
/// C3, C4. (solith 단위, argen 단위)를 돌려준다. solith*par_s + argen*par_a <= share, 가진 양을 넘지 않는다.
pub fn metal_for(share: i64, solith: i64, argen: i64, par_s: i64, par_a: i64) -> (i64, i64);
/// M2. path_target × k × years ÷ (1_000_000 × nations), i128로 계산해 한 번만 내림한다. k와 years는 퍼밀이며, nations가 0이면 0.
pub fn bullion_target(path_target: i64, k: i64, nations: i64, years: i64) -> i64;
/// M2. (solith 단위, argen 단위): 목표 가치의 절반씩을 각 금속으로, 정수 단위로 내림한다.
pub fn start_bullion(target: i64, par_s: i64, par_a: i64) -> (i64, i64);

// coinage.rs
impl Coinage {
    pub fn new(nation_count: usize, continent_count: usize) -> Self;
    /// M2: 세계 시작 뒤 국가가 금속을 얻는 유일한 곳. 비축 금속과 received를 올린다. 플랜 4m이 이를 `add_fine`으로 바꾸고 `received`를 `bought`와 `melted`로 나눈다. 둘 중 하나를 쓰는 4b의 테스트는 거기서 다시 쓴다.
    pub fn add_bullion(&mut self, nation: usize, metal: usize, units: i64);
    pub fn bullion_value(&self, nation: usize, par: [i64; 2]) -> i64;
}
/// 에이전트 설정에서 `seed_money` 바로 뒤에 호출한다. path_target[c] = coin_supply[c]로 두고 모든
/// 국가에 시작 보유 금속을 준다(M2). 난수열은 쓰지 않는다.
pub fn set_up_coinage(world: &mut WorldState, config: &SimulationConfig, seed: u64);

// coinage_system.rs — id "economy.coinage", SimPhase::Finance, 순서 sim_order::DEFAULT + 1
pub struct CoinageSystem;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NationMinted { pub nation: i32, pub continent: i32, pub year: i32, pub coins: i64, pub solith: i64, pub argen: i64 }
// CurrencyMinted는 `pub coins: i64`(그 대륙의 연간 합계)를 더하고, CoinageSystem이 발행한다.

// tests/common/coinage.rs
pub fn assert_metal_identity(sim: &Simulation, what: &str);   // M4, 모든 국가와 금속
pub fn assert_on_or_under_path(sim: &Simulation, what: &str); // K4, 모든 대륙
```

- `CoinageSystem`의 연간 순서(새해, turn > 0). 국가가 하나 이상인 대륙마다: 목표를 올린다(K2); 여유분을 구한다(K3); 각 국가의 비축 금속 주화 가치를 가중치로, 그 값을 상한으로 두고 `split_room`을 돌린다(C1); 국가마다 몫에 `metal_for`를 적용한 뒤, 한 함수 안에서 비축 금속에서 금속을 꺼내 `struck`에 더하고, `coin_supply`를 올리고, 이체를 저널에 기록하고(C7), `NationMinted`를 발행한다.
- 여기서 삭제하는 것: `CurrencyState.gold_reserve`, `silver_reserve`; `mint_rate_multiplier`는 작업 3까지 남지만 더는 읽지 않는다; `CurrencyModel::mint_year`; `BankState.distributed_supply`; `BankSystem::distribute_minted`. `CurrencyState`와 `BankState`는 새 섹션 버전을 받는다. 파일 맵의 설정 행에 적힌 설정 키도 함께 사라진다.
- `refill_international`: 필요액은 대륙의 국가들에서 `BankState::spendable`에 비례해 가져오되, 각 국가는 자기 사용 가능액까지만 낸다. 나눗셈의 나머지는 사용 가능액이 가장 큰 국가에서 가져오고, 같으면 번호가 낮은 쪽이다.

- [ ] **1단계: 실패하는 순수 함수 테스트 작성** (`tests/coinage_split.rs`)

```rust
#[test] fn split_follows_weights_when_no_cap_binds()   { assert_eq!(split_room(100, &[60, 40], &[60, 40]), vec![60, 40]); }
#[test] fn freed_room_goes_to_the_uncapped()           { assert_eq!(split_room(100, &[90, 10], &[30, 100]), vec![30, 70]); }
#[test] fn remainder_goes_to_largest_weight_lowest_id(){ assert_eq!(split_room(10, &[1, 1, 1], &[9, 9, 9]), vec![4, 3, 3]); }
#[test] fn zero_weights_get_nothing()                  { assert_eq!(split_room(10, &[0, 0, 0], &[5, 5, 5]), vec![0, 0, 0]); }
#[test] fn room_beyond_all_caps_is_left()              { assert_eq!(split_room(100, &[1, 1], &[10, 20]), vec![10, 20]); }
#[test] fn single_entry_is_capped()                    { assert_eq!(split_room(50, &[20], &[20]), vec![20]); }
#[test] fn solith_only_cannot_make_odd_coins()         { assert_eq!(metal_for(70, 5, 0, 100, 80), (0, 0)); }
#[test] fn argen_covers_a_small_share()                { assert_eq!(metal_for(270, 5, 100, 100, 80), (0, 3)); }
#[test] fn both_metals_in_the_proportion_held()        { assert_eq!(metal_for(2500, 20, 10, 100, 80), (17, 10)); }
#[test] fn argen_running_out_leaves_the_rest()         { assert_eq!(metal_for(890, 5, 5, 100, 80), (4, 5)); }
#[test] fn solith_fills_what_argen_cannot()            { assert_eq!(metal_for(95, 5, 1, 10, 80), (5, 0)); }   // 주조 평가 10과 80은 C3의 마지막 단계에 닿기 위한 것일 뿐이다
#[test] fn share_over_the_bullion_takes_all_of_it()    { assert_eq!(metal_for(9000, 20, 3, 100, 80), (20, 3)); }
#[test] fn bullion_target_example()                    { assert_eq!(bullion_target(5_000_000, 30, 5, 1500), 45_000); assert_eq!(bullion_target(1_000_001, 30, 7, 1500), 6_428); assert_eq!(bullion_target(5_000_000, 30, 0, 1500), 0); }
#[test] fn start_bullion_is_half_in_each_metal()       { assert_eq!(start_bullion(45_000, 100, 80), (225, 281)); }
```

- [x] **2단계**(`claude/plan4-prep`에서 끝남)**:** `coinage_split.rs`가 있는 상태에서 `cargo test -p fes-sim --all-features --test integration coinage_split::`가 통과한다.
- [ ] **3단계: 실패하는 월드 테스트 작성** (`tests/coinage_mint.rs`)

```rust
#[test] fn every_nation_starts_with_its_bullion_target()                // bullion == start_bullion(bullion_target(시작 공급량, k, 국가 수, 1500‰), 100, 80); start == bullion; received와 struck는 0
#[test] fn path_starts_at_the_seeded_supply_not_the_config_value()      // 턴 0에서 path_target[c] == coin_supply[c]
#[test] fn target_steps_by_k_each_year()                                // k 30‰, 시작 T: 1년 뒤 == T + T*30/1000 (내림); 2년째도 그 값에서 같은 식
#[test] fn supply_never_passes_the_path()                               // 30년, 시드 1..=3: 매 턴 assert_on_or_under_path   // [사용자 12-14] 따로 만들지 않는다. 장기 테스트 파일의 단언으로 넣는다(실행 파일 3절)
#[test] fn metal_identity_holds_every_year()                            // 30년, 시드 1..=3: 매 새해 start + received − struck == bullion   // [사용자 12-14] 따로 만들지 않는다. 장기 테스트 파일의 단언으로 넣는다(실행 파일 3절)
#[test] fn new_coins_land_in_the_minting_nations_wallet()               // BankReserve(n)이 NationMinted.coins만큼 오른다; InternationalReserve는 Genesis에서 받지 않는다
#[test] fn metal_without_room_stays_as_bullion()                        // 기본값으로 1년: 주조 뒤에도 모든 국가가 비축 금속을 가진다
#[test] fn supply_reaches_the_target_while_bullion_lasts()              // 설정 단계에서 비축 금속을 여유분의 2배로: 주조 뒤 목표 − 공급량 < 국가 수 × 100
#[test] fn added_bullion_is_minted_at_the_next_mint()                   // 비축 금속 0, 이어서 add_bullion(n, SOLITH, 10): 다음 주조에서 n이 1,000주화를 주조한다; received == 10
#[test] fn exhausted_metal_mints_nothing_and_does_not_panic()           // 모든 곳에서 비축 금속 0: 주조 0, 목표는 그래도 오른다
#[test] fn solith_only_nation_leaves_the_odd_coins_unminted()           // 국가 하나, argen 0, 여유분 70: 공급량 그대로, 비축 금속 그대로
#[test] fn single_nation_takes_what_its_metal_allows()
#[test] fn continent_without_nations_mints_nothing()                    // 목표는 오르지 않는다; 비축 금속이 없다
#[test] fn refill_is_pro_rata_to_what_wallets_can_spend()               // 사용 가능액 300과 100, 필요액 40 → 30과 10
#[test] fn refill_with_empty_wallets_takes_nothing()
#[test] fn coins_are_conserved_and_saved()                              // 5년 동안 매 턴 assert_conserved; assert_saved_and_loaded
```

- [ ] **4단계:** 실행하면 모두 실패한다. 설정 키, `Coinage`, `set_up_coinage`, `CoinageSystem`을 더한다. 통화 모델과 은행 시스템에서 주조를 걷어내고 보충을 바꾼다.
- [ ] **5단계:** 옛 흐름을 고정했던 테스트를 다시 쓰고, 보고서에 목록을 적는다.
- [ ] **6단계:** 관문과 벤치를 돌린다. `coinage_report`를 실행해 보고서에 기준선과 나란히 놓는다. 커밋한다.

### 작업 2: 주화 장부와 가치 함수

**목표:** 모든 주화를 누가 어떤 순도로 발행했는지 기록해, 4c가 좋은 주화와 나쁜 주화를 가려낼 수 있게 한다. 한 대륙의 장부 행을 합하면 매 턴 그 대륙의 주화 공급과 같고, 가치 함수가 각 행에 가치를 매기면 끝난다.

명세: L1–L5.

**파일:**
- 수정: `economy/coinage.rs`, `economy/coinage_system.rs`
- 테스트: `tests/coinage_ledger.rs`, `tests/common/coinage.rs`

**인터페이스:**
- 사용: `Coinage`, 작업 1의 단일 주조 함수.
- 제공:

```rust
impl Coinage {
    pub fn book(&mut self, continent: i32, issuer: i32, fineness: i32, coins: i64); // 행에 더하며, 없으면 만든다; 행은 (continent, issuer, fineness) 순으로 정렬 유지
    pub fn issued(&self, continent: i32) -> i64;                                     // 그 대륙 행의 coins 합
    pub fn rows(&self, continent: i32) -> impl Iterator<Item = (i32, i32, i64)> + '_; // (issuer, fineness, coins)
}
/// L5: 계정 단위로 본 주화 한 개의 가치. 4b에서는 모든 행에 대해 Fx::ONE을 돌려준다.
pub fn coin_value(issuer: i32, fineness: i32) -> Fx;
pub fn assert_ledger_matches_supply(sim: &Simulation, what: &str);  // tests/common/coinage.rs, L2
```

- `set_up_coinage`는 시작 공급량을 그 대륙의 국가들에 표준 순도로 고르게 기록하고, 나머지는 번호가 가장 낮은 국가에 준다. 국가가 없는 대륙은 `NO_ISSUER`로 기록한다(L3). 주조 함수는 각 국가의 신규 주화를 기록한다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn start_supply_is_booked_evenly_to_the_nations()                // 국가 3개, 공급량 S: 행마다 S/3, 행 0은 S % 3을 더 가진다
#[test] fn nationless_continent_is_booked_to_issuer_minus_one()
#[test] fn ledger_equals_supply_every_turn()                             // 30년, 시드 1..=3   // [사용자 12-14] 따로 만들지 않는다. 장기 테스트 파일의 단언으로 넣는다(실행 파일 3절)
#[test] fn minted_coins_are_booked_to_their_issuer()                     // 행(issuer n)이 NationMinted.coins만큼 늘어난다
#[test] fn every_row_has_the_standard_fineness()
#[test] fn every_coin_is_worth_one_unit()                                // 모든 행에서 coin_value(i, f) == Fx::ONE. 플랜 4c 작업 1이 이 함수를 바꾸고 이 테스트를 다시 쓴다
#[test] fn ledger_is_saved_and_loaded()
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 3: 주조 정책 삭제

**목표:** 주조를 정치에서 떼어 낸다. 어떤 로비나 정책도 주조량을 바꿀 수 없다. 주조 정책, 그 로비 경로와 이벤트가 엔진, 저장 파일, 웹 타입에서 사라지고, 그것을 고정하던 테스트가 규칙과 함께 다시 쓰이거나 삭제되면 끝난다.

명세: R1, R2, R4, R5.

**파일:**
- 수정: `agents/policy.rs`, `agents/policy_system.rs`, `commands/licenses.rs`, `economy/currency.rs`, `event_record.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts`, `tests/systems_finance_c.rs`, `tests/web_fixtures.rs`
- 테스트: `tests/coinage_policy.rs`

**인터페이스:**
- 삭제: `POLICY_MINTING`, `PolicyState.mint_step`, `Votes.mint`, `Votes.mint_total`, `decide_minting`, `minting_opposition`, `MintingPolicyChanged`, `CurrencyState.mint_rate_multiplier`. `FinanceState.published_inflation`은 남긴다(뷰가 읽는다).
- 남는 정책 종류는 번호를 유지하며, 3은 비워 둔다. 로비 명령의 상한은 남은 종류 중 가장 큰 번호다. `PolicyState`와 `CurrencyState`는 새 섹션 버전을 받는다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn lobbying_for_minting_is_an_unknown_policy()      // Lobby { policy: 3, .. } → 정책 99와 같은 오류; 플레이어에게서 주화가 나가지 않는다
#[test] fn other_policies_keep_their_numbers()              // 통행료 0.., 면허 상품: 각각에 로비하면 여전히 성공한다
#[test] fn policy_review_publishes_no_minting_event()       // 10년: 이벤트 기록에 삭제된 종류의 이벤트가 없다
#[test] fn no_metal_is_dug_as_a_number()                    // 10년: 모든 국가와 금속에서 received == 0이고 오르는 비축 금속 수치가 없다
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고(삭제한 뒤 컴파일러가 가리키는 사용처를 모두 고친다), 웹 타입 검사(`web/`에서 `npm run typecheck`)를 포함한 관문을 돌리고, 보고한다. 커밋한다.

### 작업 4: 통계와 뷰

> **[사용자 12-14]** 패키지 B4. 작업 5의 5단계, 4m 작업 6과 7, 그리고 `coinage` 뷰를 웹으로 옮기는 일(UI 계획 작업 6의 엔진 부분)과 함께 한다.

**목표:** 경로, 공급, 각 국가의 금속을 통계국과 화면에 보여 준다. `CoinageView`가 주화 상태와 일치하고 한 대륙의 발행 행을 합하면 공급과 같으면 끝난다.

명세: 6.

**파일:**
- 수정: `views.rs`, `views/publications.rs`, `stats/office.rs`, `examples/coinage_report.rs`
- 테스트: `tests/coinage_views.rs`, `tests/serde_roundtrip.rs` 확장

**인터페이스:**
- 제공:

```rust
pub struct CoinageView {
    pub continents: Vec<ContinentCoinage>,  // path_target, coin_supply, gap (목표 − 공급량), issued: Vec<IssuedRow { issuer, fineness, coins }>
    pub nations: Vec<NationCoinage>,        // nation, continent, bullion_solith, bullion_argen, bullion_target, struck_solith, struck_argen (지난해), minted_coins (지난해)
}
```

- 해마다 발표한다: 대륙별로 경로 목표, 공급량, 격차, 발행국별 주화; 국가별로 비축 금속과 그 목표, 주조에 쓴 금속, 주조한 주화.
- `coinage_report`는 작업 0의 0 열을 채우고, 대륙마다 경로 아래에서 끝난 첫 해를 출력한다.

- [ ] **1단계:** 실패하는 테스트: `view_matches_the_coinage_state`, `issued_rows_sum_to_the_supply`, `view_round_trips_through_serde`.
- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문을 돌리고, 보고한다. 커밋한다.

웹 화면은 이 계획에 없다. 4a와 함께 쓰는 UI 계획에 들어간다.

### 작업 5: 측정, 조정, 기준 기록, 문서

> **[사용자 12-14]** `coinage_long.rs`는 만들지 않는다. 그 단언은 패키지 B1에서 쓰는 `tests/money_long.rs`에 넣는다. 2~4단계와 6~7단계는 4b만 따로 하지 않는다. 5단계는 패키지 B4에서 한다.

**목표:** 30년 동안 공급이 경로 이하에 머무름을 증명하고, 광산을 연결하기 전(플랜 4m)에 경로와 비축 금속이 어떻게 움직이는지 사용자에게 보여 준다. 긴 테스트가 시드 3개에서 통과하고, 측정 보고서가 사용자에게 전달되고, 기준 기록이 다시 만들어지고, 문서가 갱신되면 끝난다.

명세: 7.

**파일:**
- 수정: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/systems/SYS_INTEREST_GROUPS.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, `engine/fixtures` 아래의 기준 기록
- 생성: `.superpowers/sdd/plan4b/measurement.md` (+ 사용자용 `.ko.md`), `engine/fes-sim/tests/coinage_long.rs`

- [ ] **1단계:** `tests/coinage_long.rs`: 30년, 시드 1, 2, 3; 매 턴 `assert_conserved`, `assert_ledger_matches_supply`, `assert_on_or_under_path`; 매 새해 `assert_metal_identity`. 이 작업의 나머지에 앞서 통과해야 한다. 같은 경계를 주조마다도 단언한다: Δ 공급 <= max(단계 뒤의 경로 목표 − 주조 전 공급, 0). 매 턴의 경계가 더는 성립하지 않는 플랜 4c는 표준 주조에 이 형태를 남긴다. 플랜 4c는 비상사태를 끄고 일반 순도 인하가 일어날 수 없게 한 채로 이 테스트를 돌린다. 어느 쪽이든 경로 위로 주화를 더하기 때문이다.
- [ ] **2단계:** 세 시드에서 `coinage_report`와 4a의 `finance_report`를 실행한다. 작업 0의 기준선 옆에 `measurement.md`를 쓴다: 연도별 경로와 공급량, 국가별 비축 금속, 경로 아래로 처음 내려간 해, 인플레이션, 각 국가의 지갑과 지갑 초과분(국가들이 서로 얼마나 벌어지는지), k 옆에 실질 생산(생산한 상품을 1년차 가격으로 평가)의 연간 증가율(`coinage_report`에 이 열이 더해진다). 합격선이 아니라 관찰 기록이다.
- [ ] **3단계: 사용자 관문.** 기획자가 측정 결과를 사용자에게 가져간다. 4b만으로는 시작 보유 금속을 다 쓴 뒤(약 1년 반) 공급이 경로를 벗어나며, 보고서는 첫 줄들에서 이를 밝힌다. k, 주조 평가, 보유 목표는 여기서가 아니라 플랜 4m의 측정 뒤에 조정한다. 사용자가 승인한 것만 적용하며, 바뀐 뒤에는 1단계와 2단계를 다시 실행한다.
- [ ] **4단계:** 기준 기록을 다시 기록한다(`fes-golden record`). 모든 파일과 그 이유를 목록으로 적는다.
- [ ] **5단계:** 4b의 새 결정(4a 다음 DEC 번호)을 쓰고, k, 주조 평가, 보유 목표에 [초안]을 붙인다. DEC-042의 주조 분배와 DEC-058, DEC-060의 주조 관련 부분은 대체됨으로 표시한다. 시스템 문서 둘, 데이터 형식(새 섹션, 새 키와 삭제된 키, 삭제된 정책 종류), CHANGELOG를 갱신한다.
- [ ] **6단계:** 에이전트 규칙 4절의 전체 관문, Antigravity의 푸시 전 검토. 기획자가 명세에 맞춰 `.superpowers/sdd/plan4b/review.md`를 쓴다.
- [ ] **7단계:** 커밋한다. 사용자의 승인이 있을 때만 푸시한다.
