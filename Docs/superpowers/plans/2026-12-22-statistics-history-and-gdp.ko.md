# 통계 이력과 GDP 구현 계획

> 영문 원본: `2026-12-22-statistics-history-and-gdp.md`. 빌더는 영문본을 따릅니다. 이 문서는 사용자 검토용 한국어판이며, 두 문서가 다르면 영문본을 고친 뒤 이 문서를 맞춥니다.

날짜: 2026-12-22. 상태: **초안입니다. 리드가 2026-12-22에 열린 질문 여덟 개에 답했고 그 답을 반영했습니다 ("리드가 정한 것" 절). 사용자 승인 전입니다.**

**목표:** 새 이력 H1~H9를 저장 버전 한 단계와 함께 기록하고, S1~S6(생산·지출·소득 기준 GDP, 실질 GDP와 디플레이터, M0·M1·M2와 유통속도와 수량 방정식 점검, 실질 잔액과 실질 이자)을 정수 수치로 발표합니다. NPC와 플레이어는 같은 곳에서 같은 수치를 읽습니다.

**구조:** 새 이력은 통계 섹션의 기존 증거 옆(`WorldState`, 월드 해시 밖)에 `StatsSeries`라는 하나의 묶음으로 둡니다. 기존 기록이 이미 그 자료를 갖고 있으면, 그 기록의 필드나 읽기 함수로 만들고 사본을 따로 두지 않습니다. S1~S6은 기간마다 한 번, 통계청이 그 기간을 발표하는 턴에 한 함수가 계산해 `MacroRelease`로 저장합니다. 통계청 표, 뷰, NPC는 모두 하나의 읽기 함수를 거칩니다.

**기술:** Rust, `fes-core`·`fes-data`·`fes-sim` 크레이트, `cargo nextest`.

**설계 문서:** `Docs/superpowers/specs/2026-12-22-statistics-and-forecast-formulas-design.md` (2026-12-22 승인) 1~6절, 9절, 10절의 구현 단계 2와 3입니다. 앞선 설계 `Docs/superpowers/specs/2026-12-08-statistics-office-design.md`도 그대로 유효합니다. 빌더는 둘 다 읽습니다.

**기준:** `origin/claude/plan4a-impl`의 `64f948b9`. 아래 경로는 다른 폴더로 시작하지 않으면 `engine/fes-sim/` 아래입니다. 줄 번호는 기준 커밋에서 읽은 것입니다.

**표시:** **[Planner]** 는 설계가 말하지 않았거나 코드와 다르게 적은 곳에서 이 계획이 고른 것이며, 리드나 사용자가 고칠 수 있습니다. **[Draft]** 는 밸런싱 값입니다.

## 공통 제약

- **목적 규칙 (설계 7절).** NPC가 쓸 수 있는 수치는 발표된 수치이고, 플레이어는 같은 턴에 같은 수치를 봅니다. 이 패키지는 발표만 하고, 의사결정 사용은 넣지 않습니다. 여기서는 어떤 에이전트 코드도 `StatsSeries`나 `MacroRelease`를 읽지 않습니다.
- **엔진에는 G 등급만.** 이 패키지가 저장하는 값은 모두 `i64`, `i128`, 원시 `Fx`(Q47.16)입니다. `src/stats/`와 저장 파일에는 `f32`와 `f64`가 없습니다. 표시 전용 값(변화율, 문장)은 `src/views/statistics.rs`나 클라이언트에서 만들고 다시 읽히지 않습니다.
- **단위와 무관.** 어떤 상수도 금화나 은화를 가정하지 않습니다. 은화 전환은 설계 12절이며 이 패키지에 없습니다.
- **동작 변화 없음.** 동전이 움직이지 않고, 가격이 바뀌지 않고, 난수를 뽑지 않습니다. 작업마다 `fes-golden check`가 기록된 픽스처 그대로 통과해야 합니다. 어떤 작업이 픽스처를 바꾸면 멈추고 보고합니다.
- **저장.** `stats.history`는 버전 24에서 25로 한 번 올라갑니다 (작업 1). 옛 섹션은 지금처럼 거절합니다 (`src/stats/save.rs:226`, 사용자 2026-12-16: 변환 없음).
- **계산은 모두 합니다.** 표본 추출, 범위 생략, 시간을 아끼려고 수치를 빼는 일은 없습니다 (12-08 설계의 금지 목표).
- **테스트는 기계적으로.** 항등식, 한계, 결정성만 확인합니다. 기록된 숫자를 고정하지 않습니다. 새 테스트 파일은 `tests/main.rs`에 `mod` 줄이 필요합니다 (`Docs/superpowers/testing.md`).
- **공유 파일.** `src/agents/production/job.rs`, `src/agents/production/job/survey.rs`, `src/stats/save.rs`, `src/stats/aggregate.rs`, 설정 필드·기본값 파일, 두 `config.csv`는 다른 레인(계절, 종자 설립)도 씁니다. 작업 1, 4, 5는 같은 파일을 쓰는 레인이 시작하기 전에 커밋해 합류시키거나, 그 레인에 패치로 넘깁니다.
- 게이트와 긴 테스트는 `2026-12-14-plan4-execution.md` 1·2절을 따릅니다. 벤치, 긴 실행, 합류, 푸시는 매번 사용자 승인이 필요합니다. 작업 하나에 커밋 하나이며, 보고서는 `.superpowers/sdd/stats-history/task-N-report.md`에 씁니다.

## 검토 초점

설계가 함의하지만 9절이 시험하지 않는 입력입니다. 각 항목의 테스트는 적힌 작업에 있습니다.

1. **4주마다 가격을 고치는 시장.** 다섯 단계 중 셋은 매주 가격을 고치지 않습니다 (`fes-data/src/config/defaults.rs:7-27`: 주기 4, 4, 2, 1, 1). "주간" 가격 변화를 매주 읽으면 네 주 중 세 주는 0이 되고 분산이 틀립니다. H1은 셀이 실제로 가격을 고친 때에만 갱신하고 주 단위로 환산합니다. 작업 6.
2. **분기 마감과 발표 사이에 만든 저장.** 발표 수치는 마감 2주 뒤에 저장된 증거로 계산합니다. 그 사이에 저장하고 불러와도 같은 발표가 나와야 합니다. 작업 10.
3. **기준 연도가 생기기 전인 1·2년 차.** 실질 GDP, 디플레이터, 이를 쓰는 모든 줄은 2년 차 바구니가 생길 때까지 0이 아니라 "없음"입니다 (`src/stats/price_index.rs:71`). 작업 9.
4. **발행 주체가 없는 범위.** 국가와 지역에는 자체 동전 공급량이 없습니다 (`src/stats/regional.rs:17,121-128`). 그곳에서 M0는 없고 M1, M2, 유통속도는 그대로 발표합니다. 작업 11.
5. **어떤 범위에서 화폐나 생산이 0인 기간** (빈 지역). 유통속도, `k`, 디플레이터와 모든 비율은 "없음"이며, 0으로 나누거나 포화된 숫자가 나오지 않습니다. 작업 9, 11.

---

## 설계 문서 수정 필요 사항

설계가 "있다"고 적은 것을 기준 커밋의 코드에서 확인했습니다. 설계가 코드와 다른 곳에서는 이 계획이 코드를 따르고, 그 내용을 여기에 적습니다.

