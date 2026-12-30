> **밸런스 패치 단계 직전에 짓고, 그 전에는 짓지 않습니다(사용자, 2026-12-27).** 그때까지는 문서일 뿐입니다.

# 지역 길드, 하나로 합친 게시판, 불만 수치, 상인의 헷지: 구현 계획

> **작업 에이전트에게:** 필수 하위 스킬: superpowers:subagent-driven-development 또는 superpowers:executing-plans로 이 계획을 과제별로 구현합니다. 단계는 체크박스(`- [ ]`)로 추적합니다. 역할, 리뷰, 관문은 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 따릅니다.

**목표:** 한 지역에서 같은 업종을 하는 생산자들이 길드를 함께하고, 가계가 공개 게시판 하나에 물건을 주문하며 모든 글이 주변 시세보다 많이 주고, 쪼들리는 도시는 세금을 덜 내고, 상인이 민간 은행을 쓰고, 지역이 상품의 이름을 얻습니다.

**구조:** 지금의 행과 시스템은 그대로 두고, 길드 행만 도시에서 지역으로 옮깁니다. 새 기억은 저장 구역 두 곳(길드 장부, 불만)에 둡니다. 규칙마다 저장된 값을 받아 숫자 하나를 내는 작은 순수 함수이며, 지금 있는 시스템이 그것을 부릅니다. 돈은 `transfer`로만 움직입니다.

**기술:** Rust, `engine/`(키는 fes-data, 규칙은 fes-sim). 새 의존성은 없습니다.

**설계서:** `Docs/superpowers/specs/2026-12-27-regional-guilds-opinion-hedge-design.md`(2026-12-27 승인). RB9 같은 규칙 이름은 설계서의 이름입니다. 규칙은 설계서에 있고, 이 계획에는 파일, 이름, 설계서가 비워 둔 값, 시험이 있습니다. 둘 다 읽으십시오.

영어 원본: `2026-12-27-regional-guilds-opinion-hedge.md`. 코드 블록은 원본과 같습니다.

## 전체 제약

- `2026-12-27-participant-dispositions.md`(아래에서는 "성향 계획")의 과제 11 다음에 합니다. 그 계획의 전체 제약이 여기에도 적용됩니다. 첫 과제 전에 이름을 모두 찾아보고, 자리표시 값은 두 `config.csv`에 두고, 대응은 저장된 값만 읽고, 고정소수점과 순서 있는 맵만 쓰고, 돈을 만들거나 없애지 않고, 플레이어의 행에는 유형이 없고, `engine/clippy.toml`의 한도를 지키고, 실패하는 시험에서 시작하고, 시험은 짧게, 과제마다 커밋 하나, 묶음마다 풀 리퀘스트 하나입니다.
- 아래 이름은 2026-12-27에 `ea205196`에서 읽었습니다.
- 키와 값은 모두 설계서 8.11절에 있습니다. 키는 `fes-data/src/config/regional.rs`의 `config.regional: RegionalRules`가 되며 키마다 `i64` 하나입니다. 이름이 `_permille`로 끝나고 몫을 뜻하는 값은 0~1000을 벗어나면 거절합니다.
- 통화 증가, 기준금리, 주조, 화폐 가치 절하, 국채 한도, 상환 순서는 불만 수치를 절대 읽지 않습니다(DC8).
- 새 구역과 바뀐 구역은 이 계획이 합쳐질 때까지 버전 하나를 유지합니다. 이 단계 이전의 저장 파일은 변환하지 않습니다(Q-c).

**관문**은 성향 계획과 같습니다. 과제 자신의 실행은 `engine/`에서 `cargo nextest run -p fes-sim --all-features <name>`이며 이름은 시험 파일의 이름입니다. 지금 있는 시험이 옛 규칙을 말하면 그 규칙을 바꾸는 과제에서 고치고 보고서에 이름을 적습니다.

## 묶음

| 묶음 | 과제 | 설계서 | 먼저 필요한 것 |
|---|---|---|---|
| A 지역의 길드 행 | R1, R2 | 8.1, 8.2 | 성향 계획 1-11 |
| B 보험, 운송업자, 첫 세계 전체 확인 | 성향 계획의 12, 13, 14 | MG3 | A |
| C 주문과 하나로 합친 게시판 | R3-R6 | 8.3 | A |
| D 직능 길드의 회비와 유형 | R7, R8 | CG5, CG6 | C |
| E 불만과 마을 | R9-R12 | 8.5, 8.6 | 성향 계획 7, 8 |
| F 상인과 은행 | R13, R14 | 8.7 | C, R9 |
| G 보호되는 이름 | R15, R16 | 8.4 | D |
| H 세계 전체와 문서 | R17 | 9, 10 | 지은 것 전부 |

E는 C, D와 다른 파일을 건드리므로 나란히 할 수 있습니다. D, E, F, G는 저마다 빼도 나머지에 해가 없습니다. E를 빼면 R13이 자기 열만 담은 `agents/discontent.rs`를 만듭니다. 사용자가 가장 바란 것은 C에 있습니다.

## 새 파일과 함께 쓰는 상태

| 파일 | 담는 것 |
|---|---|
| `fes-data/src/config/regional.rs` | 8.11절의 모든 키 |
| `fes-sim/src/agents/regional_guilds.rs`, 폴더 `regional_guilds/` | 장소, 업종, 시설이 어느 길드에 드는지. `books.rs`는 구역 `agents.regional_guilds`, 그리고 `names.rs` |
| `fes-sim/src/agents/requests/least.rs` | 최소 보상, 돈을 더 넣기, "주문 중" |
| `fes-sim/src/agents/discontent.rs` | 구역 `agents.discontent`, 수치, 속도, 출렁임 |
| `fes-sim/src/agents/merchants/coins_at_bank.rs` | 상단이 여행 전에 금고에 두는 돈 |
| `fes-sim/src/economy/name_demand.rs` | 가계가 이름을 보고 사는 것 |

| 구조체 | 열 | 번호의 뜻 | 과제 |
|---|---|---|---|
| `GuildBooks` | `entries: Vec<[i32; 3]>`(올림, 끝남, 수량이 남은 채 기한이 지남), `units: Vec<[i64; 3]>`(주문, 채움, 남음) | 집단 | R6 |
| | `sales_year`, `dues_year: Vec<i64>` | 시설 | R7 |
| | `spent_year: Vec<i64>` | 집단 | R7 |
| | `right_off: Vec<bool>` | 집단 | R8 |
| | `made: BTreeMap<(i32, i32), i64>`(길드, 기본 상품), `names: Vec<Name>` | - | R15 |
| `Discontent` | `figure: Vec<i32>`, `met_seen`, `wanted_seen: Vec<i64>` | 노드 | R9 |
| | `pull: Vec<i32>` | 노드 | R12 |
| | `swing: Vec<i64>`(`Fx` 원래 값) | 나라 x 기본 상품 | R13 |
| `Request` | `guild: i32`, `members_until: i32` | - | R4, R8 |
| | `purse_part: i64`(계정의 돈 가운데 가계의 몫) | - | R5 |
| `LocalRule`(성향 계획) | `tax_year`, `tax_last: Vec<i64>` | 노드 | R11 |
| `CargoLot` | `on_order: bool`. `mark: Option<LotMark>` | - | R3. R15 |
| `InputLot` | `regional: bool` | - | R15 |
| `LotBook` | `marks: BTreeMap<u64, LotMark>`, `custody`처럼 묶음의 순번으로 찾음 | - | R15 |

## 이 계획에서 정한 것

설계서가 구현하는 쪽에 맡겼거나, 코드를 읽다가 나온 것입니다.

