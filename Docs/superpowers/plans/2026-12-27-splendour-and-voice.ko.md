> **밸런스 패치 단계 직전에 짓고, 그 전에는 짓지 않습니다(사용자, 2026-12-27).** 그때까지는 문서일 뿐입니다. 이 계획은 2026-12-27에 사용자가 확정했습니다.

# 위엄, 사치 경쟁, 비율로 나누는 발언권: 구현 계획

> **작업 에이전트에게:** 필수 하위 스킬: superpowers:subagent-driven-development 또는 superpowers:executing-plans로 이 계획을 과제별로 구현합니다. 단계는 체크박스(`- [ ]`)로 추적합니다. 역할, 리뷰, 관문은 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 따릅니다.

**목표:** 좋은 물건을 소비하고 보물을 가진 쪽이 위엄을 얻고, 경쟁자는 남는 돈을 써서 따라붙고, 연간 검토는 저마다 나라 전체의 위엄에서 차지하는 비율만큼 귀를 기울입니다.

**구조:** 새 저장 구역 하나가 가문, 소유주, 장소, 플레이어마다 행을 하나씩 둡니다. 지금 있는 구매가 거기에 더해지고, 분기에 한 번 행을 줄 세워 저마다 속도를 정하고, 지금 있는 구매와 지금 있는 검토가 속도와 비율을 읽습니다. 규칙마다 저장된 값을 받아 숫자 하나를 내는 작은 순수 함수입니다. 돈은 `transfer`로만 움직입니다.

**기술:** Rust, `engine/`(키와 태그는 fes-data, 규칙은 fes-sim). 새 의존성은 없습니다.

**설계서:** `Docs/superpowers/specs/2026-12-27-splendour-and-voice-design.md`(2026-12-27 승인). SR4 같은 규칙 이름은 설계서의 이름입니다. 규칙은 설계서에 있고, 이 계획에는 파일, 이름, 설계서가 비워 둔 값, 시험이 있습니다. 둘 다 읽으십시오.

영어 원본: `2026-12-27-splendour-and-voice.md`. 코드 블록은 원본과 같습니다.

## 전체 제약

- `2026-12-27-participant-dispositions.md`("성향 계획") 다음, 그리고 `2026-12-27-regional-guilds-opinion-hedge.md`("길드 계획")의 R15와 R16 다음에 합니다. 길드 계획이 묶음 G를 빼면 여기서 `named`는 언제나 거짓이고 다른 것은 바뀌지 않습니다.
- 성향 계획의 전체 제약이 여기에도 적용됩니다. 첫 과제 전에 이름을 모두 찾아보고, 자리표시 값은 두 `config.csv`에 두고, 대응은 저장된 값만 읽고, 고정소수점과 순서 있는 맵만 쓰고, 돈을 만들거나 없애지 않고, 플레이어의 행에는 유형이 없고, `engine/clippy.toml`의 한도를 지키고, 실패하는 시험에서 시작하고, 시험은 짧게, 과제마다 커밋 하나, 묶음마다 풀 리퀘스트 하나입니다.
- 아래 이름은 2026-12-27에 `b344ffe5`에서 읽었습니다.
- 키와 값은 모두 설계서 8.8절에 있습니다. 키는 `fes-data/src/config/splendour.rs`의 `config.splendour: SplendourRules`가 되며 키마다 `i64` 하나입니다. 거절하는 값: 1보다 작은 주 수, 1000보다 작은 `named_permille`, 0~1000을 벗어난 다른 `_permille`.
- 통화 증가, 기준금리, 주조, 화폐 가치 절하, 국채 한도, 상환 순서는 이 구역을 절대 읽지 않습니다(SV6).
- 새 구역은 이 계획이 합쳐질 때까지 버전 1을 유지합니다. 이 단계 이전의 저장 파일은 변환하지 않습니다.

**관문**은 성향 계획과 같습니다. 과제 자신의 실행은 `engine/`에서 `cargo nextest run -p fes-sim --all-features <name>`이며 이름은 시험 파일의 이름입니다. 지금 있는 시험이 옛 규칙을 말하면 그 규칙을 바꾸는 과제에서 고치고 보고서에 이름을 적습니다.

## 묶음

| 묶음 | 과제 | 설계서 | 먼저 필요한 것 |
|---|---|---|---|
| A 수치와 순위표 | S1-S3 | 8.1, 8.6, SR1-SR3 | 성향 계획 1, 2. 길드 계획 R15, R16 |
| B 경쟁 | S4-S6 | SR4, 8.4 | A. 성향 계획 3, 5, 6 |
| C 발언권 | S7 | 8.3 | A. 성향 계획 6 |
| D 플레이어의 과시 | S8 | SR5 | A |
| E 세계 전체와 문서 | S9 | 9, 10 | 지은 것 전부 |

A는 세기만 합니다. 세계의 아무것도 거기에 반응하지 않으므로 일찍 넣어서 견줄 만한 양이 있는지 볼 수 있습니다. B와 C는 서로 필요하지 않습니다. C 없이 D만 있으면 수치는 보이지만 아직 발언권이 없습니다.

