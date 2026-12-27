# 엔진 성능 목표(총 시간 10%) 독립 검토 보고서

- **검토 대상 커밋**: `e1edf93` (`origin/claude/relaxed-gates-83gt3t`)
- **검토 범위**: 원자료 CSV 2건(`fullscale-seed1-task2-run1.csv`, `fullscale-seed1-task2b-run1.csv`), 관련 보고서·계획서, Rust 엔진 코드(`engine/`) 읽기 전용 검증. 코드 수정 없음.
- **표기 규칙**: 〔원자료 재집계〕= 원자료 CSV 플레이 52주(`turn` 20..71, `kind` ∈ `{ordinary, quarter_open, year_open, quarter_close, year_close}`) 직접 재합산, 〔코드 확인〕= `e1edf93` 소스 직접 확인, 〔추정〕= 공학적 예상치.

---

## 1. 원자료 CSV 재집계 검증

기존 보고서(`Docs/superpowers/research/2026-12-16-speedup-direction/README.ko.md`)는 **서로 다른 3개 실행의 수치**(`engine-probe-baseline` 198.3 s 중앙값, `task2-run1.csv` 180.870 s, `task2b-run1.csv` 179.170 s)를 한 표에 섞고, **마감 4턴을 누락**했으며, 덧붙임 1건에서는 **`init`(선사시대) 턴 시간을 합산**했습니다.

| 항목 / CSV 행 이름 | 기존 주장 | `task2-run1.csv` (플레이 52주) | `task2b-run1.csv` (플레이 52주) | 판정 |
|---|---|---|---|---|
| 플레이 52주 합계 (`total`) | ~181 s | **180.870 s** 〔원자료 재집계〕 | **179.170 s** 〔원자료 재집계〕 | 일치 (`task2` 기준) |
| 평상 44턴 (`kind=ordinary`) | 66.5 s (1.5 s/턴) | **60.198 s** (1.368 s/턴) 〔원자료 재집계〕 | **57.078 s** (1.297 s/턴) 〔원자료 재집계〕 | **불일치** (198.3 s 기준선 값 혼입) |
| 분기 개시 3턴 (`kind=quarter_open`) | 76.1 s (~25 s/턴) | **70.262 s** (23.421 s/턴) 〔원자료 재집계〕 | **70.767 s** (23.589 s/턴) 〔원자료 재집계〕 | **불일치** (기준선 값 혼입) |
| 연 개시 1턴 (`kind=year_open`) | 36.7 s | **33.048 s** 〔원자료 재집계〕 | **34.568 s** 〔원자료 재집계〕 | **불일치** (기준선 값 혼입) |
| 분기 마감 3 + 연 마감 1 (`quarter_close`, `year_close`) | **누락** (48턴 계산) | **13.428 + 3.934 = 17.362 s** 〔원자료 재집계〕 | **13.007 + 3.750 = 16.757 s** 〔원자료 재집계〕 | **누락** |
| `begin:queue_facility_hires` | 43.9 s | **40.419 s** 〔원자료 재집계〕 | **43.917 s** 〔원자료 재집계〕 | **실행 혼입** (`task2b` 계측 오버헤드 +3.50 s 〔원자료 재집계〕) |
| 고용 큐 목적지 탐색 (`.../destination_scan_in_{direct,non_direct}`) | ~22.5 s | 미계측 | **12.506 + 9.959 = 22.465 s** 〔원자료 재집계〕 | 일치 (`in_direct` 12.506 s는 `row_zero_capacity` 21.856 s 안에 중첩 포함 〔원자료 재집계〕) |
| 고용 큐 `direct_trip` 용량 0 비율 | 8,303만 회 중 99.3% | 83,031,167 (`plan_direct.destinations`) 〔원자료 재집계〕 | 82,470,163 / 83,031,167 = **99.32%** 〔원자료 재집계〕 | 일치 (전체 호출자 합은 82,552,578 / 83,494,640 = **98.87%** 〔원자료 재집계〕) |
| 고용 큐 로트 수 / 고유 `(출발지, 상품)` | 130만 / ~3.6만 | 1,300,262 / 미계측 〔원자료 재집계〕 | **1,300,262 / 35,768** 〔원자료 재집계〕 | 일치 |
| 원격 판매 목적지 탐색 (`facility_remote_sale/.../destination_scan_*`) | ~10.6 s (`README.ko.md:98`) | 미계측 | **0.185 + 8.754 = 8.939 s** 〔원자료 재집계〕 | **과장** (10.629 s는 `init` 턴 1.690 s 합산 오기 〔원자료 재집계〕) |
| `merchants/wholesale_bids` / `wholesale_bids/retail_queue` | 21.0 s / 16.1 s (772만 회) | **20.986 s / 16.074 s (7,718,984회)** 〔원자료 재집계〕 | 20.311 s / 15.520 s (7,718,984회) 〔원자료 재집계〕 | 일치 (`task2` 기준) |
| `agents.facility_remote_sale` / `non_direct` | 19.0 s / 11.1 s | **19.015 s / 11.069 s** 〔원자료 재집계〕 | 18.625 s / 10.838 s 〔원자료 재집계〕 | 일치 (`task2` 기준) |
| `contracts/signing_loop` / `carriage_sides` | 13.2 s / 12.0 s (21,913회) | **13.194 s / 11.955 s (21,913회)** 〔원자료 재집계〕 | 13.567 s / 12.302 s (21,913회) 〔원자료 재집계〕 | 일치 (`task2` 기준) |
| `open_quarter/checkpoint_capture` | 115회, 16.55 GB, 13.6 s, 복원 0회 | **115회**(승계 111 + 개시 4), **16.553 GB**, **13.576 s**, 복원 **0회** 〔원자료 재집계〕 | 115회, 16.553 GB, 12.892 s, 복원 0회 〔원자료 재집계〕 | 일치 (`task2` 기준) |
| `quarter_close/archive` / `archive_compress` | 9.4 s / gzip 9.0 s | **9.435 s / 8.983 s** 〔원자료 재집계〕 | 9.387 s / 8.945 s 〔원자료 재집계〕 | 수치 일치 (형식은 gzip이 아닌 **zlib/DEFLATE 수준 6**, `engine/fes-sim/src/stats/save/journal_archive.rs:120` 〔코드 확인〕) |
| `economy.pricing` / `finish:operating_arrears` / `agents.production` | 7.5 / 6.6 / 4.3 s | **7.465 / 6.603 / 4.337 s** 〔원자료 재집계〕 | 6.999 / 6.461 / 4.118 s 〔원자료 재집계〕 | 일치 (`task2` 기준) |
| 화물 조회 (`cargo.lookups`, `cargo.lookup_table_rows`) | 293,317회 × ~3,150행 | **293,317회 / 923,351,881행 (평균 3,148.0행)** 〔원자료 재집계〕 | 동일 〔원자료 재집계〕 | 일치 (단 `stage`/`unstage` 내부 선형 탐색은 **미집계** 〔코드 확인〕) |