| # | 점 | 결정 |
|---|---|---|
| Q-a | 두 종류를 구별하는 법 | 둘 다 `KIND_GUILD`이고 `node`는 지역입니다. `category >= 0`이면 직능 길드, `-1`이면 상인 길드입니다. 새 종류는 만들지 않습니다. 대차대조표, 부문, 채권, 로비가 그대로 이어집니다. 어느 지역에도 들지 않는 장소는 지역 대신 나라를 씁니다 |
| Q-b | 처음의 돈 (MG4) | 도시와 분류마다 주던 시작 자금을 지금처럼 더합니다. 지역마다 그 합의 300천분율이 상인 길드로 가고, 나머지는 분류마다 그 업종의 직능 길드로 갑니다. 부산물로만 나오는 분류에는 길드가 없으므로 그 몫은 상인 길드로 갑니다 |
| Q-c | 예전 저장 | **설계서를 바로잡음.** 처음 글은 예전 저장을 불러올 때 길드 줄을 합치려 했습니다. 엔진은 지금도 그런 저장을 모두 거절합니다(`tests/old_save.rs`). 구역이 빠졌거나, 계약 구역이 옛것이거나, 데이터 해시가 다르면 안내와 함께 불러오기가 끝납니다. 이 단계는 데이터를 바꾸고 구역을 더하므로 계속 거절됩니다. 합치는 것은 없습니다 |
| Q-d | 회관 (MG2) | 보관인 번호는 길드가 아니라 도시를 셉니다: `(3 << 28) + city`. 물건은 둔 곳에 그대로 있습니다. 모든 회관의 주인은 그 지역의 상인 길드입니다 |
| Q-e | 주문해 둔 상품에서 "같은 상품"의 뜻 | 등급과 관계없이 기본 상품입니다. 글은 다 채워지거나, 닫히거나, 기한이 지날 때까지 셉니다 |
| Q-f | 최소 보상과 시설의 상한 | 거기서도 최소 보상이 앞섭니다. 지금의 시작 보상과 같습니다(`reward_stays_at_the_start_when_break_even_is_lower`). 이득이 되지 않는 보조재는 여전히 주문하지 않습니다 |
| Q-g | 글 하나에 내는 사람이 둘일 때 | 계정에 어느 몫이 가계의 것인지 적습니다. 물건값은 두 몫에서 비율대로 나가고 환불도 같습니다. 나누어떨어지지 않는 돈은 영주가 받습니다 |
| Q-h | 장소마다 주문 네 개 (RB3) | 넷째 자리는 필수품에 남겨 둡니다. 다른 상품은 많아야 `order.max_open - 1`개입니다. 그러지 않으면 옷 주문 네 개가 빵을 막습니다 |
| Q-i | 진열된 것 가운데 "그 주 생산품" | 순번이 `ProductionSystem`이 시작한 뒤인 묶음입니다. `MarketStore`가 매주 그 번호를 적어 두며 저장하지는 않습니다 |
| Q-j | 주문이 계획을 올리는 폭 (RB6) | 아직 열린 수량을 남은 주 수로 나누고, 다시 그 상품을 파는 조합원들이 한 주에 만들 수 있는 양으로 나눈 만큼입니다. 많아야 최대 생산입니다. 매주 게시판에서 계산하므로 저장할 것이 없고, 작은 주문이 업종 전체를 최대로 돌리지 않습니다 |
| Q-k | 생산자가 직접 가져가는 것 (RB6) | 자기 짐이 글이 열린 곳에 닿으면 그 글을 먼저 채우고 나머지를 진열합니다. 글 때문에 일부러 짐을 보내지는 않습니다 |
| Q-l | 한 해의 매출과 생산량 | 시설에는 그런 값이 없습니다. 장부가 그 주의 거래 기록 가운데 판 쪽이 그 시설인 것과, 그 시설이 진열한 양을 더합니다 |
| Q-m | 분기를 읽는 때 | 분기의 마지막 주, 소비가 끝난 뒤입니다. 저장된 필수품 합계는 새해부터 쌓이므로, 분기가 시작한 때의 값을 장부에 적어 둡니다 |
| Q-n | 마을의 "일자리" (VF1) | 새해마다 이주 계산이 가장 좋은 도시가 얼마나 더 버는지 적습니다: `(가장 좋은 곳 - 여기) * 1000 / 가장 좋은 곳`. 그 해의 수치가 이것을 읽습니다. 첫해에는 0입니다 |
| Q-o | 징수형이 세금으로 읽는 것 (DC6) | 그 해에 그 가문의 지갑에 들어온 세금입니다. 한 해는 가문의 수입과 같은 때 닫습니다(P-n) |
| Q-p | 은행에 남는 돈 (MH2) | 짐이 있으면 통행세, 유지비, 그 여행 동안의 대출 상환을 뺀 전부입니다. 팔면 새 돈이 들어옵니다. 짐이 없으면 도착지에서 돈이 필요하므로, 이득일 때 우편환으로 보내고 아니면 들고 갑니다. 지점이 있는 곳에서만, 나라 안에서만 합니다. 지점에 선 상단은 먼저 모두 되찾습니다. 연체한 상단은 돈을 들고 있어야 합니다. 그래야 빌려준 쪽이 찾을 수 있습니다 |
| Q-q | 은행에 적는 때 | 여행은 나란히 계산됩니다. 돈은 습격을 뽑기 전에 상단의 현금에서 빠지고, 금고와 우편환은 계산이 끝난 뒤 행 순서로 적습니다 |
| Q-r | 물건에 붙는 이름 | 이름과 생산자를 적은 표시입니다. 그래서 중간 상인이 팔 때도 PN6의 몫을 생산자에게 줄 수 있습니다. 보통 손님은 표시 없는 것을 먼저, 표시 있는 것을 나중에 보통 값으로 삽니다. 이름을 찾는 수요는 그다음입니다. 필수품은 이름을 받을 수 없으므로(PN1) PN7에는 확인이 필요 없습니다 |
| Q-s | "모든 재료" (PN1, PN3) | 시험이 둘입니다. **상품**은 태그와 제조법으로 봅니다. 지역의 특산물이거나, 불러온 시대의 제조법이 같은 시험을 통과한 상품으로 그 지역에서 만들면 됩니다. 역할이 `in`인 줄은 통과 숯까지 모두 치고, `power` 태그의 상품과 `aid` 줄은 치지 않습니다. **묶음**은 생산자의 장부로 봅니다. 판 쪽이 그 지역의 시설이거나 자기 자신이면 `InputLot.regional`을 켭니다. 가계와 중간 상인은 다른 곳의 물건도 팔기 때문에 치지 않습니다. 재료를 판 쪽의 재료까지 보지는 않습니다 |
| Q-t | 특허료 | 새 물가가 설 때까지 데이터에서 0입니다. 내는 과정은 만들고, 값을 넣어 시험합니다 |

## 검토 초점

설계서가 암시하고 플레이어를 가장 아프게 할 입력입니다. 저마다 적힌 과제에 시험이 있습니다.

1. 플레이어가 어떤 곳에서 물건을 산 뒤 그곳이 같은 상품을 주문할 때: 그 물건은 여전히 다른 곳의 글을 채웁니다. 이미 주문 중일 때 샀으면 채우지 못하고, 거절하는 글이 까닭을 말합니다(R3).
2. 그 업종의 생산자가 없는 지역, 사람이 모두 떠난 장소: 상인 길드가 글을 접수하고, 수치는 0이며, 0으로 나누지 않습니다(R4, R9).
3. 주문의 일부를 낸 가문이 기한이 지나기 전에 그 장소를 잃을 때: 두 몫 모두 주인을 찾습니다(R5).
4. 금고에 돈을 둔 상인이 파산하거나 그 나라의 은행이 망할 때: 맡긴 돈이 파산 재산에 들어가거나, 플레이어의 돈처럼 지급됩니다(R14).
5. 인장이 찍힌 물건이 길 위와 진열대에 있는데 길드가 이름을 잃을 때: 보통 물건으로 팔리고, 값이 튀지 않으며, 사라지는 묶음이 없습니다(R15).

