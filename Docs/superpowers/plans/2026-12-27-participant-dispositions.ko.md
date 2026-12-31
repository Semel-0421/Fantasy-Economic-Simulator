> **밸런스 패치 단계 직전에 짓고, 그 전에는 짓지 않습니다(사용자, 2026-12-27).** 그때까지는 문서일 뿐입니다.

# 참여자 성향: 구현 계획

> **작업 에이전트에게:** 필수 하위 스킬: superpowers:subagent-driven-development 또는 superpowers:executing-plans로 이 계획을 과제별로 구현합니다. 단계는 체크박스(`- [ ]`)로 추적합니다. 역할, 리뷰, 관문은 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 따릅니다.

**목표:** 결정할 것이 열려 있는 모든 종류의 참여자가 상대의 지난 행동에 답하는 전략을 2~3개씩 갖고, 가문이 소비하고 투자하고 다스리며, 도매상과 왕실의 돈이 나갈 길을 얻습니다.

**구조:** 행마다 1바이트가 전략을 말하고, 시드에서 한 번 뽑습니다. 전략은 저장된 숫자를 받아 단계나 금액을 내는 작은 순수 함수이며, 지금 있는 시스템이 그것을 부릅니다. 새 기억은 저장 구역 세 곳에 둡니다. 돈은 `transfer`로만 움직입니다.

**기술:** Rust, `engine/`(키는 fes-data, 규칙은 fes-sim). 새 의존성은 없습니다.

**설계서:** `Docs/superpowers/specs/2026-12-27-participant-dispositions-design.md`(2026-12-27 승인). G11 같은 규칙 이름은 설계서의 이름입니다. 규칙은 설계서에 있고, 이 계획에는 파일, 이름, 설계서가 비워 둔 값, 시험이 있습니다. 둘 다 읽으십시오.

영어 원본: `2026-12-27-participant-dispositions.md`. 코드 블록은 원본과 같습니다.

## 전체 제약

- 그때의 `rust-port`에서 시작합니다. 아래 이름은 2026-12-27에 `6432c27e`에서 읽었습니다. **과제 1 전에** 여기 나온 경로와 함수를 모두 찾아보고, 바뀐 것을 과제 보고서에 적습니다. 규칙이 더는 맞지 않을 때만 멈춥니다.
- 모든 숫자는 설계서 7.15절의 자리표시 값이며 `data/free/config.csv`와 `data/fullscale/config.csv`에 둡니다. 코드 안의 숫자는 13주와 52주뿐입니다.
- 대응은 지난 검토 때 저장된 것만 읽습니다(C3). 같은 주에 다른 행이 한 일은 읽지 않습니다.
- 고정소수점(`Fx`, `i64`)만 쓰고, 순서 있는 맵을 쓰며, 부동소수점은 없습니다. 작업자 1명과 8명의 결과가 같습니다.
- 어떤 규칙도 돈을 만들거나 없애지 않습니다(C6). 통화 증가, 기준이자율, 법정 이율, 주조, 화폐 질 저하, 국채 한도, 지급 순서, 부도는 성향도 과제 5의 장부도 읽지 않습니다(D10, D11).
- 플레이어가 지배하는 행에는 성향이 없습니다(C5).
- `engine/clippy.toml`의 한도(인지 복잡도 15, 함수 80줄, 인자 7개, 중첩 4)와 파일 1,000줄을 지킵니다.
- 동작마다 실패하는 시험에서 시작합니다. 시험은 규칙과 기술 오류를 보고, 기록해 둔 경제 숫자는 보지 않습니다. 여기 있는 시험은 모두 짧습니다. 여러 해를 돌리는 실행은 사용자의 말이 있어야 합니다.
- 새 구역 세 곳은 이 계획이 합쳐질 때까지 버전 1입니다. 과제 사이에 만든 저장 파일도, 계획 이전의 저장 파일도 열리지 않아도 됩니다. 엔진은 지금도 그런 파일을 안내와 함께 거절합니다(`tests/old_save.rs`: 빠진 구역, 옛 계약 구역, 다른 데이터 해시). 변환기는 만들지 않습니다.
- 경로를 적어 스테이징하고, 과제마다 커밋 하나, 에이전트 자신의 공동 저자 줄을 답니다. 묶음마다 풀 리퀘스트 하나를, 묶음이 끝났을 때 올립니다.

**과제마다의 관문**(`engine/`에서): 과제 자신의 시험, 이어서 `cargo fmt --check`와 `cargo clippy --all-targets --all-features -- -D warnings`. **묶음마다의 관문:** `cargo nextest run --workspace --all-features`.

통합 시험은 `engine/fes-sim/tests/` 아래 새 파일에 쓰고, 저마다 `tests/main.rs`에 `mod` 한 줄로 더합니다. 도우미: `common::{build_sample, sample_config, assert_conserved, assert_saved_and_loaded}`, `common::fiscal::{fill_purse, set_short, crown_of, wallet_of}`, `common::banks`, `common::on_tiles::build`.

## 묶음

| 묶음 | 과제 | 설계서 | 먼저 필요한 것 |
|---|---|---|---|
| P1 유형, 소비자이자 투자자인 가문 | 1-3 | 7.1-7.3 | - |
| P2 도매상 | 4 | 7.5 | 1 |
| P3 왕, 국고, 발언권 | 5, 6 | 7.4 G8-G15 | 1-3 |
| P4 통행세, 감세, 공사 | 7-10 | 7.4 G1-G7 | 1-3, 6 |
| P5 은행, 로비 | 11 | 7.6, 7.8 | 1 |
| P6 보험, 운송업자 | 12, 13 | 7.7, 7.9 | 1. 과제 12는 `2026-12-27-regional-guilds-opinion-hedge.ko.md`의 묶음 A도 필요합니다 |
| P7 세계 전체와 문서 | 14 | 8, 9 | 지은 것 전부 |

P1~P4가 사용자가 직접 말한 것입니다. P2, P5, P6은 다른 파일을 건드리므로 P3, P4와 나란히 할 수 있습니다. 다만 과제 12는 지역 길드 계획의 묶음 A를 기다립니다(사용자, 2026-12-27: 길드는 지역 범위). 순서는 과제 1~8, `2026-12-27-building-race.ko.md`의 묶음 A(공사가 매주 자재를 삼), 과제 9~11, 지역 길드 계획의 묶음 A, 과제 12~14, 그 계획의 나머지입니다. P5와 P6은 빼도 나머지에 해가 없습니다. 구현자와 검토자는 때가 되면 묶음마다 고르며, 반대쪽이 검토합니다.

## 새 파일과 함께 쓰는 상태

| 파일 | 담는 것 |
|---|---|
| `fes-data/src/config/dispositions.rs` | 7.15절의 모든 키, `config.dispositions: DispositionRules` |
| `fes-sim/src/agents/dispositions.rs` | 유형, 뽑기, 구역 `agents.dispositions` |
| `fes-sim/src/agents/investing.rs` | `fund_move`, 가문의 분기, 왕실 금고의 분기 |
| `fes-sim/src/economy/house_demand.rs` | 가문이 자기 시장에서 사는 것 |
| `fes-sim/src/agents/trade_books.rs` | 구역 `agents.trade_books` |
| `fes-sim/src/agents/local_rule.rs`, 폴더 `local_rule/` | 구역 `agents.local_rule`. `toll.rs`, `relief.rs`, `works.rs`, `farm.rs`. 한 해에 한 번 도는 시스템 |
| `fes-sim/src/economy/state_loans.rs` | 국가가 왕실과 가문에 진 빚 |
| `fes-sim/src/views/dispositions.rs` | V1, V2 |

장소 열은 모두 노드 번호로 찾습니다. 그래서 왕은 나라 노드의 행이고(왕가의 지갑은 `Account::Noble(나라 노드)`), 영토는 지역 노드의 행입니다.

| 구조체 | 열 | 찾는 번호 | 과제 |
|---|---|---|---|
| `Dispositions` | `household`, `house`, `ruling: Vec<u8>` | 노드 | 1 |
| | `style: Vec<u8>` | 집단 | 1 |
| `LocalRule` | `income_year`, `income_last: Vec<i64>` | 노드 | 2 |
| | `stable_weeks: Vec<i32>`, `short_after_king: Vec<i64>` | 나라 | 5 |
| | `loans: Vec<StateLoan>` | - | 5 |
| | `placed_sum: Vec<i64>`(한 해 평균을 내려고 매주 더한 값), `gifts_year: Vec<i64>` | 노드 | 6 |
| | `gate_income_year`, `gate_income_last: Vec<i64>`, `vote_dir: Vec<i8>` | 나라 | 6 |
| | `toll_step`, `toll_dir: Vec<i8>`, `toll_year`, `toll_last`, `toll_week: Vec<i64>` | 노드 | 7 |
| | `relief_step: Vec<i8>` | 노드 | 8 |
| | `set_aside: Vec<i64>` | 노드 | 9 |
| `TradeBooks` | `margin_step: Vec<i8>`, `bought`, `bought_before`, `bought_coins: Vec<i64>`, `unserved: Vec<bool>` | 집단 | 4 |
| | `premium_step: Vec<i8>`, `premiums`, `claims`, `claims_last: Vec<i64>` | 집단 | 12 |
| | `loads`, `faults: Vec<i32>` | 집단 | 13 |

