# 플랜 4c: 신뢰도, 순도 인하, 비축, 재주조 — 구현 계획 (한국어 사본)

영문 원본은 `2026-12-13-finance-4c-credibility.md`이며 원본이 기준이다.

> **에이전트 작업자용:** 필수 하위 스킬: 이 계획을 작업 단위로 구현할 때는 superpowers:subagent-driven-development 또는 superpowers:executing-plans를 사용한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다. 먼저 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 읽는다.

**목표:** 각 국가에 주화 신뢰도와 별개의 재정 신용도를 부여한다. 반드시 지불해야 하는 비상사태로 국가를 압박한다. 몰린 국가가 실제 비용을 치르고 실제 이득을 얻으며 주화의 순도를 낮추고 다시 찍을 수 있게 한다. 가계와 플레이어가 좋은 주화를 비축할 수 있게 한다. 건전한 국가가 재주조할 수 있게 한다. 민간 행위자가 국립은행에 맡긴 것에서 세 번째 수치인 국가 신뢰도를 읽는다. 이 모두를 신문에 보도한다.

**구조:** 새 컴포넌트 `Credibility`가 국가별 주화 신뢰도·재정 신용도·순도·재정 이력과 대륙별 표준 주화·주화 품질·통화 신뢰·카운터를 담는다. 매년 하는 단계는 4b의 `CoinageSystem` 안에서 명세 D0의 고정 순서로 실행한다. 작은 연말 시스템이 마지막 주에 재정 연말 기록을 남긴다. 공식은 한 파일의 순수 함수로 두고 월드 없이 테스트한다. 비축은 계정 종류 두 개와 4b의 주화 장부에 추가하는 비축 열로 구현한다.

**기술 스택:** Rust (`engine/fes-sim`, `engine/fes-data`), 고정소수점 `Fx`, `stats/journal.rs`의 저널. 새 의존성은 없다.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-4c-credibility-design.md` (한국어: `.ko.md`). 아래의 규칙 id(V3, D3, H5 ...)는 명세의 것이다. `Docs/superpowers/specs/2026-12-13-finance-4m-precious-metals-design.md`(규칙 C1–C4)로 수정되었으며, 이는 이 계획보다 먼저 만든다. 2026-12-22에 명세 5.1b(국가 신뢰도, 규칙 E1–E9, 그날 사용자 승인)로 다시 수정되었으며, 작업 1A가 그것을 만든다.

## 전역 제약

- **[사용자 12-14]** 작업 순서, 작업을 묶은 패키지, 관문, 장기 테스트, 빼거나 옮긴 것은 `2026-12-14-plan4-execution.md`(한국어: `.ko.md`)가 정한다. 이 계획의 문장이 그와 다르면 그 파일을 따른다.
- 기준: 플랜 4a, 4b, 4m을 합친 실행 파일의 마일스톤 M2. 작업 0이 이를 확정한다. 그 전에는 아무것도 시작하지 않는다.
- 주화는 조폐국만 만든다(DEC-061). 다시 찍기의 추가 주화는 `transfer(world, Account::Genesis, Account::BankReserve(nation), extra, TransferKind::Mint)`로 낸다. 재주조와 비축 이동은 주화를 만들지 않는다.
- 산술: 신뢰도, 재정 신용도, 점수, 부채 비율, 품질, 통화 신뢰, 웃돈, 주화 가치는 상태와 `credibility_math.rs`에서 정수 천분율(`i64`, 1000 = 1.0)이다. 공식은 `i128`로 곱하고 한 번만 나누며, 달리 적지 않으면 내림한다. 이들은 뷰에서, 그리고 가격이나 금리를 곱하는 곳에서만 `Fx`가 되며, 그 뒤에 내림하지 않는다. 테스트 주석에 0.9나 0.945로 적은 비율은 코드에서 900과 945다. 주화의 금액(비축의 가치, 수수료, 지급액, 발생액)은 정수로 계산한 뒤에만 표시한다. 뷰용으로 만든 `Fx`를 공식에 되먹이지 않는다(`Fx::from_permille(900)`에 1000을 곱해 내림하면 899가 된다).
- 국가가 내놓은 귀금속(4m `Coinage::offered`)은 비축 금속이 아니다: 조폐, 재주조, 모든 `metal_for` 호출은 `bullion`만 읽는다.
- 4b나 4m의 테스트 가운데 여기의 어떤 작업이 끝내는 전제를 가정한 것은 그 작업에서 범위를 좁히거나 다시 쓰고 보고서에 적는다: 4b의 인자 둘짜리 `coin_value` 테스트(작업 1, 인자 넷의 천분율 함수에 맞춰 다시 쓴다); 모든 행이 표준 순도라거나 공급이 경로를 넘지 않는다고 가정한 테스트(작업 3); 4m의 `nothing_is_offered_in_this_plan`(작업 2A). 범위를 좁힌다는 것은 두 문을 모두 닫는다는 뜻이다: `emergency.chance_permille` 0, 그리고 `coinage.debase_deficit_years`를 테스트가 도는 햇수보다 크게 두어 일반 규칙 D1도 발동하지 못하게 한다. 확률만 0으로 두면 부채 900‰에 적자 2년인 국가는 여전히 순도를 낮추고, 순도 900에서 5,000 주화를 다시 찍으면 경로 위로 555개가 더해진다.
- 한 주 안의 순서. 주가 시작될 때 생산보다 먼저 국가마다 `in_emergency_this_week`를 `emergency_weeks_left > 0`으로 둔다. `purchases_suspended`는 그 표시를 돌려주고, 비상 청구서는 그 표시가 선 주에만 낸다. 그 주의 뒤쪽에서는 어느 쪽도 `emergency_weeks_left`를 읽지 않는다. 그다음 Production(4m의 선매), Agents, Markets(로트가 팔리고 4m의 `settle_sovereign_sales`가 마지막에 돈다), 그다음 Finance가 이 순서로 돈다: 환율; 그 해 첫 주에는 D0의 연간 단계를 포함한 주화 시스템; 비상 단계(팔리지 않은 매물을 거두고, 청구서를 내고, 다음 청구서를 위한 매물을 내놓는다); 조폐국의 입찰과 왕실의 구매; 일반 국가 지출(`LATE + 5`); 신용 시스템(`LATE + 28`, 국채는 한 번만 상환 처리하고 `behind_now`를 적는다). 연말 기록(`snapshot_year_end`)은 `finish_turn`의 끝에서, 그 주의 기업세·환급·체납이 정산된 뒤에 남긴다. 곧 51주의 마지막 지갑 이동 뒤, 새해 주조 전이다 **[리드, C1 재작업 1, V0에서]**. 그래서 청구서와 구매 중단에 관해서는 추첨(주 0 → 156)이 그 주에 아무것도 바꾸지 않는다. 추첨은 첫 매물을 내놓는데, 이 매물은 그 해의 주조보다 먼저 따로 떼어지므로 주조되지 않으며, 추첨은 그 새해의 순도 결정을 D1a로 바꾸지도 않는다 **[사용자 12-13e]**. 그 뒤 첫 청구서는 그다음 주에 내며, 마지막 청구서(주 1 → 0)는 구매가 아직 중단된 주에 내고, 구매는 그다음 주에 다시 시작한다. 마지막 청구서가 한 해의 첫 주에 걸린 비상사태는 그 새해에 진행 중인 것으로 센다: 거기서는 새 비상사태를 추첨하지 않는다.
- 아래 함수 가운데 노드 표, 은행 표, 국채 매물, 이벤트, 설정이 필요한 것은 시그니처에 `world`와 `config`라고 적힌 자리에 컨텍스트(`&mut SimContext`)를 받는다. 플랜 4m에서처럼 그것들은 서비스다.
- **[사용자 12-13d]** 국가가 금속과 세공품을 팔아 받은 주화는 일반 지갑 돈이다. 따로 표시하지 않으며 금속이라는 청구서 재원도 없다: 지갑 여유분에 들어 있고, 일반 지출과 채무 상환이 쓸 수 있다. 받은 금액은 통계로 보인다(4m `sale_proceeds`).
- **[사용자 12-13e]** Codex의 4차 검토 뒤 2026-12-13에 내린 두 결정. 청구서를 위한 매물의 값은 다음 청구서에서 부호를 살린 지갑 초과분을 뺀 것이므로, 목표에 못 미치는 지갑은 그 부족분도 함께 내놓는다(X3a). 순도 인하의 비상 규칙(D1a)은 새해의 주가 시작될 때 이미 비상사태가 진행 중이던 국가(`in_emergency_this_week`)에만 적용하며, 추첨된 새해에는 국가가 D1로 결정한다.
- **[사용자 12-13f]** Codex의 5차 검토 뒤 2026-12-13에 내린 결정 둘. 왕실 세공품은 상한을 적용한 비축 금속이 메우지 못하는 몫에 대해서만 내놓는다. 시장에 자리가 없어 내놓지 못한 금속은 세공품으로 대신하지 않고 그 주에 다시 내놓지도 않는다(X3a). 그리고 주권 로트는 가계의 로트와 함께 선순위에서 팔리므로(Plan 4m), 국가의 매물은 같은 금속의 상인 재고보다 먼저 팔린다.
- 스크립트 테스트는 결과를 단언하기 전에 그 규칙이 읽는 상태를 단언한다: 연말 스냅샷(부채 비율, 적자 연도), 비상사태 표시, 금속 여력. 국채는 매주 상환 처리되므로 한 번 정한 부채는 그대로 있지 않다. 픽스처가 넣거나 빼는 것은 테스트 자신의 계정과의 분개 이체를 거치므로 주화는 보존된다.
- 표준 순도의 주조는 경로의 여유분 안에서만 한다. 주화 공급량 = 시작 공급량 + 주조한 표준 주화 + 추가 주화이며, 매년 성립한다.
- 소유자의 규칙이 요구한 저널 이체 없이 지갑에서 주화를 빼가는 규칙은 없다. 재주조는 어떤 지갑도 바꾸지 않는다.
- 국채 규칙은 명세 T1(경로 목표를 기준으로 하는 목표와 한도)과 X3(비상 지출을 위한 매각)로만 바뀐다. 이미 출시된 `credit.state_debt_permille`(300)은 바꾸지 않는다.
- 순도 인하나 재주조에 대한 로비나 명령은 없다.
- 관문: 패키지를 커밋하기 전에 `2026-12-14-plan4-execution.md` 1절의 패키지 관문을 돌린다. 전체 테스트와 장기 테스트는 그 파일의 마일스톤에서 돌린다. 테스트 실패는 `Docs/superpowers/testing.md`의 목록에 비추어 판정한다. Clippy에는 이제 기준선 목록이 없다.
- 골든 해시 일치는 관문이 아니다. 기준 기록(fixture)은 실행 파일의 마일스톤에서만 다시 기록한다. 바이트 고정 테스트는 바이트를 바꾸는 작업에서 갱신하고 그 보고서에 나열한다.
- 동작 변경은 실패하는 집중 테스트에서 시작한다(에이전트 규칙 15). 벤치는 사용자가 요청할 때만 돌린다(에이전트 규칙 16). 아래 단계에 "벤치"라고 적혀 있어도 같다.
- 아래의 모든 설정값은 [초안]이다. 작업 7에서 사용자의 승인을 받아야만 바꾼다.
- **[사용자 12-22]** 국립은행 보관 예금(명세 5.1b). 국가는 보관 주화를 쓰지도, 빌려주지도, 가져가지도 않으며, X3에는 보관 예금 재원이 없다(4a F2, D1). 보관 예금은 보유자의 규칙이 요청한 장부 이체로만 움직이며 주화를 만들지 않는다. 주화 신뢰도와 재정 신용도는 보관 예금을 전혀 읽지 않는다. 국립은행에 진 빚은 집계에서만 뺀다(E5). 집단의 보관 예금 옮기기와 그 주의 집계는 4a의 `npc_deposits` 안에서 정기예금을 넣기 전에 하며, 지난주의 `behind_now`를 읽는다.
- 패키지당 커밋 하나. 경로를 지정해(`git commit -- <paths>`) 공동 저자 트레일러와 함께 커밋한다. Antigravity의 검토와 사용자의 승인 없이는 푸시하지 않는다.
- 보고서: `.superpowers/sdd/plan4c/task-N-report.md`. 사용자에게 할 질문은 먼저 기획자에게 간다.

## 검토 초점

1. **전부 비축된 행.** 다시 찍기는 유통 주화의 20%를 회수한다. 유통이 0이면 0을 회수하고 0을 지급하며 어떤 수도 음수가 되지 않는다. 작업 3에서 테스트한다(`remint_skips_hoarded_coins`).
2. **플레이어가 재주조되는 행을 보유한 경우.** 보유분은 1대 1로 그 국가의 표준 행으로 옮겨가며 계속 팔 수 있다. 작업 5에서 테스트한다(`players_hoard_follows_the_recoinage`).
3. **은행이 지급할 수 없는 경우.** 무역은행이 자금을 댈 수 없는 비축 매수나 매도는 통째로 거절한다. 어느 쪽으로도 주화가 이동하지 않는다. 작업 4에서 테스트한다(`refused_trade_moves_nothing`).
4. **최저 순도인데 여전히 몰린 국가.** 다시 순도를 낮추지 않으며 패닉도 없다. 작업 3에서 테스트한다(`no_debasement_below_the_floor`).
5. **국가가 없는 대륙.** 주화 품질 1.0, 표준 행 발행국 −1, 신뢰도 행을 읽지 않고, 0으로 나누지 않는다. 작업 2에서 테스트한다(`nationless_continent_has_quality_one`).
6. **셀 것이 없는 국가.** 그곳에 맡길 수 있는 집단이 없고 플레이어도 보관 예금이 없다: 맡긴 몫 0, 국가 신뢰도 0, 0으로 나누지 않으며 가산 금리는 작업 1의 값이다. 작업 1A에서 테스트한다(`player_alone_adds_nothing`).
7. **다른 국가에 남은 청구권.** 집단의 노드가 국가를 바꾼다: 청구권 전부가 돌아오고 각 국가의 보관 예금은 그곳 청구권의 합으로 남는다. 작업 1A에서 테스트한다(`a_claim_at_another_nation_goes_home`).

---

## 파일 지도

| 파일 | 책임 |
|---|---|
| `engine/fes-sim/src/economy/credibility.rs` (신규) | `Credibility` 컴포넌트와 그 저장 섹션 |
| `engine/fes-sim/src/economy/credibility_math.rs` (신규) | 작업 1과 이후 작업에 나열한 순수 공식 |
| `engine/fes-sim/src/economy/fiscal_year.rs` (신규) | `snapshot_year_end`: 연말 기록 (V0, V2), `finish_turn`이 부른다 |
| `engine/fes-sim/src/economy/emergency.rs` (신규) | 비상사태: 시작, 주간 비상 지출, 지급 재원 (X1–X6) |
| `engine/fes-sim/src/economy/debasement.rs` (신규) | 결정 (D1), 낮은 순도로 주조 (D2), 다시 찍기 (D3) |
| `engine/fes-sim/src/economy/standard_coin.rs` (신규) | 표준 주화, 주화 품질, 웃돈 (S1–S5) |
| `engine/fes-sim/src/economy/hoards.rs` (신규) | 비축 계좌, 가계의 규칙, 장부 이동 (H1–H4, H7) |
| `engine/fes-sim/src/economy/recoinage.rs` (신규) | R1–R7 |
| `engine/fes-sim/src/commands/hoard.rs` (신규) | 플레이어의 명령 두 개 (H5) |
| `economy/coinage.rs`, `coinage_system.rs` | 비축 열, 카운터, 매년의 순서 D0 |
| `economy/currency.rs` | `update_rates`가 통화 신뢰를 받는다 (S3b, S4) |
| `agents/credit_system.rs`, `agents/money_ledger.rs` | 국채 가산 금리 (V5)와 그 경감 (E7); 경로 목표를 기준으로 하는 목표와 한도 (T1); 비상 지출을 위한 국채 매각 (X3) |
| `engine/fes-sim/src/economy/national_credibility.rs` (신규) | 집단의 보관 예금 옮기기, 주별 집계, 연간 수치 (E2–E8) |
| `agents/banks.rs`, `agents/private_banks/term.rs`, `agents/bond_desk.rs`, `agents/bank_npc.rs`, `stats/bond_evidence.rs`, `tests/common/banks.rs` | 보유자별 보관 청구권과 그 검사; T8 앞의 옮기기; 국가별 손실 집계 (5.1b) |
| `agents/finance_system.rs` | 공표하는 통화 총량에서 비축을 뺀다 (H1) |
| `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs` | 계정 종류 두 개 |
| `stats/news.rs`, `news_hook.rs`, `news_save.rs`, `web/src/sim/types.ts` | 기사 종류 여섯 개 (N1, N2) |
| `views.rs`, `views/publications.rs` | 명세 6절의 수치 |
| `engine/fes-sim/tests/credibility_*.rs`, `tests/common/credibility.rs` (신규) | 작업별로 이름 붙인 테스트 |

설정 키 (모두 [초안]):

| 키 | 값 | 규칙 |
|---|---|---|
| `coinage.deep_deficit_permille` | 500 | V0 |
| `credibility.rise_permille` | 20 | V3 |
| `credibility.fall_permille` | 200 | V3 |
| `credibility.bonus_step_permille` | 5 | V4 |
| `credibility.bond_spread_permille` | 100 | V5 |
| `coinage.standard_min_share_permille` | 50 | S1 |
| `coinage.standard_margin_permille` | 50 | S2 |
| `coinage.debase_step_permille` | 100 | D1 |
| `coinage.debase_deficit_years` | 2 | D1 |
| `coinage.min_fineness_permille` | 400 | D1 |
| `coinage.remint_share_permille` | 200 | D3 |
| `hoard.household_permille` | 500 | H2 |
| `hoard.release_years` | 2 | H4 |
| `hoard.fee_permille` | 10 | H5 |
| `hoard.bank_share_permille` | 100 | H5 |
| `hoard.risk_permille` | 100 | H5 |
| `hoard.risk_debt_permille` | 800 | H5 |
| `emergency.chance_permille` | 50 | X1 |
| `emergency.years` | 3 | X1 |
| `emergency.cost_permille` | 300 | X2 |
| `recoin.sound_years` | 2 | R1 |
| `recoin.min_cover_permille` | 250 | R1 |
| `recoin.restored_permille` | 700 | R5 |
| `credibility.debase_fall_permille` | 200 | V2 |
| `emergency.bullion_sale_permille` | 100 | X3a |
| `coinage.debase_emergency_debt_permille` | 500 | D1a |
| `coinage.remint_first_permille` | 500 | D3 |
| `credibility.coin_floor_permille` | 400 | V2 |
| `custody.full_yield_permille` | 80 | E3 |
| `custody.flight_permille` | 250 | E4 |
| `custody.spread_relief_permille` | 500 | E7 |

공유 이름:

```rust
// economy/credibility.rs — 컴포넌트 키 "economy.credibility", 버전 1
pub struct Credibility {
    // 국가 인덱스별
    pub base: Vec<i64>, pub bonus: Vec<i64>,   // 주화 신뢰도 (V1)
    pub fiscal: Vec<i64>,                     // 재정 신용도 (V1)
    pub fineness: Vec<i32>,            // 현재 주조 순도, 퍼밀
    pub deficit_years: Vec<i32>, pub sound_years: Vec<i32>, pub clean_years: Vec<i32>,
    pub recoining: Vec<u8>,
    pub emergency_kind: Vec<u8>,       // 0 없음, 1 전쟁, 2 재해
    pub emergency_weeks_left: Vec<i32>, pub in_emergency_this_week: Vec<u8>,   // 표시는 주가 시작될 때마다 weeks_left > 0으로 두며 그 주 내내 유지된다
    pub behind_now: Vec<u8>, pub behind_at_year_end: Vec<u8>,   // 신용 시스템이 매주 국채를 상환 처리한 뒤 적는다; 연말 사본 (V2a)
    pub debased_this_year: Vec<u8>,    // 새해에 `decide`가 세우고, 다음 새해에 `update_credibility`가 읽고 지운다 (V2)
    pub year_end_excess: Vec<i64>, pub year_end_target: Vec<i64>, pub year_end_debt_ratio: Vec<i64>, // 연말 기록
    pub remint_gain: Vec<i64>, pub recoin_metal: Vec<i64>,   // 누적, 통계용
    pub national: Vec<i64>, pub custody_share: Vec<i64>,     // 5.1b, 작업 1A: 국가 신뢰도(E5)와 그해의 보관 비중(E3)
    pub last_net_yield: Vec<i64>, pub last_loss_rate: Vec<i64>,   // 그 보관 비중을 정할 때 쓴 값(E3); 작업 6이 보여 준다
    pub entrusted_sum: Vec<i64>, pub entrusted_weeks: Vec<i32>, pub term_written_off: Vec<i64>, pub term_principal_sum: Vec<i64>,   // 그해 합계, 새해에 지운다; 작업 1A가 6절의 합계를 옆에 더한다
    // 대륙별
    pub standard_issuer: Vec<i32>, pub standard_fineness: Vec<i32>,
    pub quality: Vec<i64>,
    pub trust: Vec<i64>,                // S3b, 환율용
    pub risk_markup: Vec<u8>,          // H5, 그해에는 고정
    pub start_supply: Vec<i64>, pub standard_minted: Vec<i64>, pub extra_pieces: Vec<i64>,
}
impl Credibility { pub fn coin(&self, nation: usize) -> i64; /* base + bonus */ }