---

## A. 지역의 길드 행

### 과제 R1: 지역과 업종마다 길드 하나 (CG1-CG3, MG1, MG4)

**파일:** 새로 만들기 `config/regional.rs`, `agents/regional_guilds.rs`, `tests/regional_guilds.rs`. 고치기 `agents/groups.rs`(설립, `insurance_guild`), `agents/subsidies.rs`(`guild_of`, `open_producer`), `agents/credit/secured.rs`(`first_guilds`, `first_guild_by_scan`, `lends_bills_in`), `agents/merchant_membership.rs`(`find`, `list_open_groups`), `agents/policy_system.rs`(`guild_index`, `guild_speaks`), `views/settlement.rs`, `stats/disclosure.rs`.

**인터페이스, 만드는 것:**

```rust
pub const MERCHANT_TRADE: i32 = -1;
pub fn guild_region(nodes: &NodeTable, node: i32) -> i32;                       // Q-a
pub fn trade_of(db: &GameDatabase, def_index: i32) -> i32;                      // category of the first output line
pub struct GuildIndex(BTreeMap<(i32, i32), i32>);                               // (region, trade); rebuilt when rows were added
impl GuildIndex {
    pub fn craft(&self, region: i32, trade: i32) -> Option<i32>;
    pub fn merchants(&self, region: i32) -> Option<i32>;
}
pub fn member_of(world: &WorldState, services: &Services, facility: usize) -> Option<i32>;  // its craft guild (CG2)
```

- 모든 지역에 상인 길드가 하나 있습니다. 직능 길드는 시작할 때 그 지역 시설의 업종마다 세우고, 나중에는 `open_producer`에서 세웁니다. 지금처럼 행은 지우지 않습니다.
- `member_of`: 국영기업의 시설이면 None입니다. 플레이어의 시설은 `GuildMembershipTable`에 그 길드의 유효한 행이 있는 동안만 조합원입니다.
- 이제부터 누가 누구에게 묻는가: 업종의 어음, 추천, 로비, 설립은 직능 길드에 묻습니다. 여행 보험(과제 12까지)과 상인의 가입은 상인 길드에 묻습니다. 지역이 없는 상인은 지금처럼 나라의 상사로 갑니다.
- `contacted_groups`는 길드 행이면 지역을 비교합니다. `settlement`는 그 장소가 있는 지역의 길드를 보여 줍니다.

- [ ] **1단계: 실패하는 시험** (`regional_guilds.rs`):

```rust
#[test] fn one_craft_guild_a_region_and_trade_and_one_merchant_guild()
#[test] fn the_opening_sum_stays()   // start coins 1_000; city A trades 1 and 2, city B trade 1: merchants 900, trade 1 1_400, trade 2 700
#[test] fn makers_are_members_state_enterprises_are_not()
#[test] fn the_players_facility_is_a_member_while_the_fee_runs()
#[test] fn a_new_trade_founds_its_guild_once()                 // two facilities in two cities of the region: one row
#[test] fn a_bill_goes_to_the_guild_of_its_trade_and_region()
#[test] fn merchants_join_the_merchant_guild()
#[test] fn a_place_outside_every_region_uses_its_nation()
```

- [ ] **2단계:** 실행이 컴파일되지 않습니다. **3단계:** 구현합니다. **4단계:** `systems_credit`, `systems_finance_a`, `policy_commands`, `settlement_view`와 함께 통과합니다. **5단계:** 커밋 "Guilds belong to a region and a trade".

### 과제 R2: 상인 길드의 회관과 조합원 (MG2)

**파일:** 새로 만들기 `tests/merchant_guild.rs`. 고치기 `agents/cargo.rs`(`guild_hall_holder`), `commands/places.rs`(`guild_check`, 회관 명령), `commands/travel.rs`(`member_here`), `commands/licenses.rs`(`member_of_trade`), `agents/balance_sheet.rs`, `agents/bank_seizure.rs`, `stats/inventory.rs`, `agents/intermediation/carriage/dispatch.rs`(885번째 줄).

**인터페이스, 만드는 것:** `pub fn guild_hall_holder(city: i32) -> i32; pub fn halls_of(nodes: &NodeTable, guild: i32, groups: &GroupTable) -> Vec<i32>; // cities of its region, empty for a craft guild`

- 플레이어는 그 지역의 어느 도시에서든 두 종류의 길드에 들 수 있습니다. 회관의 공간, 요금, 임대료는 지금과 같습니다.
- 여행 보험 할인과 회관에는 상인 길드가 필요합니다. 면허에서는 상인 길드의 조합원 자격이 그 지역에 직능 길드가 있는 모든 상품에 미치고, 직능 길드는 자기 업종에 미칩니다.

- [ ] **1단계: 실패하는 시험:** `goods_left_in_one_hall_are_not_in_another`, `every_city_of_the_region_has_the_hall`, `the_player_joins_in_any_city_of_the_region`, `a_member_is_a_member_in_the_whole_region_and_not_beyond`, `the_merchant_guild_recommends_for_the_trades_of_its_region`, `a_seized_guild_answers_with_all_its_halls`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `player_commands`, `player_commands_b`와 함께 통과합니다. **5단계:** 커밋 "Halls stand in every city, members count in the region".

---

## B. 보험, 운송업자, 첫 세계 전체 확인

성향 계획의 과제 12, 13, 14를 지금 그 글대로 합니다. 과제 12는 이미 지역 형태로 적혀 있습니다(MG3).

---

## C. 주문과 하나로 합친 게시판

### 과제 R3: 주변 시세보다 높은 보상 없이는 글도 없음 (RB5, RB9, CG4)

**파일:** 새로 만들기 `agents/requests/least.rs`, `tests/requests_reward.rs`. 고치기 `agents/requests/{mod,post,town,lookup}.rs`, `agents/merchants/job_requests.rs`(`weigh_request`), `agents/merchants/flow_requests.rs`(`source_at`), `agents/cargo.rs`, `commands/trade.rs`(`BuyGoods`), `agents/requests/player.rs`.

**인터페이스, 만드는 것:**

```rust
pub fn best_price_around(markets: &MarketStore, routes: &RouteTable, node: i32, good: i32) -> Option<i64>;
pub fn least_reward(db: &GameDatabase, markets: &MarketStore, routes: &RouteTable, node: i32, good: i32) -> Option<i64>;
pub struct TopUp { pub reward: i64, pub open: i64, pub pay_in: i64, pub back: i64 }
pub fn top_up(open: i64, reward: i64, least: i64, coins: i64) -> TopUp;
pub(crate) fn open_entry(world: &mut WorldState, new: NewRequest, paid: &[(Account, i64)]) -> Option<usize>;
impl RequestBoard { pub fn on_order(&self, node: i32, good: i32) -> bool; }     // Q-e
```

- `best_price_around`: 자기 시장과, 그 노드에서 나가는 모든 도로의 반대쪽 끝입니다(`RouteTable::out_of`, `is_water`는 뺌). 그 상품의 칸이 없는 시장은 건너뜁니다. `least_reward`는 그 값에 `start_reward`를 쓴 것입니다.
- 글을 만드는 길은 시설, 장소, 시험 모두 `open_entry` 하나입니다. 돈을 먼저 옮깁니다. 낸 돈이 보상 곱하기 수량과 정확히 같지 않거나, 보상이나 수량이 1에 못 미치면 거절합니다. 저장 파일을 읽을 때도 같은 것을 거절합니다.
- 매주, 아무도 맡지 않은 글이면 새 최소 보상에 `top_up`을 하고, 그다음 상한까지 주간 인상을 합니다. 최소 보상 아래로는 가지 않습니다. 수량이 0이 된 글은 끝나고 돈을 돌려줍니다.
- `weigh_request`와 `source_at`은 `on_order`인 시장을 건너뜁니다. 플레이어가 산 묶음은 산 시장이 주문 중이면 `on_order`로 표시됩니다. 표시 없는 것만 글을 채우며, 배달할 때 그것이 먼저 수레에서 나갑니다. 표시는 창고와 회관을 거쳐도 남습니다.

