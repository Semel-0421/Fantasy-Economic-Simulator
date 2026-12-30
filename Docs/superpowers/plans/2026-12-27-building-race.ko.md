> **밸런스 패치 단계 직전에 짓고, 그 전에는 짓지 않습니다(사용자, 2026-12-27).** 그때까지는 문서일 뿐입니다. 이 계획은 2026-12-27에 사용자가 확정했습니다.

# 건축 경쟁, 그리고 돌을 사서 쓰는 공사: 구현 계획

> **작업 에이전트에게:** 필수 하위 스킬: superpowers:subagent-driven-development 또는 superpowers:executing-plans로 이 계획을 과제별로 구현합니다. 단계는 체크박스(`- [ ]`)로 추적합니다. 역할, 리뷰, 관문은 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 따릅니다.

**목표:** 모든 공공 공사가 매주 시장에서 자재를 사고 일손을 쓰며, 영주는 성향에 따라 신전, 성벽, 검문소, 별장, 성을 짓습니다.

**구조:** 진행 중인 공사는 작은 현장 기록을 가집니다. 들어온 자재와 끝낸 일의 주 수입니다. 생산 단계의 시스템 하나가 모든 현장의 구매, 의뢰, 지급, 진척을 맡습니다. 다섯 건물은 지금 있는 공사의 새 종류이므로 타일, 보유자, 단계, 상태가 이미 있습니다. 건물이 하는 일은 단계들의 상태를 더한 값을 받는 작은 순수 함수이고, 불만, 세금, 관문, 위엄을 계산하는 바로 그 한 곳에서 읽습니다. 돈은 `transfer`로만 움직입니다.

**기술:** Rust, `engine/`(키와 건물 표는 fes-data, 규칙은 fes-sim). 새 의존성은 없습니다.

**설계서:** `Docs/superpowers/specs/2026-12-27-building-race-design.md`(2026-12-27 승인). BM2 같은 규칙 이름은 설계서의 이름입니다. 규칙은 설계서에 있고, 이 계획에는 파일, 이름, 설계서가 비워 둔 값, 시험이 있습니다. 둘 다 읽으십시오.

영어 원본: `2026-12-27-building-race.md`. 코드 블록은 원본과 같습니다.

## 전체 제약

- 이 계획의 일부보다 먼저 하는 계획이 셋 있습니다. `2026-12-27-participant-dispositions.md`("성향 계획"), `2026-12-27-regional-guilds-opinion-hedge.md`("길드 계획"), `2026-12-27-splendour-and-voice.md`("위엄 계획")입니다. 어느 부분인지는 묶음 표에 있습니다.
- 성향 계획의 전체 제약이 여기에도 적용됩니다. 첫 과제 전에 이름을 모두 찾아보고, 자리표시 값은 두 `config.csv`에 두고, 대응은 저장된 값만 읽고, 고정소수점과 순서 있는 맵만 쓰고, 돈을 만들거나 없애지 않고, 플레이어의 행에는 유형이 없고, `engine/clippy.toml`의 한도를 지키고, 실패하는 시험에서 시작하고, 시험은 짧게, 과제마다 커밋 하나, 묶음마다 풀 리퀘스트 하나입니다.
- 아래 이름은 2026-12-27에 `6dbac7c4`에서 읽었습니다.
- 키와 값은 모두 설계서 8.9절에 있습니다. 키는 `fes-data/src/config/buildings.rs`의 `config.buildings: BuildingRules`가 되며 키마다 `i64` 하나입니다. 거절하는 값: 1보다 작은 주 수, 1보다 작은 `building.royal_scale`, 1000보다 작은 `site.price_cap_permille`, 0~1000을 벗어난 다른 `_permille`.
- 통화 증가, 기준금리, 주조, 화폐 가치 절하, 국채 한도, 상환 순서는 건물을 절대 읽지 않습니다(D10).
- `world.works`는 이 단계 전체에서 한 번만 버전 1에서 2로 올라갑니다. 새 구역은 이 계획이 합쳐질 때까지 버전 1을 유지합니다.
- 만신전 모드(8.10)는 짓지 않으며, 그것을 위한 칸이나 스위치도 만들지 않습니다. 신전이 하는 일은 모두 `agents/buildings/temple.rs`에 둡니다.

**관문**은 성향 계획과 같습니다. 과제 자신의 실행은 `engine/`에서 `cargo nextest run -p fes-sim --all-features <name>`이며 이름은 시험 파일의 이름입니다. 지금 있는 시험이 옛 규칙을 말하면 그 규칙을 바꾸는 과제에서 고치고 보고서에 이름을 적습니다.

## 묶음

| 묶음 | 과제 | 설계서 | 먼저 필요한 것 |
|---|---|---|---|
| A 현장 | K1, K2 | BM1-BM4 | 성향 계획 1-8. **그 계획의 과제 9와 10보다 먼저** |
| B 현장의 의뢰 | K3 | BM2, RB3, RB5 | A. 길드 계획 R3-R6 |
| C 쓸모 있는 건물 | K4-K7 | BK1-BK4, BM5, BM6, BC1, BC5 | B. 성향 계획 9, 10. 길드 계획 R9-R12. 위엄 계획 S1-S3 |
| D 보여 주는 건물 | K8, K9 | BK5, BK6, BC2, BC3 | C. 위엄 계획 S4 |
| E 화면용 자료 | K10 | 8.7 | D |
| F 세계 전체와 문서 | K11 | 9, 10 | 지은 것 전부 |

A는 혼자 설 수 있습니다. 새로 짓는 것은 없지만 돌에 손님이 생깁니다. 일찍 넣는 까닭은 영주의 도로와 농지를 한 번만 쓰기 위해서입니다. B는 현장을 먼 곳의 손님으로 만듭니다. D 없이 C만 있으면 신전과 성벽과 검문소의 세계이고, 그대로 두어도 됩니다. 이 단계의 전체 순서는 성향 1-8, **A**, 성향 9-11, 길드 A, 성향 12-14, 길드 계획의 나머지, **B**, 위엄 계획, **C부터 F까지**입니다.

## 새 파일과 함께 쓰는 상태

| 파일 | 담는 것 |
|---|---|
| 두 데이터 묶음의 `buildings.csv`, `fes-data/src/buildings.rs` | 종류마다 값, 주, 단계, 가중치, 명세 |
| `fes-data/src/config/buildings.rs` | 8.9절의 나머지 키 |
| `fes-sim/src/world/works/site.rs` | `Site`, `Bill`과 그 계산 |
| `fes-sim/src/agents/sites.rs`, `sites/orders.rs` | 매주 도는 시스템, 의뢰 |
| `fes-sim/src/agents/buildings.rs` | 구역 `agents.buildings`, 세기, 종류마다 설 수 있는 곳, 유지비 |
| `fes-sim/src/agents/buildings/{temple,wall,checkpoint,show}.rs` | 종류마다 하는 일 |
| `fes-sim/src/agents/local_rule/lists.rs` | BC1과 BC2의 목록 |
| `fes-sim/src/views/buildings.rs` | 건물, 현장, 구휼함, 가문이 다음에 지을 것 |