| # | 설계의 서술 | 코드 | 이 계획 |
|---|---|---|---|
| C1 | 3절: 재화 흐름이 (재화, 부문, 부문)별로 있음 | 레인 키는 재화의 **분류(category)** 이고, 금액만 있고 수량은 없습니다 (`src/stats/aggregate.rs:558,586`) | H6과 H8에는 재화별 수량과 금액이 필요합니다. 작업 5가 분기 집계에 넣습니다 |
| C2 | 3절, S2: 생산 계정에 "기준 가치"가 있고, 이를 기준 가격으로 매긴 가치로 읽음 | `reference_q16`은 **환율로 환산한** 기준 동전 금액입니다 (`src/stats/production_accounts.rs:283`). 불변가격 가치가 아닙니다 | 실질 가치는 `수량 × 그 재화의 기준 가격`입니다. 작업 9가 2년 차 기준 가격을 저장합니다 |
| C3 | 3절: 생산 계정이 (노드, 업종, 재화·등급)별 | 기장 위치는 **지역**(또는 상위 노드)입니다 (`src/stats/production_accounts.rs:262-263`) | 이 계획에서 가장 작은 범위는 어디서나 지역입니다 |
| C4 | H1: 셀마다 주간 로그 가격 변화 | 셀은 단계별 주기(1, 2, 4주)로 가격을 고칩니다 | 검토 초점 1, 작업 6 |
| C5 | H4: 노드별 새 계열 | 임금 총액(종류 `Wage`, `WeeklyWage`, `Upkeep`, `SurplusLevy`, `src/stats/office.rs:254-257`)과 고용 인·분기(`src/stats/regional.rs:23`)가 이미 범위별로 4분기와 10년치 있습니다 | **새 상태 없음.** 읽기 함수가 둘을 잇습니다 (작업 3). 가장 작은 범위는 지역입니다 |
| C6 | H5 사유: 투입 부족, 현금 부족, 수요 없음, 노동 없음, 가드 `input_cost >= output_value` | 생산에는 **노동 투입이 없습니다**. 고용은 지갑별 모형 비율입니다 (`src/agents/labor.rs:8`). 가드는 그 자체로 가동을 멈추지 않고, 부족한 투입에 대한 **입찰**을 멈춥니다 (`src/agents/production/job.rs:650`, `job/survey.rs:350`). 납품처가 가득 차면 가동이 멈추고 (`job.rs:395-411`), 영업 정지나 빈 광산도 그렇습니다 (`production/mod.rs:449`) | 기록하는 사유: `MissingInput`, `Unprofitable`(투입이 없고 가드가 입찰을 막음), `NoCash`, `NoDemand`(자리 없음 또는 계획 0), `Blocked`. "노동 없음"은 출처가 없어 유휴 사유에서 뺍니다 (리드 2026-12-22) |
| C7 | H7: 연간 투입 행렬을 10년 보관 | 연간 생산 계정이 이미 (지역, 업종, 재화, 분류)별 투입·산출 수량을 10년 보관합니다 (`src/stats/production_accounts.rs:288-292`) | **새 상태 없음.** 읽기 함수가 행렬을 만듭니다 (작업 5) |
| C8 | S5: 금융 기록에서 `V = GDP / mean(M1)` | 금융 기록은 분기 말 시점 값이고, `nation_deposits`는 요구불·정기·펀드 동전을 합칩니다 (`src/agents/finance_system.rs:125`). M1의 평균은 없습니다 | 범위별 통화 지표를 주마다 새로 기록합니다. 보유 동전 기록 옆에 둡니다 (작업 4). 열 번째 계열이며 설계 표에는 번호가 없습니다 |
| C9 | S5: `M0` = 동전 공급량, 범위별 | 발행 동전은 대륙과 세계에만 있습니다 (`src/stats/regional.rs:17,121-128`) | 검토 초점 4 |
| C10 | S1: 생산물세 | `TransferKind::Tax` 하나가 모든 세금을 담습니다 (`src/stats/journal.rs:32`). `ShipperToll`은 따로 있습니다 | 작업 8의 1단계가 `Tax` 호출 지점을 먼저 조사합니다. 섞인 호출 지점이 나오면 작업을 멈춥니다 (리드의 답 2) |
| C11 | 2절: 발표 인플레이션은 `finance_system.rs`의 `publish` | 확인했습니다 (`src/agents/finance_system.rs:302-314`). 새해에 **시차 없이** 발표되고, 통계청 표는 2주 늦습니다 | 여기서 바꾸지 않습니다. 뒤 단계의 일입니다 ("이 패키지에 없는 것", 리드의 답 4) |
| C12 | H3: 발행자별 분기 말 만기수익률 | **채권 행을 끝까지 읽지 못했습니다.** 발행·상환 증거(`src/stats/bond_evidence.rs`)와 청약 표(`src/agents/credit.rs:155`)는 찾았지만 채권의 유통 가격은 찾지 못했고, 여기서는 채권 시장을 계획하지 않습니다 | H3은 채권에 지금 붙는 이율입니다: 발행 때의 이율에 발행자의 현재 가산금리를 더한 값입니다. **시장 수익률이 아닙니다** (리드의 답 3). 작업 7의 1단계가 채권 행을 먼저 읽습니다 |
| C13 | 4절: "모두 통계 저장 섹션에 추가" | 맞는 자리임을 확인했습니다. 이 섹션은 월드 해시 밖이므로 (`src/world/mod.rs:69`, `src/stats/aggregate.rs:1004`) 픽스처가 움직이지 않습니다 | 유지합니다. 계열은 월드 해시에 없으므로, 작업 12의 테스트가 섹션의 바이트를 대신 비교합니다 |

설계대로임을 확인한 것: `QUARTER_HISTORY` 4와 `YEAR_HISTORY` 10 (`src/stats/aggregate.rs:12-13`), 생산 분류 18개 (`production_accounts.rs:15-41`), (판매처, 재화·등급)별 호가 합과 체결 수요 및 첫 분기·2년 차 기준 (`src/stats/prices.rs:14-28,131-137`), 기준 10000의 라스파이레스 지수 (`src/stats/price_index.rs:97-128`), 범위별 보유 동전·인구·고용 인·분기 (`regional.rs:13-24`), 화폐 지수와 환율 (`src/economy/currency.rs:116-131`), 금융 기록 20개 (`fes-data/src/config/defaults.rs:351`), 시장 셀의 가격과 직전 가격 (`src/economy/markets.rs:54-55`), 주가 = 기본가치 × 프리미엄 (`src/agents/asset_prices.rs:227-243`), 통계청 시차 (`src/stats/office.rs:28-53`, `statistics.publish_lag_weeks`, 기본 2). `log2`와 `sqrt`는 5절이 적은 대로 `src/economy/pricing/demand.rs:250,349`에 비공개로 있습니다.

---

## 파일 지도

| 파일 | 변경 | 작업 |
|---|---|---|
| `fes-data/src/config/{fields,defaults,statistics,parity}.rs`, `data/free/config.csv`, `data/fullscale/config.csv` | 기억 계수 키 3개 | 1 |
| `src/stats/series.rs` (신규), `src/stats/series/period.rs` (신규) | `StatsSeries`, `PeriodSeries` | 1 |
| `src/stats/save.rs`, `src/stats/save/series.rs` (신규), `src/stats/mod.rs`, `src/world/mod.rs` | 버전 25, 직렬화, 필드 | 1 |
| `src/stats/series/shares.rs` (신규) | H2 | 2 |
| `src/stats/series/labour.rs` (신규) | H4 읽기 함수 | 3 |
| `src/stats/regional.rs`, `src/stats/regional_tests.rs` | 통화 지표 | 4 |
| `src/stats/series/idle.rs` (신규), `src/agents/production/{mod.rs,job.rs,job/survey.rs}` | H5 | 4b |
| `src/stats/aggregate.rs`, `src/stats/save.rs`, `src/stats/series/inputs.rs` (신규) | 집계 안의 H8, H7 읽기 함수 | 5 |
| `src/stats/series/price_moments.rs` (신규), `src/stats/series/demand_moments.rs` (신규) | H1, H6 | 6 |
| `src/stats/series/yields.rs` (신규) | H3 | 7 |
| `src/stats/macro_accounts.rs` (신규), `src/stats/macro_accounts/{lines,gdp,real,money}.rs` (신규) | S1~S6 | 8~11 |
| `src/stats/series/okun.rs` (신규) | H9 | 11b |
| `src/stats/office.rs`, `src/views/statistics.rs` (신규), `src/views.rs` | 표와 뷰 | 10 |
| `tests/stats_series.rs` (신규), `tests/macro_accounts.rs` (신규), `tests/main.rs` | 테스트 | 전체 |
| `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/systems/SYS_BANKING.md` | 섹션 버전, 표 | 12 |

## 순서와 `claude/fxmath` 의존

이 계획을 쓸 때(2026-12-22) `claude/fxmath`는 원격에 없었습니다. 이 계획은 설계 5절의 이름을 가정합니다: `Fx::ln(self) -> Fx`, `Fx::powi(self, n: u32) -> Fx`, `fes_core::fxmath::ew_update(mean: Fx, var: Fx, x: Fx, lambda: Fx) -> (Fx, Fx)`. 빌더는 그 브랜치의 실제 이름을 쓰고, 다르면 보고서에 적습니다.

| 작업 | `fxmath` 필요 | 그 전에 시작 가능 |
|---|---|---|
| 1 묶음, 저장 단계, 설정 | 아니오 | 예 |
| 2 H2 주가 이력 | 아니오 | 예 |
| 3 H4 임금률 | 아니오 | 예 |
| 4 통화 지표 | 아니오 | 예 |
| 4b H5 유휴 기록 | 아니오 | 예 |
| 5 H8 판매자별 수량, H7 투입 행렬 | 아니오 | 예 |
| 6 H1·H6 적률 | **예** (`ln`, `powi`, `ew_update`) | 아니오 |
| 7 H3 적용 이율 | 아니오 | 예 |
| 8 S1·S4: 줄 분류, 생산, 소득 | 아니오 | 예 |
| 9 S2: 실질 GDP, 디플레이터, S3 지출 | 아니오 | 예 |
| 10 발표, 통계청 표, 뷰 | 아니오 | 예 |
| 11 S5·S6 | 수준 값은 아니오, 수량 방정식 점검 줄은 **예** (`ln`) | 수준 값은 예 |
| 11b H9 | **예** (`ln`, `ew_update`) | 아니오 |
| 12 게이트와 문서 | - | 마지막 |

작업 1~5와 7~10은 `fxmath`가 들어오기 전에 만들고 합류할 수 있습니다. 작업 6, 11(후반), 11b는 `fxmath`를 기다립니다.

## 턴 안에서 일어나는 자리

