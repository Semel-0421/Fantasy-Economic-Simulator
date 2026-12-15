# 플랜 4 실행: 관문, 패키지, 갈래

상태: 2026-12-14 사용자 결정("게이트를 줄이고, 쓸데없는 테스트를 잘라내고, 코딩할 때 연결되는 곳은 통합한다"). 2026-12-16 수정(사용자): U 갈래의 화면은 스팀 UI 계획의 UI-M4 단계로 옮긴다. 엔진 뷰와 연결은 여기에 남는다. 영문 원본: `2026-12-14-plan4-execution.md`.

이 파일은 플랜 4의 계획 다섯 개를 어떻게 만드는지 정한다. 작업 순서, 작업을 묶은 패키지, 관문, 장기 테스트가 여기에 있다. 이 폴더의 계획(`2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4m-precious-metals.md`, `-4c-credibility.md`, `-ui.md`)이 다르게 말하면 이 파일을 따른다. 각 작업의 규칙, 인터페이스, 테스트 사례, 완료 기준은 3절이 이름을 든 것 말고는 그대로다. 플랜 4에 한해 1절이 에이전트 규칙 13과 16의 "엔진 변경마다"를 대신한다. 다른 에이전트 규칙은 모두 그대로다.

## 1. 관문

전체 테스트를 한 번 돌리는 데 플랜 3의 한 고정 트리에서는 85분, 다른 트리에서는 2시간 47분이 걸렸다(`.superpowers/sdd/plan3/`의 작업 보고서). 이제 작업마다 돌리지 않는다.

