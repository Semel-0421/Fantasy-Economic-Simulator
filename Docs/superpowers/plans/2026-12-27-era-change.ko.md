> **짓는 때:** 시간 증가 수리의 3단계가 닫히기 전에는 아무것도 짓지 않습니다. 묶음 A가 모든 시대를 한 번에 불러와, 그 단계의 관문이 재는 시간과 메모리를 움직이기 때문입니다. 그 뒤, N2 말고는 1시대 규칙을 바꾸지 않는 묶음 A와 B는 기다리는 네 계획(성향, 지역 길드, 위엄, 건축 경쟁)보다 먼저 짓는 것이 가장 좋고, 묶음 C부터 H까지는 그 계획들 다음, 밸런스 패치 바로 앞입니다. 날은 상위 세션이 정합니다. 그때까지는 문서일 뿐입니다. **[검토 3]**
>
> **상태:** 연구 체계가 들어간 설계를 사용자가 승인하고 상위 세션의 검토를 통과한 뒤, 2026-12-27에 새로 썼습니다. 이 계획에 대한 상위 세션의 검토(12-28)는 네 가지에서 막았습니다. 그 네 가지와 나머지 지적을 고쳐 넣었고, 고친 곳마다 **[검토 3]**을 붙였으며 끝에 목록이 있습니다. 상위 세션의 두 번째 확인에서 네 가지는 고쳐졌고, 고칠 곳 일곱이 더 나왔습니다. 그곳에는 **[검토 4]**를 붙였고 목록도 따로 있습니다. 그 상태에 대한 반론 검토(12-28)는 돈에 관한 세 가지와 작은 두 가지를 찾았습니다. 그곳에는 **[검토 5]**를 붙였고 목록도 있습니다. 다음: 상위 세션이 그곳을 읽고, 같은 검토자에게 한 번 더 맡깁니다. 영어 원본: `2026-12-27-era-change.md`. 코드 블록은 원본과 같습니다.

# 플레이 중 시대 변화: 구현 계획

> **작업 에이전트에게:** 필수 하위 스킬: superpowers:subagent-driven-development 또는 superpowers:executing-plans로 이 계획을 과제별로 구현합니다. 단계는 체크박스(`- [ ]`)로 추적합니다. 역할, 리뷰, 관문은 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 따릅니다.

**목표:** 한 게임이 1시대부터 4시대까지 살아갑니다. 주인과 국가가 업종별로 연구하고, 가장 많이 낸 쪽이 5년 동안 권리를 갖습니다. 주인은 이익이 되고 기계를 살 수 있을 때 작업장을 바꾸고, 가격은 만드는 비용을 따라가며, 뒤처진 작업장은 문을 닫고 땅을 다음 사람에게 넘깁니다.

**구조:** 모든 시대를 한 번에 불러옵니다. 시설 종류는 레시피를 네 개까지 갖고 이것을 *방식*이라 부릅니다. 작업장 행마다 어느 방식을 돌리는지 적습니다. 나머지는 새 저장 구역 두 곳에 둡니다. `agents.research`(점수, 연구소, 권리, 기술 수준)와 `agents.eras`(거래되는 재화, 비용 지수)입니다. 새 방식과 새 종류 앞에는 언제나 질문 하나, `may_use`가 있습니다. 어떤 곳에서 레시피가 얻는 이익은 타입 하나가 되어 투자자, 연간 검토, 연구 선택, 플레이어 미리보기가 함께 씁니다. 기계는 농장의 첫 씨앗처럼 삽니다.

**기술:** Rust, `engine/`(데이터는 fes-data, 규칙은 fes-sim). 화면은 `Tools/v44`. 새 의존성은 없습니다.

**설계서:** `Docs/superpowers/specs/2026-12-27-era-change-design.md`(2026-12-27 사용자 승인, 상위 세션 검토 통과). M5 같은 규칙 이름은 설계서의 이름입니다. 규칙은 설계서에 있고, 이 계획에는 파일, 이름, 설계서가 비워 둔 값, 시험이 있습니다. 설계서의 12절과 16절까지, 둘 다 읽으십시오.

## 전체 제약

- 그때의 `rust-port`에서 시작합니다. 아래 이름과 줄 번호는 2026-12-27에 `405f6406`에서 읽었습니다. **과제 1 전에:** 여기 나오는 경로와 함수를 모두 찾아보고, 바뀐 것을 과제 보고서에 적고, 규칙이 더는 맞지 않을 때만 멈춥니다.
- `S/`는 `engine/fes-sim/src/`, `D/`는 `engine/fes-data/src/`입니다.
- 숫자는 모두 데이터 파일의 임시값이며 `data/free`와 `data/fullscale`에 똑같이 둡니다. 코드에는 등급 4개, 13주, 52주 말고는 숫자를 쓰지 않습니다.
- **시대가 (1, 1)이면 아무것도 바뀌지 않습니다.** 숫자도, 번호 순서도, 결과도 같습니다. 예외는 둘입니다. 과제 6(N2), 그리고 과제 21(X2는 모든 게임에서 닫은 작업장의 땅을 팝니다. 지금 (1, 1)의 플레이에서 작업장을 닫는 규칙은 없고, 0주 전의 역사만 닫습니다, `WorkedOutMine`) **[검토 3]**.
- 고정소수점만(`Fx`, `i64`, 합과 곱은 `i128`), 순서 있는 맵만 쓰고, 부동소수점과 새 난수는 없습니다. 작업자 1명과 8명의 결과가 같습니다. 연구, 권리, 문 열기, 검토, 지수는 한 스레드에서 번호순으로 돕니다.
- 어떤 규칙도 돈을 만들거나 없애지 않습니다. 통화 증가, 기준금리, 주조, 국채 한도는 이 계획의 것을 읽지 않습니다(P5, S5, D10).
- 결정, 지급, 변경은 호출 하나에서 끝납니다. 절반만 바뀐 상태가 저장되는 일은 없습니다.
- `engine/clippy.toml`의 한도(인지 복잡도 15, 함수 80줄, 인자 7개, 중첩 4)와 파일 1,000줄. `S/agents/investment.rs`는 이미 넘었으므로 과제 5가 자리를 만듭니다.
- 동작마다 실패하는 시험에서 시작합니다. 시험은 규칙을 확인하고, 경제의 기록된 숫자는 확인하지 않습니다. 여기 시험은 모두 짧습니다. 여러 해를 도는 실행은 사용자의 허락 없이는 하지 않습니다.
- 과제 사이에 만든 저장이나 이 계획 전의 저장은 열리지 않아도 됩니다(데이터 해시가 다름, `tests/old_save.rs`). 변환기는 만들지 않고, 새 구역 둘은 끝까지 버전 1입니다.
- `S/agents/production/bankruptcy.rs`, `S/agents/share_capital/*`, `S/agents/bank_system.rs`, `S/agents/bank_seizure.rs`, `S/commands/bank.rs`, `S/economy/markets/lots*`는 그 묶음이 합쳐지기 전에는 건드리지 않습니다. 과제 22에는 주식 표를 비우는 `clear`가 필요합니다. 그때도 닫혀 있으면 계획자에게 먼저 묻습니다.
- 경로를 적어 스테이징하고, 과제마다 커밋 하나, 공동 작성자 줄은 에이전트 자신의 것. 묶음마다 풀 리퀘스트 하나입니다.

**과제마다의 관문**(`engine/`에서): 과제 자신의 시험, 그다음 `cargo fmt --check`와 `cargo clippy --all-targets --all-features -- -D warnings`. **묶음마다의 관문:** `cargo nextest run --workspace --all-features`.

**과제마다의 단계**(따로 적지 않으면): **1** 거기 적힌 시험을 쓴다. **2** 돌려서 실패(또는 컴파일 실패)를 본다. **3** 구현한다. **4** 시험과 관문을 통과한다. **5** 적힌 제목으로 커밋한다. 체크박스는 이 단계를 뜻합니다.

**"바뀐 것 없음" 확인**(과제 1, 2, 4, 5, 7, 9, 11, 14, 18, 22의 끝): 표본 세계를 앞 커밋과 과제 커밋에서 만들어 26주를 돌리고, 과제가 구조를 바꾼 구역을 뺀 모든 저장 구역의 바이트를 비교합니다. 뺀 구역은 보고서에 적습니다. 과제 9는 장부(`journal`)도 뺍니다. 기록이 하나이던 곳에 둘이 생기기 때문입니다 **[검토 3]**. 여기 쓴 도구는 버립니다.

통합 시험은 `engine/fes-sim/tests/`의 새 파일에 두고, 각각 `tests/main.rs`에 `mod` 줄로 더합니다. 도우미: `common::{build_sample, sample_config, assert_conserved, assert_saved_and_loaded}`. 과제 2에서 새로 만드는 `tests/common/eras.rs`: `build_in((start, last), seed)`, `know(sim, nation, era)`(그 시대와 그 앞 시대의 항목을 모두 끝냄), `know_one(sim, nation, trade, era)`, `shelve(sim, node, good, units)`, `fund(sim, group, coins)`.

## 묶음

| 묶음 | 과제 | 설계서 | 먼저 필요한 것 | 무게 |
|---|---|---|---|---|
| A 불러오기 | 1-3 | 7.1, 7.3, R1, R2 | - | 데이터와 저장: 가장 강한 리뷰어 |
| B 방식 | 4-7 | 7.4(M3, M8), N2, N3, C1, C2 | A | 규칙: 가장 강한 리뷰어 |
| C 변화 | 8-12 | 7.3-7.6, 7.9, 7.11 | A, B | 돈: 가장 강한 리뷰어 |
| D 연구와 권리 | 13-17 | R3-R14, C4, S5 | C | C와 같음 |
| E 품질 | 18 | R15, R16 | D | C와 같음 |
| F 에테르, 뒤처진 작업장 | 19-22 | 7.7, 7.8 | C, D | C와 같음. 22는 모든 표를 건드림 |
| G 통계, 화면 | 23, 24 | 7.10, 7.12 | D, E | 24는 Codex |
| H 밸런싱 | 25 | 10 | 전부 | 실행은 사용자의 허락이 필요 |

과제 3 다음에 멈춥니다. 자유 모드가 시대를 둘 담을지 넷 담을지를 측정이 정합니다. A와 B는 C 없이 합쳐도 됩니다. 아무것도 열리지 않기 때문입니다. C와 D는 각각 통째로 합쳐야 합니다. C까지만 있어도 플레이에서는 아직 열리는 것이 없습니다. 항목을 끝내는 것은 연구뿐이기 때문입니다. 묶음 C에서는 항목을 손으로 끝냅니다. 만드는 쪽과 리뷰하는 쪽은 때가 되면 묶음마다 고르고, 반대쪽이 리뷰합니다.

**기다리는 계획과 함께 쓰는 곳** **[검토 3]**. 둘 가운데 나중에 짓는 쪽이, 먼저 지은 쪽이 그곳을 어떻게 바꿨는지 찾아봅니다.

| 이 계획 | 기다리는 계획 | 함께 쓰는 곳 |
|---|---|---|
| 9, 21, 22 | 성향, 과제 9와 10 | `open_farm`이 `open_facility`의 가운데 부분을 이어받음. `free_land`와 `plan_on`. 가문 농장의 닫기, 경매, 파산. 가문의 지분 행은 그 행을 다시 쓰기 전에 사라집니다(과제 22, 8행) |
| 19 | 건축 경쟁, K2와 K7 | `state_projects.rs`의 `plan`, `site`, `cost_of`, `start_next`, `finish`. 국가 공사의 순서(과제 19) |
| 21 | 건축 경쟁, K1과 K2 | `world/works.rs`와 그 저장. 건축 경쟁이 `world.works`를 버전 1에서 2로 한 번 올립니다. 과제 21은 버전 3, 건축 경쟁이 아직 합쳐지지 않았으면 2를 씁니다 |
| 6, 20 | 지역 길드, R6 | 그 계획이 계획량을 올리는 몫은 `market_output`에서 더하며, 과제 6부터 그곳은 시설별 계획을 읽습니다. 그 몫은 `used`에 닿으면 안 됩니다. X1은 길드가 맡은 양이 아니라 시장이 원하는 양을 묻습니다 |
| 1, 12 | 지역 길드, R16과 Q-s | "불러온 시대의 레시피"는 "주인이 쓸 수 있는 방식"(`research::usable`)이 됩니다 |
| 2 | 건축 경쟁, 그 설계의 241줄 | 모드 스위치가 "시대처럼" 저장에 있다는 말이 맞는 말이 됩니다 |

## 새 파일과 함께 쓰는 상태

| 파일 | 담는 것 |
|---|---|
| `D/research.rs`, `data/*/research.csv` | 항목 41개: `trade,era,points,before`. 마지막 열은 `trade:era`를 세로줄로 이은 것 |
| `D/config/eras.rs`, `D/config/research.rs` | 아래 키. `config.eras: EraRules`, `config.research: ResearchRules` |
| `S/agents/research.rs`, 폴더 `research/` | `Research`, `ResearchSystem`, `may_use`. `tree.rs`(R1-R3, R6, R9), `houses.rs`(R4, R5), `rights.rs`(R10-R13), `abroad.rs`(R14), `choice.rs`(R8), `state.rs`(R7), `quality.rs`(R15, R16) |
| `S/agents/eras.rs`, 폴더 `eras/` | `TradeState`, `EraSystem`. `doors.rs`(U1), `shares.rs`(`MethodShares`), `change.rs`(`MethodChange`), `review.rs`(M1-M9), `left_behind.rs`(X1-X3) |
| `S/agents/recipe_profit.rs` | `RecipeSite`: 어떤 곳에서 레시피가 얻는 이익 |
| `S/agents/production/machines.rs` | 기계의 견적과 구매 |
| `S/agents/plots.rs`, `S/agents/facilities/rows.rs` | 땅의 주인이 바뀜(X2), 행을 다시 씀(X5) |
| `S/economy/usual_prices.rs` | P1, P2 |
| `S/commands/{method,research}.rs`, `S/views/{eras,research}.rs` | C1, C4 / C2, T1, T4 |
| `engine/fes-sim/examples/era_report.rs` | 측정(과제 3)과 밸런싱(과제 25) |

| 구조체 | 저장하는 것 | 과제 |
|---|---|---|
| `TradeState`, `agents.eras` | 기본 재화별 `in_trade`, `figure`(1시대 시작 때 1000). 시장 칸별 `wishes`(이번 분기에 찾았지만 없던 기계). 과제 23의 해마다 쌓이는 행 `curve`와 `royalties` **[검토 5]** | 2, 11, 10, 23 |
| `Research`, `agents.research` | 낸 사람과 `finished`가 있는 점수. 연구가 있는 연구소. 권리, 거저 쌓이는 점수, 다른 국가의 사용권. 올해와 지난해의 로열티 `books` **[검토 5]**. 국가가 고른 항목. 기술 수준 | 2, 13, 14, 17, 16, 18 |
| `FacilityTable`, 버전 6 | `method`, `method_turn`. `due`, `closed` **[검토 4]** | 4. 20 |
| `StandingCrops`, 그대로 | `Closing`의 네 번째 값 `WhenFree` **[검토 3]** | 20 |
| `LandState`, 버전 2. `world.works`, 다음 버전 | `closed: Vec<ClosedPlot>`. `Work.facility` | 21 |
| 통계, `stats.history`, `STATS_VERSION`(12-27에 27): 두 과제에서 각각 다음 번호 **[검토 5]** | 새 `TransferKind`. `second_year` 대신 `PriceEvidence.baskets`, `reference` 대신 `StatsSeries.references` | 14. 23 |
| `MarketStore`, 저장하지 않고 `TradeState`에서 채움 | `good_in_trade`, `good_usual_price`. 고정값 `good_full_demand`(모두 등급별 재화 번호) | 2, 11 |

`config.csv`의 새 키:
- `era.changes_per_place,2` · `era.change_rest_years,3` · `era.customary_share_permille,250` · `era.thrifty_payback_years,2` · `era.figure_step_permille,300` · `era.figure_floor_permille,100` · `era.basket_years,2` · `era.left_loss_years,3` · `era.left_use_permille,300` · `era.closures_per_place,1` · `era.row_rest_years,2`
- `research.points_a_week,100` · `research.pay_a_week,20000` · `research.extra_1y_permille,0` · `research.extra_2y_permille,50` · `research.extra_4y_permille,150` · `research.extra_8y_permille,300` · `research.break_off_weeks,13` · `research.idle_years,2` · `research.houses_an_owner,2` · `research.adoption_years,15` · `research.least_return_permille,2000` · `research.right_years,5` · `research.royalty_permille,50` · `research.free_share_permille,100` · `research.gift_permille,100` · `research.entry_fee_permille,100` · `research.quality_points,25000` · `research.quality_step_permille,100` · `research.state_share_permille,100` · `research.state_houses,3`

`eras.csv`의 새 열: `machine_good,machine_units`. 1시대 `,0`, 2시대 `mill_gear,26`, 3시대 `rune_gears,26`, 4시대 `precision_runetools,13`.

`research.csv`(T = 그 줄에 이름이 없는 모든 업종. 3·4시대 항목은 같은 업종의 앞 시대 항목도 기다립니다. 3시대 동력만 예외입니다):

| 시대 | 항목 | 점수 | 먼저 끝나야 하는 것 |
|---|---|---|---|
| 2 | 공구 | 80,000 | - |
| 2 | 축산, 작물, 음료, 어업, 식품, 금속, 광물, 직물, 탈것, 목재 | 25,000 | 공구 2 |
| 2 | 생활용품 | 25,000 | 공구 2, 목재 2, 금속 2, 광물 2 |
| 2 | 특산 | 25,000 | 생활용품과 같고, 음료 2 |
| 3 | 동력 | 37,500 | - |
| 3 | 공구 | 120,000 | 동력 3, **금속 2** |
| 3 | T | 37,500 | 공구 3, 동력 3. 생활용품은 작물 3도 |
| 4 | 광물 | 50,000 | - |
| 4 | 금속, 동력 | 50,000 | 광물 4 |
| 4 | 공구 | 160,000 | 금속 4, 동력 4 |
| 4 | T | 50,000 | 공구 4, 동력 4 |

## 이 계획에서 정한 것

설계서가 구현자에게 남겼거나 코드를 읽다가 나온 것입니다. 굵은 것은 설계서를 읽은 사람이 예상하지 못할 내용을 더합니다.

