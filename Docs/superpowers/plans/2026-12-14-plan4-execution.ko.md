# 플랜 4 실행: 관문, 패키지, 갈래

상태: 2026-12-14 사용자 결정("게이트를 줄이고, 쓸데없는 테스트를 잘라내고, 코딩할 때 연결되는 곳은 통합한다"). 2026-12-16 수정(사용자): U 갈래의 화면은 스팀 UI 계획의 UI-M4 단계로 옮긴다. 엔진 뷰와 연결은 여기에 남는다. 2026-12-19 수정: 코드 위치, 관문, 기준 커밋을 cc94211에서, V44 2차 묶음은 최종 커밋 f64c56f에서 다시 확인했다(9절). 2026-12-20 수정(사용자): 계절 1단계는 M2에서 출발해 C 갈래 옆에서 만든다(10절). Codex 한도가 복구되어 담당을 다시 정했다(11절). 영문 원본: `2026-12-14-plan4-execution.md`.

이 파일은 플랜 4의 계획 다섯 개를 어떻게 만드는지 정한다. 작업 순서, 작업을 묶은 패키지, 관문, 장기 테스트가 여기에 있다. 이 폴더의 계획(`2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4m-precious-metals.md`, `-4c-credibility.md`, `-ui.md`)이 다르게 말하면 이 파일을 따른다. 각 작업의 규칙, 인터페이스, 테스트 사례, 완료 기준은 3절이 이름을 든 것 말고는 그대로다. 플랜 4에 한해 1절이 에이전트 규칙 13과 16의 "엔진 변경마다"를 대신한다. 다른 에이전트 규칙은 모두 그대로다.

## 1. 관문

전체 테스트를 한 번 돌리는 데 플랜 3의 한 고정 트리에서는 85분, 다른 트리에서는 2시간 47분이 걸렸다(`.superpowers/sdd/plan3/`의 작업 보고서). 2026-12-19 테스트 개편 뒤 기본 프로필은 약 20분이다(`Docs/superpowers/testing.md`). 작업마다 돌리지 않는다.

**패키지 관문** (패키지를 커밋하기 전), `engine/`에서 실행한다.

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`. 진단이 없어야 한다(cc94211에는 하나도 없다. 크기와 중첩 한도는 이제 Clippy 린트다).
- `cargo nextest run --workspace --all-features -E '(binary_id(=fes-sim::integration) & test(/^(private_banks\w*|share_capital\w*|unpriced_inventory\w*|coinage\w*|metals\w*|credibility\w*|coin_conservation|serde_roundtrip|build|start_money|systems_banks|systems_credit|systems_securities|systems_finance_c|bank_commands|money_commands|player_commands|player_commands_b|preview_equals_applied|input_store|web_fixtures|agents_society|world_module|world_state|old_save|save_load_run|replay|deferred_settlement|immediate_trade|purchase_cancel|trade_receipts|trade_board)::/)) | test(/identity_tests/) | test(/receipts::/)'`. 여기에 그 패키지가 바꾼 테스트 모듈과 보고서에 바이트 고정으로 적은 테스트 모듈을 더한다.

거래나 운송 경로에서 화폐 보존을 단언하는 그 밖의 테스트(`consignment`, `supply_dispatch`, `requests_*`, `scenario_*`, `prehistory`, `living_start` 등)는 마일스톤 관문에 맡긴다.

작업 단계의 "관문을 돌린다"는 이 관문을 뜻한다. 작업 단계의 "벤치"는 사용자가 요청할 때만 돌린다(에이전트 규칙 16. 상시 벤치는 없다). 4절의 **벤치** 표시는 매 턴에 일을 더하는 패키지, 곧 사용자에게 측정할지 물어볼 만한 패키지를 가리킨다.

**마일스톤 관문** (5절의 각 마일스톤에서), 고정한 트리 하나에서 실행한다.

- 패키지 관문
- `cargo nextest run --workspace --all-features` 한 번. `Docs/superpowers/testing.md`의 목록 밖의 실패가 없어야 한다.
- 2절의 장기 테스트(`--profile long --run-ignored only`에 그 모듈을 고르는 필터를 붙인다)
- 벤치(사용자가 요청할 때만)
- 푸시 전: 기준 기록 재기록(`fes-golden record`, 파일과 이유를 모두 적는다), 에이전트 규칙 13의 명령, Antigravity의 푸시 전 검토, 사용자의 승인

사용자 PC에서는 먼저 물어본 뒤 푸시 전 검사만 돌린다. 마일스톤의 전체 테스트와 장기 테스트는 푸시한 코드로 클라우드 세션에서 돌린다(사용자, 2026-12-19). 패키지 자체의 30년 실행(A6: 4a 작업 12의 1, 2단계)은 빌더의 클라우드 세션에서, 빌더가 푸시한 자기 브랜치로 돌린다. 사용자 PC에서 빌드한 패키지는 거기서 긴 파일의 짧은 형태를 통과시키고, 30년 실행은 마일스톤의 클라우드 실행을 기다린다.

**오래 걸리는 통합 테스트는 합류 뒤로 미룬다** **[사용자 12-20]**. 패키지 B4부터는 어떤 패키지도 오래 걸리는 통합 테스트를 돌리지 않는다. 패키지 관문에서도, 최종 확인으로도, 시간을 재려고도 돌리지 않는다. 위 문단과 2절이 말한 패키지별 장기 실행은 이 규칙으로 바뀐다. 오래 걸리는 테스트란 `integration` 바이너리의 테스트 가운데 (가) `[profile.long]`에 올라 있거나, (나) `engine/.config/nextest.toml`에 자기만의 시간 제한이 따로 있거나, (다) 혼자 돌려도 10분 넘게 걸리는 것이다(느린 `coinage` 테스트: 제한 1,200초에 약 1,100초). 이 테스트들은 합류(M2, M3) 때 클라우드에서 세 번 돌린다. A 갈래 끝, B 갈래 끝, 합친 트리 순서다. 실패가 어느 갈래에서 왔는지 가리기 위해서다.

미루는 것은 이 테스트뿐이다. 패키지마다 그대로 돌리는 것: `cargo fmt --check`, Clippy, 크레이트 안의 단위 테스트, 패키지 관문의 필터에서 오래 걸리는 테스트를 뺀 나머지, 그 패키지가 더하거나 바꾼 테스트, 웹 관문. 오래 걸리는 통합 테스트를 새로 더하는 패키지는 변경 전에 실패하는 것을 한 번 보이고 `[profile.long]`에 올린 뒤, 통과 실행은 합류에 맡긴다. **로컬 테스트** **[사용자 12-20]**: 혼자 돌려 10분 이하인 테스트는 묻지 않고 사용자 PC에서 돌려도 된다(그런 테스트에는 위의 "물어본 뒤"를 대신한다). 혼자 10분을 넘는 통합 테스트는 합류를 기다린다. 10년·30년 실행은 당분간 돌리지 않는다. 시뮬레이션 규칙은 그대로다.

같은 커밋과 트리에서 기록한 결과는 다시 돌리지 않고 재사용한다(에이전트 규칙 4절). 기준 커밋에서 마지막으로 돌린 전체 결과가 4a의 기준선 실패 목록이다. 작업 0은 전체 테스트를 다시 돌리지 않는다.

**웹 관문.** `web/`를 바꾸는 패키지(A2, A6, B4, C4. 스키마, 타입, 견본; B3. 변성 공방의 이름과 매니페스트 항목)마다 커밋 전에 `web/`에서 `npm run lint`; `npm run typecheck`; `npm test`를 돌린다. M2와 M3에서는 `npm run deadcode`; `npm run dup`도 돌린다. 웹 빌드와 브라우저 테스트는 중단했다(`Docs/superpowers/delivery.md`).

## 2. 장기 테스트

장기 테스트 파일은 네 개가 아니라 두 개다. 둘 다 `integration` 바이너리의 모듈이다. `tests/main.rs`에 `mod` 줄을 넣고, 테스트에 `#[ignore = "long gate: …"]`를 붙이고, nextest 설정의 `[profile.long]` 목록에 올린다. 파일마다 시드(1, 2, 3)별 테스트 하나씩, 30년을 돌리며, 그 갈래가 그때까지 만든 불변식을 모두 단언한다. 불변식을 더하는 패키지는 그 단언을 파일에 더하고 그 파일을 한 번 돌린다. 패키지 B4부터는 이 파일을 패키지마다 돌리지 않고 합류 때 돌린다(1절, 사용자 12-20).