---

## 2. "약 5.8배 상한" 반증 및 "미귀속 ~31 s"·평상 턴 내역

**"약 5.8배 상한(`181 / 31`)" 계산은 타당하지 않습니다.**
- `task2-run1.csv` 플레이 52주에서 최상위 행(`/` 없는 시스템 행)의 합은 **180.870 s**로 `total`(**180.870 s**)과 정확히 일치(`diff = 0.0000 s`)하며, `outside_timers`는 **0.0118 s(0.0065%)**에 불과합니다 〔원자료 재집계〕.
- "어디에 쓰이는지 모르는 약 31 s"는 미계측 구간이 아니라 **기존 보고서가 150 s 합산에서 누락한 이미 계측된 시스템 34.36 s** 〔원자료 재집계〕입니다 (`task2-run1.csv` 기준):
  - `agents.merchants` 중 `wholesale_bids` 제외분 **8.654 s** (`merchants/execute` 3.823 s + `refresh_needs` 0.613 s + **미분할 4.218 s**) 〔원자료 재집계〕
  - `agents.labor`(`payroll/run_payroll`) **7.459 s** 〔원자료 재집계〕
  - `agents.banks` **5.094 s** (`bank/auctions` 4.573 s) 〔원자료 재집계〕
  - `finish:company_tax` **3.484 s** 〔원자료 재집계〕
  - `agents.requests` **2.433 s** 〔원자료 재집계〕
  - `finish:stats` 중 `archive` 제외분 **2.037 s** (`quarter_close/fold` 1.293 s 등) 〔원자료 재집계〕
  - `agents.credit` **1.501 s**, `begin:open_quarter` 중 `apply_opening` 제외분 **1.132 s**, `begin:refresh_sale_currencies` **0.913 s**, `agents.defense` **0.670 s**, `contracts/run_week` **0.371 s**, 기타 43개 행+`outside_timers` **0.549 s** 〔원자료 재집계〕.