| # | 사항 | 결정 |
|---|---|---|
| 1 | 불러오기가 뜻하는 시대 | `EraSpan { start, last }`: 0주에 쓰는 시대와 담아 두는 마지막 시대. `load(source)`는 (1, 1). `load_at_era(source, e)`는 그대로 두고 (e, e)이므로, 나중 시대를 쓰는 지금의 시험은 뜻이 같습니다. 해시: (1, 1)은 그대로, 나머지는 지금처럼 `combine(hash, last)`, `start`가 `last`와 다르면 `start`로 한 번 더 |
| 2 | 방식이란 | `methods`에는 `facilities.csv`에 자기 항목이 있는 시대만 들어갑니다. 빈 열은 옛 레시피를 이어 쓰며 새 방식이 아닙니다. `method: u8`은 그 항목의 시대입니다. 한 종류의 첫 산출물은 모든 방식에서 같은 재화이므로(불러올 때 확인), "무엇을 캐고 기르고 파는가"만 묻는 곳은 첫 방식을 읽고, 그 재화의 분류가 그 종류의 업종입니다 |
| 3 | 코드에서 연구 항목의 이름 | `Tech`와 `TechId`. 이 코드에서 `node`는 어디서나 장소이기 때문입니다 |
| 4 | **항목마다 먼저 끝나야 하는 것** | 위의 표입니다. R2의 표에, 레시피를 확인하다 찾은 조건 하나를 더한 것입니다. 3시대 공구(톱니 주조소, 기관 공장)에는 구리가 필요한데, 구리는 2시대에 처음 제련됩니다. 그래서 2시대 금속이 먼저입니다. 과제 1의 시험이 표 전체를 레시피와 맞춰 봅니다 |
| 5 | 재화가 속한 항목 | 그 재화의 분류가 아니라, 그것을 처음 만드는 방식의 항목입니다. 맷돌은 석공소(광물, 2시대)에서, 톱니 자전거는 기교 공장(생활용품, 4시대)에서 나옵니다 |
| 6 | 주문을 받아 만드는 재화(수레, 가구, 짐마차) | 진열대에 먼저 오르는 일이 없으므로 U1대로면 영영 닫혀 있습니다. 그것을 만드는 방식의 첫 작업장이 문을 연 다음 주부터 거래됩니다 |
| 7 | 한 주 안의 순서 | `agents.research`는 `LATE + 4`: 빚을 갚은 다음, 국가 지출(5)보다 먼저. 그 안에서: 끝나는 권리, 새해라면 거저 쌓이는 점수와 파는 쪽으로 바꾸는 권리자와 국가의 선택, 주인 번호순으로 연구소, 국가의 점수, 다 찬 항목, 주인의 연간 검토. `agents.income_tax`(지금처럼 `LATE + 15`)는 그해의 세금 다음에 뒤처진 작업장을 표시하고, 바로 닫을 수 있는 곳은 스스로 닫습니다 **[검토 3]**. `agents.eras`는 `LATE + 13`: 새해에는 지수, 매주 문 열기와 닫을 차례인 작업장. `agents.method_review`는 `LATE + 14`. 그때 번호가 쓰이고 있으면 같은 빈자리의 아무 번호나 씁니다 |
| 8 | 연간 검토의 주 | 작업장은 `(turn + f) % 52 == 0`, 집단은 `(turn + g) % 52 == 0` |
| 9 | 어느 방식을 고르나 | 주간 이득이 큰 순서, 같으면 비용이 적은 것, 같으면 옛것. 그 순서에서 모든 조건을 통과하는 첫 번째를 고릅니다. 그래서 룬 톱니가 없는 주인도 방아 톱니는 씁니다 |
| 10 | 이득의 바탕 | 오늘의 가격, 그리고 시장이 받아 주는 만큼의 판매. 새 방식의 가동은 그 칸의 계획이 `investment.min_plan_permille` 이상이면 1, 아니면 첫 산출물의 `min(1, 지금 방식의 가동 * 옛 수량 / 새 수량)`. 지금 방식도 같은 기준으로 잽니다: 그 최소 계획부터는 가동이 1, 아니면 자기 계획. 적자인 지금 방식의 이득은 0으로 세므로, 새 방식 자체가 흑자여야 바꿉니다 **[Lead 12-29, 묶음 C의 검토에서]**. 판매 한도가 없으면 시장이 가득 찬 농장들이 아무도 사지 않을 수확을 위해 모두 바꿉니다 |
| 11 | 없는 기계 | 바꾸고 싶지만 기계가 모자란 주인은, 모자란 수를 그 재화를 다루는 가장 가까운 시장의 `input_bid`에, 그리고 그 칸의 `wishes`에 더합니다. 다음 예측이 `wishes`를 산업 수요에 더하고 비웁니다. 그러지 않으면 톱니를 만드는 사람은 누가 기다리는지 알 수 없습니다 |
| 12 | 끊긴 재료 | 보조재가 아닌 재료가 손이 닿는 곳(시장과 자기 창고)에 `INPUT_WEEKS_AT_HAND`(4)주치보다 적을 때. 그러면 지금 방식의 이득은 0으로 셉니다. 옛 방식으로 돌아가는 것은 휴식(M7)이나 자리(M5) 때문에 막히지 않지만, 그 장소의 수에는 들어갑니다 |
| 13 | 누가 무슨 돈으로 바꾸나 | 공사: 내는 쪽에서 그 장소의 가계로(`Construction`). 기계: 내는 쪽에서 작업장으로(`Seeding`), 작업장이 삽니다. 집단의 예비금은 그 종류의 `group_start_cash`. 집단이 없으면 `credit_system::working_cash_need`를 넘는 작업장 현금. 국영 광석 광산은 그 국영 기업이 채권 없이 내고, 언제나 계산형으로 봅니다(습관 값은 관습형으로 적혀 있음) |
| 14 | 장부에서 기계 | `PurchasedInput` 행을 만들지 않습니다. 설치되는 것이므로 GDP에서는 최종 재화로 남습니다. 낸 돈은 `facility_basis.add`로 갑니다 |
| 15 | 새로 세우기와 용도 변경 | 주인은 그곳에서 쓸 수 있는 가장 좋은 방식을 고릅니다. 그 종류의 첫 방식보다 새것이면 기계와 M5의 빈자리가 필요하고 `method_turn`이 적힙니다. 첫 방식에는 둘 다 필요 없습니다. 새로 세울 때는 주인이 이미 가진 사용권만 씁니다. 다른 국가의 사용권은 작업장의 검토나 플레이어의 명령으로 사며, 투자자는 사지 않습니다 |
| 16 | M6, R8, X1의 "그 업종" | 그 국가의 R1 업종. 비율에는 그 시대의 방식이 있는 종류의 열린 작업장만 셉니다. 바꿀 수 없는 종류는 앞선 것도 뒤처진 것도 아닙니다 |
| 17 | 비율과 합계에서 작업장의 산출 | 생산 능력: 그 방식의 `output_scale(level) * 합(수량 * 가격)`. 곡선(T1)은 기준 가격, 앞으로 받을 로열티(R8, R11)는 평소 가격 |
| 18 | 산출물이 여럿일 때의 비용 지수(P2) | 한 번의 가동에 지수 하나: 비용을 산출물의 기준 가격 합으로 나눈 것. 만들어지는 재화마다 그 지수를 받고, 자기 수량으로 가중합니다 |
| 19 | 평소 가격을 받는 곳 | "이 가격이면 얼마나 원하는가"라는 질문만 빼고 전부. 목록은 과제 11 |
| 20 | 저장이 어느 시대 묶음인지 | 화면 쪽이 아무것도 불러오지 않고 묶음 열 가지를 저장의 해시와 맞춰 봅니다: `EraSpan::of_hash` |
| 21 | 소식 | 바이트로 저장되므로 `ArticleKind`의 끝에 네 종류를 더합니다: `NodeFinished`, `PatentKept`, `RightSold`, `EraEntered`. 그러면 `of_money`에 위 한계가 필요합니다(`Debasement..=EmergencyEnded`) |
| 22 | `transmutation_works`(4시대, 시약에서 솔리스) | 지금 데이터대로 둡니다. 주화 금속을 만들어도 되는지는 4시대 밸런싱에서 묻습니다 |
| 23 | 기계를 만드는 곳(N3) | `GameDatabase::machine_output(recipe)`가 담아 둔 시대의 기계 재화인 산출물을 알려 줍니다. (1, 1)에서는 모든 레시피가 `None`. 새로 세울 때(`asked_plan`, `wanted`)는 그 산출물만 봅니다. 가동은 기계의 계획과 나머지의 계획 가운데 큰 쪽을 따르고(`RecipePlan`, `Use::greater`), 재료도 그만큼 주문합니다 **[사용자 12-29]** "추천안대로 바꿈". 세울 때의 `unit_margin`은 기계를 전부 세고, 나머지는 그 칸이 지금의 `STOCK_WEEKS_ENOUGH` 조건을 통과할 때만 셉니다. 결정 10에서는 가동을 맞춘 재화를 전부 세고, 다른 재화는 자기 몫만큼만, 같은 조건을 통과할 때만 셉니다. 예측이 그 기계를 만드는 곳을 하나도 모르는 시장에서는, 시장에 기계가 모자라고 자리도 있을 때만 그 방식의 몫을 오늘 파는 수량보다 많이 셉니다 **[하위 세션 12-29]** |
| 24 | 주화 금속 광산의 이득(M2) | 한 주의 수량은 지금 광산의 `rights.share / 52`까지. 채굴권이 없으면 이득도 없습니다 |
| 25 | 어느 국가에도 속하지 않는 곳 | 모든 국가가 끝낸 것을 쓸 수 있고 아무것도 내지 않습니다 |
| 26 | **차례가 오기 전에 다 찬 항목** | R13은 아직 열리지 않은 항목에도 점수를 줍니다. 그런 항목은 열리는 주에 끝납니다. 그 전에는 아무도 연구할 수 없습니다 |
| 27 | 연구소 | 제빵소, 공구 대장간과 같은 등급(`Tertiary`)의 건물값과 유지비(설정의 500,000닢과 주 5,000닢). 집단의 본거지에 서며, 회사의 본거지는 수도이고 수도에는 자기 땅이 있습니다(`land_plots`). 주인마다 많아야 둘이며, 이것은 플레이어에게만 뜻이 있습니다. 다른 주인은 진행 중인 것이 없을 때만 고릅니다(R8). 단계는 플레이어만 올리고(`expansion_cost`), 다른 주인은 1단계에 머뭅니다 |
| 28 | 연구의 기간 | 돈을 낸 주를 셉니다. 집단은 한 주를 전부 내거나 아예 내지 않습니다. 내지 않은 주는 점수가 없고, 13주 이어지면 연구가 끝납니다 |
| 29 | 점수와 돈 | 온전한 점수를 먼저, 그다음 그 값: `points = coins * points_a_week / pay_a_week`, `coins = points * pay_a_week / points_a_week`(지금의 임시 값으로는 점수마다 200닢). 그래서 점수의 일부에 돈을 내는 일이 없습니다. `points_a_week`가 0이면 연구가 없습니다. 아무도 고르지 않고, 국가도 내지 않으며, 나누는 일도 없습니다 **[검토 5]** |
| 30 | 민간 옆의 국가(R7) | 민간 주인이 국가의 항목을 연구하는 주에는, 국가가 그 가운데 가장 많이 낸 사람보다 적게 남도록만 냅니다. 그 전에 국가 혼자였던 항목도 같습니다 |
| 31 | 연구소 두 곳 | 뺐습니다 **[검토 3]**. 승인된 R8은 진행 중인 것이 없는 집단이 한 해에 한 번 고르는 것입니다. 한 번에 여러 곳은 새 규칙이므로, 사용자의 허락이 필요한 과제 25의 조절 값으로 둡니다 |
| 32 | R8과 R11의 이득 | 항목의 방식에 대한 지금의 `weekly_gain`에서, 주인이 지금 쓸 수 있는 가장 좋은 방식의 것을 뺀 값. 결정 10은 넣고, 재료가 손에 있는지는 보지 않으며, 아직 시장 가격이 없는 재화는 평소 가격으로. 다른 사람의 로열티: `MethodShares::value`에서 자기 것을 빼고 로열티를 곱한 값 |
| 33 | "같은 시장에 나오는 것"(R11) | 첫 산출물의 시장 칸에서 생산 능력 |
| 34 | 플레이어의 권리 | 혼자 쓰는 상태로 시작합니다. 언제든 팔 수 있고 되돌리지는 못합니다. 다른 주인은 바로 정하고 새해마다 다시 봅니다 |
| 35 | 한 주 안의 로열티 | `Upkeep::run`에서: 산출 임금을 더하는 곳에서 같은 수량을 평소 가격으로 더하고, `settle_wages` 다음, 배당 전에, 남은 현금에서 냅니다. 완충금에 넣고, 밀린 몫으로 남기지 않습니다. 권리자의 `Account::Group`으로, 국가의 권리면 그 권리가 있는 국가의 국고로. 다른 국가에서 산 사용권이면 파는 쪽의 국고이며, 작업장이 있는 국가의 국고가 아닙니다 **[검토 5]**. 새 `TransferKind::Royalty`는 끝에 더합니다. 주화가 다르면 같은 자리에서 `pay_across`로 내며, 여기에는 `Services`가 필요 없습니다(과제 17) **[검토 3]** |
| 36 | **로열티의 세금** | 지금 집단은 세금을 내지 않고 작업장과 상인만 냅니다. 그래서 새해마다 집단은 받은 로열티와 첫 값에서 연구와 첫 값으로 낸 돈을 뺀 것이 0보다 크면 회사세를 냅니다. 모두 막 끝난 달력의 한 해(0~51주, 과제 14)의 것입니다 **[검토 5]**. 배당과 같은 비율이 주인들에게 갑니다(`pass_on_dividends`). 주가: 집단은 주식을 내지 않으므로, 로열티를 내는 작업장의 가치만 내려갑니다(과제 14) **[검토 3]** |
| 37 | 다른 국가에서 산 사용권(R14) | 집단이 영원히 갖고, 작업장의 국가가 그 항목을 끝내지 못한 곳이면 어디서나 통합니다. 로열티는 산 권리를 따릅니다. 그 권리가 끝나면 더는 내지 않습니다 |
| 38 | 품질 | 점수를 저장하고 수준은 거기서 나옵니다. 한도는 집단 자신의 장소가 속한 국가에 묻습니다 |
| 39 | 첫 에테르 광산(A2) | "허락되는" 곳은 `site_on_land`에 이 종류만 물었을 때 받아 주는 곳입니다: 광맥, 땅, `state_max_per_node` 안의 자리. "낼 수 있다"는 `state_excess >= cost_of`이며 `start_next`에서 이 사업에만 묻습니다. 나머지는 지금의 `spendable` 그대로입니다 **[검토 3]** |
| 40 | 닫을 차례가 된 작업장(X2) | 두 가지를 나눕니다 **[검토 3]**. `due`는 마지막으로 표시된 주입니다. 이 규칙이 그 행을 표시했다는 뜻이며, 닫기, 압류, 판매를 거쳐도 행에 남습니다. X3는 그런 행 가운데 아직 떠나는 중이거나 닫은 것이 있는지 묻습니다 **[검토 4]**. 지금 떠나는 중인지는 지금 있는 `Closing`에 적습니다. 새로 맡는 것은 없고, 형편이 나아져도 취소되지 않습니다. 경매나 구매로 주인이 바뀌면 상태는 지워지고 주는 남습니다 |
| 41 | **땅을 가져오기**(X2) | 새 작업장은 `used`에서 그 땅의 자리를 이어받고, 도시의 새 땅은 `used`를 올립니다. `offered`는 조건과 땅값의 희소함을 묻는 곳에서 닫은 땅도 파는 땅으로 셉니다. 가계의 재산은 `free` 그대로. 닫은 땅에는 장부 가치가 없고(상각과 함께 사라짐), 판 값은 그 주의 이득이며 `Purchase`로 냅니다 |
| 42 | **국가와 닫은 땅** | 국가 사업은 지금처럼 새 땅을 열고(`state_projects` 606-609) 닫은 땅을 가져가지 않습니다. 농지가 닫은 농장의 타일에 설 때만, 타일과 땅을 함께 가져갑니다. `state_land_max`에 닿은 마을에서는 그 타일에만 설 수 있습니다 **[검토 4]**. 보조금 작업장은 지금 빈 땅을 가져가므로(`subsidies` 390-392) X2를 따릅니다 **[검토 3]** |
| 43 | **사라진 전 주인**(상위 세션의 메모 c) | 과제 21을 보십시오. 땅은 규칙이 집단의 재화를 보내는 곳으로 갑니다. 새 규칙도, 사용자에게 물을 것도 없습니다 |
| 44 | 어느 행을 다시 쓰나(X5) | 닫은 지 2년이 지났고, 땅이 팔렸고, 가리키는 표가 없는 행 가운데 `closed`가 가장 작은 것, 그다음 번호가 작은 것. `last_era() > 1`일 때만 |

## 검토 초점

설계서에 숨어 있고 플레이어를 가장 아프게 할 입력입니다. 각각 적힌 과제에 시험이 있습니다.

1. 작물이 서 있는 동안 농장이 방식을 바꾸고 그 주에 저장합니다. 작물, 씨앗, 수확이 이어지고, 불러온 세계가 계속 돈 세계와 같습니다(과제 7).
2. 첫 톱니가 나오기 전에 한 국가의 마지막 공구 대장간이 닫거나 파산합니다. 톱니 없이 새 방식으로 새 대장간을 세울 수 있으므로 시대가 멈추지 않습니다(과제 9).
3. 사람이 없거나, 작업장이 없거나, 회사가 없는 국가: 0으로 나누지 않고, 그 국가는 계속 연구하거나 아무것도 내지 않으며, 다른 국가를 막지 않습니다(과제 13, 16).
4. 두 주인이 같은 주에 마지막 톱니 26개를 원합니다. 번호가 앞선 쪽이 받고, 뒤쪽은 아무것도 시작하지 않고, 내지 않고, 매수 희망만 남깁니다(과제 10).
5. 만들 때와 다른 시대로 연 저장, 또는 이 계획 전의 저장: 안내와 함께 거절합니다. 패닉도, 어긋난 세계도 없습니다(과제 12).

---
## 묶음 A: 불러오기

### 과제 1: 데이터에 방식, 시대, 트리를 넣기(L1, L2, R1, R2)

**파일:** 고침 `D/database.rs`, `D/defs.rs`, `D/parity_defs.rs`, `D/era_scales.rs`, `D/config/*`, `data/free`와 `data/fullscale`(`eras.csv`, `config.csv`, 새 `research.csv`), `S/`에서 `FacilityDef.recipe`를 읽는 모든 곳. 만듦 `D/config/{eras,research}.rs`, `D/research.rs`. 시험 `engine/fes-data/tests/{facility_eras,eras,research}.rs`.

**인터페이스, 만드는 것:**

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EraSpan { pub start: u8, pub last: u8 }          // 1 <= start <= last <= 4, else DataError
impl EraSpan { pub const FIRST: Self; pub fn of_hash(source: &dyn DataSource, hash: u64) -> Option<Self>; }
pub struct Method { pub era: u8, pub recipe: usize }
pub type TechId = u8;                                        // index into db.techs()
pub struct Tech { pub trade: i32, pub era: u8, pub points: i64, pub before: Vec<TechId> }   // trade: category of goods
impl GameDatabase {
    pub fn load_eras(source: &dyn DataSource, span: EraSpan) -> Result<Self, DataError>;
    pub fn era(&self) -> u8;                                 // span.start, as today
    pub fn last_era(&self) -> u8;
    pub fn machine_need(&self, era: u8) -> Option<(GoodId, i64)>;    // None for era 1
    pub fn techs(&self) -> &[Tech];                          // eras 2..=last, in the order of the file; none at last 1
    pub fn tech(&self, def: &FacilityDef, era: u8) -> Option<TechId>;  // None for era 1
    pub fn tech_of_good(&self, base_good: i32) -> Option<TechId>;      // decision 5
}
impl FacilityDef {                                           // `recipe` is gone, `methods: Vec<Method>` is there
    pub fn method(&self, era: u8) -> Method;                 // newest with entry <= era; the first one if era is older
    pub fn methods_to(&self, era: u8) -> &[Method];
}
```

- 이 과제에서 `S/`의 읽는 곳은 모두 `def.method(db.era())`를 씁니다. 목록은 컴파일러가 알려 줍니다(27개 파일의 39곳). `era`가 `db.era()`보다 큰 종류를 `db.facilities`를 도는 반복에서 빼는 일은 과제 2에서 합니다. 그때까지는 `start < last`로 불러오는 것이 없습니다.
- `machine_good`은 `goods.csv`에 있고 시대가 그 줄 이하인 재화여야 합니다. 오류에는 파일, 줄, 키를 적습니다. `last`보다 큰 줄은 읽되 풀지 않습니다. `research.csv`도 같고, `last`가 1보다 클 때만 꼭 있어야 합니다. 파일이 있으면 언제나 해시에 들어갑니다.
- `aether_mine`의 `state_owned`는 1 그대로입니다(A1).
- `to_parity_json`은 `method(era())`의 레시피를 쓰므로 (1, 1)의 글은 그대로입니다.
- 계획 전체의 데이터 수정을 여기서 모두 하므로 데이터 해시는 한 번만 바뀝니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_type_keeps_every_recipe_up_to_the_last_era()      // mill1,,mill3: methods [(1,mill1),(3,mill3)] at (1,4); [(1,mill1)] at (1,2)
#[test] fn the_newest_known_method_is_picked()                 // method(1)=method(2)=mill1, method(3)=method(4)=mill3
#[test] fn goods_and_types_of_later_eras_are_held()            // (1,4): `machine` is a good, `era()` == 1, `last_era()` == 4
#[test] fn one_era_loads_as_before()                           // load == load_eras(1,1): same good ids, same parity text, no techs; load_at_era(3) == load_eras(3,3)
#[test] fn every_span_has_its_own_hash_and_is_found_by_it()    // ten spans: ten different hashes, of_hash gives each back; another hash: None
#[test] fn a_span_out_of_order_is_refused()                    // (3,2), (0,1), (1,5): DataError
#[test] fn an_unknown_machine_good_names_its_row()
#[test] fn the_tree_has_41_nodes()                             // both data folders at (1,4): 13, 14, 14 by era; (1,2): 13
#[test] fn a_bad_tree_is_refused()                             // a circle; a node of a trade without a method of that era; a method without a node; an unknown trade; a node that waits for one of a later era
#[test] fn the_first_workshops_of_a_node_can_get_what_they_need() // both folders: each input (no aid) of the types new in a node, or of all its types where none is new, comes from era 1, the node itself or one before it, directly or through others; so does the machine good where none is new
#[test] fn a_goods_node_is_that_of_its_first_maker()           // millstone: mineral, era 2; gear_cycle: household, era 4
#[test] fn shipped_data_loads_in_every_span()                  // both data folders, ten spans
```

- [ ] **2단계:** `cargo nextest run -p fes-data --all-features`가 컴파일되지 않습니다.
- [ ] **3단계:** 구현. **4단계:** 통과. `cargo nextest run -p fes-sim --all-features` 통과. "바뀐 것 없음" 확인.
- [ ] **5단계:** 커밋 "Eras: a type keeps its methods, a load names two eras and holds the tree".

### 과제 2: 끝난 항목과 거래되는 재화, 나머지는 모두 닫아 두기(U1~U3, L4, C3, T3)

**파일:** 만듦 `S/agents/research.rs`, `S/agents/research/tree.rs`, `S/agents/eras.rs`, `S/agents/eras/doors.rs`, `tests/eras_shut.rs`, `tests/common/eras.rs`. 고침 `S/builder.rs`, `S/agents/module.rs`, `S/world/mod.rs`(`read_sections`), `S/economy/{layout,markets}.rs`, `S/economy/pricing/{reprice,consumption,fresh}.rs`, `S/agents/{demand_forecast,order_system,facilities,groups,subsidies,state_projects,investment,merchant_vehicles}.rs`, `S/agents/start/{demand,spawn,balances}.rs`, `S/agents/merchants/{mod,needs}.rs`, `S/agents/requests/town.rs`, `S/commands/facility.rs`, `S/stats/{prices,price_index}.rs`, `S/views.rs`.