## 이 계획에서 정한 것

설계서가 구현자에게 맡겼거나 코드를 읽다가 나온 것입니다. 설계서의 규칙을 바꾸는 것은 없습니다.

| # | 문제 | 결정 |
|---|---|---|
| P-a | 채권 표와 주식 표에서 가문의 소유자 번호 | 두 표에 같은 번호 하나: `house_holder(node) = -(1 << 30) + node`. 집단, 나라, 펀드(`i32::MIN` 근처), 플레이어와 겹치지 않습니다. `holder < 0`으로 갈라지는 곳은 모두 가문인지부터 물어야 합니다. 왕실 금고는 회사채에만 쓰는 번호를 가집니다: `crown_holder(nation) = -(1 << 30) - 1 - nation` |
| P-b | 왕의 대출을 장부에 적는 법 | 원금은 오갈 때 모두 새 `TransferKind::CrownLoan`, 분류는 `ReceiptClass::Debt`. 통계가 선물이라고 부르지 않게 합니다. 이자는 `Interest`, 양도는 그대로 `CrownGrant` |
| P-c | 영토의 통행세를 세는 법 | 지급에 적힌 장소로 셉니다: `ancestor_at(place, Region)`. 통행세와 특산물 가산세를 함께 셉니다. 늦게 낸 통행세는 어느 영토에도 세지 않고 전액 국고에 남습니다 |
| P-d | 영주가 몫을 받는 법 | 국고에서 매주 한 번 이체, 새 `TransferKind::TollPart`. `is_tax_outflow`가 이것을 알아보므로 순세금과 국채 한도에서 빠집니다(A2) |
| P-e | 가문의 수입으로 세는 장부 종류 | 세금(지금 데이터에서 꺼져 있는 `CompanyTaxDistribution`도), 봉신이나 가계가 보낸 모든 `Transfer`(원조, 그리고 주민이 자유를 얻으려고 내는 돈, `emancipate`), 통행세 몫, 배당, 이자. 세지 않는 것: 판 펀드 지분, 상환받은 채권, 돌려받은 대출, 판 보물 |
| P-f | 가문이 시장에서 원하는 것 | 기본 상품 가운데 `luxury`, 그다음 `semi`, N3이 허락하면 `necessity`. 예산을 똑같이 나누고 좋은 등급부터 삽니다. 한 개도 못 살 만큼 작은 몫은 다음 기본 상품으로 넘깁니다. 진열대가 비어서 못 쓴 돈은 넘기지 않고 매수 희망만 남깁니다 |
| P-g | 가문이 포장하는 도로 | 자기 장소에서 시작해 도시나 마을로 가고, 자기 땅에 아직 포장되지 않은 타일이 있는 첫 경로. 그 경로의 그런 타일 가운데 앞의 3개 |
| P-h | 징수형에게 도로가 남는 때 | 공사비와 8년 유지비가, 지난해 통행세 몫 x 포장으로 줄어드는 그 경로 운송비의 비율의 8배 이하일 때. **[Lead 12-29]** 이동 주가 아니라 운송비입니다. 타일 설계 W16에서 포장은 타일의 운송비와 위험만 낮추고 시간은 줄이지 않습니다. 위험은 세지 않습니다 |
| P-i | 은행 자신의 방침 | 이미 있는 열 `PrivateBanks.policy`가 NPC 은행의 유형 방침을 담습니다. 새 상태는 없고, 은행을 넘겨받은 플레이어는 거기서 시작합니다 |
| P-j | 여행이 보험사를 기억하는 법 | 지금은 보험료와 습격이 한 호출 안에서 일어나므로(`job_trip.rs`) 보험사를 값으로 넘깁니다. 밀린 보험금에는 이미 채무자가 적혀 있습니다 |
| P-k | 업체 창업자의 성격 | `personality_*`의 순서는 cautious, normal, aggressive이며 설계서의 "과감"이 aggressive입니다. 업체의 스타일 바이트가 이 번호입니다 |
| P-l | 업체의 기록이 들어가는 곳 | `CarriageFaultForecast`가 잘못이 잦은 업체의 최저 운임을 올립니다. 고객은 지금처럼 가장 싼 운임을 고릅니다 |
| P-m | 가문의 보물 10분의 1이 읽는 것 | `treasure::noble_outflow`는 지갑에서 나간 지급을 모두 더합니다. 이 계획이 들어가면 투자할 때마다 그 10분의 1만큼 보물을 사게 됩니다. 그래서 산 펀드 지분과 채권, 국가에 준 대출과 선물, 공사비를 뺍니다. 물건, 품삯, 유지비, 원조는 그대로 셉니다 |
| P-n | 한 해를 닫는 때 | 국가 검토는 새해 첫 주에 돕니다. 길드와 업체의 한 해는 마지막 주 끝에 닫습니다. 가문의 수입은 새해 첫 주를 더한 뒤 그 주 끝에 닫습니다. 가계의 세금은 한 해에 한 번, 바로 그 주에, 검토보다 먼저 들어옵니다. 더 일찍 닫으면 첫해의 수입이 아예 없는 것이 됩니다. 통행세와 관문 수입은 한 주 뒤에 `year`에서 `last`로 옮깁니다. 검토가 온전한 두 해를 비교한 뒤, 그 주를 더하기 전입니다. `placed_sum`과 `gifts_year`도 그때 비웁니다 |
| P-o | 데이터가 세금을 배분율로 나눌 때의 감세 | 지금 `tax_state_allotment_permille`를 둔 데이터 파일은 없습니다. 이 값이 있으면 회사는 `collect_allotted_tax`로 내고, 거기에는 그 장소 가문의 몫이 따로 없습니다. 그때 감세는 가계에만 닿습니다 |
| P-p | 플레이어의 통행세 | 플레이어는 지금 통행세를 `Tax`로 냅니다(`commands/travel.rs` 454, `commands/walk.rs` 204). 그래서 다른 세금과 구별되지 않습니다. 상인 자신의 통행세와 같은 `RoadToll`로 바꿉니다. 그러면 영토(과제 7)와 관문 수입(과제 6)이 다른 통행세와 똑같이 셉니다 |
| P-q | 가문의 돈이 모자란 때 | `needs = keep * (52 - 그 해의 주) / 52`, 곧 다음 세금까지 버텨야 할 돈입니다. `keep` 위에서 사고, `needs` 아래에서만 돌려줍니다. 두 선이 모두 `keep`이면, 한 해에 한 번 차는 지갑은 해마다 봄에 지분을 사고 가을에 대부분 되팝니다 |
| P-r | 첫해가 끝나기 전 가문의 수입 | 그 가문 세금 몫의 52주치. `start.noble_purse_weeks`가 얼마든 `opening_purses`의 방법으로 계산합니다. 전체 지도는 가문을 빈 지갑(0주)으로 시작하므로, 그대로 두면 처음의 남겨 둘 돈이 0이 됩니다. |

## 검토 초점

설계서가 암시하고 플레이어를 가장 아프게 할 입력입니다. 저마다 적힌 과제에 시험이 있습니다.

1. 사람이 모두 떠난 장소: 지난해 수입 0, 지갑 0. 0으로 나누지 않고, 남겨 둘 돈은 0이며, 까닭 없이 통행세나 감세가 바뀌지 않습니다(과제 2, 7).
2. 분기 중간에 만든 저장 파일: 유형과 단계가 그대로 돌아오고, 다음 주가 저장하지 않고 이어 간 세계와 같습니다(과제 1, 14).
3. 플레이어가 분기 중간에 은행 지배권을 사거나 잃을 때: 플레이어의 설정이 바로 듣고, 유형은 다음 분기에 돌아옵니다(과제 11).
4. 가문이 지분을 쥔 채 영주의 농지가 망하거나 경매되거나 닫힐 때: 지분 행도 함께 사라지고, 시설 없는 지분이 남지 않습니다(과제 10).
5. 왕에게 빚진 나라의 지급이 정지되거나 밀릴 때: 아무것도 갚지 않고, 연체로 세지 않으며, 국채 상환은 그대로입니다(과제 5).

---

## P1. 유형, 소비자, 투자자

### 과제 1: 유형, 뽑기, 키