- [ ] **1단계: 실패하는 시험** (`requests_reward.rs`, 값 시험은 `least.rs`):

```rust
#[test] fn the_reward_starts_above_the_dearest_market_around()  // own 1_400, roads to 1_600 and 1_800, a sea way to 9_000: 1_980
#[test] fn a_market_without_the_good_is_skipped()
#[test] fn topping_up() // (100, 20, 25, 0) -> 25, 80, 0, 0; coins 1_000 -> 25, 100, 500, 0; coins 200 -> 25, 88, 200, 0; (1, 20, 25, 0) -> open 0, back 20
#[test] fn a_taken_part_holds_the_reward()                      // reserved 5: unchanged; after delivery: least reward again
#[test] fn the_ceiling_gives_way_to_the_least_reward()          // facility and place
#[test] fn an_entry_without_coins_cannot_be_made_or_loaded()    // no payment, one coin short, reward 0, units 0
#[test] fn goods_bought_where_the_good_is_on_order_fill_nothing()  // merchant, flow, player; own market and a hungry neighbour
#[test] fn goods_bought_before_the_order_still_fill()           // Review focus 1; and the refusal names the reason
#[test] fn two_hungry_neighbours_lose_no_coins_to_carriers()    // goods only in their two markets, 12 weeks: both accounts whole
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `requests_post`, `requests_town`, `requests_merchants`, `requests_player`, `requests_aggregate`와 함께 통과합니다. **5단계:** 커밋 "Every request pays more than the prices around it".

### 과제 R4: 모두의 게시판 하나 (RB1, RB2)

**파일:** 새로 만들기 `tests/one_board.rs`. 고치기 `agents/requests/{mod,lookup}.rs`, `agents/merchants/job_requests.rs`, `agents/merchants/flow_requests.rs`, `commands/requests.rs`, `views.rs`(`requests`, `RequestView`).

**인터페이스, 만드는 것:**

```rust
pub enum Take { Now, MembersFirst(i32), TooFar(i32), NoWay }            // weeks; turns
impl RequestBoard {
    pub fn seen_from<'a>(&'a self, nodes: &'a NodeTable, node: i32, turn: i32, sea_weeks: i32) -> impl Iterator<Item = usize> + 'a;
    pub fn take_from(&self, r: usize, roads: &RoadDistances, node: i32, turn: i32, reach: i32) -> Take;
}
// RequestView gains `guild: i32` and `take: Take`; `turns_away` stays, -1 without a way
```

- `guild`는 `open_entry`에서 정합니다. 그 장소가 있는 지역의 그 상품 직능 길드이고, 없으면 그곳의 상인 길드입니다.
- 보이는 것: 같은 대륙에서는 올린 다음 주부터, 다른 곳에서는 올리고 `board.sea_weeks` 뒤부터입니다. 맡는 것: 상인, 흐름, 플레이어 모두 `request.reach_turns` 안입니다. `visible_from`은 상인과 흐름이 뒤지는 거리 안의 짧은 목록으로 남고, 이제 똑같이 한 주를 기다립니다. 상인마다 게시판 전체를 뒤지지는 않습니다.
- `views::requests`는 플레이어가 보는 모든 글을 냅니다. 플레이어가 있는 대륙이 먼저, 그다음 기한, 그다음 번호 순서입니다. 여행 중이거나 마을 없는 타일에 있어도 목록은 남고 모든 줄이 `NoWay`입니다. 플레이어 자신의 글은 지금처럼 목록에 없습니다.
- `MembersFirst`는 과제 R8 전에는 나오지 않습니다.

- [ ] **1단계: 실패하는 시험:** `an_entry_is_seen_on_the_continent_the_next_week`, `across_the_sea_after_four`, `seen_from_seven_turns_away_and_not_taken_from_there`(`Take::TooFar(7)`, 명령이 그 까닭으로 거절), `going_there_makes_it_takeable`, `it_names_the_guild_that_received_it`, `without_a_maker_in_the_region_the_merchant_guild_receives_it`, `the_board_lists_facilities_and_places_alike`, `on_the_road_it_is_read_and_nothing_can_be_taken`, `one_and_eight_workers_take_the_same`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** 의뢰 시험들, `web_fixtures`와 함께 통과합니다. **5단계:** 커밋 "One board that everybody reads".

### 과제 R5: 가계가 주문하고 냄 (RB3, RB4)

**파일:** 새로 만들기 `tests/household_orders.rs`. 고치기 `agents/requests/town.rs`(`is_necessity_cell`, `scan_cells`, `post_for_cell`, `raise_reward`), `agents/requests/settle.rs`(지급, 환불), `agents/requests/mod.rs`(`Refund`), `agents/merchants/needs.rs`(부르는 쪽).

**인터페이스, 만드는 것:**

```rust
pub fn order_coins(cash: i64, desired: i64, permille: i64) -> i64;      // (cash - desired).max(0) * permille / 1000
pub fn split_back(coins: i64, purse_part: i64, account: i64) -> (i64, i64); // households, lord (Q-g)
```

- 기본 수요가 있는 모든 상품이 해당하며, 그 시장에 있는 가장 낮은 등급으로 주문합니다. [Lead 12-30] 시장에 있는 등급 가운데 제조법이 만드는 가장 낮은 등급이며, 아무도 만들지 않으면 가장 낮은 등급입니다. 기준, 주 수, 원하는 양(모자란 양의 4주치에서 주문 중인 것을 뺌)은 지금과 같습니다. [Lead 12-30] 보물은 모자란 양의 1주치에서 주문 중인 것을 뺀 만큼만 원하고, 받은 것은 가계의 보물에 들어갑니다(4m W2). 써서 없어지지 않으므로 매주 4주치를 다시 주문하면 수요보다 많이 사게 됩니다.
- 한 장소가 원하는 것의 순서: 필수품, 원하는 양에 견주어 많이 모자란 것, 낮은 상품 번호. 자리는 Q-h를 따릅니다. 열린 글에 돈을 더 넣는 데는 자리가 필요 없습니다.
- 내는 사람: `household_account_node(node)`의 지갑이 이번 주 `order_coins`에서 남은 만큼 냅니다. 필수품이면 모자란 것을 영주가 지금처럼 보탭니다. R3의 인상과 돈 더 넣기도 같은 순서로 냅니다.
- 환불은 두 몫으로 돌아갑니다. 가문이 그 장소를 더는 갖고 있지 않으면, 그 몫은 지금 환불이 가는 곳으로 갑니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_hungry_town_without_a_rich_lord_orders_bread()     // cash 3_000, desired 1_000: at most 1_000 coins, all purse_part
#[test] fn the_lord_adds_what_is_missing_for_bread_only()
#[test] fn cloth_is_ordered_too()
#[test] fn the_fourth_order_is_kept_for_a_necessity()           // three cloth-like orders open; bread comes in, a fourth other good does not
#[test] fn necessities_first_then_the_larger_gap()
#[test] fn who_cannot_pay_one_unit_orders_nothing()
#[test] fn both_payers_get_their_part_back()                    // account 2_000, households 1_500; 40 of 100 delivered; run out: 900 and 300
#[test] fn the_house_lost_its_place_and_nothing_is_lost()       // Review focus 3
#[test] fn villages_that_share_a_purse_order_once()
#[test] fn the_order_is_paid_before_deposits_and_fund_units()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `requests_town`, `coin_conservation`과 함께 통과합니다. **5단계:** 커밋 "Households order goods with their own coins".

### 과제 R6: 생산자의 대응 (RB6-RB8, CG3)

**파일:** 새로 만들기 `agents/regional_guilds/books.rs`, `tests/makers_answer.rs`. 고치기 `agents/requests/mod.rs`(`RequestSystem`), `economy/markets.rs`(Q-i), `agents/production/mod.rs`, `agents/production/job.rs`(`market_output`), `agents/merchants/job_facility.rs`(도착), `pipeline.rs`(`fiscal::close_week` 옆), `stats/office/`(연간 발표).

**인터페이스, 만드는 것:**

```rust
pub(crate) fn fill_from_output(ctx: &mut SimContext);                    // first step of RequestSystem
pub fn lifted(plan: Fx, open: i64, weeks_left: i32, weekly: i64) -> Fx;  // Q-j
pub(crate) fn close_week(ctx: &mut SimContext);                          // books
pub struct RegionOrders { pub region: i32, pub ordered: i64, pub filled: i64, pub left: i64 }
```

- `fill_from_output`: 게시판 순서로 열린 글마다, 바로 그 시장에 파는 그 길드의 조합원이 낮은 시설 번호부터 채웁니다. 이번 주 묶음(Q-i)에서 원하는 등급 이상을 `deliver_to_poster`로 보상 값에 넘깁니다. 나머지는 진열대에 남습니다.
- 올리는 폭은 `market_output`에서 `DemandForecast.plan`에 더합니다. 플레이어의 시설은 읽지 않습니다(RB7). `ProductionSystem`이 시작할 때 계산합니다.
- 시설 자신의 짐이 도착할 때: Q-k.
- 통계청이 한 해에 한 번 지역마다 `RegionOrders` 하나를 발표하고, 그 해의 열을 비웁니다.

- [ ] **1단계: 실패하는 시험:** `a_member_fills_the_order_before_the_shelf`(생산 50, 20에 30개 주문: 30개를 20에 받고 20개는 진열), `last_weeks_stock_does_not_count_as_output`, `state_enterprises_and_strangers_do_not_fill_from_output`, `an_order_lifts_the_plan_at_once`(`lifted` 0.4, 열린 160, 8주, 주 100이면 0.6. 열린 1_000이면 1. 주간 0이면 그대로), `the_players_plant_keeps_its_own_plan`, `a_makers_own_load_fills_the_entry_where_it_arrives`, `a_maker_paid_by_its_own_order_is_not_paid_twice`(주문한 것을 스스로 만드는 시설), `the_year_is_published_by_region`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `systems_production`, `forecast_output_market`과 함께 통과합니다. **5단계:** 커밋 "Makers of the region answer the board".

---

## D. 직능 길드의 회비와 유형

### 과제 R7: 회비를 걷되 쌓아 두지 않음 (CG5)

**파일:** 새로 만들기 `tests/guild_dues.rs`. 고치기 `regional_guilds/books.rs`, `pipeline.rs`.

**인터페이스, 만드는 것:** `pub fn dues(sales: i64, permille: i64) -> i64; pub fn returned(cash: i64, spent: i64, dues: &[(usize, i64)]) -> Vec<(usize, i64)>; // rounded down; the rest stays`