**인터페이스, 만드는 것:**

```rust
// S/agents/research.rs; in code a research node is a "tech", since "node" is a place
pub struct Research { pub tree: ResearchTree /* houses: Task 13, rights: 14, state: 16, levels: 18 */ }   // section "agents.research", version 1
impl ResearchTree {
    pub fn at_start(db: &GameDatabase, nations: usize) -> Self;               // techs of eras <= db.era() finished everywhere
    pub fn finished(&self, nation: i32, tech: TechId) -> bool;                // nation -1: finished in every nation
    pub fn somewhere(&self, tech: TechId) -> bool;
    pub(crate) fn finish(&mut self, nation: i32, tech: TechId, turn: i32);
}
pub enum Use { Free, Royalty { nation: i32 } }                                // whose right is paid (Task 14)
/// The one question of review, founding, player and lists. `group` -1: an owner without one. `def`: a mine of the state is
/// never shut out, any other type of a state enterprise is (R12, N1). Until Task 14: finished => Free.
pub fn may_use(world: &WorldState, group: i32, nation: i32, def: &FacilityDef, tech: TechId) -> Option<Use>;
/// The methods of a type open to that owner in that nation, oldest first. A method of era 1 is always open.
pub fn usable(world: &WorldState, db: &GameDatabase, def: &FacilityDef, group: i32, nation: i32) -> Vec<(Method, Use)>;
// S/agents/eras.rs
pub struct TradeState { pub in_trade: Vec<u8> /* by base good */, /* figure: Task 11, wishes: 10, years: 23 */ }   // "agents.eras", version 1
impl MarketStore { pub(crate) fn apply_eras(&mut self, trade: &TradeState); }  // good_in_trade; good_base_demand = full or 0
pub(crate) fn open_doors(world: &mut WorldState, db: &GameDatabase);           // eras/doors.rs, weekly
impl SimulationBuilder { pub fn from_data_in(source: &dyn DataSource, span: EraSpan, seed: u64) -> Result<Self, SimError>; }
```

- `apply_eras`는 만들 때, `read_sections`의 끝(다른 `restore_*` 다음), 그리고 문이 열린 뒤에 돕니다. `good_full_demand`는 지금 `fill_goods`가 쓰는 값이며 고정입니다.
- 문: 거래되지 않고 그 항목이 어디선가 끝난 재화는, 어느 등급이든 어느 칸에든 재고나 주인 있는 물량이 생기면 열립니다. 주문을 받아 만드는 재화는 결정 6. `order_system`의 `Ask.units`는 `made` 대신 `in_trade`를 묻습니다.
- 잠든 칸: `reprice`, `consumption`, `fresh`, `demand_forecast::measure_markets`는 재화가 거래되지 않는 칸을 건너뜁니다. 가격은 채운 그대로입니다. 거래되지 않는 보존 식품은 자기 식품 묶음의 구성원이 아닙니다.
- `good.base_demand`를 직접 읽는 네 곳은 저장소를 거칩니다(`order_system` 545, `demand_forecast` 49, `merchants/needs` 115, `requests/town` 65).
- `price_cells`는 `good_full_demand`로 거르므로 가격 기록의 길이가 고정됩니다(T3). 기준 시기에 거래되지 않은 재화는 비중이 0이고 시세가 없어도 됩니다. 지금은 시세 없는 칸 하나가 그 범위의 지수를 끝냅니다.
- 시작과 세우기: 종류를 놓거나 세우거나 권하려고 `db.facilities`를 도는 모든 반복은 `def.era <= db.era()`(시작) 또는 `usable(..)`가 비지 않았는지(플레이)를 묻습니다: `start/demand`, `start/spawn`, `facilities`(`defs_by_tier`, `spawn_missing`, `spawn_exclusive`), `subsidies`(`dearest_good`, `producer_of`), `state_projects`, `investment`(`new_types`, `uses_of`), `commands/facility`("That use is not known here."). 국가가 세우는 것은 집단 -1로 묻습니다. `village_sale_goods`는 모든 방식의 재화를 씁니다.
- 시대 시작 탈것은 `db.era()`까지의 시대에서 가장 좋은 것입니다(U3). `GoodView`에 `known: bool`을 더합니다: 거래되거나, 그 항목이 어디선가 끝난 재화(C3).

- [ ] **1단계: 실패하는 시험.** `eras_shut.rs`, 세계 (1, 4):

```rust
#[test] fn nothing_of_a_later_era_stands_at_the_start()        // every facility def.era == 1; every good with stock has era 1
#[test] fn a_shut_good_keeps_its_price_and_nobody_asks_for_it() // 26 weeks: price of every shut cell == base (x specialty); demand, weekly_demand, input_bid, requests, orders 0
#[test] fn no_investor_state_or_player_founds_an_unknown_type() // fund all groups richly, 53 weeks; RepurposeFacility to paper_mill: refused
#[test] fn the_first_unit_on_any_shelf_opens_the_door_for_all() // know era 2, shelve 1 soap: this week demand 0, next week demand > 0 on another continent
#[test] fn an_unknown_good_on_a_shelf_opens_nothing()           // shelve 1 soap, its node finished nowhere: still shut
#[test] fn a_good_made_to_order_opens_with_its_first_workshop() // know era 2, one open wagon maker: wagons orderable next week
#[test] fn canned_food_does_not_weigh_on_fresh_greens_before_it_exists() // forecast of fresh greens equal to the same world at (1, 1)
#[test] fn the_price_index_lives_with_shut_goods()              // years 2 and 3 of a hand-filled price evidence: index is Some
#[test] fn a_node_opens_its_trade_in_its_nation_only()          // food, era 2, finished in one nation: usable for a bakery there, not for a toolsmith there, not for a bakery abroad
#[test] fn doors_and_nodes_come_back_from_a_save()              // in the week a door opens: assert_saved_and_loaded, next week equal
#[test] fn four_eras_start_as_soundly_as_one()                  // 13 weeks: assert_conserved each week, no facility bankrupt that is not at (1, 1) +- 2
```

- [ ] **2단계:** `cargo nextest run -p fes-sim --all-features eras_shut`가 컴파일되지 않습니다. **3단계:** 구현. **4단계:** `fes-sim` 전체와 함께 통과. "바뀐 것 없음".
- [ ] **5단계:** 커밋 "Eras: what is finished and what is in trade".

### 과제 3: 측정, 그리고 멈춤(L3)

**파일:** 만듦 `engine/fes-sim/examples/era_report.rs`. 보고서 `.superpowers/sdd/2026-12-27-era-change/task-3-report.md`.

- `era_report load <data dir> <weeks> <last>`가 시장 칸 수, 저장 바이트, 한 주의 밀리초(평균, 최장), 프로세스의 최대 메모리(`VmHWM`, 리눅스에만 있음)를 냅니다. 묶음마다 프로세스 하나입니다.
- `data/fullscale`에서 8주, `last` 1, 2, 4, 시드 1로 한 번 돌립니다. 이 측정은 사용자가 설계와 함께 승인했습니다. 더 긴 것은 없습니다. 셋 모두 같은 리눅스 기계에서 돌립니다. 그럴 수 없으면 셋 모두 다른 곳에서 시스템이 알려 주는 최대 작업 집합으로 재고, 보고서에 그렇게 적습니다 **[검토 3]**.

- [ ] **1단계:** 예제를 씁니다. `cargo run --release --example era_report --features testing -- load ../data/free 8 4`가 네 줄을 냅니다.
- [ ] **2단계:** 대형 실행 세 번을 차례로 돌리고, 표를 보고서에 넣습니다.
- [ ] **3단계:** 커밋 "Eras: a report of size and time". **그다음 멈춥니다.** 제안: 한 주의 시간이 1시대만 있을 때의 1.25배, 메모리가 1.3배 이하면 네 시대, 아니면 두 시대. 계획자가 결과를 사용자에게 알리고, 과제 12가 그 답을 씁니다.

---

## 묶음 B: 방식

### 과제 4: 작업장마다 자기 방식을 돌리기(M1, M8, S1, S3)

**파일:** 고침 `S/agents/{columns,facilities}.rs`, `S/agents/production/{lines,lines_cache,mod,seed}.rs`, `S/agents/{input_store,demand_forecast,credit_system,asset_prices,contract_system,policy_system,groups,investment}.rs`, `S/agents/start/{crops,balances}.rs`, `S/agents/start/history/effects.rs`, `S/economy/mining_rights.rs`. 만듦 `tests/methods.rs`.

**인터페이스, 만드는 것:**

```rust
// columns.rs: native_table! takes any number of `since` blocks. Version 6: since 6 { method: u8 = 1 } since 6 { method_turn: i32 = -1 }
pub struct NewFacility { /* today's fields */ pub method: u8, pub method_turn: i32 }
impl FacilityTable {
    pub fn recipe_of<'d>(&self, db: &'d GameDatabase, f: usize) -> &'d RecipeDef;      // the one way to a workshop's recipe
    pub fn set_method(&mut self, f: usize, era: u8, turn: i32);
    pub fn change_use(&mut self, f: usize, def_index: i32, method: u8);                // as today, with the method
}
pub struct SeedSite { /* today's fields */ pub method: u8 }  // new_at takes it; standing reads the row
```

- 시설 `f`를 아는 곳은 모두 `recipe_of`를 씁니다: 생산 줄, 캐시, 씨앗, 재료 창고, 예측, 필요 현금, 가치, 계약, 보조재 자리, `site_capacity`. 종류만 아는 곳은 그 장소에서 쓸 수 있는 가장 새 시대로 `method(..)`를 씁니다.
- 투자자도 서 있는 작업장을 볼 때는 같습니다 **[검토 3]**: 확장(`weigh_expansions` 491)과, 용도 변경 전의 작업장이 버는 것(`weigh_new_uses` 539)은 그 행의 레시피를 읽습니다. 새 작업장과 새 용도 쪽은 종류만 압니다.
- `native_table!`(`columns.rs` 116)은 지금 열 하나짜리 `since` 묶음을 하나만 받습니다. 이제 몇 개든 받으며, 적힌 차례대로 저장하고 읽습니다. 지금 하나를 쓰는 표 넷은 바뀌지 않습니다. 이 과제가 열 둘, 과제 20이 둘을 더합니다 **[검토 4]**.
- 방식은 캐시 열쇠(`LinesKey`와 `KeyView`의 `facility_method: Vec<u8>`), 쌍둥이 열쇠(`first_of: IntMap<(i32, i32, u8), _>`), `add_facility`, `lines_of_one`에 들어갑니다. `database_inputs`는 모든 방식을 적습니다.

- [ ] **1단계: 실패하는 시험.** `methods.rs`, 세계 (1, 2), 2시대를 끝낸 상태, 방식은 손으로 정함:

```rust
#[test] fn a_changed_bakery_bakes_by_its_new_recipe_next_week() // output units a run: bread of bakery_e2 / bakery_e1, inputs likewise
#[test] fn twins_of_two_methods_do_not_share_lines()            // two bakeries at one node, one changed: each uses its own inputs
#[test] fn a_kept_line_table_notices_the_change()               // set_method between two weeks: rebuilt; testing builds compare with a fresh build anyway
#[test] fn worth_cash_need_and_aid_follow_the_method()          // weekly_earnings, working_cash_need, aid_place differ as the recipes do
#[test] fn a_crop_stands_through_a_change()                     // grain farm in week 20: units standing unchanged, harvest comes
#[test] fn a_sold_workshop_keeps_its_method()                   // auction to another group: method, method_turn and output as before
#[test] fn an_expansion_weighs_the_method_that_runs()          // two bakeries of one group, one on bakery_e2: gain of a level by its own recipe; the same for the earnings before a new use
#[test] fn methods_come_back_from_a_save()
#[test] fn several_added_columns_come_back_in_order()          // in columns.rs, a table with three `since` blocks: written and read; from the version before: each its own default
```

- [ ] **2~4단계:** `cargo nextest run -p fes-sim --all-features methods`, 전체 시험, "바뀐 것 없음". **5단계:** 커밋 "Eras: a workshop runs its own method".

### 과제 5: 어떤 곳에서 레시피가 얻는 이익

**파일:** 만듦 `S/agents/recipe_profit.rs`. 고침 `S/agents/investment.rs`(`facility_gain` 623, `unit_margin` 911, `wanted` 957, `Site`)와 그 시험 모듈.

**인터페이스, 만드는 것:**

```rust
pub enum AidUse { Best, Never }                                // Never: the thrifty owner
pub struct Terms { pub aids: AidUse, pub royalty_permille: i64 }   // Terms::PLAIN is Best and 0; Task 14 fills the royalty
pub(crate) struct RecipeSite<'a> { pub node: i32, pub sold_at: OutputMarkets, /* world, services, db, turn */ }
impl RecipeSite<'_> {
    pub fn unit_margin(&self, recipe: &RecipeDef, terms: Terms) -> i64;
    pub fn wanted(&self, recipe: &RecipeDef, scale: Fx) -> bool;
    pub fn inputs_at_hand(&self, recipe: &RecipeDef, scale: Fx, store_of: Option<usize>) -> bool;   // INPUT_WEEKS_AT_HAND; seed 1 week
    pub fn weekly_gain(&self, def: &FacilityDef, recipe: &RecipeDef, level: i32, terms: Terms) -> i64;   // today's facility_gain
}
```

- 옮기는 것이지 바꾸는 것이 아닙니다. `Investor`는 `Site`를 만들던 곳에서 `RecipeSite`를 만듭니다. `wanted`가 `inputs_at_hand`를 부릅니다.

- [ ] **1단계: 실패하는 시험**(새 파일의 단위 시험): `thrifty_owners_count_no_aid`(`Never`의 이익은 보조재가 이득인 곳에서도 보조재 없는 이익과 같음), `an_input_out_of_reach_makes_no_profit`, `the_own_store_counts_as_at_hand`, `a_royalty_comes_off_the_gain`(산출이 평소 가격으로 주 10,000, 50‰: 이득이 500 적음).
- [ ] **2~4단계:** `investment` 전체가 그대로 통과. "바뀐 것 없음". **5단계:** 커밋 "Investment: the profit of a recipe is a type of its own".

### 과제 6: 칸의 레시피마다 계획(N2), 기계를 만드는 곳의 계획(N3)

**파일:** 고침 `S/agents/{demand_forecast,orders,investment}.rs`, `S/agents/recipe_profit.rs`, `S/agents/production/{job,seed,mod}.rs`. 시험은 `S/agents/demand_forecast`와 `tests/methods.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct DemandForecast { /* today's columns */ pub by_recipe: BTreeMap<(i32, u32), RecipePlan> }   // (cell, recipe); version 3
pub struct RecipePlan { pub plan: i64, pub used: i64 }        // raw Fx; `used` is target / capacity before the least plan
impl DemandForecast { pub fn plan_of(&self, cell: usize, recipe: usize) -> i64; }   // the pair's own, else plan[cell]
impl GameDatabase { pub fn machine_output(&self, recipe: usize) -> Option<usize>; } // decision 23: index into outputs
```

- `plan[cell]`은 투자자와 그 칸에 처음 오는 레시피를 위해 남깁니다. 마지막에 쓰인 값이 아니라 만드는 곳들 가운데 가장 큰 계획입니다. 투자자는 `plan_of(cell, recipe)`를 묻습니다.
- 기계 산출물이 있으면 `plan_makers`는 그 산출물과 나머지의 목표와 능력을 따로 셉니다(12-29부터, 결정 23). 칸에 처음 오는 기계 제작자는 수공구의 계획이 아니라 `START_PLAN`에서 시작합니다.
- 생산은 시설별 계획을 읽습니다(작업의 `cell_plan` 대신 `facility_plan: &[i64]`).
- **1시대가 바뀝니다.** 사냥막과 도축장이 한 칸에 고기를 팔기 때문입니다. 따로 커밋하고, 표본 세계의 앞뒤 계획을 보고서에 보여 줍니다.

- [ ] **1단계: 실패하는 시험:** `two_recipes_of_one_cell_keep_their_own_plans`(둘째 재화가 안 팔리는 사냥막과 그런 것이 없는 도축장: 계획이 다르고 각자 자기 계획대로 돎), `row_order_does_not_change_a_plan`, `a_recipe_new_to_a_cell_starts_with_the_cells_plan`, `the_use_of_a_glutted_maker_is_seen_below_the_least_plan`(목표가 능력의 5%: `plan` 100‰, `used` 50‰), `a_toolsmith_runs_for_the_gears`(2시대 방식, 톱니는 다 팔리고 수공구는 안 팔림: 계획 1000‰, 평균이라면 333‰), `no_recipe_of_era_one_makes_a_machine`(두 데이터 묶음, (1, 1): `machine_output`이 모두 `None`).
- [ ] **2~4단계:** 시나리오 시험 통과. **5단계:** 커밋 "Forecast: a plan for each recipe of a market".

### 과제 7: 기계, 전환 자체, 플레이어의 명령(M3, M4, M5, M8, C1, C2)

**파일:** 만듦 `S/agents/production/machines.rs`, `S/agents/eras/change.rs`, `S/commands/method.rs`, `S/views/eras.rs`, `tests/method_change.rs`. 고침 `S/agents/production/{first_costs,job}.rs`, `S/commands/{mod,player_command}.rs`, `S/preview.rs`. `Tools/v44/native`는 새 명령을 적어야 컴파일되는 곳만.

**인터페이스, 만드는 것:**

```rust
pub(crate) struct Machines { pub good: GoodId, pub units: i64 }
impl Machines {
    pub fn needed(db: &GameDatabase, def: &FacilityDef, to: Method, from: Option<u8>, level: i32) -> Option<Self>;   // None: M4
    pub fn quote(self, world: &WorldState, services: &Services, buyer: (usize, i32)) -> Result<i64, i64>;   // coins with haul, or Err(units missing)
    pub fn buy(self, world: &mut WorldState, services: &Services, f: usize) -> i64;      // coins; the goods are used up
}
pub struct MethodChange { pub facility: usize, pub to: Method, pub works: i64, pub machines: Option<(Machines, i64)>, /* entry fee: Task 17 */ }
pub enum NoChange { Closed, SameMethod, NotOpen(Shut), Resting { until: i32 }, PlaceFull, Busy, NoMachines { good: GoodId, units: i64, missing: i64 } }
pub enum Shut { NotFinished, Kept { until: i32 } }            // Kept from Task 14
impl MethodChange {
    pub fn quote(world: &WorldState, services: &Services, f: usize, to: u8) -> Result<Self, NoChange>;
    pub fn total(&self) -> i64;
    pub fn carry_out(self, ctx: &mut EraCtx, payer: Account) -> i64;   // coins paid; never fails after a quote of the same moment
}
pub(crate) fn changes_at(facilities: &FacilityTable, node: i32, turn: i32) -> i32;   // rows with method_turn in the last 52 weeks
PlayerCommand::ChangeMethod { facility: i32, method: u8 }
pub struct MethodView { pub era: u8, pub running: bool, pub gain: i64, pub royalty_permille: i64, pub cost: Option<i64>, pub blocked: Option<NoChange> }
```

- `works` = `repurpose_cost(def, config) * level`. 기계는 씨앗처럼 삽니다: 그 장소에서 `input_sources`, 자기 물량 먼저, 길값을 얹고, 지급은 `buy_input`. 모든 등급을 셉니다.
- 새 방식이 그 기계 재화를 만들거나, `to.era`가 `from`보다 오래되었거나, `to`가 그 종류의 첫 방식이면 `needed`는 `None`입니다.
- `carry_out`: 공사, 기계, `set_method`, `consign_unused_store`, `withdraw_facility`, `facility_basis.add`, 사건 `MethodChanged { facility, method }`. 단계는 그대로, 서 있는 작물도 그대로입니다.
- `Busy`: 닫는 중, 경매 중, 압류됨(`is_closing`, `closing::has_open_commitments`, 지금의 소유권 확인). 돌아가는 길은 결정 12.
- `FirstCosts`에 `machines: i64`를 더하고 `total`에 넣습니다. `quote`는 방식을 받고, 기계가 모자라면 `None`. 과제 9까지 부르는 쪽은 그 종류의 첫 방식을 넘깁니다.

- [ ] **1단계: 실패하는 시험.** `method_change.rs`, 세계 (1, 2), 2시대를 끝낸 상태:

```rust
#[test] fn a_change_costs_half_a_building_a_level_and_its_machines()  // level 2 bakery, 60 gears on the shelf at p: works = 2 * repurpose_cost, machines = 52 * p + haul; 8 gears left
#[test] fn the_toolsmith_needs_no_gears()
#[test] fn going_back_needs_no_gears()
#[test] fn without_gears_nothing_changes_and_nothing_is_paid()        // 25 on the shelf: NoMachines { missing: 1 }
#[test] fn two_at_a_place_and_no_third()                              // third: PlaceFull; 52 weeks later: open again
#[test] fn three_years_of_rest_unless_an_input_failed()               // turn + 155: Resting; fuel off every shelf: way back open at once and counted at the place
#[test] fn what_the_new_way_does_not_use_goes_on_sale()               // input store of the old recipe: consigned; open requests withdrawn
#[test] fn a_farm_saved_in_the_week_of_its_change_goes_on_the_same()  // crop stands, assert_saved_and_loaded, 8 weeks equal (review focus 1)
#[test] fn the_player_pays_what_the_preview_said()                    // preview total == coins gone; households and sellers have them; assert_conserved
#[test] fn the_player_is_told_what_is_missing()                       // MethodView.blocked for era 2: NoMachines with good, units, missing; era 3: NotOpen(NotFinished)
```

