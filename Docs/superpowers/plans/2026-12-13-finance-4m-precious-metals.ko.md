# 플랜 4m: 귀금속 — 광산, 채굴권, 선매권, 보물, 연금술 — 구현 계획 (한국어 사본)

영문 원본은 `2026-12-13-finance-4m-precious-metals.md`이며 원본이 기준이다.

> **에이전트 작업자용:** 필수 하위 스킬: 이 계획을 작업 단위로 구현하려면 superpowers:subagent-driven-development 또는 superpowers:executing-plans를 사용한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다. 먼저 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 읽는다.

**목표:** 광산이 캐는 솔리스와 아르젠으로 각 국가의 귀금속 비축을 채운다. 국가는 채굴권을 주고 할당량을 정하며, 왕실은 자기 땅의 금속을 선매하고, 조폐국은 필요한 나머지를 시장에서 사며, 원금속, 보석류, 식기는 보물로 보관되어 조폐국에 팔 수 있고, 시대 4의 연금술은 솔리스를 만든다.

**구조:** 새 컴포넌트 세 개가 새 상태를 보관한다. `MiningRights`(채굴권과 할당량), `Treasure`(가계, 귀족, 왕실이 보관하는 금속과 세공품), `MetalFlows`(물리적 수지의 세계 카운터)이다. 4b의 `Coinage`는 열이 더 늘어난다. 금속은 `Coinage::add_fine`을 통해서만 국가의 비축 금속에 들어오며, 호출하는 곳은 두 군데이다. 생산 작업의 선매 단계와, 수도 시장에서 사는 주간 `MintBidSystem`이다. 시장 로트는 귀족과 국가가 소유할 수 있어서 둘 다 팔 수 있다. 모든 공식은 한 파일의 순수 함수로 두고, 정수 퍼밀로 계산하며, 월드 없이 테스트한다. 어느 단계도 주화를 만들거나 없애지 않는다.

**기술 스택:** Rust(`engine/fes-sim`, `engine/fes-data`), `stats/journal.rs`의 저널, `data/fullscale`과 `data/free`의 데이터. 새 의존성은 없다.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-4m-precious-metals-design.md` (한국어: `.ko.md`). 아래의 규칙 id(G4, P3a, W5 ...)는 명세의 것이다. 규칙 U1, U2, P4, P5, Y1은 수정된 플랜 4b가, 규칙 C1–C4는 수정된 플랜 4c가 만든다.

## 전역 제약

- **[사용자 12-14]** 작업 순서, 작업을 묶은 패키지, 관문, 장기 테스트, 빼거나 옮긴 것은 `2026-12-14-plan4-execution.md`(한국어: `.ko.md`)가 정한다. 이 계획의 문장이 그와 다르면 그 파일을 따른다.
- 기준: 같은 브랜치에서 4b의 패키지가 끝난 커밋(실행 파일의 B 갈래). 플랜 4c는 이 갈래와 플랜 4a를 합친 마일스톤 M2에서 시작한다.
- 주화를 만드는 것은 연간 주조뿐이다(DEC-061). 여기의 모든 지불은 기존 계정 사이의 저널 이체이며, 주화 보존은 매 턴 지켜진다.
- 한 대륙의 주화 공급량은 경로 목표를 넘지 않는다(4b K4). 금속이 많아지면 금속의 가격이 내릴 뿐 한도는 오르지 않는다.
- 금속은 광산이나 변성 공방의 산출로만 생긴다. 금속이 사라지는 길은 제조법의 투입, 녹일 때의 손실, 주조, 그리고 엔진이 이미 상품에 대해 갖고 있는 손실(작업 0이 목록을 적는다)뿐이다. 명세 Y4의 금속 항등식은 모든 국가와 금속에 대해 매 새해 성립하고, 명세 Y5의 물리적 수지는 모든 금속에 대해 성립한다. 세공사의 묶음 하나하나와 녹임 하나하나는 0 이상을 잃으며, 합치기 전에 묶음마다 검사한다.
- 가공과 녹임은 어떤 시대에도, 어떤 등급에서도, 어떤 반올림 뒤에도 투입한 것보다 많은 금속을 돌려주지 않는다. 세공사의 묶음은 실제로 쓴 금속에 맞춰 깎는다(작업 4).
- par는 순분 한 단위에 해당하는 주화의 개수이다(`coinage.coins_per_solith` 100, `coinage.coins_per_argen` 80). 한 단위의 par는 par × 그 등급의 계수이다(명세 U2a). par에 물가 지수를 곱하지 않는다.
- 계산: 모든 비율은 정수 퍼밀(`i64`)이다. 공식은 `i128`로 곱하고 한 번만 나누며, 달리 적지 않으면 내림한다. `metals_math.rs`에서는 `Fx`를 쓰지 않는다. `Fx::from_permille`은 1/65536로 반올림되고 `Fx::mul_int`는 가장 가까운 값으로 반올림되므로, 그 뒤에 내림하면 1이 어긋난다(45,000이 44,997이 된다). 등급 계수는 `grade_price_multiplier`의 반올림된 `Fx`가 아니라 설정 파일의 정수 퍼밀(600, 1000, 1800, 3500)로 읽는다.
- 아래 함수 가운데 노드 표, 제조법, 설정이 필요한 것은 시그니처에 `world`라고 적힌 자리에 컨텍스트(`&SimContext` 또는 `&mut SimContext`)를 받는다. 그 표들은 `WorldState`의 일부가 아니라 서비스이기 때문이다. 이름과 결과는 적힌 대로 둔다. 생산 작업이 열 대여를 쥐고 있는 동안 필요한 것은 작업 전에 준비한다: 시설마다 채굴권의 행과 이번 주 허용량, 상품마다 금속과 등급 계수.
- 정확한 산출량을 단언하는 세계 테스트는 먼저 생산을 고정한다(`tests/common/metals.rs`의 `pin_production`): 가동률 1, 변동 없음, 보조 요소 있음, 수요 계획 1, 시장 승수(`modifier_mul`) 1, 한 주의 산출이 한 등급이 되도록 상위 등급 확률 0, 보관 끔, 시장의 여유와 사는 쪽의 자금 충분, 노드의 상세 모드는 테스트가 지정. 특산 승수(`output_mul`, 광산에서 1,250‰)는 보정 승수가 아니므로 그대로 둔다: 고정한 레벨 1 광산은 주당 중간 등급 50단위를 낸다. 한 주의 산출을 등급별로 지정하는 지급·집계 테스트("중간 30과 높음 10")는 그것을 생산하지 않고 `stage_output`으로 놓는다.
- 이전 플랜의 테스트 가운데 여기의 어떤 작업이 끝내는 전제를 가정한 것은 그 작업에서 범위를 좁히거나 다시 쓰고 보고서에 적는다. 실패한 채로 두거나 지우지 않는다.
- **[사용자 12-13d]** 2026-12-13 Codex의 3차 검토 뒤 정한 세 가지: 부품의 아르젠은 명목상이다(그 금속은 따라가지 않고 가공 손실로 세며, 부품은 깎지 않는다); 국가가 금속과 세공품을 팔아 받은 주화는 일반 지갑 돈이다(플랜 4c는 따로 표시해 두지 않는다); 귀족·왕실·국가의 로트는 작업 3A의 주요 구매자만 산다.
- 주권 로트. `Account::Noble`이나 `Account::BankReserve`가 소유한 로트는 `MarketStore`든 `LotBook`이든 로트 장부의 모든 구매 형태에서 빠진다: 선택(`quote`, `quote_before`, `quote_owned`, `quote_owned_where`, `quote_shelf`, `take_purchase`)과 살 수 있는 단위의 집계(`units`의 빠른 경로와 그 밖의 경로, `units`와 같은 `owned_units`, `units_before`, `eligible_owned_units`). 이 검사는 각 구매 형태가 넘기는 조건, `units_before`의 필터, `units` 빠른 경로의 조건에 둔다. `select`나 `units_where` 자체에는 두지 않는다. 소유자 자신의 형태도 그것을 쓰기 때문이다. 작업 3A의 열린 형태만 그런 로트를 받아들이며, 각 형태는 자신이 대신하는 형태와 같은 구매자·예약·현지 판매·대리 위탁·도착 기준선 검사를 한다. 그래서 그런 소유자에게 대금을 치르도록 고치지 않은 구매 경로는 저장소에 묻든 장부를 떼어 쥐든 그 로트를 보지 못하고, 치를 수 없는 로트의 수량을 정하거나 소비할 수 없다. 소유자의 형태와 물리 집계는 주권 로트를 여느 재고처럼 본다: `owned_by`, `withdraw_owned`와 `withdraw_owned_with_basis`, `titled_lots`, `title_units`, `physical_units`. 살 셀을 고르거나 순위를 매기는 경로는 살 수 있는 단위의 집계를 쓰고, 진열된 양의 통계는 `physical_units`를 쓴다.
- **[사용자 12-13f]** Codex의 5차 검토 뒤 2026-12-13에 내린 결정 둘. 귀족·왕실·국가의 로트는 가계의 로트와 함께 선순위에서, 그 안에서는 도착 순서로 팔린다. 다른 판매자는 지금처럼 그 뒤에 도착 순서로 따른다. 그리고 왕실 세공품은 비상 청구서에 앞서 비축 금속 자체가 메우지 못하는 몫에 대해서만 내놓는다: 시장에 자리가 없어 내놓지 못한 금속을 세공품으로 대신하지 않는다(Plan 4c X3a).
- 주권 로트의 판매는 소비되는 자리에서 대금을 치른다: 그것을 사는 모든 경로는 같은 시스템 호출 안에서 파는 쪽에 치른다(가계 경로는 `pricing/reprice.rs`에서 소비하고, 가격 시스템이 끝나기 전에 부르는 `settle_spending`에서 치른다). 나중에 오는 것은 `Coinage`에 소유권을 올리는 일뿐이다: `LotBook::consume`이 대기열에 행을 쓰고 `settle_sovereign_sales`가 행마다 한 번 장부에 올린다. 대기열은 한 턴 안에서만 산다: Markets 단계의 끝, 비축 금속이나 매물을 옮기는 모든 함수의 앞, Cleanup 단계의 마지막 시스템에서 비운다. 그래서 턴과 턴 사이에는 비어 있다. 대기열은 로트 장부의 일부이며 시장 섹션과 함께 쓴다. 한 턴을 단계별로 기록할 때 시스템마다 세계를 해시하고 섹션을 읽기 때문이다(`replay.rs` 147–157). 그래서 기록, 리플레이, 미리보기는 행을 그것이 속한 로트와 함께 나른다. 저장 파일에는 행이 없다: `Simulation::load`는 대기열에 행이 있는 파일을 거절한다.
- 원금속, 보석류, 식기에 대한 가계의 수요는 바꾸지 않는다. 산 것에 일어나는 일만 바뀐다.
- 데이터 변경은 작업 2, 4, 5에 적은 행뿐이다.
- 관문: 패키지를 커밋하기 전에 `2026-12-14-plan4-execution.md` 1절의 패키지 관문을 돌린다. 전체 테스트와 장기 테스트는 그 파일의 마일스톤에서 돌린다. 테스트 실패는 `Docs/superpowers/testing.md`의 목록에 비추어 판정한다. Clippy에는 이제 기준선 목록이 없다.
- 골든 해시 일치는 관문이 아니다. 기준 기록(fixture)은 실행 파일의 마일스톤에서만 다시 기록한다. 바이트를 고정한 테스트는 그 바이트를 바꾸는 작업에서 고치며, 보고서에 목록을 적는다.
- 동작 변경은 실패하는 집중 테스트에서 시작한다(에이전트 규칙 15). 벤치는 사용자가 요청할 때만 돌린다(에이전트 규칙 16). 아래 단계에 "벤치"라고 적혀 있어도 같다.
- 아래의 모든 설정 값과 제조법 수치는 [초안]이다. 사용자의 승인을 받아 작업 7에서만 바꾼다.
- `Assets/`, `Packages/`, `ProjectSettings/`는 건드리지 않는다.
- 패키지마다 커밋 하나. 경로를 지정해(`git commit -- <paths>`) 공저자 트레일러와 함께 커밋한다. Antigravity의 검토와 사용자의 승인 없이는 푸시하지 않는다.
- 보고서: `.superpowers/sdd/plan4m/task-N-report.md`. 사용자에게 할 질문은 먼저 기획자에게 보낸다.

## 검토 초점

1. **한 해 도중에 만료되는 채굴권.** 그 주부터 광산은 아무것도 캐지 않고, 쓰지 않은 몫은 새해 전까지 다른 광산에 넘어가지 않으며, 어떤 상한도 0 아래로 내려가지 않는다. 작업 1(`lapsed_right_stops_the_mine_at_once`)에서 테스트한다.
2. **지갑이 하한에 닿은 국가.** 선매도 입찰도 하지 않고, 모든 금속은 시장으로 가며, 금속 구매로 지갑이 하한 아래로 내려가는 일은 없다. 작업 3(`nation_at_the_wallet_floor_takes_nothing`)에서 테스트한다.
3. **국가가 없는 대륙.** 그곳의 산지는 멈추고, 할당량도 입찰도 없으며, 0으로 나누는 일이 없다. 작업 1(`sites_of_a_nationless_continent_stand_idle`)에서 테스트한다.
4. **산출물을 저장해 두는 플레이어의 광산.** 왕실은 산출물이 저장되기 전에 제 몫을 가져간다. 작업 3(`players_stored_output_is_pre_empted_first`)에서 테스트한다.
5. **내놓았다가 일부만 팔린 로트.** 팔린 부분은 한 번만 대금이 치러지고 소유자의 부에서 한 번만 빠지며, 나머지는 소유자의 것으로 남아 되찾을 수 있다. 매물로 나온 비축 금속은 주조되지 않는다. 작업 3A(`partly_sold_lot_settles_once`, `offered_bullion_cannot_be_struck`)와 작업 4(`sale_is_capped_by_the_stock`)에서 테스트한다.

---

## 파일 맵

| 파일 | 책임 |
|---|---|
| `engine/fes-sim/src/economy/metals_math.rs` (신규) | 모든 작업의 순수 공식 |
| `engine/fes-sim/src/economy/mining_rights.rs` (신규) | `MiningRights` 컴포넌트, 저장 섹션, 부여, 갱신, 만료, 연간 할당량, 주간 상한 |
| `engine/fes-sim/src/commands/mining.rs` (신규) | 플레이어의 명령 `BuyMiningRight` |
| `engine/fes-sim/src/economy/metal_purchases.rs` (신규) | 선매 예산과 그 기장, `MintBidSystem`(입찰과 상시 매입), `purchases_suspended`, 국가의 비축 금속 매물 |
| `engine/fes-sim/src/economy/treasure.rs` (신규) | `Treasure` 컴포넌트, 저장 섹션, 보관, 매물 내놓기, 부 |
| `engine/fes-sim/src/economy/treasure_demand.rs` (신규) | 귀족과 왕실의 구매(W2a) |
| `engine/fes-sim/src/economy/metal_flows.rs` (신규) | `MetalFlows`: 물리적 수지(Y5)의 세계 카운터 |
| `economy/coinage.rs` | `add_fine`, 매물 함수들, 원가와 이득; 새 섹션 버전 |
| `economy/markets/lots.rs` | 귀족과 국가가 소유하는 로트; 새 섹션 버전 |
| 로트를 소유자에 따라 치르거나, 과세하거나, 담보로 잡거나, 예약하거나, 보관하는 모든 자리(작업 3A가 나열) | 새 소유자 둘: 대금을 치르거나, 소유권이 움직이기 전에 거절한다 |
| `agents/production/job.rs`, `agents/production/job/output.rs` | 주간 상한, 한 번만 세는 총산출, 선매 단계, 세공사의 공급 승수 상한, 세공사의 묶음을 쓴 금속에 맞춰 깎기 |
| `agents/defense.rs` | 방위 구매가 주화 금속과 세공품을 건너뛴다 |
| `economy/pricing/reprice.rs`, `economy/pricing/consumption.rs`, `economy/household_cash.rs` | 가계가 산 보물 품목은 보관된다 |
| `agents/nobles.rs` | 귀족의 세공품 구매와 판매 |
| `engine/fes-data` (상품 태그, 설정 파일, `database.rs`) | `GoodTags::TREASURE`; 새 키 열두 개; 등급 계수를 정수 퍼밀로; 독점 상품 검사가 1차 산업이 아닌 시설을 면제한다(작업 5) |
| `data/fullscale/*.csv`, `data/free/*.csv` | 더하는 광맥(작업 2), `treasure` 태그와 시대 2~4 세공사의 제조법(작업 4), 변성 공방과 그 제조법(작업 5) |
| `views.rs`, `views/publications.rs`, `web/src/sim/types.ts` | `MetalsView`와 연간 수치 |
| `engine/fes-sim/examples/metals_report.rs` (신규) | 측정 보고서의 표 |
| `engine/fes-sim/tests/metals_*.rs`, `tests/common/metals.rs` (신규) | 작업별로 이름 붙인 테스트 |

설정 키:

| 키 | 값 | 명세 |
|---|---|---|
| `mining.right_fee_permille` | 100 | G3 |
| `mining.right_years` | 5 | G3 |
| `mining.quota_step_permille` | 100 | G4 |
| `mining.quota_low_permille` | 800 | G4 |
| `mining.quota_min_permille` | 300 | G4 |
| `mint.preempt_permille` | 800 | P1 |
| `mint.wallet_floor_permille` | 500 | P2 |
| `mint.market_bid_permille` | 950 | P3 |
| `treasure.melt_permille` | 900 | W4a |
| `treasure.noble_permille` | 100 | W2a |
| `treasure.crown_permille` | 50 | W2a |
| `treasure.noble_keep_weeks` | 8 | W6 |

`coinage.coins_per_solith`, `coinage.coins_per_argen`, `mint.bullion_years_permille`은 플랜 4b에서 온다. 등급 계수는 기존 `grade_price_multiplier` 행이다.

공유 이름:

```rust
// economy/coinage.rs (4b): SOLITH = 0, ARGEN = 1, Coinage::bullion_value, coinage_split::bullion_target

// economy/coinage.rs — 이 계획, 섹션 버전 2. 비축 금속은 정수 순분 단위로 두고, `carry`가 천분의 일을 보관한다.
pub enum MetalSource { Bought, Melted }
// Coinage: `received`가 다음으로 바뀐다
pub bought: [Vec<i64>; 2], pub melted: [Vec<i64>; 2],   // 국가별, 순분 천분 단위, 누적
pub sold: [Vec<i64>; 2], pub offered: [Vec<i64>; 2],    // 국가별, 정수 순분 단위: sold는 누계; offered는 지금 시장에 서 있는 그 국가 자신의 원금속 로트를 비춘 값이며(작업 3A) 두 번째 재고가 아니다
pub carry: [Vec<i64>; 2],                               // 국가별, 아직 한 단위가 못 되는 0..=999 천분 단위: 주화 가치가 없고 쓰이거나 주조되거나 내놓이지 않는다; `cost`의 자기 몫을 지닌다
pub cost: [Vec<i64>; 2],                                // 국가별, 주화: 보유하거나 내놓은 비축 금속의 평균 원가
pub spent_on_metal: Vec<i64>, pub mint_gain: Vec<i64>,  // 국가별, 주화, 올해
pub sale_proceeds: Vec<i64>,                            // 국가별, 내놓은 로트에 대해 치러진 주화, 누적
impl Coinage {
    /// 4b의 add_bullion을 대체한다. bullion += (carry + mils) / 1000, carry는 나머지를 보관, 출처의 카운터 += mils, cost += coins.
    pub fn add_fine(&mut self, nation: usize, metal: usize, mils: i64, coins: i64, source: MetalSource);
    /// bullion −, offered +. 옮긴 단위를 돌려주며 bullion보다 많지 않다.
    pub fn offer_bullion(&mut self, nation: usize, metal: usize, units: i64) -> i64;
    /// offered −, bullion +.
    pub fn withdraw_offer(&mut self, nation: usize, metal: usize, units: i64);
    /// offered −, sold +, cost − take_cost. 소유권만 다룬다: 주화는 지갑이 입금되는 자리에서 `nation_sale_paid`가 센다.
    pub fn settle_offer(&mut self, nation: usize, metal: usize, units: i64);
    /// `units`와 함께 나가는 원가: cost × units × 1000 / (1000 × (bullion + offered) + carry)를 내림하며, 단위가 나가기 전의 값으로 읽는다. carry까지 포함해 금속이 하나도 남지 않을 때에만 전부. `cost`를 낮춘다.
    pub fn take_cost(&mut self, nation: usize, metal: usize, units: i64) -> i64;
}

// economy/mining_rights.rs — 컴포넌트 키 "economy.mining_rights", 버전 1
pub struct MiningRights {
    // 채굴권을 가졌거나 가졌던 광산마다 한 행
    pub facility: Vec<i32>, pub nation: Vec<i32>, pub metal: Vec<u8>,
    pub expires_turn: Vec<i32>,                // turn < expires_turn인 동안 채굴권이 유효하다
    pub share: Vec<i64>,                       // 올해 할당량 중 이 광산의 몫, 어떤 등급이든 단위로 센다
    pub share_weeks: Vec<i32>, pub share_from_week: Vec<i32>,   // 몫이 덮는 주(52, 또는 한 해 도중에 부여된 채굴권은 남은 주)와 그 몫이 시작하는 해의 주
    pub dug: Vec<i64>,                         // 올해 지금까지 캔 단위
    // 국가 × 금속별, 인덱스 nation * 2 + metal
    pub quota: Vec<i64>, pub open_quota: Vec<i64>, pub open_capacity: Vec<i64>,   // 올해의 할당량; 새해에 고정한 할당량과 용량으로, 그 해의 모든 부여가 이것을 쓴다(G5)
    pub capital_cell: Vec<i32>, pub price_sum: Vec<i64>, pub price_weeks: Vec<i32>,   // 수도 시장의 중간 등급 셀, 준비 단계에서 고정(없으면 −1); 그곳의 주간 가격을 연평균용으로 더한 값; 가격이 없는 주는 세지 않는다
}

// economy/treasure.rs — 컴포넌트 키 "economy.treasure", 버전 1
pub enum Holder { Households(i32 /*시장 노드*/), Noble(i32), Crown(i32 /*국가*/) }
pub struct Treasure {
    pub items: Vec<i32>,                                    // 태그 `treasure`가 붙은 상품의 품목(상품 × 등급), id 순
    pub metal: Vec<u8>, pub content: Vec<i64>, pub melts: Vec<u8>,   // 품목마다: 그 금속, 한 단위에 든 순분 천분, 가공품이면 1(녹이면 일부를 잃는다), 원금속이면 0
    pub household: Vec<i64>,                                // 시장 노드 × 품목
    pub noble: Vec<i64>,                                    // 귀족 × 품목
    pub crown: Vec<i64>,                                    // 국가 × 품목
}