H5를 뺀 모두가 `stats::finish_turn` 안입니다 (`src/stats/aggregate.rs:1086`, `src/pipeline.rs:310`에서 호출, 마지막 이벤트 전달 뒤이고 시계가 넘어가기 전).

| 때 | 내용 | 자리 |
|---|---|---|
| 생산 단계, 매주 | 시설별 H5 결과 | `production/job.rs`의 `run_facility`, `close_production`에서 합산 (`production/mod.rs:489`) |
| 매주, `finish_week_evidence` | 단계가 도래한 셀의 H1, H6 주간 수량, 통화 지표 | `prices.observe_week` 뒤와 `regional.finish_week` 안 (`aggregate.rs:1011,1016`) |
| 분기 말, 집계 안 | 판매자 집단별 H8 수량과 금액 | `Fold::add_goods` (`aggregate.rs:553`) |
| 분기 말, `stats_history.push` 뒤 | H2, H3 값, H6 분기 적률 | `aggregate.rs:1113` |
| 2년 차 마감 | 기준 가격 | `prices.second_year`와 함께 |
| **발표 턴**: `(t − 시차)`가 분기 말인 턴 `t` | 그 분기의 `MacroRelease`(4분기 뒤에는 연간도), 연간 발표 때 H9 | `macro_accounts::release_due`, `finish_turn`의 마지막 |

턴 `E`에 마감한 기간은 턴 `E + 1 + 시차`부터 읽을 수 있습니다 (`Period::published`, `office.rs:44-49`). 발표 수치는 턴 `E + 시차`의 마무리에서 계산하므로, 읽을 수 있는 첫 턴보다 먼저 저장에 들어갑니다. 또 계산 비용이 이미 가장 느린 분기 마감 턴에 얹히지 않습니다. `시차 = 0`이면 마감 턴 안에서 계산합니다.

## 메모리

| 계열 | 셀당 | 셀 |
|---|---|---|
| H1 | 17바이트: `mean`과 `var`(원시 `Fx`, 8 + 8)와 `weeks`(`u8`), 나란한 `Vec` 셋 | 가격이 있는 셀마다 하나, `price_cells`의 셀입니다 (`src/stats/prices.rs:52`). 전체 규모 상한: 노드 1,580 × 재화 99 × 등급 4 = 625,680셀 = 10.6 MB. 빌더가 작업 6에서 실제 개수를 기록합니다 |
| H6 | 50바이트: 원시 `Fx` 6개와 `u8` 횟수 2개. 맵에서 약 40바이트가 더 듭니다 | 판매가 있었던 (범위, 기본 재화)마다 하나 |
| H9 | 57바이트: 원시 `Fx` 7개와 `u8` 1개 | 범위마다 하나 |

셋 모두 시간이 지나도 늘지 않습니다. H2와 H3은 `i64` 20개의 고리입니다 (상장 종목이나 발행자당 160바이트). H5, H8, 통화 지표는 4분기 + 10년 규칙을 따릅니다.

## 턴당 예상 비용

사용자 승인 없이는 벤치를 돌리지 않습니다 (규칙 16). 새 구간마다 프로브 이름을 붙여, 계측 실행 한 번으로 볼 수 있게 합니다.

| 구간 | 일 | 턴 | 위험 |
|---|---|---|---|
| H1 | 도래한 셀마다 `ln` 한 번과 `ew_update` 한 번 | 매주 | 낮음: 가격 읽기와 같은 순회이며 이미 병렬입니다 (`stats/prices`). 이름 `stats/series/prices` |
| H5 | 작업 안에서 시설당 1바이트, 끝난 뒤 시설당 맵 덧셈 한 번 | 매주 | 낮음 |
| 통화 지표 | `regional.finish_week`가 이미 도는 잔액 순회에 열 3개 추가, 은행별 정기예금과 펀드 가치 | 매주 | **펀드 가치**: 각 펀드의 보유 자산에 값을 매깁니다. 이름 `stats/series/money`. 전체 규모에서 5 ms를 넘으면 보고합니다. 대안(분기 말 펀드 가치)은 리드의 승인이 필요합니다 |
| H6 주간 | 그 주의 재화 기록을 한 번 순회 | 매주 | **중간**: 전체 규모에서 주당 재화 기록 수를 이 계획은 모릅니다. 이름 `stats/series/demand` |
| H8 | 이미 기록을 방문하는 집계 안에서 재화 기록당 맵 덧셈 한 번 | 분기 마감 | **중간**: 맵이 클 수 있습니다 (범위 × 재화 × 집단). 가장 느린 턴에 얹힙니다. 이름 `quarter_close/seller_units` |
| H2, H3 | 상장 종목당 주가 하나, 발행자당 이율 하나 | 분기 마감 | 낮음~중간: `share_price`가 시설별 수익을 읽습니다. 이름 `stats/series/shares` |
| S1~S6 | 범위별로 그 기간의 생산 행과 레인을 합산 | 발표 턴 (마감 2주 뒤) | 낮음. 일부러 마감 턴을 피했습니다 |
| 저장 크기 | H1 최대 10.6 MB, H8은 맵 크기만큼 | - | 작업 12에서 보고 |

---

### 작업 1: 묶음, 저장 단계, 설정