**파일:** 새로 만들기 `fes-data/src/config/dispositions.rs`, `fes-sim/src/agents/dispositions.rs`, `fes-sim/src/views/dispositions.rs`, `fes-sim/tests/dispositions_types.rs`. 고치기 `fes-data/src/config/{mod,fields,defaults,parity}.rs`, 두 `config.csv`, `fes-sim/src/agents/{mod,module}.rs`, `agents/production/mod.rs`(150줄, `draw_habits` 옆), `agents/intermediation/hiring/succession.rs`(`form_company`).

**인터페이스, 만드는 것:**

```rust
// fes-data: shares are whole permille; a field is its key without the prefix where that is unique
pub struct DispositionRules { pub household_investing: [i64; 3], pub house_investing: [i64; 3],
    pub ruling: [i64; 3], pub wholesaler: [i64; 2], pub bank: [i64; 3], pub guild: [i64; 2],
    pub bank_policy: [[i64; 3]; 3], /* + one i64 per single key of 7.15 */ }
// fes-sim
pub enum Investing { Trend, Value, Safe }          // 0, 1, 2
pub enum Ruling { Improver, Extractor, Matcher }   // 0, 1, 2
pub const NO_TYPE: u8 = u8::MAX;
pub fn draw(seed: u64, stream: &str, row: i32, shares: &[i64]) -> u8;
impl Dispositions {
    pub fn households(&self, node: i32) -> Investing;
    pub fn house(&self, node: i32) -> Investing;
    pub fn ruler(&self, node: i32) -> Ruling;
    pub fn style(&self, group: i32) -> Option<u8>;           // None: NO_TYPE
    pub fn set_style(&mut self, group: i32, style: u8);
    pub fn fit(&mut self, seed: u64, nodes: usize, groups: &GroupTable, rules: &DispositionRules);
}
```

- 종류별 스타일: 도매상 0 박리다매형, 1 비축형. 무역은행 0 확장형, 1 보수형, 2 맞대응형. 길드 0 할인형, 1 담합형(지역 길드 계획부터는 상인 길드만). 무역상사와 운송업자 0 cautious, 1 normal, 2 aggressive(P-k). 세계가 시작할 때는 333/334/333으로 뽑고, `form_company`에서는 창업자에게서 가져옵니다. 다른 종류와 `is_player` 행은 모두 `NO_TYPE`입니다.
- 스트림: `agents.dispositions.` + `households`, `house`, `ruling`, `wholesaler`, `bank`, `guild`, `firm`. `fit`은 `draw_habits`처럼 지난 호출 뒤에 생긴 행을 뽑습니다. `set_style`은 `fit`이 보기 전의 행에 쓸 수 있고, 건너뛴 행을 `UNDRAWN`(254)으로 표시하며, `fit`이 나중에 그것을 뽑습니다.
- 7.6절의 키: `bank.<type>_loan_offset_permille`, `bank.<type>_term_margin_permille`, `bank.<type>_invest_share_permille`. 맞대응형에는 offset 키가 없습니다. 합이 1000이 아닌 몫, 음수 몫, `POLICY_MIN..=POLICY_MAX`를 벗어난 은행 값은 거절합니다.
- 보여 줄 값은 `DispositionsView { houses: Vec<HouseLine>, groups: Vec<GroupLine> }`로 시작합니다. 노드나 집단, 그리고 유형을 `Option<u8>`로 담습니다. 뒤의 과제가 자기 단계를 더합니다. 소유주의 습관, 창업자의 스타일, 상인의 유형은 절대 담지 않습니다(V2). 업체의 줄은 `None`입니다.

- [ ] **1단계: 실패하는 시험.** `dispositions.rs`(단위 시험)와 `dispositions_types.rs`:

```rust
#[test] fn draws_keep_their_shares() {
    let shares = [300, 200, 500];
    let mut seen = [0i64; 3];
    for row in 0..10_000 { seen[draw(7, "agents.dispositions.households", row, &shares) as usize] += 1; }
    for (n, share) in seen.iter().zip(shares) { assert!((n / 10 - share).abs() <= 20, "{seen:?}"); }
}
#[test] fn a_draw_hangs_on_seed_stream_and_row_only()       // same call twice equal; another order of rows equal
#[test] fn shares_that_do_not_sum_to_1000_are_refused()     // rule.improver_permille,500 -> load error names the key
#[test] fn types_come_back_from_a_save_and_are_not_drawn_again()  // set_style on one row, save in week 6, load: same bytes
#[test] fn the_view_hides_styles_of_firms()                 // carrier and trading company: type None; bank, guild, wholesaler: Some
#[test] fn a_firm_keeps_its_founders_style_when_rows_are_drawn_later()  // set_style, then fit: unchanged
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features dispositions`가 컴파일되지 않습니다.
- [ ] **3단계:** 위 인터페이스를 구현합니다. `fit`은 세계를 만들 때, 그리고 행이 더해진 주마다 돕니다.
- [ ] **4단계:** 같은 명령이 통과하고 `cargo nextest run -p fes-data`도 통과합니다.
- [ ] **5단계:** 커밋 "Dispositions: types, draws and keys".

### 과제 2: 소비자인 가문 (N1-N4)

**파일:** 새로 만들기 `economy/house_demand.rs`, `agents/local_rule.rs`, `tests/houses_consume.rs`. 고치기 `agents/nobles.rs`(`NobleSystem::execute`, 주 수를 받는 `opening_purses`), `agents/start/balances.rs`(그것을 부르는 곳), `pipeline.rs`(341줄, `fiscal::close_week` 뒤), `agents/module.rs`.

**인터페이스, 만드는 것:**

```rust
pub fn buy_for_house(world: &mut WorldState, services: &Services, house: i32, budget: i64) -> i64; // coins paid
pub(crate) fn close_week(ctx: &mut SimContext);            // local_rule: adds the week's income; closes the year as P-n says
pub fn keep(world: &WorldState, config: &SimulationConfig, house: i32) -> i64;
// keep = income_last * house.keep_weeks / 52, in i128, at least 0
pub fn needs(world: &WorldState, config: &SimulationConfig, house: i32) -> i64;  // P-q
```

- `income_last`는 P-r대로 시작합니다. `income_year`는 P-e의 종류 가운데 받는 쪽이 그 가문인 그 주의 장부 기록을 더합니다.
- 그 주의 `spent`에서 `budget = spent * goods_permille / 1000`이고 품삯은 `spent - budget`입니다. `buy_for_house`가 쓰지 못한 돈은 지갑에 남습니다. 보물 10분의 1은 여전히 물건과 품삯을 합쳐 읽습니다(P-m).
- 시장과 계정은 `treasure::location(world, Holder::Noble(house))`에서 옵니다. 사는 방법은 `treasure_demand::buy`를 따릅니다(`quote_open_where`, `consume_owned`, `settle_market_purchase`). 순서와 나누기는 P-f. 같은 등급이면 싼 상품이 먼저, 그다음 번호가 작은 상품입니다.
- 가문의 장소에서 N3: `necessity_met[place] >= necessity_wanted[place]`일 때만 필수품을 삽니다.
- N4: 한 기본 상품의 몫에서 남은 돈을 이 시장에 있는 그 상품의 가장 좋은 등급 가격으로 나누어, 그 칸의 `MarketStore.input_bid`에 더합니다. `production/job.rs`처럼 범위를 자릅니다. 가문은 Finance 단계에서 움직이므로 다음 주 가격 결정이 이것을 읽습니다.

- [ ] **1단계: 실패하는 시험**, `houses_consume.rs`:

```rust
#[test] fn a_house_splits_its_week_between_goods_and_wages()
    // purse 10_000 at 2%: outflow 200; goods budget 120; wages exactly 80; purse falls by 80 + paid
#[test] fn it_takes_no_necessity_while_the_place_lacks_them()   // met 899 of 1000: no necessity bought; met == wanted: allowed
#[test] fn it_buys_the_better_grade_first()
#[test] fn a_small_part_goes_on_to_the_next_good()             // 600 for two goods at 700 and 550: one of the second
#[test] fn an_empty_market_leaves_a_bid_and_the_coins()         // input_bid rises, purse falls by wages only
#[test] fn the_royal_house_buys_in_the_capital()
#[test] fn a_place_without_people_keeps_nothing_and_does_not_panic()  // income_last 0: keep == 0
#[test] fn coins_are_conserved_over_a_quarter()                 // assert_conserved each week
#[test] fn an_empty_opening_purse_still_has_a_keep()            // start.noble_purse_weeks 0: income_last == 52 weeks of its tax shares
#[test] fn the_year_closes_with_its_tax_in_it()                 // tax 1_000 in week 52: income_last 1_000 at the end of that week
#[test] fn what_is_needed_falls_to_the_next_tax()               // keep 780: needs 780 in week 0, 390 in week 26, 15 in week 51
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features houses_consume`가 실패합니다.
- [ ] **3단계:** 구현합니다. **4단계:** `scenario`와 함께 통과합니다(가문의 지갑이 시나리오 장의 첫 매수 주문을 댑니다, `scenario/rules.rs`). **5단계:** 커밋 "Houses buy goods on their own market".