| 파일 | 갈래 | 단언 |
|---|---|---|
| `tests/private_banks_long.rs` | A | 매 턴 `assert_full_reserve`, `assert_conserved` |
| `tests/money_long.rs` | B, 그다음 C | 매 턴 `assert_conserved`, `assert_ledger_matches_supply`, `assert_on_or_under_path`, `assert_hoard_identity`. 매 새해 `assert_metal_identity`, `assert_physical_balance`, `assert_supply_accounts`. 0 아래인 보물 재고가 없다. 사라진 시설의 채굴권 행이 없다. 패키지 C2 전까지 `offered == 0`이고 `sold == 0`이다. |

패키지 C2부터 `money_long.rs`는 설정이 둘이다. 출시 설정에서는 경로 한도를 표준 주화의 주조마다 단언한다. 건전 설정(`emergency.chance_permille` 0, `coinage.debase_deficit_years`를 실행 연수보다 크게)에서는 `assert_on_or_under_path`를 매 턴 유지한다.

## 3. 빼거나 옮긴 것

1. **작업 안의 30년 테스트 일곱 개**는 장기 테스트 파일의 단언이 되고, 따로 테스트로 쓰지 않는다. 4a 작업 7 `bank_never_owes_more_than_the_coins_received`, 4b 작업 1 `supply_never_passes_the_path`와 `metal_identity_holds_every_year`, 4b 작업 2 `ledger_equals_supply_every_turn`, 4m 작업 3 `metal_identity_holds_with_purchases`와 `supply_stays_on_or_under_the_path_with_mines`, 4m 작업 3A `nothing_is_offered_in_this_plan`.
2. **`coinage_long.rs`, `metals_long.rs`, `credibility_long.rs`**는 만들지 않는다. 그 단언은 `money_long.rs`에 있다. 4m 작업 7 1단계의 각본 사례 둘은 `tests/metals_purchases.rs`와 `tests/metals_treasure.rs`로 옮긴다.
3. **4b 작업 5의 2~5단계**(측정 보고서, 사용자 관문, 기준 기록, 문서)는 패키지 B4에서 4b와 4m을 합쳐 한 번 한다. 4b만으로는 약 1년 반 뒤에 경로를 벗어나고 조정할 값이 없다(4b 작업 5 3단계).
4. **기준선.** 어떤 작업 0도 전체 테스트를 돌리지 않는다. 보고서 예제는 그 패키지의 다른 코드를 쓰기 전에 지금 있는 상태만으로 쓰고 한 번 돌린다. `coinage_report`는 B1의 첫 단계(A1의 트리), `metals_report`는 B2의 첫 단계다(B1의 트리. 그 계획이 나중에 더하는 열은 0이나 "없음"으로 찍는다). B4는 이 둘과 A1의 `finance_report`에 견주어 비교한다. A6의 수치는 갖고 있지 않다. 4c의 작업 0은 아무것도 돌리지 않는다. 마일스톤 M2가 병합한 트리에서 보고서 예제 셋을 한 번 돌리고, 그것이 4c의 기준선이다. 각 작업 0의 접합부 확인은 그대로 한다.
5. **기준 기록**은 각 계획의 끝이 아니라 마일스톤 M2와 M3에서만 다시 기록한다.
6. **UI 계획의 연결 작업.** TypeScript 스키마(`web/src/sim/types.ts`)와 `web_fixtures.rs`가 쓰는 견본은 그 뷰를 만드는 엔진 패키지(A6, B4, C4)에서 한다. 4m 작업 6이 이미 그렇게 한다. UI 작업 1은 없어지고, UI 작업 6과 7의 웹 부분은 7번과 함께 옮긴다.
7. **화면** **[사용자 12-16]**. UI 작업 2~5, 8과 작업 6, 7의 웹 부분(패키지 U1~U4)은 여기가 아니라 `2026-12-15-ui-masterplan.md`의 UI-M4 단계에서 만든다. 플랜 4가 끝나면 명령은 동작하고 웹이 뷰를 읽을 수 있지만, 그 화면은 아직 없다.

그 밖에는 아무것도 빼지 않는다. 집중 테스트는 코드를 쓰기 전에 먼저 실패해야 한다(에이전트 규칙 15).

## 4. 패키지

패키지 하나는 커밋 하나, 보고서 하나(`.superpowers/sdd/plan4<x>/package-<id>-report.md`), 패키지 관문 한 번이다. 묶인 작업은 적힌 순서로 함께 만든다. 각 작업의 첫 단계는 여전히 실패하는 테스트다. 패키지는 일부러 크게 잡았다. 구현자는 그 안에서 작업용 커밋을 만들어도 되지만, 관문, 보고서, 검토는 패키지마다 한 번이다.

**A 갈래: 플랜 4a**