| 구조체 | 열 | 번호의 뜻 | 과제 |
|---|---|---|---|
| `Work` | `site: Option<Site>` | - | K2 |
| `BuildingState` | `wages_week: Vec<i64>` | 노드 | K2 |
| | `chest`, `chest_given`, `chest_paid: Vec<i64>`(뒤의 둘은 한 해 합계) | 가계 계정 노드 | K5 |
| | `untolled_year`, `untolled_last: BTreeMap<u32, i64>` | 타일 | K6 |
| | `state_tax_year`, `state_tax_last: Vec<i64>` | 노드 | K7 |
| `Request` | `poster: Poster::Site(i32)`; `chest_part: i64` | - | K3; K5 |

## 이 계획에서 정한 것

설계서가 구현자에게 남겼거나 코드를 읽다가 나온 것입니다.

| # | 사항 | 결정 |
|---|---|---|
| K-a | 현장이 움직이는 때 | 시스템 `agents.sites`, 생산 단계, `LATE - 1`. 생산 다음이고 `RequestSystem` 앞입니다. 수확은 진열대에 올라왔고 가격은 아직 정해지지 않았으며, 현장이 남긴 매수 희망은 같은 주에 읽힙니다 |
| K-b | 얼마나 나아가는가 | 일의 한 주 단위로만 나아갑니다. 그 주의 자재가 와 있고 임금을 전부 냈을 때 한 주가 끝납니다. 아니면 산 것은 그대로 두고 그 주를 다시 해 봅니다. 그래서 돌이 절반이면 많아야 절반까지이고, 정한 주 수보다 빨리 끝나는 현장은 없습니다. 쉬었다가 다시 시작하면 밀린 만큼이 아니라 한 주 몫만 원합니다 |
| K-c | 어디서 사는가 | 그곳의 작업장과 똑같이 삽니다(`input_sources`). 자기 시장, 그다음 그 위의 시장이고 운송비를 냅니다. 지금 마을은 목재를 다루지 않으므로 자기 시장만으로는 어떤 마을도 지을 수 없습니다. 등급은 가리지 않고, 운송비를 넣어 싼 것부터 삽니다. 값과 운송비를 합쳐 상한 아래여야 합니다. 상한을 넘으면 사지도, 매수 희망을 남기지도 않습니다 |
| K-d | 무엇을 의뢰하는가 | 이 범위에 없는 것만. 앞으로 네 주 일할 몫에서 이미 의뢰한 것을 뺍니다. 보상은 RB5를 따릅니다. **가장 낮은 보상이 상한을 넘으면 의뢰하지 않고** 값이 내리기를 기다립니다. 상한은 어떤 지급 방법에나 적용됩니다 |
| K-e | 지급의 종류 | 현장의 임금은 `Construction`, 자재는 새 종류 `SiteGoods`입니다. 파는 쪽에는 매출이고 국내총생산에 따로 줄을 두지 않습니다. 이 게임은 총생산을 산출로 세는데 돌은 이미 석공소의 산출에 들어 있습니다. `Construction`에 넣으면 두 번 셉니다. 짓는 쪽의 장부에서는 두 종류 모두 소비가 아니라 투자입니다. 이 종류는 가문의 돌과 비단을 가르기도 합니다(성향 계획 P-m) |
| K-f | 국가의 돈 | 국고에서 매주 나갑니다. `raw_state_excess`가 열린 현장에 아직 들어갈 돈을 뺍니다. 그래서 그 값을 읽는 곳은 모두, 값을 한꺼번에 낸 지금과 같은 숫자를 봅니다 |
| K-g | 플레이어의 돈 | 명령은 열린 현장들에 아직 들어갈 돈에 더해 값 전체를 가지고 있을 것을 요구합니다. 그다음 도로 유지비처럼 예금이나 현금에서 매주 냅니다. 다른 데 써 버리면 현장이 쉽니다 |
| K-h | 가문의 돈 | 남겨 둘 돈을 넘는 금액입니다. `set_aside`는 낸 만큼 줄고, 의뢰에서 돌아온 만큼 늘어납니다 |
| K-i | 일손 | 그곳 현장과 건물의 한 주 임금을 그곳의 1인당 소득으로 나눈 수입니다. 그 돈으로 사는 사람의 수와 같습니다. 쉬는 현장에는 없습니다 |
| K-j | 자재가 올 데가 없는 곳 | 명세의 상품 가운데 하나라도 닿을 수 있는 시장이 없으면 그 종류는 후보가 아닙니다. 그러지 않으면 돈이 한 해 동안 헛되이 묶입니다 |
| K-k | 타일에 도로가 없는 데이터 묶음 | `Work`가 없으니 현장도 없습니다. 지금처럼 한꺼번에 냅니다 |
| K-l | 명세 | 자재 절반 가운데 몫, 천분율. 신전은 다듬은 돌 500, 벽돌 300, 목재 200. 성벽은 800, 목재 200. 검문소는 벽돌 600, 목재 400. 별장은 벽돌 500, 목재 300, 가구 200. 성은 다듬은 돌 600, 목재 250, 가구 150. 농지와 광산은 목재 600, 수공구 400. 항구는 다듬은 돌 700, 목재 300. 도로, 포장, 간선 도로는 다듬은 돌 1000. 개수는 가장 가까운 정수로 반올림하고 적어도 1 |
| K-m | `world.works`의 버전은 하나 | **8.8절을 바로잡습니다.** 그 절은 버전 3이라고 했습니다. 현장이 먼저 들어가므로 버전 2가 현장, 가문 보유자, 다섯 종류를 모두 담습니다. 버전 1의 열린 공사는 값을 이미 다 냈으므로 현장 없이 자기 주에 끝납니다 |
| K-n | 나중 단계부터 무너짐 | 가장 오래된 단계의 유지비부터 냅니다. 아무것도 못 내면 모두 함께 떨어져 4년쯤이면 사라집니다. **더한 것:** 유지비를 낸 주에는 못 낸 주에 잃은 만큼(천분율 5) 되돌아옵니다. 그러지 않으면 한 해 돈이 모자랐던 가문의 신전은 영영 망가진 채로 남습니다 |
| K-o | 상태와 효과 | 신전, 성벽, 위엄은 완공된 단계들의 상태를 더한 값을 읽습니다. 그래서 절반 남은 성벽은 절반만큼 지킵니다. 검문소는 서 있는 동안 지켜봅니다 |
| K-p | 누구의 구휼함인가 | 가계 계정마다 하나입니다. 지갑 하나를 함께 쓰는 마을들은 구휼함도 함께 쓰고, 신전의 단계는 합쳐서 셋까지 셉니다 |
| K-q | 구휼함이 있을 때 가난한 이의 몫 | `necessity_budget_factor`가 구휼함의 돈을 네 번째 인자로 받습니다. 읽는 곳 셋이 같은 함수를 부르므로 어긋나지 않습니다. 돈은 그 주의 구매를 치를 때 한 번만, 자기 돈과 자선으로 못 낸 만큼만 움직입니다 |
| K-r | 검문소를 피해 가기 | 열린 길을 찾을 때 지켜보는 타일로 영토에 들어가지 않는 길을 한 번 더 찾고, `road.entry_detour_permille`(250) 넘게 길지 않으면 그 길로 갑니다. 아니면 원래 길로 가며 냅니다. 지켜보는 타일을 만나는 길에만 합니다 |
| K-s | 통행세 없이 지나간 화물 | 들어온 타일마다, 냈어야 할 통행세의 금액으로, 열린 길로 떠날 때마다 셉니다. 실제로 지나간 타일에만 행이 있습니다 |
| K-t | 징수형의 차례 | 그 가문의 공사에서 읽습니다. 마지막으로 완공한 것이 돈이 되는 것이면 다음은 보여 주는 것입니다. 새 상태는 없습니다. 처음은 돈이 되는 것입니다 |
| K-u | 본전 | `값 / (이득 - 유지비)`를 햇수로 세어 많아야 8(`lord.payback_years`). 성향 계획 P-h의 방식이며 모든 종류에 똑같이 씁니다. 성벽의 이득은 지난해 세금에서 BK3의 식으로 계산합니다 |
| K-v | 과시보다 국가를 돕기 먼저 | 한 해의 단계에서 가문은 도움(G14)을 먼저 줍니다. 별장이나 성의 몫은 남은 돈에서 뗍니다 |