### 과제 3: 투자 (I1-I7)

**파일:** 새로 만들기 `agents/investing.rs`, `tests/investing_types.rs`. 고치기 `economy/treasure.rs`(`noble_outflow`), `agents/private_banks/fund.rs`(`step`, `FundUnits` 색인), `agents/bond_desk.rs`(`BondOffers`, `Buyer`), `agents/asset_markets.rs`(291줄, `short_flow` 옆), `agents/securities.rs`, `agents/share_capital/companies.rs`(`pay_share_holder`), `agents/debt_service.rs`, 그리고 채권 소유자 번호를 읽는 나머지 모든 곳.

**인터페이스, 만드는 것:**

```rust
pub enum FundMove { Buy, Hold, Sell }
pub fn fund_move(kind: Investing, expectation: Fx, premium: Fx, rules: &DispositionRules) -> FundMove;
pub fn house_holder(node: i32) -> i32;                 // P-a
pub fn holder_house(holder: i32) -> Option<i32>;
pub(crate) fn step(ctx: &mut SimContext);              // houses and crown purses of the week; called after fund::step
// Buyer gains House(i32) and Crown(i32); BondOffers gains nobles: Vec<i64> by node and crown: Vec<i64> by nation; AssetMarkets gains invest_flow: Vec<i64>
```

- `expectation`과 `premium`은 대륙 주식시장의 `AssetMarkets.expectation`과 `quarter_premium`입니다. 둘 다 분기를 닫을 때 적힙니다(C3).
- 추격형: 0보다 크면 사고, 0보다 작으면 팔고, 0이면 그대로. 가치형: 1000 이하에서 사고 1200 이상에서 팝니다. 안전형: 늘 팝니다.
- 가계: `fund::step`은 `Buy`일 때만 가입합니다. `turn % 13 == node % 13`인 주에 `Sell`이면 지분의 `sell_permille`을 올림해서 돌려줍니다. 돈이 모자랄 때의 환매는 유형과 상관없이 지금과 같습니다.
- 가문, 같은 주에: `needs`(P-q)보다 적으면 유형과 상관없이 모자란 만큼 환매합니다. `keep`보다 많으면 남겨 둘 돈, `set_aside`(과제 9, 그때까지 0), 국가를 돕는 돈(과제 6)을 뺀 나머지의 `invest_permille`을 `fund_move`에 따라 씁니다. 안전형 가문은 그 금액을 이번 주 `BondOffers.nobles`에 넣고, `needs`보다 적으면 가진 채권을 되팔려고 내놓습니다. 귀족 가문은 국채와 회사채를 삽니다. 왕가와 왕실 금고는 회사채만 삽니다. 발행이든 되팔기든 `bond_buyers`가 `issuer >= 0`일 때만 이 둘을 넣습니다(I7). `bond_desk::depositors`에는 어떤 가문도 나오지 않습니다.
- 왕실 금고, `nation % 13` 주에: 남겨 둘 돈은 국고의 목표입니다. 그 위의 절반을 왕의 투자 유형에 따라 씁니다. 안전형은 그 돈을 `BondOffers.crown`에 넣습니다. 지분을 돌려주고 채권을 되팔려고 내놓는 것은 국고에 돈이 필요할 때뿐입니다(과제 5). 자기 지갑을 채우려고 팔지는 않습니다. 금고는 매주 5%로 보물을 사므로(`crown_purchases`), 그렇게 하면 분기마다 지분이 보물로 바뀝니다.
- 플레이어가 파는 주식에 대한 나라 가계의 매수 주문(순서 U, 그때 들어와 있다면 `HouseholdBid`)은 유형으로 거르지 않습니다.
- `noble_outflow`는 이 과제가 사는 것을 뺍니다(P-m). 과제 5, 6, 9, 10이 같은 판정에 자기 지급을 더합니다.
- I4: 이 규칙으로 넣은 돈에서 뺀 돈을 빼고 `flow_weight_permille`을 곱해 `invest_flow`에 더합니다. `week`가 `short_flow`처럼 그것을 `net`에 더하고 비웁니다. **[Lead 12-29]** 이 흐름은 시장 가치에 그 대륙 펀드들의 가치(그 주에 사고팔기 전의 지분 수 x 지분 값)를 더한 값으로 나눕니다. 돈은 펀드로 들어가는데 시장 가치는 펀드를 세지 않아서, 시장 가치만으로 나누면 결과가 세계의 크기에 매이기 때문입니다.
- `FundUnits`에 행을 찾는 `BTreeMap<(i32, Account), usize>`를 둡니다. 열 때 다시 만들고 저장하지 않습니다. `units_row`, `units_held`, `held_by`가 그것을 읽고 `funds_are_sound`가 확인합니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn each_type_answers_the_stored_figures() {
    use {FundMove::*, Investing::*};
    for (kind, expectation, premium, want) in [
        (Trend, 1, 1500, Buy), (Trend, 0, 900, Hold), (Trend, -1, 900, Sell),
        (Value, -50, 1000, Buy), (Value, 50, 1100, Hold), (Value, 50, 1200, Sell),
        (Safe, 50, 900, Sell)] { /* permille -> Fx; assert_eq!(fund_move(..), want) */ }
}
#[test] fn a_quarter_of_the_units_goes_in_one_week_of_the_quarter()   // 100 units: 25 in week node % 13, 0 in the other 12
#[test] fn a_short_house_redeems_whatever_its_type()
#[test] fn a_safe_house_is_paid_interest_on_its_bonds()               // coins reach Account::Noble(node), not a nation's households
#[test] fn a_yearly_tax_is_placed_once_and_not_sold_back()            // tax in week 0 only, 3 years, trend type: no redemption in the third
#[test] fn no_royal_purse_buys_its_states_bonds_and_no_house_holds_a_term_deposit()
#[test] fn a_safe_kings_purses_buy_company_bonds()                    // both holders on the bond table; interest reaches Noble(nation node) and CrownPurse
#[test] fn the_crown_sells_for_the_treasury_and_not_for_treasure()    // purse under its keep, treasury at target: no unit moves
#[test] fn buying_lifts_and_selling_presses_the_next_price()
#[test] fn an_investment_buys_no_treasure()                            // same week with and without 1_000 into units: same treasure budget
#[test] fn the_unit_index_equals_a_scan()                              // after 200 random subscribe/redeem calls
#[test] fn house_ids_meet_no_other_holder()                            // all nodes against all groups, nations, funds, player
#[test] fn national_credibility_ignores_what_houses_hold()             // same books, purse moved into units: count_entrusted equal
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features investing`이 실패합니다.
- [ ] **3단계:** 구현합니다. **4단계:** `fund`, `bond_desk`, `asset_markets` 시험과 함께 통과합니다. **5단계:** 커밋 "Households, houses and the crown invest by type".

---

## P2. 도매상

### 과제 4: 마진, 대응, 쌓아 두지 않기 (W1-W4)

**파일:** 새로 만들기 `agents/trade_books.rs`, `tests/wholesaler_types.rs`. 고치기 `economy/markets.rs`(`dealer_offer`와 `LEAST_DEALER_MARGIN`을 쓰는 445, 485, 615줄), 그것을 부르는 `agents/bank_seizure.rs`, `agents/ventures.rs`, `commands/trade/resale.rs`, `views.rs`, 그리고 `pipeline.rs`(`local_rule::close_week` 옆).

**인터페이스, 만드는 것:**

```rust
pub fn dealer_margin(retail: i32, permille: i64) -> i32;   // max(LEAST_DEALER_MARGIN, retail * permille / 1000 rounded up)
pub fn dealer_offer(retail: i32, margin_permille: i64) -> i32;
pub fn margin_permille(world: &WorldState, rules: &DispositionRules, dealer: i32) -> i64; // type's margin >> margin_step
pub(crate) fn close_week(ctx: &mut SimContext);             // sums the week from the journals; at a quarter's end reaction, then W3
```

- `bought`와 `bought_coins`는 그 주의 상품 기록 가운데 산 쪽이 그 도매상인 것을 더합니다. 이것 때문에 거래 경로를 건드리지 않습니다.
- `weeks_thin/stock`: 도매상은 그 칸에 있는 자기 재고가 그 주 수만큼의 판매량보다 적을 때만 값을 부릅니다. 한 주 판매량은 `RetailProjection.funded_sales`를 `period`로 나눈 값입니다. 바깥 한도는 그대로 `WholesaleProjection.capacity`입니다.
- 대응: `bought < bought_before && unserved`이면 `margin_step + 1`, 최대 2. 아니면 `- 1`, 최소 0. `unserved`: 분기의 어느 주에 그 시장의 칸에 채워지지 않은 수요가 있었다는 뜻입니다(`pricing/reprice.rs`에서 `wanted`가 공급보다 큼).
- W3: `keep = max(시작 자금, bought_coins * keep_weeks / 13)`. `cash - keep`에서 그 장소의 `collect_tax`로 `config.tax_company`만큼 법인세를 내고, 나머지는 `Account::Households(market)`에 `Dividend`로 줍니다. 빚이 있거나 `blocks_new_business`인 도매상은 아무것도 내놓지 않습니다. **[리드 12-29]** 아무것도 사지 않은 분기에는 도매상이 세금도 가계 몫도 내놓지 않습니다. 코드에서 시작 자금이 0이라 초안의 하한이 없는 셈이고, 쉬던 도매상이 빈 진열대로 마지막 돈까지 내놓으면 다시는 살 수 없기 때문입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_type_sets_the_margin()          // retail 10_000: thin 200 -> offer 9_800, stock 800 -> 9_200; retail 1_000, thin: LEAST_DEALER_MARGIN (100) -> 900
#[test] fn the_margin_halves_twice_and_returns()   // 80 -> 40 -> 20 -> 20, then 40
#[test] fn every_path_to_the_dealer_asks_the_same_margin()  // projection, seizure, venture, player's sale quote
#[test] fn the_stockpiler_stops_at_twelve_weeks_and_thin_at_four()
#[test] fn the_hoard_goes_to_the_market_it_serves()  // cash 1_000 over keep, tax 10%: 100 tax, 900 to the households, cash == keep
#[test] fn an_indebted_dealer_pays_nothing_out()
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features wholesaler_types`가 실패합니다.
- [ ] **3단계:** 구현합니다. `dealer_offer(price)`를 부르던 옛 시험은 천분율 0을 넘깁니다. **4단계:** `partnership`, `liquidation`, `resale`과 함께 통과합니다. **5단계:** 커밋 "Wholesalers: margin by type, gain back to the market".

