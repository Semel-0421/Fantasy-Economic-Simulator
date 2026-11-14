# 경제 3a단계: 1시대 카탈로그 하나 — 구현 계획

영어 원본: `2026-11-15-economy-step3a.md`. 실행하는 에이전트는 영어 원본을 따르며, 이 사본은 사용자
검토용입니다.

**목표:** 엔진과 웹 앱이 승인된 98개 상품 카탈로그를 1시대로 읽어 자유 모드와 세 교육 시나리오를
돌립니다. C# 패리티 규칙은 Rust 엔진이 스스로 기록한 기준 데이터(fixture)로 바뀝니다.

**방식:**
1. 데이터를 한곳으로 모으고, `fes-parity`를 `fes-golden`으로 바꿉니다. `fes-golden`은 Rust가 만든 기준
   데이터를 기록하고 검사합니다. 지금 데이터로 다시 기록해도 기존 기준 데이터가 하나도 바뀌지 않으면
   기록기가 맞다는 증거가 됩니다.
2. 로더가 새 열을 읽게 하되, 옛 열도 계속 읽게 둡니다. 이 동안 기준 데이터가 그대로이면 동작이 바뀌지
   않았다는 증거가 됩니다.
3. 그다음에 새 데이터로 바꾸고, 옛 열을 없애고, 기준 데이터를 다시 기록합니다.

**기술:** Rust 작업 공간 `engine/`(fes-core, fes-data, fes-sim, fes-save, fes-wasm), TypeScript 웹 앱
`web/`(Vite, Vitest), CSV와 RON 데이터.

**설계서:** `Docs/superpowers/specs/2026-11-14-industry-structure-design.md`(구조)와
`Docs/superpowers/specs/2026-11-14-goods-and-tags-design.md`(목록). 실행자는 둘 다 읽습니다.

**실행자:** 작업마다 Sonnet 서브에이전트 하나와 새 검토자 하나(사용자 결정, 2026-11-14). 플래너(Claude)는
작업 보고서마다 이 계획과 대조해 검토합니다.

## 전체 제약

- 브랜치 `rust-port`. 경로를 지정해 커밋합니다(`git commit -- <경로>`). `git add -A` 금지.
  `Packages/`, `ProjectSettings/`, `.serena/`, 빌드 산출물, 5MB 넘는 파일은 스테이징하지 않습니다. 푸시하지
  않습니다.
