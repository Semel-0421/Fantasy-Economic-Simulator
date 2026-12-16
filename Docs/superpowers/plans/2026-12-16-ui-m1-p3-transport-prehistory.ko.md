# UI-M1 P3 수정 기획서 · 실제 자유 모드에서의 거래 확정 검증 · 2026-12-16

**작성** Claude Code Planner, Claude Opus 5.5 (`claude-opus-5-5`). 초안 J-e158a3c4, 보완 검토 J-928710d7 및 J-e05f41fd. 정적 검토만 진행했습니다.
**상태** 사용자 승인 대기 중인 초안입니다. 승인 전에는 구현하지 않습니다.
**근거** J-b414de2d에서 기존 시험의 재고 전제를 뒷받침할 명세가 없음을 확인했습니다. J-882a405e에서 실제 자유 모드의 거래 검증을 조건부로 권고했습니다. [영문 원본](2026-12-16-ui-m1-p3-transport-prehistory.md)

## 1. 범위

- 승인 후 `codex/ui-m1-p3`의 `engine/fes-sim/tests/ui_transport.rs`만 수정합니다. Codex가 구현하고 가능하면 gpt-6.1-sol의 높은 추론 수준을 사용합니다. Copilot이 커밋 전 검사를 맡습니다.
- 기존 도우미 `files()`와 저장·세션 시험 `serialized_commands_are_fenced_and_saves_match_external_generations`는 바이트 단위로 유지합니다.
- 엔진, 경제 규칙, 설정, 골든 기준값과 시험 데이터는 변경하지 않습니다. 임의로 재고나 현금을 넣거나 다른 상품으로 우회하거나 시드를 바꾸지 않습니다.
- 새 시험을 추가하지 않고 기존 `confirmed_trade_matches_receipt_and_binary_batch`만 실제 자유 모드 시작 절차로 전환합니다.

## 2. 근거

- 규모 설정과 사전 순환을 끈 기존 시험은 `ui_transport.rs:107`의 `expect("a purchasable good")`에서 중단됩니다.
- 이 시작 방식에서는 0주에 초기 도매 재고를 배정하지 않는 것이 정상입니다(`Docs/superpowers/plans/2026-11-16-living-start.md:50`, `agents/start/balances.rs:19–21`). 1주에 해당 거점에서 살 수 있는 상품이 있어야 한다는 명세는 찾지 못했습니다. 첫 주 재고가 달라진 원인은 미확정입니다.
- 자유 모드 원본 설정은 `world.sized_start,1`과 `world.prehistory_weeks,26`입니다(`data/free/config.csv:254–255`). 프런트엔드 빌드의 `copyData`는 `data/free`에서 CSV 파일을 복사합니다.
- 시나리오 없이 `start`를 호출하면 `client/transport.rs`에서 시뮬레이션을 생성하고 `builder.rs`의 `resume`으로 이어집니다. `apply_due`와 `advance`를 26주 동안 실행한 뒤 `resolve_start_node`로 플레이어 위치를 정하고 배치한 다음 `StartMark`를 설정합니다. `self.opening`이 `Some`일 때만 수행하는 시나리오 시작 상태 복원은 자유 모드에 적용되지 않습니다. 이후 `start`에서 분기를 생성합니다. 기존 시험 설정으로 26주를 수동 진행해 대체하지 않습니다.
- 사전 순환만으로 시작 거점의 재고나 구매 성공이 보장되지는 않습니다. 실제 구매 가능 여부는 시험에서 확인합니다.

## 3. 구현 순서

1. **수정 전에 지출 상한과 실제 결제 경로를 대조합니다.** Codex가 `commands/trade.rs`의 `purchase`와 `settle`, `client/orders.rs`의 미리보기와 제출, `client/session.rs`와 `client/transport_operations.rs`의 영수증 및 이진 데이터 생성 경로를 읽습니다. 다음 조건에서 영수증의 `cash[0][1]`을 정수로 읽은 값이 `-max_debit`와 일치하는지 확인합니다.
   - 미리보기는 주문을 대기열에 넣기 전에 실행합니다. 주문의 `revision`은 0입니다. 미리보기와 실행은 같은 턴과 현지 통화를 기준으로 하며 선행 주문이 없습니다. `pay_from_deposit`는 false입니다.
   - 지출 상한을 검사하기 전에 체결 수량 `filled`가 정해집니다. 상한으로 체결 수량을 줄이지 않습니다.
   - 자유 모드에서 첫 거래 보호와 준비금 환불이 비활성인지 `scenario/rules.rs`와 `commands/trade.rs`에서 확인합니다. `client/transport_orders.rs`가 상한 계산에 쓰는 예상 현금 차감액과 한 단위의 실제 결제액을 대조합니다.
   - 사전 순환과 첫 주 진행에서 앞선 플레이어 영수증이 생기지 않는지 정적으로 확인합니다. `client/journal.rs`가 실행 결과를 기록하고 이진 표는 전체 영수증의 현금 변동을 행 단위로 나열합니다.

   하나라도 확인할 수 없으면 중단하고 보고합니다. 검증 조건은 완화하지 않습니다.