- [ ] **2~4단계:** 묶음 관문. "바뀐 것 없음". **5단계:** 커밋 "Eras: machines, the change of a method, the player's command".

---

## 묶음 C: 변화

### 과제 8: 도는 세계에서 새 재화가 거래되기 시작함(U1, U2)

**파일:** 고침 `S/agents/eras.rs`(매주의 문 열기를 `EraSystem`으로 옮김, 결정 7), `S/agents/recipe_profit.rs`. 시험은 `tests/eras_shut.rs`.

- 아무도 만들지 않는 재화를 처음 만드는 곳은 지금의 규칙으로 세워집니다: 가격은 평소 가격, 빈 칸의 계획은 가득. 새로 더하는 것은 없고, 이 과제가 그것을 증명합니다.

- [ ] **1단계: 시험:** `a_first_paper_mill_is_founded_by_an_ordinary_investor`(2시대를 끝냄, 섬유와 목재가 진열대에 있음, 부유한 집단 하나: 다음 새해에 세워지고, 첫 산출 다음 주부터 종이가 거래됨), `a_known_good_nobody_makes_stays_at_its_usual_price`(52주), `households_begin_with_the_basic_wish`(첫 주의 수요가 평소 가격에서 `own_wish`와 같음), `the_lines_are_built_once_more_when_a_door_opens`(탐침 수 +1).
- [ ] **2~4단계:** 돌리고, 실패하는 것을 고칩니다. **5단계:** 커밋 "Eras: the first maker and the first wish".

### 과제 9: 새 작업장은 쓸 수 있는 가장 좋은 방식으로(N1, N3, M5)

**파일:** 만듦 `S/agents/plots.rs`. 고침 `S/agents/investment.rs`(638, 718, 1082), `S/agents/{subsidies,state_projects}.rs`, `S/agents/production/first_costs.rs`, `S/commands/{facility,places}.rs`. 시험 `tests/era_founding.rs`.

**인터페이스, 만드는 것:**

```rust
// S/agents/plots.rs: today's four ways to take a plot become one. Task 13 adds the research house, Task 21 the closed plots
pub(crate) enum Plot { Town { price: i64 } }
impl Plot { pub(crate) fn cost(&self) -> i64; }                 // all the founder needs for it: what every money check before a founding asks
pub(crate) fn plot_for(world: &WorldState, (nodes, config): (&NodeTable, &SimulationConfig), node: i32, buyer: Account) -> Option<Plot>;
pub(crate) fn take_plot(world: &mut WorldState, plot: Plot, node: i32, buyer: Account, kind: TransferKind) -> i64;   // coins paid
/// The best method open to a new workshop of `def` at the site (decisions 9 and 15).
pub(crate) fn best_founding(site: &RecipeSite, def: &FacilityDef, founder: Founder) -> Option<(Method, FirstCosts)>;
```

- `plots.rs`는 지금 규칙을 옮긴 것입니다(빈 땅, 그날의 땅값, 돈은 그 장소의 가계로, `used + 1`). 투자자와 보조금 작업장이 쓰고, 플레이어가 사는 것도 `plot_for`를 거칩니다. `found_facility`에서 땅값은 건물값과 따로 내지만 종류와 합계가 같습니다. 바뀌는 것은 장부의 기록이 하나에서 둘이 되는 것뿐입니다. `facility_basis.found`는 두 지급이 모두 온전할 때 지금의 금액(`facility_value`)을 받습니다. `used`는 지금처럼 빈 땅이 있을 때만 오르므로, 가득 찬 도시의 수는 그대로입니다 **[검토 3]**.
- `best_founding`은 투자자(새 종류와 새 용도)와 플레이어의 용도 변경이 씁니다. `Project`와 `Founding`이 방식을 갖습니다. 기계 산출물이 있으면 `wanted`는 그 산출물의 가격, 계획, 재고만 묻습니다(결정 23).
- 국가가 자기 돈으로 세우는 것(`Founder::Nation`: 보조금 작업장, 농지와 광산 사업): 그 국가가 끝냈고 `may_use(.., -1, ..)`가 허락하는 가장 새 방식. 기계를 살 수 있고, M5의 빈자리가 있고, 전체 비용이 목표를 넘는 예비금 안에 있을 때입니다. 혼자 쓰는 권리는 국가의 광산 말고는 모든 종류를 막습니다(R12, N1) **[검토 3]**. 아니면 그 종류의 첫 방식. 기계값은 국가가 내는 비용에 들어갑니다. 귀족 가문의 농장(G6, 성향 계획의 `open_farm`): 주인의 `Founder::Group`이고, 기계값은 가문이 내는 값에 들어갑니다.

- [ ] **1단계: 실패하는 시험:** `a_new_bakery_buys_its_gears_or_starts_the_old_way`(톱니 26개: 방식 2, 톱니 소진. 25개: 방식 1, 사지 않음, `method_turn` -1), `a_new_kind_needs_no_gears`(제지소), `a_full_place_founds_the_old_way`, `where_the_node_is_open_the_old_way_is_founded`(공구는 끝나고 식품은 아직: 새 제빵소는 방식 1, 새 공구 대장간은 2), `a_new_toolsmith_starts_without_gears_when_all_others_are_gone`(검토 초점 2), `state_money_buys_the_machines_of_a_finished_node`(톱니 100개: 보조금 제빵소와 국영 농장이 방식 2, 톱니 52개 소진, 예비금이 냄. 25개: 방식 1, 사지 않음. 항목이 끝나지 않음: 방식 1), `a_house_founds_as_its_owner_may`(그때 `open_farm`이 있는 만큼), `a_second_toolsmith_is_founded_while_hand_tools_lie_unsold`(수공구가 100주치 쌓였고 톱니는 없음: 방식 2로 세워짐). 모두 돈이 보존됨.
- [ ] **2~4단계:** `investment` 통과. "바뀐 것 없음". **5단계:** 커밋 "Eras: new workshops take the best way open to them".

### 과제 10: 일 년에 한 번 방식을 검토(M1, M2, M5~M7, M9)

**파일:** 만듦 `S/agents/eras/{review,shares}.rs`, `tests/method_review.rs`. 고침 `S/agents/{module,demand_forecast,bond_desk}.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct MethodReviewSystem;                                 // "agents.method_review", Finance, LATE + 14
pub(crate) enum Habit { Calculating, Customary, Thrifty }      // HABIT_CALCULATING, HABIT_CUSTOMARY, HABIT_FRUGAL of groups.rs
pub(crate) fn runs(plan: Fx, min_plan: Fx, old_qty: i32, new_qty: i32) -> Fx;                        // decision 10
pub(crate) fn repays(habit: Habit, gain_a_week: i64, cost: i64, rules: &EraRules, payback_years: i32) -> bool;   // M6: gain * 52 * years >= cost, in i128
pub(crate) fn customary_follows(used_permille: i64, right_over: bool, rules: &EraRules) -> bool;
pub struct MethodShares { /* by (nation, trade, era): decision 16 */ }
impl MethodShares {
    pub fn of(world: &WorldState, services: &Services) -> Self;
    pub(crate) fn of_week(ctx: &mut SimContext) -> Arc<Self>;                       // built by the first who asks in a turn, held in the services with the turn, never saved
    pub fn used_permille(&self, nation: i32, tech: TechId) -> i64;                  // 0 of 0 is 0
    pub fn newer_permille(&self, nation: i32, trade: i32, than: u8) -> i64;         // X1
    pub fn value(&self, nation: i32, tech: TechId) -> i64;                          // what the whole trade would make a week by it, at usual prices (R8, R11)
}
```

- 대상 행: 이번 주 차례(결정 8), 열려 있고, 플레이어의 것이 아니고, `Busy`가 아닌 것. 순서는 행 번호. 검토마다 앞선 검토가 남긴 진열대로 견적을 냅니다.
- 후보: 지금 방식이 아니고 재료가 손에 있는(결정 12) `usable` 방식. 이득: `weekly_gain`에 결정 10을 더한 것, 검약형은 `AidUse::Never`. 고르기: 결정 9. 이 묶음에서는 끝난 항목에 권리가 없으므로 `right_over`가 참입니다.
- 돈: 예비금을 넘는 자기 돈, 그다음 투자자가 하는 대로 회사채(`offered`, `CompanyRooms::room`, `raise`). 검약형과 국가는 회사채를 쓰지 않습니다. 전부가 아니면 아무 일도 없습니다.
- 기계가 모자람: 결정 11. `demand_forecast`가 `wishes`를 그 칸의 `industry`에 더하고 비웁니다.
- `MethodShares`는 행에서 만들며, 많아야 한 주에 한 번, 처음 묻는 쪽이 만듭니다(`of_week`). 만든 주를 적어 서비스에 두고, 저장하지 않으며, 다른 주에는 쓰지 않습니다. 연구(`LATE + 4`, 과제 14부터), 이 검토(14), 세금(15, 과제 20부터)이 그 하나를 함께 쓰므로, 한 주의 모두가 그 주에 처음 물었을 때의 비율을 봅니다 **[검토 3]**. 더 오래 갖고 있으면 불러온 세계의 비율이 계속 돈 세계와 달라집니다. 화면용 보기는 자기 것을 만듭니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn every_workshop_is_looked_at_once_a_year()             // 52 weeks: each open row once, in week (turn + f) % 52 == 0
#[test] fn a_calculating_owner_changes_when_it_repays_in_eight_years() // gain 1_000 a week: cost 416_000 yes, 416_001 no
#[test] fn a_thrifty_one_wants_two_years_and_its_own_coins()     // 104_000 yes, 104_001 no; own coins one short with bonds on offer: no
#[test] fn a_customary_one_waits_for_a_quarter_or_the_end_of_the_right() // 249, right running: no; 250: yes; 0, right over: yes
#[test] fn the_share_counts_only_types_that_can_change()         // trade of 4 whose types have a method of the era and 3 without one, 1 changed: 250
#[test] fn a_full_market_gives_no_gain_from_more_of_the_same()   // plan 500, quantity 8 -> 12: runs 0.333...; plan 800: 1
#[test] fn no_gears_no_change_but_a_bid()                        // input_bid + 26, wishes + 26; next forecast: industry of the cell + 26, wishes empty
#[test] fn two_owners_and_the_last_gears()                       // review focus 4
#[test] fn an_owner_without_fuel_goes_back()                     // (3, 3) world, fuel off every shelf: method 2 within the year, no machines, inside its rest
#[test] fn a_workshop_without_group_keeps_its_working_cash()     // and counts as calculating
#[test] fn the_states_mines_pay_from_their_enterprise()          // as a calculating owner, though its habit says customary; no bond, no treasury
#[test] fn the_players_workshop_is_left_alone()
#[test] fn the_players_command_goes_first()                      // one place left under M5, command and a due review in the same week: the player changes, the owner does not
#[test] fn a_solith_mine_under_a_full_quota_sees_no_gain()       // share == today's yearly output: no change; share twice that: change
#[test] fn one_and_eight_workers_agree()                         // 60 weeks from a finished era 2, equal save bytes; assert_conserved each week
#[test] fn the_shares_are_built_once_a_week()                    // probe: 1 in a week with several looks; anew the week after. Research and tax join in Tasks 14 and 20
#[test] fn a_save_between_two_reviews_goes_on_the_same()         // at weeks 5 and 13 of a quarter
```

- [ ] **2~4단계:** `… method_review`. **5단계:** 커밋 "Eras: owners look at their method once a year".

### 과제 11: 평소 가격은 만드는 비용을 따라감(P1~P6, S2)

**파일:** 만듦 `S/economy/usual_prices.rs`, `tests/usual_prices.rs`. 고침 `S/economy/markets.rs`와 아래의 읽는 곳.

**인터페이스, 만드는 것:**

```rust
/// Permille of the base price: ((inputs + aids at usual prices) + margin of the type's first recipe at base prices) * 1000
/// / outputs at base prices. The margin may be negative. A royalty is left out.
pub fn method_figure(db: &GameDatabase, usual: &[i32], def: &FacilityDef, method: Method) -> i64;
pub fn close_year(world: &mut WorldState, db: &GameDatabase);  // every figure from the usual prices of the year before
pub fn at_start(db: &GameDatabase) -> Vec<i32>;                // figures when every workshop runs method(db.era())
```

- 기본 재화의 세계 평균: 그것을 만드는 열린 작업장의 지수를 `output_scale(level) * quantity`로 가중. 새 지수 = `옛 지수 + (평균 - 옛 지수) * step / 1000`, 바닥 이상. 아무도 만들지 않는 재화는 지수를 유지합니다. `METAL_KEYS`의 재화는 영원히 1000이고(P6), 재료일 때는 기준 가격으로 셉니다. `at_start`는 움직임이 없을 때까지 이 한도 없이 되풀이하며 많아야 64번입니다. (1, 1)은 모든 재화가 정확히 1000입니다.
- `good_usual_price = max(LEAST_GOOD_PRICE, base * figure / 1000)`. `apply_eras`가 채웁니다.

| 평소 가격을 받는 곳 | 기준 가격을 지키는 곳 |
|---|---|
| `pricing/reprice` 402(당김). `production/job` 816과 `job/crop` 142(임금), `requests/post` 124(같은 임금의 예상). `recipe_profit`(투자 조건과 임금). `asset_prices` 203. `places::add_prices` 50, `subsidies` 247, `state_projects` 421(비싼지 아닌지). `contract_system` 393. `requests/town` 40 `anchor_price`. `merchants/system` 797(소문, 운임). `custody/freight` 115, `relocation/assets` 95(시장 없는 값). 칸의 시작 가격. **[Lead 12-29]** `demand_forecast` 592 `wholesale_retail`(지난주 아무도 찾지 않은 곳에서 상인이 예상하는 판매 가격) | `pricing/consumption` 320, `pricing/fresh` 210, `demand_forecast` 54(**[Lead 12-29]** 가격은 평소 가격, 곡선의 기준은 기준 가격), 625, `bid_pass` 722, `merchants/needs` 116(어떤 가격에서 얼마나 원하는지). `licenses` 60, `policy_system` 501(S2). 통계 |

기다리는 계획들은 설계서 12절을 따릅니다. 가격으로 내거나 쌓는 것(BM2의 한도, BK2의 구휼함)은 평소 가격, 고정된 가치의 잣대(SP1, BK5, BM1)는 기준 가격입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn era_one_costs_one_thousand()                          // both data folders: every type, every good, exactly 1000
#[test] fn more_from_the_same_is_cheaper()                       // in 10 at 10, out 8 at 15 (margin 20); second recipe out 12: 120 * 1000 / 180 == 666
#[test] fn two_outputs_share_one_figure()
#[test] fn cheaper_inputs_pass_on()                              // flour at 700: bread's figure falls by the flour's share
#[test] fn the_figure_moves_three_tenths_a_year_and_not_below_its_floor()  // 1000 -> 666: 900 after a year (integer division towards zero), then 830
#[test] fn the_market_is_pulled_to_the_usual_price()             // empty demand and supply: price settles at usual * index
#[test] fn wages_a_run_stay_when_a_batch_grows()                 // quantity x 1.5, figure 667: wage within 1 of before
#[test] fn households_eat_more_of_cheaper_bread()                // same coins, price at 700: units wanted above those at 1000
#[test] fn coin_metals_keep_their_price_and_their_quota()        // every mine on method 4: figure of solith and argen 1000; next year's quota is not lower than at method 1
#[test] fn money_does_not_move_the_figure()                      // price index doubled: figures equal
#[test] fn figures_come_back_from_a_save()
```

- [ ] **2~4단계:** 묶음 관문. (1, 1)에서 "바뀐 것 없음". **5단계:** 커밋 "Eras: usual prices follow the cost of making".

### 과제 12: 나중 시대에서 시작하기, 자유 모드가 시대를 담음(B1, B2, L2)

**파일:** 고침 `S/agents/start/{spawn,demand,balances,crops}.rs`, `S/simulation.rs`, `Tools/v44/native/src/{trade,session}.rs`. 시험 `tests/era_start.rs`, `trade.rs` 옆의 네이티브 시험.

- 시작 시대 e: e까지의 모든 항목이 어디서나 권리도 낸 사람도 없이 끝나 있고, 그 재화가 거래되며, 모든 작업장의 방식은 `method(e)`에 `method_turn` -1, 지수는 `at_start`. 그래서 모든 국가가 e에 들어가 있고 e + 1의 항목이 열릴 수 있습니다. 그 대륙의 어떤 작업장도 만들지 않는 재료가 필요한 작업장은, 그 재료가 없는 가장 새 방식으로 시작합니다. 국가의 에테르 광산은 광석 광산처럼 광맥 위에 놓입니다.
- 네이티브: `const FREE_LAST: u8`(과제 3 뒤의 답), `free_world(large, start)`. 저장은 `EraSpan::of_hash`로 엽니다. 맞는 묶음이 없으면 지금의 "다른 데이터의 저장" 안내. 시나리오는 `load` 그대로입니다.
- 시작 화면에서 시대를 고르는 것은 과제 24. 그때까지 `start`는 1입니다.

- [ ] **1단계: 실패하는 시험:** `a_start_in_era_three_is_whole`((3, 4): 모든 작업장이 3시대 방식이나 그 아래 가장 새것, 비누가 거래됨, 통조림이 자기 묶음에 있음, 4시대 항목은 하나도 끝나지 않음, 3시대까지는 모두 끝났고 무료. 에테르 광산은 광맥 위에 있고 국영 기업의 것. 13주 보존), `a_continent_without_fuel_starts_without_it`(정제소가 없음: 그곳 작업장은 방식 2나 1). 보고서에는 연료를 쓰는 47곳 가운데 13주 뒤 연료가 있던 수를 적습니다. `a_save_finds_its_own_eras`(묶음 셋, 같은 파일 이름), `a_save_of_other_eras_is_refused_with_a_message`(검토 초점 5: (1, 4) 세계에서 (1, 2) 저장, 그리고 `agents.eras`가 없는 저장: `Err`, 패닉 없음), `scenarios_hold_era_one`.
- [ ] **2~4단계:** 묶음 관문, 네이티브 화면의 `cargo test`. **5단계:** 커밋 "Eras: free mode holds the later eras".

---

## 묶음 D: 연구와 권리

### 과제 13: 점수, 연구소, 연구(R3~R6, R9, R13 일부, C4)

**파일:** 만듦 `S/agents/research/houses.rs`, `S/commands/research.rs`, `tests/research_houses.rs`. 고침 `S/agents/research.rs`, `research/tree.rs`, `S/agents/{module,plots}.rs`, `S/commands/{mod,player_command}.rs`, `S/preview.rs`, `S/stats/{news,news_hook,news_save}.rs`, `S/event_record.rs`.

**인터페이스, 만드는 것:**

```rust
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub enum Giver { Group(i32), State }                          // this order settles equal points: the lower number, the state last
pub struct Bar { pub points: i64, pub givers: BTreeMap<Giver, i64>, pub finished: i32 /* turn, -1 */ }   // points without a giver: points - sum
impl ResearchTree {
    pub fn bar(&self, nation: i32, tech: TechId) -> &Bar;
    pub fn open(&self, db: &GameDatabase, nation: i32, tech: TechId) -> bool;       // era entered, all before it finished, itself not
    pub fn entered(&self, db: &GameDatabase, nation: i32, era: u8) -> bool;         // R3: finished * 2 >= nodes of the era; era 1 always
    pub(crate) fn give(&mut self, db: &GameDatabase, nation: i32, tech: TechId, giver: Giver, points: i64);   // R9 inside
    pub(crate) fn gift(&mut self, nation: i32, tech: TechId, points: i64);          // R13: in nobody's name, without R9
    pub(crate) fn forget_giver(&mut self, giver: Giver);                            // R6: the points stay
}
pub enum Aim { Node(TechId), Quality(i32) }                    // Quality of a trade: Task 18
pub struct Project { pub aim: Aim, pub years: u8, pub paid_weeks: i32, pub given: i64, pub unpaid: u8 }
pub struct House { pub node: i32, pub level: i32, pub project: Option<Project>, pub idle_since: i32 }
pub struct ResearchHouses { pub rows: BTreeMap<(i32, u8), House> }   // (group, 0 or 1)
pub(crate) fn house_quote(world: &WorldState, services: &Services, group: i32) -> Option<i64>;    // plot and building; None: no plot, or two houses already
pub(crate) fn found_house(ctx: &mut ResearchCtx, group: i32) -> Option<u8>;
pub struct ResearchSystem;                                    // "agents.research", Finance, LATE + 4
PlayerCommand::{FoundResearchHouse, RaiseResearchHouse { slot: u8 }, StartResearch { slot: u8, aim: Aim, years: u8 }, StopResearch { slot: u8 }}
```