- 평상 44턴(**60.198 s**, 턴당 **1.368 s** 〔원자료 재집계〕)의 **95.3%** 〔원자료 재집계〕는 상위 9개 시스템(`merchants` 25.346 s, `pricing` 6.466 s, `labor` 6.198 s, `operating_arrears` 5.485 s, `banks` 4.323 s, `production` 3.757 s, `company_tax` 2.819 s, `requests` 2.098 s, `credit` 1.283 s 〔원자료 재집계〕)입니다.

### 코드에서 추가로 확인한 구체적 낭비 (`e1edf93`)

1. **임시 적재(`stage`/`unstage`)의 미계측 `CargoTable::find` 선형 탐색 — 합계 ~11.1 s** (`queue_facility_hires` 5.540 s + `facility_remote_sale/best_sale` 미분할 ~5.53 s 〔원자료 재집계〕):
   - `engine/fes-sim/src/agents/facilities/remote_sale.rs:173, 183, 262, 304-321`이 로트 **2,624,797건** 〔원자료 재집계〕마다 `add_titled_lot`/`take_available_title`을 호출하고, 매 건마다 `engine/fes-sim/src/agents/cargo.rs:455-457, 488-492, 651-668` 및 `cargo/carriage.rs:96-126`이 ~3,150행을 **4회 선형 훑기**합니다 〔코드 확인〕. `collect_holders`(`cargo.rs:698-706`)도 O(N²)입니다 〔코드 확인〕.
2. **도매 입찰(`20.986 s`): `schedule`의 매 셀 전 그룹 선형 스캔 + `retail_queue`의 서브트리 중복 시뮬레이션** 〔원자료 재집계〕:
   - `engine/fes-sim/src/economy/markets.rs:185-188`: `prepare_wholesale_bids`(`merchants/system.rs:507-518`)가 이미 도매상 ID를 넘기는데도, 셀 **1,647,145회** 〔원자료 재집계〕마다 `0..groups.count()`를 선형 훑고 `wholesale_tax_rates`로 `Vec`을 할당합니다 〔코드 확인〕.
   - `engine/fes-sim/src/agents/demand_forecast.rs:682-755, 778-783`: **7,718,984회** 〔원자료 재집계〕마다 정적 트리 `collect_subtree`+정렬, `BTreeMap` 2개 할당, `quote_owned_where(..., i32::MAX)` 전량 복사, 상위 시장(지역·국가·대륙)마다 하위 서브트리 중복 시뮬레이션을 수행합니다 〔코드 확인〕.
3. **은행 경매(`bank/auctions` 4.573 s, 턴마다 단조 증가)** 〔원자료 재집계〕:
   - `engine/fes-sim/src/agents/bank_system.rs:195-201, 402, 477-489`가 미종결 경매마다 매주 `MarketStore::has_title`(`economy/markets/lots.rs:353-358`)로 전 세계 모든 셀·로트를 선형 탐색합니다 〔코드 확인〕.
4. **급여(7.459 s) + 운영 체납(6.603 s) = 14.062 s의 전 에이전트 선형 스캔** 〔원자료 재집계〕:
   - `engine/fes-sim/src/agents/intermediation/hiring.rs:59-95`(`fund_group_cash`, **210,671회** 〔원자료 재집계〕)와 `hiring.rs:416, 439, 466`(`payable_without_reserve_limit`, **165,836회** 〔원자료 재집계〕)가 채무마다 `0..agents.count()`를 전수 탐색하며, `payable_without_reserve_limit`은 납부가 성공할 채무에도 먼저 실행됩니다 〔코드 확인〕.
5. **가격 결정(`pricing/serve_own` 5.269 s)의 전량 선반 복사** 〔원자료 재집계〕:
   - `engine/fes-sim/src/economy/pricing/reprice.rs:124-136` 및 `foreign.rs:100-125`가 `has_foreign()`이 참이면 필요 수량(`funded`)과 무관하게 `quote_shelf(..., i32::MAX)`로 모든 로트를 `Vec`에 복사합니다 〔코드 확인〕.