- 한 해의 마지막 주에 이 순서로 합니다. 길드가 `spent_year`보다 많이 가진 돈은 그 해에 낸 회비에 따라 돌아갑니다. 그다음 조합원마다 `sales_year`의 `guild.dues_permille`를 냅니다. 많아야 자기 유지비 최저선(`request.facility_upkeep_floor_weeks`, `post.rs`와 같음)을 넘는 돈까지입니다. 그다음 그 해를 비웁니다. 어음에 빌려준 돈은 지출이 아닙니다. 회비가 없던 해에는 아무것도 돌아가지 않으므로 처음의 돈은 첫해 동안 남습니다.

- [ ] **1단계: 실패하는 시험:** `a_member_pays_two_permille_of_its_sales`(500_000이면 1_000), `the_surplus_goes_back_by_dues_paid`(현금 10_000, 지출 4_000, 회비 300과 100이면 4_500과 1_500), `the_first_year_returns_nothing`, `a_poor_member_pays_what_it_can_and_owes_nothing`, `state_enterprises_and_former_members_pay_nothing`, `coins_are_conserved_over_the_new_year`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** 통과합니다. **5단계:** 커밋 "Craft guilds live on dues and keep no hoard".

### 과제 R8: 개방형과 폐쇄형 길드 (CG6)

**파일:** 새로 만들기 `tests/guild_types.rs`. 고치기 `agents/dispositions.rs`(직능 길드의 스타일: 0 개방형, 1 폐쇄형, 스트림 `agents.dispositions.craft`. 상인 길드는 할인형과 담합형 그대로), `agents/requests/*`(`members_until`), `regional_guilds/books.rs`, `views/dispositions.rs`.

**인터페이스, 만드는 것:** `pub fn members_until(style: Option<u8>, right_off: bool, necessity: bool, posted: i32, weeks: i32) -> i32; // 0: open to all; pub fn seals_from(style: Option<u8>) -> QualityGrade`

- 우선권이 있는 동안에는 조합원만 그 글을 맡습니다. 다른 모두에게는 `Take::MembersFirst(weeks)`이고, 상인과 흐름은 건너뜁니다. 플레이어는 그 길드에 든 시설이 있으면 조합원으로 셉니다.
- 한 해를 닫을 때 폐쇄형 길드는 `기한이 지난 글 * 2 > 끝난 글`이면 `right_off`를 켜고, 아니면 끕니다.
- 스타일이 없는 행(플레이어의 것)은 개방형으로 봅니다.
- `seals_from`: 개방형은 `High`, 폐쇄형은 `Best`입니다(D20). 하등품과 중등품에 인장을 찍는 길드는 없습니다.

- [ ] **1단계: 실패하는 시험:** `a_closed_guild_keeps_an_order_three_weeks_for_its_members`, `a_necessity_is_open_at_once_under_both_types`, `an_open_guild_has_no_first_right`, `it_gives_the_right_up_after_a_bad_year_and_takes_it_back`(5개 가운데 3개가 기한이 지나면 내놓고, 2개면 되찾음), `craft_shares_and_merchant_shares_are_drawn_apart`, `an_open_guild_seals_high_and_best_a_closed_one_best_only`, `the_view_shows_the_type`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `one_board`, `dispositions_types`와 함께 통과합니다. **5단계:** 커밋 "Craft guilds are open or closed".

---

## E. 불만과 마을

### 과제 R9: 수치 (DC1, DC2, DC7)

**파일:** 새로 만들기 `agents/discontent.rs`, `tests/discontent.rs`. 고치기 `agents/module.rs`, `pipeline.rs`, `agents/migration_system.rs`(일자리를 세는 부분을 함께 씀), `views/settlement.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct Causes { pub want: i64, pub burden: i64, pub work: i64 }                // each 0..=1000
pub fn target(c: Causes, relief_steps: i64, rules: &RegionalRules) -> i32;         // 0..=1000
pub fn moved(figure: i32, target: i32) -> i32;   // a quarter of the way, at least 1 while they differ
pub fn causes(world: &WorldState, services: &Services, node: i32) -> Causes;
pub(crate) fn close_quarter(ctx: &mut SimContext);   // Q-m
```

