# 엔진 속도 개선 인계 메모 (2026-12-17)

새 세션은 이 메모, `AGENTS.md`, `Docs/superpowers/agent-rules.md`, 그리고 [통합 계획서](2026-12-17-engine-speedup-integrated.ko.md)의 13~19절만 읽고 이어간다. 영문본: [handover.md](2026-12-17-engine-speedup-handover.md).

## 1. 목표와 방침

- **목표**: fullscale 시드 1, 플레이 52주 총 실행 시간을 원본의 10%로. 실행 B 179.17초 → 17.9초. 클라우드 수치는 참고값이고, 합격 판정은 Windows 기계에서 같은 조건으로 잰 전후 비율로 한다.
- **출시 대상**: Steam 네이티브 데스크톱, Windows 우선. wasm/브라우저는 쓰지 않는다(제거 계획 2026-12-17 승인, [remove-wasm](2026-12-17-remove-wasm.ko.md) 실행 전까지 CI와 검증 절차에는 wasm 컴파일 검사가 남는다). 프론트엔드는 Codex의 Tauri 네이티브 셸이다.
- **소유자 방침**: 결과가 달라지는 것도 허용하지만 이 단계의 작업은 전부 결과 동일로 해 왔다. 결정성, 회계 정합성, NPC·시장 수, 옛 세이브 호환은 지킨다. 섀도 검사(테스트 빌드에서 이전 계산과 대조)는 필수.
- **상태 저장 방식**: 되돌리기 기록(R1, 첫 쓰기 때 복사·편집 기록) 방식을 계속 쓴다.

## 2. 현재 상태

- 브랜치 `claude/relaxed-gates-83gt3t`. 엔진 작업은 `19442c7`까지 푸시됨. PR은 만들지 않는다(요청 시에만).
- 최신 측정(19절, 클라우드 Linux 4코어, 1회): 작업자 4개 **47.47초**(원본 대비 3.77배), 작업자 1개 57.96초(기계 잡음 포함). 목표까지 29.6초.
- 남은 큰 시스템(작업자 4, 초): 상인 10.2(도매 입찰 2.9 포함), 고용 큐 5.4, 분기 개장 5.6(승계 해제 3.1), 가격 5.4, 원격 판매 4.4, 생산 3.9, 요청 2.6, `finish:stats` 2.6, 계약 1.9, 신용 1.0.
- 측정 요약 표: `Docs/superpowers/research/2026-12-16-engine-exact-speedups/raw/fullscale-seed1-summary.csv`(단계별 열). 원본 프로필 CSV는 커밋 `19442c7`에 남아 있다.
- 병렬 기반: `engine/fes-sim/src/parallel.rs`의 `ForkJoin::map`(작업자별 scratch·계측 수집). 작업자 수는 환경 변수 `FES_WORKERS` 또는 코어 수(최대 8), `SimulationBuilder::workers(n)`. wasm32는 항상 1. `SimContext: Sync`를 컴파일 시점에 검사한다.

## 3. 다음 작업 (권장 순서)

1. **폐업 정산의 세금 산정**(`closing/final_estate/assess_tax` 1.79초, `closing/settle` 2.24초). 원래 1번이던 판매 통화 증분 갱신은 이미 동작하고 있었다(`retitled_calls` 107, 다시 읽을 셀 0, 마감 중 갱신 0.22초). 근거는 통합 계획서 20.2절.
2. **원격 판매 병렬화**(`agents.facility_remote_sale` 4.4초). 고용 큐의 `StagedTitle`, `HireEvaluator`, `fork`, `PassRows`를 재사용. 판매 성공 시 계약·화물·진열·현금이 바뀌므로 "묶음을 병렬 조사 → 순서대로 적용 → 첫 성공 뒤 나머지 버리고 다시 조사" 방식. 먼저 판매 성공률을 카운터로 잰다.
3. **가격**(5.4초), **상인 소매 큐·실행**, **`finish:stats`** 재분석.
4. **요청·신용의 병렬 후보**: `post_towns`의 `household_wish`·scan, 신용 `finance_candidates`는 셀별 읽기 전용 → 셀 순서로 합치면 된다. `lines_of`를 생산·요청이 같은 턴에 두 번 만든다(공유하려면 변경 표시 필요).
5. 묶음마다: 병합 → 1회 검증 → 측정 → 계획서 절 추가(한/영) → 요약 표에 열 추가 → 커밋·푸시.

## 4. 검증 절차 (묶음당 1회, 전부 통과해야 푸시)