**파일:** 신규 `src/stats/series.rs`, `src/stats/series/period.rs`, `src/stats/save/series.rs`. 수정 `src/stats/mod.rs`, `src/stats/save.rs`, `src/world/mod.rs`, `fes-data/src/config/{fields,defaults,statistics,parity}.rs`, 두 `config.csv`. 테스트: `src/stats/save.rs`와 `tests/stats_series.rs`.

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
```

`PeriodSeries::finish_week`는 `ProductionEvidence::finish_week`(`production_accounts.rs:296-322`)의 본문을 제네릭으로 만든 것이며 `aggregate::add_totals`와 `push_year`를 씁니다. `WorldState`는 `production_evidence` 옆에 `pub(crate) stats_series: StatsSeries`를 받습니다. 섹션은 `stats_series`를 `metal_years` 뒤 맨 끝에 씁니다 (`save.rs:160`). `SectionTail`이 읽고 `validate_evidence`가 `valid_for`를 확인합니다.

설정 **[Draft]**: 세 값은 밸런싱 단계에서 정할 설정 키입니다 (리드의 답 7). `fes-data/src/config/statistics.rs`에서 읽고, 그 파일의 다른 키처럼 기본값이면 파일에 쓰지 않습니다.

| 키 | 기본값 | 필드 | 뜻 |
|---|---|---|---|
| `statistics.memory_week_permille` | 948 | `statistics_memory_week: Fx` | 주당 `λ` (반감기 13주): H1, H6 주간 |
| `statistics.memory_quarter_permille` | 841 | `statistics_memory_quarter: Fx` | 분기당 `λ` (반감기 4분기): H6 분기 |
| `statistics.memory_year_permille` | 794 | `statistics_memory_year: Fx` | 연당 `λ` (반감기 3년): H9, 추세 |

각 키는 1..=999 밖이면 거절합니다.

- [ ] **1단계: 실패하는 테스트.** `src/stats/save.rs`에서 `pre_metal_year_sections_are_refused`의 버전 목록에 24를 넣고 이름을 `sections_before_the_series_are_refused`로 바꿉니다. `assert_refused(world, 24, &saved.bytes)`를 확인합니다. `src/stats/series/period.rs`에 `a_year_is_the_sum_of_its_four_quarters`(`finish_week` 52번, 매주 한 행 추가: `yearly[0].rows[k] == Σ quarters[i].rows[k]`, `yearly[0].weeks == 52`, `quarters.len() == 4`)와 `the_rings_keep_four_quarters_and_ten_years`(11년치 주: 길이 4와 10)를 씁니다.
- [ ] **2단계:** `cargo nextest run -p fes-sim series sections_before`를 실행합니다. 기대: 컴파일 실패.
- [ ] **3단계:** 타입을 구현하고, `STATS_VERSION`을 25로 올리고 주석 "The statistics series after the metal years."를 답니다. 필드, 직렬화, 설정 키를 넣습니다.
- [ ] **4단계:** `tests/stats_series.rs`에 `the_section_is_the_same_after_save_and_load`(프리 월드, 시드 1, 30턴. `저장 → 불러오기 → 저장`의 바이트가 같음)와 `two_runs_of_one_seed_give_one_section`(시드 1로 두 번 만들어 각각 30턴. `fes_save::read_save`로 읽은 `stats.history` 섹션이 바이트 단위로 같음)을 씁니다. 두 테스트는 이후 모든 작업에서 계속 통과해야 합니다.
- [ ] **5단계:** 두 테스트 파일과 규칙 13의 `fes-golden check`를 실행합니다. 기대: 통과, 픽스처 변화 없음. 커밋합니다.

### 작업 2: H2, 주가와 대륙 지수

**파일:** 신규 `src/stats/series/shares.rs`. 수정 `src/stats/series.rs`, `src/stats/aggregate.rs`(분기 구간), `src/stats/save/series.rs`.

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

- [ ] **1단계: 실패하는 테스트** (`shares.rs`): `the_ring_keeps_twenty_quarters`, `the_index_does_not_move_when_a_listing_joins_or_leaves`(가격이 같은 두 마감 사이에 종목 하나 추가: 지수 같음), `the_index_follows_a_uniform_price_change`(모든 가격 두 배: 지수 두 배).
- [ ] **2단계:** 실행해 실패를 봅니다. **3단계:** 구현하고, `stats_history.push` 뒤(`aggregate.rs:1113`)에서 프로브 이름 `stats/series/shares`로 `close_quarter`를 부릅니다. **4단계:** 이 작업의 테스트와 작업 1의 두 테스트를 실행해 통과를 봅니다. 커밋합니다.

### 작업 3: H4, 임금률 (읽기 함수, 상태 없음)

**파일:** 신규 `src/stats/series/labour.rs`.

**인터페이스 (제공):**

```rust
pub struct WageRate { pub wage_bill: i128, pub employed_q16: i128 } // local coins; Q16 person-quarters
pub fn wage_rate(history: &StatsHistory, regional: &RegionalEvidence, scope: Scope, period: Period) -> Option<WageRate>;
impl WageRate { pub fn per_person_quarter(&self) -> Option<Fx>; } // None when employed is 0
```

임금 종류는 `office.rs:254-257`의 것입니다. 그 match를 `pub(super) fn is_wage(kind) -> bool` 하나로 옮겨 두 곳에서 씁니다.

- [ ] **1단계: 실패하는 테스트** `the_wage_bill_is_the_employment_tables_wage_line`: 통계 픽스처에서 시차 0으로 2분기 뒤, 고용 표가 있는 모든 범위에서 `wage_rate(..).wage_bill`이 `office_table(.., Table::Employment)`의 현금 행 "관측 임금 지급액"과 같습니다. **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 4: 범위별 통화 지표 (C8)

**파일:** 수정 `src/stats/regional.rs`, `src/stats/regional_tests.rs`, `src/stats/save.rs`의 `RegionalTotals` 직렬화.

**인터페이스 (제공):** `RegionalTotals`의 새 필드입니다. 각각 `held_*`처럼 Q16의 주간 합과 기말 값입니다.

```rust
pub outside_sum_q16: i128, pub outside_close_q16: i128, // coins not in a bank's account
pub demand_sum_q16: i128,  pub demand_close_q16: i128,  // NationalCustody + BankVault + PostalTransit
pub term_sum_q16: i128,    pub term_close_q16: i128,    // what time depositors are owed
pub fund_sum_q16: i128,    pub fund_close_q16: i128,    // fund units at value
impl RegionalTotals {
    pub fn m1_mean_q16(&self, weeks: u32) -> i128; // (outside_sum + demand_sum) / weeks
    pub fn m2_mean_q16(&self, weeks: u32) -> i128; // m1 + (term_sum + fund_sum) / weeks
}
```

분류기는 하나이며, 지금 같은 구분을 안에 직접 갖고 있는 `MoneyTotals::recompute`(`finance_system.rs:86-121`)와 함께 씁니다.

```rust
// src/stats/account.rs
pub enum MoneyClass { Outside, Demand, BankOwn } // BankOwn: BankReserve, InternationalReserve, BankGuarantee, BankTerm, BankFund, a bank group's cash
impl Account { pub(crate) fn money_class(self, groups: &GroupTable) -> MoneyClass; }
```

정기예금 채무와 펀드 가치는 민간 은행마다 `views::bank_figures`에서 가져와 은행의 소재 노드에 기장합니다. 음수 현금은 화폐가 아닙니다 (`finance_system.rs:144-147`).

- [ ] **1단계: 실패하는 테스트** (`regional_tests.rs`): `every_coin_is_outside_on_demand_or_a_banks_own`(26주 동안 매주, 대륙마다 `issued_close == outside_close + demand_close + own`. `own`은 테스트가 `Account::balances`에서 `MoneyClass::BankOwn`만 더한 값입니다. 설계의 `M1 = M0 − 은행이 자기 몫으로 든 동전`입니다), `the_classes_agree_with_the_finance_record`(분기 말에 국가별로 outside가 `FinanceRecord::nation_cash`와 같음), `a_scope_is_the_sum_of_its_children`(새 필드마다 국가 = Σ 지역, 대륙 = Σ 국가 + 대륙 자체 소재분).
- [ ] **2~4단계:** 실패를 봅니다. `finish_week`의 기존 순회(`regional.rs:91-93`) 안에 이름 `stats/series/money`로 구현합니다. 작업 1의 두 테스트와 함께 통과를 봅니다. 커밋합니다.

### 작업 4b: H5, 유휴 기록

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

`ProductionJob`은 `pub facility_outcome: &'a mut [u8]`를 받고, `run_facility`(`job.rs:333-368`)와 `job/survey.rs`의 짝(330줄 근처)이 끝나는 곳마다 값을 씁니다.

| 끝나는 곳 | 결과 |
|---|---|
| `may_produce(f)`가 거짓 (`job.rs:309`) | `Blocked` |
| 생산능력이 0 (레벨 0, 폐쇄) | `NoCapacity` (능력 주로 세지 않음) |
| `inputs_in_stock`이 `None`이고 `input_cost > cash` | `NoCash` |
| `inputs_in_stock`이 `None`이고 `input_cost >= output_value` | `Unprofitable` |
| `inputs_in_stock`이 `None`이고 그 밖의 경우 (입찰함) | `MissingInput` |
| `spend.total() > cash` | `NoCash` |
| `week_with_room`이 `None`, 또는 능력은 있는데 계획 산출이 0 | `NoDemand` |
| `make_goods`가 `week.output > 0`으로 실행됨 | `Ran` |

`close_production`이 이 열을 (노드의 지역, `def_index`)별로 `stats_series.idle.current`에 합산합니다. `capacity_units`는 `facility_output_capacity`에서, `made_units`는 넘겨준 수량에서 옵니다.

- [ ] **1단계: 실패하는 테스트** (`idle.rs`, `tests/stats_series.rs`): `every_capacity_week_ran_or_has_one_reason`(프리 월드 26턴: 마감된 모든 분기의 모든 행에서 `capacity_weeks == run_weeks + Σ idle_weeks`), `idle_shares_sum_to_1000`(유휴 주가 있는 모든 행에서 `idle_permille().iter().sum() == 1000`. 설계 9절), `the_single_and_the_forked_job_log_the_same`(같은 월드를 워커 1개와 4개로 진행: 유휴 기록이 같음), `made_units_never_exceed_capacity_units`.
- [ ] **2~4단계:** 실패, 구현, 통과. `fes-golden check`는 변화가 없어야 합니다 (작업은 열 하나를 더 쓸 뿐 그 값으로 아무것도 정하지 않습니다). 커밋합니다.

### 작업 5: 집계 안의 H8, 읽기 함수 H7

**파일:** 수정 `src/stats/aggregate.rs`, `src/stats/save.rs`(`QuarterStats` 직렬화). 신규 `src/stats/series/inputs.rs`.

**인터페이스 (제공):**

```rust
// QuarterStats gains
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sold { pub units: i64, pub value: i64 }      // value in the scope's coins; world in reference coins
pub seller_units: BTreeMap<(Scope, i32, i32), Sold>,    // (scope of the seller, base good, group row or -1)

// src/stats/series/inputs.rs
pub struct InputMatrix { pub industries: Vec<i32>, pub use_q16: Vec<i128>, pub output_q16: Vec<i128> } // row i, column j: use[i*n + j]
pub fn input_matrix(year: &ProductionPeriod, nodes: &NodeTable, scope: Scope, value: impl Fn(i32, i64) -> i128) -> InputMatrix;
impl InputMatrix { pub fn coefficient(&self, i: usize, j: usize) -> Option<Fx>; } // use_ij / output_j
```

`Fold::add_goods`(`aggregate.rs:553`)는 이미 판매자, 범위, 금액을 갖고 있습니다. 여기서 `GoodId(entry.good).base_index()`와 `group_row(entry.seller, index, false)`(어느 집단에도 속하지 않은 판매자는 −1) 아래에 `Sold`를 더합니다. `add_flows`가 합치므로 연간과 두 고리는 저절로 생깁니다. `input_matrix`는 업종 `j`의 투입 분류(`PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid`)를 읽고, 각 재화의 사용량을 같은 범위·연도에 그 재화를 만든 업종들에게 산출 수량(`FacilityOutput`, `ConsignedOutput`) 비율로 나눕니다. 범위 안에서 아무도 만들지 않은 재화는 행 −1로 갑니다. `value`는 평가 함수입니다 (작업 9가 기준 가격을 넘깁니다).

- [ ] **1단계: 실패하는 테스트**: `seller_units_of_a_year_are_the_sum_of_its_quarters`, `world_units_are_the_sum_of_continent_units`(기본 재화별), `hhi_is_at_most_one_million`(2분기 실행의 모든 (범위, 재화)에서 `Σ (1000·units_g / Σ units)² ≤ 1_000_000`. 설계 9절), `the_matrix_uses_every_input_once`(`Σ_i use_ij`가 `by_industry`의 업종 `j` 투입 금액과 같음).
- [ ] **2~4단계:** 실패를 보고, 이름 `quarter_close/seller_units`로 구현하고, 통과를 봅니다. 커밋합니다.

