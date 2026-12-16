# 엔진 리팩토링 전 측정 기록 · 2026-12-16

**먼저 분기 첫 주의 턴 시작·종료 시간을 분리해 측정한다.** 대규모 월드에서 26·39·52·65턴은 각각 53.33초, 54.16초, 117.33초, 72.44초였다. 네 턴이 52주 실행 시간의 75.2%를 차지한다. 일반 주와 연초의 병목 후보가 다르다.

## 플레이 경로의 시간

기준 커밋은 codex/test-restructure의 d71c77ec4ed76109524d38bd8c0772c884de74d6이다. Ryzen 7 2700, 물리 메모리 약 16GiB, Windows, Rust 1.99.1, 릴리스 최적화 3, LTO, 코드 생성 단위 1을 사용했다. 기본 모듈, 배포 데이터, 시드 1, LOD 1, 초기 규모 설정 1, 플레이어 명령 없음. 각 데이터에서 일반 실행과 계측 실행을 각각 새 월드로 한 번씩 순차 실행했다. 백그라운드 부하를 통제하지 않았으며 추세와 분산은 확인하지 않았다.

| 구간 | 자유 모드 | 대규모 월드 |
|---|---:|---:|
| 데이터·지도 로드 및 빌더 준비 | 0.022초 | 0.017초 |
| 파이프라인 초기화 및 시작 배정 | 0.294초 | 25.025초 |
| 사전 역사 및 준비 기간 | 1.357초 | 49.346초 |
| 플레이어 도착까지 누계 | 1.673초 | 74.388초 |
| 플레이 52주 합계 | 2.903초 | 395.206초 |
| 일반 주 44회 평균 | 24.21ms | 1,741.75ms |
| 일반 주 중앙값 | 23.40ms | 1,645.22ms |
| 연초 제외 분기 첫 주 3회 평균 | 317.11ms | 59,977.01ms |
| 연말 제외 분기 말 3회 평균 | 130.04ms | 5,522.61ms |
| 연말 51턴 | 123.23ms | 4,736.79ms |
| 연초 52턴 | 372.95ms | 117,333.38ms |

자유 모드는 사전 역사 26주 뒤 26~77턴, 대규모 월드는 20주 뒤 20~71턴이다. 실제 시간은 Simulation::step 호출 기준으로 집계했다. 화면 렌더링과 저장·불러오기 시간은 포함하지 않았다. 연초와 연말은 각 한 번만 관측했다.

## 추가 계측 순서

별도 step_clocked 실행에서 대규모 52주 합계는 394.478초였다. 아래 경로는 engine/fes-sim/src 기준이다.

1. pipeline.rs:128–151의 개별 타이머 밖에 237.30초(60.2%)가 있다. 연초를 제외한 분기 첫 주에는 86.3%다. begin_turn(203행), finish_turn(240행), 기타 호출 비용을 먼저 나눈다. queue_facility_hires(215·225행), open_quarter(227행), relocation::dispatch(231행), stats::finish_turn(270행)을 각각 측정한다. 현재 자료로는 이 중 어느 함수가 주원인인지 확정할 수 없다.
2. 연초 52턴은 agents.contracts가 45.6%다. 계약 시스템의 52주 합계는 55.82초(14.1%)다. 연초 계약 대상 수와 평가 횟수를 함께 기록한다.
3. 일반 주에는 agents.merchants가 41.4%다. 52주 누계로는 상인 37.01초(9.4%), 시설 원격 판매 27.71초(7.0%), 가격 결정 10.38초(2.6%)다. 자유 모드 계측에서는 상인이 23.5%, 시설 원격 판매가 16.9%였다.
4. 초기 로딩 개선은 시작 배정과 사전 역사를 별도로 비교한다. 프로필 실행은 일반 실행의 이벤트 보고서 변환을 거치지 않는다. 두 실행의 시간 차이로 함수별 비용을 추정하지 않는다.

## 검증과 인계

