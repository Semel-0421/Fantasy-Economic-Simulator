# S1 초기화 세부 계측과 데스크톱 네이티브 비교

2026-12-16 · Codex Builder · 추론 강도 확인 불가 · codex/ui-m1-p3 기준 7107e64 · 스테이징 트리 ed53a12f7a046d283fad20cafe96183cad7e487b. 진단용 복사본만 사용했다. 제품 코드, 경제 규칙, 픽스처, 제한 시간, 인덱스는 그대로다. 이식 지시서 §3.5 보류 유지. 게이트, 커밋, 푸시 없음.

## 비교 범위

전체 규모 First Venture, 시드 11. 각 프로세스에서 자유 모드(시드 1, 26주차)를 먼저 시작한 뒤 같은 fullscale CSV 9개와 data/scenarios/s1_first_venture.ron을 읽었다. 두 번째 요청만 비교했다. 양쪽 모두 성공 응답과 53주차, 리비전 0을 확인했다. 응답과 호출 수로는 회계 상태 일치나 플레이 시험 통과를 증명할 수 없다.

Windows x64 릴리스에서 desktop/src/main.rs의 dispatch가 호출하는 desktop/src/worker.rs의 Worker::send → fes-session → Transport를 통합 시험으로 직접 실행했다. Steam 클라이언트, WebView, 화면 IPC와 표시는 제외했다. 두 번 모두 초기화 시험을 통과했다. 요청 전달부터 수신까지 무계측 492.866초, 계측 521.092초(+5.7%)였다. 표는 작업 스레드 내부 처리 시간이다. 최초 복사본에서 빠진 dist/data는 기존 web/dist 리소스를 복사해 빌드 오류를 해결했다.

WASM은 web/tests/bridge.test.ts:95의 기존 시험과 최적화 빌드를 사용했다. 무계측 엔진 기준은 s1-timeout-diagnosis.md의 호스트 기록 752.491초, 앞선 단계별 계측은 696.842초다. 조건별 1회이며 외부 병행 작업 부하와 빌드 설정이 달라 계측 비용이나 플랫폼별 속도 비율을 확정할 수 없다.

## 구간별 소요 시간(초)

| 구간 | 네이티브 | WASM |
|---|---:|---:|
| S1 전체 | 521.0758 | 643.1457 |
| 26주차 | 96.0080 | 82.8523 |
| 39주차 | 87.0443 | 79.0538 |
| 52주차 | 165.4673 | 265.8539 |
| 시설 고용 준비 | 196.2076 | 190.5085 |
| 재고 수집 | 0.8368 | 0.8294 |
| 직접 운송 계획 | 187.2649 | 179.9444 |
| 대안 비교 | 24.8428 | 27.0405 |
| 후보 행 순회부터 최종 선택까지 | 161.7458 | 152.1368 |
| 직접 운행 검토 * | 30.0556 | 56.9042 |
| 계약 시스템 | 70.3759 | 163.5533 |
| 연간 계약 | 70.3755 | 163.5528 |
| 최대 순가격 차이 탐색 | 69.6606 | 161.9008 |
| 운송 후보 계산 * | 56.6413 | 131.1936 |
| 출발지 후보 탐색 * | 50.9167 | 113.1243 |
| 회사 운송 계획 * | 11.9587 | 28.3064 |
| 서명 직전 재계산 | 0.2334 | 0.5442 |
| 계약금과 계약 등록 | 0.0003 | 0.0007 |
| 계약 후 예약표 재구축 | 0.4809 | 1.1067 |
| 두 시스템을 제외한 나머지 | 254.4923 | 289.0839 |

상위 구간과 하위 구간은 시간이 겹친다. *는 표본 평균에 전체 호출 수를 곱한 추정치다. 매주 일정한 중간 위치에서 시작해 직접 운행은 997회마다(56,259,887회 중 56,429회), 계약 하위 연산은 101회마다(출발지 탐색 44,012회 중 436회), 적격 행은 97회마다 측정했다. 표본 편향과 시계 호출 비용 때문에 추정치가 상위 구간을 초과할 수 있다. 나머지 표 항목은 전수 계측했다. 원자료의 room, forecast, wholesale, agency, outside에는 다른 호출 경로도 포함된다. 요약 CSV는 26·39·52주차 기준이다. 두 환경 모두 53주 추적 구간의 합계가 전체 시간과 일치하고 주차별 210개 계측 항목의 호출 수도 동일했다. Vitest는 240초 초과로 종료 코드 1, 필터로 20건 제외. 이후 플레이 검증은 미완료다.

## 원인과 수정 제약