2. **거래 시험 전용 도우미를 추가합니다.** `free_files()`는 `files()`와 같은 방식으로 `fes_core::testing::free_data_dir()`를 순회해 CSV 파일만 읽습니다. 불러온 설정에서 `world.sized_start,1`과 `world.prehistory_weeks,26`을 확인하고 값을 덮어쓰지 않습니다.
3. **도착 시점을 확인합니다.** 시드 `9007199254740993`과 분기 `"11"`을 유지합니다. `start.value.turn`과 `start.value.revision`을 각각 `t0`, `r0`로 읽습니다. 추가 준비 기간 없이 26주 순환 후 도착하므로 `t0 == 26`을 검증합니다.
4. **주차와 변경 번호를 구분합니다.** 첫 `next`에는 `t0`와 `r0`를 보내고 `closedTurn == t0+1`을 확인합니다. 두 번째 `next`에는 `t0+1`과 `submit` 응답의 `revision`을 보내고 `closedTurn == t0+2`를 확인합니다. `batch`는 `t0+2`로 요청합니다. 주간 진행에는 세션 변경 번호를 사용합니다. 주문 자체의 `revision`은 `previewPurchase`가 대기열 길이로 정하므로 직접 지정하지 않습니다.
5. **기존 검증을 모두 유지합니다.** `max > 0`, 참조 번호 `"91"`, 중복 제출 시 새 호출 번호 `id+1`과 동일한 결과값을 포함한 전체 응답, `receipt.cash[0][1] == -max`, `decoded.seed == seed`, `decoded.table[0].1 == -max`를 확인합니다. 추가로 `receipt.value.reference == "91"`, `receipt.value.executionTurn == t0+1`, `receipt.value.cash`의 항목 수 1개, `decoded.table.len() == 1`을 검증합니다. 이진 표에는 참조 번호와 영수증 수가 없으므로 표 길이가 입증하는 것은 현금 변동 한 행뿐임을 시험 주석에 명시합니다.
6. **실패 원인을 기록합니다.** 기존 `find_map` 검색과 실패 시 중단 동작을 유지합니다. 거부된 상품별로 상품 번호, `market`의 가격·재고 등 견적 필드, `previewPurchase` 오류 코드 또는 `position.error`를 기록합니다. 구매 가능한 상품이 없으면 거점과 `purse`의 자금, 거부 목록을 실패 메시지에 넣습니다. 공개된 전송 인터페이스만 사용합니다.

## 4. 중단 기준

다음 중 하나라도 해당하면 설정을 그대로 두고 기획자에게 보고합니다.

- CSV 설정이 다르거나 `start`가 실패하거나 `t0 != 26`입니다.
- 구매할 수 있는 상품이 없습니다. 진단 메시지를 첨부합니다.
- 3절 1단계의 정적 확인이 실패하거나 영수증 또는 이진 표의 차감액이 `-max`와 다릅니다.
- 같은 파일의 다른 시험이 실패하거나 Nextest에서 제한 시간을 초과합니다.
- `2026-12-16-ui-m1-rebase.md` 4절의 기존 실패 두 건 외에 다른 실패가 나옵니다. 기존 실패로 분류하려면 `preview_fullscale::repeated_previews_with_queued_orders_change_nothing` 또는 `scenario_s3::golden_path_sells_abroad_under_licence`와 시험 이름 및 원인이 모두 일치해야 합니다.

## 5. 검증 명령과 절차

- `engine`에서 `cargo test --locked --offline --all-features -p fes-sim --test ui_transport`로 두 시험을 한 번 실행합니다.
- 이어서 `2026-12-16-ui-m1-rebase.md` 3절 5단계의 남은 검증을 진행합니다. 영향이 없는 집중 검사 결과는 재사용합니다. 최종 트리를 동결한 뒤 Plan 3 프로필의 전체 Nextest, 골든 검사 7개, 기존 70건과 비교하는 Clippy, Copilot 검사를 각각 한 번 진행합니다.
- 사전 경제 연산 26주가 추가됩니다. 제한 시간은 유지하고 별도 시간 측정은 하지 않습니다. 수정 사항은 6단계의 코드 커밋에 포함합니다. 별도 커밋이나 푸시는 하지 않습니다.

## 6. 별도 검토 대상

12단계와 관련된 0주 생산 여부를 확인하는 엔진 시험, 두 시작 방식의 초기 재고 시험, `units()` 집계에서 제외되는 물량을 보여 주는 진단 화면은 Plan 3 담당자와 별도로 계획합니다.
