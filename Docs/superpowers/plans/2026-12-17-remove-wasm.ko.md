# wasm 빌드 제거 계획 · 2026-12-17

소유자 결정(2026-12-17): wasm 빌드와 그 검사를 지금 전부 제거한다. 출시 대상은 Steam 네이티브 데스크톱(Windows 우선)이고 브라우저는 쓰지 않는다.

이 문서는 계획이다. 프론트엔드 쪽에서 Tauri 프론트엔드를 연결하면서 wasm 분리를 함께 처리하며, Claude와 엔진 작업 갈래는 건드리지 않는다. 조사는 커밋 e1edf93의 파일을 읽기만 해서 했다.

## 1. 제거하면 멈추는 것

착수 전에 소유자가 알고 있어야 하는 결과다.

| 대상 | 지금 | 제거 뒤 |
|---|---|---|
| 게임 화면 `web/` | wasm 엔진을 웹 워커에서 돌린다(`web/src/sim/worker.ts`, `host.ts`, `scripts/prepare.mjs`) | 시뮬레이션을 돌릴 수 없다. 화면 코드와 에셋은 남지만 엔진에 연결되지 않는다 |
| `web` 워크플로(`.github/workflows/web.yml`) | `rust-port` 브랜치에 푸시하면 wasm을 빌드하고 스모크·UI 검사를 한 뒤 Pages에 배포한다 | 빌드할 엔진이 없어 실패한다. 플레이 가능한 웹 배포가 끊긴다 |
| `release` 워크플로(`.github/workflows/release.yml`) | 태그를 달면 wasm 턴 벤치를 돌리고 빌드한다 | 벤치와 빌드가 실패한다 |
| 저장소 규칙 16 (`agent-rules.md`) | 엔진 변경 뒤 `web/bench`에서 wasm 턴 벤치(최악 1초 미만, 평균 0.7초 미만, `ceiling.json`) | 실행할 수 없다. 네이티브 벤치로 바꿔야 한다 |
| 저장소 규칙의 검사 목록 (`agent-rules.md` 67행) | `cargo check -p fes-sim --target wasm32-unknown-unknown` | 삭제한다 |
| Codex의 프론트엔드 에셋 작업 | `web/`에서 화면을 띄워 확인한다 | 엔진 없이 화면을 띄울 수 없다. 에셋 파일 작업 자체는 계속할 수 있다 |

**네이티브 엔진을 화면에 붙이는 방식(데스크톱 셸)은 이 계획의 범위가 아니다.** 그 기획이 끝날 때까지 플레이 가능한 화면이 없다.

## 2. 범위

### 지우는 것

- `engine/fes-wasm/` 크레이트 전체(`src/lib.rs` 259줄, `tests/node.rs`)
- `engine/Cargo.toml`의 `members`에서 `fes-wasm`, 그에 따른 `engine/Cargo.lock` 갱신(`wasm-bindgen`, `serde-wasm-bindgen`, `wasm-bindgen-test`와 그 의존성)
- `engine/.cargo/config.toml`의 `[target.wasm32-unknown-unknown]` 실행기 설정
- `engine/rust-toolchain.toml`의 `targets = ["wasm32-unknown-unknown"]`
- `engine/.config/nextest.toml` 31행의 `binary_id(=fes-wasm::node)`
- `engine/fes-sim/src/replay.rs:402-415`의 `wasm32` 분기(`timed`의 네이티브 판만 남긴다)
- `.github/workflows/engine.yml`의 wasm 대상 설치와 `cargo check … --target wasm32-unknown-unknown`
- `web/src/sim/pkg`를 만드는 단계: `web/scripts/prepare.mjs`의 wasm 부분, `web/package.json`의 `wasm` 스크립트, `web/knip.json`의 `wasm-bindgen` 예외, `web/.jscpd.json`의 `fes-wasm` 경로

### 멈추는 것 (지우지 않는다)

- `.github/workflows/web.yml`, `.github/workflows/release.yml`, `.github/actions/web-build/`: 수동 실행만 남기거나 작업을 끈다. 데스크톱 셸 기획에서 다시 쓴다.
- `web/src/sim/worker.ts`, `host.ts`, `web/bench/`: 그대로 둔다. 엔진 호출 지점이 어디인지 보여 주는 자료로 쓴다. 다만 타입 검사와 테스트가 깨지면 해당 검사에서 제외한다.