- engine/fes-sim/src/agents/facilities/remote_sale.rs:137–201 및 remote_sale/quotes.rs:189–229, 407–443, 539–618. 임시 재고를 올려 비교한 계획 858,962건, 적격 행 2,807,746개, 직접 운행 검토 56,259,887회, 현지 수익 계산 도달 367,209회, 고용 요청 등록 4회다. 행 구간은 최종 선택까지 포함한다. 적격 행마다 전체 시장에서 상품과 도로 소요 기간을 다시 검사한다. 필터 자체의 시간은 분리되지 않았다. 한 재고 묶음 안에서 필요할 때 목적지를 순서대로 한 번 수집하는 방안을 검토한다. 행별 용량, 이미 배정된 행의 운행 통계, 동률과 기존 직원 우선 규칙, 재고 복원은 보존한다. 서로 다른 재고 묶음 사이에 가변 견적을 공유하지 않는다.
- engine/fes-sim/src/agents/contract_system.rs:156–193, 353–398, 433–490 및 contract_system/signing.rs:94–171, 204–237, carriage_plan.rs:45–88, 199–250, 439 이후. 52주차 최대 순가격 차이 탐색 83회, 순위 계산용 계획 조회 87,320회, 계약 체결 58건이다. 표본상 carrier_options 내부의 rows_at_source 전수 탐색을 우선 검토한다. 예약표 재구축 58회는 비중이 작다. 연간 서명 한 차례에 한해 출발지별 후보를 행 오름차순으로 색인하고 예약 등 변동 조건을 재검사한다. 계약금, 재계획, 예약표 재구축, 캐시 무효화, 체결 순서를 유지한다.
- 두 구간 전체를 산술적으로 빼도 양쪽에서 240초를 초과한다. 실제 최적화 후 시간은 미확인이다. 상인 처리와 openHiring도 후속 조사 후보로 남는다. 동일 입력 53주 전체에서 동률 순서, 난수 소비, 잔액, 재고 소유권, 예약 일정, 영수증을 대조해야 한다. 시험 기간과 제한 시간은 유지한다.

## 두 구간 외 시간의 중복 없는 분해(초)

| 단계 | 네이티브 | WASM |
|---|---:|---:|
| 시설 원격 판매 | 54.301 | 63.227 |
| 상인 | 51.512 | 59.900 |
| 고용 실행 | 50.860 | 35.442 |
| 초기 배정 | 23.007 | 32.068 |
| 세금·체납 | 13.614 | 26.503 |
| 통계 | 18.819 | 19.730 |
| 노동 | 8.648 | 17.878 |
| 가격 결정 | 13.873 | 14.806 |
| 그 외 | 19.858 | 19.530 |

## 안티그래비티 J-e2ebd55c 검토 결과 · 보류

기존 기록으로 위 잔여 시간을 분해했다. 다음에는 목적지 반복 비용을 분리하고 상태 일치 기준을 마련한다. 수정 우선순위는 연간 계약의 출발지 색인, 효과가 확인된 경우 재고 묶음별 목적지 재사용 순이다. 시설 원격 판매, 상인, 고용 실행도 추가 조사 대상이다. 검토자가 권고한 통제 환경 3회 이상과 중앙값 200초 미만은 미승인 제안이다. 관측 시간 편차의 원인은 확정할 수 없다. 프로젝트 규칙에 따라 골든 해시 없이 개별 상태 값을 대조한다. 기존 240초 안에 전체 플레이 검증이 필요하다. 이번 검토는 수정 승인에 해당하지 않는다.

## 증거와 재현
임시 계측 코드에서 괄호 경고 11건이 발생했다. 철자 검사에서 기존 Lod 6건만 검출됐다.

D:/FES-work/ui-m1-p3/logs/s1diag23/

- instrumentation.diff · analyze.py · native/wasm (.jsonl, -weeks.csv, -scopes.csv, -summary.csv, -stages.csv)
- baseline.log · native.log · vitest.log · antigravity.txt · review-request.txt
- WASM SHA-256 aae511899f62df85d4d4750fb7221744d9cac6babb76a9e22f6bc4c731cd3cdd

```text
desktop/   cargo test --offline --locked --release --test profile -- --nocapture
engine/    cargo build --offline --locked --release --target wasm32-unknown-unknown -p fes-wasm
web/       wasm-bindgen --target web --out-dir src/sim/pkg <release>/fes_wasm.wasm  (0.2.100)
web/       node node_modules/binaryen/bin/wasm-opt src/sim/pkg/fes_wasm_bg.wasm -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-multivalue -o src/sim/pkg/fes_wasm_bg.wasm
web/       node node_modules/vitest/vitest.mjs run tests/bridge.test.ts -t "runs a scenario: intro, objectives, the offered contract accepted, results" --testTimeout 240000 --bail 1
S1_TRACE = <absolute log directory>/<native|wasm>.jsonl
logs/s1diag23/   python analyze.py
```
