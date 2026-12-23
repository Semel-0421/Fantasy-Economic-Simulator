# 통계 이력과 GDP 구현 계획

> 영문 원본: `2026-12-22-statistics-history-and-gdp.md`. 빌더는 영문본을 따릅니다. 이 문서는 사용자 검토용 한국어판이며, 두 문서가 다르면 영문본을 고친 뒤 이 문서를 맞춥니다.

날짜: 2026-12-22. 상태: **사용자 승인을 기다립니다. 독립 코드 검토 네 번을 코드에서 확인하고 반영했으며 ("검토로 바뀐 것", "2차 검토: 답", "3차 검토: 답", "4차 검토: 답" 절), 리드와 사용자의 답도 반영했습니다. 아직 사용자가 승인하지 않았습니다.** 영문 원본: `2026-12-22-statistics-history-and-gdp.md`.

**목표:** 새 이력 H1~H9를 저장 단계 하나로 기록하고, 생산 기준과 소득 기준 GDP, 실질 GDP와 디플레이터, M1, M2, 유통속도와 수량 방정식 점검, 실질 잔액과 실질 이자를 정수 수치로 발표합니다. NPC와 플레이어는 같은 곳에서 읽습니다. 지출 기준 GDP(S3)는 **여기서 만들지 않습니다**. 엔진이 지금 기록하는 것만으로는 맞추기용 줄 없이 만들 수 없습니다. 뒤의 패키지로 이름만 적어 둡니다 ("이 패키지에 없는 것").

**구조:** 새 이력은 통계 섹션의 기존 증거 옆(`WorldState`, 월드 해시 밖)에 `StatsSeries` 하나로 묶어 둡니다. 기존 기록에 이미 있는 자료는 그 기록의 필드나 읽기 함수로 처리하고 사본을 만들지 않습니다. 한 기간의 거시 수치는 그 기간을 마감하는 턴에, 그 순간 완성된 증거로 한 번 계산해 저장합니다. 읽기 함수 하나가 통계청 시차를 적용하며, 통계청 표, 뷰, NPC가 모두 이 함수를 거칩니다.

**기술:** Rust, `fes-core`·`fes-data`·`fes-sim` 크레이트, `cargo nextest`.

**설계 문서:** `Docs/superpowers/specs/2026-12-22-statistics-and-forecast-formulas-design.md` (2026-12-22 승인) 1~6절, 9절, 10절의 구현 단계 2와 3입니다. 앞선 설계 `Docs/superpowers/specs/2026-12-08-statistics-office-design.md`도 그대로 유효합니다. 빌더는 둘 다 읽습니다.

**기준:** `origin/claude/plan4a-impl`의 `50378375`. 플랜 4c C1이 들어 있습니다 (앞의 세 검토는 `64f948b9`를 읽었습니다). 아래 경로는 다른 폴더로 시작하지 않으면 `engine/fes-sim/` 아래입니다. 줄 번호는 기준 커밋에서 읽은 것입니다.

**표시:** **[Planner]** 는 설계가 말하지 않았거나 코드와 다르게 적은 곳에서 이 계획이 고른 것이며, 리드나 사용자가 고칠 수 있습니다. **[Draft]** 는 밸런싱 값입니다.

## 공통 제약

- **목적 규칙 (설계 7절).** NPC가 쓸 수 있는 수치는 발표된 수치이고, 플레이어는 같은 턴에 같은 수치를 봅니다. 이 패키지는 발표만 하고, 의사결정 사용은 넣지 않습니다. 여기서는 어떤 에이전트 코드도 `StatsSeries`를 읽지 않으며, 저장된 거시 수치는 `macro_accounts` 안에서만 보입니다. 밖으로 나가는 길은 `published` 하나입니다.
- **새 코드에는 G 등급만.** 이 패키지가 저장하는 값은 모두 `i64`, `i128`, 원시 `Fx`(Q47.16)입니다. `src/stats/series/`와 `src/stats/macro_accounts/`에는 `f32`와 `f64`가 없습니다. 표시 전용 값은 `src/views/statistics.rs`나 클라이언트에서 만들고 다시 읽히지 않습니다.
- **단위와 무관.** 어떤 상수도 금화나 은화를 가정하지 않습니다. 은화 전환은 설계 12절이며 이 패키지에 없습니다.
- **동작 변화 없음.** 동전이 움직이지 않고, 가격이 바뀌지 않고, 난수를 뽑지 않습니다. 다음 규칙의 임시 기록 비교로 증명합니다. 해시가 움직이면 멈추고 보고합니다.
- **커밋된 골든 게이트를 대신하는 임시 기록 비교.** 커밋된 픽스처와의 해시 일치는 게이트가 아니며 (사용자, 2026-12-08) 기준 커밋에서 이미 실패합니다. 그래서 이 계획은 규칙 13을 쓰지 않습니다. 빌더는 작업 1 전에 기준 커밋의 실행을 저장소 밖의 임시 폴더에 기록하며, 이 기록은 커밋하지 않습니다. **모든** 작업마다, 커밋하기 전에, 모든 턴의 월드 해시와 모든 섹션 해시가 그 기록과 같아야 합니다. `stats.history`는 둘 다에 들어 있지 않습니다. 모든 작업 뒤에 돌리는 까닭은 해시 밖의 증거도 동작에 쓰이기 때문입니다. `src/agents/migration_system.rs:107-127`이 발표된 고용을 읽습니다. **실행과 길이:** `Default_Seed1_Living`(시드 1, 출시 설정의 시작)과 `Default_Seed2`(시드 2, 평평한 시작)를 각각 53턴. 52턴에 분기 말 네 번과 연말 한 번이 들어가고, 53번째 턴은 연 마감 뒤의 첫 턴입니다.
  - 기록은 기준 커밋 작업 트리의 `engine/`에서, 그 커밋의 데이터로: `cargo run --release -p fes-golden -- record --fixtures <scratch> --runs --run <name> --until 53 --data ../data/free`.
  - 비교는 브랜치의 `engine/`에서: `cargo run --release -p fes-golden -- check --fixtures <scratch> --runs --run <name> --until 53 --data ../data/free`. 기대: 어긋남 없음, `Default_Seed2`는 `54 comparisons match (stopped early)`(0턴 포함), `Default_Seed1_Living`은 `53`. `--until`은 꼭 줍니다. 없으면 도구가 저장 전체의 해시도 비교하는데, 저장에는 `stats.history`가 있어 반드시 달라집니다.
- **커밋된 픽스처는 건드리지 않습니다.** `engine/fixtures/` 아래에서 `stats.history` 24를 담은 파일(저장, 단계 파일)은 M3 합류 때 한 번 다시 기록합니다. 그때까지 보고서에는 기준 커밋에서 이미 실패하는 픽스처와 버전 25 때문에만 실패하는 픽스처를 이름으로 적습니다. 설정 키 셋은 어떤 픽스처도 움직이지 않습니다 (작업 1). 그 밖의 실패가 있으면 작업을 멈춥니다.
- **합류 한 번, 저장 단계 하나 (리드 2026-12-22).** 이 패키지는 브랜치 하나에서 만들고 한 번에 합칩니다. `stats.history`는 작업 1에서 24에서 25로 올라가고, 이후 작업은 같은 번호 아래 직렬화를 늘립니다. 끝나지 않은 브랜치의 저장 파일이 빌더의 기기 밖으로 나가지 않기 때문에만 가능한 방식입니다. 이전 섹션은 지금처럼 거부합니다 (`src/stats/save.rs:226`, 사용자 2026-12-16: 이전 변환 없음). 같은 파일을 쓰는 다른 작업선(`src/agents/production/job.rs`, `job/survey.rs`, `src/stats/save.rs`, `src/stats/aggregate.rs`, 설정 파일)의 순서는 그 한 번의 합류를 중심으로 리드가 정합니다.
- **계산은 모두 합니다.** 표본 추출, 범위 생략, 시간을 아끼려고 수치를 빼는 일은 없습니다 (12-08 설계의 금지 목표).
- **테스트는 실패할 수 있어야 합니다 (리드 2026-12-22).** 테스트는 코드가 틀릴 수 있는 것을 확인합니다: 따로 계산한 두 경로의 일치, 버그가 있으면 깨질 한계, 답을 아는 손으로 만든 사례. 만드는 방법 때문에 늘 참인 관계(한 줄로 맞출 때의 `income.gdp() == production.gdp()`)는 본문에 적을 뿐 테스트가 아닙니다. 기록된 숫자를 고정하지 않습니다.
- **테스트의 자리.** 크레이트의 `tests/` 폴더는 `pub` 항목만 봅니다. **(U)** 표시는 코드 옆 `*_tests.rs` 파일의 단위 테스트이며, `office_tests.rs`처럼 `src/stats/mod.rs`에 `#[cfg(test)] mod`로 등록합니다. **(I)** 표시는 `tests/stats_series.rs`에 두고 `pub` 항목만 씁니다. 새 테스트 파일은 `tests/main.rs`에 `mod` 줄이 필요합니다 (`Docs/superpowers/testing.md`).
- 게이트와 긴 테스트는 `2026-12-14-plan4-execution.md` 1·2절을 따릅니다. 벤치, 긴 실행, 합류, 푸시는 매번 사용자 승인이 필요합니다. 작업 하나에 커밋 하나이며, 보고서는 `.superpowers/sdd/stats-history/task-N-report.md`에 씁니다.

## 검토 초점

설계가 함의하지만 9절이 시험하지 않는 입력입니다. 각 항목의 테스트는 적힌 작업에 있습니다.

1. **4주마다 가격을 고치는 시장.** 다섯 단계 중 셋은 매주 가격을 고치지 않습니다 (`fes-data/src/config/defaults.rs:7-27`: 주기 4, 4, 2, 1, 1). H1은 셀이 실제로 가격을 고친 때에만 갱신하고 주 단위로 환산합니다. 작업 7.
2. **분기 마감과 읽을 수 있게 되는 턴 사이의 저장.** 수치는 마감 때부터 저장에 들어 있고, 읽기 함수가 시차가 지날 때까지 숨깁니다. 그 사이의 저장과 불러오기는 어느 쪽도 바꾸지 않아야 합니다. 작업 13.
3. **기준 가격이 생기기 전의 기간.** 1년 차와 2년 차 1~3분기에는 실질 GDP, 디플레이터, 그리고 이를 쓰는 모든 줄이 0이 아니라 "없음"입니다. 작업 11.
4. **발행 주체가 없는 범위.** 국가와 지역에는 자체 동전 공급량이 없습니다 (`src/stats/regional.rs:17,121-128`). 그곳에서 M0는 없고 M1, M2, 유통속도는 그대로 발표합니다. 작업 12.
5. **어떤 범위에서 화폐나 생산이 0인 기간** (빈 지역). 유통속도, `k`, 디플레이터와 모든 비율은 "없음"이며, 0으로 나누거나 포화된 숫자가 나오지 않습니다. 작업 11, 12.

---

## 검토로 바뀐 것

독립 검토자가 첫 초안(`4585b157`)을 기준 커밋과 대조했습니다. 이번에 다시 쓰면서 지적마다 코드를 다시 읽었습니다. 차단 사항 7개는 모두 맞습니다.

| # | 지적 | 코드 | 이제 이 계획은 |
|---|---|---|---|
| B1 | 위탁 산출을 두 번 셈 | 맞습니다. `consign_to_market`이 같은 수량에 `FacilityOutput`과 `ConsignedOutput`을 함께 기록합니다 (`src/agents/production/job/output.rs:592-617`). 엔진 자신의 생산자 합계는 `FacilityOutput`만 씁니다 (`src/stats/office_tests.rs:155-157`) | `ConsignedOutput`은 GDP에서도 H7의 가중치에서도 비교용입니다. 경계 표, 작업 6과 10 |
| B2 | 부패와 매매 차익의 부호가 반대 | 맞습니다 (10개 생산, 3개 부패, 7개 판매이면 생산은 지출에 부패 3을 **더한** 값입니다) | 평가 줄을 만들지 않습니다. 올바른 부호는 "이 패키지에 없는 것"에 있습니다 |
| B3 | 평가 줄에 출처가 없음 | 맞습니다. 분기 마감 때 분개장이 보관소로 넘어갑니다 (`src/stats/aggregate.rs:1112`). `market_inventory`는 (집단, 대륙) 키이고, 집단이 없는 로트를 건너뛰며 (`src/stats/inventory.rs:123-143`), 국가나 지역이 없습니다 | 지출은 만들지 않습니다. 모든 수치는 마감 턴에, 그 순간 완성된 증거로 계산합니다 (S9 참조) |
| B4 | 세 방식의 경계가 다름 | 맞습니다. `Construction`은 생산 행 없이 가계에 바로 지급됩니다 (`src/agents/investment.rs:338-345`, `898-904`, `src/commands/facility.rs:374-380`). 국가는 준비금에서 임금을 줍니다 (`src/agents/state_spending.rs:39-62`). 가정 잉여는 위탁되어 팔립니다 (`src/agents/purses_systems.rs:299-318`). 상인이 낸 운임은 `TransportOutput`에 있습니다 (`src/stats/production_accounts/carriage.rs:31-43`) | 경계 표가 먼저 나옵니다. 정부 산출과 건설은 비용으로, 가정 산출은 생산에서 한 번 셉니다 (리드의 결정 3). 작업 9b가 레인으로 구분할 수 없는 줄을 기록합니다 |
| B5 | 세금과 보조금을 두 번 셈. 레인으로 `Tax`를 나눌 수 없음 | 맞습니다. 레인은 (지급 부문, 수취 부문, 종류)입니다 (`src/stats/aggregate.rs:55`). 상인의 통행료도 `Tax`이고 (`src/agents/merchants/job_trip.rs:179`) 상인의 퇴직금세도 `Tax`입니다 (`src/agents/income_tax.rs:273`). 사치세는 판매 금액에서 떼어 냅니다 (`purses_systems.rs:177-199`, `src/economy/pricing/foreign.rs:436-444`). 보조금은 표시 가격 위에 더 줍니다 (`output.rs:619-638`) | GDP는 기장된 시장 가격 그대로 `O − I`이며 세금과 보조금 조정이 없습니다. 세금과 보조금은 구분할 수 있는 만큼 종류와 지급 계정별 참고 줄로 보입니다 (리드의 결정 2). 작업 9와 10 |
| B6 | 발행자별 이율이 없음 | 첫 기준 커밋에서는 맞았습니다. C1 뒤에는 국가 채권에 그 국가의 가산금리도 붙습니다 (`src/agents/credit_system.rs:86-114`). 회사 채권에는 없습니다 | H3은 설정 이율에 발행자의 가산금리를 더한 값이며, 이자를 붙이는 바로 그 함수에서 읽습니다. 작업 8 |
| B7 | 순서와 타입 | 맞습니다. `TableView`에는 열과 행만 있습니다 (`src/stats/office.rs:92-95`) | 작업을 의존 순서로 놓았고, 모든 타입은 처음 쓰기 전에 정의합니다. 표 주석은 필요 없습니다. 테스트마다 (U)나 (I)를 표시했습니다 |
| S1 | 소득 항등식은 만드는 방법 때문에 늘 참 | 맞습니다 | 더는 테스트가 아닙니다. 임금과 배당을 따로 계산되는 분기 집계와 대조하고, 맞추는 줄은 보고합니다. 작업 10 |
| S2 | 금융 기록과의 일치 테스트는 통과할 수 없음 | 맞습니다. `recompute`는 상인과 플레이어의 현금을 지금 서 있는 곳에, 본국 동전으로 둡니다 (`src/agents/finance_system.rs:101-110`). `regional`은 `Account::node`의 자리에 두고 음수 잔액도 넣습니다 (`regional.rs:91-93`) | 테스트를 뺐습니다. 같은 잔액을 나눈 합계 확인으로 바꿨습니다. 작업 4, C14 |
| S3 | 산출이 능력을 넘을 수 있음 | 맞습니다. `full_output`은 능력 둘레에서 `variance_permille`만큼 흔들립니다 (`src/agents/production/job.rs:501-509`, `fes-core/src/det.rs:91-96`) | 한계에 그 폭을 넣었습니다. 작업 5 |
| S4 | 병렬 유휴 테스트가 아무것도 확인하지 않음. `apply_plans`에 `Blocked`가 없음 | 맞습니다. `Batching::RELEASE`는 병렬로 나누지 않습니다 (`job/survey.rs:37-41`). 생산할 수 없는 시설에는 계획이 없습니다 (`src/agents/production/job/survey.rs:161`, `200`) | 테스트가 묶음 크기를 직접 넘깁니다. 계획이 `None`인 곳에서 `Blocked`를 적습니다. 작업 5 |
| S5 | `no_real_figure_before_the_reference_year`가 규칙과 모순 | 맞습니다 | 규칙은 하나입니다. 마감할 때 기준 가격이 있으면, 그리고 그때에만 실질 수치가 있습니다. 작업 11 |
| S6 | 기준 가격에 환율 계열이 없음. 순수요가 음수일 수 있음 | 가격 증거에는 평균 환율이 없습니다 (`src/stats/prices.rs:14-28`) | 기준 가격과 그해 환율을 2년 차 생산 증거에서 얻습니다. 행마다 두 동전 금액이 모두 있습니다. 가격 증거도 수요 가중치도 쓰지 않습니다. 작업 11 |
| S7 | 순 디플레이터인지 총 디플레이터인지 | 적혀 있지 않았습니다 | 총액입니다. 그 범위의 재화 **산출** 행의 디플레이터입니다. 작업 11 |
| S8 | 버전 하나에 형식 여럿 | 맞습니다 | 공통 제약의 "합류 한 번, 저장 단계 하나" |
| S9 | `finish_turn`이 분기 말이 아니면 일찍 끝남 | 맞습니다 (`src/stats/aggregate.rs:1093-1098`) | `E + lag`에 실행하는 것이 없습니다. 수치는 마감 턴에 계산하고 시차는 읽을 때 적용합니다. 다른 모든 표의 `Period::published`와 같습니다 (`office.rs:28-53`) |
| S10 | 인플레이션과 대출 이율은 마감 때 값이어야 함 | 맞습니다 | S9에서 저절로 따라옵니다. 작업 12 |
| S11 | 부동소수점 검사가 기존 코드에서 실패 | 맞습니다 (`src/stats/save/deferred.rs:133-134`, `office_tests.rs:190-193`) | 새 폴더 둘만 검사합니다. 작업 16 |
| S12 | 운송업자의 `Upkeep`이 중간투입이면서 임금 | 맞습니다 (`carriage.rs:54-59`, `office.rs:254-257`) | `TransportIntermediate`는 빼지 않고 `Upkeep`은 임금입니다. 엔진 자신의 생산자 경계와 같습니다 (`office_tests.rs:150-156`). 경계 표 |
| 사소 | 허용 오차, HHI 테스트, 주간 범위 찾기 | 맞습니다 | 허용 오차는 작업 12에서 유도합니다. HHI 테스트는 작업 6의 손으로 만든 사례로 바꿨습니다. 주간 순회는 집계 없이 판매자의 노드와 상위 노드를 읽습니다 (작업 7) |

---

## 2차 검토: 답

두 번째 검토자는 `a0fffdfb`를 확인했습니다 (`.superpowers/sdd/stats-history/plan-review-2.md`). 항목마다 코드를 다시 읽었습니다. 차단 사항 4개는 모두 맞습니다. 수정 권고 하나는 지적은 맞지만 해법이 맞지 않습니다 (`made_units`의 한계). 두 항목은 검토가 요구한 것보다 더 필요했습니다 (유휴 능력, 환급).

