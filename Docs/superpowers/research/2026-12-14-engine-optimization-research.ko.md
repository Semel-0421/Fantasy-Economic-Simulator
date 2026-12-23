# 엔진 최적화 연구: 빌드·테스트·시뮬레이션 시간

작성일: 2026-12-14. 범위: 조사와 측정만 했고, 엔진은 고치지 않았습니다. 실제 최적화는 Plan 3과 Plan 4 구현이 끝난 뒤에 합니다. 영문판은 `2026-12-14-engine-optimization-research.md`입니다.

측정한 코드는 `codex/plan3-impl`의 커밋 `dddc48f`("Plan 3 5: bankruptcy and custody")입니다. 이 커밋을 `D:/FES-opt-research-wt`에 detached worktree로 따로 꺼내서 쟀습니다.
- 그 worktree에는 측정용 임시 파일 `fes-sim/tests/opt_probe.rs` 하나만 더했습니다(2.4절). worktree를 지울 때 함께 지웠고, 사본은 측정 스크립트와 함께 `D:/FES-target/opt-research/logs/scripts`에 남겼습니다.
- Codex가 `plan3-impl`에서 아직 커밋하지 않은 Plan 3 변경은 측정에 들어가지 않았습니다.
- 빌드 결과는 `D:/FES-target/opt-research`에만 썼습니다. 로그와 `cargo --timings` 보고서는 `D:/FES-target/opt-research/logs`에 있습니다.

## 1. 요약

- **전체 테스트가 느린 까닭은 테스트 수가 아니라, 몇 개의 긴 테스트를 하나씩 차례로 돌리기 때문입니다.**
  - 2026-12-14 최신 전체 실행(테스트 설정, 최적화 2단계)에서 테스트 프로그램 108개의 시간 합은 2,118초였고, 그중 90%가 프로그램 7개에서 나왔습니다(측정).
  - 테스트 하나, `living_start_free_mode`가 혼자 715초를 씁니다. 이 테스트를 쪼개기 전에는 어떤 방식으로 병렬로 돌려도 전체 시간이 이보다 짧아질 수 없습니다(측정).
- **가장 싸고 효과가 큰 방법은 cargo-nextest로 테스트를 동시에 돌리면서, 전체 규모 세계를 쓰는 테스트의 동시 개수에 상한을 두는 것입니다.**
  - 전체 실행 시간이 35~45분에서 11~17분으로 줄고, 아래 두 가지 테스트 변경까지 하면 약 9분이 됩니다(추정).
  - 상한은 꼭 있어야 합니다. 시나리오 프로그램 하나가 전체 규모 세계 6개를 들고 있을 때 최대 2.68GB를 썼고(측정), 이 PC의 여유 메모리는 3~4GB입니다.
- **테스트 두 가지만 바꾸면 남은 시간도 대부분 없앨 수 있습니다.**
  - `living_start_free_mode`를 씨앗별 테스트 3개로 나눕니다.
  - 시나리오 테스트마다 전체 규모 시작 세계를 새로 만들지 말고, 한 번 만든 세계를 저장본에서 불러 씁니다. 세계를 만드는 데 42초가 걸리지만, 저장은 0.37초, 불러오기는 0.96초이고 세계 해시도 같았습니다(측정).
- **9단계에서 잰 `fes-sim` 본체 13분 반 컴파일은 다시 나오지 않았습니다.**
  - 이번에는 같은 설정, 빌드 작업 2개로 기능 없이 174초, 모든 기능을 켜고 215초였습니다(측정).
  - 9단계 수치는 그때 PC 상태(메모리 부족, 다른 에이전트의 빌드 등) 때문이었을 가능성이 큽니다. 원인은 확인 안 됨입니다.
  - 이미 빌드해 둔 폴더를 다시 쓰는 빌드에서는 통합 테스트 프로그램 86개를 다시 만드는 일이 시간 대부분을 차지합니다. 이 86개를 프로그램 하나로 합치는 것이 빌드 시간의 주된 개선책입니다(3절 추정).
- **시뮬레이션에서는 시스템 세 개가 전체 규모 한 턴의 4분의 3을 쓰고, 빌드 설정으로는 거의 줄지 않습니다.**
  - 테스트 설정에서 전체 규모 한 턴은 평균 4.2초입니다. `agents.merchants` 39%, `agents.banks` 25%, `economy.pricing` 12%입니다(측정).
  - 배포(release) 설정에서도 네이티브로 평균 3.4초, 가장 느린 턴 9.0초였습니다(측정). 테스트 설정보다 18% 빠를 뿐입니다.
  - `agents.banks`는 104턴에 108초에서 102초로 거의 그대로였습니다. 비율은 자유 모드 턴의 3%에서 전체 규모 턴의 29%로 커집니다. 컴파일 설정이 아니라 세계보다 빨리 커지는 알고리즘 문제로 보입니다(추론, 확인 안 됨).
  - 웹은 같은 코드를 단일 스레드 wasm으로 돌리고, wasm은 네이티브보다 빠르지 않습니다. 그래서 전체 규모 턴 시간은 테스트 시간만이 아니라 플레이어가 겪는 문제이기도 합니다.
  - 이 시스템들 안의 코드를 고르기 전에 표본 추출 프로파일러가 필요한데, 지금 설치된 것이 없습니다(5절).