---

## P3. 왕, 국고, 발언권

### 과제 5: 국고를 채우는 세 가지 방법 (G10-G13)

**파일:** 새로 만들기 `economy/state_loans.rs`, `tests/state_loans.rs`. 고치기 `economy/fiscal.rs`(`give_from_purse`, `grant_from_purse`, `close_week`, `receipt_class`), `economy/emergency.rs`(183), `stats/journal.rs`, `stats/save.rs`, `stats/cash_tables.rs`, `stats/macro_accounts/lines.rs`, 그리고 컴파일러가 짚어 주는 나머지 전수 분기.

**인터페이스, 만드는 것:**

```rust
pub struct StateLoan { pub nation: i32, pub lender: Account, pub principal: i64, pub interest: i64,
    pub bears_interest: bool, pub asked: bool }
pub(crate) fn fill_treasury(world: &mut WorldState, nation: i32, wanted: i64) -> i64;  // replaces give_from_purse
pub(crate) fn lend(world: &mut WorldState, nation: i32, lender: Account, coins: i64, bears_interest: bool) -> i64;
pub(crate) fn repay(world: &mut WorldState, nation: i32, coins: i64) -> i64;
pub fn owed(world: &WorldState, nation: i32) -> (i64, i64);                             // (to the crown's two purses, to nobles)
```

- 나라, 빌려준 쪽, `bears_interest`마다 한 행입니다. 형태는 왕의 통치 유형을 따릅니다. 육성형은 `CrownGrant`, 맞대응형은 무상임대, 징수형은 대출. 왕실 금고가 먼저이고, 모자라기 전에 펀드 지분을 돌려주고 회사채를 되팝니다(과제 3). 그다음 왕가가, 남겨 둘 돈을 넘는 만큼만(G13), 따로 빌려준 쪽으로 적힙니다.
- 이자: 매주 `BondRate::of(world, config, !nation).weekly(principal)`을 `interest`에 더합니다. 진 빚일 뿐 연체는 없습니다.
- `crown_granted`는 지금처럼 모든 형태의 돈을 셉니다. 맞대응형의 무상임대와 징수형의 대출은 그 밖에 `Fiscal`을 건드리지 않습니다.
- 안정: `raw_state_excess >= 0`이고 밀린 지급이 0이며 나라가 지급 정지가 아니면 `stable_weeks + 1`, 아니면 0. 13부터 매주 그 주의 지급이 끝난 뒤 `repay(excess * 500 / 1000)`.
- `repay`의 순서: `asked` 행이 먼저, 그다음 나머지. 한 묶음 안에서는 이자 먼저, 다음에 원금. 금액에 따라 나누고 반올림 나머지는 앞줄부터 줍니다. 빈 행은 지웁니다.
- `short_after_king[nation]`은 `fill_treasury` 뒤에도 모자란 금액이고, 모자라지 않으면 0입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_kings_type_sets_the_form()          // set_short 1_000: improver owes 0; matcher owes 1_000 free; extractor bears interest
#[test] fn the_treasury_gets_the_same_coins_from_every_king()
#[test] fn the_second_purse_gives_only_above_its_keep()
#[test] fn thirteen_good_weeks_then_half_the_excess()  // week 12: 0; week 13 with excess 400: 200, interest before principal
#[test] fn a_bad_week_starts_the_count_again()
#[test] fn a_held_nation_repays_nothing_and_nothing_is_late()
#[test] fn the_money_rules_do_not_see_the_debt() {
    // same books, owed 0 and owed 1_000_000: pledge_cap, should_debase, debt ratio, state_spread,
    // state_service_due, base rate, statutory rate, loan rates and the year's coinage are equal
}
#[test] fn coins_are_conserved_and_the_ledger_loads_again()
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features state_loans`가 실패합니다.
- [ ] **3단계:** 구현합니다. **4단계:** `fiscal_`과 `credibility_` 시험과 함께 통과합니다. **5단계:** 커밋 "The king fills the treasury by his type".

### 과제 6: 귀족의 자본, 발언권, 왕의 표 (G8, G9, G14, G15)

**파일:** 새로 만들기 `tests/royal_vote.rs`. 고치기 `agents/investing.rs`, `agents/bond_desk.rs`, `agents/policy_system.rs`(`weigh`), `agents/state_projects.rs`(`plan`, `state_project_share`가 있는 줄), `economy/state_loans.rs`, `agents/local_rule.rs`.

**인터페이스, 만드는 것:**

```rust
pub(crate) fn help_state(world: &mut WorldState, config: &SimulationConfig, house: i32) -> i64; // G14, in the house's week
pub struct Stance { pub tolls: i64, pub licences: i64 }            // -1, 0 or 1 each
pub fn stance(kind: Ruling, facts: VoteFacts) -> Stance;
pub struct VoteFacts { pub treasury_at_target: bool, pub gate_income: (i64, i64), pub last_dir: i8,
    pub own_step: i32, pub other_steps: (i64, i64) /* sum, count */ }
// BondOffers gains nobles_state: Vec<i64>, counted only when the issuer is a state
```

- G14는 `short_after_king > 0`일 때 돕니다. 남겨 둘 돈과 `set_aside`를 넘는 금액의 `lend_permille`까지입니다. 징수형: `nobles_state`. 맞대응형: `NobleState.contract_holds[house]`이면 무상임대. 육성형: 과제 9에 지을 것이 없으면 무상임대. 과제 9가 들어올 때까지는 늘 그렇게 합니다.
- 돌려 달라고 하기: 자기 주에 `needs`(P-q)보다 적고 펀드 지분도 채권도 없는 가문은 자기 행에 `asked`를 켭니다. 아니면 끕니다.
- `gate_income_year[nation]`: 국고에 낸 `ShipperToll`, `RoadToll`, 면허 `Fee`를 그 주의 장부에서 더합니다. `vote_dir[nation]`은 그 나라의 모든 징수형이, 왕이든 귀족이든, 함께 쓰는 방향 하나입니다. 같은 숫자를 읽기 때문입니다. +1에서 시작합니다.
- `stance`: 육성형은 목표에 있으면 -1/-1, 아니면 +1/+1. 징수형은 올해 통행세와 면허 수입이 지난해보다 많으면 `last_dir`, 아니면 반대쪽. 처음은 +1이며 두 정책 모두에 씁니다. 맞대응형은 대륙의 다른 나라들 평균 단계에서 자기 단계를 뺀 부호이고 통행세에만 씁니다. 다른 나라가 없으면 0.
- `weigh`에서 집단과 로비 다음에: 가문의 발언권은 `owed` 원금과 국채의 한 해 평균에 그해 선물을 더하고 `influence_lobby_weight`를 곱한 값입니다. 태도에 따라 `total`, `tolls`, `prices`, `all_goods`에 더합니다. 그다음 왕: `total * weight_permille / 1000`을 같은 방법으로 더합니다. 둘 다 법인세와 개별 상품에는 표를 던지지 않습니다.
- G9: `state_project_share`에 왕의 유형에 따라 천분율 +200, -200, 0을 더하고 0~1 안에 둡니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn alone_the_king_reaches_step_three()        // others abstain: five yearly reviews give 1, 2, 3, 3, 3
#[test] fn two_thirds_of_the_others_turn_him_back()   // at step 0, others 1000: 670 against, 0 for: net against him moves one step
#[test] fn each_king_votes_by_his_facts()             // the table of `stance`, eight rows
#[test] fn the_matcher_reads_last_years_steps_only()  // two nations reviewed in either order give the same steps
#[test] fn a_house_that_placed_nothing_has_no_voice()
#[test] fn a_noble_helps_last_and_only_above_its_keep()
#[test] fn asking_changes_the_order_not_the_sum()     // repay(200) with and without `asked`: 200 both times, asked house first
#[test] fn the_tilt_moves_the_share_of_royal_works()  // share 300: 500 / 100 / 300
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features royal_vote`가 실패합니다.
- [ ] **3단계:** 구현합니다. **4단계:** `policy_system`, `state_projects`와 함께 통과합니다. **5단계:** 커밋 "Houses place capital and vote".