```bash
cd engine && cargo fmt --check && cargo check -p fes-sim --all-targets --all-features && cargo check -p fes-sim && cargo check -p fes-sim --target wasm32-unknown-unknown && bash scripts/check_file_length.sh
```

측정 도구는 `Docs/superpowers/research/2026-12-16-refactor-baseline`(`fes-refactor-baseline`). 데이터 경로 `../../../../data`, 기준 다이제스트 `../2026-12-16-engine-exact-speedups/digests/{fullscale-seed1,fullscale-seed2,s1-seed11}.csv`.

1. 빌드: `cargo +1.99.1 build --locked --release`, 섀도: `CARGO_TARGET_DIR=$PWD/target-shadow cargo +1.99.1 build --locked --release --no-default-features --features shadow`.
2. 측정(단독 실행): `FES_WORKERS=1`과 `4`로 `--dataset fullscale --seed 1 --pass profile > prof-wN.csv`.
3. 대조(동시 실행 가능, 작업자 수를 바꿔 가며):
   - 시드 1 작업자 4: `--pass normal --invariants --keep-going --digest fs1.csv --section-digest fs1-sec.csv --save-check auto --save-check-weeks 4`
   - 섀도 작업자 3: `target-shadow/...` 시드 1 `--invariants --keep-going --digest sh1.csv`
   - 시드 2 작업자 8, S1(`--dataset s1`) 작업자 2, 시드 1 작업자 1
   - 각각 `python3 compare.py 기준.csv 결과.csv` → "identical N turns"(73·73·54)
4. `cd engine && cargo run -q -p fes-golden -- check --fixtures fixtures`, 같은 명령에 `--steps`. **종료 코드가 0인지 푸시 전에 반드시 확인**(경매 수정 때 이걸 놓쳐 되돌린 적 있음).
5. 결함 주입: 측정 도구 폴더에서 `CARGO_TARGET_DIR=$PWD/target-shadow cargo +1.99.1 test --locked --release --no-default-features --features shadow --test faults` → 21건 통과.

검증·측정 출력은 작업 공간(scratchpad)에 둔다. **원본 프로필 CSV는 커밋하지 않고** 요약 표에 열만 추가한다.

## 5. 하위 에이전트 운용