- **결정성(같은 입력이면 같은 결과).**
  - 빌드와 테스트 쪽 변경은 시뮬레이션 코드를 건드리지 않습니다.
  - 엔진은 정수만 씁니다. `fes-sim`에서 `f32`/`f64`가 나오는 소스 파일은 3개뿐이고 모두 시간 측정이나 테스트용입니다. `fes-core`와 `fes-data`에는 하나도 없습니다(검색으로 측정).
  - 그래서 PGO와 대부분의 코드 변경은 결과를 바꾸지 않을 것으로 봅니다. 다만 코드 최적화 전에 `fes-golden` check 7개와 다시 켠 결과 고정 해시 비교로 증명해야 합니다.

## 2. 측정 결과

"측정"은 이 문서에 적은 로그나 실행에서 직접 얻은 값이고, "추정"은 측정값에 가정을 더해 계산한 값입니다.

따로 적지 않으면 모든 실행은 9단계 테스트 설정을 따랐습니다.
- `CARGO_BUILD_JOBS=2`
- 테스트 프로필 최적화 2단계, 디버그 정보 0
- 디버그 검사와 오버플로 검사 켬

### 2.1 전체 테스트 시간이 어디서 나오나 (측정, 기존 로그)

| 실행 | 테스트 프로그램 | 테스트 | 프로그램별 시간 합 |
| --- | ---: | ---: | ---: |
| 5단계 (`plan3-impl-step5-logs/test-nofail.txt`) | 108 | 1,106 | 2,711초 (45.2분) |
| 9단계 최종, 2026-12-14 02:34 (`plan3-impl-step9-logs/test-final-tree.txt`) | 108 | 1,126 | 2,118초 (35.3분) |

9단계 최종 실행에서 가장 느린 프로그램은 다음 7개입니다. 합하면 1,907.7초로, 전체 합의 90.0%입니다.
- `living_start` 654.6초
- `scenario_s3` 322.4초
- `scenario_s1` 278.4초
- `js_safe_integers` 211.5초
- `preview_fullscale` 188.0초
- `scenario_s2` 140.3초
- `input_grades` 112.5초

108개 중 93개는 각각 10초 안에 끝납니다. `cargo test`는 프로그램을 하나씩 돌리므로, 이 합계가 곧 테스트 실행 단계의 실제 시간입니다.

5단계와 9단계는 코드도 PC 부하도 달랐습니다. 그래서 2,711초에서 2,118초로 준 것을 최적화 단계만의 효과로 볼 수는 없습니다.

### 2.2 빌드 시간 (측정, 이번 연구)

`D:/FES-target/opt-research` 아래 빈 폴더에서 처음부터 빌드했습니다. 매번 `fes-sim` 본체와 테스트 프로그램 8개(무거운 7개와 측정용 1개)를 만들었습니다.

| 빌드 | 전체 시간 | `fes-sim` 본체 | 테스트 프로그램 하나(컴파일+연결) |
| --- | ---: | ---: | ---: |
| 기능 없음 (`o2`) | 261.7초 | 174.3초 | 10~15초 |
| 모든 기능 (`o2f`) | 316.4초 | 215.2초 | 9.6~19.1초 |
| 모든 기능, 연결 프로그램 `rust-lld` (`lld`) | 측정 못 함 | 측정 못 함 | 측정 못 함 |
| 모든 기능, 최적화 1단계 (`o1`) | 측정 못 함 | 측정 못 함 | 측정 못 함 |

`lld`와 `o1` 빌드는 돌리지 못했습니다.
- 03:34부터 Codex가 `fes-golden record`를, 03:59부터 `cargo test --all-features` 전체 실행을 돌려서, 측정 빌드를 혼자 돌릴 틈이 없었습니다.
- 나중에 돌릴 스크립트는 `D:/FES-target/opt-research/logs/scripts`에 있습니다.
  - `measure-build.ps1 -Tag lld -Opt 2 -AllFeatures -Rustflags '-C linker=rust-lld'`
  - `measure-build.ps1 -Tag o1 -Opt 1 -AllFeatures`
  - 그다음 20턴 측정은 `measure-rest.ps1`로 합니다.
- 측정용 worktree를 다시 만들고 `opt_probe.rs`를 `fes-sim/tests/`에 복사해야 합니다.
| 배포 프로필(`lto = true`, `codegen-units = 1`), 측정용만 (`rel`) | 311초, 다른 에이전트 빌드 2개와 겹침 | 163.2초 | 119.8초 (측정용, LTO 포함) |

9단계 기록과 비교하면 다음과 같습니다.
- 9단계에서는 워크스페이스 전체 `cargo test --all-features` 빌드 안에서 같은 본체가 13분 31초 걸렸습니다. 통합 테스트 프로그램 86개는 하나당 중앙값 13.6초였습니다(`build-time-9.md`).
- 이번 본체 시간은 그 3.8~4.7분의 1입니다. 코드 차이는 9단계 뒤 수정분뿐입니다.
- 9단계 당시 PC 상태가 원인일 가능성이 큽니다. 이번 연구 중에도 여유 RAM은 2.2~3.2GB뿐이었고, 다른 에이전트들이 빌드를 돌렸습니다. 확인 안 됨입니다.

### 2.3 무거운 테스트 하나씩 (측정)

`living_start`의 테스트 5개를 각각 다른 프로세스로 동시에 시작했습니다.