- 연구소 값은 `facility_value[Tertiary]`와 땅 한 자리(`plot_for`)이며 집단이 냅니다. 건물값은 `Construction`으로 가계에, 땅은 과제 9와 같습니다. 주간 비용: `facility_upkeep[Tertiary] * level`, 연구가 있으면 `pay_a_week * level`도. 둘 다 `Account::Households(world.household_account_node(node))`에 `Wage`로. 집단이 낼 수 없는 유지비는 작업장의 임금처럼 사라집니다.
- 덤(`extra_*`)은 `given * permille / 1000`. 기간을 다 채운 주에 한 번, 같은 사람의 이름으로 줍니다. `given`은 R9 전에 넣은 점수입니다. `give`는 연구 항목에만 `1 + 다른 국가 가운데 끝낸 수 / 다른 국가 수`를 정수로 곱합니다.
- 다 찬 항목: `finish`, 거기에 걸린 연구 모두 종료, `Rights::begin`(과제 14. 그때까지는 끝나면 무료), 소식. `entered`가 참으로 바뀌면 소식 `EraEntered`와 사건. 플레이어가 아닌 주인의 노는 연구소는 `idle_since`에서 2년 뒤 닫습니다. 과제 21까지 그 땅은 쓰는 땅으로 남습니다.
- 세울 수 있는 쪽: 국가 안의 회사나 민간 기업 집단, `last_era() > 1`일 때. `Aim::Quality`는 과제 18까지 거절합니다.

- [ ] **1단계: 실패하는 시험.** `research_houses.rs`, 세계 (1, 3), 연구는 손으로 시작:

```rust
#[test] fn a_week_of_a_house_costs_20_000_and_gives_100_points()  // level 2: 40_000 and 200; the households of the place have the coins
#[test] fn the_longer_term_gives_more_and_only_at_its_end()       // quality or a node of 80_000: 1 year 5_200; 8 years 41_600 * 1.3 = 54_080; stopped after 200 weeks: 20_000
#[test] fn thirteen_weeks_without_pay_end_it()                    // 12 empty weeks and a paid one: goes on, term 12 weeks longer; 13: ended, points stay
#[test] fn a_full_bar_ends_every_project_on_it()                  // three houses of two owners: all idle the same week, nothing paid after it
#[test] fn those_behind_get_more_for_their_points()               // 5 nations, 2 of the other 4 have it: 100 -> 150; all 4: 200
#[test] fn a_node_waits_for_those_before_it()                     // food, era 2, before tools, era 2: StartResearch refused; after it: accepted
#[test] fn a_bar_full_before_its_turn_is_finished_when_it_opens()
#[test] fn seven_of_thirteen_enter_the_era()                      // 6: no; 7: yes, news once, power of era 3 opens there and nowhere else
#[test] fn an_idle_house_closes_after_two_years_and_the_players_stays()
#[test] fn a_giver_that_ends_leaves_its_points()                  // forget_giver: points equal, givers without it, houses gone
#[test] fn nations_without_people_or_workshops_are_no_trouble()   // review focus 3
#[test] fn the_player_pays_what_every_owner_pays()                // four commands: quote == coins gone; a third house, a term of 3 years, a node abroad: refused
#[test] fn at_era_one_alone_there_is_no_research()                // (1, 1): commands refused, section empty
#[test] fn a_project_comes_back_from_a_save()                     // at week 5 of an unpaid stretch; 1 and 8 workers equal over 60 weeks; assert_conserved each week
```

- [ ] **2~4단계:** `… research_houses`. **5단계:** 커밋 "Research: bars, houses and projects".

### 과제 14: 권리(R10~R13, M6, S5)

**파일:** 만듦 `S/agents/research/rights.rs`, `tests/research_rights.rs`. 고침 `S/agents/research.rs`(`may_use`), `S/agents/eras/{review,change}.rs`, `S/agents/recipe_profit.rs`, `S/agents/production/{mod,job,job/crop,upkeep,first_costs}.rs`, `S/agents/{income_tax,asset_prices}.rs`, `S/agents/intermediation/hiring/succession.rs`(`mark_closed` 951), `S/commands/research.rs`, `S/stats/{journal,save,cash_tables}.rs`, `S/stats/macro_accounts/lines.rs`, 과제 13의 소식 파일.

**인터페이스, 만드는 것:**

```rust
pub struct Right { pub holder: Giver, pub kept: bool, pub until: i32, pub free: Vec<Giver> }   // free: gave a tenth or more, the holder among them
pub struct Rights { pub rows: BTreeMap<(i32, TechId), Right>, pub gifts: Vec<bool> /* by tech, R13 */, pub books: RoyaltyBooks, /* abroad: Task 17 */ }
pub enum Purse { Group(i32), Nation(i32) }
pub struct RoyaltyYear { pub got: i64, pub paid: i64 }          // one calendar year, weeks 0 to 51. Group: royalties and fees got, research and fees paid (S5). Nation: royalties got and paid by its people (T4)
pub struct RoyaltyBooks { year: i32, this: BTreeMap<Purse, RoyaltyYear>, last: BTreeMap<Purse, RoyaltyYear> }
impl RoyaltyBooks {
    pub(crate) fn book(&mut self, year: i32, purse: Purse, entry: RoyaltyYear);   // the only writer; adds. The first entry of a new year moves `this` to `last`, or empties `last` if a year was left out
    pub fn of(&self, year: i32, purse: Purse) -> RoyaltyYear;                     // `this` or `last`, whichever is that year; else zeros
}
impl Rights {
    pub(crate) fn begin(world: &mut WorldState, services: &Services, nation: i32, tech: TechId, turn: i32);   // R10; none where nobody gave a tenth
    pub fn over(&self, tree: &ResearchTree, nation: i32, tech: TechId) -> bool;      // finished and no right runs: M6
    pub(crate) fn owed_to(&self, group: i32, nation: i32, tech: TechId) -> Option<(i32, Giver)>;   // for a workshop that runs the method, kept or not: the nation whose right it is, and its holder
    pub(crate) fn sell(&mut self, nation: i32, tech: TechId) -> bool;                // false when it is sold already
}
pub(crate) fn sells(royalties_a_week: i64, lost_alone_a_week: i64) -> bool;           // R11: the first is greater
pub(crate) fn group_ended(world: &mut WorldState, group: i32);                       // R6, R13: rights to the state, points to nobody, houses and uses away
PlayerCommand::SellRight { nation: i32, tech: TechId }
```

- 이제 `may_use`: 끝나지 않음: `None`(다른 국가의 것은 과제 17). 끝났고 권리가 없거나 묻는 쪽이 `free`에 있음: `Free`. 국가의 권리이거나 판 권리: `Royalty`. 혼자 쓰는 권리: `None`, 다만 국가의 광산(`is_mine(def)`, 국가나 그 국영 기업이 물을 때)은 `Royalty`. 그래서 `may_use`가 종류를 받습니다. 국영 기업의 다른 작업장은 다른 모두처럼 막힙니다(N1) **[검토 3]**. 이미 그 방식으로 도는 작업장에는 다시 묻지 않고, `owed_to`에 따라 냅니다.
- 한 주의 로열티: 결정 35. `Upkeep`에 필요한 것은 새 필드이며, `production/mod.rs`가 그것을 만드는 곳(638-652)에서 채웁니다 **[검토 4]**. 작업장은 자기가 돌리는 방식의 항목에만 냅니다. `RecipeSite`는 `Terms`로 받으므로 검토, 세우기, 미리보기가 모두 셉니다. `ResearchSystem`은 R11의 선택 전에 `MethodShares::of_week`를 받습니다 **[검토 3]**.
- 플레이어가 아닌 주인의 R11: 권리가 시작될 때, 그리고 혼자 쓰는 동안 새해마다. 로열티: 업종 전체에 대한 결정 32. 잃는 것: 자기 작업장마다 그 항목의 이득에 (1 - 첫 산출물의 칸에서 자기 능력의 비율)을 곱한 것.
- 끝: `ResearchSystem`의 처음에 `until <= turn`. 행이 사라지고, `gifts[tech]`가 켜지고, 그 항목의 낸 사람 목록이 지워집니다. 권리 없이 끝난 항목은 끝날 권리가 없으므로 `gifts`를 켜고 낸 사람 목록도 바로 지웁니다 **[검토 3]**. 권리가 없는 항목은 두 가지입니다 **[검토 4]**: 아무도 10분의 1을 내지 않은 채 다 찬 항목(R13의 선물로 찼으면 `gifts`는 이미 켜져 있고, 아니면 조금씩 낸 사람이 열보다 많은 경우), 그리고 시작 전 시대의 항목(과제 12). 뒤의 것은 모든 국가가 이미 끝냈으므로 선물할 일이 없습니다. 새해마다 그 항목을 끝내지 못한 모든 국가에 `points * gift / 1000`을 `ResearchTree::gift`로 줍니다. 누구의 이름도 아니고 R9도 곱하지 않으므로, 10분의 1은 그대로 10분의 1입니다 **[검토 3]**.
- `group_ended`는 `mark_closed`에서 부릅니다. 지금은 연구할 수 있는 집단이 사라지는 일이 없으므로 시험이 손으로 끝냅니다.
- 장부는 달력의 한 해를 담습니다 **[검토 5]**. 모든 것을 그 주의 `clock.year()`에 적습니다. 로열티는 `Upkeep::run`에서, 연구비는 `LATE + 4`에, 첫 값은 검토나 명령에서. 되돌리는 단계가 따로 없으므로 새해 첫 주 안의 순서는 상관없습니다. 가장 먼저 적는 쪽이 장을 넘깁니다. 그 주의 세금(`LATE + 15`)과 `ResearchYear`(과제 23)는 `of(year - 1)`을 읽으며, 지금의 세금이 가리키는 해와 같습니다(`income_tax` 161). 작업장 자신의 장부는 여전히 세금에서 세금까지입니다. 0주에 낸 것은 작업장의 지난해 이익을 줄이고, 권리자는 새해의 것으로 셉니다. 양쪽 모두 한 번씩만 셉니다.
- 세금: 결정 36, `collect`에서 작업장 다음, 지금의 `pay`로, `of(year - 1)`에 대해. 국채 한도는 세금만 읽으므로 국고로 가는 로열티는 한도를 움직이지 않습니다.
- 가치(S5) **[검토 3]**: `asset_prices::weekly_earnings`가 그 작업장이 한 주에 낼 로열티를 뺍니다. 그래서 부르는 값과 주가가 함께 내려가고, 권리가 끝나면 다시 오릅니다. 집단은 주식을 내지 않으므로, 집단이 받은 것은 결정 36의 배당으로만 주인들에게 갑니다.

- [ ] **1단계: 실패하는 시험.** `research_rights.rs`:

```rust
#[test] fn the_largest_giver_holds_it_for_five_years()            // A 15_000, B 7_500, C 2_499, state 1: holder A, free [A, B]; week 259: runs; week 260: over
#[test] fn equal_points_go_to_the_lower_number_and_the_state_is_last()
#[test] fn a_node_filled_by_the_gift_alone_is_free_at_once()      // no right, no royalty, over() is true, its list of givers is empty
#[test] fn the_choice_of_the_holder_takes_the_shares_of_the_week() // probe of Task 10: a week with the choice of R11 and looks: 1
#[test] fn a_kept_patent_stops_the_new_way_and_not_the_old()      // neighbour: NotOpen(Kept), no new type founded; its old method and bread go on; its workshop already on the method goes on and pays
#[test] fn a_sold_right_and_the_states_let_everybody_in()
#[test] fn the_royalty_is_a_twentieth_at_the_usual_price()        // 100 units at 40: 200 coins, after the wages, before the dividend; B pays nothing
#[test] fn an_unpaid_royalty_leaves_no_debt()                     // 150 coins left: 150 paid, nothing accrued, next week 200 due again
#[test] fn the_states_mines_are_never_shut_out_and_pay()
#[test] fn a_state_enterprises_bakery_is_shut_out_like_any_other() // one enterprise, a kept right on food and one on mineral: may_use None for its bakery, Royalty for its mine
#[test] fn twelve_bakeries_in_six_towns_sell_and_three_of_five_keep() // 64_700 against 28_800 a week: sells; 11_800 against 67_300: keeps (the two examples of R11)
#[test] fn selling_is_for_good()                                  // a kept right of an owner sold at the next new year; SellRight twice: refused
#[test] fn a_right_whose_holder_ends_goes_to_the_state()          // until stays, kept becomes false
#[test] fn after_the_end_the_others_get_a_tenth_a_year()          // another nation, all others have it: 2_500 a new year in nobody's name, not 5_000; finished free after ten
#[test] fn a_royalty_is_income_and_no_tax()                       // the state's bond limit unchanged; the group's net of the year taxed once; its payout counts it
#[test] fn a_royalty_lowers_the_worth_of_the_workshop_that_pays()  // weekly_earnings less the week's royalty, share_fundamental with it; the holder's workshops as before; the right ends: as before for both
#[test] fn the_first_week_of_a_year_is_not_in_the_old_tax()        // a holder with 100_000 got in year 2; in week 0 of year 3 it pays 20_000 for research and gets 5_000: of(3) holds both, the tax of that week is the one on 100_000; the same tax if nothing is booked that week
#[test] fn a_year_without_an_entry_is_not_taxed_twice()           // got in year 2, nothing in year 3: no tax in week 0 of year 4, with and without an entry in that week
#[test] fn a_right_comes_back_from_a_save()                       // in the week before it ends; 1 and 8 workers equal
```

- [ ] **2~4단계:** `… research_rights`. "바뀐 것 없음". **5단계:** 커밋 "Research: who holds the right, and what it brings".

### 과제 15: 주인이 고르는 연구(R8)

**파일:** 만듦 `S/agents/research/choice.rs`, `tests/research_choice.rs`. 고침 `S/agents/research.rs`.

**인터페이스, 만드는 것:**

```rust
pub(crate) struct Prospect { pub aim: Aim, pub a_year: i64, pub cost: i64 }   // a_year: what it brings a year of the right, cost: pay for the missing points, and a house
impl Prospect { pub fn pays(&self, rules: &ResearchRules) -> bool; pub fn better_than(&self, other: &Self) -> bool; }   // i128, cross multiplied; ties: lower tech, node before quality
pub(crate) fn from_others(value_of_others_a_year: i64, rules: &ResearchRules) -> i64;   // royalty * right_years / (2 * adoption_years)
pub(crate) fn prospects(world: &WorldState, services: &Services, shares: &MethodShares, group: i32) -> Vec<Prospect>;
pub(crate) fn term(spare_coins: i64, weeks_missing: i64, rules: &ResearchRules) -> u8;   // 8, 4, 2 or 1: the longest it can pay whole; else 1
```

- 연구 항목: `a_year = 52 * 자기 이득(결정 32) + from_others(..)`에 `right_years`를 곱해 `cost`와 견줍니다. 비용의 `least_return_permille / 1000`배 이상이면 나섭니다. 비용: R9를 적용한 모자란 점수를 결정 29의 값으로 **[검토 5]**, 노는 연구소가 없으면 `house_quote`도. 더 나은 것은 돈 한 닢당 더 버는 쪽입니다.
- 열린 항목만, 그리고 자기 점수와 모자란 점수를 모두 더하면 가장 많이 낸 다른 쪽보다 많아지는 항목만 봅니다.
- 돈: 그 종류의 `group_start_cash`를 넘는 집단의 돈. 채권은 쓰지 않습니다. 첫해: `min(52, 남은 주) * pay_a_week`와 연구소 값.
- 습관: `HABIT_CALCULATING`은 모든 업종, `HABIT_CUSTOMARY`는 열린 작업장이 있는 업종, `HABIT_FRUGAL`은 품질만(과제 18까지는 없음). 연구는 한 해에 하나, 집단에 진행 중인 것이 없을 때만 고릅니다(R8) **[검토 3]**.

- [ ] **1단계: 실패하는 시험.** `research_choice.rs`(앞의 일곱은 `Prospect`, `from_others`, `term`에 숫자를 바로 넣음):

```rust
#[test] fn one_workshop_of_its_own_can_be_enough()                // node 25_000, house there: gain 2_000_000 a year: starts; 1_999_999: does not
#[test] fn of_the_others_a_sixth_counts()                         // royalties of all others 6_000_000 a year: a_year 1_000_000
#[test] fn points_already_given_make_it_cheaper()                 // 10_000 of 25_000 there, a third of the others have it: pay for 11_250 points
#[test] fn the_habits_look_at_different_trades()                  // calculating: all; customary: its own trades; thrifty: quality only
#[test] fn it_must_still_be_able_to_lead()                        // rival 13_000 of 25_000, own 0: no; rival 12_000, 13_000 missing: yes
#[test] fn it_pays_the_first_year_from_what_it_can_spare()        // 1_040_000 and the house above its reserve: starts; one coin less: does not
#[test] fn the_longest_term_it_can_pay()                          // spare 4_160_000: 4 years; 1_040_000: 1 year
#[test] fn one_choice_a_year_and_none_while_a_project_runs()      // rich, two nodes that pay: one project and one house; the next look, project still running: nothing
#[test] fn a_node_whose_fuel_nobody_sells_yet_still_draws()       // gain at usual prices where there is no market price
#[test] fn owners_look_once_a_year_in_their_own_week()            // (turn + g) % 52 == 0; the player's company never
#[test] fn a_small_world_researches_by_itself()                   // (1, 2), 60 weeks, all groups funded: some house works, assert_conserved, 1 and 8 workers equal
```

- [ ] **2~4단계:** `… research_choice`. **5단계:** 커밋 "Research: owners choose what pays".

### 과제 16: 국가의 몫(R7)

**파일:** 만듦 `S/agents/research/state.rs`, `tests/research_state.rs`. 고침 `S/agents/research.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct StateResearch { pub aim: Vec<i32> /* by nation: TechId or -1 */ }
impl StateResearch { pub(crate) fn pick(world: &WorldState, db: &GameDatabase, nation: i32) -> Option<TechId>; }   // new year
pub(crate) fn state_points(excess: i64, private_lead: Option<(i64, i64)>, rules: &ResearchRules) -> i64;   // (largest private giver at work, the state's own): decision 30
```

- `pick`: 민간이 연구하지 않는 열린 항목 가운데, 그 국가에서 끝나지 않은 채 (바로 또는 다른 것을 거쳐) 기다리는 항목이 가장 많은 것, 그다음 번호가 작은 것. 모두 민간이 연구하고 있으면 모자란 점수가 가장 적은 것, 그다음 번호. 다음 새해까지 바꾸지 않고, 그 전에 끝나면 그때까지 쉽니다.
- 한 주: `min(excess * state_share / 1000 / 52, state_houses * pay_a_week)`를 결정 29로, `state_excess`에서, `BankReserve`에서 `banks.nation_node`의 가계로 `Wage`. 결정 30의 한도는 쌓이는 점수로, 곧 R9를 적용한 뒤로 셉니다.

- [ ] **1단계: 실패하는 시험.** `research_state.rs`:

```rust
#[test] fn the_state_opens_the_trunk_first()                      // no private owner at work: tools of era 2, for which all twelve others wait
#[test] fn it_gives_a_fifty_second_of_a_tenth_of_its_excess()     // excess 5_200_000: 10_000 coins, 50 points; 52_000_000: 60_000 coins, 300 points
#[test] fn it_pays_for_whole_points_only()                        // excess 5_250_000: 10_000 coins, not 10_096
#[test] fn it_takes_what_nobody_works_on()                        // private owners on tools: another open node; none open: tools
#[test] fn it_never_passes_an_owner_at_work()                     // private 1_000, state 990: 9 points and 1_800 coins, next week nothing; the owner stops: it goes on
#[test] fn behind_on_its_bonds_it_gives_nothing()                 // and what comes after it in the week (spending, projects) sees what is left
#[test] fn the_scholars_live_in_its_capital()
#[test] fn a_nation_without_people_workshops_or_companies_holds_nobody_up()   // review focus 3, each case alone and all three: a pick or none, no panic, the other nations give as before
```

- [ ] **2~4단계:** `… research_state`. **5단계:** 커밋 "Research: the state helps the trunk along".

### 과제 17: 다른 국가의 사용권(R14)

**파일:** 만듦 `S/agents/research/abroad.rs`, `tests/research_abroad.rs`. 고침 `S/agents/research.rs`(`may_use`), `S/agents/eras/{review,change}.rs`, `S/agents/production/{mod,upkeep}.rs`, `S/commands/research.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct Offer { pub nation: i32, pub tech: TechId, pub fee: i64 /* seller's coin, what the seller gets */, pub cost: i64 /* buyer's coin: the fee changed, and the exchange's fee */, pub royalties: i64 /* buyer's coin */ }
pub(crate) fn best_offer(world: &WorldState, services: &Services, group: i32, tech: TechId, value_a_week: i64) -> Option<Offer>;   // R14: least cost + royalties, same coin, lower nation; only sellers whose whole fee can be changed this week
pub(crate) fn buy_use(ctx: &mut ResearchCtx, group: i32, offer: &Offer) -> bool;     // the whole fee or nothing
/// Pays across coins as far as the exchange can this week. `Whole`: all or nothing. Returns the coins that left the payer.
pub(crate) fn pay_across(world: &mut WorldState, (nodes, config): (&NodeTable, &SimulationConfig), payment: (Account, Account, i64, TransferKind), how: Exact) -> i64;
Rights.abroad: BTreeMap<(i32, TechId), i32>                                          // group, tech: the nation whose right it bought
PlayerCommand::BuyUse { nation: i32, tech: TechId }
```