---

## P4. 통행세, 감세, 공사

### 과제 7: 영주의 통행세 (G1, G2)

**파일:** 새로 만들기 `agents/local_rule/toll.rs`, `tests/lord_toll.rs`. 고치기 `world/extras.rs`(`NodeTolls::apply_steps`, `scale_nation`), `agents/policy_system.rs`, 불러온 뒤 통행세를 다시 만드는 두 곳(`agents/merchants/system.rs`의 `refresh_tolls`, `replay_services.rs`의 `tolls_differ`), 그리고 통행세를 내는 곳: `agents/merchants/job_trip.rs`(`pay_trip_tolls`), `job_freight/payments.rs`(257, 299, 340), `flow_job.rs`(`pay_toll`), `flow_requests.rs`(470), 그리고 플레이어의 두 곳 `commands/travel.rs`(454)와 `commands/walk.rs`(204, P-p).

**인터페이스, 만드는 것:**

```rust
pub const ORDER: i32 = sim_order::LATE + 31;                 // system "agents.local_rule", one after the national review
pub fn holder_of(nodes: &NodeTable, nobles: &NobleState, region: i32) -> Option<i32>; // city_holder of core[region]
pub fn toll_move(kind: Ruling, facts: TollFacts) -> i8;       // -1, 0, 1
pub struct TollFacts { pub covers_keep: bool, pub income: (i64, i64), pub last_dir: i8, pub own: i8, pub neighbours: (i64, i64) }
impl NodeTolls { pub fn apply(&mut self, nodes: &NodeTable, banks: &NodeBanks, nation: (&[i32], Fx), lord: (&[i8], Fx)); }
// rate = base * (1 + nation step) * (1 + lord step of the node's region)
```

- 세기: 지급마다 장부 기록과 같은 버퍼에서 `toll_week[region]`에 돈을 더해, 작업자들이 같은 순서로 합치게 합니다. `local_rule::close_week`가 그 천분율 300을 귀족 소유자에게 주고(P-d), 전액을 `toll_year`에 더하고, 비웁니다. 한 해는 P-n대로 닫습니다. 왕의 영토는 아무것도 주지 않습니다. 몫은 국고가 받은 뒤에 나가므로 늘 돈이 있습니다. 지급 정지된 나라도 줍니다.
- 왕의 `covers_keep`: 국고가 목표에 있는가.
- 육성형: 채웠으면 내리고 아니면 올립니다. 징수형: 올해 수입이 지난해보다 많으면 `last_dir`, 적으면 반대쪽, 같으면 0. `toll_dir`이 +1에서 시작하므로 첫 움직임은 올리기입니다. 맞대응형: 이웃 평균에서 자기 단계를 뺀 부호, 이웃이 없으면 0. 단계는 -2~2 안에 있습니다. 모든 움직임을 먼저 계산하고 나서 적용합니다.
- 이웃: 그 지역에서 시작하는 경로의 반대쪽 끝이 속한 지역 가운데 자기 지역이 아닌 것.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn each_ruler_moves_by_his_facts()             // ten rows of `toll_move`, with equal incomes and no neighbour
#[test] fn steps_stay_within_two()                     // property: 200 years of random facts
#[test] fn the_rate_is_map_times_nation_times_lord()   // base 40 permille, nation +1 (its scale), lord +2: x 1.2
#[test] fn three_tenths_go_to_the_house_and_none_to_the_king()   // week's toll 1_000: 300 / 700; king's land 0 / 1_000
#[test] fn the_lords_part_is_no_tax_of_the_state()     // week_receipts.net_tax falls by 300
#[test] fn every_toll_path_is_counted()                // sum of toll_week == sum of RoadToll and ShipperToll records less late ones; with a trip and a walk of the player
#[test] fn a_loaded_world_charges_the_lords_tolls()    // lord step 2, save, load: same tariff and surcharge, `tolls_differ` finds nothing
#[test] fn a_territory_without_people_or_roads_stands_still()
#[test] fn one_and_eight_workers_count_the_same()
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features lord_toll`이 실패합니다.
- [ ] **3단계:** 구현합니다. **4단계:** `gates`, `on_tiles`와 함께 통과합니다. **5단계:** 커밋 "The house of the core town sets its territory's toll".

### 과제 8: 감세 (G3)

**파일:** 새로 만들기 `agents/local_rule/relief.rs`, `tests/lord_relief.rs`. 고치기 `agents/nobles.rs`(`collect_tax`).

**인터페이스, 만드는 것:** `pub fn relief_move(kind: Ruling, facts: ReliefFacts) -> i8; pub fn relieved(share: i64, step: i8, rules: &DispositionRules) -> i64;`와 `ReliefFacts { supply_permille: i64, covers_keep: bool, own: i8, neighbours: (i64, i64) }`.

- `collect_tax`에서 `node`에 자리 잡은 가문의 몫(마을은 `shares[2]`, 도시는 `shares[1]`)을 감세만큼 덜 걷되, `rest`는 여전히 몫 전체만큼 줄입니다. 국가와 위 영주는 받던 만큼 받습니다. `collect_allotted_tax`는 그대로입니다.
- 육성형: 공급이 900 아래이고 남겨 둘 돈을 채웠으면 +1, 아니면 -1. 징수형: -1(0까지). 맞대응형: 도로 이웃의 평균 쪽 부호. 단계는 0~2.

- [ ] **1단계: 실패하는 시험:** `the_payer_keeps_what_the_house_forgoes`(세금 1_000, 마을 몫 200, 단계 2: 내는 쪽 900, 마을 100, 나머지 그대로), `relief_leaves_no_debt`, `the_kings_share_everywhere_is_untouched`, `each_ruler_moves_by_need`(여섯 줄), `trading_companies_pay_as_before`.
- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features lord_relief`가 실패합니다. **3단계:** 구현합니다. **4단계:** `income_tax`와 함께 통과합니다. **5단계:** 커밋 "A house may forgo part of its tax".

### 과제 9: 가문의 도로 (G4, G5, G7)

**파일:** 새로 만들기 `agents/local_rule/works.rs`, `tests/lord_works.rs`. 고치기 `world/works.rs`(`WorkHolder::House(i32)`), `world/works/save.rs`(코드 `-1000 - node`), `agents/roads.rs`(지갑에서 내는 `pay_upkeep`), `agents/road_works.rs`, `views/trails.rs`, `agents/state_projects/on_tiles.rs`(`free_land`, `plan_on`을 둘 다 쓸 수 있게).

**인터페이스, 만드는 것:**

```rust
pub enum LocalWork { Road { route: i32, tiles: Vec<u32> }, Farm { tile: u32, def: i32 } }
pub fn choose(world: &WorldState, s: &Services, house: i32) -> Option<(LocalWork, i64)>;   // the work and its price
pub(crate) fn year(ctx: &mut SimContext, house: i32);    // sets aside, frees or begins; after toll and relief
```