- 부족: 그 분기 자신의 공급에서 모자란 것의 두 배. 부담: 영토를 가진 이의 0보다 높은 단계마다 `discontent.lord_step`, 나라의 단계마다 `discontent.nation_step`. 일자리: 일자리 없는 사람 비율의 두 배이며, 일자리는 이주 계산과 같은 방법으로 셉니다. 저마다 1000이 한도입니다.
- 마을도 포함해 모든 장소가 수치를 갖습니다. 마을의 수치가 하는 일은 과제 R12입니다. 사람이 없으면 0입니다.
- 정착지 화면 값에 수치, 세 원인, 세금이 얼마나 걷히는지를 담습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_example_of_the_spec()        // want 500, burden 500, work 200: 410; one step of relief: 310
#[test] fn it_moves_a_quarter_of_the_way()  // 0 -> 102 -> 179 towards 410; 3 -> 2 -> 1 -> 0 towards 0
#[test] fn the_quarter_reads_its_own_weeks()  // supplied fully for 13 weeks, then at 750: want 0, then 500; also over the new year
#[test] fn steps_under_normal_do_not_please()  // toll step -2: burden 0
#[test] fn a_place_without_people_has_none()   // Review focus 2
#[test] fn it_reads_no_treasury_and_no_collection()  // same world, another treasury and other collected tax: same figure
#[test] fn one_and_eight_workers_and_a_save_give_the_same_figure()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** 통과합니다. **5단계:** 커밋 "Every place has a figure of discontent".

### 과제 R10: 징수 (DC3-DC5, DC8)

**파일:** 새로 만들기 `tests/tax_collection.rs`. 고치기 `agents/nobles.rs`(`collect_tax`, `collect_allotted_tax`), `agents/intermediation/tax/weekly.rs`(`assess_pending`, `survey_profit`, `pending_assessment`), `agents/purses_systems.rs`(`settle_spending`).

**인터페이스, 만드는 것:** `pub fn collected(due: i64, figure: i32, cut_permille: i64) -> i64; pub fn collected_at(world: &WorldState, services: &Services, node: i32, due: i64) -> i64; // a village that is not wholly free: due`

- `nobles.rs`의 두 함수에서 몫을 나누기 전, 감세(성향 계획 과제 8)보다 먼저 합니다. 그래서 모든 몫이 똑같이 줄어듭니다. 회사세와 그 주간 선납은 본사가 있는 도시의 수치를 씁니다. 사치세율은 장소마다, `apportion_tax` 전에 깎습니다.
- 걷지 못한 돈은 밀린 세금도, 이자도, 세금 장부의 기록도 남기지 않습니다. 전부터 있던 채굴세 빚은 온전히 냅니다. 통행세, 면허, 채굴권은 여기를 거치지 않습니다.

- [ ] **1단계: 실패하는 시험:** `the_vectors`(낼 돈 1_000: 410이면 795, 310이면 845, 1_000이면 500, 0이면 1_000), `all_shares_fall_alike`(왕실, 영주, 국가), `the_rest_stays_with_the_payer_and_is_no_debt`, `company_tax_and_its_advances_agree_over_a_quarter`, `luxury_tax_of_the_place_is_cut_and_the_seller_keeps_it`, `a_village_that_is_not_free_pays_whole`, `money_rules_do_not_read_the_figure`(장부가 같고 수치가 0과 1_000인 두 세계: 통화 증가, 기준금리, 주조, 화폐 가치 절하, 상환 순서가 같음).
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `tax_books_sites`, `fiscal_state`, `coin_conservation`과 함께 통과합니다. **5단계:** 커밋 "A discontent city pays less tax".

### 과제 R11: 다스리는 이의 대응 (DC6)

**파일:** 새로 만들기 `tests/rulers_answer.rs`. 고치기 `local_rule/{toll,relief}.rs`, `agents/policy_system.rs`(`stance`), `agents/local_rule.rs`.

**인터페이스, 바뀌는 것:** `TollFacts`와 `VoteFacts`에 `restless: bool`(영토나 나라에 있는 도시들의 단순 평균이 `discontent.answer_permille`를 넘음)을 더하고, `income`은 올해도 지난해도 통행세나 관문 수입에 세금을 더한 값으로 읽습니다. `ReliefFacts`에는 `figure: i32`를 더합니다.

- 육성형: 자기 장소의 수치가 300을 넘을 때도, 가진 단계 안에서 감세를 한 단계 줍니다. `restless`인 동안에는 지갑이 비어도 통행세를 올리지 않고, 올리는 표도 던지지 않습니다. 내리는 것은 됩니다.
- 징수형: 합친 값으로 지난해의 움직임이 이득이었는지 정합니다. 맞대응형: 그대로입니다.

- [ ] **1단계: 실패하는 시험:** `an_improver_relieves_a_discontent_place`(300이면 아니고 301이면 줌), `an_improver_holds_the_toll_while_his_cities_are_restless`, `an_improver_king_votes_for_no_higher_toll_then`, `an_extractor_turns_when_tax_falls_more_than_the_toll_brings`(통행세 + 200, 세금 - 300이면 돌아서고, 세금 - 100이면 계속함), `so_does_an_extractor_king`, `a_matcher_is_as_before`, `a_territory_without_a_city_is_not_restless`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** 성향 계획의 통행세, 감세, 표결 시험과 함께 통과합니다. **5단계:** 커밋 "Rulers answer discontent by their type".

### 과제 R12: 마을의 속도 (VF1-VF3)

**파일:** 새로 만들기 `tests/village_opinion.rs`. 고치기 `agents/migration_system.rs`(`emancipate`, `move_from`), `agents/discontent.rs`.

**인터페이스, 만드는 것:** `pub fn pace(figure: i32, rules: &RegionalRules) -> i64; // permille: least + (most - least) * figure / 1000`

- 모두 자유민이 되지는 않은 마을에서 "일자리"는 `pull`(Q-n)입니다. `emancipate`는 한 해의 비율에, `move_from`은 도망치는 비율에 곱합니다. 상환금은 지금처럼 풀려난 사람 수를 따릅니다.
- `free_share`가 1이 되면 다음 분기부터 R9와 R10에서 도시로 셉니다.

- [ ] **1단계: 실패하는 시험:** `the_pace_runs_from_half_to_double`(0이면 500, 333이면 999, 1_000이면 2_000), `a_squeezed_village_is_free_sooner`(한 해 10%에 수치 1_000이면 한 해 20포인트), `before_the_law_more_run_away`(1%는 2%, 계약을 깬 곳의 3%는 6%), `the_villages_figure_cuts_no_tax`, `a_free_village_counts_like_a_city`, `without_a_town_there_is_no_pull`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `agents_society`와 함께 통과합니다. **5단계:** 커밋 "Villages show their opinion by leaving bondage".

---

## F. 상인과 은행

### 과제 R13: 실제 출렁임에 따른 가격 위험 (MH1, MH3)

**파일:** 새로 만들기 `tests/price_risk.rs`. 고치기 `agents/discontent.rs`(`swing`), `agents/merchants/job_sales.rs`(`buy_cover`), `agents/merchants/job_trip.rs`, `agents/merchants/job_search.rs`, `agents/merchants/system.rs`.

**인터페이스, 만드는 것:** `pub fn week_swing(price: &[i32], prev: &[i32]) -> Fx; // mean of |change| / prev; pub fn fall_chance(swing: Fx, weeks: i32, factor: i64, most_permille: i64) -> Fx`

- `swing`은 매주, 그 나라에서 그 기본 상품을 거래하는 시장들의 평균까지 거리의 13분의 1만큼 갑니다. 10천분율에서 시작하며, 3주면 지금의 60이 됩니다. `merchants.hedge_chance_permille`는 없앱니다.
- `buy_cover`는 실은 물건들의 확률을 값어치로 가중해 씁니다. 나머지 판단은 그대로입니다.
- `took_a_request`에서 두 점수를 견주기 전에, 자유로운 짐의 이익에서 가격 위험을 뺍니다. `buy_cover`의 두려움이거나, 가격 보장을 팔고 그 값이 더 싸면 그 요금입니다. 의뢰에서는 아무것도 빼지 않습니다. 보상이 정해져 있기 때문입니다. 자유로운 짐끼리의 선택은 그대로입니다.

