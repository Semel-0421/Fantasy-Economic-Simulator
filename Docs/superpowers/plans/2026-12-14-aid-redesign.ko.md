# 보조재 재설계 구현 계획

영문 원본: `2026-12-14-aid-redesign.md`. 빌더는 영문 원본을 따르고, 이 문서는 검토용이에요.

**목표:** 레시피마다 보조재를 많아야 하나로 줄이고, 필수재의 보조재는 등급을 올리고 나머지는 물량을 늘리게 하며, 누가 사는지를 소유자 성향과 국가 정책 둘이 정하게 해요.

**구조:** 작업 둘, 커밋도 둘이에요. 작업 1은 사양의 1·2단계(데이터 변경, 불러오기 검사, 불러올 때 정하는 보조재 방식, 산출 계획의 등급 상승 몫, 생산 작업의 손익 판단)이고, 작업 2는 3단계(소유 집단의 성향 열, 생산 보조금 옆의 보조재 정책 둘)예요. 작업 안에서는 부분별로 테스트부터 만들고, 부분이 모두 통과하면 한 번 커밋해요.

**사양:** `Docs/superpowers/specs/2026-12-14-aid-redesign-design.md` (한국어본이 옆에 있어요).

## 공통 제약

- **Plan 4 옆에서의 순서(사용자, 2026-12-14).** Plan 4는 갈래별 묶음으로 진행해요(`Docs/superpowers/plans/2026-12-14-plan4-execution.md`, 작성 시점에는 `claude/dreamy-spence-344580`의 `b23ad1d`; 1·5·6절). 이 계획은 그 옆의 별도 갈래예요.
  - **작업 1**은 `codex/plan3-impl`의 Plan 3 14단계 승인 커밋(A1 묶음의 기준)에서 `claude/aid-redesign` 브랜치로 시작해요. B2 묶음이 시작하기 전에 커밋과 검증이 끝나야 해요. B2와 B3이 생산 작업의 같은 단계와 같은 레시피 파일을 고치기 때문이에요. B 갈래 통합자가 B2의 첫 단계(`metals_report` 기준 기록) 전에 작업 1의 커밋을 병합해서, 그 기준에 새 보조재가 들어가게 해요. 작업 1이 준비됐을 때 B2가 이미 시작됐으면 멈추고 계획자에게 물어요.
  - **작업 2**는 M2 지점의 커밋에서 시작해 C 갈래 옆에서 만들어요. A2 묶음이 고치는 `agents/groups.rs`·`agents/subsidies.rs`를 고치고, C1 묶음이 고치는 국고 여유분을 읽어요. 4c 통합자가 M3 전에 병합해요.
  - 기준 커밋이 생기기 전에는 어느 작업도 시작하지 않아요.
- **공용 파일.** 두 `config.csv`, 설정 필드·기본값 파일, `tests/serde_roundtrip.rs`, `tests/build.rs`(세계 해시와 키 목록)는 Plan 4 통합자의 파일이에요(실행 파일 6절). 이 계획의 키와 열은 따로 떨어진 줄로 더하고, 바꾼 바이트 고정 기댓값을 커밋 본문에 모두 적어요. 통합자가 병합된 트리에서 다시 만들어요.
- **이름.** 아래의 파일·함수 이름은 `codex/plan3-impl`의 `aa11298`에서 읽었어요. 이름이 없어졌거나 바뀌었으면 후속 이름을 찾아 커밋 본문에 적고, 그 동작 자체가 없어졌으면 멈추고 계획자에게 물어요.
- 작업 1 다음에 작업 2예요. 지시가 있으면 작업 1 뒤에서 멈춰요. 작업 안에서는 부분 순서대로 만들고 부분 사이에 커밋하지 않아요.
- 결정성: 세계 시드로 키를 잡은 `DetRandom`만 써요.
- 골든 해시는 바뀌고, 일치는 관문이 아니에요. 다시 기록하는 것은 작업마다가 아니라 Plan 4의 M2·M3 지점에서예요. 그때까지 통과할 수 없는 테스트는 커밋 본문에 적어요.
- 옛 저장은 불러와져야 해요(모든 집단 관습형, 보조재 정책 없음).
- 커밋 전 관문(`engine/`에서): `cargo fmt --check`, Plan 4 실행 파일 1절의 묶음 관문에 `cargo test -p fes-data`, 생산 작업의 단위 테스트, 이 작업이 고친 테스트 파일을 더해요. 전체 테스트는 85분 넘게 걸려서 지점 관문에 맡겨요.
- 경로를 지정해 커밋하고, `Packages/`와 `ProjectSettings/`는 커밋하지 않고, 푸시하지 않아요.
- 임시값은 사양에 적힌 그대로 넣고 조정하지 않아요.
- 이 계획의 역할(사용자, 2026-12-14): Codex 한도가 부족해서 Claude가 만들고, Codex가 작업마다 커밋을 Orca로 검증한 뒤에 다음 작업을 시작해요. 검증자에게는 빌더의 요약이 아니라 사양, 이 계획, 커밋을 줘요. Copilot의 푸시 전 점검은 계정 정책으로 막혀 있어서, 이 계획에 한해 Codex의 검증이 그 자리를 대신해요.