| 테스트 | 실제 시간 | 최대 메모리 |
| --- | ---: | ---: |
| `living_start_free_mode` (씨앗 1~3, 각 30년, 테스트 하나 안에서) | 715.7초 | 121MB |
| `every_random_start_has_saleable_stock` (자유 모드 시작 40번) | 73.9초 | 28MB |
| `vehicle_makers_are_placed` | 66.6초 | 348MB |
| `living_start_full_scale` | 62.4초 | 346MB |
| `living_start_is_deterministic_and_saves` | 8.8초 | 44MB |

`living_start_free_mode`는 Codex 실행에서와 같이 `living_start.rs:224`에서 실패했습니다. 진행 중인 Plan 3 작업 때문이고, 시간 측정에는 영향이 없습니다.

시나리오 프로그램은 두 개씩 동시에 돌렸습니다. 각 프로그램 안의 테스트는 평소처럼 여러 스레드로 함께 돌았습니다.

| 프로그램 | 테스트 | 실제 시간 | 최대 메모리 |
| --- | ---: | ---: | ---: |
| `scenario_s3` | 4 | 335.7초 | 1,850MB |
| `scenario_s1` | 6 | 289.5초 | 2,682MB |
| `js_safe_integers` | 1 | 278.2초 (전체 실행에서 혼자 돌 때 211.5초) | 125MB |
| `input_grades` | 17 | 181.7초 | 353MB |
| `preview_fullscale` | 1 | 168.6초 | 575MB |
| `scenario_s2` | 5 | 133.8초 | 1,423MB |

최대 메모리는 1초마다 프로세스 작업 메모리를 읽은 값이라, 아주 짧은 최고치는 놓쳤을 수 있습니다. 전체 규모 세계 하나는 테스트당 약 350~450MB가 듭니다. `scenario_s1`이 테스트 6개로 2,682MB를 쓴 것이 그 예입니다.

### 2.4 시뮬레이션 프로파일 (측정)

측정 방법은 다음과 같습니다.
- 측정용 테스트가 세계를 만들고, 저장한 뒤 다시 불러오고, `Simulation::step_timed`로 턴을 진행했습니다.
- 이 함수는 시스템별 시간을 알려 줍니다. 그래서 아래 결과는 함수 단위가 아니라 시스템 단위입니다.

테스트 설정(최적화 2단계, 디버그 검사와 오버플로 검사 켬):

| 세계 | 만들기 | 저장 / 불러오기 | 턴 수 | 평균 턴 | 가장 느린 턴 |
| --- | ---: | --- | ---: | ---: | ---: |
| 전체 규모, 씨앗 1 | 42.1초 | 371ms (104MB) / 957ms, 해시 같음 | 104 | 4,204ms | 10,784ms |
| 자유 모드, 씨앗 1 | 1.18초 | 7.8ms (2.2MB) / 11.4ms, 해시 같음 | 260 | 65.7ms | 341ms |

시스템별 턴 시간 비율:

| 시스템 | 전체 규모 | 자유 모드 |
| --- | ---: | ---: |
| `agents.merchants` | 39.1% | 40.4% |
| `agents.banks` | 24.8% | 2.9% |
| `economy.pricing` | 12.3% | 13.2% |
| `agents.production` | 6.9% | 11.9% |
| `agents.requests` | 2.8% | 2.8% |
| `agents.credit` | 1.9% | 4.1% |
| `agents.defense` | 1.0% | 1.9% |
| 그 밖의 시스템 | 각 0.2% 미만 | 각 0.2% 미만 |
| 어느 시스템에도 속하지 않는 시간(턴 부대 비용) | 약 10% | 약 22% |

은행 비율은 세계가 커지면 3%에서 25%로 뜁니다. 은행 시스템이 거점이나 대출 수에 비례하는 것보다 더 빨리 느려지는 것으로 보입니다. 추론이며 확인 안 됨입니다.

배포 설정(`cargo test --release`: 최적화 3단계, `lto = true`, `codegen-units = 1`, 디버그 검사 끔)으로도 쟀습니다.
- 이 실행은 Codex의 `fes-golden record` 실행과 겹쳤습니다. 그쪽은 다른 코어를 썼고, 측정용 테스트는 단일 스레드입니다.

| 세계 | 만들기 | 저장 / 불러오기 | 턴 수 | 평균 턴 | 가장 느린 턴 |
| --- | ---: | --- | ---: | ---: | ---: |
| 전체 규모, 씨앗 1 | 35.3초 | 217ms / 463ms, 해시 같음 | 104 | 3,432ms | 9,046ms |
| 자유 모드, 씨앗 1 | 1.00초 | 4.6ms / 10.8ms, 해시 같음 | 260 | 52.0ms | 305ms |

같은 턴들의 총시간으로 배포 설정과 테스트 설정을 비교하면 다음과 같습니다.

| | 테스트 설정 | 배포 설정 | 변화 |
| --- | ---: | ---: | ---: |
| 전체 규모, 모든 시스템 | 437.2초 | 357.0초 | -18% |
| `agents.merchants` | 171.1초 | 129.5초 | -24% |
| `agents.banks` | 108.3초 | 102.2초 | -6% |
| `economy.pricing` | 53.7초 | 38.0초 | -29% |
| `agents.production` | 30.3초 | 22.9초 | -24% |
| 자유 모드, 모든 시스템 | 17.1초 | 13.5초 | -21% |

