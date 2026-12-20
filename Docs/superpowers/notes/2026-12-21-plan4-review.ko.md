# Plan 4 독립 검토와 합류 인계 · 2026-12-21

이 문서는 정적 검토 결과다. 별도 P0 세션은 42af9b35..d7a2f81a에서 조폐소의 용해 매입 한도와 웹 시간 제한 두 건을 차단 사유로 보고했다. B3 수정은 별도 브랜치가 담당하고, 리드가 새 기준을 정하기 전까지 B4는 기존 기준에 둔다. 아래 경로는 별도 표기가 없으면 engine/fes-sim 기준이다.

## P2 기존 검토 대조

- N1은 d1ce1223..d61206be 기준으로 승인 가능 의견을 유지한다. 환매 가능 최대 좌수는 ((현금 + 1) × 고정소수점 배율 − 1)을 가격으로 나눈 몫이다. i128로 확장 후 계산하고 i64 최댓값 및 양수 지급 조건을 적용한다. 부분 환매와 부족 이벤트는 추가 검사 후보다. 금융 기록 직후 같은 순서에서 ID로 정렬된 검사 시스템이 동일 턴 합계를 비교한다. 양쪽이 fund_value를 공유하므로 평가 함수 자체의 누락은 별도 검사가 필요하다. 단일·전체 섹션과 롤백 경로는 read_component를 거친다. 테스트 전용 직접 읽기는 저장 로더 밖이다. 은행은 v4만 허용한다. v2·v3 검사 외에 미래 버전과 단일 섹션 검사를 보완할 수 있다. 기존 독립 대조에서 시작 저장 네 개는 버전 바이트만, turn0 JSON은 world_hash만 바뀌었다. 232개 통과는 구현자 보고다.
- H5의 997416ae에서는 JSON 고정 외에도 미리보기의 거절 정보가 유실됐다. d906f069가 코드·인자·문구를 보존한다. 네이티브는 직렬화 전 이벤트를 읽는다. 이벤트 JSON에서 코드와 인자가 사라지는 제약은 M2 이후 별도 검토한다.
- a635c6e0에서 agents/requests/post.rs 223·277·416행은 레시피 등급을, production/job.rs 459–469·569–588·620–643행은 실제 조달 등급을 쓴다. 중급을 지정했지만 저급 재고뿐이고 생산물도 저급인 경우, 이미 납품한 품질 보조재가 실현 이익 0으로 사용되지 않을 수 있다. 기존 시설의 의뢰와 생산에는 같은 조달 가능 등급 추정을 권고한다. 신규 투자 예측은 현재 저장고가 없으므로 investment.rs 573–595행의 가정을 유지할 수 있다. 사용자 결정 전 변경하지 않는다.
- 464d01f9의 bank_system.rs 621–644행은 지출 가능액 내림차순으로 잔여액을 채우고 동률이면 앞 지갑부터 쓴다. 필요액 9, 지갑 10 하나와 1 아홉 개라면 첫 지갑이 9를 모두 낸다. economy/coinage_split.rs 31–40행은 발행 잔여액을 국가마다 하나씩 배분한다. C5와 C2a의 목적이 달라 통일하지 않는다. H1·H2는 독립 검토 대기다.

## N3 자산 신용의 자금원

코드 d1ce1223과 로컬 설계 1169c489의 Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md 49–50·57·93행을 대조했다. K1은 자기자본과 적격 정기자금만 허용한다. K2는 국가의 자산 대출과 조건 강제를 금지한다. S2는 강제 환매 부족분에 민간 신용을 명시한다. 기존 4a 정책대출을 새 설계에 맞출 때의 차이다.