- 14c 52e5b4b는 R-86에서 승인했다. 계획 ed3ed60, 작업 1~5는 409841e, 90e7e04, fae90e2, a127e44, d71c77e 순이다. R-87은 이용률 대조 기준을 분기 직전 38주로 잡았다. R-88·89는 실제 작성 시점과 저장 제외 표의 독립 검토, R-90은 예치금 누락 대조와 임시 파일 위치를 기록했다.
- 전체 검사는 Nextest 0.9.152, 병렬 6개, 테스트 최적화 2, 디버그 정보 0, 빌드 제외 1,857.822초였다. 1,256건 중 1,251건 통과, 5건 실패, 39건 제외다. Nextest 종료 100, Plan 3 비교기 종료 0이다. 계약 문구 3건, 시나리오 재개 거절, 해외 판매 6/12의 사유가 일치한다. [실행 로그](D:/FES-target/test-restructure/t6/full.txt)와 [비교 결과](nextest-compare.txt)를 참조한다. 기존 14b 5,584.563초 대비 약 66.7% 단축은 검사 구성 변경을 포함한다. 실제 게임 속도 개선율로 사용하지 않는다.
- 작업 6은 사용자 요청으로 보류했다. 장기 목록 25건만 확인했다. 최종 빠른·장기 검사, 최종 비교 독립 검토, 작업 6 커밋, Plan 3 Simulation acceptance와 한·영 보고서는 남아 있다. 이번 성능 표본으로 경제적 인수 조건을 판정하지 않았다. [규칙 변경 초안](D:/FES-target/test-restructure/refactor-baseline/task6-rules.patch)은 적용하지 않고 보관했다.
- 대규모 테스트의 공유 파일에만 C:/FES-large-tests를 사용했다. 동일한 157,679,753바이트 파일의 생성~마지막 수정 시각 기준 SSD 42.6MB/s, HDD 54.2MB/s다. 시스템 캐시가 포함된 파일 한 건이며 HDD 비교 실행은 요청으로 종료했다. 실제 저장장치 성능이나 전체 소요 시간 우열은 미확정이다.
- 다음 측정에서는 변경 전후 같은 조건을 유지해 구간별 시간과 처리 건수를 비교한다. 회귀 확인 시 통화별 잔액과 실제 결제·정산, 계약 결과, 이벤트 순서를 별도로 검증한다. 게임 규칙·수치·저장 형식은 변경하지 않았다.

## 재현

[측정 코드](src/main.rs), [원자료](times.csv), [집계](summary.txt), [집계 코드](summary.py). 아래 명령은 저장소 루트에서 실행한다.  원본 CSV를 보존하려면 새 파일명을 사용한다.

```powershell
Set-Location 'Docs/superpowers/research/2026-12-16-refactor-baseline'
$env:CARGO_TARGET_DIR='D:/FES-target/test-restructure/native'
$env:CARGO_BUILD_JOBS='4'
cargo build --locked --release
& "$env:CARGO_TARGET_DIR/release/fes-refactor-baseline.exe" '../../../../data' > repeat.csv
```

summary.py는 times.csv를 읽는다. total은 턴 합계이며 개별 시스템과 다시 더하지 않는다. dispatch는 단계별로 여러 번 기록된다.

## 프로브 기준 측정 (계획 2026-12-16-engine-probe-baseline, 작업 3)

행과 턴 구분은 `src/lib.rs`, 옵션은 `src/main.rs`에 설명한다. `--dataset s1`은 `engine/fes-sim/tests/scenario_play`와 같은 방식(`SimulationBuilder::from_data(...).scenario(def)`, 시드는 시나리오의 11)으로 대규모 데이터 위에 `s1_first_venture`를 만들고, 시작 53주 각각을 `pipeline.advance`(일반 측정) 또는 `step_clocked`(프로파일 측정) 단위로 잰다. 사전 이력 적용, 시나리오 개장 예치, 도착은 주별 행 밖에 있다. `--startup-limit N`은 짧은 점검용이다. 집계는 `../2026-12-16-engine-probe-baseline/summary.py`로 한다.