### 작업 6: H1과 H6, 적률 (`fxmath` 필요)

**파일:** 신규 `src/stats/series/price_moments.rs`, `src/stats/series/demand_moments.rs`. 수정 `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriceMoments { pub mean: Vec<i64>, pub var: Vec<i64>, pub weeks: Vec<u8> } // raw Fx per priced cell; weeks <= 52
impl PriceMoments {
    pub(crate) fn observe_week(&mut self, nodes: &NodeTable, markets: &MarketStore,
        due: [bool; WorldLevel::COUNT], periods: [u32; WorldLevel::COUNT], lambda_week: Fx);
    pub fn of(&self, priced_cell: usize) -> Option<(Fx, Fx)>; // None under 13 weeks (spec section 13)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DemandMoments {
    pub mean_ln_q: i64, pub mean_ln_p: i64, pub cov: i64, pub var_ln_p: i64, pub quarters: u8,
    pub mean_units: i64, pub var_units: i64, pub weeks: u8,   // raw Fx
}
pub type DemandBook = BTreeMap<(Scope, i32), DemandMoments>; // (scope, base good)
pub(crate) fn observe_week(book: &mut DemandBook, units: &BTreeMap<(Scope, i32), i64>, lambda_week: Fx);
pub(crate) fn close_quarter(book: &mut DemandBook, stats: &QuarterStats, lambda_quarter: Fx);
```

H1 규칙 **[Planner]** (C4). 셀의 단계가 도래한 주에, 그 주기를 `n`주라 하고 `price > 0`, `prev_price > 0`이면: `d = ln(price) − ln(prev_price)`, 주간 관측 `x = d / n`, `mean ← λⁿ·mean + (1 − λⁿ)·x`, `var ← λⁿ·var + (1 − λⁿ)·(d − n·mean_old)² / n`, `weeks ← min(52, weeks + n)`. `λⁿ`은 `lambda_week.powi(n)`이며 단계마다 한 번 계산합니다. `n = 1`이면 `ew_update`와 같습니다. 가격이 없는 셀은 그대로 둡니다. 셀은 `price_cells`의 셀이고 순서도 같습니다.

H6 주간: 이번 턴의 재화 기록(`journal.goods()`의 꼬리. `closing_sales`가 기록의 꼬리를 읽는 방식과 같음, `aggregate.rs:1031-1044`)에서 (판매자의 범위, 기본 재화)별 그 주 수량을 세고 `ew_update(mean_units, var_units, units, λ_week)`를 적용합니다. 항목이 생긴 뒤 판매가 없는 주에는 0을 관측합니다. H6 분기: 마감한 분기의 `seller_units`에서 `q = Σ units`, `p = Σ value / Σ units`를 구합니다. `a = ln q`, `b = ln p`로 두 평균을 `λ_quarter`로 갱신하고, `cov ← λ·cov + (1 − λ)·(a − mean_a_old)·(b − mean_b_old)`, `var_ln_p`는 `ew_update`로 갱신합니다. `q = 0`인 분기는 건너뜁니다.

- [ ] **1단계: 실패하는 테스트**: `a_steady_price_has_zero_mean_and_variance`, `a_price_that_doubles_every_step_has_mean_ln2_per_period`(주기 1과 4: `mean·n`이 `ln 2`에서 2⁻¹⁰ 이내, 분산은 2⁻¹⁰ 미만), `a_four_week_cell_moves_only_on_its_step`(도래하지 않은 세 주 동안 세 벡터가 그대로), `weeks_stop_at_52`, `no_figure_under_13_weeks`, `variances_are_never_negative`(시드 난수 가격 500걸음), `the_demand_variance_of_constant_sales_is_zero`, `elasticity_inputs_have_var_at_least_zero`, `moments_do_not_overflow_at_the_price_limits`(가격 1과 `i32::MAX`를 번갈아: 패닉 없음).
- [ ] **2~4단계:** 실패를 봅니다. `finish_week_evidence`에서 `prices.observe_week` 뒤에 `observe_week`(이름 `stats/series/prices`)와 수요 순회(이름 `stats/series/demand`)를 부르도록 구현합니다. 작업 1의 두 테스트와 함께 통과를 봅니다. 전체 규모 월드의 가격 셀 수를 보고서에 적습니다 (빌드만, 실행 없음). 커밋합니다.

### 작업 7: H3, 채권에 지금 붙는 이율

**파일:** 신규 `src/stats/series/yields.rs`. 수정 `src/stats/series.rs`, `src/stats/aggregate.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct YieldHistory {
    pub rate: BTreeMap<i32, Ring>,    // by issuer (a group row, or !nation for a state, as bond_evidence::seat): raw Fx per year
    pub spread: BTreeMap<i32, Ring>,  // over the lowest rate of the issuer's continent that quarter
}
impl YieldHistory { pub(crate) fn close_quarter(&mut self, ctx: &SimContext); }
```

H3은 발행자의 채권에 지금 붙는 이율입니다. 미상환 채권의 발행 때 이율을 액면으로 가중 평균하고, 여기에 발행자의 현재 가산금리를 더합니다. 그래서 가산금리가 움직이면 함께 움직입니다. **시장 수익률이 아닙니다.** 이 패키지는 채권 시장을 계획하지 않으며, 통계청 표와 뷰는 이 줄을 "수익률"이 아니라 "적용 이율"이라고 부릅니다 (리드의 답 3).

- [ ] **1단계: 먼저 읽습니다.** 채권 행(`src/agents/bond_desk.rs`, `src/agents/credit.rs`, `src/agents/credit_system.rs`)을 읽고 보고서에 적습니다: 채권의 필드, 발행 때 이율이 보관되는 곳, 발행자의 현재 가산금리(그 발행자가 오늘 새로 발행하면 물 위험 가산)가 계산되는 곳. 엔진에 발행자별 현재 가산금리가 없으면 멈추고 보고합니다.
- [ ] **2단계: 실패하는 테스트**: `the_best_issuer_has_spread_zero`, `spreads_are_never_negative`, `an_issuer_without_bonds_has_no_point`, `the_rate_moves_when_the_issuers_spread_moves`(두 분기 말 사이에 새 발행 없이 가산금리만 올림: 둘째 값이 그만큼 높음).
- [ ] **3~4단계:** 구현, 통과. 커밋합니다.

### 작업 8: S1과 S4, 줄 분류와 생산·소득 기준 GDP

**파일:** 신규 `src/stats/macro_accounts.rs`, `src/stats/macro_accounts/lines.rs`, `src/stats/macro_accounts/gdp.rs`. 테스트: `tests/macro_accounts.rs`.

**인터페이스 (제공):**

```rust
// lines.rs
pub enum ProductionRole { Output, OwnAccount, Intermediate, ProductSubsidy, Comparator }
pub fn production_role(class: ProductionClass) -> ProductionRole;
pub enum CashRole { Wages, Dividends, ProductTax, OtherTax, Subsidy, FinalHousehold, FinalState, Capital, Intermediate, Financial, Other }
pub fn cash_role(kind: TransferKind, payer: Sector, payee: Sector) -> CashRole;

// gdp.rs: every value in Q16 of the scope's coins (the world in reference coins)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Production { pub output: i128, pub own_account: i128, pub intermediate: i128, pub product_taxes: i128, pub subsidies: i128 }
impl Production { pub fn gdp(&self) -> i128 } // output + own_account − intermediate + product_taxes − subsidies
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Income { pub wages: i128, pub dividends: i128, pub retained: i128, pub distribution: i128, pub net_taxes: i128 }
impl Income { pub fn gdp(&self) -> i128 }
pub fn production(period: &ProductionPeriod, flows: &Flows, nodes: &NodeTable, scope: Scope) -> Production;
pub fn by_industry_gva(period: &ProductionPeriod, nodes: &NodeTable, scope: Scope) -> BTreeMap<i32, i128>;
pub fn income(production: &Production, flows: &Flows, statements: &GroupStatements, scope: Scope, period: Period) -> Income;
```

생산 역할 **[Planner]**. `production_accounts.rs` 머리말("표시가격·현금 전용 레인은 워크북 비교 항목이며 추가 생산이 아니다")에 따릅니다.

| 역할 | 분류 |
|---|---|
| Output | `FacilityOutput`, `ConsignedOutput`, `TransportOutput` |
| OwnAccount | `HomeOutput`: SNA의 가계 자가 생산입니다. 생산과 소비에 같은 값으로, 독립된 줄로 넣습니다 (리드의 답 5) |
| Intermediate | `PurchasedInput`, `StoredInput`, `PurchasedAid`, `StoredAid`, `FacilityHaul`, `TransportIntermediate` |
| ProductSubsidy | `ProductSubsidy`, `AidSubsidy` |
| Comparator (GDP 밖) | `FacilityListOutput`, `TransportPaid`, `StoredDeliveryQuote`, `DeliveredOffer`, `DeliveryFloatCoins`, `DeliveryBillFace` |