## 검토 초점 (테스트가 놓치기 쉬운 경우)

1. 보조재 줄이 없는 레시피(작업 1 뒤 통만 쓰던 3개)에 의무 정책이 걸림: 아무것도 사지 않고 오류도 없어요. (작업 2 부분 다)
2. 위 등급을 팔 시장이 없는 품질형 레시피: 아무것도 올라가지 않고, 손익 판단의 이득이 0이라 사지 않아요. (작업 1 부분 마)
3. 투입 살 돈은 있고 보조재 살 돈은 없는 시설: 보조재 없이 가동하고 값을 올려 부르지 않아요. (작업 1 부분 마)
4. 그 주의 보조금 한도가 도중에 바닥남: 뒤의 시설은 제값을 내고, 손익 판단도 제값으로 해요. (작업 2 부분 다)
5. 작업 2 이전에 쓴 저장: 관습형 집단, 정책 없음으로 불러오고 1년이 돌아요. (작업 2 부분 가)
   주식시장 묶음부터 옛 저장은 통째로 거부돼요. 테스트는 두 옛 구역을 따로 읽고 거부를 확인해요.

---

## 작업 1: 데이터, 보조재 방식, 손익 판단 (사양 1·2단계)

### 부분 가: 레시피마다 보조재 하나

- **파일:** 두 `recipes.csv`, `engine/fes-data/src/database.rs`, 테스트 `engine/fes-data/tests/database.rs`
- **테스트:**
  - 보조재가 둘인 레시피는 `has more than one aid`와 레시피 이름이 든 오류로 거부돼요.
  - 두 데이터 모두: 모든 레시피의 보조재가 1개 이하, 보조재가 있는 레시피는 정확히 232개, `mill_gear`가 60개·`hand_tools`가 21개 레시피의 보조재, `grain`·`produce`·`barrels`가 보조재인 레시피는 없음, `grain_farm_e1`의 투입에 `grain` 15, `pickler_e2`의 투입에 `barrels`.
- **데이터 편집:** 보조재로 적힌 `grain`, `produce`, `barrels` 줄의 역할을 `in`으로 바꿔요. `mill_gear` 보조재가 함께 있는 레시피의 `hand_tools` 보조재 줄을 지워요. 수량은 그대로예요. 머리 주석의 역할 설명을 고쳐요.
- **불러오기 검사:** `aid` 줄이 둘 이상이면 `recipes.csv: recipe '<key>' has more than one aid.`

### 부분 나: 시설이 자기 씨앗을 먼저 챙김

- **파일:** `production/job/output.rs`, `agents/input_store.rs`(`at_start`), 테스트 `engine/fes-sim/tests/input_store.rs`
- **테스트:**
  - 곡물 농장 하나, 시장의 곡물 재고 0, 씨앗 칸에 한 주치. 52주 동안 매주 생산하고, 매주 곡물이 시장에 나가기 전에 씨앗 칸이 상한까지 차요.
  - 새 세계에서 자기 첫 산출과 같은 기본 재화를 투입으로 쓰는 칸은 상한까지 찬 채로 시작해요.
- **구현:** 산출을 계획할 때, 같은 기본 재화의 `in` 줄이 있으면 보관·위탁 전에 그 칸을 상한까지 채워요(원가를 기준가로, 낮은 등급부터).

### 부분 다: 보조재 방식과 설정값