- 통행세와 감세를 검토한 뒤 한 해에 한 번 떼어 두기. 남겨 둘 돈을 넘는 금액의 유형별 몫(800/400/500)을 공사비까지 `set_aside`에 더합니다. `choose`가 `None`이면 그 돈을 풉니다. 마을의 의뢰는 지금처럼 지갑을 다 쓸 수 있습니다. 그래서 한 해의 검토는 `set_aside = min(set_aside, max(0, 지갑 - keep))`로 시작합니다. `set_aside`가 공사비를 채우고 가문에 진행 중인 공사가 없으면 `sites::open_site`로 현장을 엽니다. [건축 경쟁 계획](2026-12-27-building-race.ko.md)의 과제 K1과 K2에 따라 매주 현장에서 자재비와 품삯을 냅니다. 지급액만큼 `set_aside`를 줄이고 의뢰에서 돌려받은 금액을 다시 더합니다(K-h). 현장의 기간과 진척도 조건을 채우면 도로가 완공됩니다. 유지비는 완공 뒤부터 냅니다.
- 육성형: 공급이 `lord.relief_need_permille`(900) 아래이고 빈 타일이 있으면 농지, 아니면 도로. 징수형: 농지와 도로 가운데 본전을 빨리 뽑는 쪽(P-h). 맞대응형: 이웃이 지난 52주 안에 가장 늦게 끝낸 공사의 종류. 같은 주에 둘이면 번호가 작은 노드.
- 타일 도로가 없으면(`TileGround::of`가 `None`) 가문은 아무것도 짓지 않습니다.
- 과제 10 전까지 `choose`는 농지를 내놓지 않습니다.
- 과제 K1과 K2가 먼저입니다. 두 과제로 `world.works`가 이미 버전 2가 되었으므로 그 형식에 보유자 코드를 더합니다. 위 선택 규칙은 K7과 K9가 공사 후보를 늘리기 전의 단계에 적용합니다.

- [ ] **1단계: 실패하는 시험**, `common::on_tiles::build` 위에서: `a_house_saves_until_it_can_pay_and_then_builds`, `a_request_that_took_the_coins_puts_the_work_off`, `three_tiles_at_most_all_in_its_own_land`, `the_house_pays_the_upkeep_to_the_place`, `an_unpaid_road_decays_and_is_lost`, `the_state_plans_first_and_only_a_road_may_cross_a_farm_tile`, `an_extractor_paves_only_where_it_takes_the_toll`, `no_work_frees_the_sum`, `a_work_of_a_house_loads_again`, `without_tiles_nothing_is_built`.
- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features lord_works`가 실패합니다. **3단계:** 구현합니다. **4단계:** `works`, `roads::tile_tests`와 함께 통과합니다. **5단계:** 커밋 "Houses pave their own roads".

### 과제 10: 가문의 농지 (G6)

**파일:** 새로 만들기 `agents/local_rule/farm.rs`, `tests/lord_farm.rs`. 고치기 `agents/state_projects.rs`(`open_facility`의 가운데 부분을 함께 쓰게), `agents/share_capital/companies.rs`(`listing_room`), `agents/asset_markets.rs`(`list`, `buy_back`), 시설의 폐쇄, 경매, 파산.

**인터페이스, 만드는 것:** `pub(crate) fn open_farm(ctx: &mut SimContext, house: i32, tile: u32, def: i32) -> i32; pub fn is_lords_farm(world: &WorldState, f: usize) -> bool; // a share row held by a house`

- 가문은 농지 조성비와 농장 개장 비용을 떼어 둡니다. 과제 9와 같이 매주 현장을 거쳐 농지 조성에 드는 자재비와 품삯을 냅니다. 농지가 준비되면 시작 자금과 종자 비용을 농장을 열 때 내고, `family_at_node`가 아무도 찾지 못한 경우 새 개인사업체의 출자금도 그때 냅니다. 개장하려면 남겨 둘 돈 외에 충분한 자금이 있어야 하며, 지급액만큼 떼어 둔 돈을 줄입니다. 시설의 소유자는 그 사업체이고 `OWNER_NPC`입니다. 주식 행 하나: `house_holder(house)`, 발행 주식의 천분율 400.
- `is_lords_farm`인 동안 `listing_room`은 0이고 `buy_back`은 가문의 행을 건너뜁니다. 가문은 그 행을 팔지 않습니다. 시설이 닫히거나 경매로 새 주인에게 가면 행을 지웁니다. 주주에게 남은 돈은 다른 주주처럼 `pay_share_holder`로 줍니다.
- 징수형은 농지 조성비와 개장 비용의 합이 예상 이익 가운데 가문이 8년 동안 받을 몫 이내인지 봅니다. 한 해 몫은 `agents/investment.rs`가 같은 장소의 같은 유형에서 기대하는 연간 이익의 400천분율입니다.

- [ ] **1단계: 실패하는 시험:** `the_family_owns_and_the_house_holds_four_tenths`, `a_place_without_a_family_gets_one`, `dividends_reach_the_house`(1_000을 나누면 400이 `Account::Noble`로), `the_farm_lists_no_shares_and_buys_none_back`, `a_failed_farm_takes_the_row_with_it`(폐쇄, 경매, 파산), `the_house_loses_no_more_than_it_put_in`, `coins_are_conserved_when_a_farm_opens`.
- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features lord_farm`이 실패합니다. **3단계:** 구현합니다. **4단계:** `share_capital`, `state_projects`와 함께 통과합니다. **5단계:** 커밋 "Houses found farms with a family of the place".

---

## P5. 은행과 로비

### 과제 11: 은행 방침, 펀드, 로비 (B1-B3, O1)

**파일:** 새로 만들기 `tests/bank_types.rs`. 고치기 `agents/private_banks/shares.rs`(`policy`, `rate_offset`), `agents/private_banks/system.rs`, `agents/private_banks/invest.rs`, 펀드가 새 주식을 사는 곳, `agents/policy_system.rs`(`gather_groups`), `agents/policy.rs`(구역 버전 + 1: `last_group_influence: Vec<i64>`).

**인터페이스, 만드는 것:** `pub fn type_policy(style: u8, own_rate: Fx, postal_rate: Fx, config: &SimulationConfig) -> BankPolicy; pub(crate) fn set_type_policies(world: &mut WorldState, config: &SimulationConfig); // at the start of each quarter`

- `policy`와 `rate_offset`은 모든 무역은행에서 은행의 행을 읽고, 우체국 은행은 기본값을 지킵니다. `set_type_policies`는 플레이어가 지배하는 은행을 건너뜁니다.
- 맞대응형: -200..=200 가운데 `own * (1000 + offset) / 1000 < postal`인 가장 큰 정수 천분율. 두 이자율은 지난 분기를 닫을 때의 값입니다. 없으면 -200. 배당과 펀드 수수료는 기본값 그대로입니다.
- B2: 보수형 은행의 펀드는 `quarter_premium`이 1100을 넘는 동안 새 주식을 사지 않습니다.
- O1: `gather_groups`에서 지원 습관이 정합니다. 관습형은 지금처럼 냅니다. 계산형은 `last_group_influence * 1000 >= 50 * last_influence[nation]`일 때만 냅니다. 검소형은 내지 않습니다.

