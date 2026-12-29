# 테스트

엔진 테스트의 구성과 실행 방법입니다(2026-12-19, `claude/build-memory` 브랜치 기준).

## 실행

`engine/`에서 실행합니다. 전체 실행은 메모리와 CPU를 많이 쓰므로 시작하기 전에 사용자에게 알립니다.

**테스트 실행 위치(사용자, 2026-12-19).** 사용자 PC에서는 병합에 필요한 검사만, 먼저 물어본 뒤 실행합니다. 푸시된 코드의 나머지 테스트 작업은 푸시된 브랜치에서 시작한 클라우드 세션에서 합니다. 실패 원인 조사, long 게이트 실행, bisect, 반복 전체 실행이 여기에 해당합니다.

| 종류 | 명령 | 규모 |
|---|---|---|
| 기본 | `cargo nextest run --workspace --all-features` | 약 1,160개, 약 20분 |
| long 게이트 | `cargo nextest run --workspace --all-features --profile long --run-ignored all` | ignore된 테스트와 ignore되지 않은 long 프로필 테스트, 몇 시간. 사용자가 요청할 때만; `web/tests/fixtures`를 다시 씀 |
| CI | `cargo nextest run --workspace --all-features --profile ci --partition hash:N/3` | 기본 테스트와 그 프로필이 빼는 테스트 3개. lint 작업 옆에서 작업 4개로 실행(`.github/workflows/engine.yml`): 부분 1~3은 이 명령에 `-E "not (<longest의 시험>)"`를 더한 것, `longest`는 `scenario_s2::workshop_row_is_the_toolsmith_in_its_town` 하나만. 처음 네 실행은 12~16분 |
| 빌드 확인 | `cargo check --tests --workspace --all-features` | 테스트는 실행하지 않음 |

## 설정

- 테스트 빌드는 `opt-level = 1`(의존성은 `3`), `debug = "line-tables-only"`입니다. 디버그 검사와 오버플로 검사는 켜져 있습니다(`engine/Cargo.toml`).
- `engine/.cargo/config.toml`이 `FES_WORKERS=1`을 설정해서, 동시에 도는 테스트 프로세스가 각각 스레드 8개를 띄우지 않습니다. worker 수를 비교하는 테스트는 수를 직접 지정합니다. 셸에 `FES_WORKERS`가 있으면 그 값이 우선합니다. 이 설정은 `engine/`에서 실행하는 `cargo run`에도 적용됩니다. 코어를 다 쓰려면 CI처럼 `FES_WORKERS=0`을 지정합니다(최대 8개).
- 예전부터 ignore였던 테스트 3개는 수동 분석용이라 어느 프로필에도 없습니다: `fullscale_price_windows_and_loss_classes`, `full_scale_turns_0_to_53`, `economy_health`. 실행 방법은 각 파일에 적혀 있습니다.
- nextest는 기본 프로필에서 5분, `ci`에서 20분(테스트 하나는 30분), `long`에서 1시간이 지나면 테스트를 중단합니다(`engine/.config/nextest.toml`).
- CI의 테스트 작업은 디버그 정보 없이 빌드하고 LFS 파일을 받지 않습니다. 실패하면 파일과 줄은 그대로 나옵니다.

## 테스트 추가

- `fes-sim` 통합 테스트는 바이너리 하나입니다. `engine/fes-sim/tests/`에 새 파일을 만들면 `tests/main.rs`에 `mod <파일>;`을 추가하고 `use crate::common;`을 씁니다. 빠뜨리면 `every_test_file_is_listed` 테스트가 실패합니다. `autotests = false`라서 cargo가 파일마다 바이너리를 따로 만들지 않습니다.
- 실제 크기 월드를 여러 턴 돌리는 테스트는 long 게이트로 보냅니다. `#[ignore = "long gate: <이유>"]`를 붙이고 `[profile.long]` default-filter에 `test(/<이름>$/)`를 추가합니다.
- 만드는 데 오래 걸리는 월드는 한 번만 만들고, 저장 바이트에서 복사본을 불러와 씁니다(`Simulation::save` / `Simulation::load`).
- 새 테스트는 이름에 따라 CI 부분 1~3 중 하나에 저절로 들어갑니다. `longest` 부분의 테스트도 이름을 바꾸면 그렇게 되고, `engine.yml`의 `LONGEST`에 새 이름을 적을 때까지 `longest` 부분은 "no tests to run"으로 실패합니다.

## 알려진 실패 (2026-12-19)

- `scenario_contract_text`: 3개. 이 브랜치 이전부터 실패.
- `tax::weekly::tests::arrears_take_priority_and_an_unpaid_advance_becomes_due_only_at_close`, `rollback_tests::a_failed_closing_leaves_the_saved_bytes_through_its_typed_undo`: `0ca4d35`부터 실패한 것으로 보임. 그 커밋에서 직접 확인하지는 않음.

## M3 병합 전까지 기록 없음 (2026-12-25)

기록된 숫자와 비교하는 테스트와 CI 단계는 없습니다. 기록된 실행, step 파일, 시스템 목록, 데이터 해시는 그것을 읽던 테스트와 함께 제거했습니다. 병합된 트리에서 다시 만듭니다.

- `fes-golden record --all`이 `engine/fixtures`에 기록합니다. 파일과 명령은 그 폴더의 `README.md`에 있습니다.
- 그때 `fes-golden check` 단계를 `.github/workflows/engine.yml`에 되돌립니다.

`engine/fixtures/primitives.json`은 남깁니다. 산술과 해시 벡터라서 게임 데이터와 무관합니다.