6. **계약 서명(`contracts/carriage_sides` 11.955 s, 21,913회)** 〔원자료 재집계〕:
   - `engine/fes-sim/src/agents/contract_system/signing.rs:212-246`: 거래회사가 자체 운송(`calendar.signing_plan`)으로 충분해도 그 전에 `self.carriers.options()`를 먼저 계산해 버립니다 〔코드 확인〕.
   - `engine/fes-sim/src/agents/contract_system/carriage_plan.rs:94-167`: 후보 행마다 `self_carriage_booked`(전체 계약 스캔), `has_cargo`(`CargoTable::collect` 전수 스캔+할당+정렬 후 `.is_empty()`만 확인), `has_open_carriage`, `aggregate_own_available`을 반복합니다 〔코드 확인〕.
7. **주간 법인세(3.484 s) + 계속 기업 정산(3.364 s)** 〔원자료 재집계〕:
   - `engine/fes-sim/src/agents/intermediation/tax_books/postings.rs:189, 219, 243`이 분기 누적 장부(`records` 2,812만, `goods` 945만, `accruals` 94만 〔원자료 재집계〕)를 매주 처음부터 끝까지 훑고, `profit_by_period`(`tax/weekly.rs:161-187`)도 분기 전체 발생건을 매주 스캔합니다 〔코드 확인〕.
   - `assess_pending_company_tax`(`tax/weekly.rs:259-264, 303, 307`)가 납세 그룹마다 `ledger.retain_accruals(...)`와 `pending.profits.retain(...)`을 호출해 O(그룹 × 발생건수)로 동작합니다 〔코드 확인〕.
8. **`agents.merchants` 미분할 4.218 s와 중복 `build_lines`** 〔원자료 재집계〕:
   - `engine/fes-sim/src/agents/merchants/system.rs:96, 107, 114, 408`: `lod_mode == 1`인데도 `pool_idle_groups`(`aggregate.rs:45-120`)가 매주 실행되고, `company_job_bookings`(`carriage_plan.rs:809-810`)가 매주 `CompanyCalendar::rebuild`를 호출하며, `utilisation::record_week`(`utilisation.rs:227-265`)가 매주 `CargoTable::basis_lots()` 전체를 순회합니다 〔코드 확인〕.
   - `build_lines`가 매주 `agents.production`(0.563 s 〔원자료 재집계〕)과 `agents.requests`(`requests/post.rs:55`), 분기 초 `remote_sale.rs:389`에서 중복 실행됩니다 〔코드 확인〕.
   - *(미확인: `agents.merchants` 미분할 4.218 s와 `open_quarter/apply_exits` 체크포인트 외 ~7.5 s 내부의 정확한 항목별 비율은 하위 타이머가 없어 코드상 의심 지점만 특정함.)*

---

## 3. 고용 큐 목적지 탐색 `(출발지, 상품, 기간)` 공유의 정확성 검증

**결론: `scan_destinations()` 결과(`Vec<i32>`)를 `(origin, good, horizon)`별로 한 번만 계산해 공유하는 것은 100% 정확히 같습니다** 〔코드 확인〕.

- `engine/fes-sim/src/agents/facilities/remote_sale/quotes.rs:320-330`이 읽는 입력은 오직 `MarketStore::market_count()`, `try_find_cell(node, lot.good)`(정적 시장-상품 카탈로그, `markets.rs:27-30, 490-497`), `RoadDistances::turns(lot.origin, node)`(월드 생성 `world/mod.rs:579` 및 선사시대 `history.rs:123`에서만 빌드되며 **플레이 중 불변**), 그리고 `(lot.origin, lot.good, self.horizon)`뿐입니다 〔코드 확인〕.
- 로트 수량·소유자·원가·순번, 시설, 그룹, 차량 용량, `assigned`, 난수, 가격, 재고량에는 전혀 의존하지 않습니다 〔코드 확인〕.
- `0..market_count` 오름차순 `Vec<i32>`을 유지하면 순회 순서·동률 처리가 100% 보존되며, 기존 `RoadDistances::within(origin, horizon - 2)`(`road_distance.rs:94-98`)을 쓰면 초기 채움 비용도 줄어듭니다 〔코드 확인〕.
- **경계 조건**:
  1. `plan_direct` 전체 결과 묶음 평가("같은 조건 lot 묶음")는 `lot.group`, `lot.facility`, `lot.fill`, `assigned` 변경(`remote_sale.rs:203`)에 의존하므로 `(origin, good, horizon)` 키만으로 공유할 수 없습니다 〔코드 확인〕.
  2. `direct_trip`에서 `if units <= 0 { return None; }`을 `self.load(...)` 앞으로 옮기는 것(`quotes.rs:562-586`)과 `facility_vehicle_room_with_inputs`의 목적지 무관 검사(`facility_direct.rs:85-122`)를 루프 밖으로 올리는 것도 100% 동일합니다 〔코드 확인〕.

