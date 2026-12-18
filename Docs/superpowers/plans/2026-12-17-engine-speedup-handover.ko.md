# 엔진 속도 개선 인계 메모 (2026-12-17)

새 세션은 이 메모, `AGENTS.md`, `Docs/superpowers/agent-rules.md`, 그리고 [통합 계획서](2026-12-17-engine-speedup-integrated.ko.md)의 13~19절만 읽고 이어간다. 영문본: [handover.md](2026-12-17-engine-speedup-handover.md).

## 1. 목표와 방침

- **목표**: fullscale 시드 1, 플레이 52주 총 실행 시간을 원본의 10%로. 실행 B 179.17초 → 17.9초. 클라우드 수치는 참고값이고, 합격 판정은 Windows 기계에서 같은 조건으로 잰 전후 비율로 한다.
- **출시 대상**: Steam 네이티브 데스크톱, Windows 우선. wasm/브라우저는 쓰지 않는다(제거 계획 2026-12-17 승인; 프론트엔드 쪽에서 Tauri 셸을 연결하면서 wasm을 분리하고 있으므로 Claude와 엔진 작업 갈래는 [remove-wasm](2026-12-17-remove-wasm.ko.md)을 건드리지 않으며, 엔진 속도 개선 검증에서 wasm32 컴파일 검사를 뺐다). 프론트엔드는 Codex의 Tauri 네이티브 셸이다.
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

엔진 속도 개선 검증에서 wasm32 검사는 제외한다(프론트엔드 쪽에서 wasm 분리 중).