- 검토(과제 10)에서, 작업장의 국가가 끝내지 못한 항목의 방식도 `best_offer`가 있으면 후보가 됩니다. 첫 값은 `carry_out`이 가장 먼저 냅니다. `MethodChange`에 `entry: Option<Offer>`를 더하고 `total()`이 `entry.cost`를 셉니다. 그래서 회수 기간, 돈의 확인, 채권이 모두 사는 쪽의 주화로 봅니다. 집단이 없으면 제안도 없습니다.
- 돈의 확인은 `Plot::cost()`처럼 환전까지 봅니다 **[검토 5]**. `best_offer`는 첫 값 전부가 `ExchangeBudget::available_in_world`나 파는 쪽 주화의 준비금보다 크면 그 파는 쪽을 건너뛰며, 아무것도 옮기지 않습니다. 남는 쪽이 없으면 `None`입니다. 그래서 낼 수 없는 사용권 때문에 채권을 내는 일이 없고, 같은 순간에 물어본 뒤의 `carry_out`은 여전히 실패하지 않습니다. 채권은 국가 안에서 팔리며(`bond_desk::raise`) 환전을 쓰지 않습니다.
- 첫 값: `항목의 점수 * pay_a_week / points_a_week * entry_fee / 1000`, 곱하기를 먼저 하고 나눕니다 **[검토 5]**. `royalties`: 작업장의 주간 로열티에 권리가 남은 주를 곱한 것. `cost`와 `royalties`를 그 주의 환율로 사는 쪽의 주화로 견줍니다.
- 누가 받는가 **[검토 5]**: `owed_to`는 그 권리가 있는 국가를 함께 알려 줍니다. 자기 국가의 권리면 작업장의 국가, 다른 국가에서 산 것이면 파는 쪽의 국가입니다(`Rights.abroad`). `Giver::Group`은 자기 계정으로, `Giver::State`는 그 국가의 국고(`Account::BankReserve`)로 받습니다. 작업장이 있는 곳의 `state_account`로 내지 않습니다. `buy_use`도 첫 값을 같은 계정에 냅니다.
- `pay_across`는 세계, `NodeTable`, 설정만 받고 `Services`는 받지 않습니다. 예산(`ExchangeBudget::take`, `put_back`)과 환율은 세계에, 수수료는 설정에 있고, 나머지 둘은 `Upkeep`이 갖고 있습니다. 그래서 주화가 다른 로열티도 결정 35의 자리, 곧 `Upkeep::run`에서 배당 전에 냅니다 **[검토 3]**. `pay_exactly`나 `convert_and_pay`는 있는 그대로 쓰고, 주화가 같으면 `transfer`입니다. 환전 수수료는 사는 쪽이 냅니다.
- 국가가 항목을 끝내지 못한 곳의 `may_use`: 샀고 그 권리가 아직 있으면 `Royalty { nation }`, 샀고 끝났으면 `Free`, 아니면 `None`. 국가가 끝낸 곳에서는 산 것을 더는 보지 않습니다. 이것이 R14의 마지막 문장("사는 쪽의 국가가 그 항목을 끝내면 다른 국가에 내던 로열티는 끝나고, 그날부터 그곳의 권리를 따릅니다")이며, 사는 쪽이 자기 국가에 둔 작업장을 말합니다. 같은 주인이 제삼국에 둔 작업장은 사용권을 그대로 갖고, 파는 쪽의 권리가 끝날 때까지 냅니다(결정 37) **[검토 4]**.
- `abroad`는 끝없이 늘지 않습니다 **[검토 3]**: 집단이 끝나면 그 줄이 사라지고, 모든 국가가 그 항목을 끝낸 다음 새해에도 사라집니다(`finished(-1, tech)`). 그때는 아무도 그것을 물을 수 없습니다. 사는 쪽의 국가가 끝낸 것만으로는 모자랍니다. 결정 37에 따라 그 사용권은 제삼국의 작업장에 여전히 쓰입니다.

- [ ] **1단계: 실패하는 시험.** `research_abroad.rs`:

```rust
#[test] fn an_owner_buys_the_use_from_abroad()                    // same coin: fee 500_000 in the week of the change, then the royalty to the holder abroad
#[test] fn the_fee_counts_in_the_payback()                        // cost with fee one coin above the habit's limit: no change, no fee
#[test] fn the_cheapest_seller_wins()                             // right with 1 year left before one with 4; equal: same coin; equal: lower nation
#[test] fn a_kept_right_is_not_for_sale_abroad()
#[test] fn between_two_coins_the_exchange_pays()                  // fee + the exchange's fee left the buyer; assert_conserved per coin
#[test] fn no_exchange_no_use()                                   // the exchange can change one coin less than the fee: nothing paid, no change; its next look asks again
#[test] fn no_bond_is_raised_for_a_use_that_cannot_be_paid()       // own coins short, room for bonds, the exchange one coin short: no bond, no offer, coins as before; the exchange whole: bonds for total() less its own coins, fee paid, method changed
#[test] fn the_treasury_of_the_seller_gets_the_royalty()          // a bakery in A on a use bought from the state of B: B's treasury has fee and royalty, A's has none
#[test] fn a_royalty_the_exchange_cannot_carry_is_not_owed()      // 200 due, 120 can be changed: 120
#[test] fn the_use_outlives_the_right()                           // after the end: no royalty, a second bakery of the owner may change too
#[test] fn at_home_the_right_of_the_place_counts()                // own nation finishes the node, a rival holds and sells: royalty to the rival, none abroad; the rival keeps: the owner's bakery on the method goes on; its bakery in a third nation without the node pays the seller abroad as before
#[test] fn a_use_is_forgotten_when_nobody_can_ask_for_it()        // buyer's nation finished, a third not: stays, and serves a bakery there; all finished: gone at the new year; group ended: gone
#[test] fn a_use_comes_back_from_a_save()
```

- [ ] **2~4단계:** `… research_abroad`. 묶음 관문. **5단계:** 커밋 "Research: the use of a right abroad".

---

## 묶음 E: 품질

### 과제 18: 주인의 기술 수준(R15, R16)

**파일:** 만듦 `S/agents/research/quality.rs`, `tests/research_quality.rs`. 고침 `S/agents/research/{houses,choice}.rs`, `S/agents/production/{lines,lines_cache,job}.rs`, `job/output.rs`(`plan_output` 243), `S/agents/facilities/remote_sale/opening.rs`(594).

**인터페이스, 만드는 것:**

```rust
pub struct QualityLevels { pub points: BTreeMap<(i32, i32), i64>, pub best: Vec<i32> /* permille by trade */ }   // (group, trade)
impl QualityLevels {
    pub fn permille(&self, group: i32, trade: i32) -> i64;                            // points * 100 / quality_points
    pub fn limit(db: &GameDatabase, tree: &ResearchTree, nation: i32, trade: i32) -> i64;   // 100 + 100 per finished node of the trade at home
    pub(crate) fn learn(&mut self, db: &GameDatabase, tree: &ResearchTree, group: (i32, i32), trade: i32, points: i64) -> bool;   // R16 inside; true: at the limit
}
```

- `last_era() > 1`이면 모든 산출 줄이 다음 등급(`up_good`과 그 세 열)을 갖습니다. `METAL_KEYS`와 최고 등급은 빼고, (1, 1)에서는 지금 갖는 줄만입니다. `up_good`이 "특산이나 품질 보조재가 있다"는 표시로 쓰이던 곳은 그 둘을 직접 묻습니다.
- `plan_output`: `upgraded = (specialty + aid + quantity * level / 1000).min(quantity)`. 마지막 말은 그대로 `capped`입니다. 원격 판매도 같은 합을 계산합니다.
- 집단이 없으면 수준 0. 수준은 매주 주인으로 읽으므로 캐시 열쇠는 바뀌지 않습니다.
- 이제 플레이어와 주인에게 `Aim::Quality`가 열립니다. 연구는 매주 점수를, 끝에 덤을 `learn`에 줍니다. 한도에 닿으면 끝나고, 한도를 넘는 점수는 남기지 않습니다.
- 선택: Δ는 지금 수준에서 한도까지. 벌어 주는 돈은 그 업종의 자기 작업장에서 `Δ * (다음 등급 가격 - 가격) * 주간 수량`을 더한 것이며 각자의 가장 좋은 시장으로 셉니다. 다음 등급이 더 비싸지 않은 곳은 0입니다.

- [ ] **1단계: 실패하는 시험.** `research_quality.rs`:

```rust
#[test] fn points_become_a_level()                                // 12_500: 50; 25_000: 100
#[test] fn the_limit_grows_with_the_trades_nodes()                // era 1: 100; food of era 2 finished at home: 200 in food, 100 elsewhere; the project ends at the limit
#[test] fn whoever_is_behind_learns_faster()                      // best 200, own 0: twice; own 100: one and a half; best 0: once
#[test] fn the_level_joins_specialty_and_aid()                    // 1_000 units, specialty 200, aid 200, level 100: 500 a grade higher
#[test] fn poor_material_still_sets_the_limit()                   // lowest input one grade below: not one unit above it
#[test] fn coin_metals_have_no_level()
#[test] fn a_sold_workshop_takes_the_level_of_its_new_owner()     // and one without a group has none
#[test] fn no_level_no_change()                                   // (1, 4), no level anywhere: the week's output equals that of the parent commit; (1, 1): up_good as today
#[test] fn quality_draws_an_owner()                               // prospects: units a week * 100 permille * (next grade - this grade) * 52 at its best market
#[test] fn levels_come_back_from_a_save()
```

- [ ] **2~4단계:** `… research_quality`. 묶음 관문. "바뀐 것 없음". **5단계:** 커밋 "Research: quality per owner and trade".

---

## 묶음 F: 에테르, 그리고 뒤처진 작업장

### 과제 19: 첫 에테르(A1~A4)

**파일:** 고침 `S/agents/state_projects.rs`(`plan` 198, `next_to_start` 181, `start_next` 149, `site_on_land` 332, `some_type_fits` 370, `neediest_land` 381). 시험 `tests/aether_start.rs`.

**인터페이스, 만드는 것:** `Planner`의 `fn first_aether(&self, nation: i32) -> Option<StateProject>`: 종류 `MINE`, `def_index`는 에테르 광산, 자리는 결정 39. `last_era() < 3`이거나, 3시대 동력이 그곳에서 끝나지 않았거나(`ResearchTree::finished`: 혼자 쓰는 권리는 국가의 광산을 막지 않습니다, R12), 그 국가에 하나가 있거나 짓는 중이거나, 허락되는 자리가 없으면 `None`.

- `plan`이 이것을 먼저 묻습니다. 있으면: `necessity_gap_permille > 0`일 때만 농지가 앞서고, 그해에 다른 것은 계획하지 않습니다. 그해 예산을 보지 않고 계획하며, 결정 39가 낼 수 있다고 할 때 시작합니다. 그때까지 `next_to_start`가 이것을 돌려주어 나머지를 붙잡아 둡니다.
- 자리 **[검토 3]**: `site_on_land`, `neediest_land`, `some_type_fits`가 종류 `only: Option<i32>`를 받습니다. 이것이 있으면 그 종류가 설 수 있는 곳 가운데서만 가장 굶주린 곳을 찾습니다. 지금은 장소를 먼저, 종류를 나중에 고르므로, 더 굶주린 광석 마을이 광맥을 가려 이 규칙이 영영 쉬게 됩니다. 지금 부르는 쪽은 `None`을 넘깁니다.
- "낼 수 있다" **[검토 3]**: `start_next`가 이 사업에만 `state_excess >= cost_of`를 묻습니다. 그래서 국가의 목표액이 온전히 남습니다. 다른 사업은 모두 `spendable(n) < cost` 그대로입니다.
- 건축 경쟁이 합쳐져 있으면 **[검토 3]**(설계서 12절): 신전, 성벽, 검문소(BC5)는 농지와 이 광산 다음입니다. 이미 시작해 목재나 공구를 기다리는 공사는 자기 차례를 지킵니다. 하나가 진행 중이면 `next_to_start`가 아무것도 주지 않기 때문입니다. `site.idle_weeks` 뒤에 BM4가 그 공사를 포기하면, 다음 새해에 `plan`이 광산을 다시 묻습니다.
- `is_mine`은 `Primary && state_owned` 그대로: 두 광산 모두입니다. 그다음 에테르 광산은 비싼 광석에 대한 지금의 규칙으로 옵니다(A3). 아직 거래되지 않는 재화의 광산은 거기서 견주지 않습니다. `METAL_KEYS`와 `mining_rights.rs` 전체는 그대로입니다. 에테르 광산에는 채굴권도 한도도 없습니다.

- [ ] **1단계: 실패하는 시험:** `the_first_aether_mine_goes_before_roads_and_harbours`((2, 3) 세계, 동력이 끝남, 광맥, 부유한 국가: 새해에 광산만 계획됨. 다음 해에는 다시 나머지도), `farmland_goes_before_it_only_in_need`, `nothing_else_starts_while_it_waits_for_money`(목표와 비용에서 한 닢 모자람: 그해의 다른 사업은 시작하지 않음. 그 한 닢이 오면 시작함), `without_a_vein_or_a_site_the_rule_rests`, `a_kept_power_right_does_not_stop_the_state`(R12: 국가의 광산이 로열티를 냄), `it_needs_no_gears`, `then_a_refinery_then_a_workshop_on_fuel`(진열대에 에테르석, 그다음 연료: 각각 도움 없이 세워지거나 바뀜), `the_state_sells_its_stone_at_home_and_abroad`, `a_later_mine_follows_a_dear_stone`, `no_private_owner_digs_aether`, `a_hungrier_ore_village_does_not_hide_the_vein` **[검토 3]**, `the_other_projects_start_on_what_can_be_spent`(목표액 아래의 돈: 도로는 시작하고 광산은 시작하지 않음). 건축 경쟁이 합쳐진 만큼: `the_kings_buildings_come_after_the_mine`, `a_site_that_waits_for_wood_keeps_its_turn`(52번째 쉬는 주에 포기하고, 새해에 광산이 다시 계획됨).
- [ ] **2~4단계:** `metals_*`와 `state_projects` 전체와 함께. **5단계:** 커밋 "Eras: the state opens the first aether mine".

### 과제 20: 뒤처진 작업장이 닫음(X1~X4)

**파일:** 만듦 `S/agents/eras/left_behind.rs`, `tests/left_behind.rs`. 고침 `S/agents/facilities.rs`, `S/agents/facilities/closing.rs`, `S/agents/income_tax.rs`(`close_after_losses` 468), `S/agents/{bank_npc,credit_system,contract_system,investment,subsidies}.rs`, `S/seasons/crops.rs`(`Closing` 101, `is_closing` 152), `S/stats/journal.rs`(`set_facility_title` 681), `S/agents/requests/post.rs`(326), `S/agents/facilities/{remote_sale,remote_sale/opening}.rs`, 운송 고용.

**인터페이스, 만드는 것:**

```rust
// native_table!: since 6 { due: i32 = -1 } since 6 { closed: i32 = -1 }       turns
pub enum Closing { NotDue, AfterHarvest, AtYearEnd, WhenFree } // seasons/crops.rs; the new one last, its place in ALL is saved
pub(crate) fn left_behind(world: &WorldState, r: Refs, shares: &MethodShares, f: usize) -> bool;   // X1
/// X3: the greatest loss of a place first, then the lower row. Writes `due` and the state; returns the rows it marked.
pub(crate) fn mark_due((world, events): (&mut WorldState, &mut EventBus), r: Refs, shares: &MethodShares, losses: &[(usize, i64)], turn: i32) -> Vec<usize>;
pub(crate) fn close_due(ctx: &mut SimContext);                 // weekly, in agents.eras: rows at WhenFree, and at AtYearEnd with a `due`
pub(crate) fn close_if_free(ctx: &mut SimContext, f: usize) -> bool;   // closing.rs: can_close, tax window, close_facility; close_harvested uses it too
pub(crate) fn is_leaving(world: &WorldState, f: usize) -> bool;   // closing.rs: any state but NotDue
```

- 표시: `close_after_losses`가 센 작업장을 그해의 손실과 함께 넘깁니다. 마지막 작업장이 세금을 낸 다음 `mark_due`가 받습니다: `loss_years >= left_loss_years`, 민간의 것, 플레이어의 것이 아님, 이미 떠나는 중이 아님, `last_era() > 1`, 그리고 `left_behind`. X1의 둘째 까닭은 과제 6의 `used`가 `left_use_permille`보다 작은 것입니다.
- 같은 주 **[검토 3]**: `agents.eras`는 세금보다 먼저 돌았습니다. 그래서 `income_tax`가 표시한 바로 다음, 새해의 장부를 열기 전에, 표시된 것 가운데 `can_close`인 곳을 스스로 닫습니다. `close_after_losses`의 끝부분을 `Taxer`의 함수로 빼서 둘이 함께 씁니다. `MethodShares::of_week`는 `Taxer`를 만들기 전에 받습니다.
- X3는 표시가 아니라 닫기를 셉니다 **[검토 4]**: `due`가 있는 그 장소의 행 가운데 아직 떠나는 중이거나 지난 52주 안에 닫은 것(`turn - closed < 52`)이 `era.closures_per_place`보다 적을 때만 새로 표시합니다. 그래서 대출을 기다리는 작업장이 있으면 그 장소는 기다리고, 52주는 그 작업장이 닫은 날부터 셉니다. 압류되거나 팔린 작업장은 새 주인 밑에서 계속 일합니다. 닫은 것이 아니므로 세지 않습니다.
- 아직 닫을 수 없는 곳에 표시가 하는 일은 지금 있는 `Closing`에 적으며, 네 번째 값 `WhenFree`를 더합니다 **[검토 3]**:

| 닫을 차례가 된 작업장 | `Closing` | 닫을 때까지 |
|---|---|---|
| 작물이 있는 종류, 밭에 서 있든 아니든 | `AfterHarvest`, `close_after_harvest`로 | 씨를 뿌리지도 주문하지도 않고, 서 있는 것은 거둡니다. 다 거둔 주에 `close_harvested`가 닫거나, 아직 걸린 것이 있으면 다음 상태로 바꿉니다 |
| 같은 종류, 다 거뒀지만 아직 걸린 것이 있음 | `AtYearEnd` | 씨를 뿌리지 않습니다. `close_due`가 매주 묻습니다 |
| 작물이 없는 종류 | `WhenFree` | 일은 계속하고 새로 맡는 것은 없습니다. `close_due`가 매주 묻습니다 |

- 빈 밭도 같은 길을 갑니다 **[검토 5]**: 표시한 다음 주에, 서 있는 것이 없으므로 `harvested()`가 그 행을 내놓고, `close_harvested`가 닫거나, 대출에 묶여 있으면 `AtYearEnd`로 바꿉니다. `AfterHarvest`에 머물지 않습니다.
- 그래서 "닫을 차례가 된 작업장도 일은 계속한다"는 말은 작물이 없는 곳에만 맞습니다(상위 세션의 판정, DEC-120). 지금의 `AtYearEnd` 농장과 다른 점은 하나입니다. X2가 정리되는 첫 주라고 하므로, 연말에만이 아니라 매주 묻습니다. 닫을 차례가 아닌 농장(`due` -1)은 지금처럼 해마다 묻습니다.
- 그러면 `StandingCrops::is_closing`은 `AfterHarvest`나 `AtYearEnd`, 곧 아무것도 만들지 않는다는 뜻입니다. `production/job` 524, `demand_forecast` 319, `close_after_losses`에 그대로 둡니다. `is_leaving`은 `NotDue`가 아닌 모든 상태입니다.
- 누가 상태를 지우나 **[검토 3]**: 집단이 바뀔 때의 `hand_over`, 압류, `close_facility`는 지금도 지웁니다. `set_facility_title`은 주인의 종류만 바뀌는 경우를 더합니다. 그래서 닫혀 있는 파일은 건드리지 않고, `due`의 주는 남습니다.
- `close_if_free` **[검토 3]**는 `close_harvested`와 `close_due`가 함께 쓰는 함수 하나입니다: `can_close`, 분기 납세자가 아니면 그해의 세금 정산(`close_annual_tax_window`), `close_facility`. 둘째 단계가 없으면 새해 뒤의 이익이 세금 없이 나갑니다.
- `close_due`는 떠나는 중인 행만 봅니다. `can_close`는 이미 주인, 청구, 작물, 대출을 먼저 묻고 계약과 물량은 나중에 훑습니다. 어떻게 닫든 `close_facility`가 `closed = turn`을 적습니다.
- 새 일이 시작되는 곳에서는 `is_closing` 대신 `is_leaving`: `investment` 507, 566, 747, `requests/post` 326. 새로 묻는 곳: `bank_npc::lend_to_npcs`, `credit_system`(`tops_up` 719), `contract_system`(`seller_in` 710, `buyer_at` 735, `richest_group` 759), 원격 판매(`eligible_output`, `opening`), 운송 고용, 과제 7의 `Busy`. 이제 플레이 중에 행이 닫히므로 `existing_producer`(`subsidies` 442)도 `level > 0`을 묻습니다 **[검토 3]**.
- `facility.close_loss_years`는 999 그대로, `repurposable`과 DEC-125도 그대로입니다.

- [ ] **1단계: 실패하는 시험.** `left_behind.rs`:

```rust
#[test] fn three_bad_years_alone_close_nobody()                   // newest method, plan full, 10 years of loss: open
#[test] fn an_older_way_than_half_of_its_trade_closes_it()        // third year of loss, 501 permille of its trade newer: closed at the new year; 500: open
#[test] fn a_farm_nobody_needs_closes()                           // `used` 299 permille: closed; 300: open
#[test] fn a_type_without_a_newer_way_is_not_behind()             // its trade is newer, the type has no method of that era
#[test] fn one_a_place_and_the_greatest_loss_first()              // three due at a village, all free to close: one now, one 52 weeks later, one 52 weeks after that
#[test] fn a_long_wait_counts_from_its_closing()                  // marked in week 0, held by a loan, closed in week 30: nobody marked in week 52, the next in week 104; still held in week 52: nobody either
#[test] fn it_does_not_turn_into_another_trade()                  // repurposable stays 0; its goods go to its owner, its cash to its shareholders
#[test] fn a_loan_makes_it_wait_and_it_takes_no_new_one()         // a bakery, due with 10 weeks of loan left: no new loan, contract, request, carriage or expansion; it works on; closed in the week the loan is paid
#[test] fn an_unpaid_loan_leads_to_the_auction()                  // four weeks over: seized as today; the buyer's workshop is not leaving, `due` stays; it has not closed, so another may be marked there at the next new year
#[test] fn a_new_kind_of_owner_clears_the_state_too()             // a workshop without group, bought: not leaving, `due` stays
#[test] fn it_closes_in_the_week_of_the_tax()                     // free at the new year: marked and closed that week, the tax of the year paid first
#[test] fn the_tax_takes_the_shares_of_the_week()                 // probe of Task 10: a new year with research, looks and marking: 1
#[test] fn what_it_earned_since_the_new_year_is_taxed()           // due with a loan, profit 100_000, free in week 20: closed that week, company tax on 100_000 paid, the rest to its holders
#[test] fn a_farm_brings_its_crop_in_first()
#[test] fn a_farm_with_crop_and_loan_sows_no_more()               // crop in: AtYearEnd, nothing sown; the loan gone in week 30: closed that week, not at the year's end
#[test] fn a_farm_between_two_crops_with_a_loan_does_not_sow()    // marked with an empty field in week 0: AtYearEnd in week 1, planned output 0 through the sowing season; the loan paid in week 30: closed that week
#[test] fn a_closed_workshop_is_no_producer_to_subsidise()
#[test] fn the_states_and_the_players_stay()                      // both count in the shares
#[test] fn at_era_one_alone_nobody_is_left_behind()
#[test] fn a_due_workshop_comes_back_from_a_save()
```

- [ ] **2~4단계:** `… left_behind`, `closing`과 `income_tax` 전체. **5단계:** 커밋 "Eras: those left behind close".

### 과제 21: 땅은 전 주인 몫으로 팔림(X2)

**파일:** 고침 `S/agents/{plots,land,asset_prices,investment,subsidies,state_projects,asset_markets}.rs`, `S/agents/state_projects/on_tiles.rs`, `S/agents/facilities/closing.rs`, `S/agents/research/houses.rs`, `S/world/works.rs`, `S/world/works/save.rs`, `S/commands/places.rs`(212), `S/agents/intermediation/hiring/{valuation,succession}.rs`, `S/agents/merchants/exits/estate.rs`. 시험 `tests/plots.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct ClosedPlot { pub node: i32, pub since: i32, pub owner: Account, pub facility: i32 /* -1: a research house */ }
LandState.closed: Vec<ClosedPlot>                              // in the order of closing; "agents.land", version 2
impl LandState { pub fn offered(&self, n: usize) -> i32; }     // free(n) + closed plots there
pub(crate) enum Plot { Own { at: usize }, Former { at: usize, price: i64, fee: i64 }, Town { price: i64 } }   // plot_for picks in this order; cost() of Former: price + the exchange's fee
pub(crate) fn plot_closed(world: &mut WorldState, node: i32, owner: Account, facility: i32);
pub(crate) fn pass_on(world: &mut WorldState, from: Account, to: Account);              // decision 43
Work.facility: i32                                             // "world.works": the workshop that stands on it, -1 none
Sold::{Lot { cell: i32, sequence: u64 }, Plot { facility: i32 }}   // merchants/exits/estate.rs: what a Receipt is for; EstateBatch.plots: Vec<i32>
```

- `close_facility`는 `plot_closed(.., heir_of(f), f)`로 끝납니다. 닫는 연구소도 -1로 같은 일을 합니다. 집단이 없는 작업장의 땅 주인은 `heir_of`대로 그 장소의 `Account::Households`입니다.
- 조건(`investment` 638, 718, `subsidies` 438, `places` 212, `house_quote`)과 `fundamental`의 희소함에는 `free` 대신 `offered`. 가계의 재산(`asset_markets` 377-387)은 `free` 그대로입니다.
- `world.works`는 `Work.facility` 때문에 버전 3, 건축 경쟁이 아직 합쳐지지 않았으면 2가 됩니다 **[검토 3]**. 가문이 세운 농장의 지분 행(성향 계획 과제 10)은 그 계획대로 닫거나 경매될 때 사라지고, 땅은 다른 곳처럼 `heir_of`를 따릅니다.
- `take_plot`: `Own`은 아무것도 내지 않고, `Former`는 그날의 `land_price`를 땅 주인에게 냅니다. 둘 다 목록에서 빼고 `used`는 그대로 둡니다. `BuyPlot`은 `player_plots`로 옮기고 `used`를 내립니다.
- 타일: `open_facility`가 `Work.facility`를 적습니다. 농장의 땅이 목록에 있는 동안 `free_land`는 그 타일을 빈 것으로 세되, 농지에만 내줍니다(`fits`). 다른 타일은 그 땅을 누가 가져간 뒤에야 빕니다 **[검토 4]**. 누가 땅을 가져가든 그 시설물은 사라집니다(`TileWorks`). 그 위의 농지 사업은 결정 42. 그때 `opening_costs`에 땅값이 들어가고, `open_facility`는 `land_level`, `plots`, `used`를 그대로 둡니다. 닫은 농장이 셋 모두에 이미 들어 있기 때문입니다. 그러지 않으면 마을이 농장을 갈아 세우기만 해도 `state_land_max`에 닿습니다 **[검토 3]**.
- `state_land_max`에 닿은 마을 **[검토 4]**: 지금 `neediest_land`(389)는 타일을 보기도 전에 그 마을을 건너뜁니다. 이제 `free_land`가 그런 곳에서는 닫은 농장의 타일만 내놓으므로, `some_type_fits`와 `site_on_land`의 타일 고르기도 그것만 봅니다. `neediest_land`가 단계를 묻는 것은 타일이 없는 데이터에서만 남습니다. 단계는 오르지 않습니다.
- `land_level`은 마을 땅이 얼마나 개발되었는지이며(DEC-072: 그곳의 모든 1차 작업장의 생산을 올림) 농장의 수가 아닙니다 **[검토 4]**. 그래서 농장이 닫아도, 농장이 아닌 작업장이 그 땅을 가져가도 내려가지 않습니다. 한도에 닿은 마을에서는 그 땅에 다시 농장이 서지 않습니다.
- 그런 타일에 계획된 농장은 땅을 잡아 둡니다 **[검토 4]**: 문을 열거나 포기할 때까지 `plot_for`는 그 땅을 건너뛰고 `offered`는 세지 않습니다. 그러지 않으면 그사이 다른 사람이 땅을 가져가서, 농장이 새 땅에 열리고 단계가 오르게 됩니다.

**사라진 전 주인(결정 43).** 지금은 작업장을 가질 수 있는 집단이 사라지는 일이 없습니다. 사라지는 것은 운송업자와 무역 회사뿐이고, 둘 다 작업장을 세우거나 사지 않습니다. 그래서 이것은 그런 일이 생기는 날을 위한 규칙이며, 그런 재산을 이미 다루는 규칙에서 가져옵니다. *가진 것은 채권자를 위해 팔리거나, 소유권과 함께 넘어갑니다.* 땅도 재화처럼 재산이므로 같은 길로 갑니다. 재화가 넘어가는 자리마다 그 옆에서 호출 하나를 합니다.

| 주인이 어떻게 되었나 | 지금의 규칙 | 땅 |
|---|---|---|
| 정리 재산을 남기고 닫은 회사(`KIND_COMPANY_ESTATE`) | 집단은 남아서 순위대로 갚음(`pay_retained`, `partnership/closing.rs:153`) | 그 이름에 남고, 값은 그 현금으로, 그래서 채권자에게 갑니다 |
| 소유권이 마지막 구성원에게 가는 회사 | `transfer_company_title`(`hiring/valuation.rs:110`) | `pass_on(Group(company), Merchant(row))` |
| 그 구성원이 파산함 | `inherit_goods`(`exits/estate.rs:589`)가 재화를 열린 묶음에 넣음 | `pass_on(Group(company), Group(estate.group))`, `EstateBatch.plots`에 적음 |
| 땅을 가진 채 파산한 상인 | `open_batch` 485, `fill_batch` 554 | `pass_on(Merchant(row), Group(estate.group))`, 묶음에 적음 |
| 정리 재산 자체 | 재화가 있는 동안 끝나지 않음(`holds_goods` 316, `end_idle` 815) | 거기서 땅도 재화로 셉니다. 팔리면 그 묶음의 수입이 되어(`note_receipt` 706, `Sold::Plot`) 순위대로 청구를 갚습니다 |

시험 빌드에서 `mark_closed`는 닫은 집단의 이름으로 남은 땅이 없는지 확인합니다. 땅이 주화가 다른 사람에게 가 있으면 세우는 쪽이 `pay_across`(과제 17)로 전부 내고, 환전 수수료도 그 위에 냅니다(`FeePayer::Payer`. 지금의 모든 정액 지급과 R14처럼). 전 주인은 그날의 땅값을 온전히 받습니다 **[검토 3]**. 그 주에 바꿀 수 없으면 그 땅은 그 주에 건너뜁니다.

고르기 전의 돈 확인도 그 수수료를 셉니다 **[검토 4]**: `plot_for`가 수수료를 `Plot::Former`에 넣고, 투자자(638, 718), 보조금(358, 479), `opening_costs`, `house_quote`, `places`는 땅값과 수수료를 합친 `Plot::cost()`를 묻습니다. 환전소가 그 주에 바꿀 수 있는 양은 아무것도 옮기지 않고 읽습니다(`ExchangeBudget::available_in_world`). 땅값은 건물값보다 먼저 냅니다. 그사이 다른 사람이 환전소를 다 썼으면 아무것도 내지 않고, 그 주에는 세우지 않습니다.

- [ ] **1단계: 실패하는 시험.** `plots.rs`:

```rust
#[test] fn the_next_founder_pays_the_former_owner()               // price of the day to its group, building to the households; `used` unchanged; land in all equal
#[test] fn the_former_owner_pays_the_building_only()
#[test] fn the_one_closed_longest_goes_first_and_before_a_free_plot()
#[test] fn a_full_town_can_be_built_on_again()                    // free 0, one closed: `offered` 1, investor, subsidy and research house may found; the price is that of one plot for sale
#[test] fn the_players_purchase_takes_it_too()                    // BuyPlot: former owner paid, player_plots + 1, used - 1
#[test] fn a_workshop_without_group_leaves_it_to_the_households()
#[test] fn a_closed_farms_tile_is_free_again()                    // the state's next farmland may stand there: it pays the plot; land_level, plots and used as before
#[test] fn a_village_at_the_cap_renews_a_farm_and_opens_none()    // land_level == state_land_max: a closed farm on the list: farmland on its tile, level as before; none closed, or its plot gone to a bakery: no project, level as before
#[test] fn no_mine_stands_on_the_tile_of_a_closed_farm()          // nor anything on that of a closed mine while its plot is on the list
#[test] fn a_planned_farm_keeps_its_plot()                        // from the plan to the opening `offered` is 0 and a founder gets no plot; given up: 1 again
#[test] fn a_closed_house_leaves_its_plot_the_same_way()
#[test] fn every_way_of_closing_leaves_it()                       // left behind, after its crop, a worked-out mine in the history before week 0
#[test] fn an_estate_of_a_company_sells_and_pays_its_debts()      // KIND_COMPANY_ESTATE: the price is in `pay_retained` by rank
#[test] fn a_plot_passes_to_the_heir_with_the_goods()             // transfer_company_title: Merchant(row) is paid at the sale
#[test] fn a_bankrupt_merchants_estate_waits_for_its_plot()       // inherit_goods: end_idle leaves the estate; sale: receipt to its batch, creditors paid, then it ends
#[test] fn between_two_coins_the_exchange_pays_the_former_owner() // the day's price in full to the owner, the exchange's fee from the founder; one coin short of price and fee: not chosen; the exchange cannot this week: the next plot
#[test] fn no_closed_company_owns_a_plot()                        // after mark_closed
#[test] fn plots_come_back_from_a_save()
```

- [ ] **2~4단계:** `… plots`, `land`, `exits`, `partnership` 전체. **5단계:** 커밋 "Land: the plot of a closed workshop is sold for its former owner".

### 과제 22: 닫은 행을 다시 씀(X5)

**파일:** 만듦 `S/agents/facilities/rows.rs`, `S/agents/facilities/rows_tests.rs`, `tests/rows_again.rs`. 고침 `D/config/eras.rs`, `S/agents/{investment,subsidies,state_projects}.rs`(1094, 402, 638, 그리고 성향 계획의 `open_farm`), 아래 표마다 그 구조체 옆에 함수들(필드가 비공개이기 때문입니다).

**인터페이스, 만드는 것:**

```rust
pub(crate) struct RowTable {
    pub name: &'static str,
    pub referred: fn(&WorldState, &mut [bool]),                // marks every row on which something open hangs; one pass over the table
    pub clear: fn(&mut WorldState, usize),                     // as for a row that never was; asserts for the first group
    #[cfg(any(test, feature = "testing"))] pub dump: fn(&WorldState, usize) -> String,   // all it holds of the row, the row number itself written as "f"
}
pub(crate) const ROW_TABLES: &[RowTable];
pub(crate) enum NoRow { Fields(fn(&WorldState)), Reason(&'static str) }   // names every field of the section and does nothing else; or why that is not needed
pub(crate) const NOT_BY_ROW: &[(&str, NoRow)];                 // all other save sections by key
pub(crate) fn reusable_row(world: &WorldState, turn: i32) -> Option<usize>;             // the longest closed that qualifies
/// Every founding in play goes through here: a row to use again, else a new one.
pub(crate) fn open_row(world: &mut WorldState, services: &Services, new: NewFacility, title: (i32, i32)) -> usize;
```

- 다시 쓰는 행의 `open_row`: 모든 표의 `clear`, 그다음 `FacilityTable::add`와 같은 코드로 열들, 그다음 `set_facility_title`(그래서 `TitleChange`와 `OwnerChange`가 옛 기록과 새 기록을 가름), `restart_facility`. 새 행은 지금 길 그대로입니다. 시작(`start/spawn.rs`, `facilities.rs` 185, 248, 287)은 `add`를 그대로 씁니다.
- `reusable_row` **[검토 3]**는 먼저 쉬는 기간이 지났고 땅이 팔린 닫은 행을 찾습니다. 그런 행이 있을 때만 첫 묶음의 표를 하나씩 한 번 훑습니다(`referred`가 자기가 가리키는 행을 모두 표시). 행마다 훑지 않습니다. 설정은 `era.row_rest_years`가 2보다 작으면 거절합니다.
- 플레이어의 영수증에는 그 행의 번호가 끝까지 남지만, 작업장으로 영수증을 찾는 곳은 없습니다. `views/receipt`는 번호로 하나를 찾아 플레이어 자신의 금액만 보여 줍니다. 그래서 두 삶을 가를 것이 필요 없고, 여기 있던 열 `opened`는 뺐습니다 **[검토 4]**.
- 맵이 많은 구역은 그래도 하나를 숨길 수 있습니다 **[검토 3]**: `referred`, `clear`, `dump`는 자기 구역을 `..` 없이 모든 필드의 이름으로 풀어 쓰고, 그 안의 구조체도 맵이 나올 때까지 똑같이 풉니다. `ContractTable.intermediation`과 그 안에 든 것이 그렇습니다 **[검토 4]**. 그래서 나중에 더한 필드는, 누군가 어디에 속하는지 정하기 전에는 컴파일되지 않습니다. `NOT_BY_ROW`의 구역도 똑같이 풀거나(`NoRow::Fields`), "국가마다 숫자 하나"처럼 풀지 않는 까닭을 적습니다(`NoRow::Reason`) **[검토 4]**.
- 아래 목록은 12-27에 엔진의 표에서 만들었고, 상위 세션의 검토가 빠진 아홉 곳을 찾아 지금은 들어 있습니다. 그러니 만드는 사람은 그때의 코드로 모든 표를 다시 읽습니다. 빠뜨렸거나 나중에 생긴 구역은 `every_save_section_is_listed`가 막습니다.

**행에 아직 걸린 것이 있음: 기다립니다(`referred`).** `clear`는 남은 것이 없음을 확인합니다. 표에 나머지를 지운다고 적힌 곳은 예외입니다.

| # | 표 | 행에 대해 담는 것 |
|---|---|---|
| 1 | `NpcLoanTable` | 빌린 쪽 |
| 2 | `AuctionTable` | 팔려고 내놓은 작업장 |
| 3 | `RequestBoard` | 의뢰와 맡긴 돈(`Poster::Facility`). 닫을 때 `leave_board`가 비우는 `opted_in` **[검토 3]** |
| 4 | `CargoTable` | 보관 `warehouse_holder(f)`, 소유 `Account::Facility(f)` |
| 5 | `MarketStore` | 주인 있는 물량, 예약과 담보, 보관 장부, `foreign_sales` |
| 6 | `ContractTable` | 계약, `intermediation`의 묶임, 청구, 빚. `carriage_progress.intake`. 운송의 `facility_title`, `title_events`. 보관 청구. 정리 재산의 청구와 맡은 재화 |
| 7 | 그 안의 `company_tax` 장부 | `Account`별 열린 발생액, 기간, 증빙 |
| 8 | `ShareTable`, `ShortTable`, `ShareIncome` | 주식, 공매도, 받을 배당. 기금과 귀족 가문이 가진 것은 첫 표의 행 |
| 9 | `MiningRights` | 유효한 채굴권(`is_valid`). 효력이 끝난 행은 아무것도 막지 않습니다: 광산이 닫은 다음 주에 `drop_gone_mines`가 없애고, `clear`가 나머지를 지웁니다 **[검토 3]** |
| 10 | `StandingCrops` | 서 있는 작물, 수확을 기다리는 닫기 |
| 11 | `LandState.closed`, `TileWorks` | 아직 팔리지 않은 땅, `Work.facility` |
| 12 | `BillRoom.secured` **[검토 3]** | `Account::Facility`인 `SecuredBill.borrower`. `lender`는 언제나 집단이며, 저장이 다른 것을 받지 않습니다 **[검토 4]** |
| 13 | `TermFunding`, `TermDeposits` **[검토 3]** | 빌린 쪽. 대출과 함께 있습니다. `TermDeposits.holder`도 `Account`입니다. 지금 예금하는 작업장은 없지만 저장은 받을 수 있으므로 함께 묻습니다 **[검토 4]** |
| 14 | `BillTable.holder` **[검토 3]** | `bill_holder_facility(f)`, `stats/disclosure` 434에서 읽음. 지금은 시험 말고 더하는 곳이 없습니다 |
| 15 | `MoneyOrders.from` **[검토 3]** | `Account::Facility`. 지금은 플레이어만 보냅니다 |

**행 자신의 자료: 새 행처럼 만듭니다(`clear`).**

| # | 표 | 행에 대해 담는 것 |
|---|---|---|
| 16 | `FacilityTable` | 모든 열. `method`, `method_turn`, `due`, `closed`, `loss_years`, `repurposable`, `warehouse_claim_until`, `negative_cash_weeks`도 |
| 17 | `StandingCrops.fields` | 밭의 상태 |
| 18 | `InputStore.rows` | 칸 |
| 19 | `IncomeTaxState` | `facility_start`, `facility_dividends` |
| 20 | `ShareCapital` | `facility_shares`, `facility_reference`, `facility_change`, `bankruptcy_price`, `rights`. `records`도: 다섯 분기의 신고이며, 2년을 쉰 뒤에는 전 작업장의 것이 그 기간 안에 없습니다 **[검토 3]** |
| 21 | `MarketStore.commission_carry` | `Account`별 한 닢 미만의 몫 |
| 22 | 이전 `history` | `Account`별 |
| 23 | `facility_basis.vintages`(`stats.facility_vintages`) | 무엇을 언제 지었는지 |

**지난 일: 옛 주인에게 남고, 새 삶은 그 옆에서 시작합니다.**