소득 **[Planner]**: `wages`와 `dividends`는 `CashRole::Wages`, `Dividends` 레인입니다. `net_taxes = product_taxes − subsidies`이며 `Production`의 두 숫자와 같습니다. `retained`는 그 범위의 공시 집단이 배당 뒤에 남긴 이익이며 재무제표에서 옵니다. `distribution`은 임금, 배당, 국가, 공시 집단 어디에도 가지 않은 부가가치입니다: `distribution = GDP_prod − wages − dividends − retained − net_taxes`. 이는 DEC-142와 사용자 워크북의 항등식("산출 − 중간투입 = 임금 + 배당 + 유보 + 유통 마진")이며, 소득은 유통 마진에서 맞춰집니다 (리드의 답 1a). 따라서 소득 테스트는 **마진이 아니라 기장을 증명합니다.** 임금, 배당, 유보 이익, 순조세를 올바른 레인에서 읽었고 마진과 합쳐 생산과 같다는 것을 보여 줄 뿐, 마진 자체가 옳다는 것은 보여 주지 못합니다. 통계청 표의 주석에 마진이 맞추는 줄이라고 적습니다.

- [ ] **1단계: 조사, 보고서에.** 프리 월드 2년 실행에서 나타나는 모든 `TransferKind` × 지급 부문 × 수취 부문과 그 `CashRole`을 표로 적습니다. 그리고 `TransferKind::Tax`를 기장하는 모든 호출 지점과 그 세금이 무엇에 붙는지 적습니다 (C10). 판매, 구매, 화물, 수입에 붙는 세금은 `ProductTax`이고 소득, 이익, 재산에 붙는 세금은 `OtherTax`입니다. 한 호출 지점이 둘을 함께 담으면 이 작업을 멈추고 보고합니다. 리드 없이 새 `TransferKind`를 넣지 않습니다 (리드의 답 2).
- [ ] **2단계: 실패하는 테스트**: `every_production_class_has_one_role`(`pub(crate)`로 바꾼 `ProductionClass::ALL` 전체), `every_transfer_kind_has_a_role_for_every_sector_pair`(패닉 없음. `cash_role`의 match에 와일드카드 가지가 없음), `gdp_is_the_sum_of_industry_value_added_plus_net_taxes`(모든 범위, 4분기에서 `production(..).gdp() == Σ by_industry_gva + product_taxes − subsidies`), `world_output_is_the_sum_of_continent_output_at_reference_rates`(`production_accounts_tests.rs:119-134`가 한 분류에 대해 하는 것과 같음), `a_comparator_class_never_changes_gdp`(`FacilityListOutput` 관측을 더해도 `gdp()`가 같음).
- [ ] **3~5단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 9: S2와 S3, 실질 GDP, 디플레이터, 지출 기준 GDP

**파일:** 신규 `src/stats/macro_accounts/real.rs`. 수정 `src/stats/macro_accounts/gdp.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`, `src/stats/aggregate.rs`.

**인터페이스 (제공):**

```rust
// real.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferencePrices { pub good_q16: Vec<i64>, pub continent_rate: Vec<i64> } // per good-grade, reference coins; raw Fx
impl ReferencePrices {
    pub(crate) fn from_second_year(base: &PricePeriod, markets: &MarketStore, nodes: &NodeTable) -> Self;
    pub fn is_set(&self) -> bool;
}
pub struct Real { pub gdp: i128, pub deflator: Fx } // Q16 of the scope's reference-year coins; nominal / real
pub fn real(period: &ProductionPeriod, nominal: &Production, prices: &ReferencePrices, nodes: &NodeTable, scope: Scope) -> Option<Real>;

// gdp.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Expenditure { pub households: i128, pub own_account: i128, pub state: i128, pub investment: i128, pub stocks: i128, pub exports: i128, pub imports: i128 }
impl Expenditure { pub fn gdp(&self) -> i128 } // without the valuation line
/// "Valuation and holding gains, spoilage and trade margin not in production".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Valuation { pub spoilage: i128, pub trade_margin: i128, pub holding: i128, pub holding_is_difference: bool }
impl Valuation { pub fn total(&self) -> i128 }
pub fn expenditure(flows: &Flows, production: &ProductionPeriod, stocks: StockChange, scope: Scope) -> Expenditure;
pub fn valuation(production: &Production, expenditure: &Expenditure, losses: &LossPeriod, flows: &Flows, nodes: &NodeTable, scope: Scope) -> Valuation;
```

기준 가격 **[Planner]** (C2): 기준 연도는 CPI 시장 바구니의 해인 2년 차입니다. 재화·등급마다 2년 차의 기준 동전 호가를 그 셀들에 걸쳐 `net_market_demand`로 가중 평균합니다 (수요가 있는 셀이 없으면 단순 평균, 호가가 있는 셀이 없으면 재화의 기본 가격에 그해 평균 환율). `continent_rate`는 대륙의 2년 차 평균 환율입니다. `prices.second_year`가 정해질 때 한 번 정하고 `StatsSeries`에 저장합니다.

실질 GDP: `output^ref − intermediate^ref`이며, 재화 행은 `(quantity − unpriced_quantity) × 기준 가격`으로 값을 매깁니다. 같은 행의 명목 금액과 견주어 그 범위와 기간의 재화 디플레이터를 얻습니다. 수량이 없는 행(운반, 운송, 보조금)과 생산물세는 그 재화 디플레이터로 나눕니다 ("기준 연도의 세율로"). 범위의 실질 가치는 그 범위의 기준 연도 동전 단위입니다 (`/ continent_rate`). `deflator = 명목 / 실질`이며 둘은 같은 행을 덮습니다. 기준 가격이 정해지기 전이거나 실질 GDP가 0 이하이면 `None`입니다.

지출: `households` = `FinalHousehold` 레인. `own_account` = `HomeOutput`이며 `Production::own_account`와 같은 숫자입니다. `state` = `FinalState`에 국가가 주는 임금을 더한 것. `investment` = `Capital`(`Construction`). `exports`, `imports` = 그 범위가 `Sector::S2`와 주고받은 재화 역할 레인 (세계 범위에서는 0). `stocks` = 기간 중 재고의 원가 변화. `StockChange`는 분기 말에 잰 `stats::inventory::market_inventory`의 `legal_cost`와 시설 투입 창고의 기말 값에서 기초 값을 뺀 것입니다. 기초 값을 저장해야 하므로 `StatsSeries`에 범위당 `i128` 하나를 둡니다 **[Planner]**.

평가 줄 (리드의 답 1b). 지출은 **억지로 0에 맞추지 않습니다.** 산출은 만든 때의 시장 가격으로 값을 매기는데, 판매는 나중에 다른 가격으로, 다른 노드에서 일어나거나 아예 일어나지 않을 수 있습니다. 통계청 표는 "평가와 보유 손익, 부패, 생산에 없는 매매 차익"이라는 이름 붙은 줄 하나를 그 부분들과 함께 보여 주며, 기장이 있는 곳에서는 기록된 기장으로 만듭니다.

| 부분 | 출처 |
|---|---|
| `spoilage` | 그 기간의 손실을 발생 시점 평가액으로 본 값, `loss_evidence` (`LossPeriod::by_good`, `office.rs` `loss_table`의 네 분류), 음수 |
| `trade_margin` | 그 재화의 생산자가 아닌 계정(상인, 중개상, 도매상)이 판 재화에 대해, 판 수량의 판매 금액에서 매입 금액을 뺀 값. 재화 기록과 로트의 장부 원가(`stats/inventory.rs`의 `MarketInventory::legal_cost`, `evidenced_cost_of_sales`)에서 옵니다 |
| `holding` | 생산자의 산출이 만든 때와 판 때 사이에 얻거나 잃은 가치. 로트가 생산 때의 가치를 갖고 있으면 기장으로 만듭니다. **갖고 있지 않으면 차액입니다**: `production.gdp() − expenditure.gdp() − spoilage − trade_margin`. 이때 `holding_is_difference`가 참이고 표의 주석에 "보유 손익: 차액으로 계산"이라고 적습니다 |

빌더는 4단계에서 어느 부분이 기장에서 왔는지, 차액으로 잡은 부분이 GDP에 비해 얼마나 큰지 보고합니다.