### 고치는 문서

- `Docs/superpowers/agent-rules.md`와 `.ko.md`: 규칙 16(턴 벤치)을 네이티브 하네스 측정으로 바꾸고, 검사 목록에서 wasm 검사를 뺀다. **규칙 문서의 변경이므로 문안은 소유자가 확인한다.**
- `Docs/superpowers/delivery.md`, `AGENTS.md`: wasm 빌드와 Pages 배포 설명을 "중단"으로 표시한다.

### 하지 않는 것

- `web/`의 화면 코드와 에셋 삭제
- 데스크톱 셸 구현
- 엔진의 규칙이나 수치 변경

## 3. 정해야 하는 것

1. **턴 벤치의 대체.** 규칙 16의 기준(최악 1초 미만, 평균 0.7초 미만)을 네이티브 하네스(`Docs/superpowers/research/2026-12-16-refactor-baseline/`)의 값으로 옮길지, 속도 개선 기획의 합격선(전후 비율, 1년과 5년)으로 대체할지. 후자를 권한다.
2. **`web`·`release` 워크플로.** 끌지, 화면 쪽의 정적 검사(린트, 타입 검사, 엔진이 필요 없는 단위 테스트)만 남길지. 정적 검사만 남기는 안을 권한다. Codex의 에셋 작업이 계속 검사를 받는다.
3. **`rust-port` 브랜치의 Pages 배포.** 마지막 배포본을 그대로 둘지 내릴지.

### 결정 (2026-12-17, 소유자)

이 계획을 승인했다.

1. **턴 벤치**는 네이티브 하네스로 옮긴다. 규칙 16의 기준(최악 1초 미만, 평균 0.7초 미만)을 `Docs/superpowers/research/2026-12-16-refactor-baseline/`의 측정값에 적용한다.
2. **`web`·`release` 워크플로**는 정적 검사(린트, 타입 검사, 엔진이 필요 없는 단위 테스트)만 남긴다.
3. **Pages**의 마지막 배포본은 그대로 둔다.

1절의 "플레이 가능한 화면이 없다"는 더 이상 맞지 않는다. 프론트엔드는 Codex가 만든 Tauri 네이티브 셸이고, 지금은 이전 버전 엔진에 연결해 시험하고 있다. wasm을 지워도 이 셸에는 영향이 없다. 6절의 확인하지 못한 항목 중 Codex 브랜치가 `web/scripts/prepare.mjs`나 `web/src/sim/`을 쓰는지는 작업 3에서 확인한다.

담당 변경(2026-12-18): 프론트엔드 쪽에서 Tauri 프론트엔드를 연결하면서 wasm을 분리하며, Claude와 엔진 작업 갈래는 건드리지 않는다.

## 4. 작업

| # | 작업 | 통과 조건 |
|---|---|---|
| 1 | `fes-wasm` 크레이트와 워크스페이스 설정 제거, `replay.rs`의 분기 정리 | `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo check --workspace --all-targets --all-features`, `fes-golden check`(일반과 `--steps`)가 변경 전과 같은 결과. 하네스 다이제스트가 fullscale 시드 1에서 모든 턴 동일 |
| 2 | `engine.yml`에서 wasm 단계 제거 | 워크플로가 통과한다 |
| 3 | `web`·`release` 워크플로와 `web/` 스크립트 정리(3절 결정에 따라) | 남긴 검사가 통과한다. 끈 작업은 문서에 적는다 |
| 4 | 규칙 문서와 전달 문서 갱신 | 소유자가 문안을 확인한다 |

작업 1은 엔진의 동작을 바꾸지 않는다. `replay.rs`의 `timed`는 시간 측정만 한다.

## 5. 되돌리기

모든 변경은 한 브랜치의 커밋 묶음이다. 되돌리려면 그 커밋들을 되돌린다. `engine/Cargo.lock`은 함께 되돌린다.

## 6. 확인하지 못한 것

- `web/`의 테스트 가운데 wasm 없이 도는 것이 얼마나 되는지.
- Codex의 진행 중인 프론트엔드 브랜치가 `web/scripts/prepare.mjs`나 `web/src/sim/`을 건드리는지.
- `rust-port` 브랜치와 이 브랜치의 관계. `web.yml`은 `rust-port`에서만 돈다.