// economy/metal_flows.rs — 컴포넌트 키 "economy.metal_flows", 버전 1; 금속별 세계 합계, 순분 천분 단위, 누적
pub struct MetalFlows {
    pub start: [i64; 2],                                    // 세계 시작 시 주화 밖에 있는 순분 금속
    pub dug: [i64; 2], pub made: [i64; 2],                  // 광산이 캔 양, 변성이 만든 양
    pub worked_in: [i64; 2], pub pieces_out: [i64; 2],      // 제조법이 실제로 쓴 원금속, 단위마다 자기 등급으로; 그 제조법이 만든 보석류와 식기에 든 금속, 작업 4의 깎기 뒤. 다른 상품(부품)에 들어간 금속은 따라가지 않으며 가공 손실이다
    pub melt_loss: [i64; 2], pub other_out: [i64; 2],       // 녹이며 잃은 양; 작업 0의 목록에 있는 어느 길로든 잃은 양
}

// tests/common/coinage.rs — 4b의 헬퍼, 작업 3에서 바뀐다. 헬퍼는 하나이며 이전의 모든 테스트가 계속 그것을 부른다.
pub fn assert_metal_identity(sim: &Simulation, what: &str);
//   Y4, 모든 국가와 금속: 1000 × start + bought + melted − 1000 × sold − 1000 × struck == 1000 × (bullion + offered) + carry
// tests/common/metals.rs
pub fn assert_physical_balance(sim: &Simulation, what: &str);
//   Y5, 모든 금속: fine_outside_coins == start + dug + made − (worked_in − pieces_out) − melt_loss − other_out − 1000 × Σ struck
//   그리고 생산 묶음 하나하나와 녹임 하나하나마다: worked_in − pieces_out >= 0, melt_loss >= 0 (장부에 올리는 자리에서 단언)
//   fine_outside_coins는 각 단위를 놓인 자리에서 한 번만 센다; 국가가 내놓은 비축 금속은 그 로트이므로 `offered`는 더하지 않는다
pub fn set_metal_price(sim: &mut Simulation, node: usize, item: i32, price: i64);   // 테스트 준비용
pub fn pin_production(sim: &mut Simulation, facility: usize);                       // 테스트 준비: 가동률 1, 변동 없음, 보조 요소 있음, 수요 계획 1, 시장 승수 1, 상위 등급 확률 0, 보관 끔, 여유와 자금 충분
pub fn idle_week(sim: &mut Simulation, facility: usize, week: i32);                 // 테스트 준비: 그 주에 시설이 아무것도 내지 않는다
pub fn stage_output(sim: &mut Simulation, facility: usize, week: i32, outputs: &[(i32 /*item*/, i64 /*units*/)]);   // 테스트 준비: 그 주에 제조법이 계획했을 산출 대신 놓는 시설의 완성 산출; 투입, 임금, 계획 뒤의 단계는 평소대로 돈다
```

---

### 작업 0: 기준 고정과 기준선 기록

> **[사용자 12-14]** 패키지 B2. 작업 1, 3, 3A와 함께 한다. 2~4단계는 패키지 B1이 끝났을 때 읽는다. `metals_report`는 패키지의 첫 단계로 쓰고 한 번 돌리며, 전체 테스트는 돌리지 않는다.

**목표:** 이 계획이 시작하는 정확한 커밋을 알고, 계획이 기대는 이음새를 확인하며, 오늘 금속과 세공품이 어떻게 움직이는지 기록한다. 기준 커밋, 확인한 이음새, 산지 수, 기준선 표가 기록되면 끝난다.

**파일:**
- 생성: `.superpowers/sdd/plan4m/baseline.md`, `engine/fes-sim/examples/metals_report.rs`, `engine/fes-sim/tests/common/metals.rs`

**인터페이스:**
- 제공: `cargo run --release --example metals_report -- --data ../data/fullscale --seeds 1,2,3 --years 30`은 시드, 대륙, 연도별로 주화 공급량, 경로 목표, 물가 지수, 솔리스와 아르젠의 평균 시장 가격(중간 등급), 등급별로 캔 단위, 가계가 산 원금속의 단위와 보석류와 식기의 점 수를 출력한다. 국가별로는 연말의 비축 금속 가치와 지갑을 출력한다. 작업 6에서 더하는 열은 지금은 0으로 출력한다.

- [ ] **1단계:** 플랜 4b가 끝난 커밋을 기획자와 확인한다. B 갈래의 브랜치에서 작업하고, 커밋 id를 `baseline.md` 맨 위에 적는다.
- [ ] **2단계:** 그 커밋에서 다음 사실들을 파일과 줄 번호와 함께 `baseline.md`에 기록한다. 기획자는 이것들을 3c5661e의 `codex/plan3-impl`에서 읽었다. 기준이 다른 곳은 그렇다고 적는다.
  - 로트의 소유자: `economy/markets/lots.rs`의 `owner_key`는 가계, 상인, 시설, 집단, 플레이어를 받고 귀족과 국가는 거부한다. 로트가 팔릴 때 소유자가 어떻게, 어떤 통화로 대금을 받는지, 그리고 일부만 산 경우 무엇이 남는지. 또한 로트의 소유자를 읽어 대금을 치르거나, 과세하거나, 담보로 잡거나, 예약하거나, 보관하거나, 운반하는 모든 자리. 작업 3A의 목록은 c7e828f에서 읽은 것이며, 기준 커밋에 더 있는 것을 보탠다. 이 확인은 4b가 끝나는 커밋에서 다시 한다. 또한 나열한다: 걸러지지 않은 견적(`quote_owned`, `take_purchase`, `quote_household`)과, 구매 크기를 정한 뒤 그것을 단언하는 `owned_units`의 모든 호출자; 주문 예약(`reserve_order`와 `lots/reservations.rs`); 수수료와 그 이월(`markets/commissions.rs`); 보관과 담보; 가계의 구매가 소비되는 자리와 대금이 치러지는 자리(`pricing/reprice.rs`, `agents/purses_systems.rs`). 기획자가 b1a3eef에서 다시 읽은 결과(이 계획의 줄 번호는 2026-12-19에 cc94211 기준으로 고쳤다. `owned_by`, `units_before`, `units_where`는 이제 `lots/queries.rs`에 있고, `lots/cursor.rs`는 가계가 매대를 훑는 곳으로 하나 더 늘었다): `quote_household`는 사라졌다. 셀에 대리 위탁 재고가 있거나 환전 쌍이 열려 있으면 가계와 정산은 `quote_shelf`로 견적하며(`lots.rs` 433, `pricing/foreign.rs`의 `shelf` 251부터 `quote_stock` 321까지, `pricing/consumption.rs` `domestic_offer` 147, `pricing/reprice.rs` `buy` 116, `economy/settlement.rs` `quote_settling_shelf` 281), 로트는 이제 소유자와 함께 보관자를 적는다(`LotFill::agency`). 두 분기를 모두 나열하고, 로트 장부를 직접 쥐는 모든 호출자도 나열한다: `merchants/job_search.rs` 273, 281, 489–492, `merchants/flow_job.rs` 287, 312, 435, 500, `merchants/job_freight/replacement.rs` 174, 230, 247.
  - 광산: 솔리스와 아르젠 산지는 모두 특산 산지이므로 산출은 제조법의 × 1250‰이고 그중 200‰는 한 등급 높게 나온다. 노드를 상세하게 시뮬레이션하는 곳에서는 그 확률이 걸린 한 주의 줄 전체가, 집계한 곳에서는 그 비율만큼이 높은 등급이 된다(`agents/production/lines.rs`의 `add_upgrade`, `job/output.rs`의 `plan_output`).
  - 생산 작업의 순서: 시설의 산출을 계획하고, 플레이어의 시설이면 `plan_storage`, 그다음 산출 임금, 그다음 `emit_costed`(`agents/production/job.rs`). 시설이 병렬로 도는지, 어떤 순서로 도는지.
  - 시설의 산출에 대해 시장 승수(`job/output.rs` `output`의 `modifier_mul`)가 1을 넘을 수 있는지. 한 줄의 단위가 만들어지는 순서와, 단계마다 따로 하는 반올림: 제조법의 수량 × 그 주의 산출(`job.rs`의 `units`), 그다음 특산 승수(`output_mul`), 보조 요소 없는 감산, 상위 등급으로의 분할(노드가 상세 시뮬레이션이면 한 번의 추첨으로 줄 전체, 집계이면 그 몫), 가장 낮은 투입의 등급으로 맞추는 상한(`capped_output`), 마지막으로 대상마다의 시장 승수. 그래서 가동이 모자란 주에는 제조법의 산출과 투입이 비율을 지키지 않는다.
  - 상품 한 단위가 제조법의 투입이 아닌 길로 세계를 떠나는 모든 길: 가계의 사용, 운반 중 손실(잃은 화물, 상인이나 시설의 파산), 모든 부패나 상함. 이것이 `MetalFlows::other_out`이 덮어야 하는 목록이다. 제조법의 투입은 `worked_in`이며 이 목록에 없다. 원금속 솔리스와 아르젠이 부패할 수 있는지(오늘 두 설정 파일에서 부패는 0이다), 내놓은 로트가 상할 수 있는지 적는다.
  - 더 위쪽 시장에서 공급받는 가계: 구매가 어디에 기록되는지(`economy/pricing/reprice.rs`).
  - 세계만 받는 함수가 읽을 수 있는 것: 노드 표, 제조법 정의, 설정은 컨텍스트의 서비스이다.
- [ ] **3단계:** 다음 중 하나라도 성립하지 않으면 멈추고 기획자에게 보고한다.
  - 제조법의 산출물은 가장 낮은 투입물의 등급보다 높지 않다(`capped_output`).
  - `agents/defense.rs`는 국가가 상품을 사는 유일한 곳이다.
  - NPC 시설과 플레이어 시설의 산출은 모두 2단계의 세 번째 항목의 단계를 지난다.
- [ ] **4단계:** 두 데이터 세트에 대해 `baseline.md`에 기록한다. 대륙과 국가별 솔리스와 아르젠 산지, 그리고 그중 세계 시작 시 광산이 서 있는 곳.
- [ ] **5단계:** 기존 상태로 `metals_report.rs`를 쓴다. 이것과 관문을 실행하고, 표와 관문 결과 줄을 `baseline.md`에 붙인다.
- [ ] **6단계:** 예제와 빈 헬퍼 모듈을 커밋한다.

### 작업 1: 채굴권과 할당량

**목표:** 국가가 자기 땅에서 나오는 금속의 양을 정하게 한다. 솔리스나 아르젠 광산이 유효한 채굴권 아래에서만 캐고, 국가 할당량의 주간 몫보다 많이 캐지 않으며, 할당량이 해마다 한 번 그 금속의 작년 가격에 따라 움직이면 끝난다.

명세: G2–G6.

**파일:**
- 생성: `economy/metals_math.rs`, `economy/mining_rights.rs`, `commands/mining.rs`
- 수정: `economy/mod.rs`, `commands/mod.rs`, `agents/production/job.rs`, `agents/production/job/output.rs`, 에이전트 설정, 시스템 등록, 설정 파일, `stats/journal.rs`(이체 종류 하나)
- 테스트: `tests/metals_math.rs`, `tests/metals_rights.rs`

**인터페이스:**
- 제공:

```rust
// metals_math.rs — 비율은 정수 퍼밀
/// G4. price_sum > par × weeks이면 비싸다: + quota × step / 1000. price_sum × 1000 < par × weeks × low이면 싸다: − 같은 양. weeks가 0이면 올리거나 내리지 않는다. 어느 경우든 그 결과를 [capacity × min / 1000, capacity] 안으로 맞춘다.
pub fn step_quota(quota: i64, capacity: i64, price_sum: i64, weeks: i64, par: i64, step: i64, low: i64, min: i64) -> i64;
/// G5. 몫은 캘 수 있는 양에 비례한다; 합은 min(quota, Σ capacity); 나머지는 캘 수 있는 양이 큰 쪽부터 하나씩 주며, 같으면 인덱스가 낮은 쪽이 먼저다.
pub fn mine_share(quota: i64, capacities: &[i64]) -> Vec<i64>;
/// G5. share / weeks, 그리고 처음 share % weeks 주에는 1을 더한다; `week`는 몫의 첫 주부터 센다; 0..weeks 밖이면 0.
pub fn weekly_cap(share: i64, weeks: i64, week: i64) -> i64;
/// G5. 한 해 도중에 부여된 채굴권의 몫: capacity × open_quota × weeks_left / (open_capacity × 52); open_capacity가 0이면 capacity × weeks_left / 52. open_quota와 open_capacity는 새해에 고정한 그 국가의 값이므로, 한 해의 모든 부여는 순서와 상관없이 같은 비율을 받는다.
pub fn part_year_share(capacity: i64, open_quota: i64, open_capacity: i64, weeks_left: i64) -> i64;
/// G3. share × par × preempt × fee / 1_000_000.
pub fn right_fee(share: i64, par: i64, preempt: i64, fee: i64) -> i64;