## 검토에서 볼 것

설계서에는 드러나 있지 않지만 플레이어를 가장 아프게 할 입력입니다. 저마다 적힌 과제에 시험이 있습니다.

1. 플레이어가 도로 하나 값으로 둘을 명령하거나, 명령한 도로의 돈을 써 버립니다: 둘째는 거절되고, 첫째는 쉬었다가 다시 나아가며, 어떤 돈도 두 번 세지 않습니다(K2).
2. 현장이 공사를 그만두었거나 돌을 다른 데서 구한 뒤에 의뢰받은 돌을 실은 수레가 도착합니다: 아무도 돈을 잃지 않고 실은 물건은 운반한 쪽이 그대로 가집니다(K3).
3. 불만이 0이거나, 세금이 0이거나, 그곳에 사람이 없거나, 부자가 없는 곳에 신전이 섭니다: 0으로 나누지 않고 음수 기부가 없습니다(K4, K5).
4. 상단이 길을 가는 중이거나 플레이어가 지켜보는 타일에 서 있을 때 검문소가 완공됩니다: 통행세를 두 번 내지 않고, 이미 지나온 경계의 통행세도 내지 않습니다(K6).
5. 게시판에 의뢰가 있고 상인이 오는 중인 현장을 도중에 저장하고 불러옵니다(K3, K11).

---

## A. 현장

### 과제 K1: 명세 (BM1)

**파일:** 새로 만듦 두 `buildings.csv`, `fes-data/src/buildings.rs`, `fes-data/src/config/buildings.rs`, `world/works/site.rs`, `fes-data/tests/buildings.rs`, `tests/site_bill.rs`. 고침 `fes-data/src/database.rs`(`db.buildings`, `harvest.csv` 다음에 읽음), `fes-data/tests/{catalogue,database}.rs`의 파일 목록, 두 `config.csv`.

**인터페이스, 만드는 것:**

```rust
pub struct BuildingDef { pub key: String, pub price: i64, pub weeks: i32, pub levels: i32, pub weight_permille: i64,
    pub bill: Vec<(i32, i64)> }                                       // base good, permille of the material half
impl Buildings { pub fn get(&self, key: &str) -> &BuildingDef; }
pub struct Bill { pub goods: Vec<(i32, i32)>, pub price: i64, pub wages: i64, pub weeks: i32 }  // base good, units
pub struct Site { pub id: i32, pub steps: i32, pub got: Vec<i32>, pub idle: i32 }               // `got` in the order of the bill
pub fn bill_of(db: &GameDatabase, def: &BuildingDef, price: i64, weeks: i32) -> Bill;
impl Bill {
    pub fn needed(&self, i: usize, steps: i32) -> i32;                // units x steps / weeks, rounded up
    pub fn wage(&self, step: i32) -> i64;                             // the parts add up to `wages`
    pub fn promised(&self, site: &Site) -> i64;                       // price x (weeks - steps) / weeks
    pub fn can_step(&self, site: &Site) -> bool;                      // material for steps + 1 is there
}
```

- 열은 `key,price,weeks,levels,weight,bill`이고 명세는 `cut_stone:500|brick:300|lumber:200`처럼 적습니다. 행은 BK1과 BM1의 열한 종류입니다. 지금 있는 여섯 종류는 값과 주가 비어 있고 지금의 키를 씁니다. `levels` 0은 한도 없음입니다.
- 거절하는 것: 합이 1000이 아닌 몫, 모르는 상품, 두 번 나온 상품, 빠진 종류, 새 종류인데 1보다 작은 값.
- 개수는 중등품의 기준가로 셉니다. 도로는 모든 타일을 합쳐서 셉니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_bill_of_a_temple()      // 500_000 in 16 weeks: 96, 38, 28 and wages 250_000
#[test] fn the_other_bills()           // wall 246, 44; checkpoint 9, 7; villa 38, 25, 2; castle 138, 42, 3; farmland 83, 8; mine 133, 13; harbour 269, 83
#[test] fn three_tiles_of_paving()     // 15_000: 6 cut stone, wages 7_500
#[test] fn a_step_never_outruns_its_stone() {
    // temple: needed(0, 1) == 6, needed(0, 8) == 48, needed(0, 16) == 96; 47 stones: can_step from 7 to 8 is false
}
#[test] fn the_wages_add_up()          // 250_001 over 16 weeks: the sum of all steps is 250_001
#[test] fn promised_falls_to_nothing() // 500_000; after 4 of 16 steps 375_000; at the end 0
#[test] fn bad_rows_are_refused()      // each line of "Refused" above
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** fes-data의 `catalogue`, `database`와 함께 통과. **5단계:** 커밋 "Every work has a bill of materials".