배포 설정에서의 비율:
- 전체 규모: `agents.merchants` 36.3%, `agents.banks` 28.6%, `economy.pricing` 10.6%, `agents.production` 6.4%.
- 자유 모드: `agents.merchants` 39.7%, `economy.pricing` 12.3%, `agents.production` 10.4%, `agents.credit` 4.4%, `agents.banks` 3.2%.

`agents.banks`가 한 턴에 하는 일은 순서대로 다음과 같습니다(`bank_system.rs:156`).
1. 새로 주조한 돈 나누기
2. 국제 수지 맞추기
3. 나라별 예금 이자
4. 플레이어 대출 처리
5. 담보 비율 검사
6. NPC 대출 처리(대출 하나마다 한 번)
7. NPC 대출 새로 해 주기
8. 경매 마감

이 중 무엇이 전체 규모 세계에서 커지는지는 재지 못했습니다. 대출 하나하나를 도는 반복이 먼저 프로파일할 곳입니다.

최적화 1단계는 재지 못했습니다(2.2절).

### 2.5 코드에서 확인한 사실 (`dddc48f` 검색)

- `fes-sim`의 `tests/`에는 통합 테스트 파일이 86개 있고, 하나하나가 별도 프로그램이 됩니다. `benches/build.rs`에서 온 `[[test]]` 대상도 하나 있습니다.
- 시나리오 테스트는 테스트마다 `scenario_play::start`를 부르고, 이 함수가 데이터에서 전체 규모 세계(씨앗 1)를 새로 만듭니다. living-start 테스트도 같은 방식입니다.
- `Simulation`에는 `save()`와 `Simulation::load(db, map, bytes)`가 있습니다.
  - `SimulationBuilder::scenario`로 붙인 시나리오는 별도 필드에 있습니다.
  - 저장 후 불러올 때 시나리오가 남는지는 확인 안 됨입니다. 시나리오 테스트가 시작 세계를 공유하려면 빌더를 조금 고치거나 이 점을 확인해야 합니다.
- `rust-lld.exe`는 고정된 툴체인 안 `~/.rustup/toolchains/1.99.1-x86_64-pc-windows-msvc/lib/rustlib/x86_64-pc-windows-msvc/bin/`에 들어 있습니다.
- 이 PC에 없는 도구: cargo-nextest, samply, cargo-flamegraph, sccache, hyperfine, cargo-llvm-lines.

## 3. 방법별 검토

- "추정"은 2절 수치로 계산한 효과입니다.
- 외부 자료에서 온 효과는 출처를 붙였습니다.
- "확인 안 됨"은 출처나 측정으로 확인하지 못한 주장입니다.

### 3.1 테스트 실행