- [ ] **1단계: 실패하는 시험:** `the_chance_follows_the_swing`(10천분율 3주면 60, 40에 6주면 480, 50에 6주면 500), `a_wild_market_sells_cover_to_a_bold_merchant`, `a_calm_one_sells_none`, `a_cautious_merchant_takes_the_order_a_bold_one_the_free_load`(이익 1_000과 850, 두려움 240과 80, 조심성 한 점에 80, 가격 보장을 팔지 않음), `where_cover_is_sold_the_fee_is_the_risk`, `a_market_without_a_last_price_counts_for_nothing`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `systems_merchants`, `requests_merchants`, `private_banks_products`와 함께 통과합니다. **5단계:** 커밋 "Merchants read real price swings".

### 과제 R14: 돈은 은행에 둠 (MH2, MH4)

**파일:** 새로 만들기 `agents/merchants/coins_at_bank.rs`, `tests/merchant_vaults.rs`. 고치기 `agents/private_banks/deposits.rs`(색인, `is_full`, `change_claim`), `agents/private_banks/postal.rs`(상인을 위한 `is_there`), `agents/merchants/{job_trip,system}.rs`, 상단의 재산을 읽는 모든 곳(`agents/income_tax.rs`, `bank_npc.rs`, `credit/secured.rs`, `contract_system.rs`, `merchants/exits/`, `intermediation/partnership/*`, `intermediation/hiring/*`, `intermediation/relocation/forecast.rs`).

**인터페이스, 만드는 것:**

```rust
pub enum Leave { Vault(i64), Order(i64), Hand }
pub fn leave_before_trip(cash: i64, road: i64, laden: bool, branch_here: bool, branch_there: bool,
    risk: Fx, caution: i64, fee_permille: i64, loss_permille: i64) -> Leave;    // Q-p; take a struct if clippy asks
pub fn own_coins(world: &WorldState, merchant: usize) -> i64;                   // cash and vault
```

- `road`는 통행세, 유지비의 두 배, 그 여행 동안의 대출 상환입니다. 우편환은 `risk / 2 * loss * caution`이 수수료보다 클 때 이득입니다. 은행은 그 나라의 무역은행입니다.
- 한 주의 순서: 계산 전에, 지점에 선 상단마다 돈을 되찾습니다. `depart_with_owner`에서 `roll_encounter` 전에 돈이 현금에서 빠집니다. 계산이 끝난 뒤 예치와 우편환을 적습니다(Q-q). 우편환은 상단이 도착할 때까지 기다립니다.
- 스스로 정하는 행만 합니다. 플레이어의 행과, 고용되거나 소유된 행은 하지 않습니다.
- `CustodyTable`은 순서 있는 색인(맡긴 이, 은행)을 두고 불러올 때 다시 만듭니다. 금고는 맡긴 돈의 합과 같습니다. 상인이 맡긴 돈은 국가 신뢰도가 읽는 증거에 예금으로 적지 않습니다(MH4).
- 파산 재산은 지급하기 전에 맡긴 돈을 받습니다(`own_coins`). 망한 은행은 상인에게 플레이어처럼 지급합니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_laden_group_leaves_what_the_road_does_not_need()   // cash 5_000, road 400: 4_600 in the vault, robbers find 400
#[test] fn an_empty_one_sends_an_order_when_it_fears_the_road() // loss 300, fee 10: risk 30: caution 3 sends, 2 carries; risk 70: 1 sends
#[test] fn it_takes_all_back_at_any_branch_of_the_nation()
#[test] fn abroad_without_a_branch_or_with_an_overdue_loan_it_carries_its_coins()
#[test] fn the_vault_holds_what_all_may_claim()                 // player and 100 merchants at one bank; save and load
#[test] fn a_bankrupt_merchants_claim_joins_the_estate()        // Review focus 4
#[test] fn a_failed_bank_pays_merchants_like_the_player()
#[test] fn coins_in_the_vault_are_taxed_and_valued()
#[test] fn national_credibility_does_not_move()                 // same world, merchants with and without vaults
#[test] fn one_and_eight_workers_book_the_same()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `private_banks_wallet`, `private_banks_postal`, `merchant_exits`, `credibility_custody`와 함께 통과합니다. **5단계:** 커밋 "Merchants keep coins at the private bank".

---

## G. 보호되는 이름

### 과제 R15: 이름과 인장 (PN1-PN3, PN6, PN8)

**파일:** 새로 만들기 `agents/regional_guilds/names.rs`, `tests/protected_names.rs`. 고치기 `economy/markets/lots.rs`와 `lots/*`(표시, 견적의 순서), `agents/cargo.rs`, `agents/production/job/output.rs`(`emit`), `agents/production/job/purchase.rs`와 `agents/input_store.rs`(`InputLot.regional`), `agents/merchants/{job_trip,flow_job,flow_requests,job_facility}.rs`, `commands/travel.rs`, `agents/facilities/remote_sale.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct Name { pub region: i32, pub good: i32, pub guild: i32, pub since: i32, pub weak_years: i32, pub lost: i32 } // -1: held
pub struct LotMark { pub name: u16, pub maker: i32 }                     // name: row in GuildBooks.names, never removed
pub fn may_be_named(db: &GameDatabase, statics: &NodeSpecialties, nodes: &NodeTable, region: i32, base: i32) -> bool; // PN1 points 1 and 3, Q-s
pub fn seals(units: i64, regional: &[(i64, i64)]) -> i64; // (regional, used) per ingredient; units x the least share, rounded down
pub(crate) fn review_names(ctx: &mut SimContext);                        // yearly, with the national review
```

- 한 해의 수출: `merchant_freight`와 `venture_freight`의 닫힌 네 분기에서, 그 지역의 시장을 떠나 지역 밖 시장에 닿은 양이며 상등품과 최상품만 셉니다(장부는 등급까지 적습니다). 시설 자신의 짐이 그 장부에 없으면 더합니다. 상등품과 최상품만 센 `made`의 200천분율이면 이름을 얻습니다. 많이 내보낸 것이 먼저, 그다음 낮은 상품 번호이고, 한 지역이 한때에 갖는 이름은 둘까지입니다. 길드가 자기 나라의 국고에 특허료를 내며, 돈이 없으면 그 해에는 이름이 없습니다. 두 해 이어 기준의 절반에 못 미치면 잃습니다. 다시 얻으면 새 행입니다.
- `may_be_named`는 분류가 사치재나 준사치재이고, `capital`과 `treasure` 태그가 없고(주화 금속에는 `treasure`가 붙어 있습니다), Q-s에 맞는지를 봅니다.
- `emit`은 길드 조합원의 물건 가운데 `seals_from` 이상인 것에, 산출 줄마다 많아야 `seals(..)`개까지 표시를 붙입니다. 나머지는 표시 없이 나갑니다. 재료 창고에서 `regional`이 다른 묶음은 합치지 않고, 쓰는 순서는 지금과 같습니다. 표시는 수레, 화물칸, 진열대, 흐름을 거치며 물건과 함께 갑니다. 묶음을 나누면 두 쪽 모두 표시를 갖고, 표시가 다른 묶음은 합치지 않습니다.
- `quote`는 표시 없는 것을 먼저, 그다음 표시 있는 것을 저마다 순번대로 냅니다. 잃은 이름의 표시는 없는 것으로 봅니다.
- 표시 있는 물건이 지역을 떠날 때 나르는 이가 생산자에게, 그것을 산 진열 가격의 `name.maker_permille`를 냅니다. 생산자가 없어졌으면 길드에 냅니다. 생산자 자신과 주문으로 가는 물건은 더 내지 않습니다.
- 엔진은 지역과 상품을 보여 주고, 말은 클라이언트가 만듭니다(PN8).