| 항목 | 코드 | 이제 이 계획은 |
|---|---|---|
| 차단 1: 통화 경계를 넘는 임금을 두 번 셈 | 맞습니다. `post_fill`은 지급자에서 `InternationalReserve(from)`으로, `InternationalReserve(to)`에서 수취자로 같은 종류의 기록 둘을 남기고 연결합니다 (`src/economy/settlement/exchange.rs:304-319`). 분기 집계는 그런 기록을 세계 레인에 적지 않습니다 (`src/stats/aggregate.rs:444-455`, `188-196`) | 연결된 흐름은 모든 경계 줄에서 지급자 쪽 기록으로 한 번만 셉니다. 경계 절, 작업 9 |
| 차단 2: 받는 쪽의 부문으로는 최종 배당과 넘겨주는 배당을 구분할 수 없음 | 맞습니다 (`src/stats/account.rs:85,96-97`, `src/agents/production/upkeep.rs:97-118,314-320,331-354`, `src/agents/private_banks/deposits.rs:185-216`) | 계정으로 분류합니다. `Households`가 지급한 배당은 따로 둔 참고 줄입니다. 경계 절, 작업 9와 10 |
| 차단 3: 세계보다 아래의 실질 수치에 통화가 섞임 | 맞습니다 | 세계보다 아래는 처음부터 끝까지 현지 동전이며 마지막 환산이 없습니다. 작업 11 |
| 차단 4: 재화 번호를 현금 위치와 비교함 | 맞습니다. `OwnerChange`에는 `cash`와 `accruals`만 있습니다 (`src/stats/journal.rs:175-180`) | `OwnerChange`에 `goods`를 넣고 `group_row`가 `Lane`을 받습니다. 작업 6 |
| 세계 금액은 동전 정수 | 맞습니다 (`aggregate.rs:905`) | 작업 9에 적었습니다 |
| 기준 연도의 한계 | 맞습니다 | 한계는 가격이 있는 수량입니다. 작업 11 |
| 디플레이터가 0 | 맞습니다 (`Fx`를 0으로 나누면 0이 됩니다, `fes-core/src/fx.rs:157-165`) | 실질 수치가 없습니다. 서비스 줄은 정확한 비율로 계산합니다. 작업 11 |
| 수량 방정식 점검의 허용 오차 | 맞습니다 | 한계를 `V`와 `P`에 맞춰 늘립니다. 다른 해법인 `ln V = ln GDP − ln M1`을 쓰면 잔차에서 M1이 사라져, 잘못된 M1을 더는 찾지 못합니다. 작업 14 |
| 첫 발표 전의 실질 이율 | 맞습니다 (`src/agents/finance.rs:184`) | 없음으로 둡니다. `1 + π`가 0보다 크지 않을 때도, 담을 수 없는 크기의 `velocity`나 `k`도 같습니다. 작업 12 |
| `Fx`에 `mul_q16`이 없음 | 맞습니다 | `i128` 식을 그대로 적었습니다. 작업 12 |
| H1에서 기본 수요가 없는 재화가 빠짐 | 맞습니다 (`src/stats/prices.rs:62`) | H1은 모든 시장 셀을 다룹니다. 메모리 수치는 이미 모든 셀의 개수였으므로 그대로입니다. 작업 7 |
| 금액이 0인 H6, `Fx` 곱셈 | 맞습니다 | 그런 분기는 건너뛰고 곱은 `i128`로 합니다. 작업 7 |
| 차단된 시설의 생산능력 | 맞습니다. 다만 해법에 주의가 필요합니다. 그 시설의 `facility_output_capacity`는 채우면 **안 됩니다**. 그 주의 임금을 그 열로 계산하므로 (`src/agents/production/upkeep.rs:131-136`) 채우면 동전이 움직입니다 | 유휴 기록에 자체 열을 둡니다. 작업 5 |
| `made_units`의 한계: 산출 줄마다 한 단위 | 지적은 맞습니다 (가동마다 한 단위는 틀립니다). **제안된 한계도 성립하지 않습니다.** 반올림한 수량에 `output_mul`과 등급의 배율을 다시 곱하고, `output_units`는 올라간 등급의 배율(`up_modifier`)을 읽지 않으며, 셀이 없는 산출에는 배율이 아예 붙지 않습니다 (`src/agents/production/job.rs:377-390`, `job/output.rs:314-321,343-388`) | 한계를 두지 않습니다. 엔진이 다른 곳에서 세는 수량(`FacilityListOutput`)과의 정확한 대조와 손으로 만든 사례를 씁니다. 작업 5 |
| 참고: `the_closing_line_is_within_gdp` | 맞습니다. 한계가 아니라 기대입니다 | 테스트에서 빼고 수치를 보고합니다. 작업 10 |
| 참고: 세금 환급의 지역 | 맞습니다 (`src/agents/intermediation/tax/weekly.rs:661-676`) | 수취자의 노드입니다. 연결된 흐름이면 다른 줄처럼 지급자의 노드입니다. 작업 9 |

---

## 3차 검토: 답

세 번째 검토자는 `076836ed`를 확인했습니다 (`.superpowers/sdd/stats-history/plan-review-3.md`). 2차 검토의 항목은 모두 해결되었고 차단 사항 하나가 남았습니다. 모든 항목이 코드에서 맞습니다.

| 항목 | 이제 이 계획은 |
|---|---|
| 차단: 골든 게이트는 기준 커밋에서도, 버전 25 뒤에도 통과할 수 없음 | 공통 제약의 임시 기록 비교를 씁니다. C13을 고쳤습니다. (이 칸에 있던 `fixtures/data/*.json` 이야기는 틀렸습니다: 아래 N10) |
| 국가는 지역의 합보다 큼 | "국가 자체의 자리"를 더합니다. 작업 4 |
| 뷰와 표의 비교 | 뷰는 반올림한 수치와, 표는 원시 수치와 비교합니다. 열 이름은 "Q16 주화"입니다. 작업 13 |
| 배당을 받는 `InternationalReserve` | 연결되지 않은 기록이면 최종입니다. 경계 절, 작업 9 |
| 버전 24를 고정한 테스트 | 작업 1에 목록을 적었습니다 |
| `valid_for`와 `overdrawn`의 부호 | 작업 4 |
| `MacroStore`의 직렬화 | 타입 옆에 둡니다. 작업 13 |

---

## 4차 검토: 답

이전 내용을 모르는 새 검토자가 `6ec51487`을 확인했습니다 (`.superpowers/sdd/stats-history/plan-review-4-fresh.md`). 항목마다 `50378375`에서 다시 읽었습니다. N9의 줄 번호 하나와 S5의 이유를 빼면 모두 맞습니다.

| 항목 | 코드 | 이제 이 계획은 |
|---|---|---|
| B1: 기준이 옮겨짐 | 맞습니다. `state_spread`와 `weekly_accrual`이 있습니다 (`src/agents/credit_system.rs:86,101`). 회사 채권에는 가산금리가 없습니다 | 기준은 `50378375`이고 인용한 줄을 모두 대조했습니다. 작업 15를 작업 8에 합쳤고 B6과 C12를 고쳤습니다 |
| S1: 비교하는 작업이 너무 적음 | 맞습니다 | 모든 작업 뒤에 합니다. 공통 제약 |
| S2: `credit_system.rs`가 빠짐 | 맞습니다 | 파일 지도, 작업 8 |
| S3: 시설은 S11 | 맞습니다 (`src/stats/account.rs:85,90,102`) | 본문과 테스트를 고쳤습니다. 경계 절, 작업 9 |
| S4: 준비금 임금에 나눠 준 돈과 채권 대금이 있음 | 맞습니다. 모두 종류가 `Wage`라서 기록으로는 구분할 수 없습니다 | 경계와 종류는 그대로 둡니다. 정했습니다 [User 12-23]: 모두 정부 산출입니다. 참고 줄이 출처별로 나눕니다 (작업 9b) |
| S5: 분산이 저장 눈금보다 작음 | 눈금은 맞습니다. `Fx::ln`의 오차는 문서의 2⁻¹²이 아니라 실제로는 원시 반 단위쯤이므로 (Q56에서 한 번 반올림), 문제는 오직 눈금입니다 | 로그의 평균, 분산, 공분산을 Q32로 둡니다. H9도 같습니다. 평균도 넣은 까닭은, 원시 눈금에서는 주간 평균이 1.5 × 10⁻⁴까지 어긋난 채 멈추고 이는 한 해 0.8퍼센트이기 때문입니다. 작업 7의 규칙으로 직접 계산해 보니 1 % 교대 변화는 어느 눈금에서나 3 % 이내라서 이 결함을 드러내지 못하고, 0.1 % 변화는 옛 눈금에서 0으로 저장됩니다. 둘 다 테스트로 둡니다. 작업 7과 14 |
| S6: 세계보다 아래의 디플레이터 | 맞습니다 | 그 범위의 상대 가격 수준이 들어 있습니다. 행 이름에 적고 범위별로 테스트합니다. 작업 11과 13 |
| S7: 되돌리기 | 맞습니다. 시작점은 분개장만 복사하고, 되돌릴 때 살아 있는 섹션 전체를 쓰고 다시 읽습니다 (`src/stats/save/rollback.rs:69-108`). 그 구간은 분기를 열 때 돌며 (`src/agents/intermediation/hiring/lifecycle.rs:197`), 그 턴에 계열을 쓰기 전입니다 | 계열은 되돌리는 섹션 안에 있고 복사본 밖에 있습니다. 작업 1의 테스트, 비용 줄 |
| N1: 첫 간격이 짧음 | 맞습니다 (`src/schedule.rs:50-55`) | 작업 7에 적었습니다 |
| N2: `add_flows`와 병렬 집계 | 맞습니다 (`src/stats/aggregate/collect.rs:69-87`) | 작업 6 |
| N3: `CompanyTaxHold` | 맞습니다 | 의도한 대로 은행 밖 화폐이며 M1 안입니다. 작업 4 |
| N4: 계정 하나에 항목 여럿 | 맞습니다 (`src/stats/account.rs:240-300`) | `overdrawn`은 `recompute`처럼 항목별입니다. 작업 4 |
| N5: 가격 없는 투입이 부가가치를 올림 | 맞습니다 (`src/agents/production/job/purchase.rs:33-40`) | 가격 없는 투입과 산출 수량을 참고 줄 둘로 나눕니다. 작업 10 |
| N6: 그 주에 옮긴 판매자 | 맞습니다 | 주간 순회도 기록된 노드를 씁니다. 작업 7과 9b |
| N7: 연결된 배당 | 맞습니다. 지금은 없습니다 | 디버그 단언을 둡니다. 작업 9b |
| N8: 시장이 없는 시설 | 맞습니다 (`src/agents/production/job.rs:645-652`) | `Unprofitable`이 아니라 `MissingInput`입니다. 작업 5 |
| N9: 옛 줄 번호 | 셋 가운데 둘이 맞습니다. `job/survey.rs:200`은 옳습니다. 계획이 없음을 알게 되는 줄입니다 | 고쳤습니다 |
| N10: 설정 키와 픽스처 | 맞습니다. 기본값인 키는 `effective`에서 빠지고 (`fes-data/src/config/statistics.rs:32-43`), `parity.rs`에는 `statistics` 필드가 없습니다 | 움직이는 픽스처도, 바뀌는 `config.csv`도 없습니다. 작업 1 |
| N11: 작업 9가 가장 큼 | - | 작업 9(분류)와 작업 9b(주간 기록)로 나눴습니다 |

---

## 설계 문서 수정 필요 사항

설계가 "있다"고 적은 것을 기준 커밋의 코드에서 확인했습니다. 설계가 코드와 다른 곳에서는 이 계획이 코드를 따르고, 그 내용을 여기에 적습니다. 리드는 C1~C13을 2026-12-22에, C14를 자리 규칙과 함께 2026-12-23에 받아들였습니다. C15~C18은 새로 넣었습니다.

| # | 설계의 서술 | 코드 | 이 계획 |
|---|---|---|---|
| C1 | 3절: 재화 흐름이 (재화, 부문, 부문)별로 있음 | 레인 키는 재화의 **분류(category)** 이고, 금액만 있고 수량은 없습니다 (`src/stats/aggregate.rs:558,586`) | H6과 H8에는 재화별 수량과 금액이 필요합니다. 작업 6이 분기 집계에 넣습니다 |
| C2 | 3절, S2: 생산 계정에 "기준 가치"가 있고, 이를 기준 가격으로 매긴 가치로 읽음 | `reference_q16`은 **환율로 환산한** 기준 동전 금액입니다 (`src/stats/production_accounts.rs:283`). 불변가격 가치가 아닙니다 | 실질 가치는 `수량 × 그 재화의 기준 가격`입니다. 작업 11 |
| C3 | 3절: 생산 계정이 (노드, 업종, 재화·등급)별 | 기장 위치는 **지역**(또는 상위 노드)입니다 (`src/stats/production_accounts.rs:262-263`) | 이 계획에서 가장 작은 범위는 어디서나 지역입니다 |
| C4 | H1: 셀마다 주간 로그 가격 변화 | 셀은 단계별 주기(1, 2, 4주)로 가격을 고칩니다 | 검토 초점 1, 작업 7 |
| C5 | H4: 노드별 새 계열 | 임금 총액(종류 `Wage`, `WeeklyWage`, `Upkeep`, `SurplusLevy`, `src/stats/office.rs:254-257`)과 고용 인·분기(`src/stats/regional.rs:23`)가 이미 범위별로 4분기와 10년치 있습니다 | **새 상태 없음.** 읽기 함수가 둘을 잇습니다 (작업 3). 가장 작은 범위는 지역입니다 |
| C6 | H5 사유: 투입 부족, 현금 부족, 수요 없음, 노동 없음, 가드 `input_cost >= output_value` | 생산에는 **노동 투입이 없습니다**. 고용은 지갑별 모형 비율입니다 (`src/agents/labor.rs:8`). 가드는 그 자체로 가동을 멈추지 않고, 부족한 투입에 대한 **입찰**을 멈춥니다 (`src/agents/production/job.rs:650`, `job/survey.rs:350`). 납품처가 가득 차면 가동이 멈추고 (`job.rs:395-411`), 사업 차단이나 빈 광산도 그렇습니다 (`production/mod.rs:449`) | 기록하는 사유: `MissingInput`, `Unprofitable`(투입이 없고 가드가 입찰을 막음), `NoCash`, `NoDemand`(자리가 없거나 계획이 0), `Blocked`. "노동 없음"은 뺍니다 (리드 2026-12-22) |
| C7 | H7: 연간 투입 행렬을 10년 보관 | 연간 생산 계정이 이미 (지역, 업종, 재화, 분류)별 투입·산출 수량을 10년 보관합니다 (`src/stats/production_accounts.rs:288-292`) | **새 상태 없음.** 읽기 함수가 행렬을 만듭니다 (작업 6) |
| C8 | S5: 금융 기록에서 `V = GDP / mean(M1)` | 금융 기록은 분기 말 시점 값이고, `nation_deposits`는 요구불·정기·펀드 동전을 합칩니다 (`src/agents/finance_system.rs:125`). M1의 평균은 없습니다 | 범위별 통화 지표를 주마다 새로 기록합니다. 보유 동전 기록 옆에 둡니다 (작업 4) |
| C9 | S5: `M0` = 동전 공급량, 범위별 | 발행 동전은 대륙과 세계에만 있습니다 (`src/stats/regional.rs:17,121-128`) | 검토 초점 4 |
| C10 | S1: `GDP = Σ(O − I) + 생산물세 − 보조금` | 산출은 시장의 표시 가격으로 기장됩니다. 사치세는 그 판매 금액에서 떼므로 이미 `O` 안에 있고, 보조금은 그 위에 주므로 들어 있지 않습니다 (B5). `TransferKind::Tax` 하나가 기업세와 회사 화물의 통행세를 뺀 모든 세금을 담습니다 | 기장된 시장 가격 그대로 `GDP = O − I`입니다. 세금과 보조금은 참고 줄입니다 (리드의 결정 2) |
| C11 | 2절: 발표 인플레이션은 `finance_system.rs`의 `publish` | 확인했습니다 (`src/agents/finance_system.rs:302-314`). 새해에 **시차 없이** 발표되고, 통계청 표는 2주 늦습니다 | 여기서 바꾸지 않습니다 ("이 패키지에 없는 것") |
| C12 | H3: 발행자별 분기 말 만기수익률 | 채권에는 설정 이율로 이자가 붙고, 국가 채권에는 그 국가의 가산금리가 더해집니다 (B6). 채권 가격은 없습니다 | H3은 가산금리를 포함한 발행자의 적용 이율입니다. **시장 수익률이 아닙니다.** 작업 8 |
| C13 | 4절: "모두 통계 저장 섹션에 추가" | 맞는 자리임을 확인했습니다. 이 섹션은 월드 해시 밖이므로 (`src/world/mod.rs:69`, `src/stats/aggregate.rs:1004`) 해시는 움직이지 않습니다. **다만 저장은 불러올 수 있어야 합니다.** 버전 24를 담은 저장이나 단계 파일은 거절되므로 (`src/stats/save.rs:226`) 그 커밋된 픽스처는 M3 합류 때 다시 기록할 때까지 실패합니다 | 유지합니다. 게이트는 임시 기록 비교입니다 |
| C14 | S5: `M1 = M0 −` 은행이 자기 몫으로 가진 동전 | 보유 동전은 액면으로 계정의 **자리**에서 세고 (`regional.rs:91-93`), 발행 동전은 **통화**별로 셉니다. 상인의 자리는 해외에 있는 동안에도 본거지입니다 (`src/stats/account.rs:108-114`). 그래서 동전은 늘 자기를 발행한 대륙에 자리하고, 대륙과 세계에서는 `held = issued`입니다 (`src/stats/journal_tests.rs:26-38`, `tests/common/mod.rs:116-125`). 보유 합계에는 화폐가 아닌 음수 잔액(빚)도 있습니다 | M1과 M2는 계정의 자리에서 액면으로 센 잔액의 합이고, M0는 통화별 그대로입니다 (리드 2026-12-23). 대륙과 세계에서 `M0 − M1 = bank_own + overdrawn`을 단언합니다. 대륙보다 아래에는 M0가 없습니다. 아래 주석을 보십시오 (작업 4, 12) |
| C15 | S1: 생산자 산출에 위탁 재화가 들어감 | `ConsignedOutput`은 이미 `FacilityOutput`에 있는 수량을 되풀이합니다 (B1) | 비교용 |
| C16 | S3: 재화 레인으로 지출 기준 GDP | 레인은 분류별 금액만 있습니다. 최종 사용 수량, 판매 재화의 원가, 국가·지역별 재고, 가정 잉여 중 먹은 것과 상한 것의 구분이 없습니다 (B3, B4) | 여기서 만들지 않습니다. 뒤의 별도 패키지입니다 [User 12-23] |
| C17 | S1이 모든 업종을 덮음 | 매매, 중개, 보관, 보험에는 산출 행이 없습니다. 상인이 낸 운임은 사용자 행이 없는 운송 산출입니다 | 지금은 받아들입니다 (리드 2026-12-22). 경계 표 아래 주석에 적었습니다 |
| C18 | S4: 소득이 기록된 계열로 맞음 | 임금과 배당은 기록됩니다. **유보 이익은 기록되지 않습니다**. 제출된 재무제표에는 잔액, 종류별 기장, 현금 흐름이 있고 이익 줄이 없습니다 (`src/stats/disclosure.rs:58-86`). 순자산은 재평가, 대출, 자본금으로도 움직입니다 | 맞추는 줄 하나 "유보 이익과 유통 마진"을 둡니다. DEC-142와 사용자 워크북에는 두 줄입니다. 보고할 뿐, 한계를 두지도 항등식으로 테스트하지도 않습니다. 리드가 받아들였습니다 |

**C14 주석: M0와 M1.** 둘은 세는 규칙이 다릅니다. M0는 발행 주체의 기록에서 통화별로, M1과 M2는 계정의 자리에서 액면으로 셉니다. 계정별 동전 기록은 더하지 않습니다. 둘이 같은 동전을 세는 범위는 두 가지뿐입니다. **각 대륙**과 **세계**입니다 (세계는 매주 같은 대륙 환율로 환산합니다). 그곳에서는 `M0 ≥ M1`의 정확한 꼴을 확인합니다: `M0 − M1 = bank_own + overdrawn`, 그리고 `bank_own ≥ 0 ≥ overdrawn`. 단순한 `M0 ≥ M1`은 빚이 은행 자체 동전보다 크지 않은 동안 성립하며, 따로 단언하지 않습니다. **국가와 지역**에는 M0가 없으므로 M0와 견주어 단언하는 것이 없습니다. 이 행의 이전 판은 해외의 상인 때문에 대륙별 합이 맞지 않는다고 했으나 틀렸습니다. 그것은 현금을 주인이 서 있는 곳에 두는 `MoneyTotals::recompute`에만 해당합니다.

설계대로임을 확인한 것: `QUARTER_HISTORY` 4와 `YEAR_HISTORY` 10 (`src/stats/aggregate.rs:12-13`), 생산 분류 18개 (`production_accounts.rs:15-41`), (판매처, 재화·등급)별 호가 합과 체결 수요 (`src/stats/prices.rs:14-28`), 기준 10000의 라스파이레스 지수 (`src/stats/price_index.rs:97-128`), 범위별 보유 동전·인구·고용 인·분기 (`regional.rs:13-24`), 화폐 지수와 환율 (`src/economy/currency.rs:119-139`), 금융 기록 20개 (`fes-data/src/config/defaults.rs:351`), 시장 셀의 가격과 직전 가격 (`src/economy/markets.rs:54-55`), 주가 = 기본가치 × 프리미엄 (`src/agents/asset_prices.rs:227-243`), 통계청 시차 (`src/stats/office.rs:28-53`, `statistics.publish_lag_weeks`, 기본 2). `log2`와 `sqrt`는 5절이 적은 대로 `src/economy/pricing/demand.rs:250,349`에 비공개로 있습니다.

---

## GDP의 경계

작업 9부터 모든 작업이 이 절을 기준으로 합니다. 생산 분류와 분개 종류마다 어느 쪽에, 어떤 가격으로 들어가는지 적습니다. "기장된 시장 가격"은 기장하는 순간의 시장 셀 가격입니다. 사치세는 그 안에 있고 생산물 보조금은 없습니다.

### 생산 분류 (`ProductionClass`, 18개)