- [ ] **1단계: 실패하는 테스트** (`tests/macro_accounts.rs`). 프리 월드 하나를 한 번 만들어 3년 진행하고, 경우마다 그 저장 바이트에서 불러옵니다 (실행이 60초를 넘으면 `testing.md`대로 긴 게이트로 보내고 사용자 승인을 기다립니다).
  - `gdp_three_ways_agree_at_world_scope`: 발표된 모든 분기와 연도의 `Scope::World`에서 `production.gdp() == income.gdp()`가 정확히 성립하고, `production.gdp() == expenditure.gdp() + valuation.total()`도 정확히 성립합니다.
  - `the_valuation_line_is_built_from_postings`: `valuation.spoilage`는 그 기간 `loss_evidence` 값의 합에 음수 부호를 붙인 것과 같고, `valuation.trade_margin`은 테스트가 비생산자의 재화 기록에서 직접 계산한 합과 같습니다. 둘 다 `production.gdp()`에서 끌어내지 않습니다.
  - `a_part_taken_as_a_difference_is_marked`: `holding_is_difference`가 참이면 통계청 표의 주석에 "차액으로 계산"이 있고, 거짓이면 `holding`이 로트 합계와 같습니다.
  - `own_account_is_one_value_on_both_sides`: 모든 범위에서 `production.own_account == expenditure.own_account`.
  - `no_real_figure_before_the_reference_year` (검토 초점 3): 1·2년 차의 모든 발표에서 `real == None`.
  - `real_gdp_is_the_sum_of_real_industry_value_added_plus_real_net_taxes`: 작업 8의 항등식을 기준 가격으로 확인합니다.
  - `real_gdp_does_not_move_with_the_price_level`: 수량이 같고 모든 금액이 두 배인 두 생산 기간은 `real.gdp`가 같고 디플레이터가 두 배입니다.
  - `an_empty_scope_has_no_deflator` (검토 초점 5).
- [ ] **2단계:** 실행해 실패를 봅니다.
- [ ] **3단계:** 구현합니다.
- [ ] **4단계: 평가 줄을 보고합니다.** 3년 실행에 대해 연도별 각 부분, 기장에서 온 부분, 차액으로 잡은 부분의 GDP 대비 퍼밀을 적습니다. `the_valuation_line_is_built_from_postings`를 통과시킬 수 없으면(읽을 기장이 없는 부분이 있으면) 어떤 기장이 없는지 적고 **멈춥니다**. 리드 없이 그 부분을 차액으로 옮기지 않습니다.
- [ ] **5단계:** 통과. 커밋합니다.

### 작업 10: 발표, 통계청 표, 뷰

**파일:** 수정 `src/stats/macro_accounts.rs`, `src/stats/aggregate.rs`, `src/stats/office.rs`, `src/stats/series.rs`, `src/stats/save/series.rs`, `src/views.rs`. 신규 `src/views/statistics.rs`.

**인터페이스 (제공):**

```rust
// macro_accounts.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroFigures {
    pub production: Production, pub expenditure: Expenditure, pub valuation: Valuation, pub income: Income,
    pub real: Option<Real>, pub money: Option<Money>, pub rates: Option<RealRates>, // Task 11
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroRelease { pub year: i32, pub quarter: u8, pub by_scope: BTreeMap<Scope, MacroFigures> }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroReleases { pub quarters: VecDeque<MacroRelease>, pub yearly: VecDeque<MacroRelease> } // 4 and 10
pub(crate) fn release_due(ctx: &mut SimContext);
/// The one read path: the office table, the view and every later NPC reader.
pub fn published(ctx: &SimContext, scope: Scope, period: Period) -> Option<&MacroFigures>;

// office.rs: Table gains Gdp and MoneyVelocity
// views/statistics.rs
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroView { pub year: i32, pub quarter: u8, pub lines: Vec<MacroLineView> }
pub struct MacroLineView { pub key: &'static str, pub value: String, pub unit: &'static str } // coins | permille | ratio_q16
pub fn macro_release(ctx: &SimContext, scope: Scope, period: Period) -> Option<MacroView>;
```

`release_due`는 `finish_turn`의 마지막에 실행됩니다. `t − 시차`가 분기 말인 턴 `t`에 `stats_history`의 모든 범위에 대해 그 분기의 발표를 계산하고, 4분기 뒤에는 연간 증거로 연간 발표도 계산합니다. `published`는 `Period::published`(시차)만 적용합니다. `office_table`은 플레이어에 대한 `can_receive_scope` 확인을 그대로 둡니다. `macro_release`는 `published`의 수치를 문자열로 만들 뿐 새로 계산하는 것이 없습니다. 값은 `tests/js_safe_integers.rs`에 따라 정수 동전(Q16을 반올림)의 십진 문자열입니다. `web/src/sim/types.ts`의 클라이언트 타입은 이 작업 뒤에 빌더가 아니라 Claude가 씁니다.

- [ ] **1단계: 실패하는 테스트** (`tests/macro_accounts.rs`):
  - `a_release_is_not_readable_before_the_lag`(시차 2: `published`가 턴 `E + 1`, `E + 2`에서는 `None`, `E + 3`에서 `Some`).
  - `the_view_shows_what_was_published`: 모든 범위와 발표된 기간에서 `macro_release`의 각 줄을 다시 숫자로 읽으면 `published`의 수치와 같고, `office_table(.., Table::Gdp)`도 같은 숫자를 담습니다.
  - `a_release_is_the_same_after_a_save_between_close_and_release` (검토 초점 2): `E + 1`에 저장하고 불러와 `E + 3`까지 진행하면, 저장 없이 진행한 실행과 발표가 같습니다.
  - `the_release_is_in_the_save`: `저장 → 불러오기` 뒤에 한 턴도 진행하지 않고 `published`가 같은 수치를 줍니다.
  - `lag_zero_releases_in_the_closing_turn`.
- [ ] **2~4단계:** 실패, 구현, 작업 1의 두 테스트와 함께 통과. 커밋합니다.

### 작업 11: S5와 S6, 화폐, 유통속도, 수량 방정식 점검, 실질 잔액과 실질 이자

**파일:** 신규 `src/stats/macro_accounts/money.rs`. 수정 `src/stats/macro_accounts.rs`, `src/stats/office.rs`, `src/views/statistics.rs`.