// stats/account.rs — 와이어 태그 21, 22, 이 순서로
Account::HouseholdHoard(i32 /*node*/)
Account::PlayerHoard(i32 /*continent*/)
// 둘 다 Sector::S14

// economy/coinage.rs
pub ledger_hoarded: Vec<i64>   // 원장 행별; 유통 = ledger_coins − ledger_hoarded. 작업 2에서 모든 항목 0으로 추가하고, 작업 4가 주화를 넣고 뺀다
```

---

### 작업 0: 기준을 확정하고 기준선을 기록한다

> **[사용자 12-14]** 패키지 C1. 작업 1, 2와 함께 한다. 3단계는 예제를 넓히되 아무것도 돌리지 않는다. 마일스톤 M2가 병합한 트리에서 돌린 보고서가 기준선이다.
>
> **[기획자 12-22. 사용자가 12-22에 승인함]** 작업 1A도 이 패키지에서, 작업 1 다음에 만든다 (실행 파일, C1).

**목표:** 이 계획이 시작하는 정확한 커밋과 그 시점의 각 국가의 화폐와 예산 상태를 알아 둔다. 기준 커밋, 기준선 실패 목록, 기준선 보고서(4c가 더하는 항목의 열은 0으로 둔다)가 기록되면 끝난다.

**파일:**
- 생성: `.superpowers/sdd/plan4c/baseline.md`, `engine/fes-sim/tests/common/credibility.rs`
- 수정: `engine/fes-sim/examples/coinage_report.rs`

**인터페이스:**
- 제공: `coinage_report`가 국가·연도별로 다음을 추가로 출력한다. 연말 지갑 초과분, 국채 ÷ 한도, 연속 적자 연도 수(예제 안에서 기존 상태로 계산). 작업 6에서 추가하는 열은 지금은 0을 출력한다.

- [ ] **1단계:** 플랜 4m이 끝나는 커밋을 기획자와 확인한다. 브랜치 `claude/plan4c-impl`(Codex가 만들면 `codex/`)을 만들고 커밋 id를 `baseline.md` 맨 위에 적는다.
- [ ] **2단계:** 그 커밋에서 다음을 확인해 `baseline.md`에 적는다. `agents/credit_system.rs`의 `state_room`과 `service_bond`; `agents/money_ledger.rs`의 `state_excess`; `economy/currency.rs`의 `update_rates`; `agents/finance_system.rs`의 `MoneyTotals::recompute`; 가계의 보유 주 수 규칙(`bond_keep_weeks`); `stats/news.rs`의 `Article`과 `ArticleKind`; 4b의 `Coinage`, `CoinageSystem`, `coin_value`; 4m의 `offer_bullion_lots`, `withdraw_bullion_lots`, `consign_sovereign`, `Coinage::sale_proceeds`, `treasure::offer`, `treasure::take_back`, `purchases_suspended`. 하나라도 없으면 멈추고 기획자에게 보고한다. 4m의 `quote_open_where`, `settle_sovereign_sales`, `nation_sale_paid`, `pin_production`, `stage_output`, `Coinage::offered`의 비춤 규칙도 확인한다. 4m의 매물 내놓기와 거두기는 컨텍스트(`&mut SimContext`)를 받으며, 4m의 주권 체결 대기열은 턴과 턴 사이에 비어 있고 저장하지 않는다. 작업 1A를 위해서도 확인한다: `BankState::validate_custody`와 `BankState`의 섹션 버전; `agents/bond_desk.rs`의 `depositors`와 `group_buys`; `agents/private_banks/term.rs`의 `npc_deposits`, `lose`, `advertised_rate`, `best_bank`, `TermDeposits::held`; `LoanTable`과 `NpcLoanTable`; 주식시장 패키지가 플레이어의 보관 예금을 어떻게 남겼는지(`MAIN_NATIONAL`). 작업 1A를 위해 더 확인할 것: `agents/bond_desk.rs`의 `group_buys`(지금은 비공개); `npc_deposits`의 이른 반환; `agents/banks.rs`의 `validate_custody`와 `write`의 버전 검사; `agents/bank_npc.rs`의 `service_npc_into`; `stats/bond_evidence.rs`의 예금·보관 증거; `tests/common/banks.rs`의 `assert_full_reserve`.
- [ ] **3단계:** 예제를 확장한다. 시드 1, 2, 3으로 30년을 돌리고 관문을 실행한다. 표를 `baseline.md`에 붙인다. 4c 규칙이 하나도 없는 상태에서 적자 연도인 국가-연도가 몇 개이고 그중 D1의 조건을 충족하는 것이 몇 개인지 적는다.
- [ ] **4단계:** 커밋한다.

### 작업 1: 신뢰도, 가치 함수, 국채 가산 금리

**목표:** 각 국가에 서로 다른 이유로 움직이는 두 가지 평판을 준다. 주화 신뢰도는 순도 기록에서, 재정 신용도는 부채, 적자, 지급 불이행에서 움직인다. 재정 신용도가 해마다 목표를 향해 한 걸음씩 움직이고, 주화 신뢰도는 순도 인하의 이력을 따르며, 주화의 가치는 그 금속만큼(무결 이력 가산점을 더한 순도 비율)이고, 국채 가산 금리는 재정 신용도에서만 나오고, 국가의 목표가 경로 목표를 기준으로 측정되면 끝난다.

명세: V0–V6, V2a, T1.

**파일:**
- 생성: `economy/credibility.rs`, `economy/credibility_math.rs`, `economy/fiscal_year.rs`
- 수정: `economy/mod.rs`, `economy/coinage.rs` (`coin_value`), `economy/coinage_system.rs`, `agents/credit_system.rs`, 시스템 등록, 설정 파일
- 테스트: `tests/credibility_math.rs`, `tests/credibility_state.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn fiscal_score(debt_ratio: i64, deficit_years: i32, behind: bool) -> i64;   // 천분율. 지급 연체면 0 (V2a); 아니면 1000 − min(debt_ratio, 1000) / 2 − min(deficit_years, 4) × 125, 절반은 그 자체로 내림한다 (901 → 450)
pub fn step_coin_base(base: i64, debased: bool, rise: i64, fall: i64, floor: i64) -> i64; // 명세 V2: 순도 인하 뒤에는 − fall (floor 아래로는 내리지 않음), 아니면 + rise (1000 위로는 오르지 않음)
pub fn step_base(base: i64, target: i64, rise: i64, fall: i64) -> i64;         // 재정 신용도에만 쓴다 (V3): 목표를 향해, 양쪽 방향 모두 상한이 있다
pub fn bond_spread(fiscal: i64, spread: i64) -> i64;                         // (1000 − fiscal).max(0) × spread / 1000, 연 금리의 천분율
pub fn weekly_spread(face: i64, spread: i64) -> i64;                           // V5: face × spread / 52_000, i128로 곱하고 한 번 내림한다
// coinage.rs — 4b의 상수를 대체한다
pub fn coin_value(credibility: &Credibility, issuer: i32, fineness: i32, standard: i32) -> i64; // 천분율: fineness × (1000 + 발행국의 가산점) / standard; 발행국 −1 → fineness × 1000 / standard. 기본값은 들어가지 않는다. 4b의 호출부는 천분율 값을 받는다.
// fiscal_year.rs — 해의 마지막 주에 `finish_turn`의 끝에서 부른다. 그 주의 마지막 지갑 이동 뒤
pub(crate) fn snapshot_year_end(ctx: &mut SimContext);
// credibility.rs
pub fn update_credibility(world: &mut WorldState, config: &SimulationConfig);   // V3, V4; 연간 순서 D0에서 비상사태 추첨 다음 단계
```

- 연말 기록은 지갑의 초과분과 목표, 부채 비율(그 국가 국채의 액면 ÷ 한도, 한도가 0이면 0)을 저장한다. `update_credibility`는 `year_end_excess < 0`이면 `deficit_years`를 올리고, 아니면 0으로 되돌리고 `sound_years`를 올린다.
- T1: `state_excess`(지갑 목표), `state_room`(부채 한도), 지출 하한은 지금 `coin_supply[continent]`를 읽는 곳에서 `Coinage::path_target[continent]`를 읽는다. `state_behind`는 지금 신용 시스템의 내부 임시값이며 매주 다시 만든다. 신용 시스템은 이제 국채를 상환 처리한 뒤 이를 `Credibility::behind_now`에도 적는다. `snapshot_year_end`는 신용 시스템 뒤에 돌며 이를 `behind_at_year_end`로 복사한다. V2a는 재정 점수를 0으로 만들고 주화 신뢰도와 가산점은 건드리지 않는다.
- 주화 신뢰도 기본값의 하한은 `credibility.coin_floor_permille`(400)이며 독립된 수치다(명세 V2). `update_credibility`는 `debased_this_year`가 0일 때만 기본값을 올린 뒤 그 표시를 지운다. `decide`(작업 3)가 표시를 세우고 하락을 적용한다. 이 표시는 이 작업의 상태다. 작업 3이 생기기 전에는 테스트가 손으로 세운다.
- `service_bond`는 모든 행에 오늘의 발생 계산을 그대로 두고, 국채 행에는 가산 금리를 따로 더한다: + `weekly_spread(face, bond_spread(발행국의 재정 신용도, ..))`. 작업 1A가 이 가산 금리에 E7의 경감을 얹는다.

- [ ] **1단계: 실패하는 순수 테스트 작성** (`tests/credibility_math.rs`)

```rust
#[test] fn sound_nation_scores_one()        { assert_eq!(fiscal_score(0, 0, false), 1000); }
#[test] fn worst_nation_scores_zero()       { assert_eq!(fiscal_score(1000, 4, false), 0); }
#[test] fn score_mixes_debt_and_deficits()  { assert_eq!(fiscal_score(900, 2, false), 300); assert_eq!(fiscal_score(901, 0, false), 550); }
#[test] fn deficits_beyond_four_count_as_four() { assert_eq!(fiscal_score(0, 9, false), 500); }
#[test] fn a_nation_behind_scores_zero()    { assert_eq!(fiscal_score(0, 0, true), 0); }
#[test] fn coin_base_follows_the_record() {
    let (r, f) = (20, 200);
    assert_eq!(step_coin_base(1000, true, r, f, 400), 800);
    assert_eq!(step_coin_base(800, false, r, f, 400), 820);
    assert_eq!(step_coin_base(500, true, r, f, 400), 400);
    assert_eq!(step_coin_base(400, true, r, f, 400), 400);
    assert_eq!(step_coin_base(990, false, r, f, 400), 1000);
}
#[test] fn base_falls_fast()                { assert_eq!(step_base(1000, 270, 20, 200), 800); }
#[test] fn base_rises_slowly()              { assert_eq!(step_base(500, 1000, 20, 200), 520); }
#[test] fn base_stops_at_the_target()       { assert_eq!(step_base(990, 1000, 20, 200), 1000); }
#[test] fn spread_is_five_points_at_half()  { assert_eq!(bond_spread(500, 100), 50); }
#[test] fn full_credit_pays_no_spread()     { assert_eq!(bond_spread(1000, 100), 0); }
#[test] fn weekly_spread_rounds_down_once()  { assert_eq!(weekly_spread(5200, 50), 5); assert_eq!(weekly_spread(1040, 50), 1); assert_eq!(weekly_spread(1039, 50), 0); }
```

- [x] **2단계**(`claude/plan4-prep`에서 끝남)**:** `credibility_math.rs`가 있는 상태에서 `cargo test -p fes-sim --all-features --test integration credibility_math::`가 통과한다.
- [ ] **3단계: 실패하는 월드 테스트 작성** (`tests/credibility_state.rs`)

```rust
#[test] fn every_nation_starts_fully_credible()                 // base 1.0, bonus 0, 재정 신용도 1.0, fineness 1000
#[test] fn snapshot_is_taken_before_the_new_years_mint()        // 마지막 주에 지갑을 target − 10으로 설정: 새해의 조폐가 지갑을 채워도 새해가 지나면 deficit_years == 1
#[test] fn deficit_run_resets_on_a_sound_year()
#[test] fn clean_years_earn_the_bonus_up_to_a_tenth()           // 건전한 해 30년: bonus == min(30 × 5‰, 100‰)
#[test] fn coin_value_is_its_metal_with_the_clean_bonus()       // fineness 900, 가산점 0.05 → 0.945; 기본값을 0.5로 바꿔도 변화 없음
#[test] fn bond_interest_carries_the_spread()                   // face 5200, 재정 신용도 0.5: 주간 발생액 9 (4% + 5포인트)
#[test] fn company_bonds_carry_no_spread()
#[test] fn targets_follow_the_path_not_the_supply()             // 준비 단계에서 coin_supply를 10% 올려도 경로는 그대로: 모든 국가의 state_excess와 state_room은 불변
#[test] fn missed_payment_zeroes_the_fiscal_score()             // 그해 마지막 주에 behind_now를 세움, 그 전의 가산점 0.05: 재정 신용도는 0.2 하락; 주화 신뢰도 기본값은 불변이고 가산점은 평소의 한 걸음만 오른다(50 → 55)
#[test] fn coin_base_does_not_rise_in_a_year_that_began_with_a_debasement()   // 새해 1에 표시와 기본값 800을 손으로 설정: 새해 2에도 800이고 표시는 지워진다; 새해 3에 820
#[test] fn coin_base_never_goes_under_its_floor()               // debased를 세운 채 step_coin_base 다섯 번: 800, 600, 400, 400, 400; `credibility.coin_floor_permille`이 300이면: 800, 600, 400, 300, 300
#[test] fn debt_alone_leaves_the_coin_at_full_value()           // 부채 비율 1.0, 적자 연도 4년, 순도 1000, 픽스처가 가산점을 0으로 고정: 주화 신뢰도 1.0, coin_value 1.0, 재정 신용도는 1 미만
#[test] fn debasement_alone_leaves_the_spread_at_zero()          // 순도 900, 부채 없음, 적자 없음: 재정 신용도 1.0, 주간 발생액은 평범한 4%
#[test] fn coin_value_test_of_4b_is_rewritten()                  // 4b의 `every_coin_is_worth_one_unit`은 이제 이렇게 읽는다: 가산점 0인 모든 발행국에서 coin_value(&credibility, i, 1000, 1000) == 1000
#[test] fn credibility_is_saved_and_loaded()
```

- [ ] **4단계:** 실행해 실패를 확인한다. 컴포넌트, 연말 시스템, `update_credibility`, 가산 금리를 구현한다. 관문, 벤치, 보고서. 커밋한다.

### 작업 1A: 국립은행 보관 예금에서 읽는 국가 신뢰도

> **[기획자 12-22. 사용자가 12-22에 승인함]** 패키지 C1, 작업 1 다음, 작업 2 앞(명세 8절, 1a단계). 이미 만든 4a 코드(4a D3, 보관 예금 검사)를 바꾸며, C1보다 먼저 오는 주식시장 패키지(실행 파일 12절) 위에 만든다. 그 패키지가 플레이어 회사에게 국립은행 거래 계좌(`MAIN_NATIONAL`)를 준다. 실행 파일이 이 작업을 다른 자리에 두면 그 파일을 따른다.
>
> **[Review 12-22]** 2026-12-22 Antigravity 검증을 반영해 고쳤다 (지적 11~13, 21~25, 32, 33번. 보고서는 `.superpowers/sdd/unified-stock-market/agy-plan-review.md`, 추적하지 않음). 바뀐 것 가운데 둘은 규칙이며 둘 다 기획자가 정했다: 빚은 센 보관 예금에서만 빼고 맡길 수 있는 돈은 전부 센다(명세 E5. 사용자가 12-22에 이어서 승인함). 현금이 모자란 집단은 모자라는 금액과 다른 규칙이 빼는 금액 가운데 큰 쪽을 뺀다(명세 E4. 사용자가 12-22에 이어서 승인함). 이 작업에서 기획자가 정한 나머지 항목도 사용자가 그날 승인했으며 아래에 **[승인 12-22]**로 표시했다.

**목표:** 민간의 집단 행위자가 자기 국립은행에 주화를 맡기게 하고, 맡긴 것에서 그 국가의 신뢰도를 읽는다. NPC 집단이 해마다 정한 보관 비중 쪽으로 보관 예금을 옮기고, 매주의 맡긴 몫을 국립은행에 진 빚을 빼고 플레이어를 상한으로 묶어 세며, 그 연평균이 국가 신뢰도가 되고, 그 수치가 국채 가산 금리를 낮추면 끝난다.

명세: 5.1b (E1–E9), D0, V5.

**파일:**
- 생성: `economy/national_credibility.rs`
- 수정: `agents/banks.rs` (`BankState`의 청구권, `validate_custody`, 저장), `agents/private_banks/term.rs` (`npc_deposits`, `lose`), `agents/bond_desk.rs` (`group_buys`를 `pub(crate)`로), `agents/bank_npc.rs` (E8a의 상계), `stats/bond_evidence.rs` (증거에 집단 청구권), `economy/credibility.rs`, `economy/credibility_math.rs`, `economy/coinage_system.rs` (D0 단계), `agents/credit_system.rs` (경감), 설정 파일, `tests/common/banks.rs` (`assert_full_reserve`), 아래에 적은 4a 테스트 셋
- 테스트: `tests/credibility_math.rs`, `tests/credibility_custody.rs`

**인터페이스:**
- 사용: 작업 1의 `bond_spread`, `weekly_spread`, `Credibility::behind_now`, `update_credibility`; 4a의 `depositors`와 `group_buys` (`agents/bond_desk.rs`), `npc_deposits`, `lose`, `advertised_rate`, `best_bank`, `TermDeposits::held` (`agents/private_banks/term.rs`), `LoanTable`, `NpcLoanTable`, `LenderId::national`; `service_npc_into`, `reduce_loan`, `NpcRepaid` (`agents/bank_npc.rs`).
- 제공:

```rust
// credibility_math.rs: 정수 천분율, 함수마다 한 번 나누고 내림한다
pub fn loss_rate(written_off: i64, average_principal: i64) -> i64;      // written_off × 1000 / average_principal; average_principal <= 0이면 0
pub fn custody_share(best_rate: i64, loss_rate: i64, full_yield: i64) -> i64; // E3: net = (best_rate − loss_rate)를 0..=full_yield로 자른다; (full_yield − net) × 1000 / full_yield
pub fn custody_target(share: i64, placeable: i64) -> i64;                // E4: share × placeable / 1000
pub fn custody_move(custody: i64, target: i64, placing: i64, short: i64, behind: bool, flight: i64) -> i64;
//   E4; > 0은 넣기, < 0은 빼기. 연체 중이면 out = custody × flight / 1000, 보관 예금이 남아 있는 동안 최소 1 [승인 12-22];
//   아니면 (custody − target).max(0). short > 0이면 out = max(out, min(short, custody)) [승인 12-22]. out > 0 → −out;
//   아니고 short > 0이면 0 (현금이 모자란 집단은 넣지 않는다); 그 밖에는 min(target − custody, placing)
pub fn counted(custody: i64, placeable: i64, debt: i64) -> (i64, i64);   // E5: ((custody − debt).max(0), placeable); 맡길 수 있는 돈은 전부 센다
pub fn player_part(custody: i64, debt: i64, cap: i64) -> i64;           // E6: min((custody − debt).max(0), cap.max(0)); 보관 예금과 맡길 수 있는 돈 양쪽에 똑같이 더한다
pub fn entrusted_share(custody: i64, placeable: i64) -> i64;             // E5: custody × 1000 / placeable, 최대 1000; placeable <= 0이면 0
pub fn yearly_average(sum: i64, weeks: i32) -> i64;                      // sum / weeks; weeks <= 0이면 0
pub fn relieved_spread(spread: i64, national: i64, relief: i64) -> i64;  // E7: spread × (1_000_000 − national × relief) / 1_000_000
// national_credibility.rs
pub fn move_custody(world: &mut WorldState, config: &SimulationConfig, placing: &[(Account, i32, i64)]) -> Vec<i64>;
//   E2, E4, 매주, 맡길 수 있거나 청구권이 있는 모든 집단에 대해; `placing`은 옮기기 전에 `depositors`가 준 것(거기 없는 집단은 0); 집단마다 넣은 금액을 집단 번호 순으로 돌려준다
pub fn count_entrusted(world: &mut WorldState, config: &SimulationConfig);   // E5, E6, 매주 옮긴 뒤: 국가별 맡긴 몫과 명세 6절의 합계
pub fn update_national_credibility(world: &mut WorldState, config: &SimulationConfig);   // E5, E3, E8: `update_credibility` 바로 다음의 D0 단계
pub fn group_debt(world: &WorldState, group: usize, nation: i32) -> i64;   // E5 [승인 12-22]: `LenderId::national(nation)`이 그 집단의 시설과 상인 행에 빌려준 `NpcLoanTable` 행의 Σ (balance − interest)
pub fn player_debt(world: &WorldState, nation: i32) -> i64;               // 그 국립은행이 빌려준 `LoanTable` 행의 Σ (balance − interest)
// tests/common/banks.rs (이미 있음; 지금은 national_custody == player_deposit를 단언한다)
pub fn assert_full_reserve(sim: &Simulation, what: &str);     // 이제 국가별: national_custody == player_deposit + 그곳에 둔 집단 청구권의 합
```

- 청구권(E2, 명세 9절): `BankState`가 집단 번호별로 `group_custody: Vec<i64>`와 `group_custody_nation: Vec<i32>`(청구권이 없으면 −1)를 얻고, 섹션 버전 7로 저장한다. 버전 6 이하의 저장은 집단 청구권 없이 읽는다: 두 열을 집단 표의 길이만큼 0과 −1로 채운다. 어떤 보관 예금도 없는 상태는 지금 쓰는 버전을 그대로 쓴다. 보관 예금 열은 `version >= 6`일 때 쓰고(지금은 `== 6`, `banks.rs:196`) 청구권 열은 버전 7에서 쓴다. 이 열은 집단 표의 길이를 따르며, 나중에 생긴 집단은 청구권 없이 시작한다. `validate_custody`가 거부하는 것: 음수인 청구권이나 음수인 `player_deposit`; 길이가 집단 표와 다른 청구권 열; 0보다 큰 청구권의 국가가 국가 번호가 아닌 것, 0인 청구권의 국가가 −1이 아닌 것; 보관 예금이 `player_deposit`에 그곳 집단 청구권을 더한 값과 다른 국가 **[Review 12-22]**. `stats/bond_evidence.rs:244-248`은 한 국가에 둔 집단 청구권을 그 국가의 두 수치 DEPOSITS와 CUSTODY에 모두 더한다. 그래서 둘은 지금처럼 같다 **[승인 12-22]**.
- 누가 맡길 수 있나(E2): `group_buys`가 참이고 종류가 `KIND_STATE_ENTERPRISE`, `KIND_POSTAL_BANK`, `KIND_TRADE_BANK`가 아닌 집단. 그 국가는 `depositors`가 주는 국가(자기 노드의 `node_float`)다. **[승인 12-22]** 청구권이 다른 국가에 있는 집단은 그 주에 청구권 전부를 빼고, 그것이 빌 때까지 어디에도 넣지 않는다. 청구권이 있는데 더는 맡길 수 없게 된 집단(신규 거래가 막혔거나 종류가 바뀜)은 그 주에 청구권 전부를 뺀다 **[승인 12-22]**.
- 매주 옮기기는 `npc_deposits`의 맨 앞에서, 52주 정기예금이 없는 설정에서의 이른 반환(`term.rs:640`)보다 먼저 한다: 먼저 `depositors`, 다음 `move_custody`, 다음 `count_entrusted`. 그 뒤에야, 52주 정기예금이 있는 곳에서, 각 예치자의 정기예금은 자기 금액에서 넣은 만큼을 뺀 것이다. `move_custody`는 `depositors`가 준 집단만이 아니라 맡길 수 있거나 청구권이 있는 모든 집단을 돈다. `depositors`는 남는 돈이 없는 집단을 빼는데, 그런 집단도 보관 예금을 빼야 할 수 있다. 거기 없는 집단의 placing은 0이다 **[Review 12-22]**. 집단마다: placing = `depositors`가 준 그 금액; 남는 돈 = (현금 − `bond_group_keep_times` × 시작 현금).max(0); short = (보유 기준 − 현금).max(0); 맡길 수 있는 돈 = 청구권 + 그 국가의 두 은행에 둔 `TermDeposits::held` + 남는 돈; 목표 = `custody_target(custody_share, placeable)`, 연체 중에는 0; 연체 = 지난주의 `Credibility::behind_now`, 작업 2A의 여력이 읽는 것과 같다. 옮길 때마다 `Account::Group(g)`와 `Account::NationalCustody(nation)` 사이의 장부 이체이며, 이체 종류는 플레이어의 보관 예금 입금·출금의 것을 쓴다. 집단이 뺀 주화는 `depositors`가 돈 뒤에 현금으로 들어오므로 다음 주부터 넣는다 **[승인 12-22]**.
- 집계(E5, E6): 국가마다 맡길 수 있는 집단에 대해 `counted(청구권, 맡길 수 있는 돈, group_debt(..))`; 플레이어 회사는 `player_part(player_deposit, player_debt(..), cap)`을 두 합계에 더하며, cap = 그 국가의 맡길 수 있는 집단 가운데 가장 큰 맡길 수 있는 돈, 없으면 0. 그 주의 `entrusted_share`를 `entrusted_sum`에 더하고 `entrusted_weeks`를 1 올린다.
- 손실(E3): `lose`는 손실 처리한 원금을 그 국가의 `term_written_off`에 더하고, `count_entrusted`는 그 국가 두 은행에 있는 원금을 `term_principal_sum`에 더한다. 그래서 그해 평균 원금은 `yearly_average(term_principal_sum, entrusted_weeks)`다.
- 새해(E8): `update_national_credibility`는 `national = yearly_average(entrusted_sum, entrusted_weeks)`로 두고, 이어서 `custody_share = custody_share(best, loss_rate(..), full_yield)`로 둔다. best = `advertised_rate(best_bank(nation, 52), 52)`에 `mul_int(1000)`을 한 정수 천분율. 반올림이다: 내림하면 공시 40‰가 39로 읽혀 비중이 500이 아니라 512가 된다 **[Review 12-22]**. 이때 쓴 순수익률과 손실률은 `last_net_yield`와 `last_loss_rate`에 남긴다. 그다음 그해 합계를 지운다. 국가 신뢰도는 0에서 시작한다(E5). **[승인 12-22]** 첫해의 보관 비중은 0이다: 아직 잰 것이 없다.
- 가산 금리(E7): `service_bond`는 국채 행에 `weekly_spread(face, relieved_spread(bond_spread(fiscal, ..), national, ..))`를 더한다. 국가 신뢰도가 0이면 작업 1의 값과 같다.
- `Credibility`는 국가별로 `national`, `custody_share`, `entrusted_sum`, `entrusted_weeks`, `term_written_off`, `term_principal_sum`, `last_net_yield`, `last_loss_rate`, 그리고 명세 6절이 보여 주는 주별 합계(센 집단 보관 예금, 센 플레이어 보관 예금, 센 맡길 수 있는 돈, 상한으로 잘린 플레이어 보관 예금, 뺀 빚, 연체 주 수)와 그 지난해 값을 얻는다. 섹션 버전은 1 그대로다(작업 6).
- 설정 로더는 `custody.full_yield_permille`이 1 미만, `custody.flight_permille`이 1–1000 밖, `custody.spread_relief_permille`이 0–1000 밖이면 거부한다. 경감이 음수이면 가산 금리가 올라가 E7에 어긋난다 **[Review 12-22]**.
- 상계 (E8a) **[승인 12-22]**: `service_npc_into`(`bank_npc.rs:163-206`)에서 `LenderId::national(nation)`이 빌려준 행이 `loan_grace_weeks`를 넘겼을 때, 화물이나 시설을 압류하기 전에 한다. g를 빌린 시설이나 상인 행의 집단이라 하면, `g >= 0`이고 `group_custody_nation[g] == nation`일 때 take = min(`group_custody[g]`, 갚을 잔액). `take`가 `Account::NationalCustody(nation)`에서 `Account::BankReserve(nation)`으로 `TransferKind::CollateralSeizure`로 옮겨진다. 청구권이 그만큼 줄고 0이 되면 그 국가는 −1로 돌아간다. 대출은 그 주의 상환처럼 줄인다: `repaid.add(world, nation, take)`와 `reduce_loan::<NpcLoanTable>(world, config, l, take)`. 이자와 원금은 다른 상환과 같이 `owed(l).part`로 나뉜다. 다 갚은 행은 `remove_row_swap_back`으로 지우고 아무것도 압류하지 않는다. 잔액이 남을 때만 지금의 압류가 이어진다. 민간 대부자의 대출은 청구권을 가져가지 않고, 다른 국가에 둔 청구권도 가져가지 않는다 **[Review 12-22]**.
- 여기서 고쳐 쓰고 보고서에 적는 4a 테스트: `custody_coins_equal_deposit_every_turn`(청구권의 합), `a_save_whose_custody_is_not_the_deposit_is_refused`(청구권과 다름), `state_spending_cannot_touch_custody`(집단의 청구권도). `tests/common/banks.rs`의 `assert_full_reserve`도 함께 바뀐다(위의 헬퍼). 그래서 그것을 부르는 모든 테스트가 청구권까지 검사하며, 헬퍼를 따로 더하지 않는다 **[Review 12-22]**.

- [ ] **1단계: 실패하는 순수 테스트를 쓴다** (`tests/credibility_math.rs`)

```rust
#[test] fn custody_share_examples() {
    assert_eq!(custody_share(40, 0, 80), 500);   assert_eq!(custody_share(30, 0, 80), 625);
    assert_eq!(custody_share(80, 0, 80), 0);     assert_eq!(custody_share(120, 0, 80), 0);
    assert_eq!(custody_share(40, 40, 80), 1000); assert_eq!(custody_share(40, 90, 80), 1000);
    assert_eq!(custody_share(1, 0, 80), 987);
}
#[test] fn loss_rate_examples()       { assert_eq!(loss_rate(50, 1000), 50); assert_eq!(loss_rate(2, 3000), 0); assert_eq!(loss_rate(10, 0), 0); }
#[test] fn custody_target_examples()  { assert_eq!(custody_target(500, 1001), 500); assert_eq!(custody_target(0, 1000), 0); }
#[test] fn custody_move_examples() {
    assert_eq!(custody_move(0, 500, 100, 0, false, 250), 100);     // T8의 속도로 넣는다
    assert_eq!(custody_move(450, 500, 100, 0, false, 250), 50);    // 100의 나머지는 정기예금으로
    assert_eq!(custody_move(700, 500, 100, 0, false, 250), -200);  // 목표 초과: 한 번에 뺀다
    assert_eq!(custody_move(1000, 0, 100, 0, true, 250), -250);    // 연체: 빠져나감
    assert_eq!(custody_move(3, 0, 0, 0, true, 250), -1);           // 남아 있는 동안 최소 1
    assert_eq!(custody_move(700, 900, 100, 30, false, 250), -30);  // 보유 기준에 모자람: 먼저 뺀다
    assert_eq!(custody_move(20, 900, 0, 30, false, 250), -20);
    assert_eq!(custody_move(1000, 0, 0, 1, true, 250), -250);      // 연체 중에 1이 모자람: 이탈은 그대로 일어난다
    assert_eq!(custody_move(700, 500, 0, 30, false, 250), -200);   // 모자라면서 목표도 넘음: 큰 쪽을 뺀다
    assert_eq!(custody_move(0, 0, 0, 0, true, 250), 0);
}
#[test] fn netting_examples()         { assert_eq!(counted(300, 1000, 100), (200, 1000)); assert_eq!(counted(300, 1000, 500), (0, 1000)); assert_eq!(counted(300, 1000, 0), (300, 1000)); }
#[test] fn player_part_examples()     { assert_eq!(player_part(5000, 0, 800), 800); assert_eq!(player_part(5000, 4500, 800), 500); assert_eq!(player_part(300, 0, 0), 0); assert_eq!(player_part(100, 300, 800), 0); }
#[test] fn entrusted_share_examples() { assert_eq!(entrusted_share(250, 1000), 250); assert_eq!(entrusted_share(1, 3), 333); assert_eq!(entrusted_share(0, 0), 0); }
#[test] fn one_week_is_a_52nd()       { assert_eq!(yearly_average(1000, 52), 19); assert_eq!(yearly_average(0, 0), 0); }
#[test] fn large_sums_do_not_overflow() {
    assert_eq!(custody_target(1000, i64::MAX / 2), i64::MAX / 2);  assert_eq!(entrusted_share(i64::MAX / 2, i64::MAX / 2), 1000);
    assert_eq!(relieved_spread(i64::MAX / 2, 1000, 500), i64::MAX / 4);
}
#[test] fn relief_examples() {
    assert_eq!(relieved_spread(50, 400, 500), 40);  assert_eq!(relieved_spread(50, 1000, 500), 25);
    assert_eq!(relieved_spread(50, 0, 500), 50);    assert_eq!(relieved_spread(0, 1000, 500), 0);
    assert_eq!(relieved_spread(50, 1000, 1000), 0);
}
```

- [ ] **2단계:** `cargo test -p fes-sim --all-features --test integration credibility_math::`를 실행한다. 컴파일에 실패한다. 함수 아홉 개를 더하면 통과한다.
- [ ] **3단계: 실패하는 월드 테스트를 쓴다** (`tests/credibility_custody.rs`)

```rust
#[test] fn custody_starts_empty_and_the_figure_at_zero()      // 0턴: 집단 청구권 없음, national 0, 첫해 내내 보관 비중 0; 모든 가산 금리가 작업 1의 값
#[test] fn custody_is_the_sum_of_its_holders_claims()        // 보관 비중을 손으로 정한 2년: 매 턴 assert_full_reserve
#[test] fn group_pays_in_at_the_pace_of_its_placing()         // 비중 500을 손으로 정하고, 청구권도 정기예금도 없이 매주 100을 넣는 집단: 그 주 보관 예금 +100, 정기예금 0; 목표에 닿는 주에는 100의 나머지가 정기예금으로
#[test] fn group_over_its_target_takes_out_at_once()           // 청구권 700, 목표 500: 한 주에 −200
#[test] fn a_short_group_takes_custody_back_first()            // 현금이 보유 기준보다 30 모자라고 청구권 700이 목표 아래: 30을 빼고 그 주에 다른 것은 움직이지 않는다; 청구권이 목표를 200 넘으면 200을 뺀다
#[test] fn loss_raises_the_custody_share_next_year()           // 가장 높은 52주 금리 40‰; 1년째 평균 원금의 5%를 손실 처리: 2년째 비중 1000(손실이 없으면 500), 2년째 주화가 보관 예금으로 옮겨 간다
#[test] fn arrears_drain_custody_at_the_flight_pace()          // 어느 주부터 behind_now를 세운다: 청구권 1000이 다음 세 주에 750, 563, 423; 세워져 있는 동안 넣는 것은 없다
#[test] fn arrears_lower_the_years_figure()                    // 10주째 지급 불이행이 있는 세계와 없는 세계: 다음 해 국가 신뢰도는 있는 쪽이 낮다
#[test] fn debasement_leaves_the_custody_share_alone()         // 새해에 순도 900, 금리와 손실은 그대로: 보관 비중이 없을 때와 같다
#[test] fn borrowed_custody_adds_nothing()                     // 집단의 시설이 국립은행에 원금 300을 빚지고, 다른 집단이 보관 예금을 둔 국가에서 그 집단이 남는 돈 300을 보관 예금에 넣는다: 그 주의 맡긴 몫은 그대로(맡길 수 있는 돈은 전부 센다); 그 국립은행에서 300을 빌린 플레이어 회사도 같다
#[test] fn a_player_spike_moves_the_year_by_one_capped_week()  // 가장 큰 집단의 맡길 수 있는 돈의 열 배를 51주째 넣고 1주째 뺀다: 다음 해 수치는 그것이 없을 때보다 최대 (상한을 둔 그 주의 몫 − 없을 때의 몫) / 52(올림)만큼 높다
#[test] fn the_player_never_lowers_the_figure()                // 맡길 수 있는 돈이 크고 보관 예금이 없는 플레이어 회사: 수치는 집단들만의 값과 같다
#[test] fn player_alone_adds_nothing()                         // 맡길 수 있는 집단이 없는 국가: 플레이어가 무엇을 두든 맡긴 몫 0(상한이 0)
#[test] fn full_national_credibility_halves_the_spread()       // 액면 5200, 재정 신용도 0.5, national 1.0: 주간 발생 6 (4 + weekly_spread(5200, 25) = 2), national 0이면 9
#[test] fn coin_and_fiscal_credibility_read_no_custody()       // 손으로 옮긴 청구권만 다른 두 세계: 다음 새해의 주화 신뢰도, 보너스, 재정 점수, 재정 신용도가 같다
#[test] fn an_overdue_national_loan_takes_the_groups_claim_first() // 시설이 국립은행에 유예를 넘긴 빚 300이 있고 그 집단의 청구권이 500: 청구권 200, 지갑 +300, 대출 행 없어짐, 시설은 압류되지 않음. 청구권이 100이면: 청구권 0, 대출 200, 시설은 지금처럼 압류됨. 민간은행의 연체 대출은 청구권을 건드리지 않음; 그 집단의 상인 행도 같고 그 화물은 압류되지 않는다; 그 집단이 다른 국가에 둔 청구권은 그대로 둔다
#[test] fn a_claim_at_another_nation_goes_home()               // 집단의 노드가 국가를 바꾼다: 그 주에 청구권 전부가 빠지고, 빌 때까지 새 국가에 넣지 않는다
#[test] fn the_spread_uses_the_new_figure_from_week_one()      // D0: 첫 주의 국채 이자는 그 새해에 받은 수치를 쓴다
#[test] fn claims_are_saved_and_loaded()                       // 턴 사이 저장에서 이어 간 실행이 끊김 없는 실행과 같다; 버전 6 저장은 집단 청구권 없이 읽힌다
#[test] fn every_group_is_visited_each_week()                  // 청구권이 목표를 넘고 남는 돈이 없어 `depositors`에 없는 집단: 그 주에 차액을 뺀다; 52주 정기예금이 없는 설정에서도 같다
#[test] fn a_group_that_may_no_longer_entrust_takes_its_claim_out() // 청구권이 있는 집단에 `blocks_new_business`가 켜짐: 그 주에 청구권 전부를 뺀다
#[test] fn a_save_with_a_bad_claim_is_refused()                // 음수 청구권, 범위를 벗어난 국가 번호의 청구권, 음수 플레이어 예금, 집단 표보다 짧은 청구권 열: 각각 불러오지 못한다
#[test] fn custody_config_out_of_range_is_refused()            // 완전 수익률 0, 이탈 0과 1001, 경감 −1과 1001: 각각 불러오지 못한다
```

- [ ] **4단계:** 실행해 실패를 본다. 청구권, 옮기기, 집계, 매년 단계, 경감, 상계를 구현하고 4a 테스트 셋을 고쳐 쓴다. 게이트, 보고서. 패키지와 함께 커밋한다.

### 작업 2: 표준 주화, 주화 품질, 환율

**목표:** 각 대륙의 표준 주화를 정하고, 그 화폐가 얼마나 좋은지 재고, 잃어버린 신뢰가 환율에 드러나게 한다. 표준 주화, 주화 품질, 통화 신뢰가 해마다 한 번 확정되고, 환율이 순도를 빼고 통화 신뢰에 대한 물가 지수를 쓰면 끝난다.

명세: S1–S5, S3b.

**파일:**
- 생성: `economy/standard_coin.rs`
- 수정: `economy/currency.rs`, `economy/currency_system.rs`, `economy/coinage.rs`(`ledger_hoarded` 열, 모두 0), `economy/coinage_system.rs`, `economy/credibility_math.rs`
- 테스트: `tests/credibility_standard.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn quality(rows: &[(i64 /*circulating*/, i64 /*fineness ratio, bonus left out*/)]) -> i64;   // 가중 평균; 유통 주화가 없으면 1000
pub fn premium(value: i64, quality: i64) -> i64;                          // (value × 1000 / quality).max(1000)
// standard_coin.rs
pub fn refresh_standard(world: &mut WorldState, config: &SimulationConfig); // S1, S2, S3, S3b와 H5의 위험 가산 표시; 그해의 마지막 주조 단계 (S3a); StandardCoinChanged를 공표한다
pub struct StandardCoinChanged { pub continent: i32, pub issuer: i32, pub fineness: i32, pub year: i32 }
// currency.rs
pub fn trust(rows: &[(i64 /*circulating*/, i64 /*issuer's coin credibility*/)]) -> i64;   // credibility_math.rs; 가중 평균, 1000으로 상한; 유통 주화가 없으면 1000
pub fn update_rates(state: &mut CurrencyState, trust: &[i64]);          // 유효 지수 = price_index × 1000 / trust, 원시값을 i128로 계산; 환율 = average(유효 지수) / 유효 지수. trust는 `credibility.coin_floor_permille` 아래로 내려가지 않고 설정 로더가 1 미만의 하한을 거절하므로, trust 때문에 0으로 나누는 일은 없다; 물가지수 0은 오늘의 코드가 다루는 대로 다룬다. 트레이트, 초기화, `economy/currency_system.rs`의 호출이 같은 인자를 받는다. 새해에 고정한 통화 신뢰는 다음 환율 갱신부터 쓴다
```

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn quality_is_the_weighted_value()          { /* (600, 1.0), (400, 0.72) → 0.888 */ }
#[test] fn empty_circulation_has_quality_one()
#[test] fn quality_leaves_the_bonus_out()            // 모든 행이 표준 순도이고 한 발행국의 가산점이 0.1: 주화 품질 1.0
#[test] fn premium_never_under_one()                { /* value 0.72, quality 0.888 → 1.0; value 1.0, quality 0.9 → 1.111 */ }
#[test] fn standard_starts_at_the_lowest_numbered_nation()
#[test] fn standard_needs_a_minimum_share()         // 가치 1.1에 유통 주화의 4%인 행은 선택되지 않는다
#[test] fn standard_changes_only_past_the_margin()  // 경쟁 행의 가치가 40‰ 높으면 변화 없음; 60‰ 높으면 변화와 이벤트
#[test] fn trust_is_the_weighted_credibility()     { /* (600, 1.0), (400, 0.5) → 0.8; (100, 1.1) → 1.0 */ }
#[test] fn lost_trust_weakens_the_exchange_rate()   // 대륙 둘, 물가지수 둘 다 1.0, 통화 신뢰 1.0과 0.8 → 환율 1.125와 0.9
#[test] fn fineness_alone_does_not_move_the_rate()  // 순도 900인 행인데 발행국의 주화 신뢰도는 1.0, 주화 수 같음: 환율 불변
#[test] fn full_trust_leaves_rates_as_before()      // 물가지수 1.0과 2.0, 둘 다 양수, 두 대륙의 통화 신뢰가 같음: 1.0이면 원시 환율은 98304와 49152로 4c 이전 공식과 정확히 같다; 0.7이면 각 원시 환율은 테스트가 `Fx` 나눗셈과 같은 반올림으로 직접 계산한 정수 몫 average(유효 지수) / 유효 지수와 같다(98304와 49151)
#[test] fn nationless_continent_has_quality_one()
#[test] fn trust_never_reaches_zero()               // 유통 발행국이 있는 두 대륙, 모든 기본값이 하한이고 모든 가산점 0, 물가지수 1.0과 3.0: 통화 신뢰는 둘 다 400, 유효 원시 지수는 163840과 491520, 평균 327680, 원시 환율 131072와 43690이며 각각 테스트가 직접 계산한 정수 몫과 같다. 기본값 400에 가산점 5이면 통화 신뢰는 405. 물가지수 0은 오늘처럼 환율 0을 준다. 환율 × 유효 지수의 곱은 반올림으로 달라지며(327680과 327675) 비교하지 않는다
#[test] fn standard_and_quality_hold_for_the_year() // 한 행의 `ledger_hoarded`를 연중에 손으로 바꿈(작업 4는 아직 없다): 둘 다 움직이지 않는다
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 2A: 비상 지출

> **[사용자 12-14]** 패키지 C2는 작업 2A와 3을 한 커밋으로 만든다.

**목표:** 순도 인하에 이유가 생기도록 실제 재정 수요를 만든다. 국가가 청구서를 치러야 하는 전쟁과 재해가 그것이다. 비상 사태가 확률로 시작해 그 햇수만큼 이어지고, 매주 청구서가 초과분, 국채, 지갑의 순서로 치러지고 남은 금액은 버려지고 기록되며, 국가가 청구서마다 미리 금속을 내놓고 판 대금이 일반 돈으로 지갑에 들어오면 끝난다.

명세: X1–X6, X3a.

**파일:**
- 생성: `economy/emergency.rs`
- 수정: `economy/coinage_system.rs` (매년의 추첨), `economy/metal_purchases.rs` (중지), `agents/credit_system.rs` (매각), `agents/state_spending.rs` (순서), 시스템 등록, 설정 파일, `tests/common/credibility.rs`
- 테스트: `tests/credibility_emergency.rs`

**인터페이스:**
- 제공:

```rust
// emergency.rs
pub const EMERGENCY_STREAM: &str = "economy.emergency";
pub fn weekly_bill(target: i64, cost: i64) -> i64;                              // target × cost / 52_000, 천분율인 cost, 한 번만 내림
pub fn split_bill(bill: i64, excess: i64, room: i64, wallet: i64) -> (i64, i64, i64, i64);
//   (초과분에서, 국채에서, 목표 아래로 내려가는 지갑에서, 지급하지 못한 몫); excess와 room은 max(_, 0)으로 취한다;
//   excess는 그때의 지갑 초과분이며 금속과 세공품을 팔아 받은 주화를 포함한다: 그것은 일반 지갑 돈이다 [사용자 12-13d];
//   지갑 지급 <= wallet − 초과분 지급; 네 부분의 합은 bill
pub fn offer_metal(ctx: &mut SimContext, nation: usize, next_bill: i64);   // X3a, 한 주의 청구서 뒤와 추첨 때 한 번. 평가(par)로 V = max(next_bill − excess, 0)어치이며, excess는 지금의 지갑 지출 가능 초과분을 부호를 살려, 예금을 빼고 본 것이다: 지갑이 목표보다 40 모자라고 청구서가 300이면 340이다 [사용자 12-13e]. 단위 [제안]: 각 금속은 그 bullion의 `emergency.bullion_sale_permille`로 내림해 상한을 둔다(10단위 미만이면 상한은 0); 4b의 `metal_for(V, capped solith, capped argen, pars)`가 V 이하어치의 두 수량을 준다; 그 가치가 V보다 적고 상한 안에 단위가 남아 있는 동안 평가가 낮은 금속부터 한 단위씩 더한다. V = 340이고 상한이 (10, 10), (30, 10), (10, 1)이면 (1, 3), (2, 2), (3, 1)이며 340, 360, 380어치다. 이것은 4m `offer_bullion_lots`로 나가고, 그 함수는 시장이 받은 양을 돌려준다. 거절된 단위는 bullion에 남는다. 세공품 [사용자 12-13f]: 상한을 적용한 단위의 가치가 V보다 적을 때에만 `treasure::offer(Holder::Crown(nation), V − their par value)`를 부르며, 4m W6 그대로다(은기, 다음에 장신구, 낮은 등급부터, 시장 가격으로 평가, 값을 덮을 때까지이므로 많아야 한 개를 넘긴다). 자리가 없던 금속은 세공품으로 대신하지 않는다. 마지막 청구서 뒤에는 아무것도 내놓지 않고, 한 주의 매물을 낸 뒤에는 그 주에 더 내놓지 않는다
// economy/metal_purchases.rs (플랜 4m): purchases_suspended(world, nation)은 이제 `in_emergency_this_week`를 돌려준다
// Credibility는 매각 주화를 따로 세지 않는다. 그 해의 수입은 4m `Coinage::sale_proceeds`가 오른 만큼이며 뷰가 읽는다
pub fn draw_emergencies(ctx: &mut SimContext, year: i32);   // X1, 새해에 신뢰도보다 먼저; EmergencyStarted를 공표하고 첫 청구서를 위한 첫 매물을 내놓는다. 구매는 다음 주 생산부터 중단되고, 첫 청구서는 추첨 다음 주에 온다
pub fn pay_emergency_bills(ctx: &mut SimContext);                              // X2–X4, 표시가 선 국가마다 매주, 조폐국의 입찰과 일반 국가 지출보다 먼저: 팔리지 않은 것에 대해 4m `withdraw_bullion_lots`(먼저 정산한다)와 `treasure::take_back`, 청구서, 그다음 다음 청구서를 위한 `offer_metal`; 마지막 청구서와 함께 EmergencyEnded를 공표하고 아무것도 내놓지 않는다
pub struct EmergencyStarted { pub nation: i32, pub kind: u8, pub year: i32 }
pub struct EmergencyEnded { pub nation: i32, pub kind: u8, pub year: i32 }
// tests/common/credibility.rs
pub fn start_emergency(sim: &mut Simulation, nation: usize, weeks: i32);       // 테스트 준비: kind를 1로, weeks_left를 설정한다
```

- 국채 부분은 `sell_state_bonds`가 쓰는 호출(`BankReserve(nation)`으로의 `raise`)로 조달한다. 국채의 상환 처리는 하지 않으며, 그것은 그 주 뒤쪽의 신용 시스템에 남는다. 매각이 조달하지 못한 몫은 지갑 부분으로 넘어간다. 신용 경색 때와 지난주의 `Credibility::behind_now`가 서 있을 때 room은 0으로 센다. 이번 주의 연체는 청구서 뒤에야 알 수 있고, 신용 시스템 자신의 `state_behind`는 그 주 뒤쪽에서 다시 만들어지므로 여기서 읽지 않는다. 지급되는 세 부분은 모두 `transfer_to_nation_town_wages`로 나가고, 청구서의 각 부분은 실제로 이루어진 이체로 장부에 올린다. 매물은 청구서 직후에 내놓는다. 그 주의 일반 지출과 국채 상환은 그 뒤에 오며 매물이 계산에 넣은 주화를 가져갈 수 있다. 그러면 다음 청구서의 그 몫은 국채나 지갑으로 넘어가고, 매물은 보충하지 않는다(명세 X3a).
- 국가별 통계: 초과분에서, 국채에서, 지갑에서 지급한 비상 지출과 지급하지 못한 몫; 금속과 세공품을 팔아 받은 주화; 판 solith, argen, 세공품(모두 누적).
- 내놓은 귀금속은 그 국가의 로트이며 `bullion`과 따로 4m의 `Coinage::offered`에 비친다. 소유권은 4m의 `settle_sovereign_sales`가, 주화는 `nation_sale_paid`가 장부에 올린다. 그 주에 팔리지 않은 로트는 청구서 전에 거두고 청구서 뒤에 새 매물이 따른다. 마지막 청구서와 함께 팔리지 않은 귀금속과 왕실 세공품의 모든 로트를 거두고 아무것도 내놓지 않는다. 그래서 4m의 금속 항등식은 비상사태가 진행 중이든 아니든 매 새해에 성립한다.
- `should_debase_in_emergency`(작업 3)에는 귀금속 + 내놓은 몫을 평가(par)로 친 값을 준다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn bill_examples()               { assert_eq!(weekly_bill(52_000, 300), 300); }
#[test] fn split_examples() {
    assert_eq!(split_bill(300, 500, 0, 900), (300, 0, 0, 0));
    assert_eq!(split_bill(300, 100, 500, 900), (100, 200, 0, 0));
    assert_eq!(split_bill(300, 250, 500, 900), (250, 50, 0, 0));
    assert_eq!(split_bill(300, 100, 50, 900), (100, 50, 150, 0));
    assert_eq!(split_bill(300, -40, 0, 120), (0, 0, 120, 180));
    assert_eq!(split_bill(300, 0, 500, 250), (0, 300, 0, 0));
    assert_eq!(split_bill(300, 0, 0, 0), (0, 0, 0, 300));
}
#[test] fn rich_nation_pays_from_excess_and_sells_no_bond()
#[test] fn the_state_never_spends_a_groups_claim()             // 작업 1A의 청구권이 보관 예금에 있고 지갑이 빈 채 비상 청구서: 모든 청구권과 보관 예금의 주화가 그대로다 (작업 1A에는 아직 비상 청구서가 없어 여기로 옮겼다)
#[test] fn bonds_are_sold_before_the_wallet_goes_under_target()   // 비축 금속과 왕실 보물은 0
#[test] fn nation_sells_bullion_before_it_sells_bonds()       // 주간 청구서 300, 지갑은 목표와 같고, 청구서 100주치 값의 비축 금속, 수도의 가격을 평가(par)로 설정, 시장 수수료 0, 모든 로트를 다음 주 Markets 단계에서 사 가는 자금 있는 구매자: 추첨이 솔리스 3을 내놓는다; 청구서가 나가는 첫 8주마다 청구서 전의 지갑 초과분은 300이고, 청구서는 (300, 0, 0, 0)이며, 그 뒤에 3의 새 매물이 따르고 국채는 팔리지 않는다; 여덟째 뒤 `sold`는 24, `sale_proceeds`는 2,400 픽스처는 초과분을 움직일 수 있는 것을 고정한다: 솔리스만, 지갑 목표 고정, 세금과 다른 수입 0, 경로에 여유 없음(주조 없음), 재주조 없음, 다른 차입 없음, 치를 상환 없음. 재고는 정해진 시점에 읽는다: 여덟 번째 청구서와 그 매물 뒤에 bullion은 273, offered는 3이다.
#[test] fn receipts_are_plain_wallet_money()                  // 목표와 지갑 100, 매각으로 60을 받음, 픽스처가 넣은 청구서 40(이 목표에서 `weekly_bill`은 0이 된다): 청구서는 (40, 0, 0, 0)이고 지갑은 120이 된다; 그 주의 일반 국가 지출은 다른 어떤 20 주화와 마찬가지로 초과분 20에서 시작한다; 청구서의 어떤 수치도 금속을 가리키지 않으며 그 해의 수입은 60으로 읽힌다
#[test] fn no_buyer_sends_the_bill_to_bonds()                 // 시장에 구매자가 없는 같은 국가: 여유가 있는 동안 모든 청구서는 (0, 300, 0, 0)이고, 로트는 매주 돌아왔다가 다시 나가며, 비축 금속과 `sold`는 그대로 솔리스 300에 매물 3일 때: 로트가 서 있는 동안 bullion은 297, 거둔 직후 300, 새 매물 뒤 297이다. bullion + offered는 매번 300이다.
#[test] fn offer_restores_a_wallet_under_its_target()          // 솔리스만, par 100, 비축 금속 넉넉, 다음 청구서 300: 지갑이 목표보다 40 모자라면 솔리스 4를 내놓는다(400어치, 340을 메우는 가장 적은 정수 단위); 초과분이 0이면 3; 초과분이 300 이상이면 0   [사용자 12-13e]; 두 금속이 평가 100과 80이고 상한이 (10, 10), (30, 10), (10, 1)이면 340에 대한 단위는 (1, 3), (2, 2), (3, 1)이다
#[test] fn spending_after_the_offer_can_leave_a_bill_short()   // 청구서 뒤 초과분이 300이고 다음 청구서가 300: 솔리스 100을 쥐고 있어도 아무것도 내놓지 않는다; 이어서 픽스처가 일반 지출로 15를 쓴다; 다음 주 청구서는 여유가 있으면 (285, 15, 0, 0), 없으면 (285, 0, 15, 0)이며, 그 사이에 두 번째 매물은 없었다
#[test] fn full_market_does_not_send_pieces()                  // V = 340, 솔리스 4를 골랐고 수도 셀의 여유는 2, 왕실은 은기를 보유: 2가 진열되고(200어치) 2는 bullion에 남으며, 세공품은 내놓지 않고 그 주에 더 내놓는 것도 없다; 다른 주화가 없으면 다음 청구서는 모자란 몫을 국채에서 가져온다   [사용자 12-13f]
#[test] fn pieces_cover_only_what_bullion_lacks()               // 지갑이 목표보다 2,000 모자라고 청구서가 300(V = 2,300), 솔리스 100과 아르젠 100: 10과 10을 내놓고(1,800어치) 세공품에 500을 요구한다: 가장 낮은 등급의 은기부터, 시장 가격으로, 500을 덮을 때까지; 각 금속이 9단위이면 비축 금속은 내놓지 않고 세공품에 2,300을 요구한다   [사용자 12-13f]
#[test] fn emergency_drawn_at_the_mint_suspends_purchases_from_the_next_week()   // 그 국가의 광산이 생산했고 같은 Finance 단계 뒤쪽에서 조폐국이 입찰하는 주에 추첨: 그 주의 선매는 그대로이고 입찰도 이루어진다; 다음 주부터는 아무것도 가져가거나 입찰하지 않는다; 첫 청구서는 추첨 다음 주에 치른다
#[test] fn arrears_block_the_bond_part_from_the_next_week()   // 5주의 상환 처리에서 연체: 5주의 청구서는 아직 국채를 팔 수 있었고, 6주의 국채 부분은 0; 그 주들마다 국채는 한 번만 상환 처리된다
#[test] fn bullion_offer_is_capped_at_a_tenth_a_week()        // solith 비축 1,000, 값 500 단위의 청구서: 100을 내놓는다
#[test] fn crown_pieces_are_offered_when_bullion_is_short()
#[test] fn unsold_metal_returns_to_the_reserve()              // 구매자 없음: 한 주 뒤 비축 금속과 `sold`는 불변
#[test] fn partly_sold_offer_reaches_the_wallet_once()        // 10단위를 내놓고 4가 팔림: 지갑과 `sale_proceeds`는 4에 대해 파는 쪽이 받은 만큼 한 번 오른다; 다음 청구서 전에 6이 비축 금속으로 돌아온다; 청구서의 네 부분을 더하면 청구서와 같다
#[test] fn offered_bullion_is_not_minted_or_recoined()        // 새해를 넘겨 서 있는 매물: 조폐와 재주조는 비축 금속만 쓴다; 그 새해에 4m의 assert_metal_identity
#[test] fn unsold_lots_return_when_the_emergency_ends()       // 마지막 주에 비축 금속과 왕실 세공품이 매물로 있음: 마지막 청구서 뒤 offered는 0이고, 세공품은 왕실 재고로 돌아오며, 시장에 새 매물은 없다; 그 주 뒤쪽의 조폐국 입찰은 이루어지지 않고 다음 주의 입찰은 이루어진다
#[test] fn crown_pieces_sold_reach_the_wallet_once()          // 세공품 3점이 팔림: 왕실 재고 − 3, 지갑은 각 점에 대해 파는 쪽이 받은 만큼 오르고, 비축 금속 카운터는 움직이지 않는다
#[test] fn offers_and_bills_are_saved_and_loaded()            // 저장이 일어나는 유일한 자리인 턴과 턴 사이에 저장: 첫 체결 전, 부분 체결 뒤, 청구서와 그 새 매물 뒤, 새해에 걸쳐, 비상사태의 마지막 주 뒤, 그리고 표시가 weeks_left > 0과 다른 추첨 주의 끝: 이어 간 실행은 로트, cost, carry, 지갑, sale_proceeds, 표시, 분개, 4m의 두 항등식, 청구서의 네 부분 모두에서 끊기지 않은 실행과 같다; 그 모든 저장에서 4m의 대기열은 비어 있다
#[test] fn nation_in_an_emergency_buys_no_metal()             // 추첨 다음 주부터 마지막 청구서의 주까지 선매도, 입찰도, 상시 매입도 없다; 그다음 주에 다시 시작한다
#[test] fn blocked_sale_sends_the_bill_to_the_wallet()        // 지난주의 `behind_now`가 섬: 국채 부분은 0
#[test] fn bill_reaches_the_towns_and_conserves_coins()       // 도시의 임금 현금이 지급한 만큼 늘어난다; assert_conserved
#[test] fn emergency_ends_after_its_weeks_and_publishes_both_events()
#[test] fn no_second_emergency_while_one_lasts()              // 마지막 청구서가 첫 주에 걸린 새해에도: 거기서는 추첨이 없고, 그다음 새해에는 추첨할 수 있다
#[test] fn draws_use_their_own_stream()                       // 같은 시드, emergency.chance 0 대 50: 첫 해 동안 다른 모든 스트림의 추첨은 같다
#[test] fn sound_nation_survives_an_emergency_without_debasing()   // 지갑이 가득하고 부채 없음, 3년: 순도는 1000으로 유지된다 (작업 3이 만들어진 뒤에 사용한다; 그 전에는 deficit_years == 0만 확인한다)
#[test] fn poor_nation_reaches_deficit_years_and_a_rising_debt()  // 빈 지갑, 비축 금속과 왕실 보물 없음, 국채를 살 돈을 준 테스트 구매자를 두고 start_emergency: 두 번의 연말마다 스냅샷이 적자를 보이므로 deficit_years == 2이고, 원금이 매주 상환되었는데도 둘째 스냅샷의 부채 비율이 시작 때보다 높다
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다(시드 1, 2, 3으로 30년 동안 비상사태가 얼마나 자주 시작되는지 포함). 커밋한다.

### 작업 3: 순도 인하와 다시 찍기

**목표:** 재정이 어려운 국가가 추가 주화를 얻으려고 주화의 순도를 낮출 수 있게 하되, 주화 신뢰도에 오래가는 대가를 치르게 한다. 순도 인하가 D1의 조건에서만 일어나고 하한 아래로는 내려가지 않으며, 옛 주화의 일부가 해마다 다시 찍혀 지갑으로 들어가고, 모든 단계 뒤에 공급 항등식이 성립하면 끝난다.

명세: D0–D8, D1a.

**파일:**
- 생성: `economy/debasement.rs`
- 수정: `economy/coinage_system.rs`, `economy/coinage.rs`, `economy/credibility_math.rs`, `tests/common/credibility.rs`
- 테스트: `tests/credibility_debasement.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn should_debase(deficit_years: i32, debt_ratio: i64, limit_is_zero: bool, last_year_deep: bool, need_years: i32) -> bool;
pub fn should_debase_in_emergency(deficit_years: i32, debt_ratio: i64, bullion_value: i64, weekly_bill: i64, need_debt: i64) -> bool;
//   D1a: deficit_years >= 1 && debt_ratio >= need_debt && bullion_value < weekly_bill; `decide`는 `in_emergency_this_week`가 선 국가에 이것을 쓰고, 아니면 should_debase를 쓴다. 그래서 추첨된 새해는 D1로 결정하고 [사용자 12-13e], 첫 주에 마지막 청구서가 걸린 새해는 D1a로 결정한다
//   deficit_years >= need_years && (debt_ratio >= 900 || (limit_is_zero && last_year_deep))
pub fn extra_pieces(coins: i64, old_fineness: i32, new_fineness: i32) -> i64;   // coins × old / new − coins, 내림
pub fn metal_budget(share: i64, fineness: i32, standard: i32) -> i64;           // D2: share × fineness / standard, 내림
pub fn coins_for_metal(metal_value: i64, fineness: i32, standard: i32) -> i64;  // D2: metal_value × standard / fineness, 내림
// debasement.rs
pub fn decide(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D1, D1a, D7; 가산점을 0으로 만들고(V4) 주화 신뢰도 기본값을 즉시 낮춘다(V2)
pub fn remint(world: &mut WorldState, config: &SimulationConfig, year: i32);    // D3, D6; 순도를 낮춘 해에는 500‰, 그 뒤에는 200‰
pub struct Debased { pub nation: i32, pub old_fineness: i32, pub new_fineness: i32, pub year: i32 }
// tests/common/credibility.rs
pub fn assert_supply_accounts(sim: &Simulation, what: &str);  // D4: 대륙별로 공급량 == 시작 + standard_minted + extra_pieces
pub fn press_nation(sim: &mut Simulation, nation: usize);     // 새해 직전 마지막 주를 위한 테스트 준비. 시스템은 여기서 추가하지 않는다: `testing` 기능 아래의 모듈이 시뮬레이션을 만들 때 Finance 시스템 하나를 신용 시스템(`LATE + 28`) 뒤에 넣으므로, 그 주의 스냅숏(`finish_turn`에서 남긴다)은 이것이 남긴 상태를 본다(파이프라인은 `pub(crate)`이고, 두 번 등록한 시스템 id는 거절된다). `press_nation`은 그것을 무장시킬 뿐이다: `context_mut`으로 테스트 서비스에 대기 국가를 두고, 시스템은 같은 주에 그것을 한 번 가져간다. 다음 턴의 명령은 넣지 않는다. 그 시스템 안에서: 비상사태가 없으면 3년짜리를 시작한다(그 주의 표시는 이미 고정되었으므로 새해의 주는 표시가 선 채 156주를 남기고 시작한다). 비상사태가 돌고 있으면 건드리지 않고, 마지막 청구서 뒤에는 지금 주를 다시 고정하지 않고 재무장한다. 그 국가의 팔리지 않은 매물을 거두고, 주간 상한이 없는 4m 자체의 호출로 bullion 전부와 왕실 세공품을 시장에 내놓은 뒤, 자금·수레 공간·시장 공간이 있는 현지 테스트 구매자가 0보다 큰 가격으로 곧바로 사게 한다. 그 셀에 다른 로트는 없고, 공간이 모자라면 여러 번에 나눠 산다. 대기열을 정산하고, 판매 대금과 지갑의 나머지를 분개장 이체로 내보내 기말 초과분을 0 아래로 만들며, 국가 부채를 한도의 600‰로 둔다. 카운터는 두지 않는다: `update_credibility`가 스스로 `deficit_years`를 올린다. D1a가 읽을 것을 단언한다: 0보다 큰 주간 청구서, 0 아래의 기말 초과분, 부채 비율 600, bullion + offered의 가치 0, 그리고 4m의 두 항등식. 한 번의 호출은 한 번의 새해에 D1a를 참으로 만든다. 여러 번이 필요한 테스트는 매번 앞서 부른다
```

- `CoinageSystem`은 D0의 순서로 매년 단계를 실행한다. 4b의 주조는 `standard_minted`에 더한다. 표준 순도보다 낮은 국가는 `metal_for(metal_budget(share, fineness, standard), ..)`로 금속을 고르고 `coins_for_metal(고른 단위들의 액면(par) 값, fineness, standard)`만큼 주조하며, 자기 몫을 넘지 않는다(D2). 긴 테스트에서 4b의 `assert_on_or_under_path`는 `assert_supply_accounts`와 "표준 주조는 여유분 안에서만"으로 대체한다. 긴 테스트는 주조마다, 대륙별로, 따로 다음도 단언한다: Δ standard_minted <= max(단계 뒤의 경로 목표 − 주조 전 공급, 0), 그리고 Δ 공급 == Δ standard_minted + Δ extra_pieces. 누적 항등식만으로는 경로를 넘는 표준 주조를 받아들이게 된다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn extra_pieces_examples()          { assert_eq!(extra_pieces(1000, 1000, 900), 111); assert_eq!(extra_pieces(1000, 900, 800), 125); assert_eq!(extra_pieces(5, 1000, 900), 0); }
#[test] fn debased_share_uses_less_metal()  { assert_eq!(metal_budget(100, 900, 1000), 90); assert_eq!(metal_budget(7, 900, 1000), 6); }
#[test] fn debased_coins_are_backed_by_the_metal_chosen() { assert_eq!(coins_for_metal(90, 900, 1000), 100); assert_eq!(coins_for_metal(80, 900, 1000), 88); assert_eq!(coins_for_metal(0, 900, 1000), 0); assert_eq!(coins_for_metal(100, 1000, 1000), 100); }
#[test] fn debased_mint_issues_only_what_its_metal_backs()   // 순도 900에 몫 100인 국가: solith(par 100)만 가지면 0을 주조하고 비축 금속은 불변; solith 1개와 argen 1개를 가지면 argen을 찍어 88을 주조한다
#[test] fn debase_rule_examples()           // (2, 900, false, false, 2) → true; (1, 1000, ..) → false; (2, 899, false, true, 2) → false; (2, 0, true, true, 2) → true; (2, 0, true, false, 2) → false
#[test] fn emergency_rule_examples()        // (1, 500, 0, 300, 500) → true; (0, 1000, 0, 300, 500) → false; (1, 499, 0, 300, 500) → false; (1, 900, 300, 300, 500) → false; (1, 900, 299, 300, 500) → true
#[test] fn pressed_nation_debases_after_one_deficit_year()   // press_nation: 첫 새해에 순도 1000 → 900, Debased가 한 번 공표된다
#[test] fn emergency_drawn_at_a_new_year_does_not_debase_that_year()   // 적자 1년, 부채 600‰, 금속 없음, 그리고 이번 새해의 단계에서 추첨된 비상사태: D1이 거짓이므로 순도는 1000에 머문다; 다른 것을 바꾸지 않으면 다음 새해에 900으로 떨어진다   [사용자 12-13e]
#[test] fn nation_with_metal_to_sell_does_not_debase()       // 같은 국가가 평가(par)로 청구서 100주치 값의 비축 금속을 가짐: 첫 새해에 순도 1000
#[test] fn outside_an_emergency_two_deficit_years_are_needed() // 비상사태 없음; 두 번의 새해마다 그 전에 픽스처가 지갑을 비우고 국채를 한도의 900‰로 두며, 테스트는 둘 다 스냅샷에서 읽는다: 첫 새해에는 변화 없고 두 번째 새해에 한 단계
#[test] fn sound_nation_never_debases()                      // 30년, 몰아붙이지 않음: 모든 순도가 1000으로 유지된다 (시드 1; 도움 없이 순도를 낮추면 보고하고 준비 단계에서 지갑을 보충한다)
#[test] fn no_debasement_below_the_floor()                   // 8번의 새해마다 그 전에 press_nation(앞의 것이 끝났으면 새 비상사태를 시작한다): 순도 900, 800, 700, 600, 500, 400, 400, 400. 결정마다 그 전에 테스트는 표시, 1년 이상의 적자 연도, 부채 비율 600, 0보다 큰 청구서에 못 미치는 금속 보유를 읽는다. 부채 600‰에서는 일반 규칙이 거짓이므로 모든 단계는 비상 규칙의 것이며, 3년짜리 비상사태 하나는 그런 새해를 세 번 주므로 그것만으로는 700에서 멈춘다. 픽스처는 아직 돌고 있는 비상사태를 덮어쓰지 않는다; 2단위가 매물로, 8단위가 bullion에 있으면 2를 거두고 10을 모두 팔아 `sold`는 10 오른다
#[test] fn remint_pays_the_extra_into_the_wallet()           // 자국 행 10_000 유통, 순도 1000, 올해 900으로 인하: 5_000 회수(500‰), 지갑 +555, 새 행 +5_555, 옛 행 −5_000; 이듬해 1_000(5_000의 200‰), 지갑 +111
#[test] fn remint_skips_hoarded_coins()                      // 같은 행인데 전부 비축: 회수 0, 지갑 불변
#[test] fn remint_leaves_other_nations_rows_alone()
#[test] fn supply_passes_the_path_only_by_extra_pieces()     // 몰린 국가 하나로 10년: 매년 assert_supply_accounts
#[test] fn nobody_mints_standard_coin_over_the_path()        // 공급량 > 목표인 동안: standard_minted 불변, 주조로 비축 금속이 줄어드는 국가는 없다
#[test] fn debasement_drops_the_bonus_and_the_base_at_once() // 가산점 0.1, 기본값 1.0, 900으로 한 단계: 그 새해에 가산점 0, 기본값 0.8, debased_this_year가 서며, 같은 새해의 다시 찍기가 이득을 주기 전이다; 재정 신용도는 그 단계 자체로는 변하지 않는다
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다(몰린 국가 스크립트로 `coinage_report` 포함). 커밋한다.

### 작업 4: 비축

> **[사용자 12-14]** 패키지 C3은 작업 4와 5를 한 커밋으로 만든다.

**목표:** 화폐가 나빠질 때 가계와 플레이어가 좋은 주화를 유통에서 빼 두게 하고, 그것을 값이 있는 거래로 만든다. 비축이 자기 계정에 놓이고(주화 보존에는 세고 화폐 총량에서는 뺀다), 가계가 저축하기 전에 비축하며, 플레이어가 그해의 프리미엄에 수수료와 위험 가산을 더한 값으로 거래 은행에서 사고팔면 끝난다.

명세: H1–H6. 나눌 수 있다. 가계(Codex)와 플레이어의 명령(Claude)으로 나누고, `economy/hoards.rs`는 통합자의 몫이다.

**파일:**
- 생성: `economy/hoards.rs`, `commands/hoard.rs`
- 수정: `stats/account.rs`, `stats/save.rs`, `stats/save/validation.rs`, `economy/coinage.rs`, `economy/coinage_system.rs`, `agents/finance_system.rs`, `agents/ledger.rs` (보존 총량), `commands/player_command.rs`, `tests/common/credibility.rs`
- 테스트: `tests/credibility_hoards.rs`

**인터페이스:**
- 제공:

```rust
// hoards.rs
pub fn idle_money(world: &WorldState, config: &SimulationConfig, node: i32) -> i64;      // (가계의 현금 − bond_keep_weeks × desired).max(0)
pub fn household_hoarding(world: &mut WorldState, config: &SimulationConfig);            // H2–H4, 매주, 4a의 가계 정기예금과 펀드 투자보다 먼저
pub fn hoard_in(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;  // 저널 이체 + ledger_hoarded += ; 행의 유통 주화로 상한
pub fn hoard_out(world: &mut WorldState, from: Account, to: Account, continent: i32, row: (i32, i32), coins: i64) -> i64;
pub struct PlayerHoards { continent: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }   // "economy.player_hoards", 버전 1
pub struct HouseholdHoards { node: Vec<i32>, issuer: Vec<i32>, fineness: Vec<i32>, coins: Vec<i64> }     // "economy.household_hoards", 버전 1
// 명령
PlayerCommand::BuyHoard { bank: i32, coins: i64 }                                   // 그 대륙의 표준 주화
PlayerCommand::SellHoard { bank: i32, issuer: i32, fineness: i32, coins: i64 }
// tests/common/credibility.rs
pub fn assert_hoard_identity(sim: &Simulation, what: &str);   // H1a: 대륙별로 Σ ledger_hoarded == Σ 비축 계좌 잔액 == Σ 보유분
```

- `BuyHoard`는 플레이어 노드의 무역은행 지점에서 이루어진다. 가격 = coins × 웃돈 × (`risk_markup[continent]`가 켜져 있으면 1 + 위험 가산), 둘 다 그해에는 고정; 수수료 = 가격 × 수수료 퍼밀. 다음 경우 통째로 거절한다. 행의 유통 주화가 coins보다 적을 때, coins가 은행의 자유 자본에 `hoard.bank_share_permille`을 곱한 값에서 이번 주에 이미 판 양을 뺀 값보다 클 때, 플레이어가 지불할 수 없을 때. 이체: `Player → Group(bank)`로 가격 + 수수료; 이어서 `hoard_in(Group(bank) → PlayerHoard)`.
- `SellHoard`: 은행의 자유 자본이 지급액보다 적으면 통째로 거절한다. 이체: `hoard_out(PlayerHoard → Group(bank))`; 이어서 `Group(bank) → Player`로 coins × 웃돈 − 수수료.
- `MoneyTotals::recompute`는 두 비축 계좌를 건너뛴다. `continent_money`(보존)는 이를 센다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn households_hoard_when_quality_is_low()          // 여윳돈 1000, 주화 품질 0.9, 500‰ → 50이 HouseholdHoard(node)로 이동
#[test] fn hoarding_runs_before_deposits_and_funds()       // 같은 주: 정기예금과 펀드 투자는 비축한 몫을 뺀 여윳돈을 본다
#[test] fn hoarding_lowers_new_lending_money()             // 주화 품질 0.8 대 1.0, 1년: 가계에서 오는 만기 구간 유입이 더 낮다
#[test] fn no_hoarding_at_full_quality()
#[test] fn best_rows_are_hoarded_first()
#[test] fn hoard_never_exceeds_a_rows_circulating_coins()
#[test] fn short_households_take_coins_back()              // 현금이 보유 기준보다 30 모자라고 비축이 50: 30이 돌아온다, 가치가 가장 낮은 행부터
#[test] fn hoards_empty_within_two_years_of_recovery()
#[test] fn hoards_are_conserved_but_not_published()        // assert_conserved; 공표하는 통화 총량은 비축한 만큼 줄어든다
#[test] fn hoard_identity_holds_every_turn()               // 몰린 국가 하나로 10년
#[test] fn player_buys_standard_coin_at_the_premium()      // 웃돈 1.111, 900 주화, 수수료 10‰: 999 + 9를 지불; PlayerHoard +900, 행의 비축 +900
#[test] fn near_debasement_adds_the_risk_markup()          // 적자 연도가 있고 부채 비율 0.8, 순도 1000인 국가: 매수 가격 × 1.1, 매도 가격은 불변
#[test] fn no_markup_when_nobody_can_debase()              // 몰린 국가가 최저 순도 하나뿐: 위험 가산 없음
#[test] fn buy_and_sell_in_one_year_loses_two_fees()
#[test] fn hoard_keeps_value_through_a_debasement()        // 웃돈 1.0에 매수; 순도 인하 뒤 매도하면 지불한 것보다 많이 받는다
#[test] fn refused_trade_moves_nothing()                   // 은행 자본 0: SellHoard → Err, PlayerHoard와 장부 불변
#[test] fn bank_sells_at_most_its_weekly_share()
#[test] fn hoard_trade_never_touches_the_guarantee_reserve()
#[test] fn player_without_a_company_may_hoard()
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 5: 재주조

**목표:** 국가에 되돌아갈 길을 준다. 국가가 자기 비용으로 나쁜 주화를 사들여 주화를 회복한다. 재주조가 충분한 준비를 갖춘 건전한 해가 지난 뒤에만 시작되고, 재주조된 행을 일대일로 교환하며(비축 포함), 주화 신뢰도가 회복된 수준에서 끝나면 끝난다.

명세: R1–R7, H7.

**파일:**
- 생성: `economy/recoinage.rs`
- 수정: `economy/coinage_system.rs`, `economy/credibility_math.rs`, `economy/hoards.rs`
- 테스트: `tests/credibility_recoinage.rs`

**인터페이스:**
- 제공:

```rust
// credibility_math.rs
pub fn metal_needed(coins: i64, fineness: i32, standard: i32) -> i64;          // coins × (standard − fineness) / standard, 올림
pub fn coins_covered(metal_value: i64, fineness: i32, standard: i32) -> i64;   // metal_value × standard / (standard − fineness), 내림
// recoinage.rs
pub fn recoin(world: &mut WorldState, config: &SimulationConfig, year: i32);   // R1–R6; 매년의 세 번째 단계 (D0)
pub struct RecoinageStarted { pub nation: i32, pub year: i32 }
pub struct RecoinageCompleted { pub nation: i32, pub year: i32 }
```

- 금속은 4b의 `metal_for(metal_needed(..), ..)`로 비축 금속에서 꺼낸다. 고른 단위들의 값이 필요한 금속보다 적고 비축 금속에 단위가 더 있으면 한 단위를 더 꺼내며(argen이 solith보다 먼저), 그래야 한 행의 마지막 주화를 재주조할 수 있다. 주화는 그 뒤에야 센다: `min(coins, coins_covered(꺼낸 모든 단위의 액면(par) 값, ..))`. 꺼낸 단위는 그 비용(4m `take_cost`; 재주조는 조폐 이익을 기록하지 않는다)과 함께 그 국가의 `struck` 카운터에 더하므로 4m의 금속 항등식이 유지된다. 주화는 순도를 낮춘 행에서 그 국가의 표준 행으로 옮기며, 비축된 주화와 그에 대응하는 보유분도 함께 옮긴다(H7). `standard_minted`와 `extra_pieces`는 변하지 않는다.

- [ ] **1단계: 실패하는 테스트 작성**

```rust
#[test] fn metal_examples()                         { assert_eq!(metal_needed(1000, 900, 1000), 100); assert_eq!(metal_needed(7, 900, 1000), 1); assert_eq!(coins_covered(100, 900, 1000), 1000); assert_eq!(coins_covered(99, 900, 1000), 990); }
#[test] fn recoinage_is_bounded_by_the_metal_chosen()        // 순도 900의 주화 1,000개에는 값 100의 금속이 필요하다: 비축 금속에 argen 1개(80)가 있으면 800개가 옮겨가고 200개는 기다린다; solith 1개가 있으면 1,000개 모두 옮겨간다
#[test] fn last_coins_cost_one_whole_unit()                  // 순도 900의 주화 7개가 남고 비축 금속에 argen 1개: argen을 찍고, 7개가 옮겨가며, RecoinageCompleted
#[test] fn recoinage_waits_for_two_sound_years()
#[test] fn recoinage_waits_for_a_quarter_of_the_metal()
#[test] fn fineness_returns_to_standard_at_the_start()
#[test] fn lowest_fineness_is_recoined_first()
#[test] fn recoinage_changes_no_wallet_and_no_supply()       // 단계 전후로 모든 계정 잔액과 coin_supply가 같다
#[test] fn metal_identity_holds_through_a_recoinage()         // assert_metal_identity (4m의 공식)와 4m의 assert_physical_balance
#[test] fn short_bullion_spreads_the_recoinage_over_years()
#[test] fn completion_restores_coin_credibility_to_seven_tenths()  // 기본값 0.4 → 0.7; 기본값 0.8은 그대로; clean_years 0
#[test] fn deficit_pauses_the_recoinage()
#[test] fn players_hoard_follows_the_recoinage()              // (nation, 900)의 보유분이 같은 수로 (nation, 1000)이 되고 팔 수 있다
#[test] fn pressed_then_sound_nation_goes_full_circle()       // 명세 7절의 스크립트. 1년 차: press_nation, Debased와 동시에 기본값 하락, 그다음 다시 찍기의 이득이 지갑에. 1년 차 동안 가계가 비축한다. 2년 차의 새해에, 그 전이 아니라, 픽스처가 경쟁 행에 S1과 S2가 요구하는 점유율과 차이를 준다: StandardCoinChanged. 그때부터 픽스처는 `recoin.sound_years` 동안 국가를 건전하게 두고(스냅샷마다 적자 없음) `recoin.min_cover_permille`만큼의 비축 금속을 준다: RecoinageStarted, 그다음 RecoinageCompleted. 이벤트는 이 순서로 오며, 각 전제 조건은 그 이벤트 전의 상태에서 단언한다
```

- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 관문과 벤치를 돌리고, 보고한다. 커밋한다.

### 작업 6: 신문, 통계, 뷰

> **[사용자 12-14]** 패키지 C4. 작업 7의 2·3·5단계와 함께 한다. `credibility` 뷰를 웹으로 옮기는 일(UI 계획 작업 7의 엔진 부분)도 함께 한다.

**목표:** 화폐에 무슨 일이 일어나는지 플레이어에게 알린다. 일어난 달에 소식을 전하고 화면에 쓸 수치를 준다. 화폐 사건마다 국가 이름을 밝히는 제 종류의 기사가 하나씩 나오고, 화폐 카드와 비축 계수기가 보여 주는 모든 수치를 뷰 하나가 담으면 끝난다.

명세: N1, N2, 6.

**파일:**
- 생성: `views/credibility.rs`
- 수정: `stats/news.rs`, `stats/news_hook.rs`, `stats/news_save.rs`, `web/src/sim/types.ts`, `views.rs`, `economy/credibility.rs`, `views/publications.rs`, `examples/coinage_report.rs`
- 테스트: `tests/credibility_news.rs`, `tests/credibility_views.rs`, `tests/serde_roundtrip.rs` 확장

**인터페이스:**
- 제공:
  - `ArticleKind::Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`를 기존 종류 뒤에 덧붙여 저장된 번호의 의미가 유지되게 한다. 감정: 부정, 긍정, 긍정, 중립, 부정, 긍정. `Article`에 `nation: Option<i32>`를 추가한다. 이 여섯 종류는 값을 채우고(표준 주화 변경은 발행국), 다른 종류는 `None`으로 둔다.
  - 화폐 카드와 비축 계수기가 읽는 뷰. 수치는 명세 6절의 것이며, 비율에는 `Fx`를 쓰며, 이 경계에서 `Fx::from_permille`로 상태의 천분율 값에서 만든다.

```rust
// views/credibility.rs
pub struct CredibilityView {
    pub nations: Vec<NationCredibility>,
    pub continents: Vec<ContinentMoney>,
    pub player_hoards: Vec<HoardRow>,
    pub hoard_fee_permille: i32,
    pub risk_permille: i32,              // `risk_markup`이 true일 때 가산 폭
}
pub struct NationCredibility {
    pub nation: i32, pub continent: i32,
    pub coin: Fx,   // 주화 신뢰도(기본 + 보너스)
    pub bonus: Fx,
    pub fiscal: Fx, pub fiscal_score: Fx,
    pub bond_spread: Fx,                 // E7의 경감 뒤
    pub national: Fx, pub custody_share: Fx, pub net_yield: Fx, pub loss_rate: Fx, pub spread_before_relief: Fx,   // 5.1b, 지난해 값
    pub behind_weeks: i32, pub group_custody: i64, pub player_custody: i64, pub placeable: i64, pub player_cut: i64, pub debt_netted: i64,   // 5.1b: 지난해 집계(E5, E6)의 주별 평균; behind_weeks는 주 수
    pub fineness: i32,
    pub deficit_years: i32, pub clean_years: i32,
    pub debased_this_year: bool,
    pub recoining: bool,
    pub emergency_kind: u8,              // 0 없음, 1 전쟁, 2 재해
    pub emergency_year: i32,             // 첫해는 1, 비상 사태가 없으면 0
    pub bill_from_excess: i64, pub bill_from_bonds: i64, pub bill_from_wallet: i64, pub bill_dropped: i64, pub metal_receipts: i64,   // 지난해 비상 청구서를 출처별로 나눈 값 (X3–X6): 넷을 더하면 청구된 금액이다; metal_receipts는 그 해에 국가가 금속과 세공품을 팔아 받은 금액으로, 청구서 옆의 수치이며 그 일부가 아니다
    pub remint_gain: i64, pub recoin_metal: i64, pub remint_gain_year: i64, pub recoin_metal_year: i64,   // 누계, 그리고 각각의 지난해 몫
    pub sold_solith: i64, pub sold_argen: i64, pub sold_pieces: i64,   // 지난해 비상 매각: 금속별 순분 단위, 왕실 보물의 세공품 수
}
pub struct ContinentMoney {
    pub continent: i32,
    pub standard_issuer: i32, pub standard_fineness: i32,
    pub standard_premium: Fx,            // 표준 주화 행의 그해 웃돈 (H5)
    pub quality: Fx, pub trust: Fx,
    pub risk_markup: bool,
    pub rows: Vec<MoneyRow>,
    pub over_path: i64,                  // 공급 − 경로 목표, 경로 이하이면 0
}
pub struct MoneyRow { pub issuer: i32, pub fineness: i32, pub circulating: i64, pub hoarded: i64, pub premium: Fx }
pub struct HoardRow { pub continent: i32, pub issuer: i32, pub fineness: i32, pub coins: i64, pub premium: Fx, pub value: i64 }   // value = 올해 매각이 수수료 전에 주는 금액이며, 표시용 `Fx`가 아니라 상태의 천분율 웃돈에서 정수로 계산한다
pub fn credibility(ctx: ViewContext) -> CredibilityView;   // 다른 뷰가 받는 것과 같은 컨텍스트 타입
```

  - `Credibility`는 뷰에 필요하지만 상태에 없는 것을 더한다. 국가별로 지난해 청구서의 네 부분, 금속과 세공품을 팔아 받은 그 해의 수입, 세 가지 매각, 두 가지 연간 몫이다(`debased_this_year`는 작업 1부터 있다). 4c가 이 구역을 만들므로 구역 버전은 1로 둔다.
  - 매년 공표: 명세 6절의 국가별·대륙별 수치.
  - `coinage_report`는 작업 0에서 0으로 둔 열을 채운다. 주화 신뢰도, 재정 신용도, 순도, 추가 주화, 비축, 표준 주화, 주화 품질.

- [ ] **1단계:** 실패하는 테스트: `each_money_event_makes_one_article_of_its_kind`, `article_names_the_nation`, `old_article_kinds_keep_their_numbers`, `view_matches_the_state`, `bill_parts_sum_to_the_bills_due`, `hoard_value_uses_the_years_premium`, `emergency_year_counts_from_one`, `over_path_is_zero_on_or_under_the_path`, `view_round_trips_through_serde`, `national_figures_match_the_count`.
- [ ] **2~4단계:** 실패를 확인하고, 구현하고, 웹 타입 검사(`web/`에서 `npm run typecheck`)를 포함한 관문을 돌리고, 보고한다. 커밋한다.

웹 화면은 이 계획에 들어 있지 않다. 4a, 4b와 함께 쓰는 UI 계획에 넣는다.

### 작업 7: 측정, 조정, 기준 기록, 문서

> **[사용자 12-14]** 패키지 C4의 일부다. `credibility_long.rs`는 만들지 않는다. 그 단언은 `tests/money_long.rs`에 넣는다. 4·6·7단계는 마일스톤 M3이다.

**목표:** 4c가 긴 실행에서도 성립함을 증명하고, 건전한 국가는 벌받지 않고 압박받는 국가는 벌받음을 보이며, [Draft] 값 31가지에 필요한 수치를 사용자에게 준다. 긴 테스트와 시나리오 테스트가 통과하고, 측정 보고서가 사용자에게 전달되고, 승인된 값이 적용되고, 기준 기록이 다시 만들어지고, 문서가 갱신되면 끝난다.

명세: 7.

**파일:**
- 수정: `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`, `Docs/GDD/CHANGELOG.md`, `engine/fixtures` 아래의 기준 기록
- 생성: `.superpowers/sdd/plan4c/measurement.md` (사용자용 `.ko.md` 포함), `engine/fes-sim/tests/credibility_long.rs`

- [ ] **1단계:** `tests/credibility_long.rs`: 시드 1, 2, 3으로 30년. 매 턴 `assert_conserved`, 4b의 `assert_ledger_matches_supply`, `assert_hoard_identity`, `assert_full_reserve`(작업 1A의 청구권 포함); 매 새해 `assert_supply_accounts`, `assert_metal_identity`, 4m의 `assert_physical_balance`. 이 작업의 나머지에 앞서 통과해야 한다.
- [ ] **2단계:** 세 시드로 스크립트 없이 `coinage_report`와 4a의 `finance_report`를 실행한다. 작업 0의 기준선 옆에 `measurement.md`를 쓴다. 시드와 국가별 비상사태·순도 인하·재주조 횟수, 순도 인하 없이 끝난 비상사태; 가계가 비축하는 동안 가계의 정기예금과 펀드 투자의 감소; 각각의 전후 물가 상승률, 주화 품질, 환율; 대륙의 표준 주조가 멈춰 있던 연수; 가계의 비축; 비축 거래에서 무역은행의 손익; 지급한 국채 가산 금리. 합격선이 아니라 관찰이다. 비상사태에서 판 금속과 세공품과 그것이 치른 청구서, 그리고 금속만으로 비상사태를 넘긴 국가가 몇인지를 더한다. 5.1b를 위해 명세 7절의 항목: 국가별·연도별 국가 신뢰도와 보관 비중; 집단이 보관 예금을 두는 동안 대출이 얼마나 줄었나; 보관 비중이 0이나 1인 경우가 얼마나 잦은가; 상한을 둔 플레이어의 예금과 지배하는 무역은행의 금리가 각각 수치를 얼마나 움직이나; 은행들이 실제로 내건 금리에서 80‰ 선이 집단의 남는 돈 가운데 얼마를 정기예금에서 가져가나; 고정 주조 규칙 아래에서 보관 예금에 잠긴 주화가 물가에 무엇을 하나.
- [ ] **3단계: 사용자 관문.** 기획자가 측정 결과를, [초안] 값이나 `credit.state_debt_permille`을 바꾸자는 제안과 함께 사용자에게 가져간다. 사용자가 승인한 것만 적용한다. 변경이 있으면 1단계와 2단계를 다시 실행한다.
- [ ] **4단계:** 기준 기록을 다시 기록한다(`fes-golden record`). 모든 파일과 그 이유를 나열한다.
- [ ] **5단계:** 4c의 새 결정을 쓴다(DEC 번호는 4m 다음). 모든 값에 [초안]을 붙인다. 4b의 "경로를 넘지 않는다"가 이제 표준 주조에만 성립한다고 적는다. 시스템 문서, 데이터 형식(섹션 둘, 계정 종류 둘, 기사 종류 여섯, 키 서른한 개), CHANGELOG를 갱신한다.
- [ ] **6단계:** 에이전트 규칙 4절의 전체 관문, Antigravity의 푸시 전 검토. 기획자가 명세에 맞춰 `.superpowers/sdd/plan4c/review.md`를 쓴다. 이로써 플랜 4가 끝난다. 기획자가 `Docs/superpowers/testing.md`의 알려진 실패 목록을 사용자와 논의한다.
- [ ] **7단계:** 커밋한다. 사용자의 승인이 있을 때만 푸시한다.