| 패키지 | 작업 | 묶는 이유 |
|---|---|---|
| A1 **벤치** | 작업 0, 1 | 기준 커밋과 지갑 분리. 작업 0의 3·5단계는 `claude/plan4-prep`에 있다. B 갈래가 이 커밋에서 갈라진다. |
| A2 **벤치** | 작업 2, 3, 그다음 6절의 뼈대 | 은행과 그 대출 재원. `PrivateBanks` 하나를 쓰고 `LenderId`를 처음부터 쓴다. |
| A3 | 작업 4(어음, 가격 보전), 작업 5, 6 | 셋 다 `credit/secured.rs`와 `credit_system.rs`를 바꾼다. |
| A4 **벤치** | 작업 4(신용 거래), 작업 7, 8, 9 | 모두 `bond_desk.rs`, `asset_markets.rs`, `asset_prices.rs`를 바꾼다. |
| A5 | 작업 10, 10A | `share_capital.rs` 하나를 함께 쓴다. |
| A6 | 작업 11, `privateBanks` 연결(UI 작업 1), 작업 12의 1, 1a, 2, 3, 5단계 | 뷰, 보고서 예제, 측정이 같은 수치를 읽는다. 작업 12의 4·6·7단계는 마일스톤 M2다. |

A2 뒤에 A3과 A4는 구현자 둘이 동시에 만들 수 있다. 그때 테스트 둘은 A5 전에 두 패키지를 합친 뒤로 미룬다. 작업 4의 `margin_draw_never_uses_term_money`는 작업 7이 필요하고, 작업 8의 `customer_accounts_are_never_invested`는 고객 계정 넷(금고, 정기, 펀드, 보증 준비금)에 모두 코인이 있는 상태로 돌려야 해서 작업 6, 7, 9가 필요하다. 둘로 나뉜 작업 4에서는 통합 담당이 `lender.rs`와 함께 `tests/private_banks_products.rs`, `credit_system.rs`, `finance_system.rs`도 맡는다. 작업 10A는 A4와 나란히 만들지 않고 그 뒤에 만든다. 둘 다 `list_shares`, 자사주 매입, 상장의 자금 조달 경로, 배당 반복문을 바꾼다.

**B 갈래: 플랜 4b와 4m**. 브랜치 하나에서, A1에서 갈라진다.

| 패키지 | 작업 | 묶는 이유 |
|---|---|---|
| B1 **벤치** | 4b 작업 0, 1, 2, 3 | `coinage.rs`와 `coinage_system.rs`를 한 번에 쓴다. `mint_rate_multiplier`는 읽기를 멈추는 그 커밋에서 없앤다. 순수 함수는 `claude/plan4-prep`에 있다. |
| B2 **벤치** | 4m 작업 0, 1, 3, 3A | 보조재 작업 1을 병합한 뒤 시작한다(8절). 광산에서 지금(地金)까지. 모두 생산 작업, `metal_purchases.rs`, `coinage.rs`, 매도 제안을 바꾼다. 순수 함수는 `claude/plan4-prep`에 있다. |
| B3 **벤치** | 4m 작업 4, 2, 5 | **[기획자 12-20]** B2를 합친 커밋에서 시작한다. 그 커밋에는 4m 작업 3A의 비축 금속 쪽(`Coinage` 카운터 `offered`, `sold`, `sale_proceeds`, 비축 금속 로트를 내놓고 거두는 일, `quote_open_where`로 하는 조폐국의 입찰)과 규칙 G5a가 있다. 보물, 그리고 이 계획의 데이터 행 전부(`treasure` 태그와 세공 레시피, 광맥, 변성 공방). 작업 2의 행은 12-14에 승인되었다(U4m-2). 패키지 관문은 `cargo nextest run -p fes-data`도 돌리며, 알려진 목록 밖의 실패가 없어야 한다. 벤치는 사용자에게 물어 사용자가 그러라고 할 때만 돌린다. 그러면 에이전트 규칙 16에 따라 B2를 합친 커밋과 B3의 커밋에서 같은 기계로 돌린다. |
| B4 | 4b 작업 4, 4b 작업 5의 5단계, 4m 작업 6, 4m 작업 7의 2·3·5단계, `coinage` 연결(UI 작업 6의 엔진 부분) | `views.rs`, 통계, 보고서 예제 둘을 한 번에 바꾼다. 두 계획의 측정 한 번, 사용자 관문 한 번. |

**C 갈래: 플랜 4c**. 마일스톤 M2에서 시작한다.

| 패키지 | 작업 | 묶는 이유 |
|---|---|---|
| C1 | 작업 0, 1, 1A, 2 | 모두 `credibility_math.rs`, `coinage.rs`, `coinage_system.rs`, 환율을 쓴다. 순수 함수는 `claude/plan4-prep`에 있다. 작업 1A(4c 스펙 5.1b, 사용자 12-22)는 이미 만든 4a 코드도 바꾼다: `agents/banks.rs`, `private_banks/term.rs`, `agents/bank_npc.rs`. |
| C2 | 작업 2A, 3 | 비상사태가 국가를 악주로 몰아간다(D1a). 둘 다 `coinage_system.rs`의 연간 순서를 쓴다. |
| C3 **벤치** | 작업 4, 5 | 개주가 비축 주화를 옮긴다. 작업 4는 적힌 대로 나눌 수 있다. |
| C4 | 작업 6, `credibility` 연결(UI 작업 7의 엔진 부분), 작업 7의 2·3·5단계 | A6과 같다. 작업 7의 4·6·7단계는 마일스톤 M3이다. |

**U 갈래: UI-M4로 옮김** **[사용자 12-16]**

화면이 무엇을 보여 주고 무엇을 테스트해야 하는지는 계속 `2026-12-13-finance-ui.md`가 정한다. 만드는 방식(Svelte 창구, 하나뿐인 주문 경로, 초점과 키보드 규칙)은 스팀 UI 계획이 정하고, UI-M4의 기획자 지시서가 4a와 4c의 명령을 하나씩 창구에 맞춘다. 화면마다 시작할 수 있는 때는 다음과 같다.

| 화면 | UI 계획의 작업 | 뷰를 내는 엔진 패키지 |
|---|---|---|
| 은행 창구, 예금, 대출, 펀드, 우편환, 주식, 지갑, 시장 | 작업 2~5 | A6(`privateBanks`) |
| 화폐 카드 | 작업 6의 웹 부분 | B4(`coinage`) |
| 주화 비축, 화폐 카드의 4c 부분 | 작업 7의 웹 부분, 작업 8 | C4(`credibility`) |

작업 46개 가운데 39개를 여기서 패키지 14개로 만든다. UI 작업 7개는 UI-M4로 옮긴다(그중 둘의 엔진 부분은 B4와 C4에 남는다).

## 5. 순서와 마일스톤