| 분류 | 엔진이 기장하는 것과 가격 | 생산 | 소득 | 지출 (만들게 되면) |
|---|---|---|---|---|
| `FacilityOutput` | 시장에 넘긴 수량, 넘길 때의 표시 가격 (`output.rs:592-600`). 남겨 둔 종자와, 플레이어 시설이나 시장 없는 시설의 산출 전체, 생산 때의 가격 (`output.rs:552-563`). 국왕이 가져간 금속, 지급한 동전 (`output.rs:225-231`). 창고에 넣은 수량은 넘길 때까지 산출이 아닙니다 | **+ 시장 산출** | 마진과 아래 줄들 안 | 판매 또는 재고 |
| `HomeOutput` | 집에서 기른 수량, 그 주의 시장 가격 (`src/economy/pricing/mod.rs:388-400`) | **+ 자가 산출**, 한 번 | **+ 자가 소득**, 같은 숫자 | 먹은 부분. 상하거나 팔린 부분과 구분할 수 있게 된 뒤 |
| `TransportOutput` | 시설 납품의 운반비, 그리고 운송 계약으로 발생한 운임. 누가 내든 같습니다 (`carriage.rs:31-43`) | **+ 시장 산출** | 마진 안 | 가계는 가격의 일부로만 삽니다 |
| `PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid` | 사용한 투입과 보조재, 전체 가격 (보조재의 국가 부담분은 `AidSubsidy`) | **− 중간투입** | - | - |
| `FacilityHaul` | 옆에 있는 `TransportOutput` 행과 같은 운반비 (`production_accounts.rs:129-131`) | **− 중간투입** | - | - |
| `TransportIntermediate` | 운송업자가 계약 아래에서 내는 통행 요금, 유지비, 호위, 보관, 보험료, 환전 수수료 (`carriage.rs:54-59`) | **빼지 않음**: 이 서비스의 판매자에게 산출 행이 없고 `Upkeep`은 임금입니다. 엔진의 생산자 합계도 빼지 않습니다 (`office_tests.rs:150-156`) | `Upkeep`은 임금에 있음 | - |
| `ProductSubsidy`, `AidSubsidy` | 국가가 더 주는 동전 (`output.rs:619-638`) | 참고 | 참고 | 참고 |
| `ConsignedOutput` | `FacilityOutput`과 같은 수량, 수탁 호가 (B1) | 비교용 | - | - |
| `FacilityListOutput`, `TransportPaid`, `StoredDeliveryQuote`, `DeliveredOffer`, `DeliveryFloatCoins`, `DeliveryBillFace` | 표시 가격이나 현금만의 레인 (`production_accounts.rs:1-2`) | 비교용 | - | - |

### 분개 종류 (`TransferKind`)

**연결된 외국 흐름은 모든 경계 줄에서 지급자 쪽 기록으로 한 번만 셉니다** (리드 2026-12-23). 통화 경계를 넘는 지급은 같은 종류의 기록 둘, 곧 지급자에서 `InternationalReserve`로, `InternationalReserve`에서 수취자로 남고 `Journal::foreign_flows()`에서 이어집니다. 흐름의 `received` 목록에 있는 기록은 이 표의 모든 행에서 뺍니다. 금액은 지급자가 낸 만큼이고 지급자의 동전이며, 자리도 지급자의 자리입니다.

**임금과 배당의 행은 부문이 아니라 계정으로 정합니다.** 임금은 지급자를 봅니다. 국영 기업(`Account::Group`)과 국가 준비금은 모두 S13 부문이지만 (`src/stats/account.rs:85,102`), 준비금이 주는 임금만 정부 산출입니다. 시설은 국영 기업의 것이라도 늘 S11입니다 (`account.rs:90`).

| 종류 | 지급자 | 생산 | 소득 | 지출 (만들게 되면) |
|---|---|---|---|---|
| `Wage`, `WeeklyWage`, `Upkeep`, `SurplusLevy` (통계청의 임금 종류) | `Account::BankReserve` | **+ 정부 산출, 비용 기준** | **+ 공공 임금**, 같은 숫자. 참고 줄이 출처별로 나눔 (아래 주석) | 정부 소비 |
| 같은 넷 | 회사 계정 (S11, S12, S15, 또는 준비금이 아닌 S13) | 다시 넣지 않음: 부가가치 안에 있음 | **+ 임금**, 현금 기준: 못 준 임금은 지급할 때 들어감 | - |
| 같은 넷 | `Account::Noble`, `Account::Player` (S14: `src/agents/nobles.rs:313-328`, `src/agents/roads.rs:138-153`) | 없음: 산출 행이 없음 | 참고, "가사 서비스 임금" (리드 2026-12-22) | - |
| `Construction` | 모두 | **+ 자가 자본 형성, 비용 기준** (엔진이 종자와 시작 현금을 뺀 뒤 지급한 동전) | **+ 건설 임금**, 같은 숫자 | 투자 |
| `Dividend` | `Households`가 아닌 모두. 받는 쪽이 `Households`, `Player`, `Noble`, `BankReserve`, `BankVault`, `NationalCustody` (뒤의 둘은 플레이어의 예금을 맡습니다), 또는 연결되지 않은 기록의 `InternationalReserve` (국가가 없는 노드에서 국가를 대신하는 계정, `src/agents/money_ledger.rs:71-78`) | - | **+ 배당** | - |
| `Dividend` | `Households`가 아닌 모두. 받는 쪽이 그 밖의 계정: 국영 기업을 포함한 모든 `Group`과 `BankFund` (`src/agents/ventures.rs:72-81`) | - | 참고, "회사 배당": 받은 쪽이 다시 배당하면 같은 이익을 두 번 세게 됩니다 | - |
| `Dividend` | `Households`. 받는 쪽은 누구든: 집단이 없는 시설의 외부 주주 몫을 가계가 건넵니다 (`src/agents/production/upkeep.rs:262-320`) | - | 참고, "넘겨준 배당": 가계가 받을 때 이미 최종으로 셌습니다 (리드 2026-12-23) | - |
| `Purchase`, `MetalPurchase` | 모두 | 다시 넣지 않음: 산출은 만들 때 셈 | - | 구매자 부문별 최종 사용 |
| `Subsidy`, `ShipperToll`, `RoadToll`(신규, 작업 8b), `CompanyTax`, `CompanyTaxRefund` | 모두 | 참고 | 참고 | - |
| `Tax` | 가계, 상인, 그 밖 | 참고, **지급 계정별 세 줄**. 작업 8b 뒤에는 상인의 `Tax`가 퇴직금세뿐입니다. 플레이어가 여행 때 내는 통행세는 `Tax`로 남아 (`src/commands/travel.rs:411-417`) "그 밖"에 들어갑니다 | 참고 | - |
| `Rent`, `Interest`, `Fee`, `RouteFee`, `EscortFee`, `StorageFee`, `MarketCommission`, `FxFee`, `AgencyCommission`, `AgencyPenalty`, `Premium`, `Claim`, `LobbyFee`, `CarriageFreight`, `CarriageDamages`, `DelayPenalty`, `StorageReimbursement`, `MiningRight`, `CompanyTaxDistribution` | 모두 | **없음**: 이 서비스에는 산출 행이 없음 (C17) | 맞추는 줄 안 | - |
| `ShareIssue`, `BondIssue`, `BondRedeem`, `Loan`, `Repay`, `Deposit`, `Withdraw`, `Transfer`, `InternalFunding`, `Seeding`, `Mint`, `WriteOff`, `Seizure`, `CollateralSeizure`, `StolenCash` | 모두 | 없음 (금융) | 없음 | 없음 |

따라서 모든 범위와 기간에서 다음과 같습니다.

- `생산 기준 GDP = 시장 산출 + 자가 산출 + 정부 산출 + 건설 − 중간투입`.
- `소득 기준 GDP = 임금 + 공공 임금 + 건설 임금 + 자가 소득 + 배당 + 유보 이익과 유통 마진`. 공공 임금, 건설 임금, 자가 소득은 만드는 방법상 생산 쪽 줄과 같습니다. 마지막 줄이 맞추는 줄입니다. 임금에도 최종 배당에도 닿지 않은 시장 부가가치(유보 이익, 임대료, 이자, 세금, 수수료)입니다. 음수일 수 있습니다. 상인의 임금은 임금에 있는데 매매에는 산출 행이 없기 때문입니다.
- **두 쪽이 같다는 것이 증명하는 것.** 생산과 소득은 나머지인 맞추는 줄을 통해 같아집니다. 그래서 두 값이 같다는 테스트는 기장이 합쳐진다는 것만 증명하며, 어느 쪽이 옳다는 것을 증명하지 않습니다. 무게를 지는 테스트는 기록된 줄(임금, 배당, 건설) 하나하나가 분기 집계와 맞는지(작업 9b), 그리고 생산자 줄이 엔진 자신의 생산자 합계와 맞는지(작업 10)입니다.
- **주석: 지금 받아들인 경계 (리드 2026-12-22).** 매매, 중개, 보관, 보험에는 산출 행이 없으므로 그 부가가치는 생산에 없습니다. 상인이 낸 운임은 엔진 자신의 생산자 합계처럼 운송 산출에 남습니다 (`office_tests.rs:150-156`). 그래서 GDP는 매매 마진만큼 낮고 그 운임만큼 높습니다. 귀족과 플레이어가 주는 임금은 참고 줄이며 GDP의 어느 쪽에도 들어가지 않습니다.
- **주석: 준비금이 주는 임금의 내용.** 준비금이 기장하는 `Wage`의 출처는 넷입니다. 초과분의 한 몫을 모든 가계에, 둘째 몫을 마을에 주고 (`src/agents/state_spending.rs:39-48,54-63`), 국채 발행 대금을 마을에 넘기고 (`src/agents/credit_system.rs:530-538`, `src/commands/bonds.rs:155-163`), 도로 유지비를 냅니다 (`src/agents/roads.rs:130-136`). **모두 정부 산출입니다 [User 12-23].** 지갑이 가계에 주는 임금은 재원이 무엇이든 모두 셉니다. 채권 자체는 GDP 밖의 금융 거래이며, 채권으로 재원을 마련했다고 해서 임금이 산출인지가 바뀌지 않습니다. 그래서 채권 대금으로 준 임금은 그 금액만큼 GDP의 두 쪽을 함께 올립니다. 참고 줄 `wages_from_excess`, `wages_to_towns`, `wages_from_bonds`, `wages_for_roads`가 정부 산출 가운데 채권 발행을 비롯한 각 출처가 낸 몫을 보여 줍니다. 경계는 이 참고 줄에 기대지 않습니다.

---

## 파일 지도

| 파일 | 변경 | 작업 |
|---|---|---|
| `fes-data/src/config/{fields,defaults,statistics}.rs` | 기억 계수 키 3개 | 1 |
| `src/stats/series.rs` (신규), `src/stats/series/period.rs` (신규) | `StatsSeries`, `PeriodSeries` | 1 |
| `src/stats/save.rs`, `src/stats/save/series.rs` (신규), `src/stats/mod.rs`, `src/world/mod.rs` | 버전 25, 직렬화, 필드, `pub fn stats_series` | 1 |
| `src/stats/series/shares.rs` (신규) | H2 | 2 |
| `src/stats/series/labour.rs` (신규) | H4 읽기 함수 | 3 |
| `src/stats/regional.rs`, `src/stats/regional_tests.rs`, `src/stats/account.rs`, `src/agents/finance_system.rs` | 통화 지표 | 4 |
| `src/stats/series/idle.rs` (신규), `src/agents/production/{mod.rs,job.rs,job/survey.rs}` | H5 | 5 |
| `src/stats/aggregate.rs`, `src/stats/aggregate/{merchant_ownership,reconciliation}.rs`, `src/stats/journal.rs`, `src/stats/save.rs`, `src/stats/save/validation.rs`, `src/stats/series/inputs.rs` (신규) | 집계 안의 H8, H7 읽기 함수 | 6 |
| `src/stats/series/{moments,price_moments,demand_moments}.rs` (신규), `src/stats/journal.rs`, `src/stats/aggregate/relocation.rs` | H1, H6, Q32 갱신, 기록된 노드 | 7 |
| `src/stats/series/rates.rs` (신규), `src/agents/credit_system.rs` | H3 | 8 |
| `src/stats/journal.rs`, `src/stats/save.rs`, `src/stats/cash_tables.rs`, `src/stats/aggregate/reconciliation.rs`, `src/agents/merchants/{job_trip,flow_requests}.rs`, `src/agents/intermediation/arrears.rs` | 종류 `RoadToll` | 8b |
| `src/stats/macro_accounts.rs` (신규), `src/stats/macro_accounts/lines.rs` (신규) | 경계의 역할과 줄 | 9 |
| `src/stats/macro_accounts/record.rs` (신규), `src/stats/aggregate.rs`. 공공 임금의 표시: `src/agents/{state_spending,credit_system,roads}.rs`, `src/commands/bonds.rs`, `src/preview.rs` | 주간 경계 기록 | 9b |
| `src/stats/macro_accounts/{gdp,real,money}.rs` (신규) | 생산, 소득, 실질 GDP, 화폐 | 10~12, 14 |
| `src/stats/office.rs`, `src/views/statistics.rs` (신규), `src/views.rs` | 저장소, 읽기 함수, 표, 뷰 | 13 |
| `src/stats/series/okun.rs` (신규) | H9 | 14 |
| `src/stats/series_tests.rs`, `src/stats/macro_accounts_tests.rs` (신규), `tests/stats_series.rs` (신규), `tests/main.rs` | 테스트 | 전체 |
| `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/systems/SYS_BANKING.md` | 섹션 버전, 표 | 16 |

## 순서와 `claude/fxmath` 의존

`origin/claude/fxmath`는 원격에 있고 아직 기준에 합류하지 않았습니다 (`4d3f2801`에서 읽음). `Fx::ln(self) -> Fx`, `Fx::powi(self, n: i32) -> Fx`, `fes_core::fxmath::ew_update(mean: Fx, var: Fx, x: Fx, lambda: Fx) -> (Fx, Fx)`가 있습니다. `ew_update`는 설계의 F2처럼 **새** 평균에서 잰 편차를 쓰며, 작업 7과 14의 식도 이를 더 촘촘한 눈금으로 따릅니다 (작업 7). 빌더는 합류할 때 그 브랜치에 있는 이름을 따르고 (리드 2026-12-22), 다르면 보고서에 적습니다.

작업은 자기보다 위에 있는 작업의 타입만 씁니다.

| 작업 | 필요한 것 | `fxmath` 전에 시작 가능 |
|---|---|---|
| 1 묶음, 저장 단계, 설정 | - | 예 |
| 2 H2 주가 이력 | 1 | 예 |
| 3 H4 임금률 | - | 예 |
| 4 통화 지표 | - | 예 |
| 5 H5 유휴 기록 | 1 | 예 |
| 6 H8 판매자별 수량, H7 투입 행렬 | - | 예 |
| 7 H1과 H6 적률 | 1, 6, **`fxmath`** | 아니오 |
| 8 H3 적용 이율과 가산금리 | 1, 2 (`Ring`) | 예 |
| 8b 통행료의 자체 종류 | 1 (저장 단계) | 예 |
| 9 경계의 역할과 줄 | 8b | 예 |
| 9b 주간 경계 기록 | 1, 9 | 예 |
| 10 생산과 소득 | 9b | 예 |
| 11 실질 GDP와 디플레이터 | 10 | 예 |
| 12 화폐, 유통속도, 실질 이율 | 4, 8, 10, 11 | 예 |
| 13 저장소, 읽기 함수, 표, 뷰 | 10, 11, 12 | 예 |
| 14 수량 방정식 점검과 H9 | 7, 13, **`fxmath`** | 아니오 |
| 16 게이트와 문서 | 전체 | 마지막 |

작업 1~6과 8~13은 `fxmath`가 들어오기 전에 만들 수 있습니다. 작업 7과 9b가 함께 쓰는 "기록된 노드"는 둘 가운데 먼저 만드는 쪽이 옮깁니다. 작업 15는 없습니다. C1이 합류했으므로 가산금리는 작업 8에 있습니다.

## 턴 안에서 일어나는 자리

H5를 빼면 모두 `stats::finish_turn`(`src/stats/aggregate.rs:1086`, `src/pipeline.rs:327`에서 호출, 마지막 이벤트 처리 뒤이고 시계가 가기 전) 안에서 일어납니다. `finish_turn`은 분기 말이 아닌 턴에는 일찍 끝납니다 (`aggregate.rs:1093-1098`). 분기 일은 모두 그 뒤 구간에 있고, 이 패키지에는 따로 턴이 필요한 일이 없습니다.

| 때 | 내용 | 자리 |
|---|---|---|
| 생산 단계, 매주 | 시설별 H5 결과 | `production/job.rs`, `job/survey.rs`, `close_production`에서 합산 (`production/mod.rs:489`) |
| 매주, `finish_week_evidence` (`aggregate.rs:1002-1027`) | 단계가 도래한 셀의 H1, H6 주간 수량, 통화 지표, 경계 기록 | `prices.observe_week` 뒤, `regional.finish_week` 안, `record_carriage_week` 옆 |
| 분기 말, 집계 안 | 판매자 집단별 H8 수량과 금액 | `Fold::add_goods` (`aggregate.rs:553`) |
| 분기 말, `stats_history.push` 뒤 (`aggregate.rs:1113`) | H2와 H3의 점, H6 분기 적률, 2년 차 마감에는 기준 가격. 이어서 **그 분기의 거시 수치, 4분기 뒤에는 그해의 거시 수치**. 연 마감에 H9 | 함수 하나, `macro_accounts::close_period` |

턴 `E`에 마감한 기간은 턴 `E + 1 + lag`부터 읽을 수 있습니다 (`Period::published`, `office.rs:28-53`). 수치는 `E`에 저장되고, `macro_accounts::published`는 시차가 지나기 전에는 아무것도 주지 않습니다. 따라서 수치 안의 발표 인플레이션과 대출 이율은 그 기간을 마감할 때의 값입니다.

## 메모리

| 계열 | 셀당 | 셀 |
|---|---|---|
| H1 | 17바이트: `mean`과 `var`(`i64`의 Q32, 8 + 8)와 `weeks`(`u8`), 나란한 `Vec` 셋 | 시장 셀마다 하나, 모든 재화입니다. 전체 규모 상한: 노드 1,580 × 재화 99 × 등급 4 = 625,680셀 = 10.6 MB. 빌더가 작업 7에서 실제 개수를 기록합니다 |
| H6 | 50바이트: `i64` 6개와 `u8` 횟수 2개. 맵에서 약 40바이트가 더 듭니다 | 판매가 있었던 (범위, 기본 재화)마다 하나 |
| H9 | 57바이트: `i64` 7개와 `u8` 1개 | 범위마다 하나 |

셋 모두 시간이 지나도 늘지 않습니다. H2와 H3은 `i64` 20개의 고리입니다 (상장 종목이나 발행자당 160바이트). H5, H8, 통화 지표, 경계 기록, 거시 수치는 4분기 + 10년 규칙을 따릅니다.

## 턴당 예상 비용

사용자 승인 없이는 벤치를 돌리지 않습니다 (규칙 16). 새 구간마다 프로브 이름을 붙여, 계측 실행 한 번으로 볼 수 있게 합니다.

| 구간 | 일 | 턴 | 위험 |
|---|---|---|---|
| H1 | 도래한 셀마다 `ln` 한 번과 평균·분산 갱신 한 번 | 매주 | 낮음: 시장 셀을 한 번 순회하며 도래한 단계만 봅니다. 이름 `stats/series/prices` |
| H5 | 작업 안에서 시설당 열 셋, 끝난 뒤 시설당 맵 덧셈 한 번 | 매주 | 낮음 |
| 통화 지표 | `regional.finish_week`가 이미 도는 잔액 순회에 합계 4개 추가, 은행별 정기예금과 펀드 가치 | 매주 | **펀드 가치**: 각 펀드의 보유 자산에 값을 매깁니다. 이름 `stats/series/money`. 전체 규모에서 5 ms를 넘으면 보고합니다. 대안(분기 말 펀드 가치)은 리드의 승인이 필요합니다 |
| 경계 기록 | 그 주의 분개 기록을 한 번 순회. `record_carriage_week`가 이미 하는 순회와 같습니다 (`carriage.rs:45-50`) | 매주 | 낮음~중간: 전체 규모에서 주당 기록 수를 이 계획은 모릅니다. 이름 `stats/series/boundary` |
| H6 주간 | 그 주의 재화 기록을 한 번 순회. 판매자의 범위는 노드와 노드 표에서 얻음 | 매주 | **중간**, 같은 이유로 기록 수를 모릅니다. 이름 `stats/series/demand` |
| H8 | 이미 기록을 방문하는 집계 안에서 재화 기록당 맵 덧셈 한 번 | 분기 마감 | **중간**: 맵이 클 수 있습니다 (범위 × 재화 × 집단). 이름 `quarter_close/seller_units` |
| H2, H3 | 상장 종목당 주가 하나, 발행자당 이율 하나 | 분기 마감 | 낮음~중간: `share_price`가 시설별 수익을 읽습니다. 이름 `stats/series/shares` |
| 거시 수치 | 범위별로 그 기간의 생산 행, 경계 행, 지역 합계를 더함 | 분기 마감 | **중간**: 이제 가장 느린 턴에 있습니다 (S9 때문에 다른 바른 자리가 없습니다). 이미 메모리에 있는 행을 한 번 순회하는 일입니다. 이름 `quarter_close/macro` |
| 저장 크기 | H1 최대 10.6 MB, H8은 맵 크기만큼 | - | 작업 16에서 보고 |
| 되돌리기 | 고용 시작점을 **되돌릴** 때마다 살아 있는 섹션을 쓰고 다시 읽으며, 이제 계열도 들어갑니다. H1은 한 방향에 최대 10.6 MB입니다. 시작점을 만들 때는 분개장만 복사합니다 | 분기를 열 때, 시도를 되돌리는 경우에만 | **중간**: 프로브 이름 `open_quarter/checkpoint_restore`가 이미 있습니다. 전체 규모에서 5 ms 넘게 늘면 보고합니다. 계열을 제자리에 두는 방법은 리드의 승인이 필요합니다. 테스트 빌드는 시작점을 만들 때마다 쓰기도 합니다 |

---

### 작업 1: 묶음, 저장 단계, 설정