## 새 파일과 함께 쓰는 상태

| 파일 | 담는 것 |
|---|---|
| `fes-data/src/config/splendour.rs` | 8.8절의 모든 키 |
| `fes-sim/src/agents/splendour.rs` | 구역 `agents.splendour`, 세기, 흐려짐, 주와 분기의 마감 |
| `fes-sim/src/agents/splendour/ladder.rs` | 무리, 경쟁자, 열의, 속도 |
| `fes-sim/src/agents/splendour/owners.rs` | 소유주의 한 해와 구매 |
| `fes-sim/src/agents/splendour/voice.rs` | 몫과 나눈 부분 |
| `fes-sim/src/commands/show.rs` | 플레이어의 명령 둘 |
| `fes-sim/src/views/splendour.rs` | 순위표와 장소의 화면 |

| 구조체 | 열 | 번호의 뜻 | 과제 |
|---|---|---|---|
| `Splendour` | `houses`, `places: Vec<Row>` | 노드 | S1 |
| | `owners: Vec<Row>` | 집단 | S1 |
| | `player: Vec<Row>` | 나라 | S1 |
| | `costs: Vec<[i64; 5]>`(이번 분기, 그다음 지난 네 분기), `closed: Vec<u8>` | 집단 | S5 |
| `ConsumptionSale` | `named: bool` | - | S2 |

## 이 계획에서 정한 것

설계서가 구현자에게 남겼거나 코드를 읽다가 나온 것입니다.

| # | 사항 | 결정 |
|---|---|---|
| S-a | 한 분기의 수치란 | 마지막 주의 수치가 아니라 13주 수치의 평균입니다. 그러지 않으면 분기마다 마지막 주에 내놓았다가 한 주 뒤에 거둔 물건이 전부 셉니다 |
| S-b | 반올림 | 값은 가장 가까운 정수로 반올림합니다. 쌓인 것은 한 주에 `(stock + weeks - 1) / weeks`씩 줄어 마지막 하나까지 없어집니다. 먼저 세고, 주가 끝날 때 흐려집니다 |
| S-c | 과시가 되는 물건 | 상등품과 최상품이면서 사치 비율이 0보다 크고 태그 `capital`이 없는 것. **SP1보다 좁습니다.** 데이터에서 다듬은 돌과 벽돌은 준사치재입니다. 이것까지 세면 공사와 작업장에 쓸 돌을 두고 경쟁이 붙습니다. 길드 계획이 이름에서 뺀 것과 같은 이유입니다. 건축 경쟁에서도 낱개의 석재와 벽돌은 제외하고 완공된 공사만 SP2로 셉니다 |
| S-d | 태그 `lasting` | clothes, shoes, pottery, cookware, furniture, fine_clothes, books, glassware, mirrors, aether_stove, aether_lamp, rune_clock, rune_cutlery, resonance_horn, stitching_engine, gear_cycle, luneth_silk, varn_cloth, keshite, dravine, mythar. 보물을 뺀 나머지 과시 물건은 모두 써 버리는 것입니다 |
| S-e | 태그 `treasure`가 있는 물건 | 누가 사든 구매로는 세지 않습니다. 매주 가진 양에서 기본 가격으로 값을 읽으므로, 팔려고 내놓은 것은 저절로 수치에서 빠집니다 |
| S-f | 장소의 수치 | 분기를 마감할 때 인구 천 명당. 사람이 없으면 0. 그곳의 가계가 어디서 샀든 가계에 팔린 것을 셉니다. 집에서 기른 것은 하등품이고, 진열대에 가진 자기 물건은 구매가 아니므로 둘 다 세지 않습니다 |
| S-g | "펀드보다 먼저" | 한 주 안에서 은행은 가문보다 먼저 움직입니다(`LATE + 1`과 `LATE + 16`). 그래서 `investing::step`은 그 가문의 주에 곧 있을 구매의 추가분을 떼어 둡니다. 나머지 열두 주에는 경쟁만 있습니다 |
| S-h | "국고가 모자란 동안" | 국고가 목표보다 적은 주에 왕은 더 쓰지 않습니다(성향 계획 과제 6의 `treasury_at_target`) |
| S-i | 한 개도 못 살 만큼 작은 몫 | 다음 기본 상품으로 넘깁니다. 비싼 상품이 많고 몫이 똑같으면 가문은 아무것도 못 삽니다. 가문의 모든 구매에 해당하므로 이제 성향 계획의 P-f에 적혀 있고 그 계획의 과제 2에서 시험합니다. 진열대가 비어서 못 쓴 돈은 넘기지 않습니다. 매수 희망을 남기고 지갑에 둡니다 |
| S-j | 추가분과 보물 10분의 1 | 추가분은 `noble_outflow`에 넣지 않습니다(P-m). 넣으면 시끄러운 한 주가 보물까지 사게 됩니다 |
| S-k | 회사의 한 해 비용 | 그 주의 원장에서 읽습니다. 집단과 그 시설과 그 상인이 남에게 치른 물건값, 품삯, 임대료, 세금, 통행세, 수수료, 운송비, 유지비, 이자, 보험료, 위약금, 대출 할부금입니다. 배당과 이익 분배, 주식, 채권, 예금, 건설, 집단 안에서 오간 돈, 자기 과시는 뺍니다. 소유주는 네 분기를 마감한 뒤에야 사므로 첫해에는 아무도 겨루지 않습니다 |
| S-l | 소유주의 구매와 세금 | 새 종류 `OwnerConsumption`으로 치르며, `settle_metal_purchase`가 자기 종류를 적는 방식 그대로 적습니다. 파는 쪽에는 매출이고 소유주에게는 꺼내 쓴 돈이므로 회사세를 줄이는 비용이 절대 아닙니다. 회사에는 보물을 둘 곳이 없어 소유주는 보물을 사지 않습니다 |
| S-m | 장소의 경쟁을 읽는 곳 | 재산 효과를 읽는 세 곳에서, 세 벌의 사본을 대신하는 함수 하나로 읽습니다. **설계서 12절을 바로잡습니다.** 주문과 계약 시스템은 지금 재산 효과를 읽지 않으므로 속도도 읽지 않습니다 |
| S-n | 회사의 표 | 본거지가 있는 나라에서, 보유 자산의 표를 던지는 그 함수로 던집니다. 그곳에 자산이 없으면 몫은 받지만 기권합니다. 장사가 없는 회사가 지금 그렇습니다 |
| S-o | 플레이어 | 어디서나 내보일 수 있으므로 나라마다 행이 하나입니다. 플레이어 회사의 행은 비어 있고 저절로 사지 않습니다. 회사가 없으면 순위표에는 있지만 발언권이 없고 비율도 가져가지 않습니다. 지금도 회사 없이는 로비를 못 합니다 |
| S-p | 내보인 보물 | 소유자 번호 `(6 << 28) + place`로 `CargoTable`에 둡니다. **8.7절을 바로잡습니다.** 새 구역에는 넣지 않습니다. 그래서 저장, 돌고 있는 주화 금속, 재산 목록, 압류가 길드 회관의 물건과 똑같이 이어집니다 |
| S-q | 순위표가 숨기는 것 | 속도와 열의. 회사의 속도를 보이면 숨긴 습관이 드러납니다(V2) |
| S-r | 끄는 스위치 | `race_permille` 0이면 모든 속도가 1000, `owner_permille` 0이면 소유주가 사지 않고, `voice_permille` 0이면 모든 몫이 0입니다. 셋 다 0이면 묶음 A의 세계입니다 |