- **파일:** `fes-data`의 `defs.rs`, `database.rs`, `config/` 네 파일, 두 `config.csv`, 테스트 `database.rs`·`config.rs`
- **만드는 것:** `pub enum AidKind { None, Quantity, Quality }`, `RecipeDef.aid_kind`; 설정 `facility.aided_grade_up_permille` 기본 200, 0~1000.
- **테스트:** `bakery_e2`(첫 산출 `bread`, 필수재)는 `Quality`, `goldsmith_e2`(사치재)는 `Quantity`, `grain_farm_e1`(분류 없음)은 `Quantity`, 보조재가 없는 `bakery_e1`은 `None`. 설정값 1001은 거부되고 기본값은 200.

### 부분 라: 품질형 보조재가 일부를 한 등급 위로

- **파일:** `production/lines.rs`(`add_upgrade`, `Lines`), `production/job.rs`, `production/job/output.rs`(`plan_output`), `production/mod.rs`, 테스트 `production/job/tests.rs`
- **만드는 것:** 줄마다 `Lines.aid_kind`(0 없음, 1 생산량형, 2 품질형)와 `Lines.specialty`. 품질형 레시피의 산출 줄은 특산지가 아니어도 위 등급 목적지(`up_good` 등)를 채워요. `JobParams.aided_grade_up_raw`.
- **테스트** (집계 거점, 중급 줄 100단위 기준):
  - 품질형, 보조재 사용: 중급 80, 상급 20.
  - 품질형, 미사용: 중급 100 (70% 규칙이 적용되지 않음).
  - 특산지(200‰) + 보조재: 중급 60, 상급 40.
  - 최상급 줄: 100 그대로.
  - 생산량형, 미사용: 70 (지금 동작 유지).
  - 상세 거점, 특산지 아님, 품질형 사용: 20주 모두 중급 80, 상급 20 (추첨 없이 몫으로).
- **구현:** 70% 규칙은 생산량형에만. 보조재 몫은 `수량 × aided_grade_up`이고 상세 거점에서도 몫이에요. 특산지 몫은 지금 규칙 그대로 같은 수량에서 따로 계산하고, 둘의 합은 수량을 넘지 않아요.

### 부분 마: 구매와 호가에 쓰는 손익 판단 하나

- **파일:** `production/job.rs`(`try_aids`, `aids_are_worth_it`, `run_facility`), 테스트 `production/job/tests.rs`, GDD 세 문서
- **만드는 것:** `fn aid_pays(&self, f, output, cost) -> bool`이 `aids_are_worth_it`를 대신해요.
  - 생산량형의 이득: `(1 − 0.7) ×` 산출 줄들의 값(파는 칸의 매입가 기준).
  - 품질형의 이득: 위 등급 목적지가 있는 줄마다 `수량 × 몫 × (위 등급 매입가 − 그 줄의 매입가)`.
  - `이득 > 비용`이고 현금이 투입과 비용을 감당하면 참.
- **테스트:**
  - 산출 값 400, 보조재 168(이득 120): 사지 않고, 재고를 건드리지 않고, 호가도 안 냄.
  - 같은 조건에 보조재 100: 삼.
  - 품질형: 중급 100개 매입가 10, 상급 18, 몫 200‰(이득 160): 비용 150이면 사고 170이면 안 삼.
  - 검토 초점 2, 3.
  - 플레이어 시설은 손해인 보조재도 삼(선택 화면이 생길 때까지 지금 규칙).

### 작업 1 마무리

- 관문 실행, `full_run` 테스트 실행.
- DEC-149(DEC-145~148은 Plan 4에 예약됨) `One aid per recipe, aid kinds and the profit test`를 더하고, DEC-081의 초안 줄을 그쪽으로 가리키게 고쳐요. `CHANGELOG.md`와 `02_Data_Formats.md`도 고쳐요.
- **커밋 한 번:** `Production: one aid per recipe, quality and quantity aids, bought when they pay`

---

## 작업 2: 소유자 성향과 국가 정책 (사양 3단계)

### 부분 가: 소유 집단마다 성향

- **파일:** `agents/groups.rs`, 설정, 테스트 `agents_society.rs`·`old_save.rs`·`config.rs`
- **만드는 것:** `HABIT_CALCULATING = 0`, `HABIT_CUSTOMARY = 1`, `HABIT_FRUGAL = 2`; `GroupTable.aid_habit`(저장 버전 +1, 옛 버전은 모두 관습형); 설정 세 개(500, 300, 200, 합이 1000이 아니면 거부); `draw_habit(seed, group, config)`.
- **테스트:** 민간 사업체 1,000개에서 비중이 설정값과 30‰ 안, 같은 시드는 같은 성향, 국영·플레이어 집단은 관습형, 옛 저장은 관습형으로 불러와 52주가 돎(검토 초점 5), 합 999는 거부.