**파일:** 신규 `src/stats/series.rs`, `src/stats/series/period.rs`, `src/stats/save/series.rs`, `src/stats/series_tests.rs`, `tests/stats_series.rs`. 수정 `src/stats/mod.rs`(`pub mod series;`), `src/stats/save.rs`, `src/world/mod.rs`, `tests/main.rs`, `src/stats/save/rollback.rs`(테스트), `fes-data/src/config/{fields,defaults,statistics}.rs`.

**인터페이스 (제공):**

```rust
// src/stats/series/period.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeriodRows<K: Ord + Copy, V: Copy + Default> {
    pub year: i32, pub quarter: u8, pub weeks: u32, pub rows: BTreeMap<K, V>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeriodSeries<K: Ord + Copy, V: Copy + Default> {
    pub current: PeriodRows<K, V>,
    pub quarters: VecDeque<PeriodRows<K, V>>,   // at most QUARTER_HISTORY
    pub yearly: VecDeque<PeriodRows<K, V>>,     // at most YEAR_HISTORY
}
impl<K: Ord + Copy, V: Copy + Default> PeriodSeries<K, V> {
    pub(crate) fn finish_week(&mut self, clock: &SimClock, add: fn(&mut V, V));
    pub fn period(&self, year: i32, quarter: u8) -> Option<&PeriodRows<K, V>>; // quarter 0 = the year
    pub(crate) fn valid(&self) -> bool; // ordered keys, lengths, weeks, as `aggregate::valid_history`
}

// src/stats/series.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatsSeries { /* one field per later task; empty here */ }
impl StatsSeries { pub(crate) fn valid_for(&self, world: &WorldState) -> bool; }

// src/world/mod.rs, beside `production_evidence()` (line 394)
pub fn stats_series(&self) -> &crate::stats::series::StatsSeries;
```

`PeriodSeries::finish_week`는 `ProductionEvidence::finish_week`(`production_accounts.rs:296-322`)의 본문을 제네릭으로 만든 것이며 `aggregate::add_totals`와 `push_year`를 씁니다. `WorldState`는 `production_evidence` 옆에 `pub(crate) stats_series: StatsSeries`를 받습니다. 섹션은 `stats_series`를 `metal_years` 뒤 맨 끝에 씁니다 (`save.rs:160`). `SectionTail`이 읽고 `validate_evidence`가 `valid_for`를 확인합니다. **되돌리기:** 계열은 `StatsRollback`이 되돌릴 때 쓰고 다시 읽는 살아 있는 섹션에 들어가고 (`rollback.rs:69-108`), 그 복사본에는 없습니다. 구간이 분개장 밖을 바꾸지 않는다는 규칙은 계열에도 지켜집니다. 그 구간은 분기를 여는 동안 돌며, 그 안에서 계열이나 작업 9b의 표시를 쓰는 코드는 없습니다.

설정 **[Draft]**: 세 값은 밸런싱 단계에서 정할 설정 키입니다 (리드 2026-12-22). `fes-data/src/config/statistics.rs`에서 읽고, 그 파일의 다른 키처럼 `omit_defaults`에 넣습니다. 기본값인 키는 `effective`에 없으므로 설정 해시와 `fixtures/data/*.json`은 움직이지 않습니다. 어느 `config.csv`에도 적지 않고, `parity.rs`에는 `statistics` 필드가 없으므로 넣지 않습니다.

| 키 | 기본값 | 필드 | 뜻 |
|---|---|---|---|
| `statistics.memory_week_permille` | 948 | `statistics_memory_week: Fx` | 주당 `λ` (반감기 13주): H1, H6 주간 |
| `statistics.memory_quarter_permille` | 841 | `statistics_memory_quarter: Fx` | 분기당 `λ` (반감기 4분기): H6 분기 |
| `statistics.memory_year_permille` | 794 | `statistics_memory_year: Fx` | 연당 `λ` (반감기 3년): H9, 추세 |

각 키는 1..=999 밖이면 거절합니다.

- [ ] **0단계: 기준 기록.** 공통 제약의 임시 기록을 만듭니다. 같은 작업 트리에서 테스트와 `fes-golden check --fixtures fixtures`(그대로, 그리고 `--steps`로)를 한 번 돌리고, 실패한 것의 이름을 보고서에 적습니다.
- [ ] **1단계: 실패하는 테스트.** (U) `src/stats/save.rs`에서 `pre_metal_year_sections_are_refused`의 버전 목록에 24를 넣고 이름을 `sections_before_the_series_are_refused`로 바꿉니다. `assert_refused(world, 24, &saved.bytes)`를 확인합니다. (U) `series_tests.rs`에 `a_year_is_the_sum_of_its_four_quarters`(`finish_week` 52번, 매주 한 행 추가: `yearly[0].rows[k] == Σ quarters[i].rows[k]`, `yearly[0].weeks == 52`, `quarters.len() == 4`), `the_rings_keep_four_quarters_and_ten_years`(11년치 주: 길이 4와 10), `a_memory_key_outside_1_to_999_is_refused`(0과 1000은 각각 설정 오류), `a_memory_key_at_its_default_does_not_move_the_config_hash`(키를 기본값으로 적으면 적지 않은 파일과 해시가 같고, 500으로 적으면 다름)를 씁니다. (U) `src/stats/save/rollback.rs`에 `rollback_leaves_the_series_as_they_are`: 손으로 만든 행이 있는 계열에서 시작점을 만들고, 분개장을 비우고, 되돌림: `stats_series`가 필드마다 같고 저장한 섹션도 같습니다. 필드를 넣는 작업은 여기에 그 필드의 행을 넣습니다.
- [ ] **2단계:** `cargo nextest run -p fes-sim series sections_before`를 실행합니다. 기대: 컴파일 실패.
- [ ] **3단계:** 타입을 구현하고, `STATS_VERSION`을 25로 올리고 주석 "The statistics series after the metal years."를 답니다. 필드, 접근 함수, 직렬화, 설정 키를 넣습니다. 24를 고정한 테스트를 25로 옮깁니다: `tests/old_save.rs:111`, `src/stats/aggregate/merchant_ownership.rs:198,205,241`, `src/stats/production_accounts_tests.rs:196`, `src/stats/save/journal_archive.rs:524,543,563,604,626`.
- [ ] **4단계:** (I) `tests/stats_series.rs`에 `the_section_is_the_same_after_save_and_load`(프리 월드, 시드 1, 30턴. `Simulation::save` → 불러오기 → `save`의 바이트가 같음)와 `two_runs_of_one_seed_give_one_section`(시드 1로 두 번 만들어 각각 30턴. `fes_save::read_save`로 읽은 `stats.history` 섹션이 바이트 단위로 같음)을 씁니다. 두 테스트는 이후 모든 작업에서 유지하고 계속 통과해야 합니다. 필드를 넣는 작업은 이 테스트가 그 필드도 덮게 합니다.
- [ ] **5단계:** 테스트 파일들과 임시 기록 비교를 실행합니다. 기대: 통과, 모든 해시가 같음. 버전 25 때문에만 실패하는 픽스처를 적습니다. 커밋합니다.

### 작업 2: H2, 주가와 대륙 지수

**파일:** 신규 `src/stats/series/shares.rs`. 수정 `src/stats/series.rs`, `src/stats/aggregate.rs`(분기 구간), `src/stats/save/series.rs`, `src/views/stock_market.rs`.

**인터페이스 (제공):**

```rust
pub const RING: usize = 20;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ring { pub first_quarter: i32, pub values: VecDeque<i64> } // quarter index = (year-1)*4 + quarter-1
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShareHistory {
    pub price: BTreeMap<i32, Ring>,   // by facility: coins per share at the quarter end
    pub shares: BTreeMap<i32, i64>,   // shares outstanding at the last quarter end
    pub index: Vec<Ring>,             // by continent, base 10000 at its first point
}
impl ShareHistory { pub(crate) fn close_quarter(&mut self, ctx: &SimContext); }
```

상장 종목은 `views::stock_market::exchange_of`가 나열하는 것(`src/views/stock_market.rs:46-53`)에서 플레이어의 거래 장소 확인을 뺀 것입니다. 그 조건을 `pub(crate) fn is_listed(..)` 하나로 옮겨 두 곳에서 씁니다. 가격은 `asset_prices::share_price`입니다. 지수 **[Planner]**: 두 분기 말에 모두 있는 종목에 대해 `index_q = index_{q−1} × Σ p_q·n_{q−1} / Σ p_{q−1}·n_{q−1}`를 `i128`로 계산합니다. 합이 비면 그대로 둡니다. 상장이 끝난 종목은 고리를 잃습니다.

- [ ] **1단계: 실패하는 테스트** (U): `the_ring_keeps_twenty_quarters`, `the_index_does_not_move_when_a_listing_joins_or_leaves`(가격이 같은 두 마감 사이에 종목 하나 추가: 지수 같음), `the_index_follows_a_uniform_price_change`(모든 가격 두 배: 지수 두 배), `a_delisted_facility_has_no_ring`.
- [ ] **2단계:** 실행해 실패를 봅니다. **3단계:** 구현하고, `stats_history.push` 뒤(`aggregate.rs:1113`)에서 프로브 이름 `stats/series/shares`로 `close_quarter`를 부릅니다. **4단계:** 이 작업의 테스트와 작업 1의 두 테스트를 실행해 통과를 봅니다. 커밋합니다.

### 작업 3: H4, 임금률 (읽기 함수, 상태 없음)

**파일:** 신규 `src/stats/series/labour.rs`. 수정 `src/stats/office.rs`.

**인터페이스 (제공):**

```rust
pub struct WageRate { pub wage_bill: i128, pub employed_q16: i128 } // local coins; Q16 person-quarters
pub fn wage_rate(history: &StatsHistory, regional: &RegionalEvidence, scope: Scope, period: Period) -> Option<WageRate>;
impl WageRate { pub fn per_person_quarter(&self) -> Option<Fx>; } // None when employed is 0
// src/stats/office.rs
pub fn is_wage(kind: TransferKind) -> bool; // Wage, WeeklyWage, Upkeep, SurplusLevy
```

임금 종류는 `office.rs:254-257`의 것입니다. 그 match를 `is_wage`로 옮겨 두 곳에서 씁니다.

- [ ] **1단계: 실패하는 테스트** (U): `the_wage_bill_is_the_employment_tables_wage_line`(`journal_tests::fixture()`를 시차 0으로 2분기 진행한 뒤, 고용 표가 있는 모든 범위에서 `wage_rate(..).wage_bill`이 `office_table(.., Table::Employment)`의 현금 행 "관측 임금 지급액"과 같음), `no_rate_without_employment`(`employed_q16 == 0`인 범위: `per_person_quarter()`가 `None`). **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 4: 범위별 통화 지표 (C8, C14)

**파일:** 수정 `src/stats/regional.rs`, `src/stats/regional_tests.rs`, `src/stats/account.rs`, `src/stats/save.rs`의 `RegionalTotals` 직렬화, `src/agents/finance_system.rs`.

**인터페이스 (제공):** `RegionalTotals`의 새 필드입니다. 각각 `held_*`처럼 Q16의 주간 합과 기말 값입니다.

```rust
pub outside_sum_q16: i128,   pub outside_close_q16: i128,   // positive balances of accounts that are no bank's
pub demand_sum_q16: i128,    pub demand_close_q16: i128,    // NationalCustody + BankVault + PostalTransit
pub bank_own_sum_q16: i128,  pub bank_own_close_q16: i128,  // a bank's own coins
pub overdrawn_sum_q16: i128, pub overdrawn_close_q16: i128, // negative balances, <= 0
pub term_sum_q16: i128,      pub term_close_q16: i128,      // what time depositors are owed
pub fund_sum_q16: i128,      pub fund_close_q16: i128,      // fund units at value
impl RegionalTotals {
    pub fn m1_mean_q16(&self, weeks: u32) -> i128; // (outside_sum + demand_sum) / weeks
    pub fn m2_mean_q16(&self, weeks: u32) -> i128; // m1 + (term_sum + fund_sum) / weeks
}

// src/stats/account.rs
pub enum MoneyClass { Outside, Demand, BankOwn } // BankOwn: BankReserve, InternationalReserve, BankGuarantee, BankTerm, BankFund, a bank group's cash
impl Account { pub(crate) fn money_class(self, groups: &GroupTable) -> MoneyClass; }
```

`MoneyTotals::recompute`(`finance_system.rs:86-121`)는 같은 은행 계정 목록을 안에 직접 적어 두었습니다. 둘이 어긋나지 않도록 분류를 `money_class`에서 얻게 합니다. 돈을 두는 **자리**는 그 함수의 방식 그대로입니다 (S2). 그래서 이 기록과 비교하지 않습니다. 모든 잔액은 `held`처럼 계정의 자리에서 액면으로 셉니다 (`regional.rs:91-93`). 0보다 작은 잔액은 `overdrawn`에 넣고 화폐로 보지 않습니다. **`overdrawn`은 `Account::balances`의 항목별입니다.** 계정 하나가 여러 항목을 낼 수 있고 (가계는 셋), `recompute`도 항목별로 거릅니다. 한 항목의 빚이 다른 항목의 동전을 가리지 않습니다. **`CompanyTaxHold`는 `Outside`이므로 M1에 들어갑니다 [Planner].** 회사가 미리 낸 세금으로, 환급되거나 여러 국가에 나뉘어 나갈 동전이고 (`src/agents/intermediation/tax/allotment.rs:212`), 어느 국가도 쓸 수 없으며, `recompute`도 이미 은행 밖 현금으로 셉니다. `BankReserve`는 국가가 쓸 수 있는 돈이며 M1이 아닙니다. 정기예금 잔액과 펀드 가치는 민간 은행별 `views::bank_figures`에서 얻어 은행이 자리한 노드에 넣습니다. 이 둘은 은행에 대한 청구권이며 `held`의 일부가 아닙니다.

`RegionalEvidence::valid_for`(`regional.rs:163`)는 새 필드를 확인합니다. `outside`, `demand`, `bank_own`, `term`, `fund`는 `held`와 같이 (합계는 `0..=max_stock_sum`, 마감 값은 `0..=합계`), `overdrawn`은 반대 부호로 (합계는 `-max_stock_sum..=0`, 마감 값은 `합계..=0`) 확인합니다.

- [ ] **1단계: 실패하는 테스트** (U) `regional_tests.rs`, `journal_tests::fixture()`를 26주 진행:
  - `the_four_classes_are_all_the_coins_held`: 매주, 모든 범위에서 `held_close == outside_close + demand_close + bank_own_close + overdrawn_close`. `held`는 기존 코드가, 네 분류는 새 코드가 더합니다.
  - `issued_coins_are_money_plus_bank_coins_plus_debts` (C14): 매주, 모든 대륙과 세계에서, 마감 값과 합계 모두 `issued == outside + demand + bank_own + overdrawn`입니다. `issued`는 발행 주체의 기록에서, 네 가지 분류는 계정에서 옵니다. 국가와 지역은 뺍니다. 그곳의 `issued`는 0입니다.
  - `a_scope_is_the_sum_of_its_children`: 새 필드마다 국가 = Σ 지역 + 국가 자체의 자리 (`BankReserve`와 `NationalCustody`는 국가 노드에 있습니다, `src/stats/account.rs:125`), 대륙 = Σ 국가 + 대륙 자체의 자리.
  - `overdrawn_is_never_positive_and_outside_never_negative`.
  - `a_debt_in_one_entry_does_not_hide_coins_in_another` (가계의 현금 −10과 계약 현금 4: `outside` 4, `overdrawn` −10).
  - `held_company_tax_is_money_and_the_reserve_is_not` (한 국가의 `CompanyTaxHold` 7과 `BankReserve` 5: `outside` 7, `bank_own` 5).
  - `a_save_with_an_overdrawn_account_loads`. `overdrawn` 합계가 양수이면 거절됩니다.
  - `m2_is_at_least_m1`.
  - `a_banks_own_cash_is_in_no_money` (동전 100개를 가계에서 은행 집단의 현금으로 옮김: 그 범위의 `m1_mean`이 줄고 `bank_own`이 같은 만큼 늘어남).
- [ ] **2~4단계:** 실패를 봅니다. `finish_week`의 기존 순회(`regional.rs:84-139`, 잔액은 91-93) 안에 이름 `stats/series/money`로 구현합니다. 작업 1의 두 테스트와 함께 통과를 봅니다. 커밋합니다.

### 작업 5: H5, 유휴 기록

**파일:** 신규 `src/stats/series/idle.rs`. 수정 `src/agents/production/job.rs`, `job/survey.rs`, `production/mod.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
#[repr(u8)]
pub enum Outcome { NoCapacity = 0, Ran = 1, MissingInput = 2, Unprofitable = 3, NoCash = 4, NoDemand = 5, Blocked = 6 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IdleTotals {
    pub capacity_weeks: i64, pub run_weeks: i64,
    pub idle_weeks: [i64; 5],                    // MissingInput .. Blocked
    pub capacity_units: i64, pub made_units: i64, // output units at capacity and made [Planner]
}
impl IdleTotals {
    pub fn utilisation_permille(&self) -> Option<i64>;   // run_weeks / capacity_weeks
    pub fn idle_permille(&self) -> Option<[i64; 5]>;     // of idle weeks; the last share takes the rounding
}
pub type IdleLog = PeriodSeries<(i32, i32), IdleTotals>; // (region, facility definition)
```

`ProductionJob`에 이 기록만의 열 셋을 넣습니다: `pub facility_outcome: &'a mut [u8]`, `pub idle_capacity: &'a mut [i64]`, `pub idle_made: &'a mut [i64]`. 모두 두 경로에서 적습니다. `idle_capacity[f]`는 `output_capacity(f)`(`job.rs:372`)이며 `Blocked`를 포함해 **모든** 끝나는 곳에서 읽습니다. **`facility_output_capacity`는 그대로 둡니다.** 차단된 시설은 그 주를 시작할 때의 0을 유지합니다 (`production/mod.rs:234`). 임금을 그 열로 계산하므로 (`upkeep.rs:131-136`) 바뀌면 안 됩니다. `idle_made[f]`는 `make_goods`에서 `sell_to_crown` 전에 구한 그 묶음의 `Σ out.units`입니다. 아래 순서로 확인하므로, 레벨 0인 시설은 차단되어 있어도 `NoCapacity`입니다.

| 끝나는 곳 | 결과 | 단일 경로 (`job.rs`) | 조사 경로 (`job/survey.rs`) |
|---|---|---|---|
| `output_capacity(f)`가 0 (레벨 0, 폐쇄) | `NoCapacity` (능력 주로 세지 않음) | `allowed`를 쓰기 전 (`job.rs:309`) | `apply_plans`에서 계획을 보기 전 (`job/survey.rs:200`) |
| `may_produce(f)`가 거짓 | `Blocked` | `allowed`를 읽는 `job.rs:309` | 계획이 `None`인 `apply_plans` (`job/survey.rs:200`) |
| `inputs_in_stock`이 `None`이고 `input_cost > cash` | `NoCash` | `run_facility` (`job.rs:333-368`) | `apply` |
| `inputs_in_stock`이 `None`이고, 시장 셀이 있는 산출 줄이 있으며, `input_cost >= output_value` | `Unprofitable` | 같음 | 같음 |
| `inputs_in_stock`이 `None`이고 그 밖의 경우 (입찰했거나, 시장에 내는 산출이 없음. 가드는 셀이 있는 줄만 세므로 (`job.rs:645-652`) 그 판정은 수익성을 말해 주지 않습니다) | `MissingInput` | 같음 | 같음 |
| `spend.total() > cash` | `NoCash` | 같음 | 같음 |
| `week_with_room`이 `None`, 또는 능력은 있는데 계획 산출이 0 | `NoDemand` | 같음 | 같음 |
| `make_goods`가 `week.output > 0`으로 실행됨 | `Ran` | 같음 | 같음 |

`close_production`이 세 열을 (노드의 지역, 지역이 없으면 노드 자체, `production_accounts.rs:262-263`과 같음. `def_index`)별로 `stats_series.idle.current`에 합산합니다.

- [ ] **1단계: 실패하는 테스트.**
  - (I) `every_capacity_week_ran_or_has_one_reason` (프리 월드, 26턴: 마감한 모든 분기의 모든 행에서 `capacity_weeks == run_weeks + Σ idle_weeks`).
  - (U) `idle_shares_sum_to_1000` (손으로 만든 `IdleTotals`, 유휴 주 1, 1, 1, 0, 0과 7, 0, 0, 0, 3: 다섯 몫의 합이 1000. 설계 9절).
  - (U) `src/agents/production/job/survey_tests.rs`의 `the_single_and_the_surveyed_job_log_the_same`: 그 파일의 `produced(..)`로, 테스트가 시설 하나를 차단해 둔 저장 하나에서, 직렬 실행(`Batching::RELEASE`는 나누지 않습니다, `survey.rs:37-41`)과 `Batching { batch: 4, chunk: 1, min_forked: 0 }`에 작업자 4개인 실행을 비교합니다. `idle.current` 행이 같고, `Blocked` 시설과 `Ran` 시설이 적어도 하나씩 있습니다.
  - (U) `made_units_are_the_units_the_production_record_holds`: 픽스처의 마감한 분기의 모든 행에서 `made_units`가 같은 지역과 업종의 `FacilityListOutput` 행의 `quantity` 합과 같습니다. 이 기록은 `make_goods`에서 묶음을 세고, 생산 기록은 산출을 하나씩 내보낼 때 셉니다 (`job/output.rs:544-549`).
  - (U) `a_plain_run_makes_its_capacity`: 산출 줄 하나, 모든 배율 1, 변동 없음, 보조재 없음, 투입과 현금과 자리가 넉넉한 손으로 만든 작업: 두 경로 모두 `made_units == capacity_units`.
  - (U) `a_blocked_facility_has_its_capacity_and_the_same_wages`: 차단된 주의 `capacity_units`가 같은 시설이 가동할 때와 같고, 그 주의 `facility_output_capacity`는 지금처럼 0입니다.
  - (U) `a_blocked_facility_at_level_zero_has_no_capacity_week`.
  - (U) `a_facility_without_a_market_that_lacks_an_input_is_missing_input` (두 경로 모두).
  - (U) `a_blocked_facility_is_logged_blocked_on_both_paths`.