## 리뷰에서 볼 것

설계서에서 따라 나오고 플레이어를 가장 아프게 할 입력입니다. 저마다 적힌 과제에 시험이 있습니다.

1. 아무도 빛나지 않는 나라, 다른 모두의 영향력이 없는 나라, 사람을 잃은 장소: 몫이 없고 수치는 0이며 0으로 나누지 않습니다(S1, S7).
2. 마지막 분기와 검토 사이에 회사가 문을 닫거나 파산합니다: 순위표에서 빠지고, 그 비율은 다른 쪽에 가고, 죽은 경쟁자를 좇는 쪽이 없습니다(S3, S7).
3. 플레이어가 보물을 내보인 뒤 떠나거나, 빚이 밀리거나, 저장하고 불러옵니다: 그대로 놓여 있고, 빌려준 쪽이 가져갈 수 있고, 하나도 없어지거나 두 배가 되지 않습니다(S8).
4. 플레이어가 같은 턴에 산 물건을 내보인 뒤 구매를 취소합니다: 거절하므로 써 버린 물건의 돈이 돌아오지 않습니다(S8).
5. 부자 가문이 몇 주 내내 빈 진열대 앞에 있습니다: 돈은 남고, 매수 희망은 한도가 있고, 가격이 한 번에 치솟지 않습니다(S4).

---

## A. 수치와 순위표

### 과제 S1: 수치 (SP1, SP2)

**파일:** 새로 만듦 `config/splendour.rs`, `agents/splendour.rs`, `tests/splendour_figure.rs`. 고침 `fes-data/src/defs.rs`(`GoodTags::LASTING`, 비트 10), `fes-data/src/goods_tags.rs`, 두 `goods.csv`(태그와 머리말 주석), 두 `config.csv`, `economy/treasure.rs`, `agents/module.rs`, `pipeline.rs`(`local_rule::close_week` 다음), `tests/fullscale_tags.rs`.

**내놓는 인터페이스:**

```rust
pub enum Host { House(i32), Owner(i32), Place(i32), Player(i32) }     // node, group, node, nation
pub struct Row { pub used: i64, pub lasting: i64, pub sum: i64, pub quarters: [i64; 4], pub pace: i32 } // newest quarter first; pace starts at 1000
pub fn shows(db: &GameDatabase, good: i32) -> bool;                                  // S-c
pub fn worth(units: i64, base_price: i64, share: Fx, named_permille: i64) -> i64;    // units x price x named / 1000, then x share
pub fn faded(stock: i64, weeks: i64) -> i64;                                         // S-b
pub(crate) fn count(world: &mut WorldState, db: &GameDatabase, host: Host, good: i32, units: i64, named: bool);
pub fn figure(world: &WorldState, services: &Services, host: Host) -> i64;           // used + lasting + treasure part, now
pub(crate) fn close_week(ctx: &mut SimContext);   // adds the figure to `sum`, fades, closes the quarter in week 13
pub fn base_worth(world: &WorldState, db: &GameDatabase, h: Holder) -> i64;          // economy/treasure.rs
```