1. agents/private_banks/lender.rs 46–51·202–227·338–357행에서 국가은행은 목표 초과 준비금을 재원으로 대출한다. commands/bank.rs 49–83·252–281행의 회사 플레이어, agents/bank_npc.rs 70–97·398–446행의 시설과 상인 화물도 대상이다. K2와 충돌한다.
2. agents/shorts.rs 157–176·314–326·339–350행에서 강제 환매 시 예치금과 보유 현금으로 모자란 금액을 국가 준비금에서 빌린다. 수동 환매는 commands/securities.rs 539–545행에서 신용 사용을 끈다. K2·S2와 충돌한다.
3. agents/share_capital/companies.rs 149–172행의 pay_for_short도 국가 준비금으로 차액을 충당한다. 같은 파일 840행, production/upkeep.rs 291행, ventures.rs 92행, share_capital/write_off.rs 82행까지 연결된다. 이 호출부들은 동일 경로다. 별도의 네 번째 위반 재원은 찾지 못했다.
4. 세 경로는 기존 화폐를 이체한다. 요구불예금 전용이나 화폐 발행 증거는 없었다. 민간 대출은 private_banks/term.rs 359–365·764–773행의 적격 정기자금과 자기자본, 마진은 asset_markets.rs 405–415·447–458행의 자기자본, 어음은 credit/secured.rs 219–227·323–344행의 민간은행 여유자본 또는 길드 현금, 보증은 private_banks/guarantee.rs 23–29·44–55행의 자기자본을 사용한다.
5. engine/fes-data/src/config/groups_and_banks.rs 35·37행과 asset_markets.rs 27·60행은 loan_to_value, margin_call_share, short_call_share, market_credit_share를 전역 설정에서 읽는다. K2는 대출기관 공통 관행을 허용하므로 설정 저장 방식만으로 국가 강제를 판정할 수 없다.
6. K1은 정기자금 마진을 허용하지만 의무화하지 않는다. 현재 두 margin_draw_never_uses_term_money 검사는 유지한다. 만기 있는 마진을 도입하면 tests/private_banks_margin.rs 100행은 적격·부적격 만기에 따른 인출을 검사하도록 바꾸고, tests/private_banks_term.rs 106행은 만기 미지정 시 제외 검사를 유지하면서 이름을 명확히 한다. 주별 예금 담보율과 자산 신용 총한도는 실측하지 않았다.

## N2와 N4

- N2는 codex/gdd-bank-v4의 863d5922다. Docs/GDD/02_Data_Formats.md 270행만 정정했다. 별도 변경 이력 의무는 찾지 못했다.
- N4의 d61206be에서 src/stats/disclosure_tests.rs 541–675행은 두 실물 거래, 외부 매출 60, 장부원가 60과 연결원가 36의 차이 24, 매출원가 24를 검사한다. 677–771행은 현금 이동 100과 2, 발생 이자 5를 원장에 남기고 연결 채권·채무 105와 내부 이자 수익·비용을 제거한다. 외부 수수료 2와 현금 98을 확인한다. 두 테스트를 중복 작성하거나 실행하지 않았다.

## N5 | A d61206be + B d7a2f81a

```diff
--- engine/fes-sim/src/commands/licenses.rs (A)
+++ proposed
@@ imports
-use crate::agents::policy_system::{POLICY_LICENSED_GOODS, POLICY_MINTING};
+use crate::agents::policy_system::POLICY_LICENSED_GOODS;
 use crate::agents::private_banks::lender::reduce_loan;
 use crate::agents::private_banks::lender::LenderId;
@@ Lobby
-        if self.policy > POLICY_MINTING {
+        if self.policy > POLICY_LICENSED_GOODS {
--- engine/.config/nextest.toml (B)
+++ proposed
@@ profile.long
+| test(/reserve_coins_and_shares_hold_for_thirty_years_seed_[123]$/)
 | test(/money_long_seed_[123]$/)
 | test(/treasure_is_saved_and_loaded_and_identities_hold$/)
 | test(/treasure_does_not_wear$/)
 | test(/path_bounds_coins_with_transmutation$/)
--- engine/fes-sim/tests/web_fixtures.rs (A counts after keeping both sample sets)
+++ proposed
@@ write_web_fixtures
-    assert_eq!(commands.len(), 49, "one sample per PlayerCommand variant");
+    assert_eq!(commands.len(), 50, "one sample per PlayerCommand variant");
@@
-    // 59 listed event types + 4 samples of the three generic variants + 3 scenario events.
-    assert_eq!(events.len(), 59 + 4 + 3);
+    // 61 listed event types + 4 samples of the three generic variants + 3 scenario events.
+    assert_eq!(events.len(), 61 + 4 + 3);
```