- [ ] **2~4단계:** 실패, 구현, 통과. 임시 기록 비교가 같아야 합니다 (작업은 열 셋을 더 쓸 뿐 그 값으로 아무것도 정하지 않습니다). 커밋합니다.

### 작업 6: 집계 안의 H8, 읽기 함수 H7

**파일:** 수정 `src/stats/aggregate.rs`, `src/stats/aggregate/merchant_ownership.rs`, `src/stats/aggregate/reconciliation.rs`, `src/stats/journal.rs`, `src/stats/save.rs`(`QuarterStats`와 `OwnerChange` 직렬화), `src/stats/save/validation.rs`. 신규 `src/stats/series/inputs.rs`.

**인터페이스 (제공):**

```rust
// QuarterStats gains
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sold { pub units: i64, pub value: i64 }      // value in the scope's coins; world in reference coins
pub seller_units: BTreeMap<(Scope, i32, i32), Sold>,    // (scope of the seller, base good, group row or -1)
pub fn hhi(sellers: impl Iterator<Item = i64>) -> Option<i64>; // Σ (1000·u / Σu)², None when Σu is 0

// journal.rs: OwnerChange gains `goods: usize`, set in `set_facility_group` where `cash` is set
// aggregate.rs
fn group_row(&self, account: Account, lane: Lane, index: usize) -> Option<usize>; // was (account, index, accrued: bool)

// src/stats/series/inputs.rs
pub struct InputMatrix { pub industries: Vec<i32>, pub use_q16: Vec<i128>, pub output_q16: Vec<i128> } // row i, column j: use[i*n + j]
pub fn input_matrix(year: &ProductionPeriod, nodes: &NodeTable, scope: Scope, value: impl Fn(i32, i64) -> i128) -> InputMatrix;
impl InputMatrix { pub fn coefficient(&self, i: usize, j: usize) -> Option<Fx>; } // use_ij / output_j
```

**위치의 레인.** `group_row`는 번호를 `OwnerChange`와 `MerchantOwnerChange`에 있는 위치와 비교하며, 번호는 레인마다 따로입니다. 지금은 현금과 발생만 압니다 (`aggregate.rs:374-415`). `OwnerChange`에는 재화 위치가 없습니다 (`journal.rs:175-180`). 그래서 `OwnerChange`에 `goods`를 넣습니다. 직렬화(`save.rs:695`)는 같은 버전 25 아래에서 하고, 옆의 두 값과 같은 순서·범위 검사를 둡니다 (`save/validation.rs:163-172`). `group_row`는 `Lane`을 받아 이미 셋을 모두 읽는 `merchant_group`에 넘깁니다. 지금의 호출자들은 `Lane::Cash`나 `Lane::Accrual`을 넘기며 결과는 전과 같습니다.

`Fold::add_goods`(`aggregate.rs:553`)는 이미 판매자, 범위, 금액을 갖고 있습니다. 판매자가 속한 범위마다 `GoodId(entry.good).base_index()`와 `group_row(entry.seller, Lane::Goods, index)`(어느 집단에도 속하지 않은 판매자는 −1) 아래에 `Sold`를 더합니다. `QuarterStats::add_flows`(`aggregate.rs:114`)가 `seller_units`도 합쳐야 합니다. 연간, 두 고리, 병렬 집계가 모두 이 함수를 거치며, 병렬 집계는 `testing`에서 직렬 집계와 같은지 단언합니다 (`aggregate/collect.rs:69-87`). `input_matrix`는 업종 `j`의 투입 분류(`PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid`)를 읽고, 각 재화의 사용량을 같은 범위와 해에 그 재화를 만든 업종들에 `FacilityOutput`과 `HomeOutput` 수량 비율로 나눕니다 (경계 표. `ConsignedOutput`은 가중치가 아닙니다, B1). 그 범위에서 아무도 만들지 않은 재화는 −1행으로 갑니다. `value`는 평가 방식입니다 (작업 11이 기준 가격을 넘깁니다).

- [ ] **1단계: 실패하는 테스트** (U):
  - `seller_units_of_a_year_are_the_sum_of_its_quarters`.
  - `world_units_are_the_sum_of_continent_units` (기본 재화별).
  - `the_forked_fold_has_the_seller_units_of_the_serial_one` (판매자 5명의 재화 기록 20,000개가 있는 손으로 만든 분기, 작업자 1개와 4개: 같고 비어 있지 않음. 기장 4,096개 아래에서는 나누지 않습니다, `collect.rs:16`).
  - `seller_units_equal_the_goods_records` (픽스처의 한 분기: `Scope::World`에서 한 재화의 집단별 수량 합이, 마감 전에 테스트가 더한 그 분기 `journal.goods()`의 `qty` 합과 같음).
  - `one_seller_has_hhi_one_million`, `four_equal_sellers_have_hhi_250000`, `no_sales_have_no_hhi` (손으로 만든 사례. 설계 9절의 한계는 첫 번째에서 나옵니다).
  - `the_matrix_uses_every_input_once` (`Σ_i use_ij`가 `by_industry`의 업종 `j` 투입 금액과 같음).
  - `consigned_output_is_no_weight` (한 업종에 `ConsignedOutput` 행만 있는 손으로 만든 기간: 그 업종에는 행이 없음).
  - `a_sale_belongs_to_the_group_that_owned_the_seller_then`: 한 분기에 시설 하나와 상인 하나가 각각 3단위를 팔고, 집단을 옮기고, 5단위를 팝니다. 옮기기 전의 현금 기록 수와 재화 기록 수는 서로 다릅니다. 둘 다 옛 집단의 행은 3, 새 집단의 행은 5입니다. 옮긴 뒤와 마감 사이에 저장하고 불러와도 같습니다.
- [ ] **2~4단계:** 실패를 보고, 이름 `quarter_close/seller_units`로 구현하고, 통과를 봅니다. 커밋합니다.

### 작업 7: H1과 H6, 적률 (`fxmath` 필요)

**파일:** 신규 `src/stats/series/moments.rs`, `src/stats/series/price_moments.rs`, `src/stats/series/demand_moments.rs`. 수정 `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/aggregate/relocation.rs`, `src/stats/journal.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
// moments.rs: every moment of a logarithm is Q32 in an i64, a raw Fx times 2^16
pub(crate) fn step(old: i64, new: i64, lambda: Fx) -> i64;  // λ·old + (1 − λ)·new in i128, rounded to nearest once, saturated
pub(crate) fn product(a: i64, b: i64) -> i64;               // Q32 × Q32 → Q32 in i128, rounded to nearest, saturated

// journal.rs, moved from `Fold::recorded_node`, which calls it
pub(crate) fn recorded_node(&self, account: Account, lane: Lane, index: usize) -> Option<i32>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceMoments { pub mean: Vec<i64>, pub var: Vec<i64>, pub weeks: Vec<u8> } // Q32 per market cell, by cell index; weeks <= 52
impl PriceMoments {
    pub(crate) fn observe_week(&mut self, nodes: &NodeTable, markets: &MarketStore,
        due: [bool; WorldLevel::COUNT], periods: [u32; WorldLevel::COUNT], lambda_week: Fx);
    pub fn of(&self, cell: usize) -> Option<(i64, i64)>; // mean and variance, Q32; None under 13 weeks (spec section 13)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DemandMoments {
    pub mean_ln_q: i64, pub mean_ln_p: i64, pub cov: i64, pub var_ln_p: i64, pub quarters: u8, // Q32
    pub mean_units: i64, pub var_units: i64, pub weeks: u8,   // raw Fx, by `ew_update`: whole units need no finer scale
}
pub type DemandBook = BTreeMap<(Scope, i32), DemandMoments>; // (scope, base good)
pub(crate) fn week_units(world: &WorldState, nodes: &NodeTable, week: i32) -> BTreeMap<(Scope, i32), i64>;
pub(crate) fn observe_week(book: &mut DemandBook, units: &BTreeMap<(Scope, i32), i64>, lambda_week: Fx);
pub(crate) fn close_quarter(book: &mut DemandBook, stats: &QuarterStats, lambda_quarter: Fx);
```

H1 규칙 **[Planner]** (C4). 셀의 단계가 도래한 주에, 그 주기를 `n`주라 하고 `price > 0`, `prev_price > 0`이면: `d = ln(price) − ln(prev_price)`, 주간 관측 `x = d / n`, `mean ← λⁿ·mean + (1 − λⁿ)·x`, `var ← λⁿ·var + (1 − λⁿ)·(d − n·mean_new)² / n`, `weeks ← min(52, weeks + n)`. `λⁿ`은 `lambda_week.powi(n)`이며 단계마다 한 번 계산합니다. `n = 1`이면 `ew_update`의 갱신을 더 촘촘한 눈금으로 한 것입니다. `mean`, `var`, `x`는 Q32입니다. **Q32인 까닭 (4차 검토):** 원시 `Fx`의 한 단위는 1.5 × 10⁻⁵이므로, 주간 표준편차가 0.3퍼센트보다 작으면 분산이 한 단위보다 작고, 평균은 목표에서 1.5 × 10⁻⁴ 안에 들면 멈춥니다. 단계의 첫 간격은 주기보다 짧으므로 (`src/schedule.rs:50-55`) 첫 관측의 `x`는 너무 작습니다. 그 값은 평균의 시작값일 뿐이고 무게는 13주 뒤 절반이 됩니다. 첫 관측은 평균을 그 값으로, 분산을 0으로 둡니다. 가격이 없는 셀은 그대로 둡니다. 셀은 설계대로 **모든** 시장 셀이며 `MarketStore`의 번호를 씁니다. `price_cells`는 기본 수요가 없는 재화를 모두 빼며 (`src/stats/prices.rs:62`), 원자재와 금속도 여기에 들어갑니다.

H6 주간. `week_units`는 `turn == week`인 동안 `journal.goods()`의 끝에서부터 거슬러 갑니다 (`record_carriage_week`가 기록을 도는 방식, `carriage.rs:45-50`). 판매자의 범위를 찾는 데 집계는 필요 없습니다. `node = journal.recorded_node(seller, Lane::Goods, index)`, 없으면 `seller.node(world)`입니다. 집계와 같은 방식이므로 (`aggregate/relocation.rs:42-55`), 같은 주에 옮기기 전에 판 것은 옛 노드에 남습니다. 여기에서 `Scope::Region(nodes.ancestor_at(node, Region))`, `Scope::Nation(nodes.ancestor_at(node, Nation))`, `Scope::Continent(nodes.continent[node])`, `Scope::World`를 얻고, 노드보다 아래 단계는 뺍니다. 이어서 `ew_update(mean_units, var_units, units, λ_week)`를 합니다. 항목이 생긴 재화는 판매가 없는 주에 0을 관측합니다. H6 분기: 마감한 분기의 `seller_units`에서 `q = Σ units`, `p = Σ value / Σ units`를 얻고, `a = ln q`, `b = ln p`로 두 평균은 `λ_quarter`, `cov ← λ·cov + (1 − λ)·(a − mean_a_new)·(b − mean_b_new)`, `var_ln_p`는 `b`를 두 번 써서 같은 식으로, 모두 Q32로 갱신합니다. `ew_update`가 새 평균을 쓰므로 두 편차도 새 평균에서 잽니다. `cov`에만 옛 평균을 쓰면 탄력성 `cov / var`(F3)가 `1 / λ²`배, 841퍼밀에서 1.41배로 커집니다. 첫 분기는 평균만 정하고 `cov`와 `var_ln_p`는 0으로 둡니다. `q = 0`이거나 `p`가 원시 `Fx`로 0인 분기(거저 준 재화, 또는 너무 작은 금액)는 건너뛰고 아무것도 바꾸지 않습니다. 0의 `ln`은 가장 작은 값으로 읽혀 가격 폭락처럼 보이기 때문입니다. `cov`와 H1의 `var`에 쓰는 곱과 가중은 `i128`로 하고 마지막에 한 번만 포화시킵니다. `Fx` 곱셈은 넘치면 되감깁니다.

- [ ] **1단계: 실패하는 테스트** (U): `a_steady_price_has_zero_mean_and_variance`, `a_price_that_doubles_every_step_has_mean_ln2_per_period`(주기 1과 4: `mean·n`이 `ln 2`에서 2⁻¹⁰ 이내, 분산은 2⁻¹⁰ 미만), `a_four_week_cell_moves_only_on_its_step`(도래하지 않은 세 주 동안 세 벡터가 그대로), `weeks_stop_at_52`, `no_figure_under_13_weeks`, `an_alternating_price_has_positive_variance_and_near_zero_mean`(가격 ×2와 ÷2를 번갈아 40걸음: `var > 0`, `|mean| < 2⁻⁸`), `the_demand_variance_of_constant_sales_is_zero`, `a_one_percent_move_has_its_variance`와 `a_tenth_of_a_percent_move_has_its_variance`(가격 10000과 10100, 이어서 10000과 10010을 200주 동안 번갈아: `var`가 `(2λ/(1 + λ))² · ln²(비율)`에서 10 % 이내. 매주 방향이 바뀌는 변화에 대한 이 규칙의 극한값입니다. 둘째는 원시 `Fx` 눈금에서 0입니다), `the_weekly_units_of_a_quarter_sum_to_its_seller_units`(모든 범위에서 한 재화의 `week_units` 13주 합이 그 분기의 `seller_units`와 같음. 주간 순회와 집계는 서로 다른 경로입니다. 그리고 상인이 한 주에 3을 팔고 다른 지역으로 옮겨 5를 파는 손으로 만든 분기에서 두 경로 모두 지역별로 3과 5), `a_falling_price_with_rising_sales_gives_a_negative_cov`(손으로 만든 8분기), `a_constant_elasticity_is_recovered`(`q = 10¹⁰ / p²`이고 `p`가 1000, 1250, 800, 1100을 도는 손으로 만든 12분기: `cov / var_ln_p`가 −2에서 1/50 이내. `cov`에 옛 평균을 쓰면 −2.83이 됩니다), `moments_do_not_overflow_at_the_price_limits`(가격 1과 `i32::MAX`를 번갈아: 패닉 없음, `var`는 유한하고 음수가 아님), `a_quarter_of_zero_value_changes_no_moment`, `a_good_without_base_demand_has_a_volatility`.
- [ ] **2~4단계:** 실패를 봅니다. `finish_week_evidence`에서 `prices.observe_week` 뒤에 `PriceMoments::observe_week`(이름 `stats/series/prices`)와 수요 순회(이름 `stats/series/demand`)를 부르도록 구현합니다. 작업 1의 두 테스트와 함께 통과를 봅니다. 전체 규모 월드의 시장 셀 수를 보고서에 적습니다 (빌드만, 실행 없음). 커밋합니다.

### 작업 8: H3, 발행자의 적용 이율과 가산금리

**파일:** 신규 `src/stats/series/rates.rs`. 수정 `src/agents/credit_system.rs`, `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RateHistory {
    pub rate: BTreeMap<i32, Ring>,    // by issuer (a group row, or !nation for a state, as bond_evidence::seat): raw Fx per year
    pub spread: BTreeMap<i32, Ring>,  // over the lowest rate of the issuer's continent that quarter
}
impl RateHistory {
    pub(crate) fn close_quarter(&mut self, ctx: &SimContext);
    pub fn lowest(&self, continent: i32, nodes: &NodeTable, world: &WorldState) -> Option<Fx>; // of the last point
}
// src/agents/credit_system.rs: the one place the rate is read
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BondRate { pub class: Fx, pub spread_permille: i64 } // the config rate of the class; `state_spread`, 0 for a company
impl BondRate {
    pub fn of(world: &WorldState, config: &SimulationConfig, issuer: i32) -> Self;
    pub fn weekly(self, face: i64) -> i64; // the two terms of `weekly_accrual` as they are, each rounded down once
    pub fn yearly(self) -> Fx;             // class + spread_permille / 1000
}
```

`weekly_accrual`(`credit_system.rs:101-114`, `service_bond`가 267행에서 부름)은 `BondRate::of(world, config, issuer).weekly(face)`가 됩니다. 같은 두 항을 같은 방식으로 버림하므로 어떤 채권의 이자도 동전 하나 달라지지 않습니다. 계열은 같은 값의 `yearly()`를 저장하므로 계열과 실제 이자가 어긋날 수 없습니다. 분기 말에 액면이 0보다 큰 채권이 있는 발행자만 그 분기의 점을 가집니다. 이 점은 분기의 마지막 주에 실제로 붙은 이율입니다. 재정 신용을 움직이는 연말 기록은 통계보다 뒤에 돌기 때문에 (`src/pipeline.rs:327-341`) 새 가산금리는 다음 분기 말에 처음 보입니다. **시장 수익률이 아닙니다.** 이 패키지에는 채권 가격도 채권 시장도 없습니다. 통계청 표와 뷰는 이 줄을 "적용 이율"이라고 부릅니다. 가산금리는 두 가지입니다. `BondRate::spread_permille`은 C1의 것으로 종류별 이율 위에 더하는 값이고, `RateHistory::spread`는 그 대륙의 가장 낮은 이율과의 차이입니다.

- [ ] **1단계: 실패하는 테스트** (U): `a_state_issuer_carries_the_state_rate_and_a_company_the_company_rate`, `an_issuer_without_bonds_has_no_point`, `the_spread_is_the_rate_less_the_continents_lowest`(신용 가산금리가 없는 국가 발행자와 회사 발행자가 있는 대륙: 차이 0과 `company − state`. 회사만 있는 대륙: 모두 0), `the_series_is_the_rate_the_bond_really_accrued`(가산금리가 0보다 큰 국가 채권 하나와 회사 채권 하나, 한 주, 지급 없음: `interest`가 늘어난 만큼을 `x`라 하면 `abs(x − yearly().mul_int(face) / 52) <= 3 + face / (52 × 65536)`. 버림하는 항마다 동전 하나, 비교에서 하나, 그리고 가산금리를 원시 단위로 자른 몫입니다), `the_rate_moves_when_the_issuers_spread_moves`(두 분기 말 사이에 새 발행 없이 그 국가의 재정 신용을 낮춤: 둘째 점이 `state_spread` 변화의 1000분의 1만큼 높음), `two_state_issuers_can_differ`, `a_company_has_no_spread`.
- [ ] **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 8b: 통행료의 자체 종류

**파일:** 수정 `src/stats/journal.rs`(enum), `src/stats/save.rs`(번호), `src/stats/cash_tables.rs`, `src/stats/aggregate/reconciliation.rs`, `src/agents/merchants/job_trip.rs`, `src/agents/merchants/flow_requests.rs`, `src/agents/intermediation/arrears.rs`, 그리고 옛 종류를 적은 테스트.

**인터페이스 (제공):** `TransferKind::RoadToll`. 마지막 변형이므로 앞선 종류들의 순서는 바뀌지 않습니다. 저장 번호는 이 패키지가 합류할 때 46 다음의 빈 번호입니다. 국채 계획이 `CrownGrant`에 47을 씁니다. 나중에 합류하는 쪽이 다음 번호를 쓰고 상대의 번호를 다시 쓰지 않습니다.

이름표만 바꿉니다 (리드 2026-12-22). 지급자, 수취자, 금액, 시점, 순서가 같고 동작은 바뀌지 않습니다. `stats.history`는 월드 해시 밖이므로 임시 기록 비교가 움직이면 안 됩니다.

**기장 지점.** 다음 세 곳이 `Tax`에서 `RoadToll`로 바뀝니다.

| 지점 | 지급자 | 내용 |
|---|---|---|
| `agents/merchants/job_trip.rs:179` (`transport_kind`에 주는 첫째 종류) | `Merchant` | 상인이 자기 여행에서 내는 통행료. 못 낸 부분의 발생 기록도 `accrue_job_debt`를 거쳐 같은 종류를 씁니다 (`job_coins.rs:404-407`) |
| `agents/intermediation/arrears.rs:124` (상인의 `DebtKind::Toll`) | `Merchant` | 늦게 낸 같은 통행료 |
| `agents/merchants/flow_requests.rs:453` | `RequestEscrow` | 상인 흐름이 의뢰에 재화를 가져올 때의 통행료 |

다음은 그대로 둡니다: 모든 `ShipperToll`(회사 화물이나 운송 계약의 화물), 상인의 것이 아닌 플레이어의 통행세(`commands/travel.rs:416`), 소득세, 사치세, 주식 소득세, 퇴직금세.

**`Tax`를 읽는 곳.** `engine/`에서 `Tax`를 이름으로 다루는 모든 곳입니다.