// mining_rights.rs
pub fn yearly_capacity(world: &WorldState, facility: usize) -> i64;   // G4: 광산의 레벨과 확장에서 제조법의 산출량, 보조 요소가 갖춰져 있고 변동 없음, × 그 산지의 특산 승수, × 52; 어떤 등급이든 단위로 센다
pub fn set_up_rights(world: &mut WorldState, config: &SimulationConfig);   // 세계 시작: 모든 솔리스와 아르젠 광산에 무료 채굴권, expires_turn = right_years × 52; 첫 할당량
pub fn allowed_this_week(world: &WorldState, facility: usize) -> Option<i64>;   // 다른 시설은 None; 유효한 채굴권이 없으면 Some(0); 그 외에는 이번 주 상한에서 남은 양
pub fn record_dug(world: &mut WorldState, facility: usize, units: i64);   // 모든 등급이 센다
pub fn grant(world: &mut WorldState, config: &SimulationConfig, facility: usize) -> Result<i64 /*fee*/, RightRefused>;   // 사거나 갱신한다
pub struct MiningRightsSystem;   // 매주: NPC의 부여와 갱신, 가격 표본; 새해에: 할당량과 몫
pub struct MiningRightGranted { pub facility: i32, pub nation: i32, pub metal: u8, pub expires_turn: i32, pub fee: i64 }
pub struct MiningRightLapsed { pub facility: i32, pub nation: i32, pub metal: u8 }
// commands/mining.rs
// 명령 BuyMiningRight { facility: i32 }
```

- 수수료는 광산 소유자가 국가의 지갑에 낸다: `transfer(world, <소유자의 계정>, Account::BankReserve(nation), fee, TransferKind::MiningRight)`. NPC 광산은 자기 현금으로 낸다.
- 부여는 `expires_turn`을 지금 + `right_years` × 52로 정한다. 갱신은 채굴권의 마지막 52주 안에 할 수 있으며 옛 만료에 `right_years` × 52를 더한다. NPC 광산은 지어질 때 채굴권을 산다. **[사용자 2026-12-26]** 다음 기간의 수수료를 지금 기간 동안 모은다. 매주 배당은 배당 완충분에 더해, 기간 중 지난 주만큼의 수수료 몫(그 주에 견적한 수수료 × 지난 주 / 기간의 주 수, 새로 저장하는 값 없음)을 현금에 남긴다. 그리고 마지막 52주 가운데 현금이 수수료를 댈 수 있는 첫 주에 갱신한다. 끝까지 내지 못한 광산은 멈춰 서 있고 매주 다시 시도한다. 플레이어는 명령을 쓴다. **[리드 12-27]** 마지막 해에는 배당이 그 갱신이 요구하는 현금, 곧 수수료 전액과 온전한 한 주 비용으로 잰 배당 완충분을 남긴다. 그래서 완충분 때문에만 갱신을 거절당한 광산이 수수료를 배당으로 내보내지 않는다. 이유: 갱신을 채굴권이 끝나는 주에만 시도하고 5년치 수수료를 한 번에 내게 되어 있어, 대형 지도는 457곳 중 435곳, 작은 지도는 모든 광산이 턴 260에 영구히 끊기고 주화량이 멈췄다(`.superpowers/sdd/m3-after/long-runs.md`, 2026-12-25). 수수료를 해마다 나눠 내는 안은 택하지 않았고, 수수료와 기간, 플레이어의 규칙은 그대로다.
- 채굴권은 그 광산에 속하며, 광산이 새 소유자에게 넘어가면 남은 기간 동안 함께 따라간다. 광산의 주인이 바뀔 때 수수료는 없다.
- 새해마다 국가와 금속별로: capacity = 유효한 채굴권이 있는 광산의 `yearly_capacity` 합; 한 국가의 첫 할당량은 그 capacity이다; 이후의 할당량은 수도 시장의 작년 `price_sum`과 `price_weeks`로 `step_quota`에서 나온다; `mine_share`가 각 채굴권에 몫을 주되 `share_weeks`는 52, `share_from_week`는 0이며; `dug`는 0으로 둔다. `open_quota`와 `open_capacity`는 새 할당량과 용량으로 둔다. 수도에 그 금속의 시장 셀이 없거나 그 주에 가격이 없으면 표본이 없다. 표본이 없는 해는 올리거나 내리지 않고 범위 안으로만 맞춘다.
- 한 해 도중에 부여된 채굴권은 `open_quota`와 `open_capacity`로 즉시 `part_year_share`를 받으며, `share_weeks` = 그 해에 남은 주, `share_from_week` = 부여된 주이다. 그 해 국가의 할당량은 이 몫만큼 오른다. 수수료는 한 해 전체 몫으로 센다. 모든 채굴권의 주간 상한은 `weekly_cap(share, share_weeks, 해의 주 − share_from_week)`이다.
- 상한은 NPC 광산에서는 산출이 계획되는 곳에서, 모든 광산에서는 산출이 확정되는 곳에서 적용하므로 플레이어의 광산도 제한된다. 상한은 모든 등급의 단위를 합쳐서 센다. 한 주에 쓰지 않은 상한은 사라진다. **[제안]** 상한은 작업 0의 순서에 있는 모든 단계 뒤에 광산의 완성 산출에 적용한다: 단위의 합이 그 주의 허용량을 넘는 동안, 순분 함량이 가장 낮은 산출에서 한 단위씩 빼며 같으면 그런 산출 가운데 마지막 것에서 뺀다. 그래서 상한에 걸린 광산은 가장 좋은 광석을 남기고, 한 상한 아래의 순분은 산출에만 달려 있다.
- 산지가 없는 국가에는 행도 할당량도 없다. 국가가 없는 대륙의 산지는 채굴권을 받지 못한다.

- [ ] **1단계: 실패하는 순수 함수 테스트 작성** (`tests/metals_math.rs`)

```rust
fn q(quota: i64, capacity: i64, price: i64) -> i64 { step_quota(quota, capacity, price * 52, 52, 100, 100, 800, 300) }
#[test] fn quota_rises_when_metal_is_dear()  { assert_eq!(q(1000, 2000, 110), 1100); }
#[test] fn quota_falls_when_metal_is_cheap() { assert_eq!(q(1000, 2000, 75), 900); }
#[test] fn quota_holds_between_the_marks()   { for price in [80, 90, 100] { assert_eq!(q(1000, 2000, price), 1000); } }
#[test] fn quota_stays_within_capacity()     { assert_eq!(q(1950, 2000, 110), 2000); assert_eq!(q(620, 2000, 75), 600); assert_eq!(q(500, 0, 110), 0); }
#[test] fn quota_without_a_price_holds()     { assert_eq!(step_quota(1000, 2000, 0, 0, 100, 100, 800, 300), 1000); assert_eq!(step_quota(1000, 600, 0, 0, 100, 100, 800, 300), 600); }
#[test] fn shares_follow_capacity() {
    assert_eq!(mine_share(1000, &[900, 300]), vec![750, 250]);
    assert_eq!(mine_share(10, &[10, 10, 10]), vec![4, 3, 3]);
    assert_eq!(mine_share(900, &[300, 100]), vec![300, 100]);   // 할당량이 광산이 캘 수 있는 양보다 많다
    assert_eq!(mine_share(500, &[]), Vec::<i64>::new());
}
#[test] fn weekly_cap_spreads_the_remainder() {
    assert_eq!(weekly_cap(105, 52, 0), 3); assert_eq!(weekly_cap(105, 52, 1), 2);
    assert_eq!(weekly_cap(51, 52, 50), 1); assert_eq!(weekly_cap(51, 52, 51), 0);
}
#[test] fn part_year_cap_divides_by_the_weeks_left() {
    assert_eq!(weekly_cap(260, 26, 0), 10); assert_eq!(weekly_cap(260, 26, 25), 10); assert_eq!(weekly_cap(260, 26, 26), 0);
    assert_eq!(weekly_cap(265, 26, 4), 11); assert_eq!(weekly_cap(265, 26, 5), 10);
    assert_eq!((0..26).map(|w| weekly_cap(265, 26, w)).sum::<i64>(), 265);
}
#[test] fn part_year_share_examples() {
    assert_eq!(part_year_share(520, 1040, 1040, 26), 260);
    assert_eq!(part_year_share(520, 520, 1040, 26), 130);
    assert_eq!(part_year_share(520, 0, 0, 26), 260);
}
#[test] fn fee_examples() { assert_eq!(right_fee(1000, 100, 800, 100), 8000); assert_eq!(right_fee(0, 100, 800, 100), 0); }
```

- [x] **2단계**(`claude/plan4-prep`에서 끝남)**:** 다섯 함수가 있는 상태에서 `cargo test -p fes-sim --all-features --test integration metals_math::`가 통과한다.
- [ ] **3단계: 실패하는 월드 테스트 작성** (`tests/metals_rights.rs`)

```rust
#[test] fn start_mines_hold_a_free_right()                      // 턴 0의 모든 솔리스와 아르젠 광산: expires_turn == 5 × 52인 행; 주화 이동 없음
#[test] fn first_quota_is_what_the_mines_can_dig()              // quota[nation, metal] == Σ yearly_capacity, 특산 승수 포함
#[test] fn mine_digs_no_more_than_its_share()                   // 준비 단계에서 할당량을 capacity의 절반으로: 1년 뒤 모든 광산의 dug <= share이고, 국가의 dug 합 <= quota
#[test] fn quota_counts_every_grade()                           // 산출의 일부가 한 등급 높게 나온 해: dug == 그 광산이 낸 모든 등급의 단위 합
#[test] fn mine_without_a_right_stands_idle()                   // 준비 단계에서 채굴권을 제거: 10주 동안 산출 0
#[test] fn lapsed_right_stops_the_mine_at_once()                // expires_turn을 20주로: 20주부터 산출 0; 다른 광산의 몫은 새해까지 그대로; MiningRightLapsed는 한 번 발행
#[test] fn missed_week_is_lost()                                // 5주에 아무것도 내지 않는 광산(`idle_week`; 보조 요소가 없으면 산출이 700‰로 줄 뿐이다): 그해의 dug <= share − 그 주의 상한
#[test] fn npc_mine_renews_when_it_can_pay()                    // 현금이 수수료 이상: 만료 + 260주, 현금 − 수수료, 국가 지갑 + 수수료
#[test] fn npc_mine_saves_the_fee_and_renews_in_its_last_year() // [사용자 2026-12-26] 배당이 모아 둔 몫을 남김; 마지막 52주 안에 갱신; MiningRightLapsed 없음
#[test] fn npc_mine_waits_when_it_cannot_pay()                  // 현금 0: 멈춤; 나중에 현금을 수수료 이상으로 올리면: 다음 주에 채굴권
#[test] fn player_buys_and_renews_a_right()                     // BuyMiningRight: 주화 − 수수료, 지갑 + 수수료, MiningRightGranted; 주화가 모자랄 때, 시설이 솔리스나 아르젠 광산이 아닐 때, 채굴권이 52주보다 더 남았을 때는 이유와 함께 거부
#[test] fn right_follows_the_mine_to_a_new_owner()              // 준비 단계에서 소유자를 바꿈: 행과 만료는 그대로, 수수료 이동 없음
#[test] fn right_bought_mid_year_digs_its_part_of_the_year()    // 생산 고정; yearly_capacity가 2,600(40 × 1,250‰ × 52)인 광산에 26주에 부여, 국가의 할당량 == 그 capacity: 몫 1,300, 남은 26주 동안 매주 상한 50, 연말까지 1,300을 캔다
#[test] fn two_rights_granted_in_one_year_get_the_same_ratio()  // 할당량 == 용량의 절반으로 시작한 해의 13주와 26주에 같은 광산 둘에 부여: 몫은 capacity × 1/2 × 39/52와 × 26/52이며, 어느 쪽을 먼저 부여해도 같다
#[test] fn cap_cuts_the_lowest_grade_first()                    // 중간 40과 높음 10의 솔리스 산출을 놓고 허용량 40: 중간 30과 높음 10이 남는다(48,000 천분 단위), 상세 노드와 집계 노드에서
#[test] fn quota_is_clamped_when_capacity_fell_and_no_price_was_seen()   // 가격 표본이 없는 해에 한 광산이 채굴권을 잃음: 새 할당량 <= 새 용량
#[test] fn quota_follows_last_years_price()                     // 준비 단계에서 할당량을 capacity의 절반으로; 수도의 가격을 1년 동안 110으로 고정: 할당량 + 10%; 75: − 10%; 90: 그대로
#[test] fn nation_without_a_site_has_no_quota()                 // 행 없음, 할당량 0, 발행되는 것 없음
#[test] fn sites_of_a_nationless_continent_stand_idle()         // 행 없음, 할당량 없음, 새해를 지나도 패닉 없음
#[test] fn other_mines_are_not_capped()                         // 철광산은 allowed_this_week가 None이고 산출이 기준선 실행과 같다
#[test] fn rights_are_saved_and_loaded_and_fees_conserve_coins()
```

- [ ] **4단계:** 실행하면 모두 실패한다. 설정 키, 컴포넌트, 준비, 시스템, 생산 작업의 훅 두 개, 명령을 더한다.
- [ ] **5단계:** 관문과 벤치. `metals_report`를 보고서의 기준선 옆에 놓는다(첫 할당량이 capacity이므로 연간 캔 단위는 1년째에 기준선과 같아야 한다). 커밋한다.

### 작업 2: 더하는 광맥

> **[사용자 12-14]** 패키지 B3. 작업 4, 5와 함께 한다. 이 계획의 데이터 행은 모두 한 패키지에서 바꾼다.

**목표:** 모든 대륙에 자기 금속을 조금씩 주어, 어느 대륙도 교역에만 전적으로 의존하지 않게 한다. 전체 규모 지도의 각 대륙에 솔리스 산지 둘과 아르젠 산지 둘 이상이 있고, 자유 지도에는 사용자가 승인한 노드에 사용자가 승인한 산지가 있으면 끝난다.

명세: G1.

**파일:**
- 읽기: `.superpowers/sdd/plan4m/veins-proposal.md` (+ `.ko.md`), 12-14에 쓰고 승인됨(U4m-2)
- 수정: `data/fullscale/map_nodes.csv`, `data/free/map_nodes.csv`, 산지의 시작 시설을 심는 모든 곳; `engine/fes-data/tests/catalogue.rs`, `tests/metals_rights.rs`, `tests/metals_purchases.rs` (새 행이 깨뜨리는 4단계의 세 테스트)
- 테스트: `tests/metals_veins.rs`

- [x] **1단계** (12-14에 끝남)**:** 제안서를 쓴다. 어떤 금속의 산지가 없는 대륙마다 그 금속을 위한 마을 노드 둘을 제안한다. 지형은 `mountain`이나 `hills`, 오늘 특산 산지가 아닌 곳, 대륙에 국가가 둘 이상이면 서로 다른 국가에 두며, 둘 중 적어도 하나는 그 국가의 수도 지역 안이다. 전체 규모 지도에서는 대륙 2, 3, 5에 솔리스와 아르젠 산지 각 둘, 대륙 4에 솔리스 산지 둘, 곧 솔리스 8곳과 아르젠 6곳이다. 노드 id, 국가, 지형, 가장 가까운 도시, 국가 수도까지의 경로 길이, 오늘 그 노드에 서 있는 것을 적는다. 지도에 수도 지역 안의 그런 노드가 없으면 제안서에 그렇게 적고 지역 밖의 가장 가까운 적격 노드를 적는다. Codex의 재검토에 따르면 무료 지도의 두 대륙 모두 수도 지역에 그런 노드가 없다(`data/free/map_nodes.csv`).
- [x] **2단계** (12-14에 끝남)**:** 자유 지도를 질문으로 제안서에 더한다. 자유 지도에는 국가가 하나씩인 대륙 둘이 있고, 첫째에는 솔리스 산지 하나, 둘째에는 아르젠 산지 하나가 있다. 명세 G1을 따르면 각 대륙에 없는 금속의 산지를 둘씩 주게 되는데, 이는 그 대륙이 이미 가진 금속의 산지 하나보다 많다. 두 선택지를 사용자 앞에 놓는다. 없는 금속의 산지 둘(규칙 그대로), 또는 하나(대륙이 이미 가진 금속보다 많지 않게). 위치도 질문에 넣는다. 수도 지역에 적격 노드가 없으면 사용자가 지역 밖 노드와 추가하지 않음 가운데 고른다.
- [x] **3단계: 사용자 관문** (12-14에 끝남)**.** 기획자가 제안서를 사용자에게 가져간다. 사용자가 승인한 노드에 대해서만 데이터를 바꾼다.

> **[사용자 12-14]** 결정 U4m-2: 전체 규모에 광맥 노드 14개; 자유 지도에는 `aur`에 아르젠 산지 2곳(`aur_n1_r2_c2_v2`, `aur_n1_r2_c1_v1`), `bor`에 솔리스 산지 1곳(`bor_n1_r2_c1_v1`); 모두 수도 지역 밖. 노드 목록은 `.superpowers/sdd/plan4m/veins-proposal.md`에 있다.
- [ ] **4단계: 실패하는 테스트 작성**

```rust
#[test] fn every_continent_has_two_sites_of_each_metal()   // 전체 규모 지도: 모든 대륙에 sp_solith >= 2, sp_argen >= 2; 합계 sp_solith 28, sp_argen 28
#[test] fn free_map_has_the_approved_sites()               // 3단계에서 사용자가 승인한 개수
#[test] fn added_sites_are_seeded_like_the_old_ones()      // 세계 시작 시 더한 산지에 광산이 서는 것은 시드 규칙이 같은 종류의 옛 산지에 광산을 세우는 경우와 정확히 같고, 그 광산은 무료 채굴권을 가진다
#[test] fn old_sites_are_unchanged()                       // 전체 규모 기준선의 20 + 22개 산지와 자유 지도의 1 + 1개 산지는 노드, 지형, 국가가 그대로
```

**[기획자 12-20]** 새 행은 기존 테스트 셋을 깨뜨리며, 이 작업이 그것들을 고쳐 쓴다. `each_specialty_tag_on_one_village`(`fes-data/tests/catalogue.rs`)는 U4m-2의 개수로 고친다. `nation_without_a_site_has_no_quota`(`tests/metals_rights.rs`)는 산지 하나를 뺀 준비 단계나 전체 규모 지도로 옮긴다. U4m-2 뒤에는 자유 지도의 모든 국가가 두 금속을 다 가지기 때문이다. `nation_without_mines_buys_on_its_capitals_market`(`tests/metals_purchases.rs`)는 준비 단계에서 `aur`의 아르젠 광산을 멈추거나 없앤다. `aur`가 아르젠 산지를 얻기 때문이다. 작업 2는 테스트 월드가 쓰는 자유 지도를 바꾸므로, 그보다 먼저 쓴 작업 4의 테스트는 작업 2 뒤에 다시 돌린다.

- [ ] **5단계:** 실행하면 실패한다. 데이터를 바꾼다. 관문을 돌리고, 벤치는 사용자에게 물어 그러라고 했을 때만 돌린다(실행 파일 4절, B3); 보고서에 `metals_report`를, 대륙별로 바꾸기 전후의 캔 단위와 함께 적는다. 커밋한다.

### 작업 3: 선매와 조폐국의 구매

> **[사용자 12-14]** 패키지 B2는 작업 0, 1, 3, 3A를 한 커밋으로 만든다.

**목표:** 광산의 금속을 국가의 비축 금속으로 들인다. 왕실이 정해진 가격으로 먼저 가져가고, 모자란 조폐국은 시장에서 산다. 비축 목표에 못 미치는 국가가 자기 광산의 금속을 저장이나 판매 전에 선매가로 가져가고, 광산이 없는 국가가 입찰 한도까지 수도 시장에서 사며, 목표에 이른 국가는 초과분으로 싼 금속만 사고, 모든 등급이 순분 함량으로 치러지고 기록되며, 이 모두에서 금속 항등식이 성립하면 끝난다.

명세: U2a, P1–P3, P2a, P3a, Y2, Y4. (P3b는 플랜 4c가 켠다. P4와 P5는 4b의 것이다.)

**파일:**
- 생성: `economy/metal_purchases.rs`
- 수정: `economy/coinage.rs`, `economy/coinage_system.rs`(이득), `economy/metals_math.rs`, `agents/production/job.rs`, `agents/production/job/output.rs`, `agents/defense.rs`, `engine/fes-data`(등급 계수를 퍼밀로), 시스템 등록, `stats/journal.rs`(이체 종류 하나), `tests/common/coinage.rs`
- 테스트: `tests/metals_math.rs`, `tests/metals_purchases.rs`

**인터페이스:**
- 사용: `Coinage::bullion_value`, `coinage_split::bullion_target`(4b); 지갑 목표와 `state_excess`(4a).
- 제공:

```rust
// metals_math.rs
pub fn unit_par(par: i64, grade: i64) -> i64;                      // U2a: par × grade / 1000
pub fn fine_mils(units: i64, grade: i64) -> i64;                   // U2a: units × grade, 순분 한 단위의 천분 단위
pub fn preempt_price(par: i64, grade: i64, preempt: i64) -> i64;   // P1: par × grade × preempt / 1_000_000
/// P1, P2. min(offered, gap_value / par, spendable / price), 0 아래로는 가지 않는다. `par`는 그 단위의 par이다.
pub fn preempt_units(offered: i64, price: i64, gap_value: i64, par: i64, spendable: i64) -> i64;
/// P3, P3a. price > cap이면 0; 아니면 min(available, gap_value / par, spendable / price). `par`는 그 단위의 par이다.
pub fn bid_units(available: i64, price: i64, cap: i64, gap_value: i64, par: i64, spendable: i64) -> i64;