| # | 표 | 둘을 가르는 방법 |
|---|---|---|
| 24 | `journal`과 그 보관본(`facility_groups`), 재무제표 | `TitleChange`와 `OwnerChange`로. `open_facility_book`이 새 장부를 엽니다 |
| 25 | `ShareHistory` | 그 행의 가격과 주식 수가 새로 시작하고, 옛 해는 지웁니다 |
| 26 | `HistoryLog.applied` | 0주 전의 기록이며 살아 있는 작업장을 위해 읽지 않습니다. 그대로 두고, 그 시험이 그렇게 말합니다 |
| 27 | `stats.history`의 운송 손실(`CarryingLossKey.owner`) **[검토 3]** | 열쇠에 집단도 있으므로 숫자는 전 주인에게 남습니다 |
| 28 | `ReceiptBook` **[검토 3]** | 영수증 번호로만 찾고 행으로는 찾지 않습니다. 그대로 두며, 이것을 까닭으로 `NOT_BY_ROW`에 적습니다 **[검토 4]** |

목록에 없는 것: `metal_year.preempted`(국가별), 그리고 매주나 불러올 때 새로 만드는 것(`LinesKey`, `IdleWeek`, `InvestmentSystem`, 예측의 제작자 목록, `AidWeek`, `EconomicsMemo`).

- [ ] **1단계: 실패하는 시험.** 첫 줄은 `rows_tests.rs`, 나머지는 `rows_again.rs`:

```rust
row_table_tests!(ROW_TABLES);                                     // one test a line of the table above: fill the table for a row, close it, wait two years, found: dump equals that of the same workshop in an appended row
#[test] fn a_reference_keeps_the_row()                            // one case a table of the first group: with it None, without it Some(f); a lapsed mining right does not keep it
#[test] fn every_save_section_is_listed()                         // names of ROW_TABLES and NOT_BY_ROW == keys of the save, no more, no less; no reason is empty
#[test] fn the_row_closed_longest_after_two_years()               // week 103: None; 104: Some; plot unsold: None
#[test] fn old_payments_stay_with_the_old_owner()                 // statements of the former group for the year before: equal before and after
#[test] fn an_old_receipt_stays_as_it_was()                       // the player bought from the workshop in week 10, row used again in week 200: views::receipt by its id gives the same before and after
#[test] fn the_tables_are_asked_only_when_a_row_has_rested()      // probe: no closed row, or none two years old: 0 passes; 50 such rows: one pass a table
#[test] fn a_share_price_starts_anew()                            // history of the row: no year before the founding
#[test] fn the_table_does_not_grow()                              // 30 closings and foundings by hand, two years apart: count() as at the start
#[test] fn at_era_one_alone_no_row_is_used_again()
#[test] fn a_used_row_saves_and_goes_on_the_same()                // 26 weeks, 1 and 8 workers
```

- [ ] **2~4단계:** 두 파일, 전체 시험, 묶음 관문. "바뀐 것 없음". **5단계:** 커밋 "Workshops: a closed row is used again".

---

## 묶음 G: 통계와 화면

### 과제 23: 곡선, 새 바구니, 장부 속의 연구(T1, T2, T4)

**파일:** 만듦 `S/views/research.rs`. 고침 `S/agents/eras.rs`, `S/views/{eras,statistics}.rs`, `S/stats/{prices,price_index,price_save,series}.rs`, `S/stats/macro_accounts/{real,close}.rs`, `S/stats/save/{series,rollback}.rs`. 시험은 `price_index.rs`와 `real.rs` 옆, `tests/era_statistics.rs`.

**인터페이스, 만드는 것:**

```rust
pub struct EraYear { pub year: i32, pub nation: i32, pub method: u8, pub workshops_permille: i32, pub output_permille: i32 }
pub struct ResearchYear { pub year: i32, pub nation: i32, pub royalties_got: i64, pub royalties_paid: i64 }
TradeState { /* + */ pub curve: Vec<EraYear>, pub royalties: Vec<ResearchYear> }                      // kept for the whole game
pub struct BasketYear { pub year: i32, pub period: PricePeriod, pub link: BTreeMap<Scope, i64> }     // the old index of that year, base 10,000
PriceEvidence.baskets: Vec<BasketYear>                                                              // instead of second_year; year 2 is the first
pub struct ReferencePrices { pub year: i32, /* today's */ pub link: BTreeMap<Scope, (i64, i64)> }    // old over new real output of that year
StatsSeries.references: Vec<ReferencePrices>                                                        // instead of reference; year 2 is the first
pub struct ResearchView { pub techs: Vec<TechLine>, pub levels: Vec<LevelLine>, pub houses: Vec<HouseLine>, pub nations: Vec<NationQuality> }   // S/views/research.rs
pub struct TechLine { pub tech: TechId, pub open: bool, pub points: i64, pub of: i64, pub givers: Vec<(Giver, i64)>, pub right: Option<Right>, pub opens: Vec<i32>, pub worth_a_year: i64 }
```

- 첫 국가가 어떤 시대에 들어간 뒤 `era.basket_years`가 되는 해를 마감할 때 새 바구니와 새 기준 가격을 만듭니다. 잇는 해까지는 옛것을, 그 뒤는 가장 새것을 씁니다. 지수 = 자기 지수 * 잇는 값 / 10,000. 잇는 해에 옛 값이 없는 범위는 10,000에서 다시 시작합니다.
- `EraYear`와 `ResearchYear` 행은 새해마다, `last_era() > 1`일 때만 더합니다. `ResearchYear`는 자기 국가의 `RoyaltyBooks::of(year - 1)`을 가져갑니다(과제 14) **[검토 5]**.
- 저장하는 곳 **[검토 5]**: 두 행 모두 `TradeState`(`agents.eras`, 그 안의 모든 것처럼 버전 1)에, 국가와 해마다 한 행, 곡선은 방식마다도 한 행. 바구니와 기준 가격은 지금 `second_year`와 `reference`가 있는 통계 구역(`stats.history`)에. `STATS_VERSION`은 다음 번호가 되고, `PriceEvidence`와 `StatsSeries`의 `valid_for`가 새 목록을 확인하며(해가 늘어나는 순서, 처음은 2년), `rollback.rs`의 시험이 그것을 채웁니다. 옛 저장은 바꾸어 읽지 않습니다. 데이터 해시에서 거절되고, 버전이 다른 구역은 지금의 메시지로 거절됩니다(`read_section`).
- `NationQuality`: 업종별 평균 수준, 결정 17의 기준 가격 산출로 가중. `worth_a_year`와 `opens`는 플레이어의 집단을 위한 것이며 `prospects`에서 나옵니다.

- [ ] **1단계: 실패하는 시험:** `the_curve_counts_workshops_and_output`(제빵소 넷 중 셋이 방식 2: 750), `a_new_basket_joins_without_a_step`(잇는 해의 지수가 양쪽에서 같음), `a_new_good_counts_after_the_link`(비누가 반값이 됨: 잇는 해 뒤에는 지수가 움직이고 전에는 아님), `real_output_joins_too`, `without_an_era_entered_year_two_stays`(지수가 지금 공식과 같음), `royalties_got_equal_royalties_paid`(같은 주화의 모든 국가를 더해서. 주화가 다르면 받은 것 = 낸 것에서 환전소의 몫을 그 환율로 뺀 것), `the_view_shows_bar_givers_and_right`, `average_quality_is_weighted_by_output`.
- [ ] **2~4단계:** `… era_statistics`. **5단계:** 커밋 "Statistics: the curve of the eras, a new basket, research".

### 과제 24: 화면(C2~C6) — Codex

**파일:** `Tools/v44/native/src/{business,session,trade}.rs`, `commands.csv`, `locale/data/name-data/ko.ts`, 작업장을 보여 주는 화면들, 새 연구 화면, 시작 화면, 신문과 통계. 아트: 연구소 그림, 트리 아이콘(`Docs/assets/asset-worklist.md`, D-7).

- 작업장 화면: 돌리는 방식. 다른 방식마다 한 해의 이득, 로열티, 비용, 모자란 것을 `MethodView`에서("방아 톱니 26개가 필요합니다. 이곳에서 살 수 있는 것은 9개입니다.", 막힌 경우: "이 방식은 다른 회사가 특허로 막고 있습니다. 4년 2개월 남았습니다."). 과제 7의 미리보기와 함께 명령 `ChangeMethod`.
- `ResearchView`로 만드는 연구 화면: 시대별 트리, 항목마다 점수, 낸 사람, 권리자와 권리가 끝나는 해, 무엇이 열리고 얼마를 벌어 줄지. 업종별 자기 수준과 최고 수준. 연구소와 그 연구, 남은 시간. 명령: 세우기, 올리기, 네 기간 중 하나로 시작, 멈추기, 권리 팔기, 다른 국가의 사용권 사기. 내리기 전에 비용과 결과를 보여 줍니다.
- 말: "로열티"는 연구에만 씁니다. 원산지 이름값(길드 계획)은 다른 말로 부릅니다.
- 목록에는 `known`인 재화만. 신문: 새 네 종류마다 국내와 국외의 글. 통계: 곡선, 로열티. 시작 화면: 시작 시대 1부터 `FREE_LAST`까지, 자유 게임에서만.
- `transmutation_works`의 한국어 이름은 `web/src/data/name-data/ko.ts:47`에서 가져옵니다.

- [ ] **1단계:** 네이티브 시험: 새 명령마다 견적과 대기열을 거치고, `commands.csv`에 있고, 4시대까지의 모든 재화와 종류에 한국어 이름이 있음. **2단계:** 화면. **3단계:** 보고서에 작업장 화면(열림, 막힘, 톱니 부족), 연구 화면, 곡선의 화면 사진. **4단계:** 커밋 "Client: eras and research".

---

## 묶음 H: 밸런싱

### 과제 25: 실행과 조절 값

**파일:** `engine/fes-sim/examples/era_report.rs`(모드 `era <data dir> <years> <start> <last> <seed>`: 해와 국가마다 곡선, 끝난 항목과 권리자와 혼자 쓰는지 팔았는지, 낸 쪽별 점수, 로열티, 권리가 벌어 준 돈과 든 돈, 만들고 사고 찾은 톱니, 소비자 물가 지수, 생필품 공급, 닫고 파산하고 세워진 작업장, 표의 행 수, 에테르 재고, 권리자의 돈), `data/*/{eras,research,config,recipes}.csv`.

**여기의 실행은 모두 여러 해를 돌므로 사용자의 허락이 먼저입니다.** 바라는 결과는 설계서 10절의 표에 있습니다.

| 순서 | 실행 | 정하는 것 |
|---|---|---|
| 1 | 소형, (1, 4), 연구 없음(`points_a_week` 0), 5년, 시드 하나 | 닫힌 재화가 있어도 건강한가 |
| 2 | 소형, (1, 2), 40년, 시드 1~3 | 속도, 가격, 식량, 연구(설계서 10절) |
| 3 | 소형, (3, 4)와 플레이로 가는 (1, 4) | 에테르, 4시대(전지는 연료의 두 배 값), `transmutation_works` |
| 4 | 대형, 항목을 손으로 끝낸 앞뒤 몇 주 | 검토와 연구가 있는 한 주의 시간 |

- 가격이 너무 빨리 떨어질 때의 조절 값, 순서대로: `era.changes_per_place`, `machine_units`, 항목의 점수. 연구하는 쪽이 너무 적을 때: `pay_a_week`, 점수, `least_return_permille`, `state_share_permille`. 마지막으로, 한 주인이 한 번에 할 수 있는 연구의 수. 데이터의 새 값이 되며 사용자의 허락이 있을 때만입니다(결정 31) **[검토 3]**. 돈의 양은 아닙니다.
- 보고서에서 답할 것: 톱니는 넉넉한가, 어떤 가격에서 일상 소비 대신 전환으로 가는가, 수공구는 얼마나 쌓이는가(조절 값: `toolsmith_e2`의 산출). 줄기 항목을 누가 혼자 써서 한 국가가 멈추는 일이 있는가(있다면, 줄기 항목은 팔 수만 있고 혼자 쓸 수 없게 할지는 사용자만 정합니다, 설계서 13절). 주인들이 품질부터 다 하는가. 권리자에게 돈이 고이는가. 재산으로 갖고 있는 장신구와 금은 식기의 가치는 어떻게 되는가. 농촌 사람은 어디로 가는가. 같은 국가가 모든 것을 먼저 끝내는가.

- [ ] **1단계:** 모드와, 2년 실행이 국가마다 두 줄을 내는 시험. **2단계:** 사용자의 허락 뒤 실행 1과 2, 한국어 보고. **3단계:** 조절 값은 한 번에 하나, 각각 앞뒤를 적어 커밋 하나. **4단계:** 실행 3과 4도 같은 방법으로. **5단계:** GDD(`Docs/GDD/03_Decisions.md`): 자유 모드에서 DEC-137을 대체, DEC-128은 X2로 수정, DEC-055, DEC-120, DEC-125는 유지. 만든 규칙과 위의 결정을 결정 기록에 적습니다.

## 규칙마다 만드는 곳

| 규칙 | 과제 | 규칙 | 과제 |
|---|---|---|---|
| L1, L2 / L3 / L4 | 1, 12 / 3 / 2 | N1 / N2 / N3 | 9 / 6 / 6, 9 |
| R1, R2 | 1(데이터), 2 | P1-P6 | 11 |
| R3-R6, R9 | 13 | A1 / A2-A4 | 1, 12 / 19 |
| R7 / R8 | 16 / 15(품질은 18) | X1, X3, X4 | 20 |
| R10-R13 | 14(열리지 않은 항목의 점수는 13) | X2 | 20(기다림), 21(땅) |
| R14 | 17 | X5 | 22 |
| R15, R16 | 18 | S1, S3 / S2 / S4 / S5 | 4 / 11 / 만들 것 없음 / 14(세금, 배당, 가치) |
| U1-U3 | 2, 8 | T1, T2, T4 / T3 | 23 / 2 |
| M1, M2, M6, M7, M9 | 10(로열티 14, 첫 값 17) | B1, B2 | 12(연구 부분은 13) |
| M3, M4, M8 | 7(M8은 4도) | C1 / C2 / C3 | 7 / 7, 24 / 2, 24 |
| M5 | 7, 9, 10 | C4 / C5 / C6 | 13, 14, 17, 18 / 23, 24 / 24 |

## 상위 세션의 검토 뒤에 바뀐 것

검토: `rust-port`의 `.superpowers/sdd/2026-12-27-era-change/plan-review.md`. 모든 지적을 먼저 코드에서 찾아보았습니다. 막은 네 가지와 나머지 지적이 모두 맞습니다.

| 지적 | 곳 | 한 일 |
|---|---|---|
| B1 | 과제 19, 결정 39 | 자리를 찾을 때 종류 하나만 물을 수 있음 |
| B2 | 과제 2, 9, 14 | `may_use`가 종류를 받음. 국영 기업에서 혼자 쓰는 권리를 지나가는 것은 광산뿐 |
| B3 | 과제 20, 결정 40 | 상태를 표로 적음. 닫을 차례가 된 농장은 지금의 표시를 바로 받고, 작물이 없는 작업장은 새 `WhenFree` |
| B4 | 과제 20 | 두 길이 함께 쓰는 `close_if_free`, 세금 정산 포함 |
| R1, R2, R3 | 과제 20, 결정 7, 40 | 세금이 자기가 표시한 곳을 닫음. `due`는 남고 상태는 주인과 함께 사라짐. 닫혀 있는 파일은 건드리지 않음 |
| R4 | 과제 4 | `investment.rs` |
| R5 | 과제 17, 결정 35 | `Services` 없는 `pay_across` |
| R6, 894줄 | 과제 21 | `land_level`도 그대로. 환전 수수료는 세우는 쪽이 냄 |
| R7, R8, R9 | 과제 13, 14, 결정 36, 설계서 S5 | 두 경우 모두 낸 사람을 지움. `gift`. 로열티는 내는 작업장의 가치를 낮춤 |
| R10, R11 | 과제 19 | 건축 경쟁의 건물과의 순서. `start_next`는 이 사업에만 더 많이 물음 |
| R12 | 과제 16 | 검토 초점 3의 시험 |
| R13 | 과제 9, "바뀐 것 없음" 확인 | 장부는 예외. 건물 기록과 `used`를 언제 적는지 |
| R14 | 과제 21, 전체 제약 | 낙찰자 없는 경매는 빼고, 0주 전의 역사는 넣음 |
| R15 | 과제 10, 17, 20, 22 | `MethodShares`는 한 주에 하나. 표마다 한 번 훑기. 싼 조건 먼저. `abroad` 정리 |
| R16 | "기다리는 계획과 함께 쓰는 곳" | 표, 그리고 `world.works`의 버전 |
| N1, N2, N3 | 과제 3, 20, 9 | 메모리는 리눅스에서. `level > 0`. 국가가 세울 때도 M5 |
| 빠진 표 아홉, 필드별 확인 | 과제 22 | 3, 9, 12~15, 20, 27, 28행 |
| 결정 31 | 결정 27, 31, 과제 15, 25 | 뺌 |

**검토와 다르게 한 곳:** (가) R15는 사는 쪽의 국가가 항목을 끝내면 다른 국가의 사용권을 지우자고 했습니다. 결정 37에 따라 그 사용권은 제삼국의 작업장에도 쓰이므로, 모든 국가가 끝냈을 때나 집단이 끝났을 때 지웁니다. (나) B3의 판정은 닫을 차례가 된 농장이 지금의 `AtYearEnd` 농장처럼 기다린다는 것인데, 그 농장은 한 해에 한 번만 묻습니다. X2는 정리되는 첫 주라고 하므로, 닫을 차례가 된 곳은 매주 묻습니다.

## 상위 세션의 두 번째 확인 뒤에 바뀐 것

문서: `rust-port`의 `.superpowers/sdd/2026-12-27-era-change/plan-review-2.md`, `d5a277f8`의 계획을 읽은 것입니다. 일곱 가지를 먼저 코드에서 찾아보았고, 모두 맞습니다.

| 지적 | 곳 | 한 일 |
|---|---|---|
| F1 | 과제 21, 결정 42 | 한도에 닿은 마을은 닫은 농장의 타일에 농장을 다시 세울 뿐, 다른 것은 못 함. `land_level`의 뜻 |
| F2 | 과제 20, 결정 40 | X3는 닫기를 셈. 떠나는 곳이 닫을 때까지 기다리고, 그 뒤 52주 |
| F3 | 과제 10, 14, 20 | `MethodShares`를 만든 횟수는 검토, 연구, 세금의 차례로 시험 |
| F4 | 과제 4, 14, 17 | `native_table!`이 더한 열을 여럿 받음. `columns.rs`와 `production/mod.rs`를 파일 목록에 |
| F5 | 과제 22 | 필드별 확인은 맵까지 내려가고 `NOT_BY_ROW`도 다룸. 어음의 빌려준 쪽과 정기 예금의 주인도 정리(12, 13행) |
| F6 | 과제 22 | 작업장으로 찾는 곳이 없으므로, 시험은 영수증이 그대로인지 물음 |
| F7 | 과제 9, 21 | 돈을 확인하는 모든 곳에 환전 수수료를 넣은 `Plot::cost()` |
| R14의 마지막 문장 | 과제 17 | 이름을 밝히고 누구를 말하는지 적음 |
| 권리 없는 항목 | 과제 14 | 밝혀 적음 |

**상위 세션이 말하지 않았지만 함께 바뀐 셋:** (가) F1: 계획된 농장은 문을 열 때까지 땅을 잡아 두고, 닫은 농장의 타일에는 농지만 섭니다. 그러지 않으면 결국 단계가 오르거나 땅 하나를 두 번 셉니다. (나) F2: 압류되어 팔린 작업장은 닫은 것이 아니므로 더는 그 장소를 막지 않습니다. 판정에서 나오는 결과이며, 앞의 시험을 뒤집습니다. (다) F6: 열 `opened`를 읽는 곳이 달리 없어서 뺐습니다.

## 반론 검토 뒤에 바뀐 것

검토자는 `a101835a`의 계획을 읽고 세 가지에서 막았고, 작은 두 가지를 덧붙였습니다. 상위 세션이 계획과 코드에서 하나씩 확인했고 이 세션도 확인했습니다. 다섯 가지 모두 맞습니다.

| 지적 | 곳 | 한 일 |
|---|---|---|
| A1 | 과제 14, 결정 36, 과제 23 | `RoyaltyBooks`가 달력의 두 해를 담음. 그해의 첫 기록이 장을 넘기고, 세금과 `ResearchYear`는 앞의 해를 읽음 |
| A2 | 과제 17 | 환전 수수료를 넣은 사는 쪽 주화의 `Offer.cost`를 `total()`에. 환전이 다 바꿀 수 없는 제안은 없고, 그래서 채권도 내지 않음 |
| A3 | 과제 14, 17, 결정 35 | `owed_to`가 권리자와 함께 국가를 알려 줌. 로열티와 첫 값은 파는 쪽의 국고로 |
| A4 | 과제 15, 17, 결정 29 | 점수의 값은 데이터의 두 값에서. 한 주 0점이 뜻하는 것 |
| A5 | 과제 23, 저장하는 것의 표 | 구역, 버전, 옛 저장이 어떻게 되는지 |

**맞지 않지만 이제 적어 둔 것:** 빈 밭에 대출이 있는 닫을 농장이 `AfterHarvest`에 갇힌다는 지적. `harvested()`는 `AfterHarvest`이면서 서 있는 것이 없는 모든 행을 내놓고(`crops.rs` 162-166), `close_harvested`는 새해가 아닌 모든 주에 돕니다(`income_tax` 157-160). 과제 20에 적었고, 그 시험이 닫는 주를 묻습니다.