---

## 4. 단계별 방향 기획(0~5단계) 평가 및 OOP·모듈화 색인 제안

### 기존 기획의 수정 필요 사항
1. **3a단계(`facility_remote_sale` 19.0 s) 오진**: 거리표(`RoadDistances`)는 이미 사전계산돼 있고(`road_distance.rs:14-86` 〔코드 확인〕), 19.0 s 중 ~14.5 s(`destination_scan` 8.94 s + `with_staged` ~5.53 s 〔원자료 재집계〕)는 고용 큐와 같은 저위험 낭비이므로 고위험 하한 가지치기 없이 **1단계**에서 함께 해소해야 합니다.
2. **4단계 빌드 설정 중복 기대**: `engine/Cargo.toml:19-23`에 `lto = true`, `codegen-units = 1`이 이미 적용돼 있습니다 〔코드 확인〕. 남은 빌드 최적화는 **PGO + mimalloc**입니다.
3. **2b단계("기간분만 직렬화") 오해 및 다이제스트 영향**: `journal_archive.rs:293`에서 이미 분기마다 `world.journal.clear()`를 호출합니다 〔코드 확인〕. 또한 `ArchivedPeriod::write`(`journal_archive.rs:69-80`)가 압축 바이트를 저장하므로 `zlib-rs`/수준 1 교체 시 세이브 형식 호환은 유지되지만 턴별 `sha256(저장 바이트)` 다이제스트는 달라집니다 〔코드 확인〕.
4. **평상 턴 저위험 O(N²) 3종(22.1 s: `labor`+`arrears` 14.06 s, `bank/auctions` 4.57 s, `company_tax` 3.48 s 〔원자료 재집계〕)**을 2단계로 앞당겨야 합니다.

### OOP·모듈화 색인 구조 제안
1. **`CargoTable` 내장 캡슐 색인 (`CargoIndex`)**: 비공개 `FxHashMap<(i32, i32), usize>` + `FxHashMap<i32, SmallVec<[usize; 4]>>`을 변이 메서드 내부에서만 동기화(세이브 형식 불변, `debug_assert!` 일관성 검사). `stage`/`unstage`(~11.1 s)와 `cargo.lookups`, `has_cargo`를 일괄 O(1)화.
2. **패스/턴 단위 불변 색인 객체 (`QuoteInputs` 확장 + `TurnIndex`)**: `DestinationCache` + `ready_automated`(고용 큐·원격 판매 공용), `EmployerRowIndex`(급여·체납·승계 공용), `ActiveTitleIndex`(은행 경매), `JournalWeekCursor`(법인세).
3. **계층형 수요 예측기 (`RetailQueueBatch`)**: 상품·정산턴별 1회 bottom-up 트리 순회 + 기존 `RetailProjection::at` 1:1 섀도 테스트.

---

## 5. 총 시간 10%(18.1 s) 현실성과 승인 필요 항목

- **조건 100% 준수(단일 스레드·정확 결과·세이브 호환)**: **~25~42 s (약 4.3~7.2배)** 〔추정〕 (분기·연 개시 4턴 103.3→10~18 s, 평상 44턴 60.2→12~22 s, 마감 4턴 17.4→4~6 s, PGO+mimalloc ~10~20% 〔추정〕). 단일 스레드만으로 18.1 s는 상한 경계선입니다.
- **10%(≤18 s) 안정 달성을 위한 소유자 승인 필요 항목**:
  1. **결정론적 병렬 계획 / 순차 커밋**: 단일 스레드 최적화 후 남은 읽기 전용 대량 계산(도매 입찰·고용/원격 판매·계약·가격) 병렬화(6~8코어 1.8~2.5배 〔추정〕 → **~12~18 s, 10~15배** 〔추정〕). 코어 수별 다이제스트 동일성 테스트 필수.
  2. **장부 보관 압축 변경**: `zstd`(세이브 v18, 기존 DEFLATE 읽기 호환 유지) 또는 **비동기 압축 스레드**로 ~9 s 〔원자료 재집계〕 체감 제거.