- 모델·강도는 `agent-rules.md` 규칙: 엔진 설계·결정성·병렬 작업은 Opus, 범위가 명확한 수정·계측은 Sonnet 높은 강도, 기록·집계 같은 기계적 작업은 Haiku/Sonnet 낮은 강도.
- 각 에이전트는 `isolation: worktree`, 공유 target `CARGO_TARGET_DIR=/home/user/Fantasy-Economic-Simulator/engine/target`. 실행 허용: `cargo fmt --check`, `cargo check`(all-targets/all-features, plain, wasm32), 자기 테스트(`touch fes-sim/src/lib.rs` 후 테스트 이름 확인). 시뮬레이션·릴리스 빌드 금지(디스크·시간). 커밋은 하되 푸시 금지.
- 지시문에 넣을 것: 결과 동일(작업자 수와 무관), 저장 형식 변경 금지, `#[cfg(feature = "testing")]` 섀도 검사, 작업자 1·2·여러 개 동일 결과 시험, 계측(벽시계 행·카운터), `SimContext`에 `RefCell`/`Cell`/`Rc` 금지, `unsafe`·새 의존성·핫패스 Mutex 금지, 파일 1000줄 이하(`hiring/lifecycle.rs` 992, `economy/markets/lots.rs` 979, `agents/facilities/lots.rs` ~999는 더 늘리지 말 것), 다른 에이전트와 파일 범위 분리, 사용량 한도 근처면 커밋 또는 인계 메모.
- 커밋 꼬리: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`와 `Claude-Session:` 줄. 다른 모델 식별자는 푸시하지 않는다.
- 병합은 `--no-ff`. `engine/fes-sim/src/probe.rs`의 카운터 목록에서 충돌이 자주 난다(양쪽 다 남기면 된다).

## 6. 환경 주의

- 디스크가 작다(약 10GB 여유). `engine/target/debug/incremental`이 수 GB로 커지면 지운다. 병합 끝난 워크트리는 `git worktree remove`.
- 공유 target에서 다른 워크트리의 오래된 테스트 바이너리가 돌 수 있다 → `touch fes-sim/src/lib.rs`.
- 클라우드에서는 사용자 PC에 연결할 수 없다(요청하지 말 것). 시간은 한국시간으로 알린다.
- 정지 훅이 푸시를 재촉해도 엔진 작업은 검증 통과 후에만 푸시한다.

## 7. 소유자 결정 대기·보류

- **PC 전후 측정**: 로컬 Codex용 프롬프트를 사용자에게 전달함(기준 `6a00c8c` 대 최신, fullscale 시드 1 `--weeks 13`, 기본·1스레드). 결과가 오면 계획서에 기록(클라우드 수치와 섞지 말고 비율로만).
- **wasm 제거 계획**: 2026-12-17 승인. 결정은 계획서 3절에 기록(턴 벤치는 네이티브 하네스로 이전, `web`·`release` 워크플로는 정적 검사만 유지, Pages 마지막 배포본은 그대로). 구현은 Codex 담당.
- **밸런싱 통합 단계로 미룸**: 경매 마감 결함 수정(커밋 `7e20d09`, 되돌림 `6785bef`; 골든 픽스처가 바뀌므로 재기록 필요), R3 규칙, NPC 파산·보관 채무 차단, 픽스처 재기록(소유자 확인 필요).
- **보류 커밋**: LOD 모드 1 고정 `0c7b18d`는 원격에 없으므로 [held/0c7b18d-lod-mode-1.patch](held/0c7b18d-lod-mode-1.patch)로 보존. LOD 집계 코드 삭제 계획 때 함께 적용한다.
- **미뤄 둔 것**: 테스트 단축 작업 6, clippy 정리, 알려진 실패 테스트 5건, 전체 nextest, `fes-golden --runs`, 대조 검사·계측 코드 정리(최적화 종료 후).

## 8. 규칙 요약

- 사용자 보고는 한국어, 간결하게. 측정값과 추정을 구분하고, 다른 시드·실행의 수치를 합산·연결하지 않는다.
- 스테이징은 경로로(`git add -A` 금지). `Packages/`, `ProjectSettings/`, `.serena/`, 빌드 산출물, 5MB 초과 파일, 비밀은 올리지 않는다. 강제 푸시·이력 재작성 금지. 픽스처는 계획 단계와 소유자 확인이 있을 때만 재기록.

## 9. 역할 분담: 개발은 로컬, 검증·측정은 클라우드 (소유자 결정 2026-12-17)

근거: Windows PC 전후 측정(`origin/claude/windows-speed-check`, `b07d484`)에서 같은 커밋 쌍의 플레이 13주 배율이 Windows와 클라우드 모두 3.32배로 같았다. 결과가 같은 최적화의 효과는 클라우드 측정으로 판단한다. 재측정은 하지 않는다.

**로컬 Windows 개발 세션**
1. 시작 시 `git fetch origin claude/relaxed-gates-83gt3t`로 최신을 받고, 로컬에만 있는 변경은 덮어쓰지 않는다.
2. 코드를 쓰고 가벼운 검사만 돌린다: `cargo fmt --check`, `cargo check`(all-targets/all-features, plain, wasm32), 자기 단위 테스트, 파일 길이 검사(Git Bash). 1년 대조 검증·골든 `--steps`·결함 주입·프로필 측정은 로컬에서 돌리지 않는다.
3. 묶음이 준비되면 작업 브랜치에 커밋·푸시하고 클라우드 검증을 요청한다. 검증 통과 전 엔진 변경은 이 작업 브랜치에만 둔다.
4. 명령 대응: `FES_WORKERS=4 명령` → `$env:FES_WORKERS=4; 명령; Remove-Item Env:FES_WORKERS`, `python3` → `python`/`py -3`, 셸 스크립트는 Git Bash, 결과물은 저장소 밖 임시 폴더.

**클라우드 검증 세션**
1. 브랜치 최신을 받고 4절 절차를 그대로 돌린다(작업자 수 1·2·3·4·8, 동시 실행 가능).
2. 통과하면 측정 요약 표에 열을 추가하고 계획서에 절을 기록해 푸시한다. 실패하면 푸시하지 않고 어느 갈래·구역에서 달라졌는지 보고한다.
3. 6절 디스크 정리 규칙을 지킨다.

**PC 측정**: 최신 커밋의 52주 PC 측정은 통합 계획서 20절(기준 258.14초, 기본 51.44초 = 5.02배, 작업자 1 112.82초; 같은 커밋 클라우드는 3.77배). 이후에는 최적화를 마무리할 때 한 번만 한다(병렬화 효과는 클라우드 4코어보다 PC 8코어에서 크게 나오므로 최종 확인용). 그 외에는 클라우드 수치로 판단하고, 두 환경의 수치는 섞지 않고 비율로만 비교한다.

**중복 방지**: 두 세션이 같은 브랜치에 동시에 푸시하지 않는다. 푸시 전 `git fetch` 후 원격 최신이 내가 받은 것과 같은지 확인한다.