**A. cargo-nextest와 전체 규모 테스트 그룹**
- 효과: 전체 실행이 35~45분에서 11~17분으로 줄어듭니다(추정).
  - 가정: 무거운 프로그램의 단일 스레드 작업 약 3,900초, 무거운 테스트 슬롯 4~6개, 나머지 테스트는 빈틈에 들어감.
  - `living_start_free_mode`를 쪼개기 전까지 하한은 715초입니다.
  - nextest는 테스트마다 별도 프로세스로 동시에 돌리고, `cargo test`는 프로그램을 하나씩 돌립니다([nextest: how it works](https://nexte.st/docs/design/how-it-works/)).
- 비용
  - 도구 설치가 필요합니다. 내려받기라 허락이 필요합니다.
  - `.config/nextest.toml`에 `[test-groups]` 항목(예: `fullscale = { max-threads = 4 }`)과 무거운 테스트를 고르는 override를 둡니다([test groups](https://nexte.st/docs/configuration/test-groups/)).
  - `threads-required`로 특정 테스트를 더 무겁게 셀 수도 있습니다([threads-required](https://nexte.st/docs/configuration/threads-required/)).
- 위험
  - 메모리. 전체 규모 테스트 하나에 350~450MB이니, 슬롯 4개면 다른 것 외에 약 1.8GB가 더 듭니다.
  - Windows는 프로세스 시작이 느립니다([why process per test](https://nexte.st/docs/design/why-process-per-test/)). 다만 테스트 1,126개 × 수십 ms는 긴 테스트에 비하면 작습니다.
  - Windows에서는 시간 초과 시 테스트를 바로 종료합니다([slow tests](https://nexte.st/docs/features/slow-tests/)).
- 결정성: 영향 없음. 각 테스트는 여전히 자기 프로세스에서 혼자 돕니다. 디스크 파일을 함께 쓰는 테스트가 있다면 따로 확인해야 합니다.

**B. `living_start_free_mode`를 씨앗별 테스트 3개로 나누기**
- 효과: 하한이 715초에서 약 240초로 내려갑니다. 세 씨앗의 비용이 비슷하다는 가정이고, 씨앗마다 세계가 달라 확인 안 됨입니다.
  - 그냥 `cargo test`에서도 세 테스트가 스레드로 함께 돌아, nextest 없이도 이 프로그램은 가장 느린 씨앗 정도로 줄어듭니다(추정).
- 비용: 작은 테스트 수정. 최대 메모리가 121MB에서 약 360MB로 늡니다.
- 위험: 낮음. 결정성: 영향 없음.

**C. 전체 규모 시작 세계를 한 번 만들어 공유하기**
- 효과: 테스트 설정 기준으로 전체 규모 테스트마다 CPU 약 42초를 아낍니다.
  - 해당 테스트는 약 20개입니다: `scenario_s1` 6, `scenario_s2` 5, `scenario_s3` 4, `preview_fullscale` 1, `scenario_contract_text` 2, `living_start` 2.
  - 전체 실행마다 CPU 최대 약 14분을 아낍니다(추정).
- 방법은 두 가지입니다.
  - 그냥 `cargo test`라면, 한 프로그램 안의 테스트들이 저장본 바이트를 담은 `std::sync::OnceLock`를 함께 씁니다([OnceLock](https://doc.rust-lang.org/std/sync/struct.OnceLock.html)). 테스트마다 불러오기 1초 미만입니다.
  - nextest라면 테스트마다 새 프로세스라서 메모리 캐시가 이어지지 않습니다([why process per test](https://nexte.st/docs/design/why-process-per-test/)). 데이터와 코드 버전을 이름에 넣은 저장 파일을 디스크에 실행당 한 번 써야 합니다.
- 위험: 낡은 캐시 파일이 옛 세계를 테스트하게 만들 수 있습니다. 데이터 해시와 빌드로 이름을 정해야 합니다. 불러온 뒤 시나리오를 다시 붙여야 합니다(2.5절).
- 결정성: 잰 두 세계 모두 불러온 뒤 세계 해시가 같았습니다. 불러온 저장본이 똑같이 이어지는지 보는 골든 검사가 이미 있어 이 부분을 지킵니다.

**D. 빠른 검사와 전체 검사 나누기**
- 효과: 무거운 프로그램을 뺀 수정-검사 반복은 나머지 테스트 약 210초와 그 빌드만 돌립니다. 푸시 전에는 전체 검사를 그대로 돌립니다.
- 방법: 무거운 테스트에 `#[ignore]`를 달고 전체 검사에서 `--run-ignored all`을 씁니다. 또는 nextest 프로필에 `default-filter`를 둡니다([running](https://nexte.st/docs/running/), [filtersets](https://nexte.st/docs/filtersets/)).
- 위험: 회귀를 늦게 발견할 수 있습니다. 푸시와 Copilot 검사 전에는 전체 검사를 반드시 돌립니다.
- 결정성: 영향 없음.

### 3.2 빌드

**E. 통합 테스트 86개를 테스트 프로그램 하나로 합치기**
- 효과: 본체를 고친 뒤 하는 재빌드(지금 5분 44초)는 대부분 프로그램 86개를 하나당 10~19초씩, 작업 2개로 컴파일·연결하는 데 씁니다.
  - 하나로 합치면 같은 테스트 코드를 한 번 컴파일하고 한 번만 연결합니다.
  - 재빌드마다 3~4분을 아끼고 디스크도 크게 줄어듭니다(추정).
  - matklad는 Cargo 자체 테스트에서 컴파일이 약 3배 빨라지고 디스크가 5배 줄었다고 보고했습니다([Delete Cargo Integration Tests](https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html), 2021).
- 방법: `tests/it/main.rs`가 기존 파일을 모듈로 선언하고, `autotests = false`와 `[[test]]` 하나를 둡니다([Cargo targets](https://doc.rust-lang.org/cargo/reference/cargo-targets.html)).
- 위험
  - 그냥 `cargo test`에서는 무거운 테스트가 모두 한 프로세스의 스레드로 동시에 돌아 메모리가 바닥날 수 있습니다. A와 함께 쓰거나 `--test-threads`에 상한을 둬야 합니다.
  - 지금은 파일마다 `mod common;`, `mod scenario_play;`를 넣고 있어, 이를 한 번만 선언하도록 정리해야 합니다.
  - 새 `main.rs`에도 1,000줄 제한과 deny lint가 걸립니다. 모듈 선언뿐이라 문제없을 것으로 봅니다.
  - 테스트 파일 하나만 고쳐도 테스트 프로그램 전체가 다시 컴파일됩니다. 지금은 작은 프로그램 하나만 다시 만드니, 이 경우는 지금보다 느려집니다.
- 결정성: 영향 없음.

**F. 테스트 프로필 최적화 단계**
- 사실
  - 테스트 프로필은 `dev`를 이어받습니다. 기본값은 최적화 0단계, 증분 빌드 켬, 코드 단위 256개입니다([profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)).
  - 배포 빌드는 실행이 흔히 10~100배 빠릅니다([perf book: build configuration](https://nnethercote.github.io/perf-book/build-configuration.html)).
- 이번 측정: 2단계와 배포 설정만 비교했습니다(2.4절). 3단계, LTO, 디버그 검사 끔이 더해진 배포 설정에서 전체 규모 턴이 18% 빨라졌습니다. 1단계는 재지 못했습니다.
- 선택지: 패키지별 설정으로 시뮬레이션 크레이트만 최적화를 유지하고 가벼운 크레이트와 테스트 프로그램은 낮출 수 있습니다. 예: `[profile.test.package.fes-sim] opt-level = 2`([profiles](https://doc.rust-lang.org/cargo/reference/profiles.html)). 이 워크스페이스에서의 효과는 확인 안 됨입니다.
- 위험: 단계를 낮추면 긴 테스트가 느려집니다.
- 결정성: 정수 코드라 영향 없음. 테스트에서는 어느 쪽이든 오버플로 검사가 켜져 있습니다.

**G. 동시 빌드 수와 메모리**
- 사실: `build.jobs`는 컴파일러 프로세스 수를 제한합니다. 연결 프로그램 수만 따로 제한하는 Cargo 설정은 없습니다([Cargo config](https://doc.rust-lang.org/cargo/reference/config.html); [cargo#12912](https://github.com/rust-lang/cargo/issues/12912)).
- 이번 측정: 작업 2개에서는 메모리 문제가 없었습니다. 3개와 4개는 재지 않았습니다.
- 권고: E를 하면 연결 단계가 크게 줄어, 9단계의 연결 프로그램 15개 동시 실행 같은 위험도 줄어듭니다. 그때 3개와 4개를 다시 재고, 그전까지는 2개를 유지합니다.

**H. Windows에서 rust-lld로 연결**
- 사실
  - lld는 1.90부터 `x86_64-unknown-linux-gnu`에서만 기본 연결 프로그램입니다([Rust blog](https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable/)).
  - Windows MSVC에서는 대상별로 `linker = "rust-lld"`를 지정해야 쓰입니다. 관련 이슈는 아직 열려 있습니다([rust#71520](https://github.com/rust-lang/rust/issues/71520)).
  - 그 이슈의 Windows 자료 한 건은 증분 연결이 1,714ms에서 1,503ms로 조금 빨라졌습니다.
- 이번 측정: 돌리지 못했습니다(2.2절). `link.exe`로 테스트 프로그램 하나를 컴파일·연결하는 데 10~19초였고, 연결만의 시간은 따로 나누지 못했습니다.
- 위험: 네이티브 빌드만 연결 프로그램이 바뀝니다. 웹(wasm) 빌드는 이미 `rust-lld`를 씁니다.
- 결정성: 영향 없음.

**I. nightly 전용 컴파일러 설정 (`-Zshare-generics`, 병렬 프런트엔드, Cranelift)**
- 셋 다 nightly가 필요합니다([perf book](https://nnethercote.github.io/perf-book/build-configuration.html); [parallel front end goal](https://goals.rust-lang.org/2026/parallel-front-end.html); [Cranelift readme](https://rust.googlesource.com/rust/+show/HEAD/compiler/rustc_codegen_cranelift/Readme.md)).
- 툴체인이 안정판 1.99.1로 고정돼 있어, 고정을 바꾸지 않는 한 대상 밖입니다.
- Cranelift는 더 느린 코드를 만들어 긴 시뮬레이션 테스트에 맞지 않습니다. Windows에서는 unwinding도 지원하지 않아 panic을 이용하는 테스트가 깨질 수 있습니다.
- 안정판 rustc가 최적화 2단계에서 제네릭을 기본으로 공유하는지는 확인 안 됨입니다.

**J. 빌드 결과 재사용 (sccache)**
- sccache의 한계([sccache](https://github.com/mozilla/sccache))
  - 연결 프로그램을 부르는 크레이트는 캐시하지 못합니다. 테스트 프로그램이 모두 여기에 해당합니다.
  - 증분 빌드는 기본으로 캐시하지 않습니다.
  - `SCCACHE_BASEDIRS`가 없으면 절대 경로가 같아야 캐시가 맞습니다.
- 이 워크스페이스의 빌드 시간은 대부분 바뀌는 worktree 속 자기 크레이트에서 나오므로 이득이 작습니다(추정).
- 더 나은 방법: worktree마다 미리 데워 둔 빌드 폴더 하나를 쓰고, 실행 사이에 `RUSTFLAGS`나 프로필 환경 변수를 바꾸지 않습니다. 바꾸면 전부 다시 빌드됩니다.
- `build.build-dir`로 중간 산출물과 최종 산출물을 나눌 수 있습니다([Cargo config](https://doc.rust-lang.org/cargo/reference/config.html)). 1.99에서 안정 기능인지는 확인 안 됨입니다.

### 3.3 시뮬레이션 연산

**K. 먼저 프로파일링**
- `step_timed`는 느린 시스템은 찾아 주지만(2.4절), `agents.merchants`(6,464줄), `agents.banks`, `economy.pricing` 안의 어느 함수가 느린지는 알려 주지 않습니다.
- Windows용 도구
  - samply는 Windows를 지원하고 Firefox Profiler로 결과를 엽니다([samply](https://github.com/mstange/samply)).
  - cargo-flamegraph는 Windows에서 blondie를 씁니다([flamegraph](https://github.com/flamegraph-rs/flamegraph)).
  - AMD uProf와 VTune도 됩니다([perf book: profiling](https://nnethercote.github.io/perf-book/profiling.html)).
- 측정에는 release를 이어받고 `debug = "line-tables-only"`와 프레임 포인터를 켠 프로필을 씁니다.
- 비용: samply 설치(허락 필요). 결정성: 영향 없음.

**L. 번호가 촘촘한 ID에는 `BTreeMap` 대신 배열 쓰기**
- `fes-sim/src`에 `BTreeMap`이 334곳 있습니다. 가장 많은 곳은 다음과 같습니다.
  - `agents/intermediation/state.rs` 32곳
  - `stats/save.rs` 17곳
  - `stats/aggregate.rs` 15곳
  - `agents/merchants` 14곳
- 키가 촘촘한 번호라면 ID로 찾는 `Vec`이 `BTreeMap`과 같은 순서로 돌고 트리 탐색이 없습니다.
- 효과: K로 이 맵들이 실제로 느린 곳인지 보기 전에는 모릅니다.
- 결정성: 오름차순 순회와 키가 없을 때의 동작이 같아야만 유지됩니다. 골든 검사를 통과해야 합니다.
  - `HashMap`으로 바꾸면 안 됩니다. 순회 순서가 해시 함수와 삽입 이력에 따라 달라집니다.
  - Fx 해시는 빠르지만 순서를 고정해 주지는 않습니다([perf book: hashing](https://nnethercote.github.io/perf-book/hashing.html)).

**M. 할당 재사용**
- `fes-sim/src`에 `Vec::new`/`vec!`이 640곳, `.clone()`이 261곳 있습니다.
- 턴마다 새로 만드는 버퍼는 남겨 두고 비워서 다시 쓸 수 있습니다([perf book: heap allocations](https://nnethercote.github.io/perf-book/heap-allocations.html)). 엔진은 미리보기에서 이미 이렇게 합니다(`preview_scratch`).
- 효과: K 전에는 모릅니다.
- 결정성: 쓰기 전에 비우면 영향 없음. 임시 버퍼가 저장 상태에 들어가면 안 됩니다.

**N. 자료 배치 (SoA, 필드별 배열)**
- 이미 여러 저장소가 필드별 배열을 씁니다. 예: `MarketStore`의 `stock`, `market_cell_start`, `market_cell_count`.
- 넓은 구조체에서 캐시 미스가 많다고 K가 보여 줄 때만 더 바꿀 가치가 있습니다. 효과는 확인 안 됨입니다.
- 결정성: 영향 없음.

**O. 네이티브 빌드의 PGO (실행 기록 기반 최적화)**
- 효과: 보통 10% 이상입니다([perf book](https://nnethercote.github.io/perf-book/build-configuration.html)).
- 방법: `-Cprofile-generate`로 빌드, 연습 실행, `llvm-profdata merge`, `-Cprofile-use`로 다시 빌드합니다([rustc PGO](https://doc.rust-lang.org/rustc/profile-guided-optimization.html)). `llvm-tools-preview`가 필요합니다.
- 웹(wasm) 빌드의 PGO는 문서가 없어 네이티브 빌드만 대상으로 봅니다. 확인 안 됨입니다.
- 비용: 배포마다 빌드 한 번과 연습 실행이 더 듭니다.
- 위험: 연습 실행이 실제 플레이와 다르면 오히려 느려질 수 있습니다([cargo-pgo](https://github.com/Kobzol/cargo-pgo)).
- 결정성: 정수 코드의 의미는 바뀌지 않습니다. 골든 검사로 확인합니다.

**P. 시스템 병렬화 (네이티브만)**
- 웹은 단일 스레드 wasm이고, 그 환경에서 rayon은 스레드를 만들 수 없습니다([rayon#861](https://github.com/rayon-rs/rayon/issues/861)). 병렬 경로는 네이티브 전용이어야 하고, 웹용 직렬 경로가 같은 결과를 내야 합니다.
- rayon의 reduce 순서는 정해져 있지 않으니 결과를 고정된 순서로 합쳐야 합니다([rayon docs](https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html)).
- 효과: 네이티브 플레이와 테스트만 빨라집니다. 웹 우선 제출에는 우선순위가 낮습니다.

**Q. 메모리 할당기 (mimalloc)**
- 할당이 많은 프로그램에 도움이 될 수 있지만, 결과는 플랫폼마다 다릅니다([perf book](https://nnethercote.github.io/perf-book/build-configuration.html); [mimalloc](https://github.com/microsoft/mimalloc)).
- 네이티브에서는 됩니다. wasm 지원은 확인 안 됨이고, wasm은 기본으로 dlmalloc을 씁니다([dlmalloc-rs](https://github.com/alexcrichton/dlmalloc-rs)).
- M 뒤에 잽니다. 결정성: 영향 없음.

## 4. 적용 순서

**지금 바로 해도 되는 것.** 시뮬레이션 코드를 건드리지 않는 테스트·도구 변경이라 Plan 3·4와 함께 진행할 수 있습니다.

1. cargo-nextest를 설치하고 전체 규모 테스트 그룹(동시 4개) 설정을 둡니다(A). 내려받기라 허락이 필요합니다.
2. `living_start_free_mode`를 씨앗별로 나눕니다(B).
3. 수정-검사 반복용 빠른 검사를 만듭니다(D). 푸시 전 전체 검사는 그대로 둡니다.
4. samply를 설치하고 배포 설정에서 전체 규모 프로파일을 한 번 기록합니다(K). 측정만 합니다.

테스트 파일 변경은 Codex의 작업 영역을 건드립니다. Plan 3 단계 도중이 아니라 단계 사이에 넣어야 합니다.

**Plan 3·4 구현이 끝난 뒤에 할 것:**

5. 시나리오 테스트의 시작 세계 공유(C). 시나리오와 저장 형식이 더 바뀌지 않을 때 합니다.
6. 통합 테스트를 프로그램 하나로 합치기(E). 그다음 빌드 작업 3·4개를 다시 재고(G), 2.2절에서 이득이 보이면 `rust-lld`를 적용합니다(H).
7. 결과 고정 해시 비교를 다시 켜고 기준값을 새로 기록합니다. 이후 모든 단계는 해시가 바뀌지 않아야 합니다.
8. 4번 프로파일을 보며 코드를 고칩니다.
   - 프로파일에서 `agents.banks`의 비용이 세계보다 빨리 커진다고 확인되면 은행부터 고칩니다. 큰 시스템 중 컴파일 설정으로 거의 줄지 않은 유일한 시스템이라(2.4절), 전체 규모 플레이에서 가장 큰 단일 이득이 있을 가능성이 큽니다.
   - 그다음 `agents.merchants`와 `economy.pricing`입니다.
   - 각 시스템에서는 알고리즘을 먼저 보고, 그다음 촘촘한 맵(L)과 할당(M)을 봅니다.
9. 네이티브 빌드 PGO(O). 할당기(Q)는 프로파일에서 할당이 두드러질 때만 합니다.
10. 시스템 병렬화(P)는 Chroma Awards 제출 전에는 하지 않습니다.

제출 일정: Chroma Awards 마감은 2027-01-07 23:45 PT입니다.
- 1~4번은 Plan 3·4 작업 시간을 줄여 줍니다.
- 5~9번은 제출 빌드가 쓰는 코드를 바꾸므로, 제출 빌드 전에 하나하나 골든 검사를 통과해야 합니다.

## 5. 사용자가 정할 것

1. cargo-nextest와 samply를 설치할까요? crates.io나 GitHub 릴리스에서 내려받아야 합니다.
2. `living_start_free_mode`를 씨앗별로 나누는 테스트 변경을 지금 허락할까요, Plan 3 뒤로 미룰까요?
3. 전체 규모 테스트 그룹의 동시 개수는 4개(안전, 약 1.8GB)와 6개(빠름, 약 2.7GB, 여유 메모리 한계 근처) 중 무엇으로 할까요?
4. 수정-검사 반복에서는 무거운 테스트를 빼고, 전체 검사는 푸시 전에만 돌려도 될까요?
5. 코드 최적화(8·9번)를 Chroma 제출 전에 할까요, 아니면 제출 전에는 빌드·테스트 속도만 다룰까요?

### 5.1 정한 것 (2026-12-14)

- 1번: 설치함. 공식 GitHub 릴리스 zip에서 받아 SHA-256을 확인하고 `~/.cargo/bin`에 넣었습니다. cargo-nextest 0.9.152, samply 0.13.1. 저장소는 바꾸지 않았습니다.
- 3번: 동시 4개. 크기를 따로 말씀하지 않으셔서 안전한 쪽으로 정했습니다.
- 4번: 수정-검사 반복은 빠른 검사, 전체 검사는 푸시 전마다 돌립니다.
- 2번, 5번: 아직 정하지 않음.

## 6. 출처

2026-12-14에 확인한 웹 자료와 로컬 근거는 영문판 6절에 모두 적었습니다. 같은 목록입니다.

웹:

- https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html
- https://nnethercote.github.io/perf-book/build-configuration.html
- https://nnethercote.github.io/perf-book/compile-times.html
- https://nnethercote.github.io/perf-book/profiling.html
- https://nnethercote.github.io/perf-book/hashing.html
- https://nnethercote.github.io/perf-book/heap-allocations.html
- https://doc.rust-lang.org/cargo/reference/config.html
- https://doc.rust-lang.org/cargo/reference/profiles.html
- https://doc.rust-lang.org/cargo/reference/cargo-targets.html
- https://doc.rust-lang.org/rustc/codegen-options/index.html
- https://doc.rust-lang.org/rustc/profile-guided-optimization.html
- https://doc.rust-lang.org/std/sync/struct.OnceLock.html
- https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable/
- https://blog.rust-lang.org/2023/11/09/parallel-rustc/
- https://blog.rust-lang.org/2026/03/13/call-for-testing-build-dir-layout-v2
- https://goals.rust-lang.org/2026/parallel-front-end.html
- https://github.com/rust-lang/rust/issues/71520
- https://github.com/rust-lang/cargo/issues/12912
- https://rust.googlesource.com/rust/+show/HEAD/compiler/rustc_codegen_cranelift/Readme.md
- https://bevy.org/learn/quick-start/getting-started/setup/
- https://github.com/mozilla/sccache
- https://nexte.st/docs/design/how-it-works/
- https://nexte.st/docs/design/why-process-per-test/
- https://nexte.st/docs/running/
- https://nexte.st/docs/configuration/test-groups/
- https://nexte.st/docs/configuration/threads-required/
- https://nexte.st/docs/features/slow-tests/
- https://nexte.st/docs/filtersets/
- https://github.com/mstange/samply
- https://github.com/flamegraph-rs/flamegraph
- https://github.com/Kobzol/cargo-pgo
- https://github.com/microsoft/mimalloc
- https://github.com/alexcrichton/dlmalloc-rs
- https://github.com/rayon-rs/rayon/issues/861
- https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html
- https://learn.microsoft.com/en-us/cpp/build/reference/debug-generate-debug-info

로컬 근거:

- `plan3-impl/.superpowers/sdd/plan3/build-time-9.md`
- `D:/FES-target/plan3-impl-step5-logs/test-nofail.txt`
- `D:/FES-target/plan3-impl-step9-logs/test-final-tree.txt`
- `D:/FES-target/opt-research/logs/` (`summary.txt`, `build-*.txt`, `timing-*.html`, `run-*.txt`)