```bash
cd engine && cargo fmt --check && cargo check -p fes-sim --all-targets --all-features && cargo check -p fes-sim && bash scripts/check_file_length.sh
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
- 각 에이전트는 `isolation: worktree`, 공유 target `CARGO_TARGET_DIR=/home/user/Fantasy-Economic-Simulator/engine/target`. 실행 허용: `cargo fmt --check`, `cargo check`(all-targets/all-features, plain; wasm32 검사는 제외), 자기 테스트(`touch fes-sim/src/lib.rs` 후 테스트 이름 확인). 시뮬레이션·릴리스 빌드 금지(디스크·시간). 커밋은 하되 푸시 금지.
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
- **wasm 제거 계획**: 2026-12-17 승인. 결정은 계획서 3절에 기록(턴 벤치는 네이티브 하네스로 이전, `web`·`release` 워크플로는 정적 검사만 유지, Pages 마지막 배포본은 그대로). 프론트엔드 쪽에서 Tauri 셸을 연결하면서 함께 처리하며, Claude와 엔진 작업 갈래는 건드리지 않는다.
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
2. 코드를 쓰고 가벼운 검사만 돌린다: `cargo fmt --check`, `cargo check`(all-targets/all-features, plain; wasm32 검사는 제외), 자기 단위 테스트, 파일 길이 검사(Git Bash). 1년 대조 검증·골든 `--steps`·결함 주입·프로필 측정은 로컬에서 돌리지 않는다.
3. 묶음이 준비되면 작업 브랜치에 커밋·푸시하고 클라우드 검증을 요청한다. 검증 통과 전 엔진 변경은 이 작업 브랜치에만 둔다.
4. 명령 대응: `FES_WORKERS=4 명령` → `$env:FES_WORKERS=4; 명령; Remove-Item Env:FES_WORKERS`, `python3` → `python`/`py -3`, 셸 스크립트는 Git Bash, 결과물은 저장소 밖 임시 폴더.

**클라우드 검증 세션**
1. 브랜치 최신을 받고 4절 절차를 그대로 돌린다(작업자 수 1·2·3·4·8, 동시 실행 가능).
2. 통과하면 측정 요약 표에 열을 추가하고 계획서에 절을 기록해 푸시한다. 실패하면 푸시하지 않고 어느 갈래·구역에서 달라졌는지 보고한다.
3. 6절 디스크 정리 규칙을 지킨다.

**PC 측정**: 최신 커밋의 52주 PC 측정은 통합 계획서 20절(기준 258.14초, 기본 51.44초 = 5.02배, 작업자 1 112.82초; 같은 커밋 클라우드는 3.77배). 이후에는 최적화를 마무리할 때 한 번만 한다(병렬화 효과는 클라우드 4코어보다 PC 8코어에서 크게 나오므로 최종 확인용). 그 외에는 클라우드 수치로 판단하고, 두 환경의 수치는 섞지 않고 비율로만 비교한다.

**중복 방지**: 두 세션이 같은 브랜치에 동시에 푸시하지 않는다. 푸시 전 `git fetch` 후 원격 최신이 내가 받은 것과 같은지 확인한다.

## 10. 클라우드 검증용 묶음: 9개 갈래와 검토 수정 (2026-12-18)

소유자 지시("테스트는 전부 건너뛰고 최적화만 전부 실시, 최종 테스트로 바로")에 따라 Claude 하위 에이전트가 로컬에서 만들었다. 로컬에서는 가벼운 검사만 돌렸다: `cargo fmt --check`, `cargo check -p fes-sim --all-targets --all-features`, 기본 `cargo check -p fes-sim`, 파일 길이. **이 묶음에는 테스트, 시뮬레이션, 골든 검사, 측정이 하나도 돌지 않았다.** wasm은 검사하지 않는다(프론트엔드 쪽에서 분리 중).

갈래(`432a4a8` 위에 `--no-ff`로 병합; 절감은 갈래 작성자의 추정, 클라우드 작업자 4개):

| 갈래 | 커밋 | 변경 | 추정 |
|---|---|---|---|
| closing | `3891c4a` | 세금 항목 정리를 `settle_continuing_companies`의 한 번으로 미룸; 고용 기록에서 급여 행; 퇴출 재고는 회사 진열 칸만 읽음; 수탁 정산은 빈 채무 순위를 건너뜀 | 2.0-2.4초 |
| remotesale | `d9ca7bc` | 원격 판매를 병렬 창으로 조사, 로트 순서로 적용, 판매가 정해지면 버리고 다시 조사 | 2.0-2.5초 |
| pricing | `076e3b4` | 주인 통화 표, 병렬 환전 준비와 진열 제안, 자기 인출 뒤 제안 유지, 병렬 수요 조사 | 1.2-1.8초 |
| merchants | `5f1b77e` | 칸 색인 입찰표, 탐색 중 노드 가치·경로 허용 기억, 병렬 가계 수요, 주문 없는 큐 생략 | 1.5-2.8초 |
| finish | `bd1c4d2` | 병렬 분기 집계와 주간 회사세 읽기, 분기 말 장부 한 번 순회, 병렬 판매 통화 갱신 | 1.3-1.7초 |
| reqcredit | `38730c8` | 생산·요청이 함께 쓰는 라인 캐시(턴 넘어서도), 병렬 마을 조사·담보 후보·운영자금 조사, 요청 경제성 기억, 생산 조달 조기 중단 | 1.5-2.5초 |
| hiring | `a9f4565` | 어느 목적지로도 여력이 없는 행을 운송 표본 전에 걸러냄 | 1.3-1.6초 |
| contracts | `0a15588` | 외부 운송 견적을 체결 실행당 한 번만 계산, 당사자 색인 | 1.1-1.3초 |
| banksdef | `9563e51` | 방위 구매가 칸별 수량을 한 번만 읽음; 은행·방위 세부 타이머 | 0.1-0.25초 |

검토(Antigravity CLI, 포니테일 리뷰)는 출시 빌드 결과를 바꾸는 버그를 찾지 못했다. 그 뒤 병합한 수정: `ffb3798`(원격 판매: 테스트 빌드가 실제 넣었다 빼기 경로에서 로트를 두 번 넣어 섀도 실행이 어긋났을 문제; 작업자 1/2/4개와 작은 창을 쓰는 새 테스트 `sale_pass_tests.rs`, 아직 실행 안 함), `0ca4d35`(라인 캐시 열쇠가 `lines_of`의 모든 입력을 덮음, `RoadDistances` 세대 번호; 테스트 전용 즉시 정리 경로 삭제; `apply_exits` 실패 때도 미룬 정리 실행), `e5195da`(`parallel.rs`의 공용 `ForkJoin::map_ranges`/`flat_map_ranges`/`map_ranges_with`, 가계 수요 본문 하나, 주인 통화 규칙 하나, `transfer_facility_title` 보호).

**클라우드 세션이 할 일**
1. 브랜치 끝에서 4절을 그대로 전부 돌린다(wasm 검사 제외). 모든 작업자 수에서 "identical N turns"(시드 1·2: 73, S1: 54), 작업자 3개 섀도 빌드, `--steps` 포함 골든 검사 종료 코드 0, 장애 주입 21 통과, 새 `sale_pass_tests`를 포함한 `cargo test`. (`choices > 0`에서만 실패하면 시험 세계가 13턴에 아무것도 팔지 않는 것이니 더 늦은 턴으로 옮긴다. 동일성 검사는 약하게 하지 않는다.)
2. 섀도 실행이 확인해야 할 가정과 실패 시 볼 곳:
   - closing: `apply_exits`와 `settle_continuing_companies` 사이에 `company_tax.accruals()`를 위치로 읽는 곳이 없다(`agents/intermediation/tax/retiring.rs`).
   - remotesale: 판매처가 그 상품을 전혀 갖지 않은 로트는 넣었다 빼도 `CargoTable`이 그대로다(`remote_sale/sale_pass.rs`, `unstocked`).
   - reqcredit: 어떤 로트도 0보다 적은 수량을 내놓지 않는다(`production/job.rs` `reach_short`); 라인 캐시 열쇠가 완전하다(`production/lines_cache.rs`).
   - contracts: 외부 견적은 체결이 쓰는 값을 읽지 않는다(`contract_system/carriage_plan/outside_costs.rs`).
3. 한 갈래가 동일성을 깨면 그 갈래의 병합 커밋만 되돌리고(`git revert -m 1 <merge>`) 다시 돌린 뒤 어느 갈래인지 보고한다.
4. 모두 통과하면 플레이 52주를 측정하고(기본 작업자 수, 작업자 1개), 측정 요약에 열을, 계획서에 절(한·영)을 새 카운터와 함께 추가한 뒤 푸시한다.

새 카운터와 타이머는 각 갈래 커밋 메시지에 있고 `probe.rs` 목록 끝에 붙어 있다.

## 11. 클라우드 검증용 2차 묶음 (2026-12-18)

기준 `c95b40f`(통합 계획 21절: 작업자 4개 30.48초, 클라우드 목표 17.9초). 10절과 같은 규칙으로 Claude 하위 에이전트가 로컬에서 만들었다. 형식, `cargo check`(all-targets/all-features와 기본), 파일 길이만 돌렸고 **이 묶음에는 테스트, 시뮬레이션, 골든 검사, 측정이 하나도 돌지 않았다.** wasm은 검사하지 않는다.

| 갈래 | 커밋 | 변경 | 추정(작업자 4개) |
|---|---|---|---|
| custody2 | `d599dc0` | 상인 파산 단계마다 소유권 색인 하나; 수탁 종료가 채무 표를 한 번만 읽음(`DueRanks` 재사용); 은행 경매 소유권은 로트 주인만 읽음 | 1.1-1.6초 |
| merchants2 | `adaeebc` | 한 번 훑는 `LotBook::available_to`; 입찰이 탐색의 경로 허용을 그대로 씀; 딜러 입찰 한 번 읽기; 요청 출처 상위 둘을 훑으면서 유지; `refresh_needs` 재고 병렬 읽기; `try_start_trip/*` 세부 타이머 | 0.4-0.7초 |
| production2 | `9fc685d` | 생산 작업을 시설 묶음 단위로 여러 스레드에서 조사, 시설 순서로 적용; 바뀐 칸 표시 후 그 칸을 읽은 줄만 다시 읽음; job.rs 분리(996 → 693줄) | 0.6-1.2초 |
| opening2 | `955ca50` | 분기 개장의 평가·채무·현금·그룹 행 조사를 범위 병렬로; 폐업 채무 처리 두 곳 조기 종료 | 0.6-1.0초 |
| contracts2 | `44f57fc` | 외부 견적 열쇠 (행, 화주 통화, 노선); 그룹 가동률을 체결 실행 동안 캐시; 면허 추첨을 행당 한 번 | 0.5-0.7초 |
| pricing2 | `a5f6b8e` | 단계별 칸 소유권 표; 빈 칸의 인출·구매 건너뛰기; 상위 칸 한 번 찾기; 가격 갱신 병렬(대리 칸과 환전 단계는 순차) | 0.6-1.1초 |
| quotes2 | `5a246b4` | 재고 준비가 공유 라인 캐시 사용; 외부 운송 여력·고용 행 기억; 고용 행 계획 기억; 판매 사이 단가 유지; 고용 묶음 4096 → 16384 | 약 1-2초 |

검토: Antigravity CLI와 포니테일 리뷰 모두 결과를 바꾸는 버그와 상태를 바꾸는 테스트 전용 코드를 찾지 못했다. 그 뒤 병합한 수정: `ff8a700`(폐업 채무 조기 종료 두 곳에 공용 조건과 테스트 확인; 신규 진입 때 그룹 행 훑기 생략; `quote/prospect.rs`로 분리해 `carriage/quote.rs` 994 → 827줄; 상인 입찰 전제 조건 확인), `0b79e2c`(두 파산 단계가 쓰는 `OwnerCells` 소유권 색인 하나로; `BankruptTitles` 이름 변경; 테스트 전용 `go_bankrupt` 삭제), `7f4a11b`(작업자 수별 테스트 `production/job/survey_tests.rs`, `pricing/reprice/step_survey_tests.rs`, `hiring/scans_tests.rs`: 기준값을 낮춰 병렬과 순차를 작업자 1·2·4개로 비교; 테스트 전용 가격 대조가 계측 카운터를 올리지 않게 함).

**클라우드 세션이 할 일**
1. 10절처럼 브랜치 끝에서 4절 전체를 돌린다. 새 테스트 파일 셋을 포함한 `cargo test`도. 새 테스트가 "병렬 경로를 실제로 탔다"는 확인에서만 실패하면 시험 세계가 작은 것이니 세계나 턴을 조정한다. 동일성 검사는 약하게 하지 않는다.
2. 섀도 실행이 확인할 가정: 생산은 모든 로트 쓰기를 표시하고 표시된 칸을 읽은 줄을 다시 읽는다(`production/job/survey.rs`, `purchase.rs`, `output.rs`); 파산 단계 안에서 진열은 칸 끝에 로트가 늘기만 한다(`OwnerCells::has_title`); 화주는 통화로만 외부 견적에 영향을 주고 체결은 그룹 가동률을 바꾸지 않는다(`contract_system/carriage_plan/outside_costs.rs`); 가격은 인출·구매·부패 때마다 칸 소유권을 갱신한다(`economy/pricing/titles.rs`); quotes2의 기억은 판매 뒤 비운다(`remote_sale/scratch.rs`).
3. 한 갈래가 동일성을 깨면 그 병합 커밋만 되돌리고 어느 갈래인지 보고한다.
4. 모두 통과하면 플레이 52주를 측정하고(기본, 작업자 1개) 요약 열과 계획서 절(한·영)을 추가한 뒤 푸시한다. 3차 대상을 고르도록 새 카운터 `production_job.lines_reread_after_a_change`, `contracts.outside_quotes.reused`, `opening_scans.parallel`, `queue_facility_hires.row_plans_reused`와 `try_start_trip/*` 타이머를 확인한다.

## 12. 3차 묶음 (2026-12-18)

기준 `c0ec38c`(11절, 2차. 푸시했지만 아직 검증·측정 전). Claude 한도가 부족해 Codex CLI 갈래가 만들었고 Claude가 합치고 커밋했다. 형식, `cargo check`(all-targets/all-features와 기본), 파일 길이만 돌렸고 **테스트, 시뮬레이션, 골든 검사, 측정은 하지 않았다.**

| 갈래 | 커밋 | 변경 | 추정(작업자 4개) |
|---|---|---|---|
| tax3 | `f4eeeed` | 폐업용 회사별 담보 화물 색인(단계마다); 주간 회사세 발생액 병렬 조사, 회사 순서로 납부 | 0.1-0.3초 |
| merchants3 | `0d215dc` | `try_start_trip`이 도착 칸별 첫 정거장 판매가·딜러 입찰·지불 가능 여부 재사용(가계 수요·입찰 잔량 변경 시 무효화); 도매 입찰 전에 지역 가계 주문을 한 번 계산 | 0.2-0.6초 |
| opening3 | `61dc1b2` | 분기 개장 후보 병렬 조사 후 순서대로 선택, 앞선 선택이 읽은 예약을 바꾸면 재조사; 화물 조사 병렬; 주간 배차가 그룹 가동률 캐시 재사용 | 0.2-0.5초 |

검토(Antigravity CLI, 포니테일): 반드시 고칠 것 1건. 같은 범위에서 수탁 반환이 화물을 옮기면 폐업 화물 색인이 낡을 수 있었다. 수정: `325e649`(색인 범위를 `release_mandatory` 뒤 폐업 처리로 좁힘; 수탁 반환과 이전 자산 이동이 색인을 비움; 회귀 테스트 `cargo/tax_tests.rs`), `99ce667`(개장 대조 검사가 선택 루프를 복사하지 않음; `carriage_plan.rs` 996 → 860, `opportunities.rs` 981 → 904줄; 중복 카운터 제거; 작업자 1·2·4개 재조사 테스트).

**클라우드 세션:** 11절처럼 브랜치 끝에서 11절과 12절을 함께 검증한다. 동일성이 깨지면 3차 병합부터 되돌려 범위를 좁힌다. 새 카운터: `opening_candidates.{parallel,serial_fallback,resurveyed}`, `contracts.dispatch_utilisation.{read,reused}`, 폐업 화물 색인 카운터, `MerchantStopReused`.

## 13. 프로필 기반 최적화(PGO) 측정 (2026-12-18)

`bash engine/scripts/pgo_build.sh [주수=26]`은 측정 하네스(`fes-refactor-baseline`)를 `-Cprofile-generate`로 빌드하고, fullscale·시드 1·지정 주수(`--pass normal`)로 실행한 뒤 `llvm-profdata`(rustup 구성요소 `llvm-tools-preview`; 없으면 스크립트가 `rustup component add` 명령을 출력)로 프로필을 병합하고, `-Cprofile-use`로 `target-pgo/use/`에 다시 빌드한다. 소스·의존성·target-cpu·할당자·panic 방식은 바꾸지 않는다. 환경변수: `TOOLCHAIN`(기본 `+1.99.1`), `PGO_DIR`.

클라우드 측정: 같은 소스 커밋, 같은 시드(fullscale, 시드 1, 52주, `--pass profile`)로 일반 릴리스(4절 빌드)와 `target-pgo/use/release/fes-refactor-baseline`을 각각 `FES_WORKERS=1`과 기본 작업자 수로, 다른 작업 없이 단독 실행한다. 두 합계를 요약표에 열 두 개로 기록한다(PGO는 코드 변경이 아니라 빌드 옵션).

결과는 동일해야 한다: PGO 바이너리로 4절 비교를 한 번 실행한다(최소 시드 1 작업자 4개와 1개 다이제스트 비교, "identical 73 turns" 기대). 차이가 하나라도 있으면 중단하고 보고하며 PGO를 채택하지 않는다.

## 14. 상인 세부 계측 (2026-12-18)

목적: 직렬로 도는 상인 행 처리(`merchants/execute/rows`, 23절 작업자 4개 기준 6.36초 중 2.92초)가 어디에 시간을 쓰는지 찾는다. 측정만 한다. 새 계측 타이머 외에 검증할 코드 변경은 없다.

새 표본 타이머(탐색 32번 중 1번만 잰다, `STEP_SAMPLE_EVERY`), `merchants/execute/rows/step_sampled/act/try_start_trip/weigh_cells/` 아래: `prepare`(재고가 있는 칸 목록과 경로 슬롯), `stock`(칸마다 로트 조회), `routes`(재고가 있는 칸마다 경로 반복).

**범위: 아래 단계만 한다.** 4절과 이전 절의 나머지는 모두 건너뛴다. golden 검사, 장애 주입, 불변식, 세이브·로드 확인, 다른 시드나 작업자 수, 결과 비교, PGO 빌드, 릴리스 빌드 1회 외의 컴파일·clippy 실행을 하지 않는다. 새 타이머는 시계만 읽는다.

1. 이 커밋에서 4절의 릴리스 빌드(일반 빌드만, PGO 없음)를 만들고 fullscale, seed 1, 52주, `--pass profile`을 `FES_WORKERS=1`과 기본 작업자 수로 돌린다.
2. 요약에 `stage12-w1-run1`, `stage12-w4-run1` 열을 추가한다. 두 새 열에는 `merchants/` 또는 `wholesale_bids/`로 시작하는 **모든** 타이머 이름의 `timer_s` 행을 적는다(요약에 이미 있는 행만이 아니다). 모든 `step_sampled/*`와 `try_start_trip/*` 행을 포함한다. 이전 열은 새 행에서 비워 둬도 된다.
3. 짧은 계획 절(KO/EN)에 `try_start_trip/*`와 `weigh_cells/*` 타이머에 32를 곱한 값(전체 시간 추정)을 `merchants/execute/rows` 옆에 표로 적는다. 원본 프로파일 CSV는 커밋하지 않는다.
