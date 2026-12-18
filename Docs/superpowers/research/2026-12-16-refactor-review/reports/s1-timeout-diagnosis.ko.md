# S1 시나리오 시간 초과 조사 · 2026-12-16

**실패 지점은 전체 규모 S1 시작 요청이다.** 별도 복사본에서 시험 한 건을 추적한 결과 757.347초 중 752.491초(약 99.36%)가 시나리오 시작 요청의 동기 처리에 쓰였다. 240초 제한을 이 호출 하나로 초과했다. 엔진 내부의 어느 연산이 지연됐는지는 확인되지 않았다.

## 관측 결과

| 구간 | 소요 시간 | 확인한 사실 |
|---|---:|---|
| 자유 모드 시작, 호출 1 | 4.786초 | 26주 순환 후 호스트 성공 응답 |
| 전체 규모 S1 시작, 호출 2 | 752.491초 | 호스트가 응답 전송 직전에 ok=true를 기록 |
| 최초 S1 화면 조회 이후 | 미도달 | 원본 97행 직전 기록 없음. 3주 진행과 계약 수락 검증도 미실행 |

web/tests/bridge.test.ts 32~49행과 95~108행은 같은 스레드의 MessageChannel로 요청을 보낸다. web/src/sim/host.ts 21~44행은 WASM 호출을 끝낸 뒤 Promise를 반환한다. 이 때문에 Vitest의 타이머가 동기 처리 도중 개입하지 못한다. 설치된 @vitest/runner의 dist/chunk-hooks.js 1852~1890행은 뒤늦게 완료된 경우에도 제한 시간을 검사한다. 호스트의 응답 생성은 확인했지만 호출자가 응답을 받은 증거는 없다.

engine/fes-wasm/src/lib.rs 264~277행 → engine/fes-sim/src/client/transport.rs 176~238행 → builder.rs 139~166행과 245~285행을 대조했다. data/fullscale/config.csv 252~253행과 data/scenarios/s1_first_venture.ron 7~11행에 따라 시작 요청에 사전 순환 20주와 준비 기간 33주가 포함된다. 시험의 CSV 9개에는 history_events.csv와 eras.csv가 없다. web/src/data/files.ts는 history_events.csv가 있으면 읽는다. 이 차이가 지연을 유발했는지는 미확인이다.

## 범위와 한계

이전 vitest20.log의 실패 시간은 771.279초였다. P2의 D:/fes-ui-m1-work/t7focusFinal.log 및 t7web.log에서는 93.284초와 105.986초였다. 현재 두 트리의 bridge.test.ts, host.ts, bridge.ts, prepare.mjs, package-lock.json은 바이트가 동일하고 WASM은 다르다. 실행 환경이 통제된 비교가 아니므로 특정 변경의 영향이나 Steam 네이티브 실행 시간을 추정할 수 없다. 네이티브 S1 7건과 Rust ui_transport 2건의 통과 기록은 별개다.

codex/ui-m1-p3의 기준은 7107e64다. 스테이징 트리 ed53a12f7a046d283fad20cafe96183cad7e487b는 유지했다. 임시 시험에만 호출과 검증 지점 기록을 추가했다. 철자 검사 통과 후 기존 최적화 WASM과 데이터, 240초 제한으로 Vitest 3.2.4에서 해당 시험 한 건만 실행했다. 종료 코드 1, 나머지 20건은 필터 제외다. 임시 복사본과 의존성 연결은 삭제했다.

## 안티그래비티 검토

1차 검토 J-581f3245에서 단일 호출 추적을 권고했다. MCP 연결이 끊긴 후 동일한 안티그래비티의 로컬 CLI로 최종 검토를 받았다. 대화 번호는 d963011b-96f0-4d5e-a916-b05c86bd37d7이다.

1. 같은 시험의 단순 반복을 중단한다. 엔진 담당자가 데이터 읽기, 초기화, 시작 시점 역할 배정, 사전 순환, 준비 기간, 마무리, 직렬화 비용을 분리해 원인을 좁히는 것이 우선이다.
2. 동기 호출이 이벤트 루프를 막는 문제는 별도로 검토한다. 별도 스레드로 옮겨도 연산 시간 자체가 줄어든다고 볼 수 없다.
3. 빠른 계약 검사와 전체 S1 통합 시험은 두 검증을 모두 필수로 유지하는 조건에서만 분리한다. 제한 시간 상향이나 시험 생략으로 통과 처리하지 않는다.

5단계는 계속 보류 중이다. 엔진 수정, 추가 성능 측정, 커밋과 푸시는 진행하지 않았다.

## 근거 파일

D:/FES-work/ui-m1-p3/logs/s1diag21/ · phases.log · vitest.log · vitest.exit · antigravity.txt

WASM SHA-256 50831A99CEEB84EB8B469EF77339F333A44B6C49D76EC890969D039C228C14B3

`node node_modules/vitest/vitest.mjs run tests/bridge.test.ts -t "runs a scenario: intro, objectives, the offered contract accepted, results" --testTimeout 240000 --bail 1`