// metal_purchases.rs
pub fn purchases_suspended(world: &WorldState, nation: usize) -> bool;   // P3b. 이 계획에서는 항상 false; 플랜 4c가 비상 중에 true로 만든다.
/// 이번 주에 각 국가가 선매로 더 가져갈 수 있는 양. 생산 전에 한 번 정하며, 금속을 가져가면 두 열이 모두 줄어든다.
pub struct PreemptBudget { pub gap_value: Vec<i64>, pub spendable: Vec<i64> }
pub fn preempt_budget(world: &WorldState, config: &SimulationConfig) -> PreemptBudget;   // 중단된 국가는 0
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preempted { pub nation: i32, pub facility: i32, pub item: i32, pub units: i64, pub coins: i64 }
/// 작업이 끝난 뒤: 모든 행의 순분 금속을 원가와 함께 비축 금속으로(`add_fine`, MetalSource::Bought); spent_on_metal이 오른다.
pub fn book_preempted(world: &mut WorldState, taken: &[Preempted]);
pub struct MintBidSystem;   // 매주, 국가의 일반 지출 전에
```

- gap_value = 비축 목표 − 비축 금속의 주화 가치, 0 아래로는 가지 않는다. P1과 P3의 spendable = 지갑 − 지갑 목표 × `mint.wallet_floor_permille` / 1000, 0 아래로는 가지 않는다. 상시 매입(P3a)에서는 gap에 한도가 없고 spendable = `state_excess`, 0 아래로는 가지 않는다. 비축 금속은 정수 단위로만 값을 친다. `carry`는 한 단위에 못 미치며 gap에서도 다른 어떤 값에서도 0으로 치고, 쓰이지 않는다.
- 선매 단계는 생산 작업에서 시설의 산출을 만드는 단계에 있으며, 작업 1의 주간 상한 뒤, `plan_storage` 앞이다. 솔리스나 아르젠 산출마다 낮은 등급부터, 시설의 노드가 속한 국가의 예산에 대해 `preempt_units`를 그 등급의 `unit_par`와 `preempt_price`로 적용한다. 가져간 단위는 산출 목록에 남고 가져간 것으로 표시된다. 같은 단계에서 주화는 `bank_reserve[nation]`에서 오늘 그 시설의 판매 대금을 받는 계정으로 `MetalPurchase` 종류의 분개 이체로 옮겨 가고, `Preempted` 행을 남긴다. 작업은 이미 `bank_reserve`, 소유자들의 현금 열, 분개를 빌리고 있다. 그 단계에서 대금을 치르지 않은 단위는 가져가지 않는다. 작업의 여유 검사(`has_output_room`)는 레시피가 투입을 쓰기 전에 돌며, 오늘은 한 줄이 닿을 수 있는 모든 셀에 대해 그 줄의 상한만큼의 여유를 요구한다. 솔리스나 아르젠 산출이 있는 시설에서는 그 대신 그 주의 배치를 작업이 마무리할 그대로 계획하고(등급 추첨, 배수, 작업 1의 상한을 작업이 이어서 쓰는 함수로, 또는 테스트가 놓은 배치), 그 배치에 대해 예산의 사본 하나로 실제 단계와 같이 낮은 등급부터 선매를 돌린 뒤, 남는 양을 셀별로 합해 그만큼의 여유를 요구한다. 실제 단계는 이 계획과 가져간 양을 그대로 다시 쓰므로 검사와 실행이 달라질 수 없고, 낮은 등급이 이미 쓴 돈을 높은 등급이 다시 세는 일도 없다. 기준 커밋에서 투입을 쓰기 전에 배치를 알 수 없는 경우(광산이나 변성소의 등급이 투입에 달렸는지는 작업 0이 적는다), 검사는 가능한 배치를 각각 따져 셀마다 가장 큰 필요량을 요구한다. 그래서 시장이 가득 찬 광산도 왕실이 가져가는 만큼은 생산하고, 그 주의 배치가 닿지 않는 셀에는 여유가 필요 없다. 왕실이 가져가지 않은 것은 그 시설의 하나뿐인 창고 적재량으로 `plan_storage`를 한 번 돌리고, 그 계획이 위탁할 것만 셀에 요구한다: 남은 두 단위가 같은 빈 자리를 각각 세지 않는다. 광산의 배치는 투입을 쓰기 전에 알 수 있다. 광산의 레시피에는 보조 도구만 있기 때문이다(두 데이터 세트의 `recipes.csv` 1012–1029). 변성 공방은 그 작업에서 확인한다. 배치를 알 수 없는 곳에서는 가능한 배치마다 예산의 사본과 창고 계획을 따로 두어 통째로 계획하고, 검사는 셀마다 그중 가장 큰 위탁량을 요구한다. 이것은 안전한 쪽이며, 실제로 나온 배치라면 들어갔을 주를 거절할 수 있다(gap 100어치와 주화 80: 중간 단위는 통째로 가져가지만, 가능한 상급 단위는 자리 하나가 필요하고, 상급 셀이 가득하면 그 주는 멈춘다). 그래서 배치가 닿지 않는 셀에는 여유가 필요 없다는 약속은 알려진 배치에만 성립한다. 실제 단계는 나온 배치에 대해서만 치른다. 창고는 플레이어의 것뿐이다: 작업은 플레이어의 시설에 대해서만 창고에 넣고 다른 소유자에게는 넣지 않으며(`production/job.rs` 376, 613), 검사도 그것을 지킨다. 다른 소유자에게는 창고 계획이 비어 있으므로 왕실이 가져가지 않은 것은 모두 셀에서 자리를 찾아야 한다.
- 가져간 단위는 묶음 안에 남는다. `Output`은 `stored` 옆에 `taken` 수를 얻으므로 묶음의 총산출은 숫자 하나이다. 보관과 선매가 그것을 나누기 전에 그 총산출에서 한 번만: 산출 임금과 급여 총액(가져간 단위는 시장으로 보낸 것과 똑같이 넘긴 것으로 센다), 작업 1의 `record_dug`, 작업 4의 `dug`와 `made`. `emit_costed`는 묶음의 원가를 가져간 단위까지 포함한 모든 단위에 나눈다. 가져간 단위의 원가는 왕실에 판 매출에 대응해 장부에 올리며, 그 매출은 선매가에 의한 시설의 수입이다. 묶음 전체를 가져간 주에도 그렇다. 가져간 단위는 운송도 없고 시장의 여유도 차지하지 않는다. "넘긴 양"은 가져간 양 + 보낸 양이며 보관한 양은 넣지 않는다. 이를 쓰는 두 자리 모두 같다: 작업 자신의 급여와 유지 시스템의 임금 추정(`production/upkeep.rs`의 `wages_due`). 용량 50, 기본 임금 100, 보관 30, 가져감 10, 보냄 10이면 고정 임금은 두 자리 모두 100 × 20 / 50 = 40이다.
- 시설은 인덱스 순으로 처리하므로 예산은 매번 같은 순서로 쓰인다. 작업이 시설을 병렬로 돌린다면, 가져가기는 저장 전에 계획된 산출 위를 한 줄로 도는 순차 패스이다. 보고서가 그것이 어디에 있는지 적는다.
- 노드에 국가가 없거나 `purchases_suspended`이면 아무것도 가져가지 않는다. 가져가지 않은 것은 오늘처럼 이어진다(P2a). `purchases_suspended`는 주가 시작될 때의 값으로 읽는다. 그 주 안에서 나중에 바뀐 것(플랜 4c는 생산 뒤인 Finance 단계에서 비상사태를 추첨한다)은 다음 주 생산부터 적용된다. 그 주의 값은 생산 전에 한 번 `PreemptBudget`과 주 단위 표시로 읽어 둔다. 그 주 뒤쪽의 조폐국 입찰과 왕실의 세공품 구매는 살아 있는 상태가 아니라 그 표시를 읽는다.
- `MintBidSystem`은 중단되지 않은 국가마다 수도의 시장에서 한다. 목표 아래(P3)에서는: 가격이 `unit_par` × `mint.market_bid_permille` / 1000 이하인 모든 등급의 솔리스와 아르젠 로트를 사며, 가격 ÷ 단위 par가 가장 낮은 로트를 먼저, 대금은 시장 가격으로 로트의 소유자에게 치른다. 목표에 이르렀거나 넘었으면(P3a) 가격이 그 `preempt_price` 이하인 로트를 사서 선매가를 치르며, 초과분으로 낸다. 국가 자신이 소유한 로트는 사지 않는다. 모든 구매는 치른 주화와 함께 `add_fine`을 지난다. 대금을 치를 수 있는 소유자의 로트만 견적하며, 시장의 수수료와 세금을 포함해 지갑이 실제로 낸 금액을 `cost`와 `spent_on_metal`에 올린다. 이 작업에서는 `quote_owned_where`로 견적하고, 작업 3A가 이를 `quote_open_where`로 옮긴다. 그러면 귀족의 로트를 살 수 있고 그 국가 자신의 로트는 사지 않는다.
- 원가와 이득(Y2): 세계 시작 시 `cost`는 시작 비축 금속의 par 가치이다. 4b의 주조 함수는 주조하는 단위에 대해 `take_cost`를 부르고, 찍은 주화 − 그 원가를 `mint_gain[nation]`에 더한다. `spent_on_metal`과 `mint_gain`은 새해마다 화면이 읽은 뒤에 0으로 둔다. `take_cost`는 단위가 나가기 전에 가진 순분 천분 단위를 carry까지 포함해 읽으므로, 분수로 산 금속도 원가를 지킨다. 낮은 등급 솔리스 3을 개당 48에 사면 1,800 천분 단위에 원가 144이다. 1단위를 주조하면 그중 80이 나가고 64가 carry 800과 함께 남는다.
- 방위 구매는 `solith`, `argen`, `solith_jewellery`, `argen_plate`의 모든 품목을 건너뛴다.
- `Coinage`는 여기서 섹션 버전 2를 얻는다. `add_bullion`은 `add_fine`이 되고, `received`는 `bought`와 `melted`로 나뉜다. 4b의 `assert_metal_identity`는 공유 이름의 공식으로 그 자리에서 다시 쓴다. 다음 4b 테스트는 같은 커밋에서 다시 쓰고 보고서에 적는다: `every_nation_starts_with_its_bullion_target`(bought와 melted 0), `added_bullion_is_minted_at_the_next_mint`(`add_fine(n, SOLITH, 10_000, 0, MetalSource::Bought)`, bought == 10,000), `no_metal_is_dug_as_a_number`(이제부터 광산이 비축을 채우므로, 비축이 `bought`와 `melted`가 기록한 것만큼만 오른다는 것, 곧 항등식을 단언한다), 그리고 `received`를 정하던 모든 테스트.

- [ ] **1단계: 실패하는 순수 함수 테스트 작성** (`tests/metals_math.rs`에 추가)

```rust
#[test] fn a_units_par_follows_its_grade() { assert_eq!(unit_par(100, 1000), 100); assert_eq!(unit_par(100, 1800), 180); assert_eq!(unit_par(80, 600), 48); assert_eq!(fine_mils(3, 1800), 5400); }
#[test] fn pre_emption_price_is_four_fifths_of_the_units_par() {
    assert_eq!(preempt_price(100, 1000, 800), 80); assert_eq!(preempt_price(80, 1000, 800), 64);
    assert_eq!(preempt_price(100, 1800, 800), 144); assert_eq!(preempt_price(80, 600, 800), 38);
}
#[test] fn crown_takes_what_it_needs_and_can_pay() {
    assert_eq!(preempt_units(40, 80, 3000, 100, 10_000), 30);   // gap이 제한한다
    assert_eq!(preempt_units(40, 80, 3000, 100, 800), 10);      // 지갑이 제한한다
    assert_eq!(preempt_units(5, 80, 3000, 100, 10_000), 5);     // 내놓은 양이 제한한다
    assert_eq!(preempt_units(40, 144, 3000, 180, 10_000), 16);  // 높은 등급: 더 적은 단위로 gap이 찬다
    assert_eq!(preempt_units(40, 80, 0, 100, 10_000), 0);
    assert_eq!(preempt_units(40, 80, 3000, 100, 0), 0);
}
#[test] fn bid_examples() {
    assert_eq!(bid_units(50, 90, 95, 2000, 100, 900), 10);
    assert_eq!(bid_units(50, 90, 95, 2000, 100, 100_000), 20);
    assert_eq!(bid_units(3, 90, 95, 2000, 100, 100_000), 3);
    assert_eq!(bid_units(50, 96, 95, 2000, 100, 100_000), 0);
    assert_eq!(bid_units(50, 80, 80, i64::MAX, 100, 1000), 12);   // 상시 매입은 게시된 80을 치른다
}
```

- [ ] **2단계:** 실행하면 실패한다. 구현하면 통과한다.
- [ ] **3단계: 실패하는 월드 테스트 작성** (`tests/metals_purchases.rs`)

```rust
// 등급별로 지정한 한 주의 산출은 `stage_output`으로 놓는다. 테스트가 따로 적지 않는 한 이 픽스처에서 시장 수수료와 세금은 0이다.
#[test] fn crown_takes_metal_at_the_pre_emption_price()        // 목표 아래의 국가, 광산의 한 주 중간 등급 솔리스 40: 비축 + 가져간 양, 지갑 − 가져간 양 × 80, 광산 소유자 + 가져간 양 × 80, bought + 가져간 양 × 1,000
#[test] fn high_grade_ore_is_paid_and_booked_by_its_fine_content()   // 높은 등급 솔리스 10단위를 가져감: 소유자 + 10 × 144, bought + 18,000, 비축 + 18
#[test] fn low_grade_is_taken_before_high()                    // 중간 30과 높은 10의 한 주, 중간 20단위 값의 gap: 중간 20을 가져가고 높은 등급은 없음
#[test] fn pre_empted_units_are_paid_counted_and_not_delivered()   // output == taken + stored + consigned; 할당량의 dug는 그 전부를 센다; 소유자의 수입은 MetalPurchase 종류의 분개 이체와 같다; 산출 임금은 선매를 끈 같은 주와 같다; 가져간 것에는 운송이 없다; 매출 원가는 가져간 단위를 덮으며, 40을 모두 가져간 주에도 그렇다
#[test] fn crown_takes_a_whole_week_when_the_market_is_full()   // 셀의 위탁 여유 0, 중간 솔리스 40의 산출을 놓고 40 전부를 살 예산: 광산은 생산하고 40을 가져가며 보낸 것은 0; 예산이 10이고 여유가 0이면 오늘처럼 그 주는 생산하지 않는다(30은 여유가 필요하다); 예산이 10이고 여유가 30이면 생산하며 10을 가져가고 30을 보낸다; 세 경우 모두 광산의 창고는 아무것도 받지 않는다(창고 여유 0)
#[test] fn room_check_spends_one_budget_across_grades()         // 중간 솔리스 1과 상급 솔리스 1을 놓고, gap 180에 쓸 돈 144: 중간 단위는 가져가고(gap 80과 주화 64가 남는다) 상급 단위는 가져가지 않는다; 상급 셀의 여유가 0이면 그 주는 생산하지 않고, 여유가 1이면 생산하며 지갑은 80을 낸다; 창고는 아무것도 받지 않는다(창고 여유 0)
#[test] fn room_is_asked_only_where_the_batch_lands()           // 고정한 광산의 중간 솔리스 50, gap 5,000에 쓸 돈 4,000, 중간 셀과 상급 셀이 모두 가득 참: 광산은 생산하고 50을 모두 가져간다
#[test] fn room_check_plans_storage_once()                     // 플레이어의 광산, 가져가지 않은 중간 1과 상급 1 솔리스, 그 창고의 빈 자리 하나, 두 셀 모두 가득: 그 주는 생산하지 않는다(따로 한 두 검사는 각각 그 자리를 찾았을 것이다); 빈 자리가 둘이면 생산하고 둘 다 창고에 든다; NPC 광산은 가져가지 않은 1단위, 시장 여유 0, 같은 빈 자리에서 생산하지 않는다
#[test] fn possible_batches_are_each_planned_whole()            // 배치를 알 수 없게 연출한 시설, 중간 1 또는 상급 1 솔리스, gap 100어치와 주화 80, 창고 여유 0, 상급 셀이 가득: 그 주는 생산하지 않는다; 상급 셀에 여유 1이 있으면 생산하고 실제로 나온 배치에 대해서만 치른다
#[test] fn fixed_wage_counts_taken_and_sent_units()             // 용량 50, 기본 임금 100, 플레이어 광산이 50 중 30을 보관, 10 가져감, 10 보냄: 고정 임금은 작업의 급여와 유지 추정에서 모두 40; 선매를 끄고 같은 30을 보관해도 40
#[test] fn released_metal_reaches_the_market()                 // 40 − 가져간 양은 전처럼 위탁되거나 저장된다
#[test] fn nation_at_its_target_takes_nothing_by_pre_emption() // 40 모두 시장으로 간다
#[test] fn nation_at_the_wallet_floor_takes_nothing()          // 지갑 == 지갑 목표 × 500‰: 가져가는 것도 입찰도 없다; 어떤 금속 구매로도 지갑이 줄지 않는다
#[test] fn pre_emption_is_paid_before_ordinary_state_spending() // 지갑이 하한을 10단위 값만큼 넘음: 10을 가져가고, 그 주의 일반 지출은 남은 것에서 시작한다
#[test] fn players_stored_output_is_pre_empted_first()         // 저장하도록 정한 플레이어의 광산: 창고는 산출 − 가져간 양을 받고, 플레이어는 가져간 양 × 80을 받는다
#[test] fn nation_without_mines_buys_on_its_capitals_market()  // 수도 시장에 70짜리 아르젠 로트, 목표 아래의 국가: 비축이 오르고, 로트의 소유자들은 단위당 70을 받는다
#[test] fn mint_pays_no_more_than_its_bid()                    // 중간 등급 솔리스 96: 사지 않는다; 95: 산다; 높은 등급 솔리스 171: 산다, 172: 사지 않는다
#[test] fn standing_bid_pays_the_posted_price_from_excess_only() // 목표에 이른 국가, 초과분 1,000: 솔리스 로트 가격 75 → 단위당 80으로 12단위; 가격 85 → 없음; 초과분 0 → 없음
#[test] fn mint_does_not_buy_its_own_lots()
#[test] fn defence_purchase_never_buys_metal_or_pieces()       // 방위 구매 1년: 가져간 것 중에 솔리스, 아르젠, 보석류, 식기가 없다
#[test] fn gain_is_booked_when_the_metal_is_struck()           // 준비 단계에서 비축과 cost가 0, 1년째에 솔리스 10을 80에 샀다: 그해 spent_on_metal 800, mint_gain 0; 다음 주조가 주화 1,000을 찍는다: mint_gain 200, spent_on_metal 0
#[test] fn cost_follows_metal_at_its_average()                 // 80에 10, 90에 10을 사고 5를 주조: 원가 425가 나가고 mint_gain 75
#[test] fn cost_stays_with_a_fraction()                        // 낮은 등급 솔리스 3을 개당 48에 삼: bullion 1, carry 800, cost 144; 1단위 주조: 원가 80이 나가고 64가 남으며 mint_gain 20
#[test] fn start_bullion_shows_no_gain()                       // 기본값에 구매를 끈 1년째: 모든 국가의 mint_gain == 0
#[test] fn payments_match_the_journal()                        // 국가와 해마다: spent_on_metal == 그 지갑에서 나간 MetalPurchase 종류 저널 이체의 합
#[test] fn metal_identity_holds_with_purchases()               // 30년, 시드 1..=3: 매 새해 assert_metal_identity   // [사용자 12-14] 따로 만들지 않는다. 장기 테스트 파일의 단언으로 넣는다(실행 파일 3절)
#[test] fn supply_stays_on_or_under_the_path_with_mines()      // 30년, 시드 1..=3: 매 턴 4b의 assert_on_or_under_path   // [사용자 12-14] 따로 만들지 않는다. 장기 테스트 파일의 단언으로 넣는다(실행 파일 3절)
#[test] fn metal_purchases_conserve_coins_and_are_saved()      // 5년 동안 매 턴 assert_conserved; assert_saved_and_loaded
```

- [ ] **4단계:** 실행하면 실패한다. 열, 작업의 단계, 시스템, 주조 함수의 이득, 방위 구매의 건너뛰기를 구현하고, 위에 적은 4b 테스트를 다시 쓴다.
- [ ] **5단계:** 관문과 벤치. 보고서에 `metals_report`를 적는다. 대륙별로 경로 대비 공급량, 국가별로 등급별 선매한 금속과 산 금속. 커밋한다.
- [ ] **6단계 [사용자 12-20]:** G5a. `crown_shares`가 이번 주 각 국가가 원하는 주화 금속을 그 나라 광산들에 주간 할당량에 비례해 나눈다. `open_metal_week`가 작업이 병렬로 계획하기 전에 이 몫을 예산과 함께 `MetalWeek`에 고정하며, 저장하지 않는다. `planned_output`은 시장 계획에 광산의 몫을 더하되 용량과 할당량을 넘지 않는다. 플레이어의 광산은 전과 같이 계획한다. 테스트를 먼저 쓰고, 바꾸기 전후의 `metals_report`를 적는다. 커밋한다.

### 작업 3A: 귀족과 국가의 로트, 국가의 비축 금속 매물

**목표:** 귀족과 국가가 시장에서 팔 수 있게 하고, 국가가 조폐국이 그동안 쓰지 못하도록 따로 떼어 비축 금속을 매물로 내놓을 수 있게 한다. 둘 다 로트를 소유하고 팔릴 때 대금을 받으며, 국가가 내놓은 비축 금속은 따로 떼어지고, 판매는 어떻게 채워져도 한 번만 정산되며, 이 모두가 저장에서 살아남으면 끝난다.

명세: W6, Y4, C1. 출시되는 게임에서 매물을 부르는 곳은 플랜 4c의 비상(X3a)뿐이다. 이 작업은 인터페이스를 만들고 테스트한다.

**파일:**
- 수정: `economy/markets/lots.rs`와 로트의 소유자에게 대금을 치르는 모든 곳, `economy/coinage.rs`, `economy/metal_purchases.rs`, 시장 섹션의 저장 검증
- 테스트: `tests/metals_lots.rs`

**인터페이스:**
- 제공:

```rust
// economy/markets/lots.rs — owner_key와 decode_owner가 Account::Noble에 태그 5를, Account::BankReserve에 태그 6을 얻는다(주권 소유자); commissions.rs와 storage.rs는 같은 쌍을 읽는다; lots/pledges.rs와 lots/reservations.rs는 태그 0–4를 유지하고 나머지를 불러올 때에도 거절한다; 시장 섹션은 새 버전을 얻는다. `LotBook::deposit`과 위탁 호출들은 주권 소유자를 거절한다: 그 로트는 `consign_sovereign`으로만 들어온다. 둘은 하나의 비공개 검사 삽입 위에 서므로 어떤 호출자도 그것을 지나 장부에 닿지 못하고, 거절된 호출은 어떤 비축도 바꾸지 않는다. `consign_agency`와 대리 위탁 계약의 체결은 주권 소유자를 거절하고, `agency::validate_shelf`는 불러올 때 그것을 거절한다. 대리 위탁 계약의 보관자에게도 위탁자와 같은 규칙을 적용한다: `agency.rs` 116은 보관자에 대해서도 `lot_owner_currency`를 묻고, 이제 그 함수가 귀족과 국가에 답하므로, 체결, `consign_agency`, 불러오기는 각각 어느 역할이든 주권 계정을 명시적으로 거절한다
/// Account::Noble과 Account::BankReserve에 대해 참. 모든 구매 형태가 그런 로트를 뺀다: `quote`, `quote_before`, `quote_owned`, `quote_owned_where`, `quote_shelf`, `take_purchase`, `units`, `owned_units`, `units_before`, `eligible_owned_units`. `units_before`는 자기 필터에 이 검사를 넣는다. `units`는 주권 로트가 없는 셀에서만 빠른 경로(물리 단위에서 예약을 뺀 것)를 탄다: 장부는 `agency_cells`를 두듯 `sovereign_cells`를 둔다. `select`와 `units_where`는 이를 위해 바꾸지 않으므로 `owned_by`와 `withdraw_owned*`는 여전히 소유자의 로트에 닿는다. 판매 순서 [사용자 12-13f]: `select`는 가계와 주권 소유자의 로트를 먼저 도착 순서로 돌고, 그 뒤 나머지를 도착 순서로 돈다. `sovereign_cells`는 삽입이 성공한 뒤 표시하고, 그 셀의 마지막 주권 로트가 떠날 때 지우며, 장부를 읽을 때 다시 끌어내고, 미리보기에서는 장부와 함께 움직인다.
pub fn is_sovereign(owner: Account) -> bool;
pub fn quote_open_where(&self, cell: usize, buyer: Account, units: i32, eligible: impl Fn(Account) -> bool) -> Vec<LotFill>;   // quote_owned_where와 같되 주권 로트를 포함한다; open_units_where(cell, buyer, eligible)는 그 집계. `eligible`은 호출하는 쪽이 그 소유자의 현금 칸을 쥐고 있을 때에만 주권 소유자를 받아들인다
pub(crate) fn quote_open_shelf(&self, cell: usize, buyer: Account, units: i32, eligible: impl Fn(&LotFill) -> bool) -> Vec<LotFill>;   // quote_shelf(대리 위탁 재고와 열린 환전 쌍)와 같되 `eligible`이 받아들이면 주권 로트를 포함한다; 수량을 정하는 집계도 같은 검사를 쓴다; 순서는 `select`의 순서다: 가계와 주권 로트 먼저, 그 뒤 나머지, 각각 도착 순서
// LotBook, 장부를 떼어 쥔 작업용: quote_open_before(cell, buyer, units, cutoff, eligible)와 open_units_before(cell, cutoff, eligible). quote_before, units_before와 같고 도착 기준선도 같다
/// 주권 로트가 시장에 들어오는 단 하나의 길. `sovereign_seat`가 그 소유자에 대해 답해야 하고 셀의 시장이 그 대륙에 있어야 한다. 국가의 원금속 솔리스·아르젠 로트는 또한 중간 등급이어야 하고 그 국가 자신의 수도 시장에 있어야 한다. 그런 뒤 넣는다. 아니면 아무것도 바꾸지 않고 거짓.
pub fn consign_sovereign(ctx: &mut SimContext, cell: usize, owner: Account, units: i32, intake_price: i32) -> bool;
/// 주권 로트의 판매마다 한 행. 모든 구매가 지나는 `LotBook::consume` 안에서 쓴다(거두기는 그것 없이 로트를 뺀다). 로트 장부에 판매 순서로 두고 시장 섹션과 함께 쓴다. 한 행은 체결 하나의 단위를 담으므로 4단위 체결 하나는 한 행이다. `settle_sovereign_sales`만 지운다.
pub struct SovereignFill { pub owner: Account, pub cell: u32, pub units: i32 }
// sovereign_seat(world, nodes, owner) -> Option<(node, continent)>: 귀족의 자리는 그 도시, 국가의 자리는 그 수도다. id가 표 밖이면 None. `lot_owner_currency`는 두 소유자에 대해 이것으로 답하고, 진입(`consign_sovereign`), 해외 판매 갱신(`pricing/foreign.rs` `pair` 228), 가격 책정, 불러올 때의 검사가 모두 이 한 함수에 묻는다. 그래서 받아들여진 로트는 그 시장에서 국내 로트이고 다시 불러와진다
// metal_purchases.rs
/// 국가의 비축 금속을 최대 `units`까지 수도 시장에 Account::BankReserve(nation)이 소유한 중간 등급 로트로 내놓는다(`Coinage::offer_bullion`). 내놓은 단위를 돌려준다: 비축 금속이나 시장의 여유가 모자라면 그보다 적다.
pub fn offer_bullion_lots(ctx: &mut SimContext, nation: usize, metal: usize, units: i64) -> i64;   // 먼저 대기열을 정산한다; 로트는 `consign_sovereign`으로 들어간다. 시장이 실제로 받은 양을 돌려준다. 거절된 것은 `bullion`에 남는다
/// 먼저 `settle_sovereign_sales`를 돌린 뒤, 그 국가의 팔리지 않은 솔리스와 아르젠 로트를 거두고 시장이 실제로 돌려준 수를 `withdraw_offer`에 넘긴다. 단위를 돌려준다.
pub fn withdraw_bullion_lots(ctx: &mut SimContext, nation: usize) -> i64;
/// 주권 체결의 대기열을 비우며 행마다 한 번, 순서대로 처리한다. 국가의 원금속 행: `Coinage::settle_offer`(offered − units, sold + units, 원가는 `take_cost`로 나간다), 파는 쪽이 주화 0을 받았을 때에도. 그 밖의 행은 카운터가 필요 없다. 주화는 옮기지 않는다: 판매 대금은 소비된 자리에서 이미 치렀다. Markets 단계의 마지막 시스템으로, Cleanup 단계의 마지막 시스템으로, 그리고 비축 금속이나 매물을 옮기는 모든 함수(매물 내놓기, 거두기, 조폐국의 주조, 재주조, 비축으로 들어오는 구매)의 첫머리에서 돈다. 읽기는 이것을 돌리지 않는다.
pub fn settle_sovereign_sales(ctx: &mut SimContext);
/// 국가가 판 로트에 대해 지갑이 입금되는 자리에서, 시장의 수수료와 세금을 뺀 뒤 실제로 받은 주화로 부른다: `sale_proceeds` + coins. 통계이며 어떤 규칙도 읽지 않는다.
pub fn nation_sale_paid(world: &mut WorldState, nation: usize, coins: i64);
```

- 귀족의 로트는 귀족의 지갑으로, 국가의 로트는 국가의 지갑으로 치르며, 같은 경로에서 가계의 로트가 무는 수수료·세금·중개 수수료를 그대로 물리고 중개 수수료의 이월 나머지도 같다(`markets/commissions.rs`는 시장과 소유자로 이를 구분하며, 일반 판매자의 이월은 건드리지 않는다). 둘 다 자기 대륙의 시장에서만 판다. 로트 장부의 `deposit`은 지리를 모르므로 주권 소유자를 아예 거절하고, `consign_sovereign`이 유일한 문이다: 넣기 전에 소유자와 시장의 대륙을 확인한다. 그래서 파는 쪽의 통화는 언제나 시장의 통화이고, 어느 쪽에도 환전이 필요 없다.
- **[사용자 12-13d]** 누가 주권 로트를 사며 각 경로가 어떻게 요청하는가. 가계: `pricing/reprice.rs`가 사고 `agents/purses_systems.rs`가 같은 시스템 안에서 치른다. 셀에 대리 위탁 재고가 있거나 환전 쌍이 열려 있으면 이 경로는 진열(`quote_shelf`)을 견적한다. 그 자리에서는 `quote_open_shelf`를 쓰며, 이것은 오늘 고르는 일반 로트와 외국 로트를 그대로 두고 파는 쪽의 통화가 시장의 통화일 때에만 주권 로트를 더한다. 같은 검사가 매물 집계에도 쓰인다(`pricing/consumption.rs`와 `pricing/foreign.rs`의 `domestic_offer`와 `quote_stock`). 그 밖에는 `quote_open_where`를 쓴다. 투입을 사는 시설(`agents/production/job.rs`): `eligible_owner`와 지급이 두 소유자를 얻고, 작업은 이미 쥐고 있는 `bank_reserve` 옆에 귀족들의 지갑을 빌린다. 집계 상인(`agents/merchants/flow_requests.rs`와 `flow_job.rs`): 국내 흐름은 로트 장부를 떼어 쥐므로 자신의 도착 기준선과 함께 `quote_open_before`와 `open_units_before`로 요청하고, 이번 처리에서 도착한 로트는 여전히 같은 처리에서 되팔리지 않는다. 그 `unreachable!` 갈래는 지급하는 갈래가 되어, 다른 현금 열과 함께 떼어 온 귀족들의 지갑과, 흐름이 이미 떼어 쥔 국가 준비금에 입금하며 두 번째 사본을 만들지 않는다. 국가별로 받은 금액은 잔액을 되돌려 놓을 때 `nation_sale_paid`에 한 번 넘긴다. 플레이어 자신의 시장 구매(`commands/trade.rs`): 주문이 표시를 싣고 `clear_market_order`가 넘겨 주며, 검사와 실행 모두 시장의 통화로 치르는 직접 주문에만 주권 로트를 받아들인다. 그리고 이 계획의 구매자인 조폐국, 귀족, 왕실이며, 누구도 자기 로트는 사지 않는다. 다른 경로는 요청하지 않는다: 국방 조달, 계약, 예약 주문과 그 예약, 벤처, 그리고 상세 상인의 구매·운송·차량 교체(로트 장부를 직접 읽는 `merchants/job_search.rs`, `job_freight/replacement.rs`)는 자기 형태를 유지하므로, 주권 재고만 있는 셀에서든 섞인 재고의 셀에서든 이 로트를 보지 못한다. 계약의 선택과 벤처의 순위는 걸러진 집계로 셀을 고른다. 작업 0의 호출자 목록이 그 확인이다. 진열대에서는 하나의 검사가 집계와 구매에 함께 쓰인다: `owner != buyer && listed_at(lot) && route_eligible(lot) && (!is_sovereign(owner) || (allowed_buyer && seller_currency == market_currency))`. 대리 위탁 로트는 지금처럼 열린 계약 아래에서 환산 가격이 하한 이상일 때만 진열된다(하한 100에 99는 진열되지 않고 100은 된다). 일반 가계 판매자는 시장의 통화가 아니어도 된다. 운반자를 알기 전의 흐름 집계(`flow_job.rs` 435, 500)는 상한이다. 수량은 구매자를 안 뒤 다시 정한다(`move_owned` 532). 작업의 500과 508, `flow_requests.rs`의 147과 160은 견적과 집계를 함께 바꾼다. 302–304가 둘의 일치를 단언하기 때문이다. 수입(`flow_job/imports.rs`)은 닫힌 형태를 유지한다.
- 주권 로트를 요청하는 경로는 견적을 두 번에 걸쳐 정산한다. 먼저 아무것도 바꾸지 않고: 체결마다 받는 쪽의 통화, 현금 칸, 수수료, 사는 쪽이 감당할 수 있는 금액을 확인한다. 통과하지 못한 체결은 빼고 그 소유자 없이 견적을 다시 낸다. 그런 뒤에야 로트를 소비하고 주화를 옮긴다. 사는 쪽은 치르지 못할 로트를 소비하지 않는다.
- 주권 로트는 담보로 잡거나, 예약 주문용으로 잡아 두거나, 보관소에 넣을 수 없다: `lots/pledges.rs`, `lots/reservations.rs`, `storage.rs`가 거절하고, 그런 담보·예약·보관 행이 든 저장은 불러올 때 거절한다. 불러올 때 시장은 주권 로트마다 소유자의 id가 표 안에 있는지, 시장이 소유자의 대륙에 있는지, 국가의 원금속 로트가 중간 등급인지도 확인한다. 작업 0이 내놓은 로트에 닿을 수 있는 부패나 상함을 찾으면 보물 품목의 로트는 거기서 뺀다. 주권 로트는 상함을 지지 않는다: 그 칸의 다른 소유자들이 손실 전부를 진다. [빌더, 플래너가 12-20에 받아들임] 요청이나 예측의 수량은 `post::fillable_units`로 잰다: 닫힌 수량에, 그 요청을 채우는 경로인 `flow_requests`의 대륙 검사를 통과하는 주권 로트를 더한 것이며, 그래서 출시된 게시는 바뀌지 않는다. [빌더, 플래너가 12-20에 받아들임] `validate_lot_owners`는 로트, 보관 행, 예약, 담보, 중개 수수료 이월의 키를 확인한다. 담보 후보(`lots/pledges.rs`)는 평가하기 전에 주권 로트를 빼고, 보관료는 불러올 때만이 아니라 쌓이기 전에 주권 항목을 건너뛰며, 승계는 주권 소유자의 로트를 고쳐 쓰지 않는다. 국가의 원금속 로트는 또한 진입 때와 마찬가지로 불러올 때에도 자기 수도 시장에 있어야 한다.
- 내놓은 비축 금속은 그 국가의 로트로서 한 번만 존재한다. `Coinage::offered`는 Y4 항등식을 위해 그것을 비춘 값이다: 한 턴 안에서는 `Account::BankReserve(nation)`이 소유한 로트의 원금속 솔리스와 아르젠 단위에, 주권 체결의 대기열에 아직 남은 그런 로트의 단위를 더한 것과 같다. 턴과 턴 사이에는 대기열이 비어 있어 로트와 같다. 판매 하나는 (로트, 대기열, offered, sold) = (10, 0, 10, 0) → 소비 때 (4, 6, 10, 0) → 정산 때 (4, 0, 4, 6) → 거둘 때 4가 비축으로 돌아가며 (0, 0, 0, 6)으로 흐른다. 저장은 턴과 턴 사이에 하며 불러올 때 확인한다: `offered`는 그 국가의 원금속 로트와 같아야 한다. 시장 섹션이 대기열을 담으므로 턴 안에서 찍은 단계 기록에는 행이 들어 있고, 그 섹션을 불러오는 리플레이는 로트와 함께 행을 되찾는다. 대기열에 행이 있는 저장 파일은 모든 빌드에서 `Simulation::load`가 거절한다. 미리보기는 두 경로 모두에서 대기열을 로트 장부와 함께 되돌린다. 물리 수지(Y5)는 로트와, 사 간 쪽의 재고를 그것이 놓인 자리에서 세며 `offered`나 대기열을 더하지 않는다. 국가의 원금속 로트는 언제나 내놓은 비축 금속이다: 왕실의 보물은 세공품뿐이다(작업 4). 해외 판매 집합(`foreign_sales`)은 끌어낸 값이며 섹션에 없다(`lots.rs` 939는 빈 채로 시작한다). 그래서 시장 섹션을 불러온 리플레이 단계나 미리보기 뒤에는, 전체 불러오기와 턴 시작이 하듯, 현지 집계를 묻기 전에 통화를 갱신한다.
- V44 구매(실행 계획 9절): 플레이어 주문은 주문할 때 물건을 가져가고 창구가 닫힐 때 치르며, 그 사이에 취소할 수 있고 저장 파일에 남을 수도 있다. 이 주문의 판매 시점은 창구가 닫힐 때다. 그래서 체결은 `hold_owned`가 아니라 `settle_open`에서 대기열에 넣는다. 그때까지 열린 영수증이 쥔 수량은 `offered` 대조와 불러올 때의 검사에서 여전히 그 국가의 로트로 센다. `restore_held`는 주권 셀 표시를 되살리고, 정산 경로는 직접 주문의 열린 형태로 견적한다.
- 비축 금속 한 순분 단위는 중간 등급 한 단위로 내놓는다.
- 연간 주조와 플랜 4c의 재주조는 `bullion`만 읽으므로 매물로 나온 금속은 주조되지 않는다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn noble_and_nation_can_own_a_lot()                    // Account::Noble과 Account::BankReserve의 예치는 성공한다; 음수 id는 여전히 거부된다
#[test] fn owner_is_paid_on_every_route_that_asks()             // 귀족의 로트와 국가의 로트를 각각 가계, 시설의 투입 구매, 집계 상인, 플레이어가 사고, 귀족의 로트는 조폐국도 산다(조폐국에는 국가의 로트가 나오지 않는다: 국가는 자기 수도의 시장에서만 팔고, 조폐국은 자기 것을 사지 않는다): 지갑은 가계 판매자가 받았을 금액만큼 오르고, 각각 분개 이체 하나, 시장의 통화로, 패닉 없음. 귀족의 로트는 픽스처가 놓은 원금속 로트다(세공품은 작업 4에서 온다)
#[test] fn other_routes_never_see_a_sovereign_lot()            // 재고가 귀족의 로트와 국가의 로트뿐인 셀: 국방 조달, 계약, 예약 주문, 벤처, 상세 상인의 구매와 그 차량 교체는 각각 0단위를 찾고 아무것도 가져가지 않으며 패닉하지 않는다; `physical_units`는 여전히 그 재고를 세고 `owned_by`는 소유자마다 자기 것을 준다. 이어서 같은 셀에 일반 1단위와 주권 1단위가 가격 25로 함께 있을 때: 그 경로들은 각각 정확히 1을 정하고 사며 25를 쓴다; 일반 단위만 있을 때 `units`와 `physical_units`는 빠른 경로에서 1과 1, 주권 단위가 곁에 있으면 빠른 경로 밖에서 1과 2, 마지막 주권 단위가 떠나면 다시 빠른 경로에서 1과 1이다; 부분 제거, 다시 불러오기, 두 미리보기 복원은 셀이 섞여 있는 동안 1과 2를 유지한다; 수입은 기준선에서 `units_before`로 1을 세고 1을 가져간다
#[test] fn owner_sees_and_withdraws_what_buyers_cannot()        // 10을 내놓고 6이 팔림: `owned_by` 4, `physical_units` 4, 닫힌 견적과 집계는 0, `withdraw_owned_with_basis`는 4를 돌려주고 행을 쓰지 않는다; 일반 소유자의 예약 재고와 대리 위탁 재고는 전처럼 세고 거둔다
#[test] fn sovereign_lots_sell_in_the_first_rank()              // 상인의 로트가 먼저, 다음에 국가의 로트, 다음에 가계의 로트가 도착, 각 1단위, 셋 다 살 수 있는 구매자: 수요 1은 국가의 것을, 2는 국가와 가계의 것을, 3은 상인의 것을 마지막으로 가져간다; 묻지 않는 경로는 가계의 것, 다음에 상인의 것을 가져간다   [사용자 12-13f]
#[test] fn household_buys_a_sovereign_lot_where_exchange_is_open()   // 시장 자체 통화의 주권 1단위와 외국 상인의 1단위가 있는 셀, 그 상인의 환전 쌍에 자금이 있고 무관한 두 번째 쌍이 열려 있다: 가계는 주권 단위를 먼저, 상인의 것을 환전으로 사고, 집계는 둘 다 내놓았다; 상인이 위탁한 하한 가격의 대리 위탁 로트 1과 주권 로트 1이 있는 셀에서는 둘 다 사되 주권 로트가 먼저이고 각자 자기 판매자에게 지급된다; 하한보다 낮은 가격의 대리 위탁 로트는 세지도 사지도 않는다
#[test] fn aggregated_flow_buys_once_and_respects_its_cutoff()  // 10을 내놓고 국내 흐름이 4를 산다: 로트 6, 대기열에 4단위, 지갑은 받은 금액만큼 한 번 오르고 `nation_sale_paid`는 한 번 불린다; 그 처리 도중에 도착한 주권 로트는 그 처리에서 사지 않는다
#[test] fn unpayable_fill_is_dropped_before_anything_moves()   // 치를 수 있는 로트 하나와, 작업이 소유자의 현금 칸을 쥐고 있지 않은 로트 하나의 견적: 앞의 것만 산다; 둘째 로트, 그 소유자, 모든 잔액은 그대로
#[test] fn seller_bears_the_markets_charges()                  // 25짜리 4단위, 세금 10, 남은 90에 중개 수수료 40‰: 파는 쪽은 87을 받고, 수수료는 3에 이월 600, `sale_proceeds` + 87; 순액이 0인 체결도 소유권을 옮기고 원가를 내보낸다
#[test] fn title_is_booked_after_the_sale_is_paid()            // 가계가 내놓은 10단위 중 4를 사고 같은 가격 시스템에서 2를 더 산다: 그 시스템이 끝나면 지갑은 두 지급만큼 올라 있고 로트 4, 대기열에 6단위, offered 10, sold 0; 단계가 끝나면 offered 4, sold 6이고 지갑은 정산으로 바뀌지 않는다; 그 뒤의 거두기는 4를 돌려준다
#[test] fn sovereign_lots_cannot_be_pledged_held_or_stored()   // 담보, 예약 주문의 예약, 보관, 일반 `deposit`, 다른 대륙 시장에 대한 `consign_sovereign`: 각각 거절; 그런 담보·예약·보관 행이 있거나, 주권 로트가 소유자의 대륙 밖 시장에 있거나, 소유자 id가 범위를 벗어났거나, 국가의 원금속 로트가 다른 등급인 저장은 불러올 때 거절한다; 자기 대륙에 있는 국가의 상급 원금속 단위와 다른 국가의 수도에 있는 중간 단위는 `consign_sovereign`에서도 불러올 때도 똑같이 거절된다; 주권 소유자의 대리 위탁 계약은 체결 때와 불러올 때 거절된다; 거절된 호출은 bullion, `offered`, 재고를 그대로 둔다; 귀족이나 국가를 보관자로 지정한 상인의 계약은 체결, `consign_agency`, 불러오기에서 거절되며, 주권 위탁자와 따로 시험한다
#[test] fn partly_sold_lot_settles_once()                      // 수수료 0; 솔리스 10을 내놓고 4가 팔림: offered 6, sold 4, sale_proceeds == 4 × 가격, cost는 그 4/10만큼 감소; 나머지 6이 한 주 뒤 팔림: offered 0, sold 10, 두 번 세는 것 없음
#[test] fn offered_bullion_cannot_be_struck()                  // 새해 전에 비축 금속을 모두 내놓음: 그 국가에 대해 조폐국이 0을 주조; 그 뒤에 되찾으면: 다음 주조에서 주조된다
#[test] fn withdrawn_lots_return_to_bullion()                  // 구매자 없음: withdraw_bullion_lots 뒤 bullion은 전과 같고 offered 0, sold 0; 10을 내놓고 4가 소비되었으나 아직 대기열에 있음: 4를 먼저 정산하고 6이 돌아온다
#[test] fn offer_is_capped_by_bullion_and_by_market_room()
#[test] fn sovereign_lots_are_saved_and_loaded()               // 체결 전, 부분 체결 뒤, 거둔 뒤에 턴과 턴 사이에서 저장: 이어서 돌린 각 실행은 로트, bullion, offered, sold, cost, carry, 지갑, sale_proceeds, 분개장에서 끊지 않은 실행과 같다; Finance의 구매(조폐국이 귀족의 로트를 산다)가 Markets 단계 뒤에 로트를 소비한 턴도 빈 대기열로 끝나고, Markets 전에 도는 플레이어의 주문이 있는 턴도 그렇다; 대기열에 행이 있는 저장 파일은 거절된다; `offered`가 그 국가의 원금속 로트와 다른 저장도 거절된다
#[test] fn step_records_and_previews_carry_the_queue()          // 가계가 내놓은 10 중 6을 사는 턴을 단계별로 기록: 가격 시스템 뒤의 기록은 로트 4와 대기열 6단위를 담고 해시는 패닉 없이 떠진다; 단계별로 리플레이하면, 가격 시스템을 실제로 돌릴 때도 그 섹션을 대신 불러올 때도, 턴은 offered 4, sold 6, 빈 대기열로 끝난다; 플레이어가 주권 로트를 사는 미리보기는 복제 경로에서도 다시 불러오는 경로에서도 로트, 대기열, offered, sold를 그대로 둔다. 저장된 해시와 비교하는 것은 없다. 이 테스트는 크레이트 안의 것으로, 두 경우 모두 비우기 단계를 돌린 뒤 재동기화 전에 필드를 읽는다. 그래서 빠진 비우기는 sold 0으로 드러나고 기록된 섹션에 가려지지 않는다. 같은 기록에서 외국 상인의 단위 곁에 있는 국내 주권 단위는 다시 불러오기 전에도 뒤에도, 다음 턴 전에, 닫힌 현지 집계 0을 준다
#[test] fn metal_identity_holds_with_offers()                  // 위 테스트의 각 단계 뒤 assert_metal_identity(Y4), 그리고 그 국가의 원금속 로트를 직접 센다: 로트 + 대기열의 단위 == offered. `fine_outside_coins`는 아직 없다; 작업 4가 매물에 대해 확인한다
#[test] fn nothing_is_offered_in_this_plan()                   // 각본 없이 30년: 모든 국가의 offered == 0이고 sold == 0   // [사용자 12-14] 따로 만들지 않는다. 장기 테스트 파일의 단언으로 넣는다(실행 파일 3절)
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 4: 보물

**목표:** 원금속, 보석류, 식기를 부의 저장고로 만든다. 사면 보관하고, 닳지 않고, 돈이 모자랄 때 팔리며, 조폐국에는 적어도 그 안의 금속만큼의 값이 있다. 가계가 산 것이 재고로 들어가고, 귀족과 왕실이 세공품을 사며, 돈이 모자란 가계와 귀족이 보물을 시장에 내놓고, 조폐국이 입찰가 이하로 매겨진 세공품을 사서 그 안의 금속을 위해 녹이며, 어떤 세공사도 조폐국도 투입한 것보다 많은 금속을 돌려주지 않고, 물리적 수지가 성립하면 끝난다.

명세: W1–W7, W2a, W4a, Y5.

**파일:**
- 생성: `economy/treasure.rs`, `economy/treasure_demand.rs`, `economy/metal_flows.rs`
- 수정: `economy/metals_math.rs`, `economy/metal_purchases.rs`(입찰에 세공품), `agents/production/job/output.rs`(세공사의 승수 상한; `split_outputs`에서의 깎기), `agents/production/job.rs`(깎기를 위해 묶음이 쓴 순분 금속), `economy/pricing/reprice.rs`, `economy/pricing/consumption.rs`, `economy/household_cash.rs`, `agents/nobles.rs`, `engine/fes-data`(태그), `data/fullscale/goods.csv`, `data/free/goods.csv`, `data/fullscale/recipes.csv`, `data/free/recipes.csv`, 시스템 등록, 설정 파일
- 테스트: `tests/metals_math.rs`, `tests/metals_treasure.rs`

**인터페이스:**
- 데이터. `solith`, `argen`, `solith_jewellery`, `argen_plate`에 태그 `treasure`. 세공사의 제조법은 두 데이터 세트에서 모든 시대에 한 점에 금속 2단위를, 부속품 하나에 아르젠 1을 든다(명세 W4):

| 제조법 | 오늘의 금속 | 이제부터의 금속 | 산출 (변경 없음) |
|---|---|---|---|
| `goldsmith_e1` | 솔리스 6 | 6 | 보석류 3 |
| `goldsmith_e2` | 6 | 10 | 5 |
| `goldsmith_e3` | 6 | 16 | 8 |
| `goldsmith_e4` | 6 | 24 | 12 |
| `silversmith_e1` | 아르젠 8 | 8 | 식기 4 |
| `silversmith_e2` | 8 | 15 | 식기 6, 부속품 3 |
| `silversmith_e3` | 8 | 25 | 식기 10, 부속품 5 |
| `silversmith_e4` | 8 | 40 | 식기 16, 부속품 8 |

- 산출 열은 제조법의 등급 줄을 합한 것이다(시대 4 금세공사: 낮음 5, 중간 6, 높음 1). 쓴 금속의 등급보다 높은 줄은 그 등급으로 나온다(`capped_output`). 중간 금속이면 낮음 5점과 중간 7점, 곧 24,000에서 20,000 천분 단위이다.
- 제공:

```rust
// fes-data: GoodTags::TREASURE, 태그 `treasure`에서 읽는다
// metals_math.rs
/// W4. 한 품목 한 단위의 순분 천분: metal_in × grade / pieces_out. 원금속: content_mils(1, 1, grade).
pub fn content_mils(metal_in: i64, pieces_out: i64, grade: i64) -> i64;
/// W4a. pieces × content × melt / 1000, 묶음 전체에 대해, 천분 단위.
pub fn melt_yield(pieces: i64, content: i64, melt: i64) -> i64;
/// W5. 조폐국이 한 점에 치르는 최대액: content × par × melt × bid / 1_000_000_000. 원금속에 대한 입찰은 작업 3의 unit_par가 맡는다.
pub fn piece_bid(content: i64, par: i64, melt: i64, bid: i64) -> i64;