- [ ] **1단계: 실패하는 시험:** `only_luxuries_of_the_region_may_be_named`(지역 재료로 만든 에일, 가구, 비단은 됨. 빵, 벽돌, 주화 금속, 은그릇은 안 됨. 통을 만들 나무가 나지 않는 곳의 에일도 안 됨), `a_quarter_of_foreign_malt_costs_a_quarter_of_the_seals`(100개에 맥아 100 중 75가 지역산이면 75. 재료 하나가 0이면 0. 재료가 없는 원재료 특산물은 100), `a_dealer_proves_no_origin`, `a_guild_earns_a_name_by_its_exports`(상등품과 최상품 1_000개 가운데 199개면 아니고 200개면 얻음. 중등품 수출은 어디에도 세지 않음), `two_names_a_region_the_larger_exports_first`, `the_fee_goes_to_the_treasury_and_a_poor_guild_waits`, `two_weak_years_end_it_one_does_not`, `only_good_enough_units_are_sealed`, `the_mark_survives_cart_hold_shelf_split_and_save`, `ordinary_buyers_take_unmarked_units_first`, `the_maker_gets_its_part_when_goods_leave`(50에 10개면 50골드. 중간 상인을 거쳐도 같음), `a_lost_name_turns_goods_into_ordinary_ones`(검토 초점 5), `one_and_eight_workers_mark_the_same`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `owned_lots`, `receipt_tags`, `flow_capacity`와 함께 통과합니다. **5단계:** 커밋 "Guilds earn names and seal their goods".

### 과제 R16: 수요와 프리미엄 (PN4, PN5, PN7)

**파일:** 새로 만들기 `economy/name_demand.rs`, `tests/name_demand.rs`. 고치기 `agents/purses_systems.rs`(`settle_spending` 다음), `economy/house_demand.rs`(N2), `views/settlement.rs`.

**인터페이스, 만드는 것:** `pub fn premium(highest: i64, stock: i64, weekly_wish: i64, cover_weeks: i64) -> i64; // permille, 0..=highest; pub(crate) fn buy_names(ctx: &mut SimContext);`

- 이름의 지역 밖에서, 진열된 이름마다: 원하는 양은 그 기본 상품의 보통 주간 수요의 `name.want_permille`이고, 돈은 지갑의 `cash - desired`이며, 싼 이름이 먼저입니다. 값은 진열 가격이고, 프리미엄은 같은 지급에서 묶음의 주인에게 갑니다. 한 상품에 이름이 여럿이면 원하는 양 하나를 나눕니다.
- 귀족 가문은 같은 등급이면 표시 있는 것을 먼저 사고 프리미엄을 냅니다.
- 시장 화면 값에 이름, 재고, 프리미엄을 담습니다.

- [ ] **1단계: 실패하는 시험:** `the_premium_falls_with_the_stock`(300, 20, 20, 4면 225. 재고 80이면 0, 200이면 0, 수요 0이면 0), `households_buy_a_name_from_what_is_left`(현금 1_200, desired 1_000이면 많아야 200), `it_comes_on_top_of_the_ordinary_wish`, `not_in_its_own_region`, `two_named_ales_share_one_wish`, `a_house_prefers_the_name`, `coins_are_conserved_over_a_quarter`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현합니다. **4단계:** `houses_consume`과 함께 통과합니다. **5단계:** 커밋 "A name is worth a premium".

---

## H. 세계 전체

### 과제 R17: 모든 규칙을 함께, 그리고 문서 (V3)

**[Lead 12-30]** 참가자 성향 계획의 과제 14를 이 과제와 함께, 묶음 G 다음에 한 묶음으로 짓는다. 두 과제가 똑같이 적은 세 가지 확인은 두 계획의 규칙을 모두 켠 세계에서 한 번만 쓰고, 어느 쪽의 시험도 빼지 않는다.

**파일:** 새로 만들기 `tests/regional_world.rs`. 고치기 `views.rs`, `views/{settlement,dispositions}.rs`, `Docs/GDD/03_Decisions.md`, 설계서 9절에 적힌 문서들, 결정 기록.

- 이제 보여 줄 값에 V3에 적힌 것이 모두 담깁니다. 길드는 지역, 업종, 조합원, 열린 주문과 채운 주문, 이름까지. 마을은 속도까지입니다.

- [ ] **1단계: 시험:**

```rust
#[test] fn a_year_with_all_rules_conserves_every_coin()     // sample map, 52 weeks, assert_conserved each week
#[test] fn one_and_eight_workers_give_the_same_world()      // 26 weeks, equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()        // at weeks 6, 13 and 51
#[test] fn every_entry_pays_more_than_every_price_around_it()  // each week, every entry with nothing taken
#[test] fn every_account_holds_reward_times_units()         // each week
#[test] fn the_views_show_all_that_v3_lists_and_no_hidden_type()
```

- [ ] **2단계:** 실행이 통과합니다. 실패하면 그 규칙을 맡은 과제에서 고칩니다. 시험 하나가 1분을 넘으면 주 수를 줄이고 보고서에 적습니다.
- [ ] **3단계:** 작업 공간 전체에 묶음 관문을 돌립니다. 전체 지도에서 한 주에 걸리는 시간을 `probe`로 앞뒤 한 번씩 봅니다. 10분의 1 넘게 느려졌으면 시간을 먹는 단계와 함께 보고합니다.
- [ ] **4단계:** 리드가 DEC 번호를 적습니다. 9절의 문서를 지은 규칙에 맞게 고칩니다. 기록 한 건에 규칙, 자리표시 값, 이 계획의 Q-a~Q-t를 적습니다.
- [ ] **5단계:** 커밋 "Regional guilds: whole-world checks and texts".

## 밸런싱에 넘기는 것

이 계획에 들어 있지 않으며, 긴 실행은 먼저 사용자의 말이 있어야 합니다. 지켜볼 선은 설계서 10절에 있습니다. 이 계획이 더하는 것: 업종이 없는 지역이 몇 곳인지, 회비를 걷고 쌓인 돈을 돌려준 뒤에도 길드에 어음을 받아 주고 특허료를 낼 돈이 남는지, 조합원의 생산품을 보상 값에 바로 넘기는 규칙(R6)이 보통 진열대를 오래 비우는지.

**알고도 그대로 두는 것.** 최소 보상은 도로 하나 거리까지만 읽습니다. 도로 둘 떨어진 시장이 더 줄 수도 있습니다. 이웃이 그 상품을 거래하지 않는 곳은 자기 값보다 10% 높은 보통의 보상을 내고, 자기 시장에도 없으면 글을 올릴 수 없습니다.

## 규칙마다 짓는 곳

| 규칙 | 과제 | 규칙 | 과제 |
|---|---|---|---|
| CG1, CG2 | R1 | DC1, DC2, DC7 | R9 |
| CG3 | R1, R4, R6, R15 | DC3-DC5, DC8 | R10 |
| CG4 | R3 | DC6 | R11 |
| CG5 | R7 | VF1-VF3 | R12 |
| CG6 | R8, 인장은 R15 | MH1, MH3 | R13 |
| MG1, MG4 | R1 | MH2, MH4 | R14 |
| MG2 | R2 | PN1-PN3, PN6, PN8 | R15 |
| MG3 | 성향 계획의 과제 12 | PN4, PN5, PN7 | R16 |
| RB1, RB2 | R4 | V3 | R4, R8, R9, R16, R17 |
| RB3, RB4 | R5 | | |
| RB5, RB9 | R3 | | |
| RB6-RB8 | R6 | | |