**패키지 관문** (패키지를 커밋하기 전), `engine/`에서 실행한다.

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`. 알려진 기준선 목록 밖의 진단이 없어야 한다.
- `cargo check -p fes-sim --target wasm32-unknown-unknown`
- `bash scripts/check_file_length.sh`
- `cargo nextest run --all-features -E '(binary(/^(private_banks|share_capital|unpriced_inventory|coinage|metals|credibility)/) & !binary(/_long$/)) | binary(=coin_conservation) | binary(=serde_roundtrip) | binary(=agents_finance) | binary(=build) | binary(/^(start_money|systems_banks|systems_credit|systems_securities|systems_finance_c|bank_commands|money_commands|player_commands|player_commands_b|preview_equals_applied|input_store|web_fixtures|agents_society|economy_module|world_module|world_state|old_save|save_load_run|replay)$/) | test(/identity_tests/)'`. 여기에 그 패키지가 바꾼 테스트 파일과 보고서에 바이트 고정으로 적은 테스트 파일을 더한다.

거래나 운송 경로에서 화폐 보존을 단언하는 그 밖의 테스트(`consignment`, `supply_dispatch`, `requests_*`, `scenario_*`, `prehistory`, `living_start` 등)는 마일스톤 관문에 맡긴다.

작업 단계의 "관문을 돌린다"는 이 관문을 뜻한다. 작업 단계의 "벤치"는 4절에서 **벤치**로 표시한 패키지에서만 돌린다(매 턴에 일을 더하는 패키지다). 수치는 보고만 하고 관문으로 쓰지 않는다.

**마일스톤 관문** (5절의 각 마일스톤에서), 고정한 트리 하나에서 실행한다.

- 패키지 관문
- `cargo nextest run --all-features` 한 번. `.superpowers/sdd/plan3/known-baseline-failures.md` 밖의 실패가 없어야 한다.
- 2절의 장기 테스트
- 벤치(보고만 한다)
- 푸시 전: 기준 기록 재기록(`fes-golden record`, 파일과 이유를 모두 적는다), 에이전트 규칙 13의 명령, Copilot의 푸시 전 관문, 사용자의 승인

같은 커밋과 트리에서 기록한 결과는 다시 돌리지 않고 재사용한다(에이전트 규칙 4절). 기준 커밋에서 돈 플랜 3의 최종 관문이 4a의 기준선 실패 목록이다. 작업 0은 전체 테스트를 다시 돌리지 않는다.

**웹 관문.** `web/`를 바꾸는 패키지(A2, A6, B4, C4. 스키마, 타입, 견본)마다 커밋 전에 `web/`에서 `npm run lint`; `npm run typecheck`; `npm test`를 돌린다. M2와 M3에서는 지금 있는 화면으로 `npm run build`; `npm run deadcode`; `npm run dup`; `npm run test:ui`도 돌린다. 플랜 4는 새 브라우저 테스트를 쓰지 않는다.

## 2. 장기 테스트

장기 테스트 파일은 네 개가 아니라 두 개다. 파일마다 시드(1, 2, 3)별 테스트 하나씩, 30년을 돌리며, 그 갈래가 그때까지 만든 불변식을 모두 단언한다. 불변식을 더하는 패키지는 그 단언을 파일에 더하고 그 파일을 한 번 돌린다.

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
6. **UI 계획의 연결 작업.** wasm 뷰 이름, TypeScript 스키마, `web_fixtures.rs`가 쓰는 견본은 그 뷰를 만드는 엔진 패키지(A6, B4, C4)에서 한다. 4m 작업 6이 이미 그렇게 한다. UI 작업 1은 없어지고, UI 작업 6과 7의 웹 부분은 7번과 함께 옮긴다.
7. **화면** **[사용자 12-16]**. UI 작업 2~5, 8과 작업 6, 7의 웹 부분(패키지 U1~U4)은 여기가 아니라 `2026-12-15-ui-masterplan.md`의 UI-M4 단계에서 만든다. 플랜 4가 끝나면 명령은 동작하고 웹이 뷰를 읽을 수 있지만, 그 화면은 아직 없다.

그 밖에는 아무것도 빼지 않는다. 집중 테스트는 코드를 쓰기 전에 먼저 실패해야 한다(에이전트 규칙 15).

## 4. 패키지

패키지 하나는 커밋 하나, 보고서 하나(`.superpowers/sdd/plan4<x>/package-<id>-report.md`), 패키지 관문 한 번이다. 묶인 작업은 적힌 순서로 함께 만든다. 각 작업의 첫 단계는 여전히 실패하는 테스트다. 패키지는 일부러 크게 잡았다. 구현자는 그 안에서 작업용 커밋을 만들어도 되지만, 관문, 보고서, 검토는 패키지마다 한 번이다.

**A 갈래: 플랜 4a**

| 패키지 | 작업 | 묶는 이유 |
|---|---|---|
| A1 **벤치** | 작업 0, 1 | 기준 커밋과 지갑 분리. 작업 0의 3·5단계는 `claude/plan4a-prep`에 있다. B 갈래가 이 커밋에서 갈라진다. |
| A2 **벤치** | 작업 2, 3, 그다음 6절의 뼈대 | 은행과 그 대출 재원. `PrivateBanks` 하나를 쓰고 `LenderId`를 처음부터 쓴다. |
| A3 | 작업 4(어음, 가격 보전), 작업 5, 6 | 셋 다 `credit/secured.rs`와 `credit_system.rs`를 바꾼다. |
| A4 **벤치** | 작업 4(신용 거래), 작업 7, 8, 9 | 모두 `bond_desk.rs`, `asset_markets.rs`, `asset_prices.rs`를 바꾼다. |
| A5 | 작업 10, 10A | `share_capital.rs` 하나를 함께 쓴다. |
| A6 | 작업 11, `privateBanks` 연결(UI 작업 1), 작업 12의 1, 1a, 2, 3, 5단계 | 뷰, 보고서 예제, 측정이 같은 수치를 읽는다. 작업 12의 4·6·7단계는 마일스톤 M2다. |

A2 뒤에 A3과 A4는 구현자 둘이 동시에 만들 수 있다. 그때 테스트 둘은 A5 전에 두 패키지를 합친 뒤로 미룬다. 작업 4의 `margin_draw_never_uses_term_money`는 작업 7이 필요하고, 작업 8의 `customer_accounts_are_never_invested`는 고객 계정 넷(금고, 정기, 펀드, 보증 준비금)에 모두 코인이 있는 상태로 돌려야 해서 작업 6, 7, 9가 필요하다. 둘로 나뉜 작업 4에서는 통합 담당이 `lender.rs`와 함께 `tests/private_banks_products.rs`, `credit_system.rs`, `finance_system.rs`도 맡는다. 작업 10A는 A4와 나란히 만들지 않고 그 뒤에 만든다. 둘 다 `list_shares`, 자사주 매입, 상장의 자금 조달 경로, 배당 반복문을 바꾼다.

**B 갈래: 플랜 4b와 4m**. 브랜치 하나에서, A1에서 갈라진다.

| 패키지 | 작업 | 묶는 이유 |
|---|---|---|
| B1 **벤치** | 4b 작업 0, 1, 2, 3 | `coinage.rs`와 `coinage_system.rs`를 한 번에 쓴다. `mint_rate_multiplier`는 읽기를 멈추는 그 커밋에서 없앤다. 순수 함수는 `claude/plan4b-pure`에 있다. |
| B2 **벤치** | 4m 작업 0, 1, 3, 3A | 보조재 작업 1을 병합한 뒤 시작한다(8절). 광산에서 지금(地金)까지. 모두 생산 작업, `metal_purchases.rs`, `coinage.rs`, 매도 제안을 바꾼다. 순수 함수는 `claude/plan4m-pure`에 있다. |
| B3 **벤치** | 4m 작업 4, 2, 5 | 보물, 그리고 이 계획의 데이터 행 전부(`treasure` 태그와 세공 레시피, 광맥, 변성 공방). 작업 2의 행은 사용자가 광맥 제안을 승인한 뒤에 넣는다. |
| B4 | 4b 작업 4, 4b 작업 5의 5단계, 4m 작업 6, 4m 작업 7의 2·3·5단계, `coinage` 연결(UI 작업 6의 엔진 부분) | `views.rs`, 통계, 보고서 예제 둘을 한 번에 바꾼다. 두 계획의 측정 한 번, 사용자 관문 한 번. |

**C 갈래: 플랜 4c**. 마일스톤 M2에서 시작한다.

| 패키지 | 작업 | 묶는 이유 |
|---|---|---|
| C1 | 작업 0, 1, 2 | 모두 `credibility_math.rs`, `coinage.rs`, `coinage_system.rs`, 환율을 쓴다. 순수 함수는 `claude/plan4c-pure`에 있다. |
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
플랜 3의 14단계 승인
  └ A1 ─┬─ A2 ─┬─ A3 ─┬─ A5 → A6 ─┐
        │      └─ A4 ─┘           ├─ M2 ─ C1 → C2 → C3 → C4 ─ M3
        └─ B1 → B2 → B3 → B4 ─────┘
```