**인터페이스 (제공):**

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Money {
    pub m0_mean_q16: Option<i128>,          // continents and the world only
    pub m1_mean_q16: i128, pub m2_mean_q16: i128,
    pub velocity: Option<Fx>,               // GDP_nominal / mean(M1); None when M1 is 0
    pub cambridge_k: Option<Fx>,            // mean(M1) / GDP_nominal; None when GDP is 0
    pub real_balances_q16: Option<i128>,    // mean(M1) × 10000 / CPI (year-2 basket)
    pub check: Option<QuantityCheck>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuantityCheck {                  // raw Fx; change on the period before
    pub dln_m: i64, pub dln_v: i64, pub dln_y: i64,
    pub dln_p_deflator: i64, pub residual_deflator: i64,          // dln_m + dln_v − dln_p − dln_y
    pub dln_p_cpi: Option<i64>, pub residual_cpi: Option<i64>,    // the gap of the two price measures
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RealRates { pub inflation: Fx, pub loan_nominal: Fx, pub loan_real: Fx, pub bond_nominal: Option<Fx>, pub bond_real: Option<Fx> }
pub fn money(totals: &RegionalTotals, weeks: u32, gdp_nominal: i128, cpi: Option<i128>) -> Money;
pub fn quantity_check(now: (&Money, &Real), before: (&Money, &Real), cpi: Option<(i128, i128)>) -> Option<QuantityCheck>;
pub fn real_rates(inflation: Fx, loan: Fx, bond: Option<Fx>) -> RealRates; // (1 + i) / (1 + π) − 1
```

출처: 화폐 평균은 작업 4의 것입니다. CPI는 `price_index::table`의 2년 차 바구니 행이며, 표 행 대신 숫자를 돌려주는 `pub(super) fn`으로 읽습니다. 인플레이션은 대륙의 발표 `π`(`FinanceState::published_inflation`)입니다. 대출 금리는 국가의 `FinanceState::loan_rate`입니다 (대륙과 세계는 소속 국가를 `nation_total`로 가중 평균). 채권 수익률은 작업 7에서 대륙의 가장 낮은 값입니다. `RealRates`는 국가, 대륙, 세계에 대해 발표합니다. 분기의 유통속도는 분기 기준(분기 GDP를 분기 평균 M1으로 나눔)이고 연간은 연 기준입니다.

전반(수준 값, `real_rates`)에는 `fxmath`가 필요 없습니다. `quantity_check`는 `Fx::ln`이 필요하므로 그것이 들어온 뒤에 만들고, 그때까지 `check`는 `None`입니다.

- [ ] **1단계: 실패하는 테스트**:
  - `velocity_times_money_is_nominal_gdp`(`velocity`에 `m1_mean`을 곱한 값이 GDP에서 2¹⁶당 동전 하나 이내. 정수 반올림뿐).
  - `k_is_the_inverse_of_velocity`(`k × V`가 1에서 2⁻¹² 이내).
  - `m2_is_at_least_m1`, 그리고 대륙과 세계 범위에서 `m0_is_at_least_m1` (`M1 = M0 −` 은행 자기 몫 동전).
  - `no_m0_below_a_continent`, `velocity_is_absent_when_money_is_zero` (검토 초점 4, 5).
  - `the_quantity_check_closes_with_the_deflator`: 점검 값이 있는 모든 범위와 기간에서 `residual_deflator.abs() <= 256`(원시값, 2⁻⁸: `ln` 여덟 번이 각각 2⁻¹², 그리고 `V`와 `P`의 반올림). CPI 줄에는 단언하지 않습니다. 그 잔차는 두 물가 지표의 차이입니다 (설계 S5).
  - `fisher_is_exact_at_zero_inflation`(`loan_real == loan_nominal`), `the_real_rate_falls_as_inflation_rises`.
- [ ] **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 11b: H9, 오쿤 적률 (`fxmath` 필요)

**파일:** 신규 `src/stats/series/okun.rs`. 수정 `src/stats/series.rs`, `src/stats/macro_accounts.rs`, `src/stats/save/series.rs`.

**인터페이스 (제공):**

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OkunMoments {            // raw Fx
    pub mean_du: i64, pub mean_gap: i64, pub cov: i64, pub var_gap: i64,
    pub last_unemployment: i64, pub trend_ln_y: i64, pub years: u8,
}
impl OkunMoments {
    pub(crate) fn observe_year(&mut self, unemployment: Fx, real_gdp_q16: i128, lambda_year: Fx);
    pub fn coefficient(&self) -> Option<Fx>; // cov / var_gap; None under 3 years or when var_gap is 0
}
pub type OkunBook = BTreeMap<Scope, OkunMoments>;
```

연간 발표 때, 실질 GDP가 있는 범위마다: `u = 1 − employment_bps / 10000`(그해의 지역 합계), `gap = ln Y − trend_old`, `trend ← λ·trend + (1 − λ)·ln Y`(첫해에는 `trend = ln Y`, `gap = 0`). 둘째 해부터 `du = u − last_unemployment`를 구하고, 평균, 공분산, `var_gap`을 H6처럼 갱신합니다.

- [ ] **1단계: 실패하는 테스트**: `a_steady_economy_has_zero_gap_and_no_coefficient`, `unemployment_that_rises_as_output_falls_gives_a_negative_coefficient`(손으로 만든 6년 계열), `no_coefficient_under_three_years`.
- [ ] **2~4단계:** 실패, 구현, 통과. 커밋합니다.

### 작업 12: 게이트와 문서

- [ ] **1단계:** `tests/stats_series.rs`의 `no_float_in_the_statistics_engine`: `src/stats/` 아래 모든 `.rs` 파일을 읽어 `#[cfg(test)]` 항목 밖에 `f32`나 `f64`가 있으면 실패합니다. 표시 전용 값이 저장에 들어갈 수 없음을 확인하는 검사입니다. `tests/macro_accounts.rs`의 `two_runs_of_one_seed_publish_the_same`(두 번 만들어 3년: `MacroReleases`가 같음)와 `releases_are_equal_with_one_and_four_workers`.
- [ ] **2단계:** `agent-rules.md` 4절의 푸시 전 게이트를 규칙 13의 `fes-golden check`와 함께 실행합니다. `all 1561 comparisons match; final hash match`를 기록합니다.
- [ ] **3단계:** 프리 월드 3년 뒤 `stats.history` 섹션 크기를 이 패키지 전후로 보고하고, 전체 규모 월드의 0턴 가격 셀 수와 섹션 크기를 보고합니다 (빌드만, 실행 없음).
- [ ] **4단계:** `Docs/GDD/02_Data_Formats.md`에 `stats.history` 버전 25와 새 부분을 적습니다. `Docs/GDD/systems/SYS_BANKING.md`에 새 통계청 표 둘과 S1~S6의 줄을 작업 8의 역할과 함께 적습니다.
- [ ] **5단계 (사용자 승인이 있을 때만):** "턴당 예상 비용"의 프로브 이름을 보기 위한 전체 규모 1년 계측 실행 한 번.

---

## 설계 9절의 테스트가 도는 곳

| 설계의 점검 | 테스트 | 작업 |
|---|---|---|
| 세계 범위에서 GDP 세 방식 일치 (소득은 정확히, 지출은 이름 붙은 평가 줄과 함께) | `gdp_three_ways_agree_at_world_scope`, `the_valuation_line_is_built_from_postings` | 9 |
| 수량 방정식 잔차가 반올림 이내 | `the_quantity_check_closes_with_the_deflator` | 11 |
| 유휴 사유 합이 1000퍼밀 | `idle_shares_sum_to_1000` | 4b |
| `HHI ≤ 1000000` | `hhi_is_at_most_one_million` | 5 |
| 저장·불러오기 뒤 같음 | `the_section_is_the_same_after_save_and_load`, `the_release_is_in_the_save` | 1, 10 |
| 같은 시드 두 번 실행이 같음 | `two_runs_of_one_seed_give_one_section`, `two_runs_of_one_seed_publish_the_same` | 1, 12 |
| 저장에 D 등급 값 없음 | `no_float_in_the_statistics_engine` | 12 |
| 발표가 뷰에 보이는 것과 같음 | `the_view_shows_what_was_published` | 10 |
| SFC 잔차 0 | 유지, 손대지 않음 | - |
| 피셔 지수가 라스파이레스와 파셰 사이 | S7, 이 패키지 밖 | - |

## 이 패키지에 없는 것

S7~S18, F1~F17, 모든 의사결정 사용 (설계 구현 단계 3의 후반, 4, 5), `fxmath` 자체 (단계 1, 브랜치 `claude/fxmath`), 은화 전환 (설계 12절), 클라이언트의 통계 창. **발표 시점 둘은 그대로 둡니다** (리드의 답 4): `finance_system::publish`는 연간 금융 수치를 새해에 시차 없이 계속 발표하고, 이 패키지의 발표는 통계청 시차 2주를 따릅니다. `publish`를 통계청 시차에 맞추는 일은 뒤 단계입니다. **채권 시장 없음**: H3은 적용 이율이며 시장 수익률이 아닙니다.

## 자체 검토

- 설계 대응: H1 작업 6, H2 작업 2, H3 작업 7, H4 작업 3, H5 작업 4b, H6 작업 6, H7·H8 작업 5, H9 작업 11b, 저장 단계 작업 1, S1·S4 작업 8, S2·S3 작업 9, S5·S6 작업 11, 발표와 시차 작업 10, 9절은 위 표.
- H4와 H7은 상태를 더하지 않고, H8과 통화 지표는 이미 있는 기록 안에 둡니다 (C5, C7, C8). 설계 4절의 문구("모두 추가")와는 다르지만 그 취지를 따릅니다.
- 이 계획이 확인하지 못한 것: 채권 행(C12), 그리고 평가 줄 가운데 얼마를 기장으로 만들 수 있는지(리드의 답 1b). 둘 다 "먼저 읽기" 또는 "멈추고 보고" 단계가 있습니다.

## 리드가 정한 것, 2026-12-22

첫 초안(`ced8138a`)의 열린 질문 여덟 개와, 계획에 반영한 리드의 답입니다. 설계 수정 사항 C1~C13은 받아들여졌고, 리드가 이에 따라 설계 문서를 고칩니다.

| # | 질문 | 답 | 반영한 곳 |
|---|---|---|---|
| 1a | 소득이 기록된 계열로 맞습니까? | DEC-142와 사용자 워크북처럼 유통 마진에서 맞춥니다. 소득 테스트는 마진이 아니라 기장을 증명합니다 | 작업 8 |
| 1b | 지출이 맞습니까? | 억지로 0에 맞추지 않습니다. "평가와 보유 손익, 부패, 생산에 없는 매매 차익"이라는 이름 붙은 줄 하나를 표에 보입니다. 세계 범위에서 생산 = 소득이 정확히, 생산 = 지출 + 그 줄이 정확히 성립합니다. 그 줄은 기장이 있는 곳에서는 기장으로 만들고, 차액일 수밖에 없는 부분은 표의 주석에 그렇게 적습니다 | 작업 9 |
| 2 | 생산물세 | 조사를 먼저 합니다. 생산물세와 다른 세금이 섞인 호출 지점이 나오면 작업을 멈춥니다. 리드 없이 새 `TransferKind`는 없습니다 | 작업 8의 1단계 |
| 3 | 채권 수익률 | 여기서는 채권 시장을 계획하지 않습니다. H3은 채권에 지금 붙는 이율(발행 때 이율 + 발행자의 현재 가산금리)입니다. 시장 수익률이 아닙니다 | 작업 7 |
| 4 | 발표 시점 둘 | `publish`는 그대로 둡니다. 뒤 단계입니다 | 이 패키지에 없는 것 |
| 5 | `HomeOutput` | 생산과 소비에 같은 값으로, 독립된 줄로 넣습니다 (SNA의 자가 생산) | 작업 8, 9 |
| 6 | H6과 H8의 범위 | 지역까지 범위별로 둡니다. 지역은 작업 12의 크기 보고 뒤 리드의 승인이 있을 때만 뺍니다 | 작업 5, 6, 12 |
| 7 | `λ` 셋 | 밸런싱 단계용 Draft 설정 키입니다 | 작업 1 |
| 8 | `fxmath` 이름 | `claude/fxmath`가 푸시되면 그 이름을 따릅니다 | 작업 6, 11, 11b |

## 리드에게 남기는 열린 질문

없습니다.