// treasure.rs
pub fn set_up_treasure(world: &mut WorldState);                                  // 태그가 붙은 상품의 품목; 세공품의 content는 그 상품의 시대 1 제조법과 등급에서; 모든 재고 0
pub fn keep(world: &mut WorldState, holder: Holder, item: i32, units: i64);      // W2
/// W6. 보유자의 보물을 보유자의 시장에 보유자의 계정이 소유한 로트로 위탁한다. 원금속이 먼저, 그다음 식기, 그다음 보석류이며, 한 상품 안에서는 낮은 등급부터, 시장 가격으로 친 가치가 `value_wanted`를 채우거나, 재고가 비거나, 시장에 여유가 없을 때까지. 내놓은 단위를 돌려준다. 왕실은 세공품만 보유하고 내놓는다. 왕실의 시장은 그 국가의 수도다.
pub fn offer(world: &mut WorldState, holder: Holder, value_wanted: i64) -> i64;
/// 보유자가 내놓았으나 팔리지 않은 보물 품목의 로트를 재고로 되찾는다. 단위를 돌려준다. 플랜 4c가 왕실에 쓴다. 왕실의 경우 보석류와 식기 로트이다. 국가의 원금속 로트는 내놓은 비축 금속이며(작업 3A) 건드리지 않는다.
pub fn take_back(world: &mut WorldState, holder: Holder) -> i64;
/// W7. 품목마다 (재고 + 보유자의 팔리지 않은 로트) × 보유자 시장의 가격을 합한 값. 왕실의 부는 세공품만 센다.
pub fn wealth(world: &WorldState, holder: Holder) -> i64;
pub struct TreasureSystem;   // 매주: 가계와 귀족의 판매(W6)
// treasure_demand.rs
pub fn noble_purchases(world: &mut WorldState, config: &SimulationConfig, noble: usize, outflow: i64);   // W2a
pub fn crown_purchases(world: &mut WorldState, config: &SimulationConfig, nation: usize);               // W2a
// metal_flows.rs
pub fn fine_outside_coins(world: &WorldState, metal: usize) -> i64;   // 그 금속의 모든 단위와 모든 보석류·식기에 든 함량을 놓인 자리에서 한 번만 센다: 시장 로트(국가가 내놓은 비축 금속이 여기에 있다), 창고, 투입 창고, 화물, 보물 재고, bullion과 carry; `Coinage::offered`는 세지 않는다; 천분 단위. [기획자 12-20] 작업 0의 `baseline.md` 목록에서 단위가 놓일 수 있는 다른 모든 자리도 센다: 열린 V44 영수증이 잡은 체결분(주문 때 소비되어 마감까지 장부 밖에 있다), 시장 보관 행, 운송 중인 보관물
```

- 가계: 시장이 노드의 가계에 공급하는 곳에서는 보물 품목의 단위가 소비되지 않고 `keep(Holder::Households(node), ..)`로 간다. 원금속인 솔리스와 아르젠도 포함한다. 노드는 산 사람들의 노드이며, 더 위쪽 시장에서 공급받을 때도 그렇다. 욕구는 오늘처럼 계산하며, 어떤 항도 재고를 읽지 않는다.
- 아무것도 닳지 않는다(명세 W3). 재고는 `offer`로만 줄어든다.
- 귀족의 그 주 예산은 그 주 지갑에서 나간 지출 × `treasure.noble_permille` / 1000이며 지갑에 남은 돈에서 치른다. 도시 시장에서 값이 싼 품목부터 온전한 보석류와 식기를 사고, 예산에서 남은 것은 넘기지 않는다. 왕실의 예산은 `state_excess` × `treasure.crown_permille` / 1000이며, 국가의 비축 금속이 목표에 이르렀거나 넘고 구매가 중단되지 않았을 때만, 수도 시장에서 쓴다. 어느 쪽도 원금속을 보물로 사지 않는다. **[기획자 12-20]** `NobleState`는 지출을 기록하지 않는다. 귀족의 한 주 지출은 그 턴에 `Account::Noble(node)`에서 나간 장부 이체이다. 판매 규칙이 읽는 지난주 지출은 `Treasure`의 저장되는 열(귀족마다 하나)에 둔다. 귀족이나 왕실의 세공품 구매는 `MetalPurchase`가 아니라 `TransferKind::Purchase`로 치르므로, `payments_match_the_journal`(작업 1)이 여전히 성립한다.
- 판매: 노드의 가계는 현금이 희망 지출의 `bond_keep_weeks`분 아래일 때 부족분에 해당하는 값의 보물을 내놓는다. 귀족은 지갑이 지난주 지출의 `treasure.noble_keep_weeks`배 아래일 때 그 부족분만큼 내놓는다. 내놓은 것은 재고에서 나와 판매자가 소유한 로트가 되며(작업 3A), 팔리면 판매자가 대금을 받는다. 팔리지 않은 로트는 판매자의 것으로 남고 판매자의 부에 남는다.
- 조폐국: 금속 구매 뒤에 `MintBidSystem`이 수도 시장에서 보석류와 식기 로트를 산다. 목표 아래에서는 가격이 `mint.market_bid_permille`로 정한 `piece_bid` 이하인 로트를 사서 시장 가격을 치른다. 목표에 이르렀거나 넘었으면 가격이 `mint.preempt_permille`로 정한 `piece_bid` 이하인 로트를 사서 게시된 가격을 치르며(명세 P3a, 작업 3), 초과분으로 낸다. 그것들이 내는 금속은 gap에 센다. 산 세공품은 즉시 녹인다: `add_fine(nation, metal, melt_yield(batch), 치른 주화, MetalSource::Melted)`, 그리고 `melt_loss`는 함량에서 산출을 뺀 만큼 오른다. 가계나 귀족이 내놓은 원금속은 작업 3의 규칙에 따라 전체 함량으로 산다. 세공품에 낸 주화는 `MetalPurchase` 이체이며 `spent_on_metal`에 센다. 로트에는 `quote_open_where`로 닿으며 `noble_purchases`와 `crown_purchases`도 같다. 귀족은 자기 로트를, 왕실은 자기 국가의 로트를 사지 않는다.
- 세공사의 묶음: 보석류나 식기의 산출 줄에서는 시장 승수의 상한이 1이다. 그다음, 작업이 하는 대로 모든 줄을 마무리한 뒤(작업 0의 순서, 등급 상한 포함) 보관·산출 임금·평가·원가 배분보다 먼저 묶음을 금속에 맞춰 깎는다. I = 그 묶음이 실제로 쓴 솔리스나 아르젠의 순분 천분 단위: 투입 창고에서 온 것, 시설 자신의 로트에서 온 것, 산 것을 단위마다 자기 등급으로 센다. P = 마무리된 줄의 Σ 점수 × 함량이며 줄마다 최종 등급으로 센다. P가 I를 넘는 동안, 아직 세공품이 남은 줄 가운데 함량이 가장 높은 줄에서 한 점씩 빼며 같으면 산출 순서에서 마지막인 줄에서 뺀다. 0이 된 줄은 버리고 그 단위를 다른 줄에 주지 않는다. 그래서 가동률, 승수, 반올림이 어떠했든 모든 묶음에서 `worked_in − pieces_out`은 0 이상이다. **[사용자 12-13d]** 부품은 깎지 않으며 그 금속은 따라가지 않는다: 부품의 아르젠은 명목상이므로, 가동이 모자란 주에는 쓴 금속을 식기가 모두 담고도 부품이 나올 수 있다. 깎기 자체는 `metals_math.rs`의 순수 함수 `cut_to_metal(used: i64, lines: &mut [(i64 /*content*/, i64 /*pieces*/)])`이며, 작업이 마무리된 줄들로 부른다. **[기획자 12-20]** 작업은 이것을 `split_outputs`(`job/output.rs`)에서 `plan_seed`보다 먼저 부른다. `plan_outputs`는 가장 낮은 투입 등급만 알므로, I는 소비한 등급의 구성을 아는 `job.rs`의 투입 사용(`use_input`)에서 넘긴다.
- `MetalFlows`는 묶음마다 한 번, 선매와 보관이 나누기 전의 총산출에서 채운다(작업 3): `dug`는 광산의 것에서, `made`는 변성 공방의 것에서. `worked_in`은 각 제조법이 실제로 쓴 솔리스와 아르젠이며 단위마다 자기 등급으로 센다. `pieces_out`은 깎은 뒤 보석류와 식기의 함량이다. `melt_loss`는 조폐국에서 온다. `other_out`은 작업 0의 목록에 있는 각 길에서 단위가 사라질 때 한 번만 올리고 보고서에 이름을 적는다. 화물의 잃은 부분을 화물로 또 세지 않는다. `start`는 세계 시작 시의 `fine_outside_coins`이다.
- 플레이어의 금속과 세공품은 오늘처럼 플레이어의 창고에 있는 상품이다.

- [ ] **1단계: 실패하는 순수 함수 테스트 작성** (`tests/metals_math.rs`에 추가)

```rust
#[test] fn a_piece_holds_two_units_at_the_mid_grade() {
    assert_eq!(content_mils(6, 3, 1000), 2000); assert_eq!(content_mils(8, 4, 1000), 2000);
    assert_eq!(content_mils(6, 3, 1800), 3600); assert_eq!(content_mils(8, 4, 600), 1200); assert_eq!(content_mils(1, 1, 1800), 1800);
}
#[test] fn melting_loses_a_tenth() {
    assert_eq!(melt_yield(10, 2000, 900), 18_000); assert_eq!(melt_yield(1, 2000, 900), 1800);
    assert_eq!(melt_yield(3, 2000, 900), 5400); assert_eq!(melt_yield(1, 3600, 900), 3240); assert_eq!(melt_yield(0, 2000, 900), 0);
}
#[test] fn melting_gives_back_less_than_the_smith_took() { assert!(melt_yield(12, 2000, 900) < 24 * 1000); assert!(melt_yield(16, 2000, 900) < 40 * 1000); }
#[test] fn a_piece_is_worth_its_metal_to_a_mint() {
    assert_eq!(piece_bid(2000, 100, 900, 800), 144);   // 보석류, 상시 매입
    assert_eq!(piece_bid(2000, 80, 900, 800), 115);    // 식기, 상시 매입
    assert_eq!(piece_bid(2000, 80, 900, 950), 136);    // 식기, 금속이 모자란 조폐국
    assert_eq!(piece_bid(3600, 100, 900, 800), 259);   // 높은 등급 보석류, 상시 매입
}
```

- [ ] **2단계:** 실행하면 실패한다. 구현하면 통과한다.
- [ ] **3단계: 실패하는 월드 테스트 작성** (`tests/metals_treasure.rs`)

```rust
#[test] fn treasure_items_come_from_the_tag()                   // solith, argen, solith_jewellery, argen_plate의 모든 등급; 중간 등급 보석류나 식기 한 점의 content는 2,000, 높은 등급은 3,600, 중간 등급 원금속 한 단위는 1,000
#[test] fn every_era_takes_the_metal_its_pieces_hold()          // 두 데이터 세트: 위의 표를 행마다; 모든 시대에서 metal in × 1,000 >= Σ 점 수 × 2,000
#[test] fn pieces_never_hold_more_metal_than_went_in()          // 시대마다 차례로; 세공사에게 중간 금속, 그다음 낮은 금속, 높은 금속, 섞은 것 하나; 투입은 창고, 자신의 로트, 구매에서; 가동률 1, 0.9, 0.5; 시장 승수 1과 1.5; 상세 노드와 집계 노드: 묶음 하나하나에서 worked_in − pieces_out >= 0. 규칙은 모든 혼합에 성립하며, 테스트는 이 조합들을 돌린다
#[test] fn a_short_week_does_not_round_metal_into_being()       // 시대 1, 가동률 0.9, 낮은 등급 솔리스: 5단위가 들어가고(3,000 천분 단위) 세 줄이 각각 1점으로 반올림된다(3,600); 한 점을 깎아 낮은 등급 2점이 나온다(2,400)
#[test] fn a_batch_can_be_cut_to_nothing()                     // 깎기만 따로: `cut_to_metal(600, [(3_600, 1)])`은 0개와 가공 손실 600을 남긴다; `cut_to_metal(600, [(3_600, 1), (1_200, 0)])`은 두 줄 모두 0으로 남겨 다른 등급의 세공품이 생기지 않는다. 월드에 놓지 않는다: `stage_output`은 레시피의 투입을 그대로 돌리고, 시대 1의 세공사는 처리량 1에서 6단위를 쓴다
#[test] fn fittings_come_out_when_the_plate_took_all_the_metal()   // 시대 2, 가동률 0.5, 낮은 아르젠: 8단위가 들어간다(4,800 천분 단위); 식기는 2, 3, 1에서 1, 2, 1로 깎이고(4,800) 부품의 세 줄은 계획대로 나온다
#[test] fn melting_never_returns_more_than_the_smith_took()     // 시대 4, 생산 고정: 중간 솔리스 24를 낮음 5점과 중간 7점(20,000 천분 단위)으로 가공해 조폐국이 모두 사서 녹임: bullion + 18, carry 0, melt_loss 2,000, 쓴 24 아래; 대신 픽스처가 중간 12점을 시장에 올리면: bullion + 21, carry 600
#[test] fn bought_pieces_are_kept_not_eaten()                   // 한 노드의 가계에 식기 5가 공급된다: 재고 + 5
#[test] fn raw_metal_bought_by_households_is_kept()             // 솔리스 4가 공급된다: 재고 + 4, other_out은 그대로; 다음 주의 욕구는 재고가 없는 실행에서의 값과 같다
#[test] fn offers_do_not_change_the_metal_outside_coins()       // 10단위를 내놓기 전, 내놓은 뒤, 가계가 그중 4를 산 뒤(재고에 4, 로트에 6, 대기열 행의 단위 합은 4), 정산 뒤, 거둔 뒤의 fine_outside_coins: 조폐국이 주조할 때까지 같은 수; 이 집계는 `offered`나 대기열을 더하지 않는다
#[test] fn noble_and_crown_buy_sovereign_lots_but_not_their_own()   // 수도 시장에 귀족의 식기 로트와 왕실의 식기 로트: 귀족은 왕실의 것을, 왕실은 귀족의 것을 사고 파는 쪽은 각각 한 번 받는다; 자기 로트만 있는 귀족은 아무것도 사지 않으며 왕실도 그렇다
#[test] fn piece_bought_up_the_chain_is_kept_by_the_buyers_node()   // 도시 시장에서 공급받는 마을: 마을의 재고가 오르고 도시의 재고는 오르지 않는다
#[test] fn other_luxuries_are_still_used_up()                   // 태그가 없는 사치품: 어디에도 재고 없음
#[test] fn the_wish_does_not_read_the_stock()                   // 두 월드, 한 노드의 재고 0과 1,000: 1주 뒤 식기에 대한 대기 욕구가 같다
#[test] fn noble_spends_a_tenth_of_its_outflow_on_pieces()      // 지출 1,000, 도시 시장의 식기 100: 1점 보관, 지갑 − 100, 로트 소유자 + 100; 원금속은 사지 않는다
#[test] fn crown_buys_pieces_only_at_its_bullion_target()       // 목표 아래: 없음; 목표에 이르고 초과분 2,000, 식기 100: 1점
#[test] fn treasure_does_not_wear()                             // 재고 30이 판매 없이 새해 5번을 지나도: 30
#[test] fn short_household_offers_treasure()                    // 현금이 유지 수준보다 500 모자람, 재고는 솔리스 3과 식기 5, 둘 다 가격 100: 솔리스 3과 식기 2가 그 노드의 가계가 소유한 로트가 되고, 사는 쪽이 가져가면 가계가 대금을 받는다
#[test] fn sale_is_capped_by_the_stock()                        // 부족분 5,000, 재고 3: 3 내놓음, 재고 0
#[test] fn wealth_counts_stock_and_unsold_lots_at_the_market_price()   // 가격 400의 식기 10: 4,000; 그중 4를 내놓으면: 4,000; 그중 3이 팔리면: 2,800; 가격이 300으로 움직이면: 2,100
#[test] fn noble_short_of_money_offers_pieces()                 // 로트는 귀족의 것이고(작업 3A) 지갑이 대금을 받는다
#[test] fn unsold_lots_can_be_taken_back()                      // 식기 4를 내놓고 1이 팔림, take_back: 재고 + 3, 남은 로트 없음, 부는 호출로 바뀌지 않는다
#[test] fn crown_treasure_and_offered_bullion_do_not_overlap()  // 중간 솔리스 10을 내놓았고 왕실 재고에 식기 4가 있는 국가: 왕실의 부는 식기만 세고, take_back(Crown)은 솔리스 로트를 그대로 두며, fine_outside_coins는 그 10단위를 한 번만 센다
#[test] fn lost_cargo_is_counted_once()                         // 높은 등급 솔리스 10을 실어 보내고 2를 도중에 잃음: other_out + 3,600; 나머지가 운송 중일 때 맞는 새해에 assert_physical_balance
#[test] fn mint_buys_and_melts_a_cheap_piece()                  // 초과분이 있고 목표에 이른 국가, 수도 시장의 식기 가격 115: 115에 사서, 비축과 carry + melt_yield, melted와 melt_loss가 오른다; 가격 116: 사지 않는다
#[test] fn short_mint_pays_more_for_a_piece()                   // 목표 아래의 국가: 가격 136인 식기는 136에 사고, 137은 사지 않는다
#[test] fn mint_takes_household_metal_at_its_full_content()     // 가계의 중간 등급 솔리스 5 로트를 상시 매입이 삼: bought + 5,000, melt_loss는 그대로
#[test] fn players_pieces_stay_goods()                          // 플레이어의 식기 구매는 플레이어의 창고에 들어간다; 재고는 바뀌지 않는다
#[test] fn treasure_is_saved_and_loaded_and_identities_hold()   // 10년: 매 턴 assert_conserved, 매 새해 assert_metal_identity와 assert_physical_balance, 0 아래의 재고 없음
```

- [ ] **4단계:** 실행하면 실패한다. 태그와 제조법 행을 데이터와 `fes-data`에 더하고, 컴포넌트, 보관 훅, 두 수요, 시스템, 입찰의 세공품, 세공사의 승수 상한, 카운터를 더한다.
- [ ] **5단계:** 관문을 돌리고, 벤치는 사용자에게 물어 그러라고 했을 때만 돌린다(실행 파일 4절, B3). 보고서에 `metals_report`를 오늘 출력하는 그대로 적는다. **[기획자 12-20]** 그 새 열(연도별로 보유자 종류와 금속별 재고, 내놓은 단위와 녹인 점 수, 모든 항을 갖춘 금속별 물리적 수지, 더 비싸진 제조법이 세공사의 산출과 금속 가격에 한 일)은 패키지 B4가 더한다(실행 파일 3절 4항과 4절). 커밋한다.

### 작업 5: 연금술

**목표:** 연금술이 시대 4에서 오랜 약속을 지키게 한다. 광맥 없이 금속을 만든다. 변성 공방이 시대 4부터 시약과 구리를 솔리스로 바꾸고, 채굴권이 필요 없으며, 만든 금속을 광산의 것처럼 선매하고, 경로가 여전히 주화 공급량을 제한하면 끝난다.

명세: A1, A2.

**파일:**
- 수정: `data/fullscale/facilities.csv`, `data/fullscale/recipes.csv`, `data/free` 아래의 같은 두 파일, 시약 공방에 문구와 아이콘 키가 있는 모든 곳에서 이 시설의 문구와 아이콘 키: `web/src/data/name-data/*.ts` 20개 파일마다 이름 하나와 `web/src/assets/manifest.json`의 항목 하나. **[기획자 12-20]** 또한 `engine/fes-data/src/database.rs`(`check_exclusive_good`), `engine/fes-data/tests/catalogue.rs`, `web/tests/assets.test.ts`, `tests/common/metals.rs`(시대 도우미)
- 테스트: `tests/metals_alchemy.rs`; 로더에 대한 실패하는 `fes-data` 테스트

**인터페이스:**
- 데이터: 시설 `transmutation_works`: 3차 산업, 중심지에만, 민간, 지형 조건 없음, 제조법은 시대 4에만 있다. 제조법 `transmutation_e4`: `alchemic_reagent` 40과 `copper` 10으로 `solith`(중간 등급) 40을 주당 레벨 1에서 만든다. **[기획자 12-20]** 보조 요소 없음; 노동은 시대 4의 시약 공방과 같다; 유지비는 자기 등급(3차 산업)을 따른다. 기준 가격에서: 산출 40 × 100 = 4,000; 투입 40 × 66 + 10 × 68 = 3,320과 유지비 50은 그 아래다. 선매가로는 40 × 80 = 3,200으로 손실이며, 이것이 명세 A1이 바라는 바다. `every_facility_profits_at_base_prices`는 통과해야 한다.
- **[기획자 12-20]** 로더: `fes-data/src/database.rs`의 `check_exclusive_good`은 독점 상품을 자기 태그 밖에서 만드는 시설을 모두 거절하며, 솔리스는 `sp_solith`에 독점이다. 이 작업은 먼저 실패하는 `fes-data` 테스트를 쓰고, 1차 산업이 아닌 시설을 면제하도록 바꾸며(명세 A1: 공방은 광맥이 필요 없다), `specialty_raws_are_exclusive`(`catalogue.rs`)를 새 규칙으로 고쳐 쓴다: 광산이 그 태그 위의 유일한 1차 산업 생산자다.
- **[기획자 12-20]** 규칙 G5a는 공방에 적용되지 않는다. 공방은 채굴권도 허용량도 없다(명세 A1).
- **[기획자 12-20]** 새 시설이 깨뜨리는 것으로, 여기서 고쳐 쓴다: `facility_count_never_falls_with_the_era`(`catalogue.rs`, 81을 고정하며 82가 된다), `web/tests/assets.test.ts`의 시설 수, 20개 언어 파일 모두의 이름, 매니페스트 항목. 아이콘은 UI 단계까지 자리표시로 시약 공방의 아이콘을 쓴다. 그래서 B3은 웹 관문을 돌린다(실행 파일 1절).
- **[기획자 12-20]** 시대. 출시 실행은 시대 1을 읽고 아무것도 시대를 올리지 않는다. 나중 시대의 시설은 아예 읽히지 않는다. 테스트는 이 작업이 `tests/common/metals.rs`에 더하는 도우미 `world_at_era(era, seed)`로 시대 4 월드를 만든다: `GameDatabase::load_at_era`와 `SimulationBuilder::new`. 시대 4에서 시작하는 월드에서 세계 시작 때 공방이 서 있는지는 정하지 않았고 지금 필요하지도 않다. 출시 실행은 시대 1에서 시작한다.
- **[기획자 12-20]** 테스트할 위험: `job/output.rs`의 `sell_to_crown`에 있는 `assert_eq!(paid, coins)`는 광산에는 안전하다. 투입이 있는 시설에서도 선매된 묶음은 전액을 받아야 한다(테스트 `transmuted_solith_is_pre_empted`).
- NPC 집단은 다른 3차 산업 시설을 고려하는 곳에서 이것도 고려한다. 자체 규칙은 없다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn transmutation_recipe_is_in_the_data()            // 투입 alchemic_reagent 40 + copper 10, 산출 solith 40 mid; 시대 1~3에는 제조법 없음
#[test] fn works_runs_only_from_era_4()                     // 시대 3 데이터로 읽은 월드에는 transmutation_works가 없다; 시대 4 월드(world_at_era)에서 투입이 있고 생산을 고정하면: 주당 40
#[test] fn works_needs_no_mining_right()                    // allowed_this_week(works)는 None; MiningRights에 행 없음
#[test] fn transmuted_solith_is_pre_empted()                // 시대 4 월드, 목표 아래의 국가: 나머지가 시장에 닿기 전에 단위당 80에 가져간다; 묶음에는 투입이 있었고 전액을 받는다
#[test] fn transmuted_solith_is_counted_as_made()           // MetalFlows.made가 주당 + 40,000, dug는 그대로; assert_physical_balance
#[test] fn path_bounds_coins_with_transmutation()           // 시대 4 월드, 한 국가에 공방 20개와 투입 공급, 10년: 매 턴 경로 이하; 매 새해 assert_metal_identity
```

- [ ] **2단계:** 실행하면 실패한다. 데이터 행과 로더 변경을 더한다. 관문을 돌리고, 벤치는 사용자에게 물어 그러라고 했을 때만 돌린다(실행 파일 4절, B3), `cargo nextest run -p fes-data`도 돌린다. 보고서에 기준 가격에서 공방의 주간 이익(투입 3,320 주화와 유지비 50에 선매가로 3,200, par로 4,000)과, 시대 4 준비 단계에서 그 테스트나 보고서의 실행 안에 NPC가 공방을 짓는지를 적는다. 출시된 30년 실행은 시대 1을 읽으므로 이것을 보여 줄 수 없다. 커밋한다.

### 작업 6: 통계와 화면

> **[사용자 12-14]** 패키지 B4. 4b 작업 4, 그리고 작업 7과 함께 한다.

**목표:** 금속이 어디로 가는지 통계국과 화면에 보여 준다. 하나의 조회가 명세 6절의 모든 수치를 담고 상태와 일치하면 끝난다.

명세: 6.

**파일:**
- 수정: `views.rs`, `views/publications.rs`, `stats/office.rs`, `examples/metals_report.rs`, `web/src/sim/types.ts`, `tests/web_fixtures.rs`
- 테스트: `tests/metals_views.rs`, `tests/serde_roundtrip.rs`를 확장한다

**인터페이스:**
- 제공:

```rust
pub struct MetalsView {
    pub nations: Vec<NationMetals>,
    pub continents: Vec<ContinentMetals>,
    pub treasure: Vec<TreasureTotal>,
    pub world: Vec<WorldMetal>,
}
pub struct NationMetals {       // 배열은 [solith, argen]; 흐름은 작년의 것이며 순분 천분 단위이고 `sold`와 `struck`도 그렇다(상태의 정수 단위 × 1000, 뷰를 만들 때 한 번 환산); 재고 `bullion`과 `offered`는 정수 순분 단위; rights, quota, dug는 등급을 가리지 않는 실물 단위
    pub nation: i32, pub continent: i32,
    pub rights: [i32; 2], pub quota: [i64; 2], pub dug: [i64; 2], pub dug_fine: [i64; 2],   // dug_fine: 같은 산출을 순분 천분 단위로
    pub preempted: [i64; 2], pub released: [i64; 2], pub bought: [i64; 2], pub melted: [i64; 2], pub sold: [i64; 2], pub struck: [i64; 2],
    pub opening: [i64; 2], pub bullion: [i64; 2], pub offered: [i64; 2], pub carry: [i64; 2], pub bullion_target: i64,   // opening: 지난 새해의 1000 × (bullion + offered) + carry, 한 행으로 Y4를 검사할 수 있게
    pub spent_on_metal: i64, pub minted_coins: i64, pub mint_gain: i64,
}
pub struct ContinentMetals { pub continent: i32, pub price_sum: [i64; 2], pub price_weeks: [i32; 2], pub par: [i64; 2], pub brought_in: [i64; 2], pub taken_out: [i64; 2] }   // price_sum과 price_weeks는 그 대륙 국가들의 수도에 걸쳐 금속마다 따로 더한다; 금속의 평균은 price_sum / price_weeks이며 price_weeks가 0이면 없음으로 보인다
pub struct TreasureTotal { pub nation: i32, pub holder_kind: u8 /*0 가계, 1 귀족, 2 왕실*/, pub metal: u8, pub units: i64, pub fine: i64, pub wealth: i64 }
pub struct WorldMetal { pub metal: u8, pub start: i64, pub outside_coins: i64, pub dug: i64, pub made: i64, pub working_loss: i64, pub melt_loss: i64, pub other_out: i64, pub struck: i64 }   // 세계 시작부터의 누계, 순분 천분 단위: start + dug + made − working_loss − melt_loss − other_out − struck == outside_coins
```

- `preempted`와 `bought`를 합치면 `Coinage`의 `bought` 카운터가 그 해에 오른 양이며, 세는 자리에서 나눈다: 한 단위는 둘 중 하나에만 든다. `mint_gain`은 작업 3의 카운터이며, 주조한 주화에서 그 해의 지출을 뺀 값이 아니다. `brought_in`과 `taken_out`은 그 해에 화물로 대륙의 경계를 넘은 금속의 순분 천분 단위를 센다. 가계 재고는 그 노드의 국가 아래에 센다. 노드에 국가가 없으면 `nation`은 −1이다. `wealth`는 팔리지 않은 로트도 센다.
- 조회는 키 `"metals"`로 제공한다. 웹 화면은 이 계획에 없다.

- [ ] **1단계:** 실패하는 테스트: `view_matches_the_metals_state`, `flows_are_last_years`, `gain_is_reported_in_the_year_of_the_mint`(금속을 한 해에 사서 다음 해에 주조: 첫 해에 `spent_on_metal`, 둘째 해에 `mint_gain`), `treasure_totals_sum_the_stocks_by_nation_and_metal`, `nation_rows_balance`(행 자신의 필드가 그 해의 Y4를 만족: opening + preempted + bought + melted − sold − struck == 1000 × (bullion + offered) + carry; opening 0, 중간 10단위 선매, 1 주조이면: 0 + 10,000 − 1,000 == 1000 × 9), `world_rows_balance`(행의 항들이 Y5를 만족한다), `view_round_trips_through_serde`. 섞인 한 해를 천분 단위로: 기초 1,250(1단위와 carry 250), 중간 10단위 선매, 하급 1단위 구매(600), 중간 보석류 1개를 900‰로 녹임(1,800), 5를 내놓아 2가 팔리고 3이 아직 진열 중, 4 주조: 1,250 + 10,000 + 600 + 1,800 − 2,000 − 4,000 == 7,650 == 1000 × (4 + 3) + 650.
- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문을 돌리고, 보고한다. 커밋한다.

### 작업 7: 측정, 조정, 기준 기록, 문서

> **[사용자 12-14]** 패키지 B4의 일부다. `metals_long.rs`는 만들지 않는다. 그 단언은 `tests/money_long.rs`에 넣고, 1단계의 각본 사례 둘은 `tests/metals_purchases.rs`와 `tests/metals_treasure.rs`로 옮긴다. 측정과 사용자 관문은 4b까지 함께 다룬다. 4·6·7단계는 마일스톤 M2다.

**목표:** 금속 경제가 30년 동안 버틴다는 것을 증명하고, [초안] 값에 필요한 수치를 사용자에게 준다. 장기 테스트와 시나리오 둘이 통과하고, 측정 보고서가 사용자에게 전달되고, 승인된 값이 적용되고, 기준 기록이 다시 기록되고, 문서가 갱신되면 끝난다.

명세: 7.

**파일:**
- 생성: `.superpowers/sdd/plan4m/measurement.md` (+ 사용자용 `.ko.md`), `engine/fes-sim/tests/metals_long.rs`
- 수정: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, 상품 카탈로그의 GDD 페이지, `engine/fixtures` 아래의 기준 기록

- [ ] **1단계:** `tests/metals_long.rs`: 30년, 시드 1, 2, 3; 매 턴 `assert_conserved`, 4b의 `assert_ledger_matches_supply`와 `assert_on_or_under_path`; 매 새해 `assert_metal_identity`, `assert_physical_balance`, 0 아래의 보물 재고 없음, 사라진 시설의 채굴권 행 없음. 시나리오 둘:

```rust
#[test] fn metal_poor_nation_mints_from_bought_metal()   // 산지가 없고 비축 0인 국가, 수도 시장에 입찰가 이하의 아르젠 로트: 사고, 다음 주조에서 그 금속으로 주화를 찍는다
#[test] fn plate_goes_from_a_household_to_a_mint()        // 한 노드의 가계가 식기를 갖고 유지 수준 아래로 떨어진다: 내놓고, 준비 단계에서 가격을 115로 정하면, 목표에 이르고 초과분이 있는 조폐국이 사서 녹인다
```

- [ ] **2단계:** 시드 셋에 대해 `metals_report`, 4b의 `coinage_report`, 4a의 `finance_report`를 실행한다. 작업 0의 기준선과 4b의 측정 옆에 `measurement.md`를 관찰로 쓴다. 대륙과 연도별로 경로 대비 주화 공급량과 물가 수준, 한 대륙의 물가가 3년 연속 떨어진 첫 해; par 대비 금속의 평균 가격; 교역으로 들어오고 나간 금속; 국가별로 등급별로 캔 금속, 선매한 금속, 산 금속, 주조한 금속, 4b와 나란히 놓은 조폐국의 이득, 지갑과 그 초과분; 할당량과 그것이 움직인 횟수; 보유자 종류와 금속별 보물과 해마다의 증가(아무것도 닳지 않으므로); 내놓은 단위와 녹인 점 수; 시대별 세공사의 산출과 쓴 금속; 금속별 물리적 수지; 변성 공방이 지어졌는지. 끝에는 이 계획과 4b의 모든 [초안] 값(k, par, 비축 목표)과 실행이 그것에 대해 말해 주는 것의 표를 둔다.
- [ ] **3단계: 사용자 관문.** 기획자가 측정을 제안된 변경과 함께 사용자에게 가져간다. 한 대륙의 물가가 계속 떨어지면 광맥을 더하는 것(명세 G1)이 첫 번째로 제안할 처방이다. 사용자가 승인한 것만 적용하며, 변경 뒤에는 1단계와 2단계를 다시 실행한다.
- [ ] **4단계:** 기준 기록을 다시 기록한다(`fes-golden record`). 모든 파일과 이유를 나열한다.
- [ ] **5단계:** 금속에 대한 새 결정(4b의 결정 다음 번호이며, 4c의 것이 그다음이다)을 쓰고, 그 수치에 [초안]을 붙인다. 4b의 결정(숫자로서의 금속, 광맥)과 귀한 상품, 그 제조법, 특산품에 관한 카탈로그 결정을 수정한다. `SYS_BANKING.md`, 데이터 형식(새 섹션 셋, 주화 체계와 시장의 새 섹션 버전, 키, 태그, 제조법 행, 시설과 그 제조법), CHANGELOG를 갱신한다.
- [ ] **6단계:** 에이전트 규칙 4절의 전체 관문, Antigravity의 푸시 전 검토. 기획자가 명세에 맞춰 `.superpowers/sdd/plan4m/review.md`를 쓴다.
- [ ] **7단계:** 커밋한다. 사용자의 승인이 있을 때만 푸시한다.