```
V44 2차 묶음 뒤에 사용자가 정하는 기준 커밋(9절)
  └ A1 ─┬─ A2 ─┬─ A3 ─┬─ A5 → A6 ─┐
        │      └─ A4 ─┘           ├─ M2 ─ C1 → C2 → C3 → C4 ─ M3
        └─ B1 → B2 → B3 → B4 ─────┘
```

- **M1** = A2 커밋. A 갈래에서 마일스톤 관문을 돌린다. 그다음 B 갈래가 이것을 병합해 받고(이력은 고쳐 쓰지 않는다), B 갈래의 통합 담당이 병합한 트리에서 패키지 관문을 돌린다.
- **M2** = A6과 B4 완료. B 갈래를 A 갈래에 병합하고, 마일스톤 관문, 보고서 예제 셋 한 번(4c의 기준선), 기준 기록, 4a·4b·4m에 대한 기획자의 검토, 사용자 승인 후 푸시. 플랜 4c의 기준이 이 커밋이다. 두 갈래가 서로를 기다리지 않도록 결정 번호를 지금 정해 둔다. 4a는 DEC-145, 4b는 DEC-146, 4m은 DEC-147, 4c는 DEC-148이다. DEC-149와 DEC-150은 보조재 재설계의 것이다(8절).
- **M3** = C4 완료, 보조재 작업 2 병합(8절). 마일스톤 관문, 기준 기록, 4c 검토, 푸시. 플랜 4가 끝난다.
- **계절 1단계**는 M2 커밋에서 출발해 C 갈래, 보조재 작업 2와 나란히 만든다(10절).

가장 긴 줄은 패키지 9개다(A1, A2, A3 또는 A4, A5, A6, C1~C4).

사용자 관문은 다음 패키지를 막지 않는다. 사용자가 측정을 읽는 동안 구현자는 계속 만들고, 승인된 [Draft] 값은 나중에 설정만 바꾸는 커밋으로 넣은 뒤 장기 테스트를 돌린다.

## 6. 공유 파일

한 파일 묶음은 한 번에 한 명만 쓴다(에이전트 규칙 8). 갈래와 동시에 만드는 패키지가 부딪히지 않게 다음을 지킨다.