- `base_price`는 등급까지 정해진 품목의 가격(`GoodDef.base_price`)이므로 최상품이 상등품보다 값집니다.
- `owners`는 `sync_group_claims`처럼 `GroupTable`과 함께 늘어납니다.

- [ ] **1단계: 실패하는 시험**, `splendour_figure.rs`:

```rust
#[test] fn ten_high_ales()                // worth(10, 900, share of semi High, 1000) == 8_100; named 1500: 12_150
#[test] fn low_and_mid_count_nothing()    // ten Mid ales, ten Low silks: figure stays 0
#[test] fn building_stone_shows_nothing() // High brick, Best cut_stone: 0
#[test] fn it_fades_to_nothing()          // faded(8_100, 52) == 7_944; faded(1, 208) == 0; faded(0, 52) == 0
#[test] fn silk_lasts_longer_than_ale()   // equal worth: after 52 weeks silk keeps over 700, ale under 400 of 1_000
#[test] fn treasure_counts_a_quarter_and_never_wears()  // base worth 1_000: 250, and 250 again after a year
#[test] fn treasure_offered_for_sale_is_gone()
#[test] fn a_quarter_is_the_mean_of_its_weeks()         // 1_300 in one week of 13: 100 (S-a)
#[test] fn a_place_without_people_is_zero()             // Review focus 1
#[test] fn one_and_eight_workers_and_a_save_give_the_same_rows()
```

  `fullscale_tags`는 두 데이터 묶음에서 `lasting`이 S-d의 상품에만 꼭 붙어 있는지 봅니다.
- [ ] **2단계:** 컴파일이 되지 않아 실패합니다. **3단계:** 구현. **4단계:** `fullscale_tags`, `metals_treasure`와 함께 통과. **5단계:** 커밋 "Fine goods and treasure add up to splendour".

### 과제 S2: 누가 보여 주는가 (SP3)

**파일:** 새로 만듦 `tests/splendour_hosts.rs`. 고침 `economy/household_cash.rs`(`ConsumptionSale.named`), `economy/pricing/reprice.rs`(`buy`), `agents/purses_systems.rs`(`settle_spending`, `treasure::keep` 옆), `economy/name_demand.rs`(`buy_names`), `economy/house_demand.rs`.

- `named`: 그 물건 묶음이 `LotBook.marks`에 표시가 있고 그 이름이 아직 살아 있습니다.
- 장소는 `household_account_node(sale.buyer)`입니다. 가문의 행은 그 노드의 행입니다. 왕은 나라 노드의 행이고, 두 보물은 `Holder::Noble(nation node)`와 `Holder::Crown(nation)`입니다. 국가의 보물은 왕의 것이 아닙니다.

- [ ] **1단계: 실패하는 시험:** `a_place_counts_what_its_people_buy_near_and_far`(자기 시장과 닿을 수 있는 시장: 둘 다 산 쪽의 행에, 시장의 행에는 없음), `twice_the_price_the_same_splendour`, `a_named_good_counts_half_as_much_again`, `an_expired_name_counts_as_none`, `a_house_counts_its_purchases`, `the_king_is_house_and_crown_together`(기본 값 600과 400: 250), `jewellery_counts_once`(가계가 삼: 보물 부분만), `guilds_banks_wholesalers_and_state_enterprises_stay_at_zero`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `houses_consume`, `name_demand`, `household_reach`와 함께 통과. **5단계:** 커밋 "Places, houses and the king show what they buy".

### 과제 S3: 순위표와 속도 (SR1-SR3, SV7)

**파일:** 새로 만듦 `agents/splendour/ladder.rs`, `views/splendour.rs`, `tests/splendour_ladder.rs`. 고침 `agents/splendour.rs`(분기 마감), `views.rs`, `views/settlement.rs`.

**내놓는 인터페이스:**

```rust
pub fn pace(mine: i64, rival: i64, zeal: i64, race_permille: i64) -> i32;   // 1000 + race x zeal / 1000 x smaller / larger, in i128
pub fn zeal(world: &WorldState, host: Host) -> i64;                         // 1000, 500 or 0 (SR3); player 0; no type or habit drawn: 0
pub fn peers(world: &WorldState, services: &Services) -> Vec<Vec<Host>>;    // SR1, living hosts only
pub fn rivals(figures: &[i64]) -> Vec<Option<usize>>;                       // peers in id order; next above, first looks at second
pub fn voiced(world: &WorldState, services: &Services, nation: i32) -> Vec<Host>; // houses, king, owners; the player when he has a company
pub struct Rung { pub host: Host, pub figure: i64, pub share_permille: i32, pub rival: Option<Host>, pub missing: i64 }
pub fn ladder(world: &WorldState, services: &Services, nation: i32) -> Vec<Rung>;       // highest first
pub struct PlaceShow { pub per_thousand: i64, pub rank: i32, pub peers: i32 }
```