---

## 6. 메모리(최대 사용량·누수·단편화) 측정 방법

1. **`dhat-rs` 힙 프로파일** (`debug = 1` 릴리스)로 fullscale seed 1을 **13 / 52 / 104주** 실행해 `total_bytes`(churn), `max_bytes`(`t-gmax`), 분기 마감 직후 `curr_bytes` 추이(턴 25, 38, 51, 64, …, 116), `t-end` 기록.
2. **OS RSS / Windows Commit**: Linux `VmRSS`/`VmHWM`, Windows `GetProcessMemoryInfo`(`WorkingSetSize`/`PeakWorkingSetSize`/`PrivateUsage`)를 턴별 CSV로 기록.
   - 분기 마감 후 `dhat curr_bytes` 상승 → 논리적 누적/누수(`carriage_progress`, 미종결 `AuctionTable`, `journal_archive.periods`).
   - `curr_bytes` 평탄 + `PrivateUsage`/`VmRSS` 계단식 상승 → 할당자 단편화(체크포인트 144 MB × 115회 제거 및 `mimalloc` 비교).
3. **주요 컨테이너 분기별 크기 로깅**: `journal_archive.periods`, `MarketStore.lots`, `carriage_progress`, `AuctionTable`, `CargoTable`의 `len`/`capacity`/추정 바이트 기록.

---

## 종합 정리

- **동의하는 점**: 낭비 제거 우선 순서, 턴별 다이제스트·불변식·섀도 검증 체계, 핵심 4대 병목(`queue_facility_hires`, `wholesale_bids`, `checkpoint_capture`, `carriage_sides`), 병렬화 승인은 단일 스레드 작업 후 재측정으로 판단하는 원칙.
- **다르게 보는 점**: "미귀속 ~31 s → 5.8배 상한"은 오계산(`outside_timers` 0.012 s, 누락된 34.4 s는 이미 CSV에 존재); 3개 실행 수치 혼입 및 마감 4턴(17.4 s) 누락, 원격 판매 목적지 탐색 10.6 s는 `init` 합산 오기(실제 8.94 s); LTO/`codegen-units=1`·거리표·기간분 직렬화는 이미 적용됨; 원격 판매는 고위험 3a가 아닌 저위험 1단계 대상(~14.5 s); 단일 스레드 정확 최적화 도달 범위는 2~3.5배가 아닌 **~4.3~7.2배** 〔추정〕.
- **추가로 찾은 낭비**: `stage`/`unstage` `CargoTable::find` (~11.1 s), `bank/auctions` `MarketStore::has_title` 전 세계 스캔 (4.57 s, 증가), `markets.rs:185` 매 셀 전 그룹 스캔 (3.48 s), `pricing/serve_own` `quote_shelf(i32::MAX)` (5.27 s), `tax/weekly.rs:307` 그룹별 `retain_accruals` (3.36 s), `signing.rs:214` 불필요 `options()` 선계산 + `carriage_plan.rs:114` `has_cargo` 전수 스캔·정렬, `merchants` 미분할 4.22 s(`lod_mode == 1` `pool_idle_groups`, 매주 `CompanyCalendar::rebuild`, `utilisation::record_week` 화물 전체 순회), `build_lines` 중복 호출.
- **권장 순서**: (0) `merchants` 미분할 4.2 s·`apply_exits` 7.5 s 계측 보강 + 3회 반복 측정(Windows 포함) + `dhat-rs`/RSS(13/52/104주) → (1) `QuoteInputs` 목적지 캐시 + `direct_trip` 조기 반환·행 호이스팅 + `CargoTable` 내부 색인 (~50~55 s 대상) → (2) 평상 턴 O(N²) 일괄 제거(`EmployerRowIndex`, `ActiveTitleIndex`, `JournalWeekCursor`, `settle_continuing` 일괄 정리, `serve_own` 수량 제한, `lod_mode == 1` 스킵·`build_lines` 공유) → (3) `RetailQueueBatch` + `markets.rs:185`, `carriage_sides`, 승계 체크포인트 대체 → (4) `zlib-rs` L1 + 2차 프로파일 + Windows PGO/mimalloc → (5) 18 s 초과 시 소유자 승인 후 결정론적 병렬 계획·`zstd`/비동기 압축.