- [ ] **1단계: 실패하는 시험:** `each_type_has_its_policy`(-100/150/40, 50/250/10), `the_matcher_ends_just_under_the_postal_rate`(자기 이자율 1000 원시값, 우체국 900, 1000, 1500, 600 원시값: offset -101, -1, 200, -200), `the_postal_bank_and_the_base_rate_do_not_move`, `a_player_who_takes_the_bank_over_sets_it_and_the_type_returns_next_quarter`, `a_prudent_fund_waits_in_a_dear_market`, `a_free_rider_pays_from_fifty_permille_on`, `frugal_owners_pay_nothing`, `full_reserves_hold`(한 분기 동안 `common::banks::assert_full_reserve`).
- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features bank_types`가 실패합니다. **3단계:** 구현합니다. **4단계:** `private_banks`, `policy_system`과 함께 통과합니다. **5단계:** 커밋 "Trade banks and owners act by type".

---

## P6. 보험과 운송업자

### 과제 12: 상인 길드의 보험 경쟁 (U1-U3, MG3)

지역 길드 계획의 묶음 A 다음에 짓습니다. 지역마다 상인 길드가 하나 있습니다(`GuildIndex::merchants`). 한 여행의 경쟁자는 출발 지역의 길드, 도착 지역의 길드, 상인 자신의 길드입니다.

**파일:** 새로 만들기 `tests/guild_insurance.rs`. 고치기 `agents/groups.rs`(`insurance_guild`), `agents/merchants/system.rs`(`refresh_insurers`), `agents/merchants/job.rs`(`JobPlaces`), `agents/merchants/job_trip.rs`(`buy_protection`, `roll_encounter`, `insurer`), `agents/trade_books.rs`, 그리고 플레이어 쪽의 `commands/travel.rs`(`premium`, `pay_premium`, `TripRisk`, `settle_trip_claim`), `commands/journey.rs`, `commands/walk.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct Insurer { pub account: Account, pub premium_permille: i64 }
pub fn trip_insurer(world: &WorldState, services: &Services, from: i32, to: i32, own: Option<i32>) -> Option<Insurer>;  // lowest rate, then own, then lower row
pub fn premium_move(style: u8, step: i8, covered: bool, undercut_by: Option<i8>) -> i8;
```

- 돈이 `claims_last` 이상인 길드가 보험을 맡을 수 있습니다. 요율: `insurance_premium` 곱하기 (1000 - 100 x 단계) / 1000. 상인 자신의 길드에서는 여행이 어디로 가든 조합원 할인을 그 위에 더합니다. 상인은 가장 싼 곳을 고르고, 같으면 자기 길드입니다. 맡을 수 있는 길드가 없으면 지금처럼 출발지의 가계가 보험을 맡습니다.
- `trade_books::close_week`가 길드별로 `Premium`과 `Claim` 기록을 더합니다. 한 해의 마지막 주에는 모든 움직임을 먼저 계산하고 나서 적고, `claims_last`를 넣고, 한 해를 비웁니다.
- 할인형: 한 해의 보험료가 보험금 이상이면 단계 + 1, 3까지. 아니면 - 1, 0까지. 담합형: 0. 지난해 자기 지역의 도로가 이어지는 지역의 상인 길드가 그 아래에 있었으면 그 가운데 가장 낮은 단계로 갑니다. 아무도 그러지 않은 해가 지나면 0으로 돌아옵니다. 여기서는 할인형의 단계만 세고 다른 담합형의 단계는 세지 않습니다. 설계서의 표대로 담합형 둘은 표준 보험료를 지킵니다 **[Lead 12-29, 작업 12에서]**.
- 모든 상인 길드의 요율과 능력은 한 주에 한 번, 상인이 움직이기 전에 계산합니다. 여행은 그 가운데 많아야 셋을 비교합니다. `buy_protection`이 돈을 낸 보험사를 돌려주고 `roll_encounter`가 그것을 받습니다(P-j).
- 플레이어도 할인까지 같은 규칙으로 삽니다. 견적이 보험사를 정하고, `pay_premium`이 그곳에 내고, `TripRisk`가 `insurance` 표시 대신 그 보험사를 `settle_trip_claim`까지 가져갑니다. 지금은 둘이 따로 길드를 찾으므로, 길드가 여럿이면 보험료를 받은 곳과 보험금을 줄 곳이 달라질 수 있습니다. 플레이어에게 자기 길드란 상인 길드의 조합원 자격입니다.

- [ ] **1단계: 실패하는 시험:** `the_cheapest_of_start_end_and_own_insures`, `a_guild_of_neither_end_does_not`, `a_member_stays_on_a_tie`, `a_poor_guild_is_passed_over`, `without_an_able_guild_the_households_insure`, `the_guild_that_took_the_premium_pays_the_claim`, `so_it_is_for_the_player_by_road_and_on_foot`, `undercutter_and_cartel_move_by_the_year`(`premium_move` 여덟 줄), `one_and_eight_workers_insure_the_same`.
- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features guild_insurance`가 실패합니다. **3단계:** 구현합니다. **4단계:** `merchants`와 함께 통과합니다. **5단계:** 커밋 "Merchant guilds of both ends compete for a trip".

### 과제 13: 운송업자의 이윤과 기록 (T1, T2)

**파일:** 새로 만들기 `tests/carrier_record.rs`. 고치기 `agents/intermediation/carriage/quote.rs`(`freight_forecast`, `CarriageQuote`), `CarriageFaultForecast::default()`를 넘기는 곳(`quote.rs`, `quote/prospect.rs`, `facilities/remote_sale/quotes.rs`), 운송의 정산(`carriage/settlement.rs`).

**인터페이스, 만드는 것:**

```rust
pub fn marked_up(least: i64, style: Option<u8>, rules: &DispositionRules) -> i64;   // rounded up; None: least
impl CarriageQuote { pub fn least(&self) -> i64; pub(crate) fn come_down_to(&mut self, most: i64) -> bool; } // false: under least
pub fn fault_forecast(books: &TradeBooks, carrier: i32, cargo_value: i64) -> CarriageFaultForecast;
```

- 이윤: `minimum_freight` 위에 천분율로 cautious 100, normal 50, aggressive 0. 고객의 판정에서 이윤을 붙인 운임이 아무 이득도 주지 못하면, 부르는 쪽이 아직 이득이 남는 최대 금액으로 `come_down_to`를 해 보고, 그래도 안 되면 지금처럼 제안을 버립니다.
- 기록: 운송이 끝나면 `loads + 1`, 업체 자신의 잘못으로 늦거나 잃었으면 `faults + 1`. 습격은 잘못이 아닙니다. 한 해를 닫을 때 둘 다 반으로 줄입니다(P-n). `damages = cargo_value * faults / max(loads, 1)`, `weeks_late`는 0. 짐을 나른 적 없는 새 업체는 손해 예상이 없습니다.

- [ ] **1단계: 실패하는 시험:** `the_founders_character_sets_the_markup`(1_000: 1_100, 1_050, 1_000), `a_firm_comes_down_before_it_loses_the_load_but_not_under_its_least`, `a_clean_dearer_firm_beats_a_faulty_one`, `a_raid_is_no_fault`, `the_record_halves_each_year`, `an_entrant_starts_clean`.
- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features carrier_record`가 실패합니다. **3단계:** 구현합니다. **4단계:** `carriage`, `remote_sale`, `contract`와 함께 통과합니다. **5단계:** 커밋 "Carriers ask by character and pay for their record".

---

## P7. 세계 전체

### 과제 14: 모든 규칙을 함께, 그리고 문서

**[Lead 12-30]** 과제 14는 지역 길드 계획의 과제 R17과 함께, 그 계획의 묶음 G 다음에 한 묶음으로 짓는다. 두 과제가 똑같이 적은 세 가지 확인은 두 계획의 규칙을 모두 켠 세계에서 한 번만 쓰고, 어느 쪽의 시험도 빼지 않는다.

**파일:** 새로 만들기 `tests/dispositions_world.rs`. 고치기 `views/dispositions.rs`, `Docs/GDD/03_Decisions.md`, 설계서 8절에 적힌 문서들, 결정 기록.

- 이제 보여 줄 값에 담기는 것: 장소의 가문과 왕은 두 유형, 통행세 단계, 감세 단계, 진행 중인 공사. 은행, 길드, 도매상은 유형과 단계. 나라는 왕실과 귀족에게 진 빚(`state_loans::owed`). 운송업자는 기록.

- [ ] **1단계: 시험:**

```rust
#[test] fn a_year_with_all_rules_conserves_every_coin()        // sample map, 52 weeks, assert_conserved each week
#[test] fn one_and_eight_workers_give_the_same_world()         // 26 weeks, equal save bytes
#[test] fn save_load_and_go_on_gives_the_same_week()           // at weeks 6, 13 and 51
#[test] fn swapping_the_kings_type_moves_no_money_rule()       // the comparison of Task 5, on this world after 26 weeks
#[test] fn every_type_is_shown_and_no_hidden_one()
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features dispositions_world`가 통과합니다. 실패하면 그 규칙을 맡은 과제에서 고칩니다. 시험 하나가 1분을 넘으면 주 수를 줄이고 보고서에 적습니다.
- [ ] **3단계:** 작업 공간 전체에 묶음 관문을 돌립니다.
- [ ] **4단계:** 리드가 DEC 번호를 적습니다. 8절의 문서를 지은 규칙에 맞게 고칩니다. 기록 한 건에 규칙, 자리표시 값, 이 계획의 P-a~P-r를 적습니다.
- [ ] **5단계:** 커밋 "Dispositions: whole-world checks and texts".

## 밸런싱에 넘기는 것

이 계획에 들어 있지 않으며, 긴 실행은 먼저 사용자의 말이 있어야 합니다. 지켜볼 선은 설계서 9절에 있습니다. 거기서 네 질문이 다시 나옵니다. 도매상 없는 시장이 몇 곳인지, 도매상이 쌓아 둔 돈의 첫 지급이 얼마나 큰지, 가문이 도로나 농지를 살 수 있는지, 그리고 펀드에 돈이 쌓이는지. 펀드는 매주 가진 돈을 모두 채권과 새 주식에 내놓지만, 가문과 왕까지 손님이 되면 살 것보다 돈이 많을 수 있습니다.

**알고도 그대로 두는 것:** 펀드는 국채를 사므로, 왕이 펀드에 넣은 돈이 돌아서 자기 나라 국채에 닿을 수 있습니다. 그래도 국채 한도와 가산금리는 바뀌지 않습니다. 한도는 예상 세금을, 가산금리는 국가 자신의 기록을 따르기 때문입니다. 한도 안에서 국채를 살 사람이 나타나기 쉬워질 뿐입니다.

## 규칙마다 짓는 곳

| 규칙 | 과제 | 규칙 | 과제 |
|---|---|---|---|
| C1-C6 | 1, 14에서 확인 | G8, G9, G14, G15 | 6 |
| I1-I7 | 3 | W1-W4 | 4 |
| N1-N4 | 2 | B1-B3, O1 | 11 |
| G1, G2 | 7 | U1-U3 | 12 |
| G3 | 8 | T1, T2 | 13 |
| G4, G5, G7 | 9 | V1, V2 | 1, 과제마다의 단계, 14 |
| G6 | 10 | G10-G13 | 5 |