- 가문: 마을의 노드, 자기가 자기의 `city_holder`인 도시, 나라의 노드. 소유주: 종류가 상단, 개인 기업, 무역회사, 운송업체이고 `is_player == 0`이며 `blocks_new_business`가 아닌 것. 한 나라의 무리는 번호 순서의 소유주들, 그다음 플레이어입니다.
- 순위, 경쟁자, 속도는 `quarters[0]`을 읽고, `share_permille`은 네 분기의 합을 읽습니다. 마감과 마감 사이에는 아무것도 바뀌지 않습니다.
- `missing`은 경쟁자 위에 서는 데 모자란 양이고 첫째는 0입니다. 정착지 화면에 `PlaceShow`가 붙습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_pace_of_the_spec() {
    for (mine, rival, zeal, want) in [(900, 1_000, 1_000, 1_900), (100, 1_000, 1_000, 1_100), (900, 1_000, 500, 1_450),
        (900, 1_000, 0, 1_000), (0, 0, 1_000, 1_000), (0, 1_000, 1_000, 1_000), (1 << 60, 1 << 60, 1_000, 2_000)] {
        assert_eq!(pace(mine, rival, zeal, 1_000), want);
    }
}
#[test] fn one_looks_one_rung_up()          // 500, 900, 900, 100: 3rd looks at 2nd, 2nd at 3rd (first looks at second), 1st at 3rd, 4th at 1st
#[test] fn who_stands_alone_does_not_race()
#[test] fn peers_are_of_the_same_kind()     // houses by level and nation, kings by continent, owners and player by nation, villages by region, cities by nation
#[test] fn a_closed_firm_leaves_the_ladder()             // Review focus 2: the next one up is a living firm
#[test] fn the_pace_holds_for_a_quarter()                // a purchase in week 3 changes no pace before the close
#[test] fn the_ladder_shows_no_pace_and_no_type()        // S-q
#[test] fn the_player_without_a_company_has_no_voice()   // on the ladder, share 0, not in `voiced`
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `settlement_view`와 함께 통과. **5단계:** 커밋 "A public ladder of splendour".

---

## B. 경쟁

### 과제 S4: 가문과 왕 (SR4, SB1, SB2)

**파일:** 새로 만듦 `tests/splendour_houses.rs`. 고침 `economy/house_demand.rs`, `agents/nobles.rs`(`NobleSystem::execute`), `agents/investing.rs`, `economy/treasure.rs`(`noble_outflow`).

**내놓는 인터페이스:**

```rust
pub struct Table { pub payer: Account, pub kind: TransferKind, pub host: Host, pub market: usize, pub budget: i64, pub fine_only: bool }
pub fn buy_for_table(world: &mut WorldState, services: &Services, table: &Table) -> i64;   // buy_for_house becomes a call of it
pub fn extra(spent: i64, cash_after: i64, reserve: i64, pace: i32) -> i64;                 // spent x (pace - 1000) / 1000, at most cash_after - reserve, at least 0
pub(crate) fn race_extra(world: &WorldState, services: &Services, house: i32, spent: i64) -> i64; // reserve = keep + set_aside; 0 by S-h
```

- `fine_only`는 과시가 되지 않는 상품을 모두 빼고 상등품보다 최상품을 먼저 삽니다. 필수품은 전처럼 N3이 정합니다.
- `NobleSystem`은 그 주의 보통 물건과 품삯 바로 다음에 추가분으로 삽니다. `investing::step`은 남겨 둘 돈을 넘는 금액에서 다가오는 주의 `race_extra`를 뺍니다(S-g).

- [ ] **1단계: 실패하는 시험:** `a_house_in_a_race_spends_more`(`extra(200, 9_800, reserve, 1_900)`: reserve 5_000: 180, 9_700: 100, 9_900: 0, 속도 1_000: 0), `the_extra_buys_best_then_high_and_nothing_else`, `an_empty_shelf_leaves_one_bid_and_the_coins`(리뷰에서 볼 것 5: 세 주 연속, 한 주의 매수 희망은 예산 한 번으로 살 양을 넘지 않음), `no_best_bread_while_the_place_is_short`(1_000 가운데 899만 채움), `the_king_waits_for_the_treasury`, `the_fund_leaves_the_extra_alone`, `an_improver_does_not_race`, `the_extra_buys_no_treasure`(추가분이 있든 없든 다음 주 보물 예산이 같음), `a_race_never_goes_under_the_keep`(비슷한 징수형 둘, 26주), `a_house_pays_no_luxury_tax`, `coins_are_conserved_over_a_quarter`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `houses_consume`, `investing_types`와 함께 통과. **5단계:** 커밋 "Houses and the king race for splendour".