위 diff는 수동 해결 제안이다. A의 BuyShip은 월드 상태에 따른 부분 상환 계산과 reduce_loan 호출 후 잔액 재조회를 유지한다. B의 주화 발행 정책 제거와 coinage_policy의 기존 120초 × 10 설정도 유지한다. 장기 검사를 지금 실행하지 않는다. A의 TakeUpRight, events_g의 BankRecapitalised·LoanWrittenOff·FundRedemptionShort와 privateBanks.json을 유지한다. B의 BuyMiningRight, CurrencyMinted.coins, MintingPolicyChanged를 대체한 MiningRightGranted·MiningRightLapsed·NationMinted를 포함한다. 이 두 기준에서만 명령 50개, 이벤트 68개다.

### 승인 후 합류 순서

1. P0 해결 후 승인된 B 기준을 정한다. B1 수정 뒤에 해당 검사 강화를 적용한다. 보조재와 B3의 production/job.rs 및 job/output.rs 충돌은 한 담당자가 해결한다. B4 완료 뒤 합류한다. A는 시나리오와 검토 수정을 보존한다. a4f1b7b0·22667178·997416ae의 영수증과 처리 결과 직렬화, wire()의 snake_case 코드와 순서 있는 쌍을 먼저 반영한다. d906f069의 구조화된 미리보기 거절 사유, 호출부와 JSON 검사를 뒤에 반영한다. 웹의 문자열 오류 스키마와 네이티브 소비자를 점검하고 CommandRejected의 생략 필드는 그대로 둔다.
2. 실제 양쪽 끝점을 다시 비교한다. 통합 담당자가 B를 A에 합칠 때 생성 데이터보다 코드·테스트·등록·스키마를 먼저 정리한다. 시계만 진행하는 검사에서 agents.private_banks, economy.mining_rights, economy.treasure를 모두 제거 대상으로 유지한다. TURN0_KEYS를 통합된 컴포넌트 정렬 순서와 일치시킨다.
3. write_web_fixtures로 웹 샘플을 다시 만든다. commands, events, privateBanks, exchange, statement, turn_report, command_preview를 확인하고 B4 이후의 건수를 다시 센다.
4. A에는 은행 v4와 금융 섹션이, B에는 주화·광업권·보물·금속 흐름과 지도 변경이 있다. 어느 한쪽의 start.save나 turn0.json을 그대로 채택할 수 없다. 승인된 마일스톤에서 fixture 임시 사본으로 fes-golden record를 실행해 data/build와 Default_Seed1_ThirtyYears·Default_Seed2·Default_Seed3·NoBills 네 묶음의 시작 저장 및 turn0를 재생성한다. --runs --run NAME --until 0도 turns.json을 덮어쓸 수 있으므로 필요한 산출물만 선별한다. 장기 기록은 별도 승인을 기다린다.
5. tests/build.rs의 초기 월드 값, 키 순서, 저장 본문, 저장 왕복을 점검한다. agents_society.rs는 저장하지 않는 lod/trip 상태를 검사하고 world_module.rs는 world.roads를 시작 저장과 비교한다. 두 파일은 fixture 입력을 갱신한 후 대조한다. 별도 상수 바이트 교체는 확인되지 않았다. 이 검토에서는 시험 병합·재기록·벤치마크·시뮬레이션·장기 검사를 수행하지 않았다.