- **M1** = A2 커밋. A 갈래에서 마일스톤 관문을 돌린다. 그다음 B 갈래가 이것을 병합해 받고(이력은 고쳐 쓰지 않는다), B 갈래의 통합 담당이 병합한 트리에서 패키지 관문을 돌린다.
- **M2** = A6과 B4 완료. B 갈래를 A 갈래에 병합하고, 마일스톤 관문, 보고서 예제 셋 한 번(4c의 기준선), 기준 기록, 4a·4b·4m에 대한 기획자의 검토, 사용자 승인 후 푸시. 플랜 4c의 기준이 이 커밋이다. 두 갈래가 서로를 기다리지 않도록 결정 번호를 지금 정해 둔다. 4a는 DEC-145, 4b는 DEC-146, 4m은 DEC-147, 4c는 DEC-148이다. DEC-149와 DEC-150은 보조재 재설계의 것이다(8절).
- **M3** = C4 완료, 보조재 작업 2 병합(8절). 마일스톤 관문, 기준 기록, 4c 검토, 푸시. 플랜 4가 끝난다.

가장 긴 줄은 패키지 9개다(A1, A2, A3 또는 A4, A5, A6, C1~C4).

사용자 관문은 다음 패키지를 막지 않는다. 사용자가 측정을 읽는 동안 구현자는 계속 만들고, 승인된 [Draft] 값은 나중에 설정만 바꾸는 커밋으로 넣은 뒤 장기 테스트를 돌린다.

## 6. 공유 파일

한 파일 묶음은 한 번에 한 명만 쓴다(에이전트 규칙 8). 갈래와 동시에 만드는 패키지가 부딪히지 않게 다음을 지킨다.