### 부분 나: 성향이 구매를 정함

- **파일:** `production/job.rs`, `production/mod.rs`, 테스트 `production/job/tests.rs`
- **만드는 것:** 작업 입력에 시설별 `aid_habit`. 소유 집단이 없으면 계산형, 플레이어는 관습형.
- **테스트:** 같은 시장에서 절약형은 이득이어도 사지도 호가하지도 않고, 관습형은 손해여도 사고, 계산형은 `aid_pays`를 따라요.

### 부분 다: 보조재 의무와 보조재 보조금

- **파일:** `agents/development.rs`, `production/mod.rs`, `production/job.rs`, 설정, 테스트 `production/job/tests.rs`·`save_load_run.rs`
- **만드는 것:** `AID_MANDATE = 0`, `AID_SUBSIDY = 1`; `AidPolicy { kind, nation, good, end_year }`와 `DevelopmentState.aid_policies`(버전을 올려 `projects` 뒤에 저장); 나라·기본 재화별 `aid_runs`, `aid_aided`(지난주 가동 수와 보조재 사용 수, 저장함); 설정 `aid.subsidy_share_permille` 500, `aid.policy_years` 3.
- **테스트:**
  - 의무 아래 절약형이 삼. 보조재 없는 레시피에 의무가 걸려도 아무 일 없음(검토 초점 1).
  - 이득 120, 보조재 168, 보조금 500‰: 계산형이 사고, 84를 내고, 국가가 84를 내며, 국가 지급이 `ProductSubsidy` 옆의 별도 분류로 기록됨.
  - `subsidy_left`가 0이면 같은 소유자가 사지 않음(검토 초점 4).
  - 정책이 저장과 불러오기를 거쳐 그대로임.
  - 시설 셋이 가동하고 둘이 보조재를 씀: `aid_runs` 3, `aid_aided` 2.

### 부분 라: 국가가 보조재 정책을 내는 때

- **파일:** `agents/subsidies.rs`(연간 검토), 테스트 `systems_finance_b.rs`, GDD 세 문서
- **만드는 것:** 사건 `AidPolicyEnacted { kind, nation, good, turn }`; 설정 `aid.mandate_price_permille` 1200.
- **테스트:**
  - 수도 시장의 중급 가격이 기준가의 1.3배인 필수재: 의무 하나, 끝나는 해는 올해 + 3, 사건 하나.
  - 1.1배면 없음.
  - 비싼 필수재가 둘이면 더 비싼 쪽 하나만(같으면 번호가 낮은 쪽).
  - 준비금 목표를 넘는 돈이 있고 그해 생산 보조금을 안 냈으면, 가동 중인 필수재 가운데 보급률이 가장 낮은 것에 보조금. 돈이 없거나 생산 보조금을 냈으면 없음.
  - 기한이 지난 정책은 지워짐. 같은 종류의 정책이 살아 있는 재화는 건너뜀.
  - (사용자 2026-12-22) 후보는 지난주에 그 나라에서 보조재 줄이 있는 레시피로 첫 산출을 만든 시설이 있는 필수재뿐(`aid_runs` 옆에 세는 `aid_lined > 0`), 의무와 보조금 모두. 보급률은 그대로. 테스트: 보조재 없는 필수재는 보급률 0이어도 보조재 있는 쪽에 지고, 보조재 있는 필수재가 없으면 보조금 없음; 가장 비싼 것이 보조재가 없으면 기준을 넘는 다음 것에 의무, 보조재 없는 것만 비싸면 없음; 1시대 `data/free`에서 검토가 낸 모든 정책은 보조재 레시피가 있는 재화.

### 작업 2 마무리

- 관문 실행, `full_run` 테스트 실행.
- 결정 DEC-150 `Owner habits and state aid policy`에 임시값을 모두 적고, `CHANGELOG.md`와 `02_Data_Formats.md`를 고쳐요.
- **커밋 한 번:** `State: owner habits, aid mandates and aid subsidies`

---

## 계획자 확인 (빌더 작업 아님)

- 작업 1 뒤: 새 데이터로 `fes-forecast check`를 돌려 `pickler_e2`와 `porridge_kitchen_e2`의 임금 여력(F6) 전후를 보고해요.
- 작업 2와 Plan 3 뒤: 수식 점검 B부가 `aided_share`, `profit_aided`, `profit_unaided`를 재고, 임시값은 그 결과로 맞춰요.