### 과제 S5: 개인 소유주 (SR4, SB1, SB2)

**파일:** 새로 만듦 `agents/splendour/owners.rs`, `tests/splendour_owners.rs`. 고침 `agents/splendour.rs`, `agents/module.rs`(시스템 `agents.splendour`, 금융 단계, `agents.nobles` 바로 다음), `stats/journal.rs`와 `stats/save.rs`(`OwnerConsumption`), `economy/fiscal.rs`(`receipt_class`: 매출), `stats/{aggregate,disclosure}.rs`(`closing_sales`, `sales`), `agents/intermediation/tax_books/`, 그리고 컴파일러가 짚는 다른 match.

**내놓는 인터페이스:**

```rust
pub fn owner_budget(cash: i64, year: i64, pace: i32, rules: &SplendourRules) -> i64;
// spare = cash - year x owner_keep_weeks / 52; spare x owner_permille / 1000 x pace / 1000, at most spare, at least 0
pub fn may_show(world: &WorldState, group: i32) -> bool;   // an owner of S3, four closed quarters, nothing overdue
```

- `turn % 13 == group % 13`인 주에 `nodes.core[groups.node[group]]`의 시장에서 `fine_only`로 사고 `Account::Group(group)`이 치릅니다.
- 밀림: 빌린 쪽이 그 집단이거나 그 집단의 상인이고 `overdue_weeks > 0`인 `NpcLoanTable` 행, 또는 `overdue > 0`인 그 집단의 채권.
- `close_week`이 `journal.week_records`를 한 번 훑어 그 주의 비용(S-k)을 더합니다. 누구의 지급인지는 `owner_group`이 알려 줍니다.

- [ ] **1단계: 실패하는 시험:** `five_percent_of_what_is_spare_times_the_pace`(`owner_budget`: 10_000, 2_000, 1_000: 400, 1_500: 600, 한 해 비용 10_000: 0, 돈 0: 0), `nobody_races_in_the_first_year`, `only_running_costs_make_the_year`(품삯 100, 배당 500, 주식 300, 자기 과시 50, 자기 시설에 준 돈 70: 100), `a_firm_in_arrears_buys_nothing`(자기 대출, 자기 상인의 대출, 자기 채권), `it_buys_at_its_seat_once_a_quarter`, `it_buys_no_treasure_and_no_bread_in_a_short_place`, `the_company_tax_stays_the_same`(구매가 있든 없든 같은 주), `the_players_company_never_buys_by_itself`, `an_estate_and_a_closed_company_buy_nothing`, `coins_are_conserved_over_a_quarter`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `tax_books`의 시험, `stats_series`와 함께 통과. **5단계:** 커밋 "Owners spend what lies idle to be seen".

### 과제 S6: 한 장소의 부자 (SR4)

**파일:** 새로 만듦 `tests/splendour_places.rs`. 고침 `economy/pricing/mod.rs`(346-363), `economy/pricing/consumption.rs`(`own_wish`), `agents/demand_forecast.rs`(634), `agents/demand_forecast/bid_pass.rs`(`NodeDemand::of`와 그것을 읽는 곳).

**내놓는 인터페이스:**

```rust
pub struct LuxuryWeights { pub ordinary: i64, pub fine: i64 }   // raw Fx; fine = ordinary x pace
pub fn luxury_weights(cash: &HouseholdCash, households: &HouseholdState, node: usize, level: usize, pace: i32,
    config: &SimulationConfig) -> LuxuryWeights;                // today's wealth effect in it, its cap untouched
```

- 과시가 되는 상품은 `fine`을, 나머지는 `ordinary`를 읽습니다. 가격 계산은 `good_luxury_share` 옆에 상품마다 `bool` 하나를 둡니다. 칸을 도는 반복에는 고르기가 하나 늘 뿐 두 번 돌지 않습니다.

- [ ] **1단계: 실패하는 시험:** `an_even_pace_changes_no_wish`(속도 1_000: 표본 지도의 모든 칸이 비트까지 전과 같음), `only_fine_goods_feel_the_race`(속도 1_900: 상등품과 최상품의 사치 몫 1.9배, 하등품, 중등품, 벽돌은 그대로), `the_necessity_part_stays`(`met`이 같음), `the_race_comes_on_top_of_the_wealth_effect`(재산 효과가 한도 4일 때 무게 7.6배), `nobody_spends_what_is_not_left`(사치품 매출이 남은 돈을 넘지 않음), `the_three_readers_agree`(가격, 예측, 매수 희망: 세 장소의 모든 좋은 물건에서 같은 희망량).
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `household_reach`, `fresh_first`, `pricing`과 `demand_forecast`의 단위 시험과 함께 통과. 가격 단계의 시간을 `probe`로 전후 한 번씩 보고, 3% 넘게 느려지면 보고서에 적습니다. **5단계:** 커밋 "The rich of a place keep up with the next town".

---

## C. 발언권

### 과제 S7: 나눌 몫 (SV1-SV6)

**파일:** 새로 만듦 `agents/splendour/voice.rs`, `tests/splendour_voice.rs`. 고침 `agents/policy_system.rs`(`weigh`, `count_holding`), `tests/royal_vote.rs`.