| 읽는 곳 | `RoadToll`도 읽어야 하는지 | 이유 |
|---|---|---|
| `stats/aggregate/reconciliation.rs:77` (`leg_issue`) | **예** | 통화 경계를 넘는 통행료의 두 기장은 짝이 맞지 않습니다. `Tax`, `FxFee` 옆에 새 종류를 넣지 않으면 시설 의뢰의 통행료가 거짓 대사 문제로 잡힙니다 |
| `stats/cash_tables.rs:42` (`LINES`) | **예**, `ShipperToll` 뒤에 자체 행 `(RoadToll, "상인 통행세", Ordinary)` | 행이 없는 종류는 정부, 대외, 자금 흐름 표에서 빠집니다. "조세"는 통행료만큼 줄고 합계는 그대로입니다 |
| `stats/save.rs:911` (`wire_enum!`) | **예**, 새 번호 | 없으면 컴파일되지 않습니다 |
| `agents/intermediation/tax_books/postings.rs:500-521` (`deduction`) | 아니오 | `Tax`는 `_` 갈래(공제 없음)이고 `RoadToll`도 같습니다. `ShipperToll` 옆에 넣으면 기업세가 바뀝니다 |
| `stats/disclosure.rs:528-535` (`add_native_cash`) | 아니오 | 둘 다 영업 갈래입니다 |
| `agents/income_tax.rs:316` | 아니오 | 방금 낸 퇴직금세만 읽습니다 |
| `stats/save/intermediation.rs:38` | 아니오 | 가계가 외국에서 산 재화의 부과금(사치세)입니다 |
| `views/receipt.rs:79` | 아니오 | 플레이어 자신의 기장입니다. 플레이어의 통행세는 `Tax`로 남습니다 |

이 패키지 밖은 "다른 작업선" 절에 있습니다.

- [ ] **1단계: 실패하는 테스트** (U):
  - `agents/merchants/system/payment_tests.rs`에서 상인 통행료의 기대 종류를 `RoadToll`로 바꿉니다 (174, 185, 245, 404, 411, 527, 528행). **그 단언의 다른 부분은 바꾸지 않습니다**: 지급자, 수취자, 금액, 순서는 그대로입니다. 이것이 이름표만 바뀌었다는 증거입니다.
  - `a_request_toll_is_a_road_toll` (`flow_job/aggregate_tests.rs`, 통행료가 있는 길): 채워진 의뢰 하나에서 지급자가 `RequestEscrow`이고 수취자가 국고인 기록은 `RoadToll`이며, 그 합은 `Σ per_unit × qty`입니다.
  - `a_merchants_severance_tax_stays_tax`: `hiring/lifecycle_tests.rs`와 `hiring/succession_tests.rs`의 퇴직금 테스트가 고치지 않고 통과합니다.
  - `every_transfer_kind_has_one_cash_line` (`cash_tables_tests.rs`): 저장 표가 종류로 읽는 0~255의 모든 번호에 대해 `LINES`에 그 종류가 정확히 한 번 있습니다. 두 계획 때문에 빈 번호가 생길 수 있어 모든 번호를 시도합니다.
  - `a_road_toll_leg_is_no_reconciliation_issue`: 수취자가 다른 통화에 있는 시설 의뢰의 통행료: `leg_issue`가 `None`입니다.
  - `a_road_toll_is_no_company_deduction`: `deduction(TransferKind::RoadToll)`이 `None`입니다.
- [ ] **2단계:** 실행해 실패를 봅니다. **3단계:** 구현합니다. **4단계:** 통과를 보고, 임시 기록 비교를 돌려 모든 해시가 기준과 같은지 봅니다. 해시가 움직이면 **멈추고** 보고합니다. 이름표만 바꾼 것이 아니라는 뜻입니다. 커밋합니다.

### 작업 9: 코드로 옮긴 경계 표

**파일:** 신규 `src/stats/macro_accounts.rs`(`src/stats/mod.rs`에 `pub mod`), `src/stats/macro_accounts/lines.rs`, `src/stats/macro_accounts_tests.rs`. 수정 `src/stats/production_accounts.rs`(`ProductionClass::ALL`을 `pub(crate)`로).

**인터페이스 (제공):**

```rust
// lines.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProductionRole { MarketOutput, OwnAccountOutput, Intermediate, Memo, Comparator }
pub fn production_role(class: ProductionClass) -> ProductionRole;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum BoundaryLine {
    PublicWages, PrivateWages, Construction, Dividends,                      // in GDP
    ServiceWages, CompanyDividends, PassedOnDividends,                       // memo
    WagesFromExcess, WagesToTowns, WagesFromBonds, WagesForRoads,            // memo: PublicWages again, by source (Task 9b)
    Subsidy, ShipperToll, RoadToll, CompanyTax, TaxHouseholds, TaxMerchants, TaxOther, // memo
}
pub fn boundary_line(record: &Record) -> Option<BoundaryLine>; // of a record that is no received leg; never a line by source
```

`production_role`과 `boundary_line`은 "GDP의 경계"의 두 표이며, 와일드카드 갈래가 없는 완전한 match입니다. `boundary_line`은 종류와 **계정**을 읽습니다. 임금 종류(`office::is_wage`)는 `Account::BankReserve`가 주면 `PublicWages`, `Account::Noble`이나 `Account::Player`가 주면 `ServiceWages`, 다른 계정이 주면 `PrivateWages`입니다. `Dividend`는 `Account::Households`가 주면 `PassedOnDividends`입니다. 다른 계정이 주면, 받는 쪽이 `Households`, `Player`, `Noble`, `BankReserve`, `BankVault`, `NationalCustody`, `InternationalReserve`일 때 `Dividends`(기준 커밋에서는 배당이 환전을 거쳐 기장되지 않으므로 그런 기록은 연결되지 않은 것입니다. 여기에 어긋나는 지점이 있으면 1단계의 조사에서 보고합니다), 그 밖의 계정일 때 `CompanyDividends`입니다. `CompanyTax`는 양수, `CompanyTaxRefund`는 음수로 한 줄에 넣습니다. `Tax`는 지급자에 따라 세 줄 가운데 하나로 갑니다 (`Account::Households`, `Account::Merchant`, 그 밖).

- [ ] **1단계: 조사, 보고서에.** 임금 종류, `Construction`, `Dividend`, `Tax`, `ShipperToll`, `RoadToll`, `Subsidy`를 기장하는 모든 호출 지점의 표: 지급 계정의 종류와 무엇에 대한 지급인지. 리드를 위한 기록이며 작업을 멈추게 하지 않습니다.
- [ ] **2단계: 실패하는 테스트** (U):
  - `every_production_class_has_the_role_of_the_boundary_table`: 18개 모두의 (분류, 역할) 목록을 직접 적어 `production_role`과 비교합니다.
  - `a_reserve_wage_is_public_and_other_wages_are_private` (`Households`에 주는 손으로 만든 기록: `BankReserve`는 `PublicWages`. 같은 S13 부문인 국영 기업의 `Group`은 `PrivateWages`이므로 부문이 아니라 계정이 정합니다. S11인 `Facility`는 `PrivateWages`).
  - `a_nobles_wage_is_no_company_wage` (`Noble → Households`는 `ServiceWages`).
  - `every_dividend_has_the_line_of_its_accounts`: 손으로 만든 기록: `Venture → BankFund`, 회사와 국영 기업의 `Facility → Group`은 `CompanyDividends`. `Venture → Households`, `Group → BankReserve`, `Group → Player`, `Group → BankVault`, `Group → NationalCustody`, `Group → InternationalReserve`(연결 없음)는 `Dividends`. `Households → Player`와 `Households → Group`은 `PassedOnDividends`.
- [ ] **3단계:** 실행해 실패를 봅니다. **4단계:** 구현합니다. **5단계:** 통과를 봅니다. 커밋합니다.

### 작업 9b: 주간 경계 기록

**파일:** 신규 `src/stats/macro_accounts/record.rs`. 수정 `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`, `src/stats/journal.rs`, `src/agents/state_spending.rs`, `src/agents/credit_system.rs`, `src/agents/roads.rs`, `src/commands/bonds.rs`, `src/preview.rs`. 테스트: `src/stats/macro_accounts_tests.rs`.

**인터페이스 (제공):** `StatsSeries`에 `boundary: BoundaryFlows`와 `public_wages: PublicWageMarks`가 생깁니다.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoundaryTotals { pub local: i128, pub reference_q16: i128 }
pub type BoundaryFlows = PeriodSeries<(i32, u8), BoundaryTotals>; // (region, line)
pub(crate) fn record_week(flows: &mut BoundaryFlows, world: &WorldState, nodes: &NodeTable, week: i32);
/// Q16 of the scope's coins; the world in reference coins.
pub fn line_total(rows: &PeriodRows<(i32, u8), BoundaryTotals>, nodes: &NodeTable, scope: Scope, line: BoundaryLine) -> i128;