- **뼈대(A2의 끝).** 커밋 하나가 다음을 선언한다. 모듈 `term`, `postal`, `guarantee`, `invest`, `fund`, `shares`, `resolution`, `share_capital`. 모듈마다 아무 일도 하지 않는 호출 가능한 함수를 두고 `PrivateBankSystem`이 주간 순서대로 부른다. 작업 5~10의 `PlayerCommand` 변형 전부와 양방향 변환. 각 변형은 상태를 바꾸지 않고 타입이 있는 오류로 거절하며, 명령 견본과 웹 명령 스키마도 함께 맞춘다. 4a 파일 맵의 설정 키 전부. `ShareIssuer`, `ShareChange`, `ShareCountChanged`. 필드 넷을 가진 `BankPolicy`. 작업 11의 모든 필드와 직렬화를 갖춘 `PrivateBanksView`, `BankHere`, `BankView`, `PlayerAtBank`. 손으로 쓴 웹 견본과 임시 뷰 스키마는 만들지 않는다. U1에만 필요했다. 저장되는 구간이나 나중 작업이 채울 테이블은 등록하지 않는다. 빈 구간도 월드의 바이트와 키 집합을 바꾼다(`tests/build.rs`). 실제 wasm 경로, 엔진이 쓰는 견본, 최종 스키마는 A6에 남긴다. 그 뒤 A3, A4, A5는 자기 파일만 채운다.
- **통합 담당의 파일.** `private_banks/system.rs`, `private_banks/lender.rs`, `commands/private_bank.rs`, `commands/player_command.rs`, `stats/account.rs`와 그 저장·검증, `views.rs`, `stats/publications.rs`, 설정 필드와 기본값 파일, 두 `config.csv`, `web/src/sim/types.ts`. 동시에 만드는 구현자는 이 파일의 변경을 자기 갈래의 통합 담당에게 넘긴다.
- **A2부터 두 갈래가 함께 바꾸는 파일**(`codex/plan3-impl`에서 읽었다. 기준 커밋에서 다시 확인한다). 같은 함수나 목록을 건드리므로 한 번에 한 명이 맡고 다른 갈래는 변경을 넘긴다. `agents/seeding.rs`(`seed_money`: 은행을 세운 뒤 주화 설정을 한 번 한다), `agents/module.rs`(등록과 시스템 목록), `agents/mod.rs`, `commands/mod.rs`, `commands/player_command.rs`, `commands/trade.rs`(구매 경로), `event_record.rs`, `stats/journal.rs`(`TransferKind`), 설정 필드와 기본값 파일과 두 `config.csv`, `views.rs`, `views/publications.rs`, `fes-wasm/src/lib.rs`(뷰 match), `web/src/sim/types.ts`, `tests/web_fixtures.rs`와 그것이 쓰는 견본, `tests/serde_roundtrip.rs`, `tests/common/mod.rs`. 같은 파일의 다른 함수라 평소대로 병합하는 것은 `agents/banks.rs`, `agents/bank_system.rs`, `agents/policy_system.rs`, `agents/ventures.rs`, `tests/systems_banks.rs`, `tests/start_money.rs`다. 앞 묶음은 M2까지 A 갈래의 통합 담당이 맡는다. GDD 문서는 M2에서 한 번 쓴다.
- **계정 태그.** B 갈래는 더하지 않는다. 4a는 플랜 3의 14단계가 쓴 것 다음의 여섯 개를 쓰고, 4c는 C3에서 그다음 두 개를 쓴다.
- **바이트 고정 테스트.** 계획에 적힌 대로, 패키지는 자기가 바꾸는 기대값(`tests/agents_finance.rs`, 월드 해시와 키 집합이 있는 `tests/build.rs`, `tests/agents_society.rs`·`economy_module.rs`·`world_module.rs`의 구간 고정)을 자기 커밋에서 고치고 보고서에 적는다. 두 갈래를 병합할 때는 통합 담당이 병합한 트리에서 이 기대값을 다시 만든다. 손으로 병합하지 않는다. 기록된 기준 기록과 비교하는 테스트라서 재기록 전에는 통과할 수 없는 것은 패키지 보고서에 이름을 적고, 다음 마일스톤에서 다시 요구한다.

## 7. 이 파일을 쓸 때 확인하지 못한 것