### 과제 K2: 현장의 한 주 (BM2-BM4)

**파일:** 새로 만듦 `agents/sites.rs`, `agents/buildings.rs`(`wages_week`가 있는 구역), `tests/site_week.rs`. 고침 `world/works.rs`(`Work.site`), `world/works/save.rs`(버전 2, K-m), `agents/state_projects.rs`와 `on_tiles.rs`(`start_next`, `finish`, `begin_work`), `agents/road_works.rs`, `commands/places.rs`(`BuildRoad`), `agents/roads.rs`(`finish_player_works`), `agents/money_ledger.rs`, `agents/migration_system.rs`, `agents/module.rs`. `SiteGoods` 때문에 고침: `stats/{journal,save,cash_tables,aggregate,disclosure}.rs`, `stats/macro_accounts/lines.rs`, `economy/{fiscal,settlement}.rs`.

**인터페이스, 만드는 것:**

```rust
pub const ORDER: i32 = sim_order::LATE - 1;                                              // SimPhase::Production
pub fn bill(db: &GameDatabase, work: &Work) -> Bill;                                     // price and weeks by kind, tiles and holder
pub(crate) fn open_site(world: &mut WorldState, work: Work);                             // lowest free id, then `TileWorks::begin`
pub fn is_ready(db: &GameDatabase, work: &Work, turn: i32) -> bool;                      // turn >= finished_by, and all steps done or no site
pub fn purse_left(world: &WorldState, s: &Services, work: &Work) -> i64;                 // K-f, K-g; Task 9 adds the house (K-h)
pub fn promised(world: &WorldState, db: &GameDatabase, holder: WorkHolder) -> i64;       // sum over its open sites
pub fn can_supply(world: &WorldState, s: &Services, place: i32, kind: WorkKind) -> bool; // K-j
pub fn hands(world: &WorldState, node: i32) -> i64;                                      // K-i
pub struct WorkGivenUp { pub kind: u8, pub from: i32, pub turn: i32 }                    // event
```

- 현장은 `Work.from`에서 사고 일손을 씁니다. 현장의 순서: 쓸모 있는 종류가 보여 주는 종류보다 먼저(BB1), 그다음 번호가 낮은 노드, 그다음 번호가 낮은 현장. 상품은 명세의 순서대로입니다.
- 구매: `quote_open_where`, `consume_owned`, 그리고 `settle_metal_purchase` 옆에 두는 `settle_site_purchase`. 운송비는 `pay_haul`이 내는 방식대로 냅니다. 사고 나서도 다음 한 주 일에 모자란 만큼을 닿을 수 있는 첫 칸의 `input_bid`에 더하고, `production/job.rs`처럼 범위를 막습니다.
- `idle`은 자재도 일도 하나도 없던 주를 셉니다. `site.idle_weeks`에 이르면 공사를 그만두고 이벤트를 냅니다.
- 현장이 열려 있는 동안 `finished_by`는 가장 이른 주이고, 끝나면 실제 주가 됩니다. 국가와 도로 관리는 `is_ready`가 참이 되면 지금처럼 공사를 끝냅니다. 현장을 그만둔 사업은 목록에서 빠집니다. `projects_fit`은 여전히 성립합니다.
- 국가가 시작하려면 갖춰야 할 것은 그대로입니다: 값 전체(`spendable`).

- [ ] **1단계: 실패하는 시험**, `common::on_tiles::build` 위에서:

```rust
#[test] fn a_harbour_buys_its_part_and_pays_its_hands()  // week 1: 17 cut stone, 6 lumber, wages 31_250
#[test] fn no_stone_no_wages_no_step()                   // coins only for what was bought; idle stays 0 while lumber comes, then counts
#[test] fn over_the_cap_it_neither_buys_nor_bids()       // cut stone 1_950 with haul: bought; 1_951: not, input_bid unchanged
#[test] fn what_the_reach_lacks_is_a_bid()               // 10 of 17: the bid of the cell rises by 7
#[test] fn a_village_fetches_lumber_from_its_city()      // haul goes to the households of the village
#[test] fn it_is_never_ready_before_its_weeks()          // all goods in plenty: week 16; one week without coins: 17
#[test] fn after_a_rest_it_asks_for_one_part()           // 10 weeks without coins, then 17 stones, not 170
#[test] fn after_a_year_without_progress_it_is_given_up() // idle 52: gone, event, the project too, nothing more promised
#[test] fn the_treasury_looks_as_before()                // raw_state_excess after the start == reserve - target - price
#[test] fn the_player_cannot_promise_a_coin_twice()      // Review focus 1: coins for one road, two orders: the second refused; coins spent: rests, later goes on
#[test] fn hands_have_a_job()                            // wages 31_250, income per head 125: 250 more jobs; at rest 0
#[test] fn stone_stands_once_in_the_product()            // product with and without the site differs by the wages, not by the stone
#[test] fn an_open_work_of_version_1_ends_in_its_week()
#[test] fn coins_are_conserved_every_week()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `tile_works`, `state_projects`, `roads::tile_tests`, `fiscal_state`, `player_commands`와 함께 통과. **5단계:** 커밋 "Works buy material and hire week by week".

---

## B. 현장의 의뢰

### 과제 K3: 현장이 의뢰한다 (BM2)

**파일:** 새로 만듦 `agents/sites/orders.rs`, `tests/site_orders.rs`. 고침 `agents/requests/{mod,settle}.rs`, `agents/sites.rs`, `stats/{account,aggregate}.rs`(`poster_for_request_id`를 읽는 곳), `views.rs`(`RequestView`).

**인터페이스, 만드는 것:**

```rust
// Poster gains Site(i32), by site id; request_id = (id * 3 + kind) * ID_GOODS + good
pub fn wanted_on_order(bill: &Bill, site: &Site, i: usize, outstanding: i64) -> i64;  // needed(steps + 4) - got - outstanding, at least 0
pub(crate) fn order_missing(ctx: &mut SimContext, at: usize);
pub(crate) fn withdraw(world: &mut WorldState, site: i32);    // at the end of a site; coins back to the builder
```

- 상품마다 의뢰 하나, 등급은 가장 낮은 것, `open_entry`로 올리고 `purse_left`에서 냅니다. 기한은 마을 의뢰와 같습니다. [Lead 12-30] 등급은 제조법이 만드는 가장 낮은 등급이며, 마을 의뢰와 같은 함수로 정합니다. 보상은 마을 의뢰처럼 매주 오르되 상한을 넘지 않습니다.
- 배달된 것은 시장이 아니라 `got`으로 갑니다. 현장은 시장에서 `units - got - reserved`만 사고, 의뢰에서 아직 맡은 이가 없는 부분은 아직 모자란 만큼으로 줄어듭니다. 그래서 두 번 들어오는 것이 없습니다.
- 마을이 같은 상품을 의뢰했으면 그것은 따로 있는 수요입니다. 저마다 자기가 모자란 것에서 자기 의뢰를 뺍니다.
- 현장이 맡긴 돈은 짓는 쪽의 부문에 섭니다.

- [ ] **1단계: 실패하는 시험:** `it_orders_four_weeks_of_what_is_missing`(0단계의 신전, 닿는 곳에 돌이 없음: 24), `the_reward_is_above_the_prices_around`, `no_order_when_the_least_reward_is_over_the_cap`(주변에서 가장 비싼 시세 1_780에 10분의 1을 더하면 1_958: 의뢰 없음), `a_delivery_goes_to_the_site`, `never_more_than_the_bill`(의뢰를 맡은 뒤 시장이 채워짐: 두 번 사는 것이 없음), `a_given_up_site_gets_its_coins_back`, `a_late_cart_keeps_its_stone`(검토에서 볼 것 2), `the_player_can_supply_a_site`, `a_place_and_a_site_order_the_same_good`, `save_with_an_order_and_a_cart_on_the_way`(검토에서 볼 것 5), `ids_of_three_posters_never_meet`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `requests_post`, `requests_town`, `requests_player`, `one_board`, `coin_conservation`과 함께 통과. **5단계:** 커밋 "A site orders what the market lacks".

---

## C. 쓸모 있는 건물

### 과제 K4: 종류, 유지비, 신전과 성벽 (BK1-BK3, BM5, BM6)

**파일:** 새로 만듦 `agents/buildings/{temple,wall}.rs`, `tests/buildings.rs`. 고침 `world/works.rs`, `agents/buildings.rs`, `agents/roads.rs`(`pay_upkeep`이 금액을 받음), `agents/road_works.rs`, `agents/state_projects/on_tiles.rs`(`free_land`), `agents/discontent.rs`(`causes`, `close_quarter`, `collected`)와 `collected`를 부르는 곳(R10), `views/trails.rs`.

**인터페이스, 만드는 것:**

```rust
// WorkKind: Temple 6, Wall 7, Checkpoint 8, Villa 9, Castle 10
impl WorkKind { pub fn is_building(self) -> bool; pub fn takes_a_tile(self) -> bool; pub fn key(self) -> &'static str; }
pub fn strength(works: &TileWorks, place: i32, kind: WorkKind) -> i64;                  // sum of the conditions of finished levels
pub fn may_stand(world: &WorldState, s: &Services, place: i32, kind: WorkKind) -> Option<u32>;  // its tile
pub fn upkeep_week(price: i64, permille: i64) -> i64;                                    // a 52nd part, to the nearest
pub fn calmed(target: i32, strength: i64, calm_permille: i64) -> i32;                    // temple.rs
pub fn collected(due: i64, figure: i32, cut_permille: i64, kept_permille: i64) -> i64;   // changed from R10; one division, rounded down
```

- `is_on_road`와 `is_paved`를 `matches!`로 바꿉니다. 지금은 번호를 비교하므로 신전이 도로로 셉니다.
- `takes_a_tile`: 농지, 광산, 검문소, 별장. 타일마다 하나이고, 지금처럼 도로는 지나갈 수 있습니다. 신전, 성벽, 성은 그 장소의 타일에 섭니다. `may_stand`가 보는 것: 두 보유자의 단계를 합친 수, 성벽은 도시에만, 검문소는 영토 가장자리의 빈 타일에(어느 타일인지는 K6이 고름), 별장은 그 장소에서 가장 가깝고 번호가 낮은 빈 타일에, 그리고 `can_supply`.
- `target`을 먼저, 그다음 `calmed`. 성벽은 부담에 `wall.burden x strength / 1000`을, 검문소는 그 영토의 모든 도시에 `checkpoint.burden`을 더합니다. 둘 다 1000이라는 상한을 적용하기 전입니다.
- 유지비는 재정 단계에서 도로 유지비 바로 다음입니다. `Work.from`의 가계에 `Wage`로 내고, 국가 보유분은 도로 임금의 표시를 달며, `wages_week`에 더합니다. 순서와 회복은 K-n을 따릅니다. 상태가 0이 된 단계는 사라지고 `BuildingLost`를 냅니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_table_of_the_spec() {
    // (want, burden, work) of the figure 410 and of 60; rows nothing, temple 1, temple 3, wall 2, both full:
    // 410/795, 369/815, 287/856, 460/885, 322/919; quiet: 970, 973, 979, 972, 980
}
#[test] fn half_a_wall_keeps_half()             // strength 500 against 1_000
#[test] fn a_temple_is_no_road()                // is_on_road, is_paved, land and harbour level unchanged
#[test] fn upkeep_goes_to_the_place()           // 500_000: 192 a week
#[test] fn the_newest_level_goes_first()        // coins for two of three: after 200 weeks two stand at 1_000, the third is gone
#[test] fn paid_again_it_mends()                // 40 weeks unpaid: 800; 40 paid: 1_000
#[test] fn house_and_state_levels_count_together()
#[test] fn a_wall_needs_a_city_and_no_kind_passes_its_levels()
#[test] fn who_holds_the_place_holds_the_temple()
#[test] fn an_empty_place_divides_by_nothing()  // Review focus 3
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `discontent`, `tax_collection`, `works`, `tile_works`와 함께 통과. **5단계:** 커밋 "Temples calm and walls collect".

### 과제 K5: 가난한 이를 위한 구휼함 (BK2, D25)

**파일:** 새로 만듦 `tests/poor_chest.rs`. 고침 `agents/buildings/temple.rs`, `economy/household_cash.rs`, 그것을 부르는 곳(`economy/pricing/mod.rs`, `agents/demand_forecast.rs`, `agents/demand_forecast/bid_pass.rs`), `agents/purses_systems.rs`(`settle_spending`), `agents/requests/{mod,town,settle}.rs`. `Account::PoorChest(node)` 때문에 고침: `stats/{account,journal,save}.rs`, `stats/save/validation.rs`, `stats/macro_accounts/lines.rs`, `agents/intermediation/state.rs`, `agents/seeding.rs`(`other_money`).

**인터페이스, 만드는 것:**

```rust
pub fn room(levels: i64, week_of_the_poor: i64, weeks: i64) -> i64;                       // levels in permille (strength, 3_000 at most)
pub fn gift(top: i64, alms_limit: i64, alms_used: i64, gift_permille: i64, room_left: i64) -> i64;  // smallest of three, at least 0
pub fn necessity_budget_factor(&self, node: usize, budget_weeks: i32, alms_raw: i64, chest: i64) -> i64;
pub fn split_back(coins: i64, parts: [i64; 3]) -> [i64; 3];   // households, chest, lord; replaces the pair of R5; rest of the rounding to the households
impl HouseholdCash { pub fn take_from_top(&mut self, node: usize, coins: i64); pub fn give_to_short(&mut self, node: usize, coins: i64); }
```

- 새 계정이 들어가야 할 곳은 `HouseholdHoard`가 모두 보여 줍니다. 부문은 S15, 통화 분류는 가계 밖입니다. 넣을 때도 꺼낼 때도 `Transfer`입니다.
- `week_of_the_poor`: 그곳이 원하는 필수품을 기준가로 친 값의 5분의 4. `desired_necessity`를 더하는 곳에서 함께 더합니다.
- 한 주 안의 순서: 구매를 치르며 자기 돈과 자선으로 못 낸 것을 구휼함이 보탭니다. 그다음 맨 위 5분의 1에게서만 기부를 받습니다. 그다음 자리를 넘는 돈은 아래쪽 5분의 4에게 갑니다.
- `post_for_cell`에서 구휼함은 가계 다음, 영주 앞에서 냅니다. 필수품에만, 그 주를 시작할 때 가진 돈의 `temple.order_permille`까지입니다. 낸 몫은 구휼함으로 돌아옵니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_example_of_the_spec()  // poor need 1_000 and have 500, rich 100_000: 500 a week, 4_000 after 8 weeks, then no gift;
                                      // bread x 3: factor whole for 8 weeks, chest 0 after them, then short by 500
#[test] fn the_rich_never_give_more_than_the_limit()    // alms used 1_900 of 2_000: gift 100
#[test] fn without_a_temple_nobody_gives()
#[test] fn nobody_rich_nobody_gives()                   // Review focus 3
#[test] fn only_the_top_fifth_pays_and_only_the_short_receive()
#[test] fn the_three_readers_agree()                    // pricing, forecast and bid pass: same share
#[test] fn an_order_takes_at_most_half()                // chest 4_000, 3_000 missing: chest 2_000, lord 1_000
#[test] fn three_payers_get_their_parts_back()          // 1_500, 500, 2_000; 600 left of 1_000 units: 900, 300, 1_200
#[test] fn a_decayed_temple_gives_its_surplus_to_the_poor()
#[test] fn villages_with_one_purse_have_one_chest()
#[test] fn coins_are_conserved_and_the_ledger_loads_again()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `household_orders`, `start_demand`, `credibility_hoards`, `coin_conservation`과 함께 통과. **5단계:** 커밋 "A temple keeps a chest for the poor".

### 과제 K6: 검문소 (BK4)

**파일:** 새로 만듦 `agents/buildings/checkpoint.rs`, `tests/checkpoint.rs`. 고침 `world/{tile_costs,land_tables,entries,routes}.rs`, `commands/walk/rules.rs`(`stride`), `agents/tile_works.rs`(다시 만들기, `prepare_load`가 `TileWorks`를 미리 읽음). 출발할 때 돈을 내는 곳: `agents/merchants/job_trip.rs`, `agents/merchants/job_freight/payments.rs`, `agents/merchants/flow_job.rs`, `commands/travel.rs`, `commands/walk.rs`.

**인터페이스, 만드는 것:**

```rust
pub fn watched(works: &TileWorks, map: &TileMap, holders: &TileHolders) -> Vec<bool>;  // its tile and the six around, own territory only
impl TileCosts { pub fn has_gate(&self, from: usize, to: usize) -> bool; }             // by road, or `to` is watched
// LandEntry gains untolled: Vec<(u32, Levy)>: entries without a gate, by tile
pub fn gain_at(state: &BuildingState, map: &TileMap, holders: &TileHolders, watched: &[bool], tile: usize) -> i64; // last year's coins it would catch
```

- `LastRegion::step`을 부르는 두 곳이 지금 `is_road`를 넘기는 자리에 `has_gate`가 들어갑니다. 포장, 요금, 속도는 계속 `is_road`를 읽습니다.
- 지켜보는 타일의 `TileCost.danger`는 표를 만드는 곳에서 `(1000 - checkpoint.safety_permille) / 1000`을 곱합니다.
- 검문소가 완공되거나 사라지면 도로가 바뀔 때와 같은 절차로 표를 다시 만듭니다. K-r은 `open_ways`에 넣습니다.
- 이미 떠난 상단은 출발할 때 낸 그대로입니다.

- [ ] **1단계: 실패하는 시험**, 국경 하나와 뒷길 둘이 있는 작은 지도에서: `a_watched_back_way_pays_what_the_road_pays`, `beside_it_nothing`, `two_watched_tiles_one_toll`, `at_a_border_the_licence_is_checked`, `it_watches_only_its_own_land`, `the_danger_is_a_quarter_lower_on_and_off_the_road`(0.200: 0.150, 0.050: 0.0375), `merchants_go_round_when_it_is_near`(공짜 길이 20퍼센트 더 김: 그 길로 가고 통행세 없음, 30퍼센트: 지켜보는 길로 가며 냄), `the_player_walks_round_it`, `no_toll_for_a_border_already_crossed`(검토에서 볼 것 4: 그 타일에 서 있을 때, 그리고 이미 떠난 상단), `untolled_cargo_is_counted_where_it_entered`, `no_checkpoint_no_second_search`, `loading_gives_the_same_ways`, `one_and_eight_workers_count_the_same`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `tile_tolls`, `trails_back_way`, `trails_routes`, `walk`, `trip_quote`와 함께 통과. **5단계:** 커밋 "Checkpoints watch the back ways".

### 과제 K7: 누가 무엇을 짓는가 (BC1, BC4, BC5)

**파일:** 새로 만듦 `agents/local_rule/lists.rs`, `tests/lord_lists.rs`. 고침 `agents/local_rule/works.rs`(`choose`, `year`), `agents/state_projects.rs`(`plan`, `site`, `cost_of`), `agents/development.rs`와 `agents/places.rs`(사업 종류 셋 추가), `agents/road_works.rs`(`is_of`), `agents/nobles.rs`(장소마다 세금 가운데 국가의 몫).

**인터페이스, 만드는 것:**

```rust
// LocalWork gains Building { kind: WorkKind, tile: u32 }
pub fn payback_years(cost: i64, upkeep_year: i64, gain_year: i64) -> Option<i64>;    // rounded up; None when it never pays or takes over 8
pub fn wall_gain(tax_last: i64, figure: i32, strength: i64, rules: &GameRules) -> i64;  // K-u; 0 when the wall loses more than it keeps
pub fn finished_last(works: &TileWorks, by: impl Fn(WorkHolder) -> bool, since: i32) -> Option<WorkKind>;
pub fn next_is_show(works: &TileWorks, house: i32) -> bool;                           // K-t
```

- 가문은 현장이 없을 때 한 해에 한 번 자기 목록을 봅니다. 육성형은 해당하는 첫 번째: 농지(공급이 `lord.relief_need_permille`인 900 아래), 신전(불만이 `discontent.answer_permille` 위), 도로. 징수형이 돈이 되는 것을 지을 차례면: 성벽, 검문소, 농지, 도로 가운데 본전이 가장 빠른 것. 맞대응형: 이웃(성향 계획 과제 9)이나 경쟁자(`rivals`, S3)가 52주 안에 마지막으로 완공한 것. `may_stand`가 허락해야 하고, 아니면 짓지 않습니다.
- 검문소는 가장자리 타일 가운데 `gain_at`이 가장 큰 곳에, 그 영토의 보유자만 세웁니다. 영주는 통행세 가운데 자기 몫을, 왕의 땅에서는 국고가 전부를 얻습니다. 이득이 없으면 후보도 없습니다.
- 국가의 `plan`: 왕의 유형에 따라 후보 셋이 더해지고, 지금 있는 종류와 같은 방식으로 점수를 매기며, 예산과 개수도 그대로입니다. 왕실은 성벽도 검문소도 짓지 않습니다.
- K9 전에는 보여 주는 차례에 후보가 없으므로 돈이 되는 쪽이 차례를 가져갑니다.
- 후보가 여럿 같으면 싼 것, 그다음 번호가 낮은 종류, 그다음 번호가 낮은 타일입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn an_improver_feeds_then_calms_then_paves()   // supply 899: farm; 900 and figure 301: temple; 300: road
#[test] fn three_temples_and_no_fourth()
#[test] fn a_wall_pays_in_an_angry_town_only()         // tax 3_000_000: at 410 gain 158_018, 6 years; at 60 no gain, no candidate
#[test] fn an_extractor_takes_the_soonest_return()     // four candidates with 7, 3, 5 and 9 years: the second; the last never
#[test] fn the_checkpoint_stands_where_most_slips_by() // two tiles, 90_000 and 40_000 a year untolled
#[test] fn four_checkpoints_a_territory()
#[test] fn a_matcher_copies_the_last_one_within_the_year() // week 51 ago: copied; 53: nothing; a wall in a village: nothing
#[test] fn each_king_plans_by_his_type()
#[test] fn three_works_a_year_as_before()
#[test] fn a_call_for_help_stops_the_site_and_it_goes_on()
#[test] fn a_house_has_one_site()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `lord_works`, `lord_farm`, `state_projects`와 함께 통과. **5단계:** 커밋 "Lords build by their character".

---

## D. 보여 주는 건물

### 과제 K8: 서 있는 것은 보인다 (BK5, BK6, BB4)

**파일:** 새로 만듦 `agents/buildings/show.rs`, `tests/building_show.rs`. 고침 `agents/splendour.rs`(`figure`), `agents/sites.rs`(`bill`: 왕의 크기).

**인터페이스, 만드는 것:** `pub fn shown(world: &WorldState, services: &Services, host: Host) -> i64; // sum of price x weight x condition, over its finished works`

- 값: 종류, 타일, 보유자에 따른 데이터의 값이고, 치른 값이 아닙니다. 가문: 그 가문이 보유한 공사. 왕: 왕실의 것이며, 별장과 성은 값, 명세, 위엄이 `building.royal_scale`배이고 주 수는 같습니다. 플레이어: 자기 도로이고, 도로가 시작하는 나라의 행에 넣습니다. 국가 보유: 아무에게도 가지 않습니다. 소유주와 장소: 0.
- 짓는 중인 현장은 아무것도 보여 주지 않습니다.

- [ ] **1단계: 실패하는 시험:** `the_weights_of_the_spec`(성 600_000, 별장 300_000, 신전 250_000, 성벽 200_000, 검문소 15_000, 포장한 타일 셋 3_750), `twice_the_price_paid_the_same_splendour`, `what_decays_shows_less`(상태 500: 절반, 사라짐: 0), `the_kings_castle_is_four_times_as_large`(2_400_000과 다듬은 돌 554), `what_the_state_paid_shows_for_nobody`, `a_new_lord_shines_with_what_he_found`, `the_player_shines_for_his_road`, `a_site_shows_nothing_yet`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `splendour_figure`, `splendour_ladder`, `splendour_voice`와 함께 통과. **5단계:** 커밋 "Buildings are part of splendour".

### 과제 K9: 경쟁자에 맞서 짓기 (BC2, BC3)

**파일:** 새로 만듦 `tests/building_race.rs`. 고침 `agents/local_rule/{lists,works}.rs`.

**인터페이스, 만드는 것:**

```rust
pub fn villa_or_castle(missing: i64, villa: Option<i64>, castle: Option<i64>) -> Option<WorkKind>; // splendour each would add; None: may not stand
pub fn saving_share(base_permille: i64, pace: i32, shows: bool) -> i64;                              // base x pace / 1000 for a show, at most 1000
```

- `missing`은 그 가문의 `Rung`에 있는 값입니다. 경쟁자가 없으면 0이므로 별장이 먼저입니다.
- 징수형: 보여 주는 차례에. 맞대응형: 별장이나 성을 따라 할 때만. 왕실: 징수형 왕은 언제나 보여 주는 것을 짓고 돈이 되는 차례는 국가의 것입니다. 맞대응형 왕은 보여 주는 것을 따라 짓습니다. 육성형 왕은 짓지 않습니다.
- 보여 주는 건물이면 K-v 다음에 몫을 뗍니다. 국고가 목표 아래인 동안 왕은 모으지 않습니다(위엄 계획 S-h).
- 다음에 지을 종류가 바뀌어도 `set_aside`는 남아서 새것의 돈으로 칩니다.

- [ ] **1단계: 실패하는 시험:** `the_share_of_the_spec`(속도 1_900에서 400: 760, 쓸모 있는 건물: 400, 2_000에서 800: 1_000), `villa_when_it_is_enough`(모자란 것이 250_000: 별장, 350_000: 성, 900_000: 성, 성이 다 참: 별장, 둘 다 참: 없음), `pays_then_shows_then_pays`, `no_show_candidate_gives_the_turn_back`, `an_improver_never_builds_one`(30년 치 차례, 불만 0에서 1_000까지), `a_purse_at_its_keep_starts_nothing`, `the_king_waits_for_his_treasury`, `help_for_the_state_comes_first`, `two_extractors_build_in_turns`(표본 지도, 시장 없이 한 해 단계만 5년).
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `lord_lists`, `splendour_houses`와 함께 통과. **5단계:** 커밋 "Villas and castles against the rival".

---

## E. 화면용 자료

### 과제 K10: 플레이어가 보는 것 (8.7)

**파일:** 새로 만듦 `views/buildings.rs`, `tests/building_views.rs`. 고침 `views.rs`, `views/{trails,settlement,splendour,dispositions}.rs`, `tests/web_fixtures.rs`.

**인터페이스, 만드는 것:**

```rust
pub enum Rest { Coins, Material, None }
pub struct SiteView { pub kind: u8, pub place: i32, pub holder: MapWorkHolder, pub steps: i32, pub weeks: i32, pub lacks: Vec<(i32, i32)>, pub rest: Rest }
pub struct ChestView { pub coins: i64, pub room: i64, pub given: i64, pub paid: i64 }       // in the settlement view; None without a temple
pub enum Why { Hunger(i64), Discontent(i32), Payback(i64), Copies(i32), Rival(i64), Road }
pub struct NextWork { pub kind: u8, pub saved: i64, pub price: i64, pub why: Why }          // on the page of a house
// MapWorkView gains level and condition; Rung gains buildings: i64
```

- 가문 화면은 한 해 단계가 쓰는 그 `choose`를 읽기만 하며 돌립니다. 그래서 화면과 실제 행동이 맞습니다.
- `MapWorkView`의 종류 목록에 6부터 10까지 이름이 붙습니다. 그림은 클라이언트 디자인 세션에서 옵니다.

- [ ] **1단계: 실패하는 시험:** `a_site_says_what_it_lacks_and_why_it_rests`, `the_page_of_a_house_says_what_it_does_next_year`(한 해 단계의 결과와 견줌, 세 유형 모두), `the_chest_is_on_the_page_of_the_town`, `the_ladder_shows_the_part_of_buildings`, `the_map_shows_level_and_condition`.
- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `settlement_view`, `tile_view`, `web_fixtures`와 함께 통과. **5단계:** 커밋 "Buildings and sites in the views".

---

## F. 세계 전체

### 과제 K11: 모든 규칙을 함께, 문서

**[Lead 12-30]** 위엄 계획의 과제 S9와 한 묶음으로, 건축 경쟁 F까지 지은 뒤 맨 마지막에 짓습니다. 어느 과제의 시험과 문서도 빼지 않고, 둘 다 요구하는 것은 한 번만 쓰며, 두 과제의 각 단계가 어디로 갔는지 묶음의 보고서에 적습니다. 합류할 때까지 이 계획은 끝나지 않은 것으로 칩니다.

**파일:** 새로 만듦 `tests/building_world.rs`. 고침 `Docs/GDD/03_Decisions.md`(번호는 책임자가), 설계서 9절의 문서들, 결정 기록.

- [ ] **1단계: 시험:**

```rust
#[test] fn two_years_conserve_every_coin()                 // sample map, 104 weeks, houses with coins for a site; assert_conserved each week
#[test] fn one_and_eight_workers_give_the_same_world()     // 26 weeks with sites, orders and a checkpoint: equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()       // at step 0, in the middle, in the week before the end, at the turn of the year (Review focus 5)
#[test] fn the_money_rules_read_no_building() {
    // same books, no building and every building at full: base rate, statutory rate, pledge_cap, should_debase,
    // state_spread, state_service_due and the year's coinage are equal
}
#[test] fn without_temples_walls_and_checkpoints_the_week_is_that_of_package_b()  // calm, keep, burden, gift and weights 0
```

- [ ] **2단계:** 실행이 통과합니다. 실패는 그 규칙을 맡은 과제에서 고칩니다. 시험 하나가 1분을 넘으면 주 수를 줄이고 보고서에 적습니다.
- [ ] **3단계:** 작업 공간 전체에 묶음 관문을 돌립니다. 전체 지도에서 한 주에 걸리는 시간을 `probe`로 전후 한 번씩 봅니다. 10분의 1 넘게 느려지면 그 원인이 되는 단계와 함께 보고합니다.
- [ ] **4단계:** 책임자가 DEC 번호를 넣습니다. 9절의 문서들을 지은 규칙에 맞게 고칩니다. 결정 기록 한 건에 규칙, 자리표시 값, 이 계획의 K-a부터 K-v까지를 적습니다.
- [ ] **5단계:** 커밋 "The building race: whole-world checks and texts".

## 밸런싱에 넘기는 것

이 계획에 들지 않습니다. 긴 실행은 먼저 사용자의 말이 필요합니다. 지켜볼 줄은 설계서 10절에 있습니다. 이 계획이 더하는 것: 현장이 돌이 없어 쉬는 주와 돈이 없어 쉬는 주가 각각 얼마인지, 가장 낮은 보상이 상한을 넘어 의뢰를 못 올리는 일이 얼마나 잦은지, 마을이 목재 운송비로 얼마를 내는지, 회복(K-n) 때문에 방치가 너무 싸지는지, 검문소가 벌어들이는 통행세와 상인이 돌아가며 아끼는 돈을 견주면 어떤지.

**쓰면서 알게 된 것.** 불만이 410일 때 성벽 1단계가 값 800,000의 본전을 8년 안에 뽑으려면 그곳에서 가문이 걷는 세금이 한 해 약 2.2백만을 넘어야 합니다. 그만큼 내는 도시가 없으면 징수형은 아무도 성벽을 짓지 않습니다. 그때는 성벽의 값부터 내립니다.

**알면서 그대로 둔 것.** 자재가 비싸면 현장은 값보다 4분의 1까지 더 들 수 있습니다. 명세의 절반에 대해 기준가의 1.5배까지 내기 때문입니다. 밸런싱에서 물가 수준을 새로 정하면 `buildings.csv`의 값이 바뀌고, 건물에서 오는 위엄도 모두 한꺼번에 바뀝니다.

## 규칙마다 짓는 곳

| 규칙 | 과제 | 규칙 | 과제 |
|---|---|---|---|
| BK1 | K1, K4 | BM1 | K1 |
| BK2 | K4, 구휼함은 K5 | BM2 | K2, 의뢰는 K3 |
| BK3 | K4 | BM3, BM4 | K2 |
| BK4 | K6 | BM5, BM6 | K4 |
| BK5, BK6 | K8 | BB1 | K2 |
| BC1, BC4, BC5 | K7 | BB2 | K7 |
| BC2, BC3 | K9 | BB3, BB5, BB6 | K4, K11 |
| 8.7 | K10 | BB4 | K8 |