**내놓는 인터페이스:**

```rust
pub fn pot_parts(influence: i64, shown: &[i64], voice_permille: i64) -> Vec<i64>;
// pot = influence x voice / 1000; each pot x own / sum, in i128, rounded down; all 0 when the sum is 0
fn cast(&self, h: &Holding, influence: i64, votes: &mut Votes);   // the second half of count_holding
```

- `weigh`의 순서: 보유 자산, 로비, 맡긴 자본, **나눌 몫**, 그다음 이 몫까지 더한 합에 왕의 무게. `total`은 몫 전체가 아니라 실제로 나눠 준 만큼 커집니다.
- `shown`은 `voiced`에 있는 저마다의 마감된 네 분기를 더한 값입니다. 가문과 왕은 `stance`로, 소유주와 플레이어의 회사는 그 나라의 보유 자산으로 `cast`를 불러 던집니다(S-n). `last_group_influence`(O1)에는 받은 부분이 들어갑니다.
- 시험 `a_house_that_placed_nothing_has_no_voice`는 `a_house_that_placed_and_showed_nothing_has_no_voice`가 됩니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_pot_of_the_spec()     // pot_parts(1_000, [400, 250, 150, 200], 300) == [120, 75, 45, 60]
#[test] fn nobody_shines_no_pot()    // shown [0, 0]; influence 0; no host; voice 0: all zero, total unchanged (Review focus 1)
#[test] fn the_brightest_king_reaches_step_four_and_never_five()
    // others 1_000_000 and abstaining, five reviews: 433 permille of the splendour: step 3; 434: 4; 1_000: 4
#[test] fn an_outshone_king_reaches_step_three()        // 0 permille: 3, as without a pot
#[test] fn a_house_that_shines_is_heard()               // placed nothing, showed all: its stance moves the toll total by the whole pot
#[test] fn the_people_of_a_place_never_enter()          // a place with a thousand times the splendour: same parts
#[test] fn a_show_in_the_last_quarter_counts_a_quarter()
#[test] fn a_closed_firms_share_goes_to_the_others()    // Review focus 2
#[test] fn a_firm_without_trade_here_abstains()         // total grows, tolls, prices and goods do not
#[test] fn the_same_bribe_weighs_less()                 // net over total falls to 1_000 / 1_300 of what it was
#[test] fn the_money_rules_do_not_read_splendour() {
    // same books, all rows 0 and all rows 1_000_000_000: base rate, statutory rate, pledge_cap, should_debase,
    // state_spread, state_service_due and the year's coinage are equal
}
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `royal_vote`, `policy_commands`, `bank_types`와 함께 통과. **5단계:** 커밋 "Voice in the review by share of splendour".

---

## D. 플레이어의 과시

### 과제 S8: 내보인 물건과 보물 (SR5)

**파일:** 새로 만듦 `commands/show.rs`, `tests/splendour_player.rs`. 고침 `agents/cargo.rs`(소유자 번호, `holder_owns`), `agents/balance_sheet.rs`, `agents/bank_seizure.rs`, `agents/intermediation/carriage/dispatch.rs`(881-890), `stats/inventory.rs`(240), `stats/losses.rs`(사유 `Shown`), `agents/splendour.rs`(`figure`), `commands/player_command.rs`, `views/splendour.rs`, `tests/{serde_roundtrip,web_fixtures}.rs`.

**내놓는 인터페이스:**

```rust
pub struct ShowGoods { pub good: i32, pub quantity: i32 }
pub struct TakeBackTreasure { pub good: i32, pub quantity: i32 }
pub fn show_holder(place: i32) -> i32;             // (6 << 28) + place
pub fn show_place_of(holder: i32) -> Option<i32>;
pub struct GoodsShown { pub node: i32, pub good: i32, pub quantity: i32, pub counted: i64, pub turn: i32 }  // event
```

- 두 명령 모두 플레이어가 길 위가 아니라 나라 안의 장소에 있어야 합니다. `ShowGoods`는 `untagged_quantity`가 허락하는 만큼 수레에서 꺼냅니다. 남의 물건도, 영수증이 열려 있는 물건도 아닙니다. 보물도 아니고 과시도 되지 않는 상품은 이유를 말하고 거절합니다.
- 좋은 물건은 `LeaveGoods`가 없애는 방식으로 사유 `Shown`과 함께 수레에서 나가고, 물건 묶음마다 세며, 인장이 있는 묶음은 이름 있는 것으로 셉니다. 보물은 등급에 상관없이 원가를 지닌 채 `show_holder(place)`로 갑니다. 되찾기는 그곳에서만, 수레에 자리가 있는 만큼만 되며 `MoveGuildHallCargo`와 같은 방식입니다.
- 지금 `guild_hall_of`를 묻는 곳은 모두 `show_place_of`도 묻습니다. 파일 목록에 있는 다섯 곳입니다. 화면은 무엇이 어디에 놓여 있는지 보여 줍니다.