- **사용자가 12-14에 정했다(Codex 검토, `.superpowers/sdd/plan4/codex-review-packages.md` 11번).** 4a 작업 9는 가계가 증권을 직접 사지 않게 하는데, 작업 10A는 유상증자와 소멸한 인수권의 주식을 `households_holder(nation)`에 줬다. 새 주식은 펀드가 인수한다. 명세 P3b와 작업 9, 10A 아래의 표시에 적었다. 펀드의 보유자 id, 무역 회사 주식 테이블, 두 펀드 사이의 순서는 기획자의 제안이다. I2a에 따른 매각과 공매도는 여전히 가계의 직접 보유 행에 더해진다.
- 계획들은 `stats/publications.rs`라고 적었지만 `codex/plan3-impl`에서 그 파일은 `views/publications.rs`다. 각 계획의 작업 0이 경로를 바로잡는다.
- 이 파일은 Codex가 빌드나 테스트 없이, 13단계가 커밋되지 않은 `codex/plan3-impl`(aa11298)을 상대로 검토했다. 각 작업 0의 접합부 확인이 실제 기준 커밋에서 이를 다시 한다.
- 패키지 관문과 장기 테스트 파일이 얼마나 걸리는지.
- 구현자 수. A 갈래와 B 갈래를 동시에 돌리려면 사용량이 남은 구현자가 둘 필요하다.
- 정하지 않은 것: UI-M1(브랜치 `codex/ui-m1`, `ba1ca20`에서 갈라짐)도 엔진을 바꾼다. 2026-12-16에 그 작업 트리의 파일 92개 중 31개를 플랜 3도 바꿨고, `simulation.rs`, `preview.rs`, `commands/trade.rs`가 들어 있다. UI-M1 계획은 플랜 3의 14단계 승인 커밋 위로 옮기기로 했다. 기획자의 제안: A1을 시작하기 전에 옮겨, 플랜 4의 기준 커밋에 둘 다 들어 있게 한다.
- 패키지 하나의 변경 크기. A2, B2, A4가 가장 크다. 하나를 통째로 검토할 수 없으면 기획자가 작업 단위로 다시 나눈다. 작업 자체는 바뀌지 않았다.

## 8. 플랜 4 옆의 보조재 재설계

`Docs/superpowers/plans/2026-12-14-aid-redesign.md`(브랜치 `claude/trusting-elgamal-48c4bc`, 이 글을 쓸 때 커밋 `acca145`)는 작업 둘, 작업당 커밋 하나인 별도 갈래다. 패키지 14개에 들지 않는다. 만드는 방법과 검증은 그 계획에 적혀 있다.

- **보조재 작업 1**(브랜치 `claude/aid-redesign`, 기준은 플랜 3의 14단계 승인 커밋, 곧 A1의 기준). B 갈래의 통합 담당이 B2의 첫 단계인 `metals_report` 기준 기록 전에 그 커밋을 병합한다. 그래야 기준 기록과 4m 작업 0의 접합부 확인을 새 보조재가 들어간 트리에서 읽는다. **B2는 그 병합 전에 시작하지 않는다.** B1은 기다리지 않는다. 둘이 함께 바꾸는 파일은 `agents/production/job.rs`, `agents/production/job/output.rs`, `agents/production/lines.rs`, 두 `recipes.csv`, `fes-data`의 레시피 불러오기(`database.rs`)다. 그 밖에 `agents/input_store.rs`, `agents/production/mod.rs`, `fes-data/src/defs.rs`, 설정도 바꾼다. 이 작업 뒤로 레시피는 보조재가 많아야 하나이며, 둘 이상이면 불러오지 못한다. B3에서 새로 넣는 레시피(세공사의 보물 레시피, `transmutation_e4`)는 보조재가 없거나 하나다. 4m의 `pin_production`과 보조재가 빠진 경우를 말하는 테스트는 작업 1의 보조재 종류를 기준으로 쓴다.
- **보조재 작업 2**(기준은 M2 커밋, C 갈래 옆에서 만든다). 4c의 통합 담당이 M3 전에 그 커밋을 병합한다. 바꾸는 파일은 `agents/groups.rs`(집단 표에 성향 열. A2가 같은 표를 바꾼다), `agents/subsidies.rs`, `agents/development.rs`, `agents/production/job.rs`, `agents/production/mod.rs`, 설정이다. C1이 바꾸는 `state_excess`를 읽는다.
- **결정 번호.** DEC-149(작업 1)와 DEC-150(작업 2).
- **건드리는 통합 담당의 파일.** 두 `config.csv`, 설정 필드와 기본값 파일, `tests/serde_roundtrip.rs`, `tests/build.rs`. 바꾼 바이트 고정 기대값은 보조재 커밋 본문에 적혀 있고, 6절대로 통합 담당이 병합한 트리에서 다시 만든다.
- **A 갈래**는 작업 1을 M2에서야 B 갈래를 거쳐 받는다.

12-14에 코드가 아니라 보조재 계획과 플랜 4의 계획들에서 읽었다. 작업 2의 파일 가운데 플랜 4의 계획이 바꾼다고 적은 것은 `agents/groups.rs`뿐이다.