// record.rs
/// Where the coins of a public wage came from. The posting site knows; the record does not.
#[repr(u8)]
pub enum PublicWageSource { Excess = 0, Towns = 1, Bonds = 2, Roads = 3 }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublicWageMarks { pub ranges: Vec<(u8, u32, u32)> } // source, first and end index in `journal.records()`; of the running week
impl PublicWageMarks {
    pub(crate) fn pay(world: &mut WorldState, source: PublicWageSource, post: impl FnOnce(&mut WorldState) -> i64) -> i64;
    pub fn source_of(&self, index: usize) -> Option<PublicWageSource>;
}
```

`record_week`는 `turn == week`인 동안 그 주의 분개 기록을 끝에서부터 돕니다. 먼저 그 주의 `foreign_flows()`에서 `received` 번호를 모으고 (끝에서부터, 흐름에 그 주의 번호가 있는 동안), 모든 줄에서 그 기록을 건너뜁니다. `PrivateWages`, 배당의 세 줄, 세금과 통행료 줄의 지역은 **지급자**의 노드에서 정합니다 (산출을 세는 생산자의 자리입니다. 시설은 임금의 일부를 다른 곳의 가계에 줍니다, `src/agents/production/upkeep.rs:189-212`). `PublicWages`, `ServiceWages`, `Construction`, `Subsidy`, `CompanyTaxRefund`의 지역은 **수취자**의 노드에서 정합니다 (지급자는 본거지에 있고, 일은 돈이 도착하는 곳에서 이루어집니다. 환급은 세금을 적었던 곳으로 돌아갑니다). 연결된 흐름의 지급 쪽 기록이면 언제나 지급자의 노드입니다. 그 기록의 수취자는 준비금이고 금액은 지급자의 동전이기 때문입니다. 지역은 `nodes.ancestor_at(node, Region)`이고, 지역이 없으면 노드 자체입니다 (`production_accounts.rs:262-263`과 같음). 기장의 통화와 환율은 `Fold::write_local_posting`과 똑같이 얻습니다 (`aggregate.rs:526-545`). 그 조회를 `pub(super)` 함수 하나로 옮겨 두 곳에서 쓰므로 두 경로의 세계 합계를 비교할 수 있습니다. 기준 동전 금액은 `i128::from(reference_value(..)) << 16`입니다. 집계와 같이 기장마다 동전 정수이며 (`aggregate.rs:905`), `production_accounts.rs:281`이 두는 정확한 Q16 곱이 아닙니다. `finish_week_evidence`에서 `record_carriage_week` 옆(`aggregate.rs:1022`)에 이름 `stats/series/boundary`로 부르고, 이어서 `finish_week`를 부릅니다. 상인이나 집단의 자리는 집계처럼 그 기장에 기록된 노드(`Journal::recorded_node`, `Lane::Cash`)이고, 없으면 `node(world)`입니다. 기준 커밋에는 연결된 배당이 없습니다. 연결된 기록마다 `debug_assert!`로 이를 확인하므로, 배당 규칙에 어긋나는 새 지점이 생기면 알게 됩니다.

**출처별 공공 임금 (참고 줄, 4차 검토 S4) [User 12-23].** 새 종류도 없고 경계도 바뀌지 않습니다. 기록은 `Wage` 종류 그대로 `PublicWages`에 남습니다. 기장하는 다섯 호출 지점(경계 표 아래 주석. 둘은 국채 발행)은 지금 하는 호출을 `PublicWageMarks::pay`로 감쌉니다. 이 함수는 그 호출을 실행하고, 쓰인 기록 번호의 범위를 적습니다. `record_week`는 표시가 있는 기록을 같은 지역과 금액으로 출처별 줄에도 더하고, 끝에 표시를 비웁니다. 플레이어가 한 주 안에 채권을 사고 저장할 수 있으므로 표시도 저장합니다. `valid_for`는 범위가 순서대로이고 겹치지 않으며 분개장 안에 있는지 확인합니다. 명령 미리보기는 명령을 적용한 뒤 월드를 되돌리므로, `preview.rs`가 `bond_evidence` 옆에서 표시도 꺼냈다가 되돌려 놓습니다 (`src/preview.rs:162,207`). 표시를 읽는 곳은 `record_week`뿐입니다.

- [ ] **1단계: 실패하는 테스트** (U):
  - `a_foreign_wage_is_counted_once`: 대륙 A의 상인이 `InternationalReserve(A)`에 60을 내고, `InternationalReserve(B)`가 B의 가계에 40을 주며, `link_foreign`으로 이어져 있습니다: `PrivateWages` 한 행, 상인의 본거지 지역, `local == 60`. 연결이 없는 같은 두 기록은 두 행이 되므로, 읽는 것이 연결임을 보입니다.
  - `a_foreign_toll_is_counted_once` (`RoadToll`로 같은 확인).
  - `a_refund_is_booked_where_the_tax_was` (지역 A의 회사가 `CompanyTax` 30을 내고 국가 본거지에 있는 국고 보관분에서 `CompanyTaxRefund` 10을 받음: A의 한 행, 20).
  - `a_wage_paid_to_another_region_stays_with_the_payer` (지역 A의 시설이 지역 B의 가계에 지급: 행은 A의 것).
  - `a_refund_lowers_company_tax`.
  - `a_road_toll_is_no_tax_line` (같은 `Merchant`의 `RoadToll` 기록과 `Tax` 기록: `RoadToll`에 한 행, `TaxMerchants`에 한 행).
  - `wages_agree_with_the_quarter_fold`: `journal_tests::fixture()`를 한 분기 마감한 뒤 `Scope::World`에서 `PublicWages`, `PrivateWages`, `ServiceWages`의 `line_total`을 합한 값이, `stats_history.quarters`의 `cash` 레인 가운데 `is_wage`인 종류의 합에 그 분기 `foreign_flows()`의 같은 종류 **지급 쪽 기록을 더한 값**에 2¹⁶을 곱한 것과 같습니다. 지급 쪽 기록은 저마다의 환율 구간의 `reference_value`로 잽니다. 집계는 연결된 기록을 대륙, 국가, 지역에는 적지만 세계에는 적지 않기 때문입니다 (`aggregate.rs:444-455`). 픽스처에 외국 임금이 없을 수 있으므로, 외국 임금이 있는 손으로 만든 분기에서도 같은 테스트를 합니다. 주간 기록과 분기 집계는 따로 계산됩니다.
  - `dividends_agree_with_the_quarter_fold`: `Dividend`도 같은 방식으로, 배당의 세 줄을 합쳐 확인합니다.
  - `construction_agrees_with_the_quarter_fold`: `Construction`도 같은 방식으로 확인합니다.
  - `a_year_of_boundary_rows_is_the_sum_of_its_quarters`.
  - `public_wages_by_source_add_up_to_public_wages`: 준비금 초과분, 국채, 국가가 가진 도로가 있는 실행의 모든 범위와 분기에서 출처별 네 줄(초과분, 마을, 채권, 그리고 빠지면 합이 모자라는 도로 유지비)의 합이 `production.government`인 `PublicWages`와 같고, `Scope::World`에서 실행 전체로는 저마다 0보다 큽니다. `PublicWages`는 종류와 지급자에서, 출처는 표시에서 옵니다. 표시하지 않은 기장 지점이 있으면 어긋납니다.
  - `a_bought_state_bond_is_marked_as_bond_wages`: 국가 발행자에 대한 `BuyBond` 명령 100: `WagesFromBonds`가 100입니다. 명령과 주말 사이에 저장하고 불러와도 같습니다.
  - `a_preview_leaves_no_mark` (같은 명령의 미리보기: 표시와 `stats.history`가 앞뒤로 같음).
- [ ] **2단계:** 실행해 실패를 봅니다. **3단계:** 구현합니다. **4단계:** 통과를 봅니다. 세 일치 테스트 가운데 하나가 그래도 실패하면, 그 기장과 금액을 보고서에 적고 **멈춥니다**. 단언을 느슨하게 하지 않습니다. 커밋합니다.

### 작업 10: 생산 기준과 소득 기준 GDP

**파일:** 신규 `src/stats/macro_accounts/gdp.rs`. 테스트: `src/stats/macro_accounts_tests.rs`.

**인터페이스 (제공):**

```rust
// every value in Q16 of the scope's coins (the world in reference coins)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Production { pub market_output: i128, pub own_account: i128, pub government: i128, pub construction: i128, pub intermediate: i128 }
impl Production {
    pub fn market_value_added(&self) -> i128; // market_output − intermediate
    pub fn gdp(&self) -> i128;                // market_output + own_account + government + construction − intermediate
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Income {
    pub wages: i128, pub public_wages: i128, pub construction_pay: i128, pub own_account: i128,
    pub dividends: i128, pub retained_and_margin: i128, // the closing line
}
impl Income { pub fn gdp(&self) -> i128 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memo {
    pub product_subsidy: i128, pub aid_subsidy: i128, pub subsidy_paid: i128, pub shipper_toll: i128, pub road_toll: i128,
    pub company_tax: i128, pub tax_households: i128, pub tax_merchants: i128, pub tax_other: i128,
    pub service_wages: i128, pub company_dividends: i128, pub passed_on_dividends: i128, pub transport_bought_in: i128,
    pub wages_from_excess: i128, pub wages_to_towns: i128, pub wages_from_bonds: i128, pub wages_for_roads: i128, // of public_wages
    pub unpriced_output_units: i64, pub unpriced_input_units: i64,
}
type Boundary = PeriodRows<(i32, u8), BoundaryTotals>;
pub fn production(period: &ProductionPeriod, boundary: &Boundary, nodes: &NodeTable, scope: Scope) -> Production;
pub fn by_industry_value_added(period: &ProductionPeriod, nodes: &NodeTable, scope: Scope) -> BTreeMap<i32, i128>;
pub fn income(production: &Production, boundary: &Boundary, nodes: &NodeTable, scope: Scope) -> Income;
pub fn memo(period: &ProductionPeriod, boundary: &Boundary, nodes: &NodeTable, scope: Scope) -> Memo;
```

생산은 경계 표를 따릅니다. `market_output`과 `intermediate`는 역할별 생산 행에서 얻습니다 (범위별 `value_q16`을 주는 `ProductionPeriod::by_industry`를 거침). `own_account`는 `HomeOutput`, `government`는 `line_total(PublicWages)`, `construction`은 `line_total(Construction)`입니다. `by_industry_value_added`는 업종별 시장 산출과 자가 산출 행입니다 (업종 −1에 가정 산출과 운송이 있습니다, `production_accounts.rs:371`).

소득: `wages`는 `line_total(PrivateWages)`, `dividends`는 `line_total(Dividends)`입니다. `public_wages`, `construction_pay`, `own_account`는 생산 쪽의 세 숫자를 그대로 씁니다. `retained_and_margin = production.gdp() − (위의 다섯 줄)`입니다. 그래서 `income.gdp() == production.gdp()`는 만드는 방법상 늘 참입니다. 통계청 표의 행 이름("유보 이익과 유통 마진 (맞춤 줄)")에 그렇게 적으며, **구조체에서는 테스트가 아닙니다** (S1). 테스트는 발표된 표에서 줄을 다시 읽으므로, 빠지거나 반올림된 줄이 있으면 어긋납니다. 테스트가 확인하는 것은 기록된 줄 하나하나가 맞는 줄인지, 맞추는 줄의 크기는 보고합니다. 두 값이 같다는 것 자체는 기장이 합쳐진다는 것만 증명합니다 ("GDP의 경계").

`memo.transport_bought_in`은 `TransportIntermediate` 행입니다 (빼지 않음, 경계 표). `unpriced_output_units`와 `unpriced_input_units`는 산출 행과 투입 행의 `unpriced_quantity` 합입니다. 오차의 방향이 반대라서 나눕니다. 가격 없는 산출은 GDP를 낮추고, 호가 없이 창고에서 꺼낸 투입은 0으로 쳐서 (`src/agents/production/job/purchase.rs:33-40`) 부가가치를 **올립니다**. 임금의 네 줄은 출처별 줄의 `line_total`이며 더하면 `public_wages`입니다.

- [ ] **1단계: 실패하는 테스트** (U), 따로 적지 않으면 `journal_tests::fixture()`를 4분기 진행:
  - `market_output_is_the_engines_producer_boundary`: `Scope::World`에서 `market_output + own_account − intermediate`가 `sum(FacilityOutput) + sum(HomeOutput) + sum(TransportOutput) − inputs`와 같습니다. 테스트 안에 `office_tests.rs:150-156`처럼 분류별로 적습니다.
  - `gdp_is_the_sum_of_industry_value_added_plus_the_two_cost_lines`: 모든 범위와 분기에서 `production.gdp() == Σ by_industry_value_added + government + construction`.
  - `a_comparator_or_memo_class_never_changes_gdp`: 손으로 만든 기간에 `ConsignedOutput`, `FacilityListOutput`, `TransportPaid`, `TransportIntermediate`, `ProductSubsidy` 관측을 하나씩 넣어도 `gdp()`가 같고, `FacilityOutput` 하나를 넣으면 그 금액만큼 오릅니다.
  - `consigned_units_are_counted_once`: 금액 100인 `FacilityOutput` 행과 같은 수량의 `ConsignedOutput` 행이 있는 손으로 만든 기간: `market_output == 100 << 16`.
  - `a_subsidy_changes_no_gdp_line`: `Subsidy` 기록과 `ProductSubsidy` 관측을 넣음: `gdp()`는 같고 `memo.subsidy_paid`와 `memo.product_subsidy`가 그만큼 오릅니다.
  - `public_wages_raise_gdp_by_their_cost`: `BankReserve`가 준 `Wage` 50을 기간에 넣음: `gdp()`가 `50 << 16`만큼 오르고 `income.public_wages`도 같은 만큼 오르며 `income.retained_and_margin`은 그대로입니다.
  - `an_unpriced_input_is_shown_as_input` (금액이 없는 `StoredInput` 10단위가 있는 손으로 만든 기간: `intermediate` 0, `unpriced_input_units` 10, `unpriced_output_units` 0).
  - `the_wage_source_lines_change_no_gdp_line` (출처별 네 줄의 행만 넣음: `production`과 `income`이 같음).
  - `a_facility_wage_moves_income_only`: `Facility`가 준 `Wage` 50: `gdp()`는 같고 `income.wages`가 `50 << 16`만큼 오르고 `income.retained_and_margin`이 같은 만큼 내립니다.
  - `world_gdp_is_the_sum_of_continent_gdp_at_reference_rates`: `Production`의 각 줄을 행 자신의 `reference_q16`으로 환산해 대륙별로 더하면 세계의 줄과 같습니다.
  - `a_state_enterprises_profit_is_counted_once`: `Facility → Group`(국영 기업) 10과 `Group → BankReserve` 10: `income.dividends == 10 << 16`, `memo.company_dividends == 10 << 16`.
  - `a_dividend_handed_on_by_households_is_counted_once`: `Facility → Households` 10과 `Households → Player` 4: `income.dividends == 10 << 16`, `memo.passed_on_dividends == 4 << 16`.
- [ ] **2단계:** 실행해 실패를 봅니다. **3단계:** 구현합니다.
- [ ] **4단계: 보고.** 3년 프리 실행의 `Scope::World`에 대해 (긴 게이트, 사용자의 승인 필요): 해마다 `Production`, `Income`, `Memo`의 각 줄과, 맞추는 줄의 GDP 대비 퍼밀. 참고용이며 어떤 테스트도 여기서 숫자를 가져오지 않고, 맞추는 줄에 한계를 두는 테스트도 없습니다. GDP 안에 머문다는 것은 경제적 기대입니다. 나쁜 해에는 임금과 배당이 산출보다 클 수 있습니다.
- [ ] **5단계:** 통과. 커밋합니다.

### 작업 11: 실질 GDP와 디플레이터

**파일:** 신규 `src/stats/macro_accounts/real.rs`. 수정 `src/stats/series.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferencePrices {
    pub good_q16: BTreeMap<i32, i64>, // good-grade -> reference coins per unit, raw Fx
    pub rate: Vec<i64>,               // by continent: reference coins per local coin in year 2, raw Fx
}
impl ReferencePrices {
    pub(crate) fn from_reference_year(year: &ProductionPeriod, nodes: &NodeTable) -> Self;
    pub fn is_set(&self) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Real {
    pub gdp: i128,            // Q16 of the scope's reference-year coins (local below the world)
    pub goods_deflator: Fx,   // nominal goods output / real goods output (gross)
    pub deflator: Fx,         // nominal GDP / real GDP
}
pub fn real(period: &ProductionPeriod, nominal: &Production, prices: &ReferencePrices, nodes: &NodeTable, scope: Scope) -> Option<Real>;
pub fn real_goods_output(period: &ProductionPeriod, prices: &ReferencePrices, nodes: &NodeTable, scope: Scope) -> Option<(i128, i128)>; // (nominal, real), Q16 of the scope's coins
```

기준 가격 **[Planner]** (C2, S6). 기준 연도는 CPI 장바구니의 해인 2년 차입니다. 행마다 현지 동전과 기준 동전 금액이 모두 있는 2년 차 연간 생산 기간에서 얻으므로 (`production_accounts.rs:271-284`), 가격 증거도 환율 계열도 필요 없습니다.

- `good_q16[g]` = 2년 차 세계의 그 재화 `FacilityOutput`과 `HomeOutput` 행에서 `Σ reference_q16 / Σ (quantity − unpriced_quantity)`. 가격이 있는 산출이 없는 재화는 네 투입 분류에서 같은 식으로 얻습니다. 둘 다 없으면 그 재화에는 기준 가격이 없습니다.
- `rate[c]` = 2년 차 그 대륙의 재화 산출 행에서 `Σ reference_q16 / Σ local_value`. 산출 금액으로 가중한 그해의 환율입니다. 2년 차에 산출이 없는 대륙에는 환율이 없고, 그 대륙의 범위에는 실질 수치가 없습니다.

2년 차를 마감할 때 `close_period`에서, 그 마감의 수치를 계산하기 전에 한 번 정하고 `StatsSeries`에 저장합니다. **규칙 (S5):** 마감할 때 `is_set()`이면, 그리고 그때에만 그 기간에 실질 수치가 있습니다. 그래서 1년 차와 2년 차 1~3분기에는 없고 나중에도 채우지 않습니다. 2년 차 4분기, 2년 차 연간, 그 뒤의 모든 기간에는 있습니다.

실질 GDP, 이중 디플레이션:

1. 기준 가격이 있는 재화 행 (`FacilityOutput`, `HomeOutput`, 네 투입 분류): 기준 동전으로 `R = Σ (quantity − unpriced_quantity) × good_q16`. 세계의 실질 금액은 `R`입니다. 대륙 `c`에 있는 범위에서는 `i128`로 `R × ONE / rate[c]`이며 합계에서 한 번만 나눕니다. 그 범위의 2년 차 현지 동전입니다.
2. `nominal_goods`와 `real_goods`는 1번 가운데 그 범위의 재화 **산출** 행의 명목 금액과 실질 금액입니다. `nominal_goods`는 세계보다 아래에서는 행의 `local_value << 16`, 세계에서는 `reference_q16`입니다. `goods_deflator = nominal_goods / real_goods`는 발표용입니다. 부가가치의 디플레이터가 아니라 총산출의 디플레이터입니다 (S7). 부가가치는 0에 가까울 수 있어 그 디플레이터에는 한계가 없습니다.
3. 나머지 모든 줄 (`TransportOutput`, `FacilityHaul`, 정부, 건설, 그리고 기준 가격이나 가격이 없는 재화 행)은 검사하는 곱셈으로 `i128`에서 `nominal × real_goods / nominal_goods`입니다. 반올림된 `goods_deflator`로 나누지 않습니다.
4. `real.gdp` = 실질 산출 줄 − 실질 중간투입 줄. **마지막 환산은 없습니다** (리드 2026-12-23). 세계보다 아래에서는 1~3번의 모든 수치가 처음부터 현지 동전이므로, 환율이 바뀌어도 실질 줄은 움직이지 않습니다. `deflator = nominal.gdp() / real.gdp`.

**세계보다 아래에서 디플레이터의 수준 (4차 검토).** 재화의 기준 가격은 세계 평균입니다. 그래서 기준 연도에 재화 디플레이터가 1인 것은 세계뿐입니다. 대륙, 국가, 지역의 값은 그 범위의 **상대 가격 수준**(그해 환율로 본 현지 가격을 세계 가격으로 나눈 값)입니다. 결함이 아니라 의미 있는 수치이며, 시간에 따른 변화와 수량 방정식 점검에서는 사라집니다. 행 이름에 적습니다 (작업 13).

기준 가격이 없을 때, 그 범위의 대륙에 환율이 없을 때, `nominal_goods`나 `real_goods`가 0보다 크지 않을 때, 검사하는 곱셈이 넘칠 때, `real.gdp`가 0보다 크지 않을 때, 두 디플레이터 가운데 하나가 원시 `Fx`로 0이거나 담기지 않을 때는 `None`입니다.

- [ ] **1단계: 실패하는 테스트** (U):
  - `the_reference_year_revalues_to_itself`: 2년 차 `Scope::World`에서 원시 단위로 `0 <= nominal_goods − real_goods < Q`이며, `Q`는 재화 전체에서 가격이 있는 수량의 합입니다. 단가는 저마다 원시 1단위 미만으로 버림한 뒤 수량을 곱하기 때문입니다. 기준 가격을 산출 행에서 얻은 재화만 들어가며, 가격이 있는 산출이 있는 재화는 모두 그렇습니다.
  - `below_the_world_the_reference_year_shows_the_relative_price_level`: 환율이 모두 1인 대륙 둘, 재화 하나, 2년 차에 6으로 10단위와 4로 10단위이므로 기준 가격은 5: 재화 디플레이터가 원시 1단위 이내로 1.2와 0.8, 세계는 1입니다. 3년 차에 모든 가격이 두 배이면 2.4와 1.6입니다.
  - `real_gdp_does_not_move_with_the_price_level`: 수량이 같고 모든 금액이 두 배인 손으로 만든 두 기간은 `real.gdp`가 같고 디플레이터가 원시 1단위 이내로 두 배입니다.
  - `twice_the_quantities_double_real_gdp`: 기준 연도보다 모든 수량과 금액이 두 배: `real.gdp`가 두 배, `deflator`는 그대로입니다.
  - `real_figures_begin_exactly_when_the_prices_are_set` (검토 초점 3): 픽스처 3년: 1년 차와 2년 차 1~3분기는 `None`, 세계의 2년 차 4분기, 2년 차 연간, 그 뒤 모든 기간은 `Some`.
  - `world_real_goods_output_is_the_sum_of_the_continents`: 대륙마다 `real_goods`에 `rate`를 곱하고 `ONE`으로 나누어 더한 값은 세계보다 원시 단위로 `Σ (rate[c] / ONE + 1)` 미만으로 작고, 결코 크지 않습니다 (대륙마다 한 번 나누기 때문). 모든 대륙에 환율이 있는 손으로 만든 기간에서 확인합니다.
  - `an_exchange_rate_moves_no_real_line_below_the_world`: 대륙 하나, 2년 차 환율 2, 그 기간의 환율 3, 두 해 모두 현지 가격 5인 재화 10단위와 `TransportOutput` 20: `goods_deflator`와 `deflator`가 1이고 `real.gdp == 70 << 16`입니다. 비율에 기준 동전을 쓰면 디플레이터가 1.5가 됩니다.
  - `a_service_line_is_deflated_by_the_gross_goods_deflator`: 재화 산출이 200이고 기준 금액이 100, `TransportOutput`이 50인 손으로 만든 기간: 실질 운송은 25입니다.
  - `an_empty_scope_and_a_scope_without_a_rate_have_no_real_figure` (검토 초점 5).
  - `a_deflator_of_zero_gives_no_real_figure` (실질 재화 산출은 0보다 큰데 명목 금액이 0일 때, 그리고 비율이 2⁻¹⁶보다 작을 때: `None`, 패닉 없음).
  - `a_good_without_a_reference_price_is_deflated_not_dropped`: 그 명목 금액에 `real_goods / nominal_goods`를 곱한 값이 `real.gdp`에 들어 있습니다.
- [ ] **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 12: 화폐, 유통속도, 실질 잔액과 실질 이자

**파일:** 신규 `src/stats/macro_accounts/money.rs`. 수정 `src/stats/price_index.rs`(2년 차 장바구니 지수를 숫자로 주는 `pub(super) fn`).

**인터페이스 (제공):**

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuantityCheck {                  // raw Fx; change on the period before. Filled by Task 14
    pub dln_m: i64, pub dln_v: i64, pub dln_y: i64,
    pub dln_p_deflator: i64, pub residual_deflator: i64,          // dln_m + dln_v − dln_p − dln_y
    pub dln_p_cpi: Option<i64>, pub residual_cpi: Option<i64>,    // the gap of the two price measures
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Money {
    pub m0_mean_q16: Option<i128>,          // continents and the world only
    pub m1_mean_q16: i128, pub m2_mean_q16: i128,
    pub velocity: Option<Fx>,               // GDP_nominal / mean(M1); None when M1 is not above 0 or the ratio does not fit i64
    pub cambridge_k: Option<Fx>,            // mean(M1) / GDP_nominal; None when GDP is not above 0 or the ratio does not fit i64
    pub real_balances_q16: Option<i128>,    // mean(M1) × 10000 / CPI (year-2 basket)
    pub check: Option<QuantityCheck>,       // None until Task 14
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RealRates { pub inflation: Fx, pub loan_nominal: Fx, pub loan_real: Fx, pub bond_nominal: Option<Fx>, pub bond_real: Option<Fx> }
pub fn money(totals: &RegionalTotals, weeks: u32, gdp_nominal: i128, cpi: Option<i128>, has_issuer: bool) -> Money;
pub fn real_rates(inflation: Option<Fx>, loan: Fx, bond: Option<Fx>) -> Option<RealRates>; // (1 + i) / (1 + π) − 1; None without inflation or when 1 + π is not above 0
```

출처는 모두 마감 턴에 읽습니다 (S10). 화폐 평균은 작업 4의 것입니다. CPI는 `price_index`의 2년 차 장바구니 지수입니다. 인플레이션은 마감 때 서 있는 대륙의 `FinanceState::published_inflation`입니다 (`src/agents/finance.rs:126`: 지난 새해의 수치, C11). **`published_year`가 −1인 동안에는 없습니다** (`finance.rs:122,184`). 그때 저장된 0은 인플레이션 수치가 아니므로 `RealRates`는 `None`입니다. 세계의 인플레이션과 채권 이율은 값이 있는 대륙들을 기준 동전으로 환산한 `m1_mean_q16`으로 가중한 평균입니다. 대출 이율은 국가의 `FinanceState::loan_rate`입니다 (`finance.rs:111`. 대륙과 세계는 국가들을 `m1_mean_q16`으로 가중한 평균). 채권 이율은 그 대륙의 `RateHistory::lowest`입니다 (작업 8). `RealRates`는 국가, 대륙, 세계에 만듭니다. 분기의 유통속도는 분기 값이고 (분기 GDP를 분기 평균 M1로 나눔), 연간은 연 값입니다. M1과 M2는 그 범위에 자리한 잔액의 합이며 (C14), M0는 통화별입니다. 둘은 대륙과 세계에서만, 작업 4에서 서로 맞춰 봅니다.

유도한 허용 오차: `velocity`는 2⁻¹⁶에서 버림하므로 `velocity × M1`은 GDP보다 `M1 × 2⁻¹⁶` 미만으로 작습니다. `k × V`는 1보다 `(k + V) × 2⁻¹⁶` 미만으로 작습니다.

- [ ] **1단계: 실패하는 테스트** (U):
  - `velocity_times_money_is_nominal_gdp`: 손으로 만든 쌍 (3, 7), (10⁹, 3), (1, 10¹²)와 픽스처의 모든 범위에서 `0 <= gdp − ((i128::from(velocity.raw()) * m1_mean_q16) >> 16) <= (m1_mean_q16 >> 16) + 1`.
  - `k_is_the_inverse_of_velocity`: `(ONE − k × V).raw()`가 0과 `((k.raw() + V.raw()) >> 16) + 2` 사이입니다.
  - `m2_is_at_least_m1`.
  - `no_m0_below_a_continent` (`has_issuer`가 거짓: `m0_mean_q16`은 `None`, M1과 유통속도는 `Some`. 검토 초점 4).
  - `velocity_is_absent_when_money_is_zero_and_k_when_gdp_is_zero` (검토 초점 5).
  - `a_ratio_that_does_not_fit_is_absent` (원시값 M1 1과 GDP 10¹⁵: `velocity`는 `None`, `k`는 `Some`. `k`는 반대로).
  - `no_real_rate_before_the_first_publication` (`published_year`가 −1: `rates`는 명목 이율과 같은 값이 아니라 `None`), `no_real_rate_when_prices_fell_to_nothing` (π = −1: `None`).
  - `real_balances_halve_when_the_index_doubles`.
  - `fisher_is_exact_at_zero_inflation` (`loan_real == loan_nominal`), `the_real_rate_is_negative_when_inflation_exceeds_the_rate`, `the_real_rate_falls_as_inflation_rises` (인플레이션 셋, 계속 내려감).
- [ ] **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 13: 저장소, 하나뿐인 읽기 함수, 통계청 표, 뷰

**파일:** 수정 `src/stats/macro_accounts.rs`, `src/stats/aggregate.rs`, `src/stats/office.rs`, `src/stats/series.rs`, `src/stats/save.rs`, `src/stats/save/series.rs`, `src/views.rs`. 신규 `src/views/statistics.rs`.

**인터페이스 (제공):**

```rust
// macro_accounts.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroFigures {
    pub production: Production, pub income: Income, pub memo: Memo,
    pub real: Option<Real>, pub money: Money, pub rates: Option<RealRates>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MacroPeriod { pub year: i32, pub quarter: u8, pub by_scope: BTreeMap<Scope, MacroFigures> }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroStore { quarters: VecDeque<MacroPeriod>, yearly: VecDeque<MacroPeriod> } // 4 and 10; fields private
pub(crate) fn close_period(ctx: &mut SimContext);
/// The one read path: the office table, the view and every later NPC reader.
pub fn published(ctx: &SimContext, scope: Scope, period: Period) -> Option<&MacroFigures>;

// office.rs: Table gains Gdp and MoneyVelocity
// views/statistics.rs
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroView { pub year: i32, pub quarter: u8, pub lines: Vec<MacroLineView> }
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroLineView { pub key: &'static str, pub value: String, pub unit: &'static str } // coins | permille | ratio_q16
pub fn macro_release(ctx: &SimContext, scope: Scope, period: Period) -> Option<MacroView>;
```

`close_period`는 `finish_turn`의 분기 구간에서 `stats_history.push`와 `statement_history::close` 뒤에(`aggregate.rs:1113-1114`) 이름 `quarter_close/macro`로 한 번 부릅니다. 순서: H2와 H3의 점과 H6의 분기 (작업 2, 7, 8의 호출을 여기로 옮김). 2년 차 마감에는 기준 가격. `production_evidence.quarters`, `stats_series.boundary.quarters`, `regional_evidence.quarters`의 마지막 항목에서, `regional_evidence`의 모든 범위에 대한 그 분기의 수치. 4분기 뒤에는 세 `yearly` 고리에서 그해의 수치.

**`MacroStore`의 직렬화**는 `src/stats/macro_accounts.rs`에서 타입 옆에 `impl Wire for MacroStore`로 둡니다. 필드가 그 모듈에만 보이기 때문입니다. 그러려고 `trait Wire`(`save.rs:573`)를 `pub(in crate::stats)`로 바꿉니다. 그 안의 타입들은 필드가 열려 있으므로 직렬화를 `save/series.rs`에 둡니다.

`published`는 읽을 수 있는 주를 `Period::published`와 같이 계산하고 (`office.rs:44-49`. 그 계산을 `fn released(period, completed_weeks, lag) -> bool` 하나로 옮겨 두 곳에서 씀), 저장된 수치나 `None`을 줍니다. `office_table`은 플레이어에 대한 `can_receive_scope` 확인을 유지합니다. `Table::Gdp`와 `Table::MoneyVelocity`는 `published`로만 만듭니다. `TableView`는 바꾸지 않습니다 (`i128` 행). 없는 수치는 행을 빼고, 맞추는 줄은 행 이름에 적습니다. 표는 원시 Q16을 담으므로 `Table::Gdp`의 열 이름은 `office.rs:289`처럼 "Q16 주화"입니다. 동전 금액이 아닌 행(유통속도, `k`, 디플레이터)은 행 이름에 단위를 적습니다. `TableView`에는 주석이 없으므로, 세계보다 아래에서는 디플레이터의 행 이름에 뜻도 적습니다: "GDP 디플레이터 (Q16, 2년 차 세계 평균 가격 = 1, 지역 간 가격 차이 포함)". 출처별 네 줄은 공공 임금 아래에 그 일부로 적습니다. `macro_release`는 `published`의 수치를 글자로 바꿀 뿐 아무것도 계산해 넣지 않습니다. 값은 정수 동전의 십진 문자열이며(Q16 반올림) `tests/js_safe_integers.rs`를 따릅니다. `web/src/sim/types.ts`의 클라이언트 타입은 이 작업 뒤 빌더가 아니라 Claude가 씁니다.

- [ ] **1단계: 실패하는 테스트** (I) `tests/stats_series.rs`, 따로 적지 않으면 프리 월드, 시드 1, `statistics.publish_lag_weeks` 2:
  - `a_period_is_not_readable_before_the_lag`: `E`가 1분기의 마감 턴일 때, `published`는 턴 `E`와 `E + 1` 뒤에는 `None`이고, `Period::published`가 그 분기의 `QuarterStats`를 처음 주는 턴부터 `Some`입니다. 둘은 같은 턴에 바뀝니다.
  - `the_view_and_the_table_show_what_was_published`: 모든 범위와 읽을 수 있는 기간에서 `macro_release`의 동전 줄을 다시 숫자로 읽으면 `published`의 수치를 동전 정수로 반올림한 값 `(v + 32768) >> 16`과 같고, `office_table(.., Table::Gdp)`의 각 행은 반올림하지 않은 원시 Q16 수치와 같습니다.
  - `a_save_between_close_and_release_changes_nothing` (검토 초점 2): 턴 `E` 뒤에 저장하고 불러옴: `published`는 여전히 `None`. 읽을 수 있는 턴까지 진행하면 저장하지 않은 실행의 수치와 같습니다.
  - `the_figures_are_in_the_save`: 읽을 수 있는 턴에 `저장 → 불러오기`를 한 뒤, 한 턴도 진행하지 않고 `published`가 같은 수치를 줍니다.
  - `lag_zero_is_readable_from_the_turn_after_the_close`.
  - `the_year_is_the_sum_of_its_quarters_for_flow_lines`: `market_output`, `own_account`, `government`, `construction`, `intermediate`, `wages`, `dividends`에서 그해의 수치가 네 분기의 합과 같습니다 (둘 다 저장됨. 연간은 연간 고리에서, 분기는 분기 고리에서 계산함).
  - `the_published_income_lines_close_on_gdp_exactly`: 저장하고 불러온 뒤 `office_table(.., Table::Gdp)`에서 소득 여섯 행의 합이 생산 기준 GDP 행과 나머지 없이 같습니다. 읽을 수 있는 모든 기간과 범위에서 확인합니다. 그래서 표는 반올림한 동전이 아니라 원시 Q16 합계를 보여 줍니다.
  - `the_figures_carry_the_rates_of_the_close`: 마감 다음 턴에 한 국가의 `loan_rate`를 바꿈: 마감한 기간에 저장된 `rates`는 움직이지 않습니다 (S10).
- [ ] **2~4단계:** 실패, 구현, 작업 1의 두 테스트와 함께 통과. 커밋합니다.

### 작업 14: 수량 방정식 점검과 H9, 오쿤 적률 (`fxmath` 필요)

**파일:** 신규 `src/stats/series/okun.rs`. 수정 `src/stats/macro_accounts/money.rs`, `src/stats/macro_accounts.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
// money.rs
pub fn quantity_check(now: (&Money, &Real, i128), before: (&Money, &Real, i128), cpi: Option<(i128, i128)>) -> Option<QuantityCheck>; // (.., nominal GDP)

// okun.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OkunMoments {            // Q32, by `moments::step` and `moments::product`
    pub mean_du: i64, pub mean_gap: i64, pub cov: i64, pub var_gap: i64,
    pub last_unemployment: i64, pub trend_ln_y: i64, pub years: u8,
}
impl OkunMoments {
    pub(crate) fn observe_year(&mut self, unemployment: Fx, real_gdp_q16: i128, lambda_year: Fx);
    pub fn coefficient(&self) -> Option<Fx>; // cov / var_gap; None under 3 years or when var_gap is 0
}
pub type OkunBook = BTreeMap<Scope, OkunMoments>;
```

수량 방정식 점검: `dln_m = ln M1 − ln M1_before` 등이며, `V = GDP_nominal / M1`, `P = GDP_nominal / Y`이고 `ln`은 저장된 수치에 대해 구합니다. 두 기간 가운데 하나라도 실질 수치, 화폐, 양의 GDP가 없거나, 저장된 `V`나 `P`가 원시 `Fx`로 0이면 `None`입니다. 로그로 보면 `V`와 `P`의 정의 때문에 `M·V = P·Y`가 성립하므로, 디플레이터 잔차는 반올림만 잽니다. 이것이 설계의 점검(9절)이며, 코드가 다른 기간이나 범위의 수치를 쓰면 실패합니다. CPI 잔차는 두 물가 지표의 차이이며, 보고할 뿐 단언하지 않습니다. `close_period`가 같은 고리의 앞 기간으로 `money.check`를 채웁니다.

H9, 연 마감 때 실질 GDP가 있는 범위마다: `u = 1 − employment_bps / 10000`(그해의 지역 합계), `gap = ln Y − trend_old`, `trend ← λ·trend + (1 − λ)·ln Y`(첫해에는 `trend = ln Y`, `gap = 0`). 둘째 해부터 `du = u − last_unemployment`를 구하고, 평균, 공분산, `var_gap`을 H6처럼 Q32로, 새 평균에서 잰 편차로 갱신합니다. 한 해의 `du`와 `gap`은 0.01쯤이고 그 곱은 원시 `Fx`로 일곱 단위쯤입니다.

- [ ] **1단계: 실패하는 테스트** (U):
  - `the_quantity_check_closes_with_the_deflator`: 점검 값이 있는 모든 범위와 기간에서 원시값으로 `residual_deflator.abs() <= 8 × 16 + Σ (65536 / x.raw() + 1)`이며, `x`는 두 기간의 `V`와 `P`입니다. `ln` 여덟 번이 각각 2⁻¹²(원시 16)이고, 저장된 비율 `x`를 2⁻¹⁶에서 버림하면 그 `ln`이 `1 / x.raw()` 미만으로 움직이기 때문입니다. 고정된 256은 `V`가 작으면 실패합니다.
  - `a_check_built_from_the_wrong_period_does_not_close`: `quantity_check`에 `before`를 두 번 주면 모든 변화가 0입니다. GDP가 다른 범위의 `now`를 주면, 섞인 호출의 잔차가 허용 오차보다 크다고 단언합니다 (위의 단언이 실패할 수 있음을 보임).
  - `no_check_in_the_first_period_with_real_figures`.
  - `a_steady_economy_has_zero_gap_and_no_coefficient`, `unemployment_that_rises_as_output_falls_gives_a_negative_coefficient` (손으로 만든 6년 계열), `no_coefficient_under_three_years`, `a_small_okun_slope_is_recovered` (`cov`와 `var_gap`을 직접 갱신하는 12년, `gap`이 0.01과 −0.01을 번갈고 `du = −gap / 2`: 계수가 −0.5에서 1/20 이내).
- [ ] **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 16: 게이트와 문서

- [ ] **1단계:** (I) `no_float_in_the_new_statistics_code`: `src/stats/series/`와 `src/stats/macro_accounts/` 아래 모든 `.rs` 파일, 그리고 `src/stats/series.rs`와 `src/stats/macro_accounts.rs`를 읽고 `f32`나 `f64`가 있으면 실패합니다. (`src/stats/`의 기존 파일은 시간 측정과 테스트에 `f64`를 쓰므로 검사하지 않습니다, `save/deferred.rs:133-134`.) (I) `two_runs_of_one_seed_publish_the_same`(두 번 만들어 5분기: 모든 `published` 수치가 같음)과 `figures_are_equal_with_one_and_four_workers`.
- [ ] **2단계:** `agent-rules.md` 4절의 푸시 전 게이트를 규칙 13의 명령 없이 실행하고, 그 대신 두 실행의 임시 기록 비교를 돌립니다. 모든 해시가 같아야 합니다. 출력과 픽스처 실패 목록(기준 커밋에서 이미 실패, 버전 25 때문에만 실패)을 적습니다. 커밋된 게이트는 여기가 아니라 M3 합류에서 다시 기록한 뒤에 돌립니다.
- [ ] **3단계:** 프리 월드 3년 뒤 `stats.history` 섹션 크기를 이 패키지 전후로, 부분별(H1, H8, 나머지)로 보고하고, 전체 규모 월드의 0턴 시장 셀 수와 섹션 크기를 보고합니다 (빌드만, 실행 없음). 리드가 이것을 보고 H6과 H8이 지역 범위를 유지할지 정합니다.
- [ ] **4단계:** `Docs/GDD/02_Data_Formats.md`에 `stats.history` 버전 25와 새 부분을 적습니다. `Docs/GDD/systems/SYS_BANKING.md`에 새 통계청 표 둘과 이 계획의 경계 표를 적습니다.
- [ ] **5단계 (사용자 승인이 있을 때만):** "턴당 예상 비용"의 프로브 이름을 보기 위한 전체 규모 1년 계측 실행 한 번.

---

## 설계 9절의 테스트가 도는 곳

| 설계의 점검 | 테스트 | 작업 |
|---|---|---|
| 세계 범위에서 GDP 세 방식 일치 | **설계대로는 아닙니다.** 생산과 소득은 만드는 방법상 같으므로 (맞추는 줄 하나) 테스트가 아닙니다. 임금, 배당, 건설은 분기 집계와, 생산자 경계는 엔진 자신의 합계와 대조합니다. 발표된 소득 줄은 정확히 맞습니다 (작업 13). 지출은 만들지 않습니다 | 9b, 10, 13 |
| 수량 방정식 잔차가 반올림 이내 | `the_quantity_check_closes_with_the_deflator`, `a_check_built_from_the_wrong_period_does_not_close` | 14 |
| 유휴 사유 합이 1000퍼밀 | `idle_shares_sum_to_1000`, `every_capacity_week_ran_or_has_one_reason` | 5 |
| `HHI ≤ 1000000` | `one_seller_has_hhi_one_million`, `four_equal_sellers_have_hhi_250000` | 6 |
| 저장·불러오기 뒤 같음 | `the_section_is_the_same_after_save_and_load`, `the_figures_are_in_the_save` | 1, 13 |
| 같은 시드 두 번 실행이 같음 | `two_runs_of_one_seed_give_one_section`, `two_runs_of_one_seed_publish_the_same` | 1, 16 |
| 저장에 D 등급 값 없음 | `no_float_in_the_new_statistics_code` | 16 |
| 발표가 뷰에 보이는 것과 같음 | `the_view_and_the_table_show_what_was_published` | 13 |
| SFC 잔차 0 | 유지, 손대지 않음 | - |
| 피셔 지수가 라스파이레스와 파셰 사이 | S7, 이 패키지 밖 | - |

## 이 패키지에 없는 것

**지출 기준 GDP (S3)** 와 그에 따른 세 방식 대조: 아래의 뒤 패키지. S7~S18, F1~F17, 모든 의사결정 사용 (설계 구현 단계 3의 후반, 4, 5), `fxmath` 자체 (단계 1, 브랜치 `claude/fxmath`), 은화 전환 (설계 12절), 클라이언트의 통계 창. **발표 시점 둘은 그대로 둡니다** (리드 2026-12-22): `finance_system::publish`는 연간 금융 수치를 새해에 시차 없이 계속 발표하고, 이 패키지의 수치는 통계청 시차 2주를 따릅니다. **채권 시장 없음**: H3은 적용 이율이며 시장 수익률이 아닙니다.

### 패키지: 지출 기준 GDP와 그 기록 [User 12-23]

사용자는 지출 기준 GDP를 뒤의 별도 패키지로 원합니다. 여기의 어떤 작업도 이 GDP나 그 기록을 만들지 않으며, 아래 목록이 그 패키지의 시작점입니다. 항등식은 `생산 = 최종 판매 + 생산 가치로 본 재고 변화 + 산출의 부패 − 매매 차익`입니다 (부패는 양수, 매매 차익은 음수로 들어갑니다: B2). 맞추기용 줄 없이 만들려면 엔진이 지역과 기간별로 다음을 기록해야 합니다.

- 구매자 부문별 최종 판매를 재화별 **수량**과 금액으로, 그리고 판매자가 그 재화를 만들었는지 샀는지 (재화 레인에는 분류별 금액만 있습니다, C1).
- 상인이 판 재화의 **판매 수량에 대한 원가** (로트에는 원가가 있지만 기간 합계는 없고, 분개장은 마감 때 보관소로 넘어갑니다).
- 모든 보유자의 분기 말 **생산 가치 기준 재고**: 집단이 있는 시장 로트와 없는 로트, 창고, 화물, 운송 중 재화를 국가와 지역별로 (`market_inventory`는 집단과 대륙별이고 집단이 없는 로트를 건너뜁니다).
- 산출의 부패와 그 밖의 손실을 **만들 때의 가치**로 (손실 증거는 손실 시점의 기준 동전입니다).
- 가정 잉여를 **먹은 것, 상한 것, 판 것**으로 나눈 기록 (지금은 위탁하지 않은 부분이 "먹었거나 상함"입니다, `purses_systems.rs:297-298`).
- 범위의 경계를 넘는 재화를 경계에서의 가치로, 세계보다 작은 범위의 수출과 수입을 위해.

## 다른 작업선

- **국채 계획** (`origin/claude/state-bond-plan`, `2026-12-22-state-bond-tax-anticipation.md`, 규칙 A2). 그 세금 목록에 `RoadToll`이 있어야 합니다. `receipt_class`가 이 종류를 `Tax`로 분류하고, `every_kind_has_a_decided_class`의 집합에도 들어가야 합니다. 그러지 않으면 예상 수입과 그에 따른 담보와 여유가 통행료만큼 줄어듭니다. 그 계획의 "Other lanes"에도 이미 적혀 있습니다. `receipt_class`에는 `_` 갈래가 없으므로, 나중에 합류하는 쪽은 이 종류를 분류해야 컴파일됩니다.
- **저장 번호.** 그 계획이 47(`CrownGrant`)을 씁니다. 나중에 합류하는 쪽이 다음 빈 번호를 씁니다. 빈 번호가 남으면 그 계획의 테스트 `every_kind_has_a_decided_class`는 처음 실패하는 번호에서 멈추지 말고 모든 번호를 시도해야 합니다.
- **`STATS_VERSION`.** 그 계획도 25로 올릴 수 있습니다. 나중에 합류하는 쪽이 26을 씁니다.

## 자체 검토

- 설계 반영: H1과 H6 작업 7, H2 작업 2, H3 작업 8, H4 작업 3, H5 작업 5, H7과 H8 작업 6, H9 작업 14, 저장 단계 작업 1, S1과 S4 작업 9, 9b, 10, S2 작업 11, S5와 S6 작업 12와 14, 발표와 시차 작업 13. **S3은 다루지 않습니다** (뒤의 패키지).
- 검토 반영: B1~B7, S1~S12, 사소한 지적마다 "검토로 바뀐 것"에 작업을 적은 행이 있습니다. 2차부터 4차까지의 항목은 "2차 검토: 답", "3차 검토: 답", "4차 검토: 답"에 있습니다.
- H4와 H7은 상태를 더하지 않고, H8과 통화 지표는 이미 있는 기록 안에 둡니다 (C5, C7, C8). 설계 4절의 문구("모두 추가")와는 다르지만 그 취지를 따릅니다.
- 타입 순서: `Ring`(2)이 `RateHistory`(8)보다 앞, `PeriodRows`(1)와 `BoundaryLine`(9)이 `BoundaryFlows`(9b)보다 앞, `moments::step`(7)이 `OkunMoments`(14)보다 앞, `Production`, `Income`, `Memo`(10), `Real`(11), `Money`, `QuantityCheck`, `RealRates`(12)가 `MacroFigures`(13)보다 앞입니다. `Real`에 derive가 있습니다. `OwnerChange.goods`와 `group_row`의 레인은 작업 6에서, 작업 7이 `seller_units`를 읽기 전에 생깁니다.
- 다시 쓰면서 검토 밖에서 찾은 것: 제출된 재무제표에 이익 줄이 없어 유보 이익과 유통 마진이 맞추는 줄 하나입니다 (C18). 회사 사이의 배당은 두 번 세게 됩니다. 귀족과 플레이어가 주는 임금 뒤에는 산출이 없습니다. 시설의 임금은 시설의 지역에 남아야 합니다.
- 이번 회차에 리드의 답과 별개로 찾은 것: H6의 공분산은 옛 평균에서, `ew_update`는 새 평균에서 편차를 재고 있어 모든 탄력성이 1.41배로 커질 뻔했습니다 (작업 7).
- C14를 정할 때 찾은 것: M0와 M1을 비교하지 않는 이유로 처음에 적은 내용이 틀렸습니다. 대륙과 세계에서는 둘이 같은 동전을 세므로, "단언하지 않음" 대신 정확한 확인을 넣었습니다 (작업 4).
- 4차 검토를 확인하면서 찾은 것: 명령 미리보기가 공공 임금의 표시를 남길 수 있었고 (작업 9b), H9에도 H1, H6과 같은 눈금 결함이 있었습니다 (작업 14).
- 이 계획이 확인하지 못한 것: 이 계획을 위해 엔진 코드를 쓰거나 시험하지 않았습니다. 임시 기록 비교는 기준 가격을 처음 정하는 2년 차 마감(작업 11) 전에 끝납니다. 그 코드는 `stats_series`에만 씁니다. 그 밖에 전체 규모에서 주당 분개 기록과 재화 기록의 수 (두 주간 순회), 테스트 픽스처에 외국 임금이나 외부 주주가 있는 무집단 시설이 있는지 (손으로 만든 테스트는 여기에 기대지 않습니다), 가계가 건넨 배당을 받은 회사가 다시 배당하는 일이 얼마나 있는지 (계정 규칙에서는 그런 이익을 최종으로 두 번 셉니다. 참고 줄 "넘겨준 배당"이 그 상한을 보여 줍니다).

## 리드와 사용자가 정한 것, 2026-12-22와 2026-12-23

| # | 사항 | 결정 | 반영한 곳 |
|---|---|---|---|
| 1 | 경계 | GDP 부분은 경계 표로 시작하고 이후 모든 작업이 이를 기준으로 합니다 | "GDP의 경계" |
| 2 | 세금과 보조금 | GDP는 기장된 시장 가격 그대로 `O − I`입니다. 세금과 보조금은 구분할 수 있는 곳에서 참고 줄로 보이고, 구분할 수 없는 곳은 계획에 적습니다 | 경계 표, 작업 9, 10 |
| 3 | 정부, 건설, 가정 산출 | 정부 산출은 비용(공공 임금)으로, 건설은 비용 기준 자가 자본 형성으로, 가정 산출은 생산에서 한 번 세고 소비에는 먹은 부분만 넣습니다 | 경계 표, 작업 10 |
| 4 | 지출 | 뭉뚱그린 줄이 필요하면 무엇을 기록해야 하는지와 함께 열린 질문으로 남깁니다. 생산, 소득, 실질 GDP, 화폐를 먼저 계획하고, 보유 손익이라는 이름의 맞추기 줄은 넣지 않습니다 | "이 패키지에 없는 것" |
| 5 | H3 | 설정 이율에 발행자의 가산금리를 더한 값, 이자를 붙이는 함수에서 읽음. C1이 합류했습니다 (4차 검토) | 작업 8 |
| 6 | 합류 | 한 번, 저장 버전 단계 하나로 | 공통 제약 |
| 7 | 테스트 | 모두 실패할 수 있어야 합니다 | 공통 제약, 모든 작업 |
| 8 | 지출 기준 GDP (두 번째 회차) | 이 패키지는 생산, 소득, 실질 GDP, 디플레이터, 화폐만 만듭니다. 지출은 빠진 기록의 목록에서 시작하는 뒤의 별도 패키지로 만듭니다 [User 12-23] | "이 패키지에 없는 것" |
| 9 | 산출 행이 없는 서비스 | 지금은 이 경계를 받아들이고 주석에 적습니다. 상인이 낸 운임은 운송 산출에 남고, 귀족과 플레이어가 주는 임금은 참고 줄입니다 | "GDP의 경계" |
| 10 | 통행료 | 자체 종류를 두되 이름표만 바꿉니다 | 작업 8b, "다른 작업선" |
| 11 | 소득의 맞추는 줄 | 하나로 합친 줄이며 나머지입니다. 정확히 맞고 수치를 보고합니다. 한계를 두는 테스트는 없습니다 (2차 검토) | 작업 10, 13 |
| 12 | M0와 M1 (C14) | M1과 M2는 계정의 자리에서 액면으로, M0는 통화별로. 계정별 동전 기록은 없음. 둘이 같은 동전을 세는 대륙과 세계에서만 확인 | C14 주석, 작업 4, 12 |
| 13 | 연결된 외국 흐름 | 모든 경계 줄에서 지급자 쪽 기록으로 한 번만 셉니다 | "GDP의 경계", 작업 9 |
| 14 | 배당 | 부문이 아니라 계정으로 분류. `Households`가 지급한 배당은 넘겨준 것이며 참고 줄 | "GDP의 경계", 작업 9, 10 |
| 15 | 세계보다 아래의 실질 수치 | 처음부터 끝까지 현지 동전, 마지막 환산 없음 | 작업 11 |
| 16 | 소유 변경과 재화 | 같은 버전 25 아래에서 `OwnerChange`에 재화 위치를 넣고, `group_row`가 레인을 받음 | 작업 6 |
| 17 | 골든 게이트 | 기준 커밋의 임시 기록과 비교하는 것으로 바꿈. 커밋된 픽스처는 M3 합류 때 한 번 다시 기록 | 공통 제약, C13, 모든 작업 |
| 18 | 적률의 눈금 | 분산과 공분산을 `Fx`보다 촘촘한 눈금으로 (4차 검토) | 작업 7, 14 |
| 19 | 세계보다 아래의 디플레이터 | 상대 가격 수준이 들어 있음. 수치 옆에 적고 테스트 | 작업 11, 13 |
| 20 | 국가 지갑이 주는 임금 (4차 검토의 S4) | 가계에 주는 임금은 모두 정부 산출. 새 종류 없음, 경계 변경 없음, 출처별 참고 줄 [User 12-23] | "GDP의 경계", 작업 9b, 10 |
| - | 첫 회차에서 | `publish`는 그대로 둡니다. H6과 H8은 지역까지 범위별이며 크기 보고 뒤 리드의 승인이 있을 때만 줄입니다. `λ` 셋은 Draft 설정 키입니다. `fxmath` 이름은 그 브랜치를 따릅니다. "노동 없음"은 뺍니다 | 작업 1, 5, 7, 16 |

## 리드에게 남기는 열린 질문

없습니다.