- [ ] **1단계: 실패하는 시험:** `silk_is_used_up_and_counts_at_once`, `plate_stays_his_and_counts_a_quarter`, `taken_back_it_no_longer_counts`, `only_where_it_stands_and_only_what_the_cart_holds`, `goods_of_this_turn_and_goods_of_others_are_refused`(리뷰에서 볼 것 4: 사고 내보이면 거절, 취소는 여전히 됨), `mid_silk_and_bricks_are_refused_with_the_reason`, `not_on_the_way`, `a_show_abroad_counts_abroad`, `the_show_stays_when_he_leaves_and_after_loading`, `the_lender_can_take_it`(리뷰에서 볼 것 3: 한 번만 압류되고 수치에서 빠짐), `his_wealth_does_not_change_by_showing_treasure`, `coin_metal_on_show_is_still_counted`(금속 장부가 전후로 같음), `the_commands_round_trip`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `serde_roundtrip`, `web_fixtures`, `metals_flows`, `systems_finance_a`와 함께 통과. **5단계:** 커밋 "The player puts goods on show".

---

## E. 세계 전체

### 과제 S9: 모든 규칙을 함께, 문서

**[Lead 12-30]** 건축 경쟁 계획의 과제 K11과 한 묶음으로, 건축 경쟁 F까지 지은 뒤 맨 마지막에 짓습니다. 어느 과제의 시험과 문서도 빼지 않고, 둘 다 요구하는 것은 한 번만 쓰며, 두 과제의 각 단계가 어디로 갔는지 묶음의 보고서에 적습니다. 합류할 때까지 이 계획은 끝나지 않은 것으로 칩니다.

**파일:** 새로 만듦 `tests/splendour_world.rs`. 고침 `Docs/GDD/03_Decisions.md`, 설계서 9절의 문서들, 결정 기록.

- [ ] **1단계: 시험:**

```rust
#[test] fn a_year_and_a_quarter_conserve_every_coin()      // sample map, 65 weeks, assert_conserved each week, so that owners race too
#[test] fn one_and_eight_workers_give_the_same_world()     // 26 weeks, equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()       // at weeks 6, 12, 13 and 51
#[test] fn with_all_switches_off_nothing_reads_the_figure()  // S-r: rows all 0 against rows all 1_000_000_000 at the start: same coins, prices and steps after 53 weeks
#[test] fn no_pace_leaves_its_bounds()                     // each week, every row: 1_000..=2_000
#[test] fn parts_never_exceed_the_pot()                    // the review of week 52, every nation
```

- [ ] **2단계:** 실행이 통과합니다. 실패는 그 규칙을 맡은 과제에서 고칩니다. 시험 하나가 1분을 넘으면 주 수를 줄이고 보고서에 적습니다.
- [ ] **3단계:** 작업 공간 전체에 묶음 관문을 돌립니다. 전체 지도에서 한 주에 걸리는 시간을 `probe`로 전후 한 번씩 봅니다. 10분의 1 넘게 느려지면 그 원인이 되는 단계와 함께 보고합니다.
- [ ] **4단계:** 책임자가 DEC 번호를 넣습니다. 9절의 문서들을 지은 규칙에 맞게 고칩니다. 3절의 세계관 글은 순위표와 함께 클라이언트로 갑니다. 결정 기록 한 건에 규칙, 자리표시 값, 이 계획의 S-a부터 S-r까지를 적습니다.
- [ ] **5단계:** 커밋 "Splendour: whole-world checks and texts".

## 밸런싱에 넘기는 것

이 계획에 들지 않습니다. 긴 실행은 먼저 사용자의 말이 필요합니다. 지켜볼 줄은 설계서 10절에 있습니다. 이 계획이 더하는 것: 한 장소가 더 많이 원하게 되면서 가계가 돈을 더 쥐고 보물을 더 일찍 파는지(둘 다 쓰고 싶은 금액의 합을 읽습니다), 물건 하나를 살 수 있게 되기까지 가문의 몫을 기본 상품 몇 개가 나누는지, 소유주가 겨루지 않는 첫해가 끝날 때 갑자기 튀는지.

**알면서 그대로 둔 것.** 한 장소의 경쟁은 대부분 지출을 하등품과 중등품에서 상등품과 최상품으로 옮깁니다. 필수품을 사고 돈이 남는 곳에서만 쓰는 돈이 늘어납니다. 수치는 데이터의 기본 가격으로 세므로, 밸런싱에서 물가 수준을 새로 정하면 모든 수치가 함께 움직이고 비율은 바뀌지 않습니다.

## 규칙마다 짓는 곳

| 규칙 | 과제 | 규칙 | 과제 |
|---|---|---|---|
| SP1, SP2 | S1, 이름은 S2 | SV1-SV5 | S7 |
| SP3 | S2, 플레이어는 S8 | SV6 | S7 |
| SR1-SR3 | S3 | SV7 | S3, S8 |
| SR4 | S4, S5, S6 | SB1, SB2 | S4, S5 |
| SR5 | S8 | SB3 | S1, S7 |
| | | SB4, SB5 | S4, S5, S9 |