```bash
cd Docs/superpowers/research/2026-12-16-refactor-baseline
export CARGO_TARGET_DIR=/home/user/fes-target-b/harness CARGO_BUILD_JOBS=4
cargo build --locked --release
for i in 1 2 3; do "$CARGO_TARGET_DIR/release/fes-refactor-baseline" ../../../../data --dataset s1 \
  > ../2026-12-16-engine-probe-baseline/raw/s1-seed11-run$i.csv; done
```

WASM(각 1회, 프로파일 측정, `performance.now`; `wasm-bindgen-cli` 0.2.100과 `wasm32-unknown-unknown`이 설치된 엔진 툴체인 1.99.1 필요; `wasm-opt` 미적용):

```bash
export CARGO_TARGET_DIR=/home/user/fes-target-b/harness-wasm CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner
for case in fullscale_seed1 s1_seed11; do
  cargo +1.99.1 test --locked --release --target wasm32-unknown-unknown --test wasm -- --include-ignored --nocapture $case \
    | grep -E '^(dataset|fullscale|s1),' > ../2026-12-16-engine-probe-baseline/raw/wasm-$case-run1.csv
done
python3 ../2026-12-16-engine-probe-baseline/summary.py ../2026-12-16-engine-probe-baseline/raw/*.csv
```

## 동일성 검사 도구 (계획 2026-12-16-engine-exact-speedups, 작업 1)

- `--digest PATH`는 PATH에 `dataset,phase,turn,save_sha256,events,events_sha256`을 쓴다(`src/digest.rs`). 시작 배정 직후 한 행(`opening`, 턴 -1), 시작 주(`startup`)와 플레이 주(`play`)마다 한 행이며, 저장 바이트의 SHA-256, 그 주의 이벤트 수, 전달 순서대로 이어 붙인 이벤트 `Debug` 문자열의 SHA-256을 기록한다. 한 번 실행에 데이터셋 하나, 측정 방식 하나만 받는다. 시간 행은 그대로 표준 출력으로 나간다.
- `--invariants`는 같은 시점마다 `src/invariants.rs`를 검사하고, 첫 위반에서 단계·턴·대상을 담아 실행을 실패시킨다. 주화(대륙별 통화량 = 주화 공급, `tests/coin_conservation.rs`와 같은 식), 상품(시장 로트·화물 로트·투입 창고 로트·의뢰 로트가 음수가 아니고, 시장 로트 합 = 진열대 합계, 화물 로트 합 = 행 수량, 투입 로트 합 = 칸 수량), 장부(새 현금·상품 기록은 양수이고 서로 다른 두 계정 사이이며, 창세 계정은 발행·초기 자본·상각에만 쓰이고, 마지막으로 닫힌 분기 이후이면서 현재 턴 이전 날짜다. 발생 기록도 양수이고 두 계정 사이), 계약(닫힌 운송 계약에는 운송 중 화물과 열린 대체 운송이 없고, 닫힌 판매 대행에는 진열대 보관분이 없으며, 공급 수량·예치금·청구권은 음수가 아니고 남은 채무는 양수), 소유(시설과 상인 및 그 운송 수단마다 유효한 소유자가 하나, 지분 행마다 시설 하나와 보유자 하나, 중복 없음).
- `compare.py A.csv B.csv`는 처음 다른 행과 필드를 출력하거나 `identical N turns`(N은 opening 행 포함)를 출력한다. 다르면 종료 코드 1이다.
- 기준 다이제스트와 실행 조건: `../2026-12-16-engine-exact-speedups/digests/`.

```bash
cd Docs/superpowers/research/2026-12-16-refactor-baseline
export CARGO_TARGET_DIR=/home/user/fes-target-a CARGO_BUILD_JOBS=2
cargo +1.99.1 build --locked --release --no-default-features
bin="$CARGO_TARGET_DIR/release/fes-refactor-baseline"
"$bin" ../../../../data --dataset fullscale --seed 1 --pass normal --invariants --digest fullscale-seed1.csv > /dev/null
"$bin" ../../../../data --dataset s1 --pass normal --invariants --digest s1-seed11.csv > /dev/null
python3 compare.py ../2026-12-16-engine-exact-speedups/digests/fullscale-seed1.csv fullscale-seed1.csv
```