- **뼈대(A2의 끝).** 커밋 하나가 다음을 선언한다. 모듈 `term`, `postal`, `guarantee`, `invest`, `fund`, `shares`, `resolution`, `share_capital`. 모듈마다 아무 일도 하지 않는 호출 가능한 함수를 두고 `PrivateBankSystem`이 주간 순서대로 부른다. 작업 5~10의 `PlayerCommand` 변형 전부와 양방향 변환. 각 변형은 상태를 바꾸지 않고 타입이 있는 오류로 거절하며, 명령 견본과 웹 명령 스키마도 함께 맞춘다. 4a 파일 맵의 설정 키 전부. `ShareIssuer`, `ShareChange`, `ShareCountChanged`. 필드 넷을 가진 `BankPolicy`. 작업 11의 모든 필드와 직렬화를 갖춘 `PrivateBanksView`, `BankHere`, `BankView`, `PlayerAtBank`. 손으로 쓴 웹 견본과 임시 뷰 스키마는 만들지 않는다. U1에만 필요했다. 저장되는 구간이나 나중 작업이 채울 테이블은 등록하지 않는다. 빈 구간도 월드의 바이트와 키 집합을 바꾼다(`tests/build.rs`). 엔진이 쓰는 견본과 뷰 스키마는 A6에 남긴다. 그 뒤 A3, A4, A5는 자기 파일만 채운다.
- **통합 담당의 파일.** `private_banks/system.rs`, `private_banks/lender.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `stats/account.rs`와 그 저장·검증, `views.rs`, `views/publications.rs`, 설정 필드와 기본값 파일, 두 `config.csv`, `web/src/sim/types.ts`. 동시에 만드는 구현자는 이 파일의 변경을 자기 갈래의 통합 담당에게 넘긴다.
- **A2부터 두 갈래가 함께 바꾸는 파일**(`codex/plan3-impl`에서 읽었고, 경로는 cc94211에서 다시 확인했다). 같은 함수나 목록을 건드리므로 한 번에 한 명이 맡고 다른 갈래는 변경을 넘긴다. `agents/seeding.rs`(`seed_money`: 은행을 세운 뒤 주화 설정을 한 번 한다), `agents/module.rs`(등록과 시스템 목록), `agents/mod.rs`, `commands/mod.rs`, `commands/player_command.rs`, `commands/trade.rs`(구매 경로), `event_record.rs`, `stats/journal.rs`(`TransferKind`), 설정 필드와 기본값 파일과 두 `config.csv`, `views.rs`, `views/publications.rs`, `web/src/sim/types.ts`, `tests/web_fixtures.rs`와 그것이 쓰는 견본, `tests/serde_roundtrip.rs`, `tests/common/mod.rs`. 같은 파일의 다른 함수라 평소대로 병합하는 것은 `agents/banks.rs`, `agents/bank_system.rs`, `agents/policy_system.rs`, `agents/ventures.rs`, `tests/systems_banks.rs`, `tests/start_money.rs`다. 앞 묶음은 M2까지 A 갈래의 통합 담당이 맡는다. GDD 문서는 각 갈래가 마지막 패키지에서 미리 정한 결정 번호로 쓰고(A6: 4a 작업 12의 5단계, B4: 4b 작업 5의 5단계), M2에서 합친다.
- **계정 태그.** B 갈래는 더하지 않는다. 플랜 3이 13(`CompanyTaxHold`)과 14(`RelocationCash`)를 썼으므로 4a는 15~20을, 4c는 C3에서 21과 22를 쓴다. 태그는 서로 같아야 하는 두 곳에 있다. `agents/intermediation/state.rs`의 `impl Wire for Account`와 `stats/save.rs`의 `wire_enum!(Account …)`이다. 집단 종류는 플랜 3이 7과 8을 썼으므로 두 은행 종류는 9와 10이다. V44는 더하지 않는다.
- **바이트 고정 테스트.** 계획에 적힌 대로, 패키지는 자기가 바꾸는 기대값(`tests/build.rs`의 월드 해시, `TURN0_KEYS`, `start.save` 바이트, 그리고 `tests/agents_society.rs`·`world_module.rs`의 구간 고정)을 자기 커밋에서 고치고 보고서에 적는다. 두 갈래를 병합할 때는 통합 담당이 병합한 트리에서 이 기대값을 다시 만든다. 손으로 병합하지 않는다. 기록된 기준 기록과 비교하는 테스트라서 재기록 전에는 통과할 수 없는 것은 패키지 보고서에 이름을 적고, 다음 마일스톤에서 다시 요구한다.

## 7. 이 파일을 쓸 때 확인하지 못한 것

- **사용자가 12-14에 정했다(Codex 검토, `.superpowers/sdd/plan4/codex-review-packages.md` 11번).** 4a 작업 9는 가계가 증권을 직접 사지 않게 하는데, 작업 10A는 유상증자와 소멸한 인수권의 주식을 `households_holder(nation)`에 줬다. 새 주식은 펀드가 인수한다. 명세 P3b와 작업 9, 10A 아래의 표시에 적었다. 펀드의 보유자 id, 무역 회사 주식 테이블, 두 펀드 사이의 순서는 기획자의 제안이다. I2a에 따른 매각과 공매도는 여전히 가계의 직접 보유 행에 더해진다.
- 이 파일은 Codex가 빌드나 테스트 없이, 13단계가 커밋되지 않은 `codex/plan3-impl`(aa11298)을 상대로 검토했다. 각 작업 0의 접합부 확인이 실제 기준 커밋에서 이를 다시 한다.
- 패키지 관문과 장기 테스트 파일이 얼마나 걸리는지.
- 구현자 수. A 갈래와 B 갈래를 동시에 돌리려면 사용량이 남은 구현자가 둘 필요하다. 11절에서 정했다.
- UI-M1(브랜치 `codex/ui-m1`)도 엔진을 바꾼다. 원래는 A1 전에 플랜 3의 14단계 위로 옮기기로 했다(2026-12-16). 2026-12-19에 확인하니, 그 엔진 클라이언트(`engine/fes-sim/src/client/`)는 기준이 될 어느 브랜치에도 없고 `backup/2026-12-16-ui-m1-p3`에만 있다. V44 네이티브 계획(2026-12-17, 3단계)은 기준 커밋이 정해진 뒤 필요한 부분만 옮긴다. 그래서 A1은 이를 기다리지 않는다. 옮길 때는 V44와 A1이 남긴 구매 코드에 맞춘다.
- 패키지 하나의 변경 크기. A2, B2, A4가 가장 크다. 하나를 통째로 검토할 수 없으면 기획자가 작업 단위로 다시 나눈다. 작업 자체는 바뀌지 않았다.

## 8. 플랜 4 옆의 보조재 재설계

`Docs/superpowers/plans/2026-12-14-aid-redesign.md`(브랜치 `claude/trusting-elgamal-48c4bc`, 이 글을 쓸 때 커밋 `acca145`)는 작업 둘, 작업당 커밋 하나인 별도 갈래다. 패키지 14개에 들지 않는다. 만드는 방법과 검증은 그 계획에 적혀 있다.

- **보조재 작업 1**(브랜치 `claude/aid-redesign`, 기준은 A1의 기준 커밋). B 갈래의 통합 담당이 B2의 첫 단계인 `metals_report` 기준 기록 전에 그 커밋을 병합한다. 그래야 기준 기록과 4m 작업 0의 접합부 확인을 새 보조재가 들어간 트리에서 읽는다. **B2는 그 병합 전에 시작하지 않는다.** B1은 기다리지 않는다. 둘이 함께 바꾸는 파일은 `agents/production/job.rs`, `agents/production/job/output.rs`, `agents/production/lines.rs`, 두 `recipes.csv`, `fes-data`의 레시피 불러오기(`database.rs`)다. 그 밖에 `agents/input_store.rs`, `agents/production/mod.rs`, `fes-data/src/defs.rs`, 설정도 바꾼다. 이 작업 뒤로 레시피는 보조재가 많아야 하나이며, 둘 이상이면 불러오지 못한다. B3에서 새로 넣는 레시피(세공사의 보물 레시피, `transmutation_e4`)는 보조재가 없거나 하나다. 4m의 `pin_production`과 보조재가 빠진 경우를 말하는 테스트는 작업 1의 보조재 종류를 기준으로 쓴다.
- **보조재 작업 2**(기준은 M2 커밋, C 갈래 옆에서 만든다). 4c의 통합 담당이 M3 전에 그 커밋을 병합한다. 바꾸는 파일은 `agents/groups.rs`(집단 표에 성향 열. A2가 같은 표를 바꾼다), `agents/subsidies.rs`, `agents/development.rs`, `agents/production/job.rs`, `agents/production/mod.rs`, 설정이다. C1이 바꾸는 `state_excess`를 읽는다.
- **결정 번호.** DEC-149(작업 1)와 DEC-150(작업 2).
- **건드리는 통합 담당의 파일.** 두 `config.csv`, 설정 필드와 기본값 파일, `tests/serde_roundtrip.rs`, `tests/build.rs`. 바꾼 바이트 고정 기대값은 보조재 커밋 본문에 적혀 있고, 6절대로 통합 담당이 병합한 트리에서 다시 만든다.
- **A 갈래**는 작업 1을 M2에서야 B 갈래를 거쳐 받는다.

12-14에 코드가 아니라 보조재 계획과 플랜 4의 계획들에서 읽었다. 작업 2의 파일 가운데 플랜 4의 계획이 바꾼다고 적은 것은 `agents/groups.rs`뿐이다.

## 9. 2026-12-19 재확인

cc94211(`claude/clippy-limits`, 플랜 3의 1~14c단계와 테스트 개편)과, V44 2차 묶음은 최종 커밋 f64c56f(`claude/v44-trade-core-group2-49bd6f`, 푸시됨)에서 읽었다. 승인된 규칙과 값은 바꾸지 않았다. 각 계획의 작업 0이 자기 기준 커밋에서 다시 확인한다.

**기준 커밋.** A1의 기준 커밋은 사용자가 정한다. V44 2차 묶음은 끝났다. 플랜 3, V44 2차 묶음, `claude/plan4-prep`이 모두 들어 있어야 한다. 기획자의 권고: `claude/v44-plan-b`도 완성되면 함께 넣는다. 은행·예금·에스크로 코드는 건드리지 않지만, 저장 구간을 하나 더하고 픽스처를 다시 기록한다. 나중에 넣으면 이 일을 A1 아래에서 또 하게 된다. 2026-12-19에 `claude/v44-plan-b`(b545873), `rust-port`, `claude/plan4-prep`, `claude/drop-wasm`(`claude/steam-languages` 포함)을 시험 삼아 합쳐 보니 충돌은 한 곳, `engine/fes-sim/tests/main.rs`의 `mod` 줄뿐이었다. 양쪽을 다 남기면 된다. 합친 트리를 빌드해 보지는 않았다. 기획자의 권고: A1 전에 그 커밋에서 플랜 3의 52주 인수 검사와 장기 관문을 클라우드에서 한 번 돌린다. 둘 다 아직 최종 결과가 없다.

**미리 만든 것(`claude/plan4-prep`, 게임 로직에 연결하지 않음):** `examples/finance_report.rs`와 `tests/common/banks.rs`(4a 작업 0. 빈 모듈이며 `tests/common/mod.rs`에는 아직 넣지 않았다), `economy/coinage_split.rs`(4b), `economy/metals_math.rs`(4m), `economy/credibility_math.rs`(4c). 각각의 테스트는 `integration` 바이너리에 있다.

**계획과 이름이 다른 것.** 명령 거절은 `RejectCode`(`commands/reject.rs`)로 한다. `CommandError`는 없다. 새 코드 `NeedsCompany` = `"needs_company"`는 `Other` 앞에 넣는다. 새 테스트 파일은 `tests/main.rs`에 `mod` 줄이 있어야 하며, 없으면 `every_test_file_is_listed`가 실패한다. `tests/unpriced_inventory_finance.rs`, `tests/agents_finance.rs`, `tests/economy_module.rs`는 없어졌다. 뷰는 엔진 구조체, `web_fixtures.rs`가 쓰는 견본, `web/src/sim/types.ts`의 스키마로 클라이언트에 전한다.

### A1과 V44의 미룬 정산

V44에서 즉시 구매는 물건을 바로 받고, 주화는 에스크로에 두고, 예금으로 낼 몫은 예약만 한다(`Escrow.deposit`). 은행은 창구가 닫힐 때, 어떤 시스템보다 먼저 지급한다. 같은 턴에 취소하면 저널에 흔적이 남지 않는다(V44 D2, D11). A1은 이를 모두 그대로 둔다. 사용자의 결정끼리 부딪히는 곳은 없다. A1이 바꿀 것은 다음과 같다.

| 만나는 곳 | A1이 하는 일 |
|---|---|
| `commands/trade.rs`의 `draw_deposit`과 `views/receipt.rs`의 `pending_legs`가 지급 계정으로 `Account::BankReserve(nation)`을 적는다 | 둘 다 `NationalCustody(nation)`으로 바꾼다. 실제 지급과 영수증의 줄을 함께 바꾼다 |
| 예약 | 예약으로 남긴다. 보관 주화를 에스크로로 옮기지 않는다. 그래서 창구가 열려 있을 때나 그때 만든 저장 파일에서도 F2(보관 잔액 == `player_deposit`)가 성립한다 |
| `commands/support.rs`의 `deposit_budget`, `withdrawable`, `run_cap`과 `BankTransfer::validate` | 한도는 `player_deposit − 예약액`이다. 준비금, 뱅크런, `last_withdraw_turn`이 든 항은 E1과 함께 없앤다. `free_deposit`과 `reserved_deposit`은 남기고, 이를 읽는 곳(`balance_sheet.rs`, `shorts.rs`, `commands/securities.rs`, `views.rs`)은 계속 예약액을 뺀다 |
| A1이 없애는 `payable_deposit` | `receipts/validation.rs`의 `funds_cover`, `shorts.rs`, `commands/securities.rs`, `bank_system.rs`, `bank_seizure.rs`가 대신 `player_deposit`을 읽는다 |
| `agents/roads.rs`, `agents/state_projects.rs`, `agents/money_ledger.rs` | 지금은 준비금과 예금을 함께 검사하거나 뺀다. 나눈 뒤에는 국가 쪽은 지갑만, 플레이어 쪽은 보관 계정만 본다. 뺄셈을 남겨 두면 예금을 두 번 빼게 된다 |
| 뱅크런과, 준비금보다 큰 예금을 다루는 V44 테스트 | 그런 상태가 더는 생기지 않는다. `bank_run_second_deposit_buy_refused`, `deposit_budget_counts_reserve`(`deferred_settlement.rs`), `bank_run_allowance_after_cancel`(`purchase_cancel.rs`)은 지운다. `cancel_releases_deposit_budget`, `deposit_reserved_not_drawn`, `reserved_deposit_limits_withdraw_and_collateral`과 `receipts/validation_tests.rs`의 예금 사례는 예금만 한도로 삼아 다시 쓴다 |
| `player_deposit`을 직접 써넣는 테스트 준비 코드 | 같은 금액의 주화를 보관 계정에도 넣는다. `tests/common/banks.rs`의 도우미 하나로 한다. 그러지 않으면 첫 턴부터 F2가 깨진다. `bank_commands`, `player_commands(_b)`, `systems_banks`, `systems_securities`, `systems_credit`, `systems_finance_a`, `consignment_bills`, V44의 `bank_market`(`tests/common/trade_market.rs`)과 `purchase_cancel`에 있다. 크레이트 안의 단위 테스트는 그 도우미를 쓸 수 없으므로 두 열을 직접 써넣는다: `agents/bank_statistics_tests.rs`, `agents/receipts/validation_tests.rs`, `stats/regional_tests.rs`. `stats/collateral_quarter_tests.rs`는 준비금을 예금 + 98로 두는데, 98로 바꾼다 |
| 회사가 없는 플레이어의 `BuyGoods { pay_from_deposit }` | 계속 허용한다. O5는 국립은행 명령을 거절하며, 6단계가 그 명령을 `BankTransfer`, `TakeLoan`, `RepayLoan`으로 적었다. A2부터 그런 플레이어의 예금은 민간은행에 있고(D4), 거기서는 D5에 따라 예금으로 물건값을 낼 수 있다 |

**저장 파일.** 이전(마이그레이션) 코드는 쓰지 않는다(사용자, 2026-12-16: 공개 전에는 저장을 이어 갈 필요가 없다). A1은 예금 이자와 뱅크런의 설정 키를 쓰지 않는 데서 그치지 않고 지운다. 그러면 데이터 해시가 바뀌어 옛 저장 파일은 불러올 때 거절된다. 그래서 E1의 "뱅크런이 진행 중인 저장 파일은 불러올 때 그것을 끝낸다"에는 코드가 필요 없다.

### 뒤 패키지를 위한 메모

- **A2.** `Escrow.deposit`은 국가만 적는다. 민간은행이 생기면 예금을 가진 계정을 적어야 한다. 그러면 `can_settle`은 그 은행의 지점을 확인하고, `deposit_budget`은 은행마다 계산한다. `agents.receipts` 구간의 버전 2가 된다. `BuyGoods.pay_from_deposit`은 어느 은행이 내는지 말하지 않는다. 뷰의 `pay_bank`(4a 작업 11)가 그 답을 주는 규칙이다.
- **B2(4m 작업 3A).** 4m은 주권 로트를 소비하는 그 호출에서 대금을 치르고 `SovereignFill`을 대기열에 넣는다. V44의 구매는 주문할 때 소비하고 창구가 닫힐 때 치르며, 그 사이에 취소할 수 있고 저장 파일에 남을 수도 있다. 기획자의 해법: 플레이어 주문의 판매 시점은 창구가 닫힐 때다. 그래서 `hold_owned`가 아니라 `settle_open`에서 대기열에 넣는다. 그때까지 열린 영수증이 쥔 수량은 `offered` 대조와 불러올 때의 검사에서 여전히 그 국가의 로트로 센다. `restore_held`는 주권 셀 표시를 되살린다. 정산 경로는 직접 주문의 열린 형태로 견적한다. B2를 시작할 때 작업 3A에 적는다.
- **C3.** 4c의 계정 두 개는 태그 21과 22를 쓴다.

## 10. 계절 1단계, 그리고 아직 자리가 없는 것

**계절 1단계** **[사용자 12-20]**. `2026-12-15-seasons-manor-patronage.md`의 1단계만(문서는 로컬 `rust-port`의 3278c87d에 있고 이 줄기에는 없다) M2 커밋에서 출발해 C 갈래, 보조재 작업 2와 나란히 만든다. 14개 패키지에 들지 않는 별도 갈래이고, 만드는 방법과 검증은 그 계획이 정한다. 더 일찍 하지 않는 이유는 셋이다. 그 계획의 작업 1과 4가 데이터 기준 기록을 다시 만드는데 M2에서 전체를 다시 기록한다. 시험 구현 질문 K13은 보조재 재설계가 끝난 상태가 필요하다. 그리고 B2, B3, 보조재 작업 둘이 바꾸는 생산 작업 코드를 같이 바꾼다. 안의 순서는 그 계획대로 작업 0, 1, 2, 시험 구현(K1~K13), 작업 4, 7, 8, 다시 쓴 3, 5, 6, 마지막에 9다. 작업 0이 M2에서 기준 위치를 다시 읽고 C 갈래, 보조재 작업 2와 겹치는 파일을 적는다. 정해지지 않은 것: M3가 이것을 기다리는지.

**아직 자리가 없는 것.** 2026-12-20에 모았다. 상태는 문서의 상태 줄, 커밋 제목, 기록에서 읽었고 코드로 확인하지 않았다.

| 항목 | 상태 | 다음 |
|---|---|---|
| 플랜 2의 기준 실패(테스트 6개와 그 기준값) | 사용자 12-12: 플랜 4가 끝난 뒤 다시 본다 | M3에서 꺼낸다 |
| 의뢰 게시판 수리 | 작업 1~4 진행 중, 작업 5는 사용자 선택 뒤 | 자체 계획 |
| V44 플랜 C(증권, 송금) | 계획 없음 | 플랜 4 뒤 |
| 장원(2단계), 후원(3단계) | 초안, 만들지 않는다 | 각자 계획과 승인 필요 |
| 공식 점검 | 설계 승인 대기, F12와 F15는 브랜치에 있음 | 사용자 |
| 통계청과 경제 통계 표준 | 12-08 설계와 계획, 구현 여부 미확인 | 확인 뒤 배치 |
| 그룹 내부 회계, 원장 파이프라인 정리 | 문서만 있음, 구현 여부 미확인 | 확인 뒤 배치 |
| 산업 구조 후속(시대 진행, 가계 대 산업 수요, 업그레이드, 연구) | 아이디어, 문서 없음 | 설계부터 |
| 경로 비용 견적, 가격 이력 | 픽셀 UI 계획의 엔진 항목 중 V44가 다루지 않은 둘 | 설계부터 |
| 무역 여정의 위험 강화 | 사용자가 12-18에 말한 방향, 문서 없음 | 설계부터 |
| 재고 부패 계획(11-22) | 계절 1단계의 작업 4와 겹친다 | 계절에 합친다 |
| LOD 모드 1 | 패치로 보류(`plans/held/`) | 사용자 |
| 웹 셸과 웹 출시 계획, 헥스 이음새 수정, 태그 타일, 고해상도 에셋 로더, 픽셀 UI 계획 | 스팀 UI 계획이 대신한다 | 확인 뒤 닫는다 |

## 11. 2026-12-20부터 누가 무엇을 만드는가 **[사용자 12-20]**

**프론트엔드는 Codex가, 백엔드는 Claude가 만든다**(사용자, 2026-12-20). 프론트엔드는 스팀 클라이언트, 곧 `Tools/v44/`의 셸과 화면이다. 백엔드는 `engine/`이다. 기획도 Claude가 쓴다. 계획이 다른 담당을 적은 곳(4a의 27행과 작업 4, 4c의 작업 4, 보조재 계획의 12-14 역할, 계절 계획의 "Base" 줄)은 이 절을 따른다.

이 절과 에이전트 규칙, `AGENTS.md`는 처음에 반대로 적혀 있었다(2026-12-18의 분담이라며 Codex가 백엔드, Claude가 프론트엔드). 사용자가 2026-12-20에 바로잡았고, 이 분담이 앞의 것을 대신한다. 그때 돌고 있던 작업은 만들던 쪽이 그대로 끝내며, 표에 표시했다. 그 뒤에 시작하는 것은 모두 바로잡은 분담을 따른다. 아래 표는 Planner가 분담을 적용한 것이다 **[Planner 12-20]**.

| 작업 | 만드는 쪽 | 검토 |
|---|---|---|
| 바로잡을 때 진행 중, 담당 유지: B3(이슈 16번) | Codex, 새 세션(사용자, 12-20) | Claude |
| 바로잡을 때 진행 중: Codex의 A4·A5·A6 검토에서 나온 A 갈래 수정(이슈 10번), 보조재 작업 1 수정(이슈 14번) | Claude, 그 작업을 맡고 있는 Opus 클라우드 세션 | Codex |
| 끝남: A5를 A 갈래에 합치기, A6, B2의 두 절반과 G5a 및 4m 작업 3A의 금은괴 쪽을 B 갈래에 합치기 | Claude | Codex가 읽었다(이슈 13번) |
| B1의 준비금 보충(이슈 15번), B3 뒤 | Claude | Codex |
| B4, 사용자가 12-20에 Codex로 옮김(5bc99f32, 0ee77b14, 7cba8c56로 빌드) | Codex | Claude |
| M2 | Claude 상위 세션이 두 갈래를 합친다. 전체 테스트와 장기 테스트는 클라우드에서 돌린다 | Codex가 합친 결과를 읽는다 |
| C1~C4. C3의 작업 4는 나누지 않는다 | Claude | Codex |
| 보조재 작업 2 | Claude | Codex |
| 계절 1단계 | Claude | Codex |
| 의뢰 게시판 작업 5, 사용자 선택 뒤 | 작업 1~4를 만든 Claude | Codex |
| 스팀 클라이언트와 화면: 클라이언트 이전(2026-12-20 이전 계획의 작업 C0~C6과 S1~S9, 이슈 12번), V44 네이티브 계획, UI-M 단계, 4절의 화면 | Codex | Claude |
| 클라이언트가 엔진에 필요로 하는 것(`serde` derive, 뷰, 필드) | Claude, 클라이언트 이슈로 요청받아 | Codex |
| 이후의 엔진 계획(V44 플랜 C와 10절의 항목) | 계획과 구현 모두 Claude | Codex |

**모델.** Claude의 구현 세션은 Opus 이하로 돌린다. Fable은 상위 세션의 의견과 진척 취합에만 쓴다(사용자, 12-20). 엔진 패키지는 가능하면 클라우드 세션에 맡기고, 패키지마다 GitHub 이슈 하나로 소통한다(에이전트 규칙).

**PC.** "무거운 빌드나 검사는 한 번에 하나" 규칙은 풀렸다(사용자, 12-20). PC가 버거워하면 다시 적용한다. 장기 실행, 벤치, 푸시에는 여전히 매번 사용자의 승인이 필요하다.

**검토.** 자기 커밋은 자기가 검토하지 않는다. Claude가 만든 것은 Codex가, Codex가 만든 것은 Claude가 읽는다. Codex는 2026-12-20에 A4, B1, 보조재 작업 1, A5, A6, B2 합치기를 읽었고(이슈 13번), 지적은 만든 쪽으로 보냈다(이슈 10, 14, 15번). Antigravity는 푸시 전 검토를 계속 맡고, 여기서는 구현을 하지 않는다. 12-15의 보조 구현 역할까지 맡으면 자기 코드를 검토할 쪽이 없어진다. Cursor는 쓸 수 있을 때 중간 검토를 맡는다(사용자, 12-15). 패키지가 Cursor를 기다리지는 않는다. Antigravity 한도는 2026-12-19에 소진됐고 2026-12-21 15:20 UTC쯤 돌아온다. 그때까지(사용자, 12-20): Claude가 만든 커밋은 기록된 Codex 검토를 푸시 전 검토로 인정하고, Codex가 만든 커밋은 Antigravity를 기다린다. 푸시에는 여전히 매번 사용자의 승인이 필요하다.

**한도가 가까워지면.** 만드는 쪽이 `handover.md`를 쓴다(에이전트 규칙 1절). 한쪽 한도가 소진되면 진행 중인 패키지를 끝내거나 마지막 작업 커밋에서 넘기고, 다른 쪽이 이어받는 것은 사용자가 승인할 때만 한다.

## 12. M2 이후: Orca를 통한 병렬 작업 **[사용자 12-21]**

**Orca.** Orca를 다시 쓰고, 모든 에이전트의 작업을 Orca로 관리한다(사용자, 2026-12-21). 합류 브랜치 `claude/plan4a-impl`이 기준이다. 패키지마다 그 아래에 Orca 작업 폴더 하나와 작업자 하나를 둔다. 리드 세션은 지시서를 쓰고, 결과를 읽고, 합류 순서를 정하고, 진척을 모은다.

**빌더와 검토자.** 엔진 패키지의 빌더는 맡길 때 상황에 따라 정한다. 남은 사용량, 그 코드를 아는 쪽, 나란히 돌릴 수 있는 것을 본다. 빌더는 Codex이거나 Opus 이하의 Claude 세션이고, 패키지는 병렬로 돌린다(사용자, 2026-12-21). 상호 적대적 검증은 유지한다. Claude가 만든 것은 Codex가 읽고, Codex가 만든 것은 Claude가 읽으며, 아무도 자기 커밋을 통과시키지 않는다. 이 규칙은 11절 표의 C1~C4, 보조재 작업 2, 계절 1단계, 의뢰 게시판 작업 5, 이후 엔진 계획의 빌더 칸에 고정된 "Claude"를 대체한다. Steam 클라이언트는 계속 Codex가 맡는다 **[플래너 12-21]**.

**M2의 실제 경과.** 11절과 달리 레인 합류는 Claude 리드 세션이 아니라 Codex가 `claude/plan4a-impl`에서 했다. Claude가 합류를 읽고 찾은 문제를 고쳤다. 사용자가 2026-12-22에 `claude/plan4a-impl`의 커밋 `480d61a4`에서 M2를 승인했다. 그 커밋에서 기본 검사가 통과했다(1,773건, 실패 없음). 관문은 기술적 오류만 기계적으로 확인했다. 시스템이 계속 바뀌므로 기록된 수치, long 프로필, ignore된 테스트는 조건이 아니었다(사용자, 2026-12-22). 알려진 실패인 대조·재생 테스트 17건은 기본 검사에서 계속 빠져 있다.

**M2 승인 뒤 시작할 수 있는 것** **[플래너 12-21]**:

| 패키지 | 시작 시점 | 먼저 필요한 것 | 나란히 돌릴 수 있는 것 |
|---|---|---|---|
| 통합 주식시장(사용자 12-20: M2 뒤, C1 앞) | M2 | 구현 계획. 설계 문서는 아직 이 브랜치에 없다 | 보조재 작업 2, 계절 1단계 |
| C1 → C2 → C3 → C4, 이 순서대로 | 통합 주식시장 패키지 뒤 | 없음 | 보조재 작업 2, 계절 1단계 |
| 보조재 작업 2 | M2 | 없음 | 위 전부 |
| 계절 1단계 | M2 | 없음 | 위 전부 |
| 의뢰 게시판 작업 5 | 사용자의 선택 뒤 | 사용자의 선택 | 위 전부 |
| M3 | C4 뒤 | 위 패키지 전부의 합류 | — |

6절의 공유 파일을 함께 건드리는 두 패키지는 동시에 돌리지 않는다. 푸시, 합류, 벤치, 장기 실행은 여전히 매번 사용자의 승인이 필요하다.

**시대 변화** **[사용자 12-22]**. 시대는 데이터를 불러올 때 정해지고(`load_at_era`, 기본 1), 진행 중인 게임을 다음 시대로 옮기는 것은 없다. 1시대에는 필수품 17개 중 15개가 있고(비누는 2시대, 통조림은 3시대), 그중 12개는 보조재 줄이 없는 제조법으로만 만들어진다. 그래서 2시대 전까지 원조 의무와 원조 보조금은 농산물, 소금, 고기에만 닿는다(고기는 사냥 오두막을 통해서만, 정육점에는 보조재가 없다). 첫 초안은 `specs/2026-12-22-era-change-research-draft.ko.md`에 있고 조사 자료는 `reports/`와 `research_notes/`에 있다. 승인된 것은 없다. 게임 도중의 시대 변화 연구는 M3 통합 작업 위에서 진행하고 그 전에는 하지 않는다. Plan 4의 패키지가 아니다.