- 커밋 꼬리말: `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- 코드, 주석, 커밋, 보고서는 영어입니다.
- 결정성: 같은 데이터·시드·명령은 같은 해시를 냅니다. 로드할 때 무작위 없음. 시뮬레이션 상태에 부동소수점
  없음.
- 파일 길이 제한: 작업마다 `bash engine/scripts/check_file_length.sh` 통과.
- 작업마다 엔진 검사: `engine/`에서 `cargo fmt --check`, `cargo clippy --all-targets --all-features --
  -D warnings`, `cargo test --all-features`, `cargo check -p fes-sim --target wasm32-unknown-unknown`,
  그리고 (2번 작업부터) `.github/workflows/engine.yml`의 `fes-golden check` 명령.
- `web/`가 바뀌면 웹 검사: `npm run lint`, `npm run typecheck`, `npm test`, `npm run build`.
- 턴 예산(웹 빌드, 대규모 세계, 0~53턴): 최악 1초 미만, 평균 0.7초 미만.
- Unity 파일(`Assets/`, `ProjectSettings/`, `Packages/`)은 고정합니다. 1번 작업 뒤로는 아무것도 읽지 않고,
  수정하지도 않습니다.
- 이 계획 전체의 시대는 1입니다. 뒤 시대의 행은 작성하고 검증하지만 세계에는 올리지 않습니다.
- 기준 데이터 다시 기록(`fes-golden record`)은 그렇게 하라고 적힌 단계에서만 합니다. 작업 보고서에 다시
  기록한 파일과 이유를 모두 적습니다.

## 검토 초점

1. 데이터가 바뀌기 전의 저장 파일을 불러오면 패닉이 아니라 기존의 "다른 데이터" 메시지로 거부해야
   합니다. 5번 작업에서 테스트합니다.
2. 태그가 어떤 1차 시설과도 맞지 않는 마을은 1차 생산자 없이, 패닉 없이 시작해야 합니다. 자유 모드의 모든
   마을에는 지형 태그가 하나 이상 있어야 합니다. 4번과 5번 작업에서 테스트합니다.
3. 플레이어나 집단이 시설의 지형이 없는 노드에서 시설 용도를 바꾸려 하면 거부해야 합니다. 4번 작업에서
   테스트합니다.
4. 불러온 시대에 없는 상품·시설·태그를 시나리오가 언급하면, 그 키를 이름으로 밝히며 로드에 실패해야
   합니다. 7번 작업에서 테스트합니다.
5. 이제 상품 키가 평범한 단어입니다(`bread`, `iron`). 화면 문장에서는 표시된 토큰(`{bread}`)만 바꾸고,
   문장 속의 단어 "bread"는 바꾸지 않아야 합니다. 8번 작업에서 테스트합니다.

---

### 1번 작업: 데이터를 한곳으로

지금 자유 모드 CSV는 `Assets/StreamingAssets/Data/`(Unity)에 있고 `web/public/data/`로 복사됩니다.
대규모 세계 CSV는 `engine/fixtures/fullscale/`(C# 내보내기)에 있습니다. 둘 다 `data/scenarios/` 옆의
`data/` 아래로 옮깁니다.

- 만들기: `data/free/*.csv`(Unity 폴더에서 복사, `.meta` 제외), `data/fullscale/*.csv`(`git mv`로
  옮김; `turns.json`은 `engine/fixtures/fullscale/`에 남김), `data/README.md`.
- 수정: `fes_core::testing`에 `free_data_dir()`, `fullscale_data_dir()` 추가. 데이터 경로를 직접 적은
  모든 엔진 테스트와 벤치, `fes-parity`의 기본 경로, `web/scripts/prepare.mjs`, 벤치 설정.
- 확인: 엔진 검사, 패리티 명령, 웹 검사, 벤치(11턴 뒤 해시 일치)가 모두 통과합니다.
- 커밋: `Data: move free-mode and full-scale CSVs under data/`.

### 2번 작업: `fes-golden`이 C# 패리티를 대체

기준 데이터가 C# 내보내기가 아니라 Rust 기록이 됩니다. 기록기가 맞다는 증거: 지금 데이터로 기록하면
지금의 기준 데이터가 그대로 다시 나옵니다.

- `engine/fes-parity/`를 `engine/fes-golden/`으로 이름을 바꿉니다. `check`(지금의 패리티와 같은 검사)와
  `record`(같은 파일을 씀) 두 모드를 둡니다. `primitives.json`(데이터와 무관한 Fx·난수 벡터)은 다시 쓰지
  않습니다.
- 실패하는 테스트를 먼저 씁니다: `record_then_check_round_trips`.
- 기록 결과가 커밋된 파일과 같아야 합니다. 형식만 다르면(키 순서 등) 기록기를 맞추고, 맞출 수 없으면
  보고서에 차이를 보여 줍니다. 이때도 모든 테스트가 통과해야 합니다.
- CI(`engine.yml`)는 `fes-golden check`를 지금과 같은 네 가지 인자로 돌립니다.
- 규칙 문서를 고칩니다.
  - `AGENTS.md`: 플래너 행의 "parity questions"를 "determinism and fixture questions"로 바꿉니다. 핵심
    규칙 "Free mode must equal the C# reference"는 "기록된 기준 데이터와 일치(`fes-golden check`),
    규칙이나 데이터를 바꾸는 계획이 다시 기록할 때를 정함"으로 바꿉니다.
  - `agent-rules.md`와 `.ko.md` 규칙 13: 같은 내용으로 바꿉니다.
  - `engine/fixtures/README.md`: 기록 방법과 다시 기록하는 때.
  - `port-notes.md`: 맨 위에 "C# 패리티는 2026-11-15에 끝났고, 이 메모는 기록용"이라고 적습니다.
- 커밋: `Golden fixtures: fes-golden records and checks, C# parity ends`.

### 3번 작업: 상품 로더가 단계·시대·태그를 읽음

- 상품에 `stage`(raw / material / product), `era`(1~4), `tags`가 생깁니다.
- 태그는 9개입니다: consumer, capital, power, crop, precious, upgrade_part, licensed, made_to_order,
  preserved.
- **[플래너 판단]** `preserved`는 설계서에 없던 아홉 번째 태그입니다. 가계가 텃밭 산물을 파는 규칙이 지금
  `preserved` 카테고리를 읽는데, 그 카테고리가 사라지므로 태그로 옮깁니다. 5번 작업에서 절임, 절인 생선,
  치즈, 통조림에 붙입니다.
- 규칙:
  - 모르는 태그·단계·시대는 행 번호를 밝히는 로드 오류입니다.
  - `consumer`가 있으면 `base_demand`가 0보다 커야 하고, 없으면 0이어야 합니다.
  - 새 형식에서 `requires_license`, `made_to_order` 열은 오류입니다.
- 옛 형식 파일은 지금과 똑같은 특성으로 읽습니다. 기준 데이터가 바뀌지 않아야 합니다.
- 실패하는 테스트 5개를 먼저 쓰고, 엔진 검사와 `fes-golden check`를 통과한 뒤 커밋합니다.

### 4번 작업: 시대별 시설, 지형 태그, 독점 특산품

- `GameDatabase::load_at_era(source, era)`를 추가합니다. 기존 `load`는 1시대입니다.
- `facilities.csv`의 `recipe_e1`~`recipe_e4`: 첫 번째로 비어 있지 않은 열이 그 시설의 시대이고, 불러온
  시대 이하의 마지막 열이 그 시설의 레시피입니다. 옛 `recipe` 열은 `recipe_e1`로 읽습니다.
- 뒤 시대의 상품은 건너뜁니다. 건너뛴 상품을 쓰는 레시피를 불러온 시설이 가리키면 로드 오류입니다.
- 태그 어휘는 `specialties.csv`의 태그들이고, 64개까지입니다. 노드마다 태그 비트마스크를 둡니다.
- `terrain` 열: 시설은 그 태그 중 하나가 있는 노드에만 섭니다. 세계 생성, 집단의 시설 설립, 용도 변경 모두
  같은 검사(`allowed`)를 거칩니다.
- `specialties.csv` 새 형식은 `tag,good,kind`입니다. kind는 `exclusive` 또는 `affinity`입니다. 독점 상품은
  지형이 정확히 그 태그인 시설만 만들 수 있습니다.
- 세계 생성 때 독점 시설은 그 태그가 있는 마을들에 고르게 배치합니다.
- 실패하는 테스트 9개를 먼저 씁니다. 지금 데이터에는 지형도 독점도 없으므로 기준 데이터는 그대로여야
  합니다. 대륙(`continent`) 규칙은 5번 작업까지 남깁니다.

### 5번 작업: 자유 모드 카탈로그

- `data/free/`의 상품, 레시피, 시설, 특산, 시장 프로필, 노드 태그, 이벤트, 설정을 목록 설계서 2~5절대로
  다시 씁니다. 네 시대의 레시피를 지금 모두 씁니다.
- 텃밭 산물(`home_output`)은 채소·과일 40, 치즈 10, 절임 10입니다. 무게와 부피는 유지되는 키는 그대로,
  새 키는 가장 비슷한 지금 상품에서 가져옵니다.
- 옛 형식 지원, `provisions`/`preserved` 카테고리 이름, `continent` 규칙을 없앱니다. 옛 상품 키를 쓰는
  테스트를 고칩니다.
- `catalogue.rs` 테스트를 시대 1~4에서 각각 돌립니다.
  - 상품 98개, 시대별 53 / 16 / 13 / 16
  - 모든 투입재를 앞에서 만듦
  - 레시피당 투입재 4개 이하
  - 기준 가격에서 모든 시설이 흑자
  - 모든 상품에 쓰임새가 있음
  - 1차 시설에는 지형이 있음
  - 특산 원재료는 독점
  - 모든 마을에 지형 태그가 있음
  - 특산 태그는 마을 한 곳에만 있음
  - 옛 저장 파일은 패닉 없이 거부됨
- 30년 실행을 확인합니다: 첫해 파산이 시설의 10% 미만이고, 빵·옷·수공구가 매년 거래되어야 합니다.
- 기준 데이터를 다시 기록합니다. GDD(`SYS_PRODUCTION.md`, `03_Decisions.md`)에 새 결정 항목을 추가합니다.
- 커밋: `Free mode: the 98-good catalogue at era 1`.

### 6번 작업: 대규모 세계에 카탈로그 적용

- `data/fullscale/`의 상품·레시피·시설·특산·시장 프로필은 자유 모드 파일을 그대로 복사합니다.
- `data/tools/tag-fullscale.mjs`가 노드 키에서 정해진 규칙으로 태그를 붙입니다.
  - 모든 마을에 지형 태그 1~2개
  - 특산 태그는 마을의 약 1.5%에, 한두 지역 안에 모아서
  - 에테르 광맥은 약 3%에
  - 해안은 항구 도시의 마을에만
- 테스트: 자유 모드와 파일이 같음, 모든 태그가 있음, 어느 나라도 특산 10가지를 모두 갖지 않음, 모든 마을에
  지형 태그가 있음.
- `fullscale/turns.json`을 다시 기록하고 벤치를 돌립니다(최악 1초 미만, 평균 0.7초 미만).
  `ceiling.json`은 측정한 최악값 × 1.5로 정하되 3000ms를 넘지 않게 합니다.

### 7번 작업: 세 시나리오를 새 상품으로

- S1(첫 거래, 공구 계약): 싼 상품은 `grain`, 계약 상품 `g6_0`은 `hand_tools`로 바꿉니다.
- S2(공구 공방의 주식과 채권, 시설 130번): 공방은 `toolsmith`입니다. 새 세계에서 그 시설의 번호를 찾아
  바꾸고, 찾은 방법을 주석으로 남깁니다.
- S3(해외 판매 허가, `g19_0`): 허가 상품은 `solith_jewellery`입니다. 1시대에 시작 지점 근처에서 장신구가
  만들어지지 않으면 `hand_tools`를 쓰고, 보고서에 어느 쪽인지와 이유를 적습니다.
- 시나리오 문장 속 상품 키는 `{hand_tools}`처럼 중괄호로 표시합니다.
- 테스트: 모르는 키(`g6_0`)를 쓴 시나리오는 그 키를 밝히며 실패합니다. 골든 시나리오 테스트는 순이익이
  목표의 1.3배 이상이어야 합니다.

### 8번 작업: 웹 앱의 이름

- 21개 언어 파일에 상품 98개와 시설 81종의 이름 표를 둡니다.
  - 영어와 한국어는 설계서의 이름을 씁니다.
  - 다른 19개 언어는 영어에서 번역합니다.
  - 특산 원재료 10개는 소리대로 적습니다.
- 합성 이름 표(수식어, 카테고리 명사, 선별 상품명)는 없앱니다. 장소 이름 생성은 그대로 둡니다.
- `displayText`는 `{key}` 토큰만 바꿉니다.
- 상품 칩의 카테고리는 키 정규식이 아니라 엔진의 카테고리에서 가져옵니다.
- 테스트: 모든 언어에 모든 상품·시설 이름이 있음. `"Buy {bread} and bread"`는 `"Buy Bread and bread"`가
  됩니다.

### 9번 작업: 브랜치 전체 확인

- 엔진 검사, `fes-golden check`, 웹 검사, 벤치를 모두 돌립니다.
- 옛 키(`g*_*`, `iron_tools`, `wheat`), `fes-parity`, "C# reference"가 남았는지 찾습니다. 남은 것은 보고서에
  이유를 적습니다.
- 보고서: 벤치 수치, 작업별로 다시 기록한 기준 데이터, 3b단계로 넘길 것.

## 이 계획에 없는 것 (3b단계와 뒤의 설계서)

- 플레이 중 시대 변경, 업그레이드에 따른 레시피 변경, 연구.
- 상품별 가계 수요와 산업 수요 분리(구조 설계서 6.9절 4번).
- 집단의 병렬 공장 설립, DEC-065 다시 켜기.
- 상품을 쓰는 두 갈래 업그레이드.
- 상품 아이콘(에셋 세션이 목록 설계서를 보고 작업).
