# 통합 주식시장 구현 계획

> 영문 원본: `2026-12-21-unified-stock-market.md`. 빌더는 영문본을 따릅니다. 이 문서는 사용자 검토용 한국어판이며, 두 문서가 다르면 영문본을 고친 뒤 이 문서를 맞춥니다.

날짜: 2026-12-21. 2026-12-22에 K1 감사를 보고서 두 편과 대조했고, 그날 사용자가 정한 것(변경 A~C, 민간 자본시장, 주식 소득세)을 반영했으며, 그 뒤 계획서 전체를 다시 읽었습니다. 같은 날 Antigravity 검증을 반영해 고쳤습니다 ("Antigravity 검증" 절). 상태: **2026-12-22 사용자 승인** (계획 세션에서 승인했고, 같은 날 사용자가 리드 세션에 구현 배정을 지시했습니다).

**목표:** 대륙마다 주식시장을 하나로 합치고, 거래 장소와 공매도 면허, 공공 펀드의 공매도를 넣고, 자산 담보 신용이 민간 신용이며 돈을 만들지 않도록 합니다. 사용자의 2026-12-22 결정에 따라 플레이어의 거래 계좌 선택과 주식 소득에 대한 연 소득세도 넣습니다.

**구조:** `AssetMarkets`를 가격이 매겨지는 시장(대륙, 그다음 노드)과 마진 장부(국가, 그다음 노드)로 나눕니다. A 레인의 마진 코드는 장부 단위로 그대로 돌고, 프리미엄만 그 장부가 속한 시장에서 읽습니다. 플레이어의 주식 명령은 "이 주식을 여기서 거래할 수 있는가"를 함수 하나에 묻습니다. 다른 대륙 주식의 매수 대금은 지금 원정대가 쓰는 방식대로 국제은행을 거쳐 냅니다.

**기술:** Rust, `fes-sim`·`fes-data` 크레이트, `cargo nextest`. 웹 스키마는 `web/src/sim/types.ts`.

**설계 문서:** `Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md` (2026-12-20 승인). 규칙 U1-U9, M1-M6, P1-P5, K1-K4, S1-S4는 확정이며 이 계획에서 바꾸지 않습니다.

**기준:** `claude/plan4a-impl`의 `03e9d9ca` (A·B 레인 합류). 아래 경로는 다른 폴더로 시작하지 않으면 `engine/fes-sim/` 아래입니다. 줄 번호는 기준 커밋에서 읽은 것입니다.

**표시:** **[Planner]** 는 설계가 말하지 않은 곳에서 이 계획이 고른 것이며 사용자가 고칠 수 있습니다. 2026-12-22에 사용자가 이 표시가 붙은 것을 모두 쓰인 그대로 승인했습니다("나머지 기획자 항목도 승인"). **[사용자 결정]** 은 만들기 전에 사용자의 승인이 필요합니다.

## 공통 제약

- M2 뒤, C1 앞에 만듭니다 (설계 T1). A 레인의 마진 코드는 다시 쓰지 않습니다. `src/agents/asset_markets.rs`의 `Run::credit`, `lend`, `take`, `write_off`, `add_debt`는 작업 2가 적은 곳만 바뀝니다.
- [Draft] 값은 초안 그대로 둡니다: `market.idle_weight_permille` 400, `fund.short_permille` 50. 밸런싱은 하지 않습니다 (설계 7절).
- 동전은 생기지도 사라지지도 않습니다. 새 경로는 모두 `stats::transfer`로 옮기고, 그 테스트는 `common::assert_conserved`로 확인합니다.
- 저장: 바뀐 섹션은 새 버전을 받고, `PrivateBanks`(`src/agents/private_banks/mod.rs:90`)처럼 `Component::reads_version`으로 옛 저장을 거절합니다. 변환기는 없습니다.
- 거절된 명령은 `RejectCode`와 영어 문장을 줍니다. 새 코드는 `Other` 앞에 넣습니다 (`src/commands/reject.rs`).
- 새 테스트 파일은 `tests/main.rs`에 `mod` 줄이 필요합니다.
- 게이트와 긴 테스트는 `2026-12-14-plan4-execution.md` 1·2절을 따릅니다. 혼자 10분을 넘는 테스트는 합류 때로 미룹니다. 긴 실행, 벤치, 합류, 푸시는 매번 사용자 승인이 필요합니다.
- 빌더는 배정할 때 고릅니다 (Codex, 또는 Opus 이하의 Claude). 다른 쪽이 검토합니다 (실행 계획 12절). 패키지는 커밋 하나이며 그 안의 작업 커밋은 허용됩니다. 보고서는 `.superpowers/sdd/stock-market/package-report.md`.
- 결정 번호 예약: **DEC-152** **[Planner]** (`Docs/GDD/03_Decisions.md`의 마지막은 DEC-151이며 기준 커밋에 DEC-152는 없습니다).

## 검토 초점

설계가 함축하지만 설계 7절이 테스트하지 않는 입력입니다. 각각의 테스트는 적힌 작업에 들어 있습니다.

1. 수도에 은행 지점이 없는 국가: 통합 거래소가 없고, 거기서는 명령이 거절되며, 뷰는 거래소가 없다고 알립니다 (M3). 작업 3.
2. 상대 대륙의 국제 준비금이 모자랄 때: 매수 전체를 거절하고 자기 대륙 준비금에 동전이 남지 않습니다 (M4). 작업 3.
3. 입력 구간에서, 공매도 뒤 주간 시스템이 돌기 전에 만든 저장: 그 주의 공매도 흐름이 저장에 들어 있어서 다시 불러온 주의 가격이 같습니다 (P1, S4). 작업 4.
4. 공매도를 연 펀드: 좌당 가치는 되사는 비용을 반영하고, 증거금을 못 지키는 펀드는 자기 동전으로 되사며 절대 빌리지 않습니다 (S3, K1). 작업 6.
5. 플레이어와 펀드가 같은 주식을 공매도한 상태에서 주식 수가 바뀔 때(무상증자, 병합, 상각): 두 행이 같은 비율로 바뀝니다 (4a K7, K9a). 작업 6.

---

## K1 감사: 4a의 모든 대출·마진 경로

K1("자산 담보 신용은 대출자의 자기자본이나 기한을 정해 맡긴 돈에서만 나가고, 요구불예금에서는 절대 나가지 않는다")과 U6·K2("국가는 자산을 담보로 빌려주지 않는다")에 비추어 읽었습니다. "자산"은 설계가 쓰는 뜻대로 주식, 원정대 주식, 토지로 읽습니다 **[Planner]**. `src/`의 모든 `TransferKind::Loan`을 확인했습니다. 2026-12-22에 사용자 지시로 결과를 보고서 두 편과 대조했습니다. 대조 결과는 아래 변경 사항 뒤에 있으며, 그 과정에서 14번과 15번 줄이 추가됐고, 이 둘은 사용자가 정리했습니다.

| # | 경로 | 위치 | 돈이 나가는 곳 | 판정 |
|---|---|---|---|---|
| 1 | 가계의 주식 마진 신용 | `agents/asset_markets.rs` `credit` → `lend` | `Account::Group(bank)`, 유동성 하한을 넘는 은행 현금. `lendable(.., None)`은 정기예금 묶음을 주지 않음 (`term.rs:353`) | 통과 |
| 2 | 가계의 토지 마진 신용 | 같은 코드, 노드 장부 | 같음 | 통과 |
| 3 | 대륙 원정대 거래소의 마진 신용 | 같은 코드. 대출자는 거래소가 있는 국가, 차입자는 그 국가의 가계, 담보는 대륙의 모든 원정대 | 은행 자본 | K1 통과. 차입자와 담보가 어긋나 있음. 작업 2에서 원정대의 가계 보유분이 출항 항구 국가의 장부로 들어가면서 사라짐 (M1) |
| 4 | 못 낸 마진 이자를 부채에 더함 | `asset_markets.rs:380` | 동전 이동 없음 | 통과 |
| 5 | 플레이어의 민간은행 대출. 담보에 주식·토지·원정대 주식 포함 | `commands/bank.rs` `TakeLoan` → `lender::pay_out_loan` | 마지막 상환일 뒤에 만기가 오는 정기예금, 그다음 자본 | 통과 |
| 6 | **플레이어 회사에 대한 국립은행 정책 대출. 담보가 위와 같음** | 같은 코드, 국립 대출자. 한도는 `balance_sheet::credit_limit` | `Account::BankReserve`, 국가의 지갑 | **U6·K2 위반**: 국가가 개인 보유분인 주식과 토지를 담보로 빌려줌. 변경 A |
| 7 | NPC 시설·상인 대출 | `agents/bank_npc.rs` `lend` | 정기예금, 그다음 자본. 국립은 지갑의 초과분 | 통과: 담보가 시설 가치나 화물이며 주식·토지가 아님 |
| 8 | **공매도 강제 환매** | `agents/shorts.rs:175` `buy_back` | `Account::BankReserve(nation)`. 국립 대출자의 대출로 기록 | **U6·K2·S2 위반**. 변경 B |
| 9 | **공매도한 주식의 배당·잔여재산을 예금으로 못 낼 때 (4a K7, K9a)** | `agents/share_capital/companies.rs:168` `pay_for_short` | `Account::BankReserve(nation)` | **위반**, 8과 같음. 변경 B |
| 10 | 어음 선지급 | `agents/credit/secured.rs` `draw_bill` | 민간은행의 하한 위 현금 또는 길드 자기 현금. 상품 담보 | 통과 |
| 11 | 어음 보증 | `private_banks/guarantee.rs` | 자본을 `BankGuarantee`로 옮김 | 통과. 신용이 나가지 않음 |
| 12 | 공매도 증거금과 매도 대금 | `commands/securities.rs` `SellShort` | 플레이어의 `NationalCustody` 예금, 전액 보관 | K1 통과: 예금이지 신용이 아님. 그래도 민간은행 요구불 금고로 옮김 (민간 자본시장, 사용자 2026-12-22) |
| 13 | 고객 계정 (`BankVault`, `NationalCustody`, `BankFund`, `BankGuarantee`, `PostalTransit`) | 모든 `TransferKind::Loan` 지점 | 대출을 내는 곳이 없음 | 통과. 새 단언으로 고정 (작업 8) |
| 14 | **자본 하한 아래로 내려간 우체국 은행의 재자본화 (4a B2, N8)** | `private_banks/shares.rs:414` `sell_to_treasury`, `resolution.rs`를 통해서만 호출 | `Account::BankReserve(nation)`이 신주의 절반을 삼 | 통과 (2026-12-22 사용자 결정): 국고는 준국영기업의 주주로서 자기 몫 절반을 인수함. 4a N8 유지 |
| 15 | "절반쯤 국가 성격"이고 국고가 주식 절반을 가진 우체국 은행(4a 5.2)이 무역 은행처럼 마진 신용과 주식·토지 담보 대출을 줌 | `asset_markets.rs:407`, `lender::pay_out_loan` | 우체국 은행의 자본 | K1 통과. U6도 통과 (2026-12-22 사용자 결정) |

**변경 A [사용자 2026-12-22: 국립은행은 개인에게 대출하지 않음].** 국립은행은 플레이어의 회사에만 빌려주고 개인인 플레이어에게는 빌려주지 않습니다 (4a 5.1 **[User]**). 명령은 이미 회사가 있어야 통과합니다 (`company_branch`, "The national bank serves only a company."). 그런데 담보 계산은 아직 이 선을 지키지 않습니다. 한도에 플레이어가 가진 주식, 토지, 원정대 주식이 들어가는데, 이것은 개인의 자산 보유분이지 회사의 사업 자산이 아닙니다. 그래서 국립은행의 한도에서 이 셋을 뺍니다. 한도는 `balance_sheet::asset_value`를 뺀 담보의 `loan_to_value`에서 플레이어가 국립 대출자에게 이미 진 빚을 뺀 값입니다. 민간은행은 플레이어에게 개인으로든 회사로든 빌려주며(4a L1) 담보 전체를 계속 봅니다 (U6, K4). 주간 마진 콜(DEC-130)은 전체 담보 기준으로 그대로 둡니다. 이것은 4a 5.1절("담보 규칙은 지금의 대출과 같다")을 국립은행에 한해 좁힙니다. 코드는 플레이어와 회사의 재무를 한 장부로 갖고 있습니다. 이 패키지는 `asset_value`에서만 선을 긋고 다른 것은 나누지 않으므로 예금, 시설, 상품, 수레, 배는 계속 담보로 셉니다 **[사용자 확인 2026-12-22]**.

**변경 B [사용자 승인 2026-12-22. S2를 따름].** 공매도자의 예금이 모자란 만큼은 증거금을 맡은 민간은행이 자기자본만으로 빌려줍니다. 자기자본이 모자라거나 은행이 자본 하한 아래에 있으면 (4a B1) 있는 만큼만 빌려주고 환매 주식 수가 줄어듭니다 (지금도 지갑이 모자라면 그렇게 됩니다). 대출은 그 은행에 대한 플레이어의 대출 행에 기록합니다. 사용자가 승인한 형태는 그 국가의 두 민간은행 중 이자가 싼 쪽이었습니다. 이제 증거금이 민간은행 한 곳에 있으므로 (아래 민간 자본시장) 그 은행이 대출자입니다 **[Planner]**.

**우체국 은행 [사용자 2026-12-22].** 준국영기업은 "국가는 자산을 담보로 빌려주지 않는다"(U6, K2)와 "대출자를 구제하지 않는다"(K3)의 대상이 아닙니다. 국가의 이익 창구 구실도 하기 때문입니다. 그래서 14번과 15번은 통과입니다. 우체국 은행은 무역 은행처럼 자산을 담보로 빌려주고, 재자본화 때 국고가 자기 몫 절반을 인수합니다 (4a N8, 5.2 그대로). U6·K2·K3가 말하는 국가는 국고 자신의 지갑과 국립은행입니다.

**민간 자본시장 [사용자 2026-12-22].** 주식, 펀드, 공매도, 기업채권은 민간 자본시장입니다. 국가는 여느 보유자, 발행자, 매수자처럼 참여할 수 있지만 (우체국 은행 지분의 절반을 가진 국고, 국채) 시장의 주인은 아닙니다. 국가는 거기서 면허를 내주지 않고, 증거금을 맡지 않고, 수수료를 받지 않고, 빌려주지 않고, 조건을 정하지 않습니다. 국가가 거두는 것은 주식 거래에서 생긴 소득에 대한 소득세 하나뿐입니다 (아래 세금 문단). 기준 커밋의 코드와 대조한 결과입니다.

- **작업 4와 5에서 바뀌는 것.** 지금은 공매도자의 증거금, 매도 대금, 면허 예금이 `NationalCustody`에 있고 면허 수수료가 `Account::BankReserve`로 갑니다 (`commands/securities.rs:350-371,439-464,525`). 강제 환매, 빌린 주식의 수수료, 공매도 주식의 배당도 국립 보관 계정을 읽습니다 (`agents/shorts.rs:157-173,257`, `agents/share_capital/companies.rs:161`). 이 전부를 민간은행 요구불 금고로 옮깁니다. 플레이어는 회사 없이도 쓸 수 있고 (4a D2), 수수료는 그 은행으로 갑니다. 증거금을 맡은 은행이 변경 B의 대출자입니다.
- **바꿀 것이 없는 것.** 주식 거래에는 국가로 가는 수수료가 없고, 거래 시점에 내는 세금도 없습니다 (소득세는 연 1회, 작업 6a). 빌린 주식의 수수료는 빌려준 가계나 그룹으로 갑니다 (`agents/shorts.rs:260-272`). 기업채권은 발행 그룹이 갚고, 국가는 자기 채권의 발행자로만 나옵니다 (`agents/credit_system.rs:284-295`). 펀드는 민간은행의 것입니다. 증거금과 마진콜 수치는 대출자의 관행입니다 (K2).
- **작업 5a에서 바뀌는 것 (변경 C).** 회사가 있으면 플레이어의 배당, 이표, 지대가 선택 없이 국립 보관 계정으로 들어갑니다 (4a D4, `deposits::player_account_in`).

작업 8에서 이 원칙을 DEC-152와 `SYS_BANKING.md`에 적습니다.

**변경 C [사용자 2026-12-22: 플레이어가 거래 은행을 고름].** 4a D4는 회사가 생기는 순간 그 국가에서 생기는 플레이어의 소득을 국립 보관 계정으로 보냅니다. 이 패키지부터는 플레이어가 국가별로 국립은행 보관 계정, 두 민간은행의 요구불 금고, 두 민간은행의 펀드 가운데서 고릅니다 (`SetMainBank`). 펀드가 수익과 위험이 있는 선택입니다. 소득이 수익증권으로 들어가고, 붕괴 때 상환은 펀드에 들어온 동전만큼만 지급됩니다 (4a P4. 사용자 2026-12-22, 뱅크런 검토의 1b). 국립은행은 계속 집단 행위자만 상대하므로 (4a 5.1 **[User]**) 국립 보관 계정은 회사가 있을 때만 고를 수 있습니다. 이 선택은 배당, 이표, 지대가 들어갈 곳을 정할 뿐이고 이미 넣어 둔 예금을 옮기지는 않습니다.

**주식 소득세 [사용자 2026-12-22].** 자본시장에서 국가가 거두는 것은 주식 거래에서 생긴 소득에 대한 소득세 하나이고, 국영시설의 거래는 면제입니다. 아래는 이 계획의 해석이며 **[Planner]** 작업 6a에서 만듭니다.

- 소득은 실현 차익입니다. 매도 대금에서 판 주식의 평균 취득가를 뺀 값이고, 공매도는 매도 대금에서 환매 비용을 뺀 값입니다. 같은 해, 같은 국가의 손실은 이익과 상계합니다. 순손실은 다음 해로 넘기지 않습니다. 대주 수수료와 이자는 빼지 않습니다. 회사의 이자를 빼지 않는 것과 같습니다 (DEC-107). 플레이어가 주식으로 받는 배당도 소득입니다 **[사용자 2026-12-22]**. 공매도한 주식에 대해 플레이어가 내는 배당은 받는 배당의 반대이므로 그해 소득에서 뺍니다.
- 새 납세자는 플레이어입니다. 시설 주식, 원정대 주식, 은행 주식, 공매도가 대상이고 세율은 `tax.household_permille`입니다. 주식은 개인 보유분이기 때문입니다 (사용자 2026-12-22). 새 설정 키는 없습니다.
- 연 1회 소득세(`agents/income_tax.rs`) 때 주식의 국가별로 거두며, 귀족을 거치지 않고(`nobles::collect_tax`를 쓰지 않음) 국가(`Account::BankReserve(nation)`)로만 갑니다. 국가가 징수한다는 사용자의 말을 따랐습니다. 그 국가의 거래 계좌에서 먼저 내고 그다음 그 대륙의 동전에서 내며, 있는 만큼만 냅니다. 가계의 규칙과 같습니다. 거래 계좌가 펀드이면 동전에서만 냅니다. 수익증권은 결제 수단이 아닙니다.
- 바뀌지 않는 것: NPC 가계는 받은 돈 전체에 연 소득세를 냅니다. 주식 매도 대금과 배당이 거기 들어 있습니다 (`HouseholdCash::year_income`). 펀드는 스스로 내지 않고 이익이 수익증권 보유자에게 갑니다. 자기 시설의 주식을 상장하거나 되사는 그룹은 자본을 옮기는 것이지 이익을 내는 것이 아닙니다 (DEC-107). 국고는 납세자가 아니고, 국영시설은 거래할 주식이 없습니다 (`commands/securities.rs:68`, `agents/credit_system.rs:413`). 그래서 면제는 지금 코드가 필요 없고, 작업 6a의 테스트로 고정합니다.
- 여기서 과세하지 않고 이름만 적는 것: 펀드 수익증권의 차익. 그리고 주식 소득이 아닌 이표와 지대.

다른 경로는 위반이 없습니다.

### 보고서 두 편과의 대조 (2026-12-22)

R1은 `reports/프리드먼 통화주의 정책 정리.md`, R2는 `reports/통화주의 계보 학자별 연구.md`입니다.

| 대상 | 보고서의 내용 | 결과 |
|---|---|---|
| 6: 주식·토지 담보 정책 대출 | 국가는 대출의 자금원이 아닙니다. R1은 IMF형보다 1933형을 고르는데, IMF형에서는 국가가 대출의 최종 자금원이 되어 고정 주조 규칙과 충돌하기 때문입니다. 토지·주택 대출에 국가 보증을 두지 않습니다. 보증은 대출 품질을 떨어뜨리고 국고 손실을 낳습니다 (R2 규칙 표, Meltzer 2009). 프리드먼의 반대 항목에 모기지 보조·보증이 들어 있습니다 (R1). | 위반 확인. 변경 A는 국가 자신의 대출을 줄이는 것이며 선별 신용 통제가 아닙니다. 민간 대출자는 모든 담보 종류와 자기 조건을 그대로 갖습니다 (R2: 계보 안에 담보 종류로 신용을 금지한 사람은 없음). |
| 8, 9: 지갑에서 나가는 공매도자 대출 | 공매도자는 주화를 빌리지 않고, 은행 화폐가 대출되지 않으며, 손실은 그가 묶은 돈에서 끝납니다 (R1 질문 b, R2 질문 c). | 위반 확인. 보고서의 형태에는 대출이 아예 없습니다. 자산 신용을 끝내기로 했던 때에 쓴 내용입니다. 그 뒤에 승인된 S2는 대출을 남기되 민간 신용으로 정했고, 대출자의 자본에서 나가는 대출은 두 진영이 모두 허용하는 형태입니다 (R2 표, 지분으로 조달한 신용). 변경 B를 유지합니다. |
| 14: 국고의 우체국 은행 재자본화 | 문을 닫아야 할 회사에 자본을 넣지 않습니다 (Schwartz 2008, R2 질문 d). 지급불능 대출자의 손실은 주주가 집니다. 최종대부가 있더라도 대출자의 지분 손실은 지원 대상에서 철저히 뺍니다 (R2). | 위반으로 올렸으나 사용자가 정리함: 준국영기업은 대상이 아님. 변경 없음. |
| 15: 절반 국유인 우체국 은행의 자산 담보 대출 | Simons는 "least occasion for government control over the lending function"을 원했습니다 (R2). 국가가 일부를 가진 대출자에 대해서는 보고서에 내용이 없습니다. | 사용자가 정리함: 대상이 아님. 변경 없음. |
| 1, 2, 5: 자본이나 정기 자금에서 나가는 주식·토지 민간 신용 | R2 질문 a의 B안·C안: 손실은 대출자의 주주가 지고 화폐량은 움직이지 않습니다. | 통과 확인. |
| 7, 그리고 정책 대출 자체 | Friedman 1948은 재할인을 없애자고 했고, 국가는 어떤 대출이 좋은지 고르지 않습니다 (설계 문서의 계보 요약). | 이 패키지 밖: 정책 대출은 4a 5.1 **[User]** 입니다. 사용자에게 알리기만 하고 바꾸지 않습니다. |

대조에서 드러난 한계가 둘 있습니다. 동전에는 표시가 없으므로 상품 담보 정책 대출로 받은 돈으로 주식을 살 수 있습니다. 변경 A는 자산을 *담보로 한* 국가 대출을 끝내는 것이지 국가의 동전이 자산으로 *흘러가는* 모든 길을 막는 것이 아닙니다 (R2: 한 통로를 막으면 수요가 다른 통로로 옮겨 감, Brunner 1969). 그리고 R2의 Bagehot 규칙은 시장성 담보를 받고 빌려주는데 주식도 시장성 담보입니다. 그 규칙은 주화 쟁탈 때 쓰는 공표된 규칙이고 전액 준비 아래에서는 쓸 일이 거의 없으며, 상시 정책 대출은 그런 대출이 아닙니다.

---

## 파일 지도

| 파일 | 바뀌는 것 | 작업 |
|---|---|---|
| `fes-data/src/config/{fields,defaults,asset_markets,parity}.rs`, `data/free/config.csv`, `data/fullscale/config.csv` | 키 하나 삭제, 하나 추가 | 1 |
| `src/agents/securities.rs` | `AssetMarkets` 배치와 버전 4, `ShortLicences` 버전 2, `ShortTable` 버전 3 | 2, 4, 6 |
| `src/agents/asset_markets.rs` | 시장과 장부. 가치, 유휴 자금, 가격 조정, 공표, 붕괴 | 2, 4 |
| `src/agents/asset_prices.rs`, `src/agents/private_banks/shares.rs`, `src/agents/private_banks/lender.rs`, `src/agents/mod.rs`, `src/agents/finance_system.rs`, `src/agents/start/history/effects.rs`, `examples/finance_report.rs`, `src/testing/components.rs` | 프리미엄과 부채를 읽는 곳 | 2 |
| `src/agents/trade_place.rs` (신규) | 주식을 거래할 수 있는 곳, 대륙 간 지급 | 3 |
| `src/commands/securities.rs`, `src/commands/private_bank.rs` (은행 주식만), `src/commands/reject.rs` | 장소 검사, 면허 명령 | 3, 4 |
| `src/commands/player_command.rs`와 명령 샘플·스키마 | `BuyShortLicence`, `SellShort` 필드 | 4 |
| `src/agents/shorts.rs`, `src/agents/share_capital/{companies,write_off}.rs`, `src/agents/production/upkeep.rs`, `src/agents/ventures.rs` | 공매도 대출자, 매도자별 행 | 4, 5, 6 |
| `src/agents/balance_sheet.rs`, `src/commands/bank.rs`, `src/views/private_banks.rs` | 변경 A | 5 |
| `src/agents/private_banks/fund.rs` | 펀드 공매도 | 6 |
| `src/views.rs`, `src/views/private_banks.rs`, `tests/web_fixtures.rs`, `web/src/sim/types.ts` | 뷰와 브리지 | 7 |
| `tests/stock_market.rs` (신규), `tests/main.rs`, `tests/common/banks.rs`, `tests/private_banks_long.rs`, 그리고 `systems_securities`, `private_banks_margin`, `player_commands_b`, `share_capital`, `private_banks_term`, `reject_reasons`, `serde_roundtrip`, `build`, `agents_society`, `world_module`, `old_save`의 테스트 | 새 테스트와 고쳐 쓴 테스트 | 전체 |
| `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md` | DEC-152와 수정된 결정들 | 8 |
| `src/agents/private_banks/deposits.rs`, `src/agents/private_banks/mod.rs`, `src/commands/private_bank.rs`, `src/views/private_banks.rs` | 플레이어의 거래 계좌 (변경 C) | 5a |
| `src/agents/share_income.rs` (신규), `src/agents/income_tax.rs`, `src/agents/private_banks/deposits.rs` (`pay_player`), 그리고 `src/commands/securities.rs`, `src/agents/shorts.rs`, `src/agents/share_capital/`, `src/agents/ventures.rs`, `src/agents/private_banks/shares.rs`, `src/views.rs`의 플레이어 주식 경로 | 플레이어 보유분의 취득가와 주식 소득에 대한 연 소득세 | 6a |

### 실행 계획 6절의 공유 파일

이 패키지가 쓰는 공유 파일입니다. 같은 파일을 쓰는 패키지와 동시에 돌리지 않습니다. 이미 돌고 있으면 변경분을 그 레인의 통합 담당자에게 패치로 넘깁니다.

- **통합 담당자의 파일:** `commands/player_command.rs`, `private_banks/lender.rs`, `views.rs`, 설정 필드·기본값 파일, 두 `config.csv`, `web/src/sim/types.ts`.
- **두 레인이 함께 고치는 파일:** `agents/mod.rs`, `tests/web_fixtures.rs`와 샘플, `tests/serde_roundtrip.rs`, `tests/common/` (`banks.rs`), `agents/ventures.rs`.
- **바이트 고정 테스트:** `tests/build.rs`, `tests/agents_society.rs`와 `tests/world_module.rs`의 섹션 고정값.
- 쓰지 않는 파일: `event_record.rs`, `stats/journal.rs`, `agents/seeding.rs`, `agents/module.rs`, `views/publications.rs`, `private_banks/system.rs`, `commands/mod.rs`, `commands/trade.rs`.

실행 계획 12절의 다른 패키지와의 관계: **원조 작업 2**와 **계절 1단계**가 둘 다 설정을 쓰고, 12절은 이 둘이 이 패키지와 나란히 돈다고 적습니다. 그래서 작업 1을 먼저 커밋해 둘 중 어느 쪽이 설정을 쓰기 전에 `claude/plan4a-impl`에 합칩니다. 이미 시작했다면 작업 1의 두 줄을 그쪽에 패치로 넘깁니다. 계절 1단계는 생산 작업을 바꾸고 이 패키지는 `production/upkeep.rs`(배당 루프)만 바꿉니다. 리드 세션이 배정 전에 둘이 겹치지 않는지 확인합니다. C 레인은 이 패키지 뒤에 시작하므로 겹치지 않습니다.

---

### 작업 0: 이음매 확인

**파일:** 바꾸지 않음.

- [ ] **1단계:** 기준 커밋에서 K1 감사의 "위치"와 이 계획의 줄 번호를 하나씩 확인합니다. 옮겨진 것을 보고서에 적습니다.
- [ ] **2단계:** `cargo nextest run --workspace --all-features -E 'test(/^(systems_securities|private_banks_margin|share_capital|player_commands_b)::/)'`를 돌려 결과를 패키지의 기준선으로 기록합니다.

**통과 기준:** 보고서에 목록과 기준선 결과 줄이 있습니다.

### 작업 1: 설정

**파일:**
- 수정: `fes-data/src/config/fields.rs:293`, `defaults.rs:360`, `asset_markets.rs:72`, `parity.rs:580`, `data/free/config.csv`, `data/fullscale/config.csv`
- 수정: `src/agents/asset_markets.rs` `idle_weight` (분기 하나)

**인터페이스:**
- 내놓는 것: `SimulationConfig::fund_short_permille: i32` (키 `fund.short_permille`, 기본 50, 유효 범위 0..=1000). `market_venture_idle_weight`와 그 키는 없어집니다.

- [ ] **1단계:** `fes-data`의 실패하는 테스트: `fund_short_permille_defaults_to_50`; `fund_short_permille_out_of_range_is_refused` (1001과 -1은 설정 오류); `venture_idle_weight_key_is_unknown` (`market.venture_idle_weight_permille`가 든 `config.csv`는 모르는 키로 처리됨).
- [ ] **2단계:** 필드, 기본값, 읽기, 범위를 추가하고 옛 필드, 기본값, 읽기, parity 행, 두 CSV 행을 지웁니다. `idle_weight`의 원정대 분기는 작업 2가 지울 때까지 `market_idle_weight`를 돌려줍니다.
- [ ] **3단계:** `cargo nextest run -p fes-data`: `Docs/superpowers/testing.md`의 알려진 목록 외에 실패가 없습니다.

**통과 기준:** 3단계, 그리고 `cargo build -p fes-sim --all-features` 통과.

### 작업 2: 대륙마다 주식시장 하나

**파일:**
- 수정: `src/agents/securities.rs:147-324`, `src/agents/asset_markets.rs`, `src/agents/asset_prices.rs:76-100,252-272`, `src/agents/private_banks/shares.rs:223,257`, `src/agents/private_banks/lender.rs:264-271`, `src/agents/mod.rs:204-206`, `src/commands/securities.rs:32-56,303-333`과 `src/agents/shorts.rs:99-110` (없애는 접근자를 부르는 곳), `src/agents/finance_system.rs:282`, `src/agents/start/history/effects.rs:107`, `examples/finance_report.rs:130-137`, `src/testing/components.rs`
- 테스트: `tests/stock_market.rs` (신규), `tests/private_banks_margin.rs`, `tests/systems_securities.rs`, `tests/serde_roundtrip.rs`

**인터페이스 — 내놓는 것** (`impl AssetMarkets`):

```rust
// 시장은 대륙(주식), 그다음 노드(부동산) 순서.
// 마진 장부는 국가(그 국가 가계가 가진 주식), 그다음 노드(토지) 순서.
pub fn count(&self) -> usize;                          // continent_count + node_count
pub fn books(&self) -> usize;                          // nation_count + node_count
pub fn stock(&self, continent: i32) -> usize;          // = continent
pub fn property(&self, nodes: &NodeTable, node: usize) -> usize; // continent_count + households(node)
pub fn is_stock(&self, m: usize) -> bool;
pub fn nation_book(&self, nation: i32) -> usize;       // = nation
pub fn land_book(&self, nodes: &NodeTable, node: usize) -> usize; // nation_count + households(node)
pub fn market_of_book(&self, book: usize, nodes: &NodeTable, banks: &NodeBanks) -> usize;
pub fn market_debt(&self, m: usize, nodes: &NodeTable, banks: &NodeBanks) -> i64; // M2
pub fn stock_premium(&self, continent: i32) -> Fx;     // 음수 대륙이면 ONE
```

시장별 열: `premium`, `expectation`, `quarter_premium`, `debt_history` (`HISTORY`배), `phase`, `bursts`, `published_premium`, `published_leverage`, `published_credit_growth`, `published_short_interest` (신규), `idle`. 주식시장별: `short_flow` (신규, 작업 4에서 채움). 장부별: `debt`, `debt_by_bank`. 국가별은 지금대로: `written_off`, `burst_nation`.

없애는 것: `venture`, `is_venture`, `venture_premium`, `nation_borrows` (`nation_count` 아래의 장부가 국가의 장부), `AssetMarketKind::Venture` (값 2는 다시 쓰지 않음). 주식시장의 `MarketHeated.node`와 `MarketBurst.node`는 대륙의 노드 `nodes.level_start(WorldLevel::Continent) + continent`입니다 **[Planner]**.

마지막 호출처가 없어질 때까지 남기는 것 **[Review 12-22]**: `exchange_node`와 `venture_lender`입니다. 둘 다 노드 표만 읽습니다. 작업마다 빌드가 되게 하려는 것이며, 작업 4가 `short_bank`와 옛 면허 명령을 고칠 때 함께 없앱니다. `venture(continent)`를 부르던 곳은 `stock(continent)`를 읽습니다. 이 작업부터 `short_market`은 시설이든 원정대든 그 주식의 대륙을 돌려줍니다. 그 값이 주식시장의 번호입니다. `traded`와 `ShortLicences`가 그 번호로 읽고, `ShortLicences::new(markets.count(), nations)`는 작업 4가 대륙 수로 바꿀 때까지 모든 번호를 덮습니다. `BuyShortLicence::market`은 작업 4가 명령을 다시 쓸 때까지 어느 `kind`든 `(stock(continent), nation)`을 줍니다.

**시스템에서 달라지는 것** (`asset_markets.rs`의 나머지는 그대로):

- `fundamentals`: 장부별 담보는 지금대로이고, 원정대의 가계 보유분은 출항 항구 국가의 장부로 갑니다 (M1). 시장의 가치(M2)는 그 시장에 속한 장부들의 담보를 더한 값입니다. 주식시장은 그 대륙 국가들의 가계가 가진 시설·원정대 주식의 내재가치 합이고, 부동산 시장은 장부 하나이므로 토지는 지금처럼 움직입니다. M2의 "시장의 모든 주식"은 둘째 문장과 함께, 지금의 국가별 값을 더한 것으로 읽습니다. 발행 주식 전부를 세면 P1의 신용 항과 P3의 레버리지가 몇 배로 작아지는데, 설계는 둘 다 그대로 둔다고 적었습니다 (3.2). 은행 주식은 프리미엄으로 값이 매겨지지만(U2) 4a에서처럼 시장의 가치에는 들어가지 않습니다 **[Planner]**.
- `week`: `credit`은 장부별로 돌고 결과를 그 장부의 시장에 더합니다. 그 합으로 시장마다 한 번 가격을 조정합니다. `credit`은 `premium`, `phase`, `expectation`을 `market_of_book`에서 읽고, 그 밖에는 바뀌지 않습니다.
- `reprice`: 신용 항을 시장 가치로 나눕니다. 주식은 유휴 자금 가중치가 하나입니다 (`market_idle_weight`).
- `idle_money`: 주식시장의 유휴 자금은 그 대륙 국가들의 노드 합입니다 (M2).
- `publish`: 레버리지는 `market_debt` ÷ (프리미엄 × 시장 가치).
- 주식시장의 `burst`: 그 대륙의 모든 국가에 `burst_nation`을 세웁니다. 부채 비중 검사는 없습니다 (지금 주식 붕괴가 무조건인 것과 같음, P5) **[Planner]**. 토지는 그대로.
- `groups_trade`는 시설이 있는 대륙의 `stock_premium`을 읽습니다 (M6).
- `share_price`, `venture_price`, 은행 주가(`shares.rs:257`)는 그 주식 대륙의 `stock_premium`을 읽습니다 (U2).
- 번호 매기기 **[Review 12-22]**: 시장(`continent_count + node_count`)과 장부(`nation_count + node_count`)는 이제 번호도 길이도 다릅니다. 한쪽의 배열을 다른 쪽의 번호로 읽지 않습니다. 장부마다 두는 것(대출자, 담보, `debt`, `debt_by_bank`)은 장부 번호로, 시장마다 두는 것(가치, `idle`, 프리미엄)은 시장 번호로 읽습니다. `close_quarter`와 `publish`는 시장의 부채를 `market_debt`에서 받아 `debt_history`에 적습니다. 부동산 시장 `m`의 `burst`는 장부 `nation_count + (m - continent_count)`를 상각하고, 주식시장의 `burst`는 그 대륙 국가들의 장부를 상각합니다. `node_of(m)`은 주식시장이면 대륙의 노드, 부동산 시장이면 `m - continent_count`입니다. 국가가 없는 대륙에는 장부가 없습니다. 그 시장은 프리미엄 `ONE`, 평온 상태로 남고 `week`, `close_quarter`, `burst`가 건너뜁니다 **[Planner]**.

저장: `Component::version` 4, `reads_version(v) == (v == 4)`. 쓰기와 읽기는 새 배치를 따르고 "continents == 0" 분기는 없습니다.

- [ ] **1단계: 실패하는 테스트** (`tests/stock_market.rs`):
  - `one_premium_prices_facility_venture_and_bank_shares`: `premium[stock(c)]`를 2.0으로 두면 대륙 `c`의 시설 주식, 원정대 주식, 은행 주식이 각각 내재가치의 두 배이고 다른 대륙 주식은 그대로입니다.
  - `market_value_is_the_sum_of_its_nations`: `stock(c)`의 가치가 그 대륙 국가들의 가계가 가진 시설·원정대 주식의 내재가치 합과 같습니다. 그룹, 펀드, 국고, 플레이어가 가진 주식은 들어가지 않습니다. 국가가 하나뿐인 대륙에서는 지금의 거래소 가치와 원정대 시장 가치를 더한 값이 나옵니다.
  - `margin_debt_of_the_market_is_the_sum_of_its_nations`: 한 대륙의 두 국가 장부에 부채 100과 250이 있으면 `market_debt(stock(c))`는 350이고 분기 말의 `published_leverage`는 350 ÷ (프리미엄 × 가치)입니다.
  - `two_nations_of_a_continent_move_together`: 한 국가에서만 마진 신용이 나가도 그 주에 두 국가의 주가가 같은 비율로 움직입니다.
  - `stock_burst_stops_credit_in_every_nation_of_the_continent`: 프리미엄 2.5(`market.burst_permille`)에서 시장이 붕괴하고, 다음 분기에 그 대륙의 모든 국가가 `CREDIT_CRUNCH`이며 다른 대륙 국가는 이 때문에 걸리지 않습니다.
  - `venture_shares_are_collateral_of_the_port_nation`: 항구 국가의 장부가 원정대의 가계 보유분 × 내재가치를 담보로 갖고 다른 장부에는 없습니다.
  - `older_market_section_is_refused`: `agents.asset_markets`가 버전 3인 저장은 불러오지 못합니다.
  - `coins_hold_through_a_margin_quarter`: 마진 신용을 켜고 13주, 매주 `common::assert_conserved`.
  - `idle_money_of_a_stock_market_sums_its_nations`: 한 대륙의 두 국가에 놀고 있는 돈이 100과 250이면 시장의 `idle`은 350이고, 분기의 `expectation`은 그 합에서 나온 값입니다.
- [ ] **2단계:** 돌립니다. 컴파일 실패 또는 테스트 실패.
- [ ] **3단계:** `AssetMarkets`, 저장, 접근 함수를 바꿉니다. 컴파일러가 짚는 읽는 곳을 모두 고칩니다. 알려진 곳은 **파일**에 있습니다.
- [ ] **4단계:** 위 목록대로 시스템을 바꿉니다.
- [ ] **5단계:** `tests/private_banks_margin.rs`와 `tests/systems_securities.rs`에서 시장을 국가 번호로 가리키거나 원정대 시장을 쓰는 경우를 고쳐 씁니다. 각 경우가 증명하던 것은 지킵니다. `margin_draw_never_uses_term_money`는 뜻이 바뀌지 않은 채 통과해야 합니다.
- [ ] **6단계:** 1단계 테스트, 그다음 `-E 'test(/^(stock_market|private_banks_margin|systems_securities|serde_roundtrip)::/)'`.

**통과 기준:** 6단계 통과. 그리고 `credit`, `lend`, `take`, `write_off`, `add_debt`의 `git diff`에 `market_of_book`에서 읽는 세 곳과 국가 장부 판별만 보입니다.

**벤치.** 요청하지 않습니다. 매주 하는 일은 지금과 같고 대륙별로 더할 뿐입니다.

### 작업 3: 거래 장소

**파일:**
- 생성: `src/agents/trade_place.rs` (`src/agents/mod.rs`에 `mod` 줄)
- 수정: `src/commands/securities.rs:58-98`과 그 검사를 쓰는 명령 여섯 개, `src/commands/private_bank.rs:289-380` (은행 주식 매수·매도만), `src/commands/reject.rs`
- 테스트: `tests/stock_market.rs`, `tests/player_commands_b.rs`, `tests/reject_reasons.rs`

**인터페이스 — 내놓는 것:**

```rust
pub enum TradePlace { Local, Unified { home: i32, far: i32 } }   // 대륙 번호

/// `nation`의 통합 거래소 노드: 수도 `nodes.core[banks.nation_node(nodes, nation)]`
/// (`metal_purchases.rs:374`와 같음)에 `NodeBanks::is_branch`가 성립하면 수도, 아니면 -1 (M3).
/// 계층을 흡수하는 설정(`core.absorb = 1`, 출시 설정 둘 다)에서는 국가 노드 자체에 지점이 없다.
pub fn unified_exchange(nodes: &NodeTable, banks: &NodeBanks, nation: i32) -> i32;

/// 플레이어가 서 있는 곳에서 `continent`의 주식을 거래할 수 있는가 (U4, U5).
pub fn trade_place(ctx: &SimContext, continent: i32) -> Result<TradePlace, CommandResult>;

/// `far` 동전 `amount`가 `home` 동전으로 얼마인가: 그 주의 환율로 올림해서, 되바꾼 값이 `amount`에
/// 닿게 하고 (`source_to_cover`, `economy/settlement/exchange.rs:401`), 거기에 `exchange_fee`를
/// 더함. 양수 금액이면 0이 되지 않음 (M4).
pub fn cost_across(world: &WorldState, config: &SimulationConfig, amount: i64, far: i32, home: i32) -> i64;

/// 먼 대륙 지급에 앞선 환전: `cost_across`가 `Account::Player(home)`에서
/// `InternationalReserve(home)`으로, `amount`가 `InternationalReserve(far)`에서
/// `Account::Player(far)`로 가고 `journal.link_foreign`으로 잇는다. 플레이어의 home 동전이나
/// `international_reserve[far]`가 모자라면 아무것도 옮기지 않고 false.
pub fn bring_across(world: &mut WorldState, config: &SimulationConfig, (home, far): (i32, i32), amount: i64) -> bool;
```

규칙:

- `Local`: 플레이어가 이동 중이 아니고, 그 주식의 대륙에 서 있으며, 그곳이 `NodeBanks::is_branch`입니다. 지점은 도시급 이상의 노드이며 마을에는 없습니다 (DEC-040, 4a N2). 설계의 테스트 문구는 "마을 지점"이지만 이 계획은 "다른 국가의 가장 작은 지점"으로 읽습니다 **[Planner]**.
- `Unified`: 플레이어가 그 국가의 `unified_exchange`에 서 있고 주식이 다른 대륙의 것입니다. 자기 대륙 주식은 거기서도 `Local`로 거래합니다.
- 거절: 주식의 대륙에 있지만 지점이 아닌 곳은 `RejectCode::TradeOnContinent` = `"trade_on_continent"`, 문장 "Shares of this continent trade at a bank on the continent." 통합 거래소가 아닌 곳에서 다른 대륙 주식은 `RejectCode::UnifiedExchangeOnly` = `"unified_exchange_only"`, 문장 "Shares of another continent trade at a unified exchange." 이 둘이 "그 국가의 은행에서 거래" "대륙 거래소에서 거래" 문장을 대신합니다.
- `Local` 매수는 지금처럼 냅니다. `Unified` 매수는 명령이 먼저 가격만큼 `bring_across`를 부르고, 그 뒤 `Account::Player(far)`를 내는 쪽으로 해서 `Local`과 똑같이 냅니다. 그래서 파는 쪽(시설의 그룹, 또는 원정대·은행이 속한 국가의 가계. 지금의 `transfer_to_nation_households`로 지급)은 그 주식의 동전으로 받습니다. 매수의 다른 검사는 모두 환전보다 먼저 하므로 `Account::Player(far)`에 동전이 남지 않습니다. `validate`는 플레이어의 home 동전이 `cost_across`보다 적거나(`NoFunds`, "Not enough cash.") `international_reserve[far]`가 가격보다 적으면("The international banks hold too few of those coins now.", `Exchange` 명령의 문구, `commands/bank.rs:190`) 먼 대륙 매수를 거절합니다 **[Review 12-22]**.
- `Unified` 매도는 `Local` 매도와 똑같이 `Account::Player(far)`로 정산합니다. 그래서 매도 함수와 그것이 돌려주는 거스름은 그대로입니다 (`sell_venture_shares_above`, `Desk::sell_to_households`). 그 뒤 명령이 대금만큼만 `Account::Player(far)`에서 그 주식 국가에 있는 플레이어 계좌로 `deposits::pay_player`를 써서 옮깁니다 (M4, 4a D4). 그 계좌가 지갑이면 더 옮길 것이 없고, 환전은 일어나지 않습니다. 거래 계좌가 펀드이면 `pay_player`로 받는 다른 돈과 마찬가지로 매도 대금도 수익증권을 삽니다 (작업 5a). 플레이어가 한 국가에서 받는 돈에는 규칙이 하나입니다 **[Planner]**.
- 은행 주식 매수·매도(`private_bank.rs`)는 "그 은행의 지점" 대신 `trade_place`를 씁니다. 그 파일의 다른 명령은 `purse_at_branch`를 그대로 씁니다.
- `TakeUpRight`는 지금 장소 검사가 없고 앞으로도 없습니다.

- [ ] **1단계: 실패하는 테스트** (`tests/stock_market.rs`):
  - `branch_of_another_nation_sells_own_continent_shares`: 국가 B의 도시 지점에서 같은 대륙 국가 A의 시설 주식 3주를 삽니다. 대금은 `Account::Player(continent)`에서 나갑니다. `assert_conserved`.
  - `village_has_no_trade`: 같은 매수를 마을에서 하면 `trade_on_continent`로 거절됩니다.
  - `far_share_is_refused_at_a_plain_branch`: 그 도시 지점에서 다른 대륙 주식은 `unified_exchange_only`로 거절됩니다.
  - `far_share_is_bought_at_a_unified_exchange`: 국가 B의 수도에서는 같은 매수가 통과합니다. 플레이어의 자기 대륙 동전이 `cost_across`만큼 줄고, `InternationalReserve(home)`이 그만큼 늘고, `InternationalReserve(far)`가 가격만큼 줄고, 시설의 그룹이 상대 대륙 동전으로 가격을 받고, 장부가 두 다리를 잇습니다. `assert_conserved`.
  - `far_purchase_is_refused_when_the_far_reserve_is_short`: `international_reserve[far]`가 가격보다 적으면 명령이 거절되고 두 준비금과 플레이어 동전이 그대로입니다 (검토 초점 2).
  - `far_sale_pays_into_the_deposit_of_the_shares_nation`: 통합 거래소에서 팔면 그 주식 국가의 플레이어 계좌가 그 동전으로 대금만큼 늘어납니다.
  - `nation_without_a_capital_branch_has_no_unified_exchange`: `unified_exchange`가 -1이고 그 수도에서의 타 대륙 매수가 거절됩니다 (검토 초점 1).
  - `bank_and_venture_shares_trade_at_any_branch_of_the_continent`: 둘 다 같은 대륙 다른 국가의 지점에서 사고팝니다.
  - `far_venture_share_pays_the_households_of_its_nation`: 통합 거래소에서 사면 가격이 출항 항구 국가의 가계에, 현지 매수가 지급하는 것과 같이 노드별로 들어가고, `Account::Player(far)`는 처음과 같습니다.
  - `cost_across_is_never_zero_for_a_positive_amount`: home 동전의 10분의 1 가치인 통화의 far 동전 1개는 home 동전 1개 이상이 듭니다.
- [ ] **2단계:** 돌립니다. 실패.
- [ ] **3단계:** `trade_place.rs`를 쓰고 두 코드와 `as_str`을 추가합니다.
- [ ] **4단계:** `exchange_check`, `continental_check`, 은행 주식 명령의 장소 검사를 `trade_place`로 바꾸고 장소에 따라 지급합니다. 그 검사의 다른 조건(없는 시설, 팔 주식 없음, 국유)은 그대로 둡니다.
- [ ] **5단계:** `tests/player_commands_b.rs`와 `tests/reject_reasons.rs`를 새 장소와 문장에 맞춥니다.
- [ ] **6단계:** `-E 'test(/^(stock_market|player_commands_b|reject_reasons|private_banks_ownership)::/)'`.

**통과 기준:** 6단계 통과.

### 작업 4: 면허와 제동 장치

**파일:**
- 수정: `src/agents/securities.rs:98-145` (`ShortLicences`), `src/commands/securities.rs:32-56,303-396`, `src/commands/player_command.rs`와 샘플·스키마, `src/agents/shorts.rs:99-110,135-190,205-335`, `src/agents/share_capital/companies.rs:147-174,552-556,818-826`, `src/commands/private_bank.rs:47-62`, `src/commands/bank.rs:116-119`, `src/agents/balance_sheet.rs:66-82`, `src/agents/asset_markets.rs` (`week`, `publish`), `src/commands/support.rs` (`free_deposit`, `short_margin`)
- 테스트: `tests/stock_market.rs`, `tests/systems_securities.rs`, `tests/serde_roundtrip.rs`

**인터페이스:**
- 쓰는 것: `AssetMarkets::stock`, `short_flow`, `trade_place` (작업 2, 3).
- 내놓는 것: 대륙별 `ShortLicences { first_trade, licensed }`, 민간은행별 `called_turn` (국가당 둘, `PrivateBanks`의 순서), 버전 2, 옛 저장 거절. `BuyShortLicence { continent: i32, bank: i32 }` (`kind` 필드는 없어짐). `short_market(world, r, venture, asset) -> i32`는 그 주식의 대륙을 돌려줍니다. `short_bank`는 없앱니다. 공매도 증거금은 그 행이 가리키는 민간은행에 있고 (`ShortTable.bank`는 민간은행의 그룹. 전에는 국가였음), 그 은행은 주식의 국가에 속해야 합니다. 원정대는 출항 항구의 국가입니다 (`short_households`). `SellShort { venture, asset, count, bank: i32 }`. `short_value`와 `short_required`는 민간은행별입니다. `ShortTable`(`agents.shorts`)은 `bank`의 뜻이 바뀌므로 여기서 버전 3이 됩니다. 작업 6은 같은 버전 안에서 `seller`를 더합니다. 펀드의 행에서는 은행이 그 펀드의 은행입니다. 이 표는 `native_table!`에서 나옵니다. 그 매크로는 옛 버전을 모두 읽고 `since` 열을 하나만 받기 때문입니다. `PrivateBanks`처럼(`private_banks/mod.rs:90`) 손으로 쓴 `Component`로 두고 `version() == 3`, `reads_version(v) == (v == 3)`으로 합니다. 작업 2부터 `short_bank`와 옛 면허 명령 때문에 남겨 둔 `AssetMarkets::exchange_node`와 `venture_lender`는 여기서 없앱니다 **[Review 12-22]**.

규칙:

- 면허는 그 대륙의 주식을 거래할 수 있는 곳(`trade_place`가 `Ok`)에서 삽니다. `first_trade[continent]`부터 `short.licence_weeks`(52주)가 지나야 하고, 명령이 지정한 민간은행에 `short.licence_deposit`만큼의 자유 요구불예금이 있어야 합니다. 그 은행은 그 대륙의 국가에 속해야 합니다 (S1). 수수료는 그 은행의 자기 계정으로 갑니다. 보증 수수료와 같은 방식입니다 (`private_banks/guarantee.rs:28`). 회사는 필요 없습니다 (4a D2). 수수료는 플레이어가 그 대륙의 동전으로 냅니다. `Unified`에서는 매수와 마찬가지로(작업 3) 명령이 먼저 수수료만큼 `bring_across`를 부릅니다. 그래서 국제은행 밖으로 대륙을 건너는 동전이 없습니다 **[Planner]**.
- `SellShort`는 주식의 국가에 속한 민간은행을 지정합니다. 매도 대금은 그 은행의 플레이어 요구불예금으로 들어가고, 증거금은 `free_in(Account::BankVault(bank))`로 검사합니다. 한 자산의 공매도는 한 은행에 둡니다. 다른 은행에서 더 팔면 "This short is held at another bank."로 거절합니다. `CoverShort`와 빌린 주식의 수수료는 그 행의 은행에서 냅니다. "the exchange's bank"라고 하던 거절 문구 둘은 "this bank"로 바꿉니다. `SharesView.shorts`(`views.rs:263`)에서 공매도 옆의 숫자는 국가가 아니라 민간은행의 그룹입니다. 이 경로들 어디에서도 국가 계정을 읽거나 국가 계정으로 지급하지 않습니다.
- 공매도의 은행을 읽는 곳은 이제 모두 국가 번호 대신 민간은행의 그룹을 받습니다. 둘 다 `i32`라서 컴파일러가 하나도 짚어 주지 않습니다 **[Review 12-22]**. 여기서 바꾸는 곳:
  - `Desk::pay_fee`, `Desk::margin`, `Desk::settle`(`shorts.rs:242-335`)과 `Consolidation::payable`(`companies.rs:818`)은 플레이어의 예금을 `free_in(Account::BankVault(bank))`로 읽고 그 금고에서 내며, 청구권은 `deposits::take_claim`으로 줄입니다. 전에는 `BankState::player_deposit[bank]`를 읽고 `NationalCustody(bank)`에서 냈습니다.
  - `called_turn`을 도는 주간 루프는 칸 `2 * nation + i`를 `PrivateBanks::of_nation(nation)[i]`로 바꿉니다. `short_value`와 마진콜의 행은 그 그룹으로 읽습니다.
  - 은행의 국가는 `PrivateBanks::nation_of(bank)`입니다. `nation_node`, 사건 `ShortCalled`와 `ShortsCovered`, 그룹이 없는 시설의 수수료를 받는 가계에 씁니다.
  - "The deposit holds the margin on short sales." 제한은 `BankTransfer`(`commands/bank.rs:116-119`)에서 `PrivateBankTransfer::validate`(`commands/private_bank.rs:47-62`)로 옮깁니다. `free_in(BankVault(bank))`에서 출금액을 뺀 값이 `short_margin(ctx, bank, short_open_share)`보다 적으면 출금을 거절합니다.
  - `collateral_value`(`balance_sheet.rs:66-82`)는 은행별 `short_required`를 그 은행 금고의 자유 예금에서 빼고(0 아래로는 내려가지 않음), 국립 예금에서는 더 빼지 않습니다.
- 작업 5 전까지 옛 규칙의 대출 둘(`buy_back`과 `pay_for_short`)은 여전히 국가에서 나옵니다. `nation = PrivateBanks::nation_of(bank)`로 `Account::BankReserve(nation)`에서 내고 `lend_to_player(.., nation, ..)`로 적습니다. 꺼내는 예금은 이미 금고의 것입니다. 작업 5가 둘 다 바꿉니다.
- `first_trade[continent]`는 그 대륙의 어떤 주식이든 첫 거래에 정해집니다. 은행 주식도 같습니다 (U2). `BuyBankShare`와 `SellBankShare`가 `traded`를 부릅니다 **[Planner]**.
- `SellShort`, `CoverShort`, 강제 환매가 거래 금액으로 `record_short`를 부릅니다. `week`에서 주식시장은 `순 마진 신용 + short_flow`로 가격을 조정하고 `short_flow`를 0으로 돌립니다 (P1, S4). 상각으로 닫힌 포지션(4a K9a)은 기록하지 않습니다.
- `publish`가 `published_short_interest`를 씁니다: 그 대륙의 열린 공매도를 전부 되사는 비용 ÷ (프리미엄 × 시장 가치) (P4).

- [ ] **1단계: 실패하는 테스트:**
  - `licence_is_per_continent`: 대륙 0의 면허로 대륙 0의 어느 국가 주식이든 공매도할 수 있고, 대륙 1의 주식은 "Short selling needs this exchange's licence."로 거절됩니다.
  - `licence_for_a_far_continent_is_bought_at_a_unified_exchange`: 플레이어의 home 동전이 수수료의 `cost_across`만큼 줄고, 먼 대륙 은행의 `Account::Group(b)`가 수수료만큼 늘며, 국제 준비금이 각자 몫만큼 움직이고, `assert_conserved`가 두 대륙 모두에서 성립합니다.
  - `short_sale_lowers_the_premium`: 같은 저장에서 세계 둘. 한쪽에서만 입력 구간에 가치 `v`만큼 공매도합니다. 한 턴 뒤 그쪽의 `premium[stock(c)]`가 다른 쪽보다 `market_credit_weight * v / 시장 가치`만큼 낮습니다 (raw 단위 1 이내, 주간 한도 적용 전).
  - `covering_raises_it_back`: 환매로 같은 크기만큼 올라갑니다.
  - `save_in_the_input_window_keeps_the_weeks_short_flow`: 공매도 뒤 저장, 불러오기, 한 턴. 프리미엄이 저장하지 않은 세계와 같습니다 (검토 초점 3).
  - `short_interest_is_published_each_quarter`.
  - `coins_hold_through_a_short_and_its_forced_buy_back`.
  - `short_margin_is_held_at_a_private_bank`: 회사가 없는 플레이어가 은행 `b`를 통해 공매도합니다. `Account::NationalCustody(nation)`과 `Account::BankReserve(nation)`은 변하지 않고, `CustodyTable`에서 `b`에 대한 플레이어의 청구권이 매도 대금만큼 늘어납니다. `assert_full_reserve`.
  - `licence_fee_goes_to_the_bank`: `Account::BankReserve`는 변하지 않고 `Account::Group(b)`가 `short.licence_fee`만큼 늘어납니다.
  - `short_at_a_bank_of_another_nation_is_refused`, `second_bank_for_one_asset_is_refused`.
  - `weekly_short_fee_is_paid_from_the_vault`: 그 행의 은행에 대한 플레이어 청구권이 수수료만큼 줄고 국가 계정은 하나도 바뀌지 않습니다.
  - `margin_call_names_the_bank_that_holds_the_short`: 공매도가 무역은행에만 있고 그 금고가 마진콜 선 아래이면 `ShortCalled`가 그 은행의 국가로 한 번 나오고, `margin_call_weeks` 뒤 강제 환매가 그 금고에서 꺼냅니다. 우체국 은행의 칸은 -1로 남습니다.
  - `margin_deposit_cannot_be_withdrawn`: 금고를 증거금 아래로 떨어뜨리는 `PrivateBankTransfer`는 "The deposit holds the margin on short sales."로 거절됩니다. 국립 예금은 자유롭게 출금됩니다.
  - `short_margin_is_not_collateral`: `collateral_value`는 금고의 자유 예금에서 그 은행의 `short_required`를 뺀 값을 셉니다.
  - `older_shorts_section_is_refused`: `agents.shorts`가 버전 2인 저장은 불러오지 않습니다.
  - `a_bank_share_trade_starts_the_licence_clock`.
- [ ] **2단계:** 돌립니다. 실패.
- [ ] **3단계:** 대륙별 `ShortLicences`와 저장. 명령과 양방향 변환, 샘플, 웹 스키마. `SellShort`와 `BuyShortLicence`에 `bank`를 넣고, `ShortTable.bank`는 민간은행의 그룹을 담습니다.
- [ ] **4단계:** `record_short`와 호출 지점 셋, 가격 조정 항, 공표 수치.
- [ ] **5단계:** `-E 'test(/^(stock_market|systems_securities|serde_roundtrip|player_commands_b|input_store|preview_equals_applied)::/)'`, 그리고 웹 게이트 (`web/`에서 `npm run lint`, `npm run typecheck`, `npm test`).

**통과 기준:** 5단계 통과.

### 작업 5: 자산 신용은 민간 신용 (K1 변경)

**파일:**
- 수정: `src/agents/shorts.rs:135-190,321-358`, `src/agents/share_capital/companies.rs:147-174,832-841`, `src/agents/share_capital/write_off.rs:82`, `src/agents/production/upkeep.rs:291`, `src/agents/ventures.rs:64-93`, `src/agents/balance_sheet.rs`, `src/commands/bank.rs:247-275`, `src/views/private_banks.rs:204` (`loan_room`)
- 테스트: `tests/stock_market.rs`, `tests/systems_securities.rs`, `tests/share_capital.rs`, `tests/bank_commands.rs`

**인터페이스 — 내놓는 것:**

```rust
/// 공매도자의 증거금을 맡은 은행이 자기자본으로 빌려줄 수 있는 금액: `resolution::under_floor`
/// (그 자리에서 읽음, 4a B1)나 `resolution::resting`(한 주 전에 고정됨)이 성립하면 0,
/// 아니면 `Account::Group(bank)`의 동전 중 `liquidity_floor`를 넘는 부분 (변경 B).
pub(crate) fn short_loan_room(world: &WorldState, r: Refs, bank: i32) -> i64;

/// 주식, 토지, 원정대 주식을 뺀 `collateral_value` (변경 A).
pub fn collateral_without_assets(world: &WorldState, r: Refs, continent: i32) -> i64;

/// 플레이어가 `lender`에게서 더 빌릴 수 있는 금액: 민간은행은 담보 전체. 국립은행은 자산을 뺀
/// 담보에서 국립 대출자에게 진 빚을 뺀 값이되 `credit_limit`(담보 전체에서 모든 빚을 뺀 값)을
/// 넘지 않는다. 같은 담보를 두 번 잡히지 않게 하려는 것이다.
pub fn credit_limit_at(world: &WorldState, r: Refs, continent: i32, lender: LenderId) -> i64;
```

- [ ] **1단계: 실패하는 테스트:**
  - `forced_buy_back_is_lent_by_the_margin_bank`: 예금이 400 모자란 공매도가 환매됩니다. `Account::BankReserve(nation)`과 그 국가의 다른 민간은행은 변하지 않고, 증거금 은행의 그룹 현금이 400 줄어듭니다. 플레이어의 `LoanTable` 행이 그 은행을 가리키고 `capital_part`가 잔액과 같습니다. `assert_conserved`, `assert_full_reserve`.
  - `buy_back_covers_fewer_shares_when_the_bank_has_no_coins`: 증거금 은행이 유동성 하한에 있을 때, 그리고 자본 하한 아래에 있을 때 (4a B1) 각각, 예금과 플레이어 동전으로 낼 수 있는 만큼만 환매되고 대출 행은 생기지 않습니다.
  - `dividend_on_a_short_is_lent_privately`: `pay_for_short`에 대해 같은 검사.
  - (변경 A) `national_bank_lends_nothing_on_shares_or_land`: 담보가 10,000어치 주식뿐인 회사를 가진 플레이어는 국립 대출 1도 "Not enough collateral."로 거절되고 민간 대출은 10,000의 `loan_to_value`까지 받습니다. 10,000어치 상품이 더 있으면 국립 한도는 상품만의 `loan_to_value`입니다.
  - (변경 A) `national_and_private_loans_share_one_limit`: 담보가 10,000어치 상품뿐일 때, 민간 대출을 10,000의 `loan_to_value`만큼 받고 나면 국립 한도는 0이고 `margin_shortfall`은 0을 넘지 않습니다.
- [ ] **2단계:** 돌립니다. 실패.
- [ ] **3단계:** `short_loan_room`. `buy_back`은 예금을 `free_in(Account::BankVault(bank))`로 읽고 `deposits::pay_from`으로 꺼냅니다. `pay_for_short`가 지급하는 상대는 한 국가의 가계로, 계정이 여럿이고 받는 쪽 하나가 아닙니다. 그래서 `transfer_to_nation_households`를 그대로 쓰되 내는 쪽을 `Account::BankVault(bank)`로 하고, 지급한 만큼 `deposits::take_claim`으로 청구권을 줄입니다. 둘 다 대출은 그 은행의 자기 계정 `Account::Group(bank)`에서 `TransferKind::Loan`으로 `short_loan_room`까지 받습니다. `lend_to_player`는 `LenderId`(`LenderId::bank(bank)`)를 받고, `record_player_loan`에는 여전히 국가 번호 `PrivateBanks::nation_of(bank)`를 넘깁니다. `pay_for_short`는 `pay_for_short(world, r, (bank, households), amount, dividend: bool) -> i64`가 됩니다. `r`은 `short_loan_room`에 쓰며 `pay_out_venture`와 `Consolidation::pay`를 거쳐 넘깁니다. `dividend`는 `upkeep.rs`와 `ventures.rs`에서 true, 잔여재산(`write_off.rs:82`)과 단주 정산(`companies.rs:840`)에서 false이고, 작업 6a가 읽습니다. `buy_back`의 `available`은 지갑 대신 `short_loan_room`을 셉니다.
- [ ] **4단계 (변경 A):** `collateral_without_assets`, `credit_limit_at`. `TakeLoan::validate`와 `loan_room`이 `credit_limit_at`을 씁니다.
- [ ] **5단계:** `-E 'test(/^(stock_market|systems_securities|share_capital|bank_commands|private_banks_views|private_banks_lending)::/)'`.

**통과 기준:** 5단계 통과. `grep -n "BankReserve\|NationalCustody" src/agents/shorts.rs src/commands/securities.rs`의 출력이 없고, `src/agents/share_capital/companies.rs`의 `pay_for_short`에도 둘 다 나오지 않습니다.

### 작업 5a: 플레이어의 거래 은행 (변경 C)

**파일:**
- 수정: `src/agents/private_banks/mod.rs:41,210,262-274` (`player_main_bank`와 그 검사), `src/agents/private_banks/deposits.rs:159-188` (`player_account_in`, `pay_player`), `src/commands/private_bank.rs` (`SetMainBank`), `src/views/private_banks.rs:362`
- 테스트: `tests/stock_market.rs`, 그리고 D4에 따라 국립 보관 계정을 기대하는 모든 테스트

**인터페이스 — 내놓는 것:**

```rust
/// In `player_main_bank`: the player's dealing bank in this nation is the national bank's custody.
pub const MAIN_NATIONAL: i32 = -2;
```

규칙:

- `player_main_bank[nation]`은 민간은행의 그룹(그 요구불 금고), `fund::fund_holder(bank)`(그 은행의 펀드), `MAIN_NATIONAL`, 또는 없음을 뜻하는 -1을 담습니다. 기본값은 계속 우체국 은행의 금고이고, 회사를 세운다고 저절로 바뀌지 않습니다.
- `player_account_in`: 민간은행이면 회사 유무와 상관없이 그 금고입니다. 펀드면 지갑입니다. 펀드의 동전은 플레이어의 것이 아니므로 플레이어 이름으로 거기서 지급하면 안 됩니다. `MAIN_NATIONAL`이면 회사가 있을 때 `NationalCustody(nation)`, 없을 때 우체국 은행의 금고입니다. -1이면 지갑입니다.
- `pay_player`는 펀드인지를 `player_main_bank`에서 직접 읽습니다. 지급자가 그 국가의 플레이어 지갑(`purse_in`)에 내고, 이어서 `fund::subscribe`가 받은 금액으로 수익증권을 삽니다. 보유자는 그 지갑이며 `BuyFundUnits`와 같습니다 (`commands/private_bank.rs:227`). 한 좌도 못 사는 동전은 `subscribe`의 규칙대로 지갑에 남고, 펀드가 수익증권을 팔지 않을 때는 전액이 지갑에 남습니다. 플레이어 대신 상환해 주는 일은 없습니다. 플레이어가 낼 돈(작업 6a의 세금 포함)을 수익증권에서 가져가지 않습니다. 수익증권은 결제 수단이 아니기 때문입니다 (보고서 2의 준화폐 규칙).
- `SetMainBank`는 플레이어에게 회사가 있을 때만 `MAIN_NATIONAL`을 받고, 없으면 "The national bank serves only a company."로 거절합니다. 그 국가 두 민간은행의 금고와 펀드는 회사 유무와 상관없이 받습니다.
- 저장된 `player_main_bank`의 검사(`private_banks/mod.rs:274`)는 국가마다 두 민간은행, 각 은행의 `fund::fund_holder`, `MAIN_NATIONAL`, -1을 받아들입니다. 지금은 두 은행만 받아서 펀드를 고른 저장이 불러와지지 않습니다 **[Review 12-22]**. 섹션 버전은 바뀌지 않습니다. 이 패키지가 이미 옛 저장을 거절합니다.

- [ ] **1단계: 실패하는 테스트:**
  - `with_a_company_the_player_chooses_where_income_lands`: 회사가 있고 주거래가 무역 은행이면 배당이 무역 은행에 대한 플레이어의 청구권을 늘리고 `NationalCustody(nation)`은 그대로입니다. `MAIN_NATIONAL`이면 보관 계정이 늘어납니다.
  - `national_custody_as_main_needs_a_company`.
  - `main_national_without_a_company_pays_into_the_postal_bank`.
  - `income_lands_in_fund_units_when_the_fund_is_the_dealing_account`: 주거래가 무역 은행의 펀드이면 배당 1,000이 플레이어의 수익증권을 `units_for(1000, price)`만큼, `Account::BankFund(bank)`를 1,000만큼 늘립니다. 금고와 보관 계정은 변하지 않습니다. `assert_conserved`.
  - `income_too_small_for_a_unit_stays_in_the_purse`.
  - `a_fund_dealing_account_can_be_caught_in_a_redemption_queue`: 붕괴 뒤 플레이어가 수익증권 전부의 상환을 청구합니다. 펀드는 청구보다 적게 지급하고 `FundRedemptionShort`를 냅니다. 같은 은행의 요구불예금은 그 주에 전액 지급됩니다.
  - `every_dealing_account_survives_save_and_load` (`tests/serde_roundtrip.rs`): 펀드, `MAIN_NATIONAL`, -1이 각각 저장한 그대로 불러와집니다.
- [ ] **2단계:** 돌립니다. 실패.
- [ ] **3단계:** 상수, `player_account_in`, `pay_player`, `SetMainBank`, 검사, 뷰.
- [ ] **4단계:** `-E 'test(/^(stock_market|private_banks\w*|bank_commands|share_capital|player_commands_b)::/)'`.

**통과 기준:** 4단계 통과.

### 작업 6: 펀드의 공매도

**파일:**
- 수정: `src/agents/securities.rs:20-31` (`ShortTable`), `src/agents/shorts.rs`, `src/agents/private_banks/fund.rs`, `src/agents/share_capital/companies.rs:71,503,552,602,806-842` (`Consolidation`), `src/agents/share_capital/write_off.rs:31,82`, `src/agents/production/upkeep.rs:282-291`, `src/agents/ventures.rs:86-92`, `src/agents/asset_prices.rs:275-291`, `src/agents/bank_statistics_tests.rs:205-209`, `src/views.rs:402`, `tests/common/banks.rs:36` (`assert_company_shares`)
- 테스트: `tests/stock_market.rs`, `tests/private_banks_fund.rs`, `tests/share_capital.rs`

**인터페이스:**
- 쓰는 것: `fund_short_permille` (작업 1), `record_short` (작업 4), `stock(continent)`의 `AssetMarkets::phase`.
- 내놓는 것: `seller: i32` 열을 가진 `ShortTable` 버전 3 (`PLAYER_HOLDER` 또는 `fund::fund_holder(bank)`). `find(seller, venture, asset)`, `held(seller, venture, asset)`, `add(seller, venture, asset, bank, count)`, `rows_of(venture, asset) -> Vec<usize>`, `total_held(venture, asset) -> i64` (모든 매도자). `fund::open_short_cost(world, r, fund) -> i64`. `fund::short_step(ctx)`는 `fund::step`에서 좌당 가격 뒤에 부릅니다.

S3가 말하지 않는 곳의 규칙 **[Planner]**:

- 펀드는 자기 국가의 시설 주식만 공매도합니다. 원정대와 은행 주식은 플레이어에게만 둡니다. 빌려줄 그룹이 없기 때문이며 나중에 넓힐 수 있습니다.
- `phase[stock(continent)]`가 `HEATED`인 동안 그 대륙의 각 펀드가 시설을 번호 순으로, `SellShort`의 대여 한도(`lent_share_limit`, 밖에 풀리지 않은 주식)가 허용하는 만큼 공매도합니다. 열린 공매도의 환매 비용이 `fund_value`의 `fund_short_permille`에 닿으면 멈춥니다. 사는 쪽은 플레이어 때와 같이 그 국가의 가계입니다.
- 증거금은 펀드 자기 동전 안에 있습니다. 펀드의 동전(매도 대금 포함)이 열린 공매도 비용의 `short.open_permille`(150%) 이상일 때만 새로 엽니다. `short.call_permille`(130%) 아래로 내려간 주에는 `raise_coins`로 동전을 마련한 뒤 동전이 닿는 만큼 바로 되삽니다. 펀드에는 콜에 답할 사람이 없으므로 유예 주가 없고, **펀드에게는 어떤 대출도 나가지 않습니다**.
- 시장이 `HEATED`를 벗어나면(진정되든 붕괴하든) 펀드는 공매도를 전부 되삽니다.
- 펀드는 연 `short.fee_permille`을 주 단위로 시설의 그룹에 내고, 공매도한 주식의 배당과 잔여재산(4a K7, K9a)도 자기 동전으로 냅니다.
- `fund_value`에서 `open_short_cost`를 빼므로 좌당 가치가 빌린 주식을 이익으로 세지 않습니다. 그 값은 0 아래로 내려가지 않습니다. 좌는 최악의 경우 가치가 없을 뿐이고, `funds_are_sound`(`fund.rs:513`)가 0 이상의 단가를 요구합니다 **[Review 12-22]**.
- 한 자산의 공매도 주식 수를 세는 곳은 그 자산의 모든 행을 읽습니다 (`total_held`): 대여 여력, 배당 루프, 주식 수 조정, 상각, `assert_company_shares`, `published_short_interest`. 플레이어의 증거금을 지키는 곳은 플레이어의 행만 읽습니다 (`seller == PLAYER_HOLDER`): `short_required`, `short_value`, `Desk::margin`, `Desk::pay_fee`, 뷰. 같은 은행에 있는 펀드의 행은 플레이어의 증거금을 올리지 않고, 플레이어의 예금으로 환매되지도 않습니다 **[Review 12-22]**. `Consolidation::short`는 매도자마다 한 항목(`Vec<(seller, bank, cost, kept)>`)이 되고, `payable`은 플레이어의 항목은 플레이어의 금고를, 펀드의 항목은 `Account::BankFund(bank)`를 검사합니다. `pay_for_short`는 매도자를 받습니다. 펀드는 `Account::BankFund(bank)`에서 펀드의 동전 함수를 통해 내며 동전 열을 직접 고치지 않습니다. 공매도로 내야 할 돈에 동전이 모자라는 곳에서는 어디서든 먼저 `raise_coins`를 부릅니다: `HEATED`를 벗어날 때의 환매, 130% 아래의 마진콜, 수수료, 배당, 잔여재산. 그래도 모자라는 부분은 내지 않으며 대출은 없습니다 **[Planner]**.

- [ ] **1단계: 실패하는 테스트:**
  - `heated_market_makes_funds_sell_short_to_their_limit`: 분기 말 프리미엄 1.5(`market.heated_permille`)이고 대여 여유가 충분하면, 다음 몇 주 뒤 각 펀드의 `open_short_cost`가 가치의 50/1000에서 주식 한 주 가격 이내이며 그 위는 아닙니다. 매도한 주의 `short_flow`는 음수였습니다.
  - `calm_market_opens_no_fund_short`.
  - `funds_cover_when_the_market_leaves_heated`: 붕괴 뒤 펀드의 행이 모두 없고 펀드의 동전은 매도 대금에서 환매 비용을 뺀 만큼 늘었습니다.
  - `fund_covers_without_a_loan`: 주가가 두 배가 되면 펀드가 자기 동전으로 되삽니다. `BankFund`가 들어간 `TransferKind::Loan`이 없습니다. `funds_are_sound` (검토 초점 4).
  - `unit_value_counts_open_shorts`: 공매도를 열어도 `unit_value`가 반올림 외에는 변하지 않습니다.
  - `regrouping_changes_player_and_fund_shorts_alike`: 무상증자가 두 행을 `share.regroup_ratio`배로 만듭니다 (검토 초점 5).
  - `write_off_closes_both_shorts`: 두 매도자가 잔여재산을 내고 두 행이 닫힙니다.
  - `coins_hold_through_a_fund_short`.
  - `a_fund_short_never_raises_the_players_margin`: 플레이어와 펀드가 같은 은행에서 공매도 중일 때, 그 은행의 `short_required`, 마진콜, 강제 환매는 플레이어의 행만 셉니다.
  - `unit_value_is_never_negative`: 공매도한 주식의 값이 열 배가 되면 펀드의 좌당 가격은 0이고 저장은 여전히 불러와집니다.
- [ ] **2단계:** 돌립니다. 실패.
- [ ] **3단계:** `seller`가 있는 `ShortTable`, 저장(버전 3, 옛 저장 거절), 모든 호출 지점.
- [ ] **4단계:** `short_step`, 증거금 규칙, `fund_value`.
- [ ] **5단계:** `-E 'test(/^(stock_market|private_banks_fund|share_capital|systems_securities|serde_roundtrip)::/)'`.

**통과 기준:** 5단계 통과. 패키지에서 가장 큰 작업입니다. 한 번에 검토할 수 없으면 빌더가 3단계 뒤에서 표 변경과 펀드 규칙으로 나눕니다.

### 작업 6a: 주식 소득세

**파일:**
- 생성: `src/agents/share_income.rs` (그리고 `src/agents/mod.rs`의 `mod` 줄)
- 수정: `src/agents/income_tax.rs` (`execute`), 플레이어의 매수·매도·공매도·환매·상각·주식 수 변경 경로 (`src/commands/securities.rs`, `src/agents/shorts.rs`, `src/agents/share_capital/`, `src/agents/ventures.rs`, `src/agents/private_banks/shares.rs`, `src/agents/bank_seizure.rs:103-170`의 `sell_shares`와 `sell_venture_shares`, `src/agents/private_banks/resolution.rs:78-96`의 `write_off_bank`), `src/agents/mod.rs:198-214` (`add_securities_tables`에 `ShareIncome` 추가), `src/views.rs`, `src/agents/private_banks/deposits.rs` (`pay_player`)
- 테스트: `tests/stock_market.rs`, `tests/serde_roundtrip.rs`

**인터페이스:**
- 쓰는 것: `player_account_in` (작업 5a), `seller`가 있는 `ShortTable` (작업 6).
- 내놓는 것: `ShareIncome`, 새 저장 섹션 `agents.share_income` 버전 1. 플레이어의 보유 하나에 행 하나(`kind`, `asset`, `cost`)와 국가별 `year_income`.

```rust
/// A holding of the player's that has a cost: shares held, or shares sold short.
pub enum Holding { Facility(i32), Venture(i32), Bank(i32), ShortFacility(i32), ShortVenture(i32) }

impl ShareIncome {
    /// Adds `coins` to the cost of a holding (for a short: to the proceeds of its sale).
    pub fn opened(&mut self, held: Holding, coins: i64);
    /// Closes `part` of `whole` of a holding for `coins` and adds the gain to `year_income[nation]`:
    /// coins less the cost of that part (for a short: the proceeds of that part less coins).
    pub fn closed(&mut self, held: Holding, part: i64, whole: i64, coins: i64, nation: i32) -> i64;
}

/// The year's tax on the player's share income in `nation`; clears its `year_income`. Returns what was paid.
pub(crate) fn collect_share_income(world: &mut WorldState, r: Refs, config: &SimulationConfig, nation: i32) -> i64;
```

규칙은 위 "주식 소득세" 문단을 따릅니다. 덧붙여:

- 플레이어가 동전을 내고 주식을 받는 모든 경로가 `opened`를 부릅니다 (매수, 유상증자, 신주인수권 행사). 동전을 받고 주식을 내놓는 모든 경로가 `closed`를 부릅니다 (매도, 그룹의 자사주 매입, 잔여재산이 나오는 상각, 4a K9a). 주식 수 변경(4a K7)은 취득가를 그대로 둡니다. 단주를 동전으로 정산하면 그 부분의 `closed`입니다. 대부자의 강제 매각(`bank_seizure.rs`)과 상각으로 플레이어의 은행 주식이 소멸하는 것(`resolution.rs`, 동전 0)도 `closed`이고, 공매도의 단주 정산도 같습니다. `opened`와 `closed`는 그 주식 대륙의 동전으로 받습니다. 통합 거래소에서 `opened`는 `cost_across`가 아니라 far 동전의 가격을 적고, 환전 수수료는 취득가에 들어가지 않습니다 **[Review 12-22]**.
- 국가는 시설의 국가, 원정대는 출항 항구의 국가, 은행은 그 은행의 국가입니다.
- `pay_player`는 종류가 `TransferKind::Dividend`일 때 지급한 금액을 `year_income[nation]`에 더합니다. 거래 계좌가 무엇이든 (펀드여도) 같습니다. `pay_for_short`는 매도자가 플레이어이고 `dividend` 표시가 켜졌을 때(작업 5) 낸 금액을 거기서 뺍니다. 잔여재산과 단주 정산은 false를 넘깁니다. 각각 그 보유분의 `closed`이기 때문입니다. 이표, 지대, 잔여재산은 여기서 더하지 않습니다. 잔여재산은 상각의 `closed`로 들어갑니다.
- `collect_share_income`은 연 소득세 때 모든 국가에 대해 돕니다. `year_income[nation]`이 양수면 그 `tax.household_permille`을 `TransferKind::Tax`로 `Account::BankReserve(nation)`에 냅니다. 그 국가의 거래 계좌에서 먼저, 그다음 그 대륙의 동전에서, 있는 만큼만 냅니다. 그 뒤 `year_income[nation] = 0`.
- 뷰는 `views::share_income(ctx: &SimContext) -> Vec<ShareIncomeView>`이고 국가마다 한 행입니다: `pub struct ShareIncomeView { pub nation: i32, pub year_income: i64, pub tax: i64 }`. `tax`는 지금 `collect_share_income`이 걷을 금액으로, `year_income`이 양수이면 그 `tax.household_permille`, 아니면 0입니다. 샘플과 스키마는 작업 7에서 넣습니다 **[Review 12-22]**.

- [ ] **1단계: 실패하는 테스트:**
  - `gain_on_a_sale_is_taxed_at_the_year_end`: 플레이어가 10주를 1,000에 사고 4주를 600에 팝니다. `year_income[nation]`은 200입니다. 연 소득세 때 `Account::BankReserve(nation)`이 `tax_household.mul_int(200)`만큼 늘고, 어느 귀족 계정도 변하지 않으며, `year_income[nation]`은 0이 됩니다. `assert_conserved`.
  - `a_loss_offsets_a_gain_of_the_same_year_and_nation`, `a_net_loss_pays_nothing_and_is_not_carried`.
  - `a_short_bought_back_lower_is_a_gain`: 900에 팔고 700에 되사면 차익 200.
  - `a_dividend_received_is_taxed_with_the_gains`: 같은 국가, 같은 해에 배당 300과 차익 200이 있으면 `year_income[nation]`은 500이고 세금은 `tax_household.mul_int(500)`입니다. 같은 해의 이표와 지대는 더해지지 않습니다.
  - `a_dividend_paid_on_a_short_lowers_it`.
  - `nothing_reaches_the_state_at_the_trade_itself`: 같은 해 안의 매수와 매도 전후로 `Account::BankReserve`가 같습니다.
  - `the_tax_takes_only_the_coins_there_are`.
  - `state_holders_pay_none`: `HOLDER_TREASURY`의 보유분과 `state_owned` 시설은 어떤 과세 기준에도 더해지지 않습니다.
  - `a_save_in_mid_year_keeps_the_gain` (`tests/serde_roundtrip.rs`).
  - `share_income_view_gives_the_year_so_far`: 이익 200이 난 뒤 그 국가의 행은 200과 `tax_household.mul_int(200)`을 보여 줍니다. 순손실이면 세금은 0입니다.
  - `a_forced_sale_closes_the_holding`: 채무 불이행 뒤 대부자가 판 주식은 취득가 행을 남기지 않고, 그 손익이 `year_income`에 들어갑니다.
  - `a_far_purchase_records_the_far_price`: 통합 거래소에서 far 동전 1,000에 사서 거기서 1,000에 팔면, 환전 비용이 얼마였든 이익은 0입니다.
- [ ] **2단계:** 돌립니다. 실패.
- [ ] **3단계:** `ShareIncome`과 저장, 모든 경로의 호출.
- [ ] **4단계:** `income_tax.rs`의 `collect_share_income`, 뷰.
- [ ] **5단계:** `-E 'test(/^(stock_market|systems_securities|share_capital|serde_roundtrip|private_banks\w*)::/)'`, 그리고 `income_tax`의 단위 테스트.

**통과 기준:** 5단계 통과.

### 작업 7: 뷰와 브리지

**파일:**
- 수정: `src/views.rs:204-266,370-423,561-600`, `src/views/private_banks.rs:73`, `tests/web_fixtures.rs:750-835`, `web/src/sim/types.ts:279`
- 테스트: `tests/stock_market.rs`, `tests/private_banks_views.rs`, `tests/web_fixtures.rs`

**인터페이스 — 내놓는 것** (화면은 Codex의 일이며, 이것은 화면이 읽는 자료입니다):

```rust
pub struct ListingView { /* 지금대로 */ pub continent: i32, pub nation: i32 }
/// `continent`의 상장 시설. 플레이어가 거래할 수 없는 곳에서는 비어 있음.
pub fn exchange_of(ctx: &SimContext, continent: i32) -> Vec<ListingView>;
pub fn exchange(ctx: &SimContext) -> Vec<ListingView>;   // 플레이어가 서 있는 대륙

pub struct StockMarketView {
    pub continent: i32,
    pub premium: Fx, pub leverage: Fx, pub credit_growth: Fx, pub short_interest: Fx, // 공표된 값 (P4)
    pub phase: u8,
    pub licensed: bool, pub first_trade: i32,
    /// 지금 서 있는 곳에서 이 대륙 주식을 거래할 수 있는지: 0 불가, 1 이 지점에서, 2 이 통합 거래소에서.
    pub tradable: u8,
}
pub fn stock_markets(ctx: &SimContext) -> Vec<StockMarketView>;   // 대륙마다 하나

/// 국가별 통합 거래소 노드, 없으면 -1.
pub fn unified_exchanges(ctx: &SimContext) -> Vec<i32>;

// 천분율 필드는 설정의 `Fx`에 `mul_int(1000)`을 해서 얻는다. 반올림이라서 5‰가 4로 읽히지 않는다.
pub struct MarginTerms { pub credit_share_permille: i32, pub leverage_limit_permille: i32,
                         pub call_permille: i32, pub call_weeks: i32, pub loan_to_value_permille: i32 }
// BankView에 추가: pub margin_terms: MarginTerms   (K2: 법이 아니라 은행의 조건)
```

`SharesView.shorts`는 플레이어의 행만 보여 줍니다. `HoldingView`에 `continent: i32`가 추가됩니다.

- [ ] **1단계: 실패하는 테스트:** `listing_names_continent_and_nation`; `exchange_lists_the_whole_continent_at_any_branch`; `exchange_of_a_far_continent_is_empty_away_from_a_unified_exchange`; `stock_markets_gives_one_row_a_continent_with_the_published_figures`; `unified_exchanges_names_the_capital_or_none`; `bank_view_carries_its_margin_terms` (설정 값 다섯).
- [ ] **2단계:** 뷰를 씁니다.
- [ ] **3단계:** `web_fixtures.rs`: `ListingView`, `HoldingView`, `BankView`가 든 샘플에 새 필드를 넣고(`exchange.json` 포함), 샘플 셋을 새로 씁니다: `stockMarkets.json`, `unifiedExchanges.json`, `shareIncome.json`(작업 6a의 뷰). `types.ts`에 각각의 스키마를 넣습니다.
- [ ] **4단계:** `-E 'test(/^(stock_market|private_banks_views|web_fixtures|serde_roundtrip)::/)'`, 그리고 웹 게이트.

**통과 기준:** 4단계 통과.

### 작업 8: 긴 단언, 붕괴 사례, 게이트, 문서

**파일:**
- 수정: `tests/common/banks.rs`, `tests/private_banks_long.rs`, `tests/stock_market.rs`, `tests/build.rs`, `tests/agents_society.rs`, `tests/world_module.rs`, `tests/old_save.rs`, `Docs/GDD/03_Decisions.md`, `Docs/GDD/systems/SYS_BANKING.md`, `Docs/GDD/02_Data_Formats.md`

**인터페이스 — 내놓는 것:**

```rust
/// K1, 매주: 이번 주에 고객 계정(`BankVault`, `NationalCustody`, `BankFund`, `BankGuarantee`,
/// `PostalTransit`)에서 나간 대출이 없다. 그리고 민간은행마다 모든 장부의 마진 부채와 플레이어가
/// 그 은행에 아직 갚지 않은 원금(`balance - interest`. 잔액에는 정기예금에 없는 이자가 들어 있다)의
/// 합이 장부상 자본과 정기예금(놀고 있는 것과 빌려준 것)의 합을 넘지 않는다.
pub fn assert_asset_credit_is_private(sim: &Simulation, what: &str);
```

요구불예금이 동전으로 덮여 있는지는 `assert_full_reserve`가 보며, 긴 테스트 파일이 이미 매 턴 돌립니다.

- [ ] **1단계:** `assert_asset_credit_is_private`를 쓰고 `tests/private_banks_long.rs`의 `check`에 넣습니다. 한 번 실패하는 것을 보입니다: `BankVault`에서 대출이 나간 테스트 전용 세계가 걸립니다.
- [ ] **2단계: 실패하는 테스트** `burst_wipes_a_bank_and_no_coin_is_lost` (`tests/stock_market.rs`): 한 은행이 자본보다 많은 마진 부채를 갖고 있습니다. 시장이 붕괴하고 콜이 부채를 상각합니다. 장부상 자본이 0 이하가 되고, `bank.resolution_weeks` 뒤 4a B2에 따라 주식이 소각되고 재자본화됩니다. 매주 `assert_conserved`와 `assert_full_reserve`가 성립하고, 그 은행에 있는 플레이어의 요구불예금은 전액 찾을 수 있으며, `Account::BankReserve`는 그 은행에 아무것도 주지 않았습니다 (K3). 이 사례는 무역 은행으로 돌립니다. 우체국 은행은 4a N8에 따라 국고가 신주 절반을 인수하며, 2026-12-22 사용자 결정으로 K3의 대상이 아닙니다. 이 사례는 그 은행에 마진 부채 말고는 동전도 다른 자산도 남기지 않습니다. 그래야 상각으로 장부상 자본이 0이 되어 4a B2가 주식을 소멸시킵니다. 동전이 남으면 병합만 됩니다 **[Review 12-22]**.
- [ ] **3단계:** 통과시킵니다. 구제 경로가 드러나면 멈추고 보고합니다. 그것은 수정이 아니라 규칙 질문입니다.
- [ ] **4단계:** 이 패키지가 바꾼 바이트 고정값(키가 바뀌었으면 `TURN0_KEYS`, 섹션 고정값)을 갱신하고 보고서에 적습니다. 도구가 0턴에서 받아 주면 `fes-golden record --fixtures fixtures --runs --until 0`으로 0턴의 시작 저장과 세계 해시를 다시 기록합니다. 아니면 `build_matches_turn0_world_hash`를 작업 9를 기다리는 것으로 보고서에 적습니다.
- [ ] **5단계:** 실행 계획 1절의 패키지 게이트. 모듈 필터에 `stock_market\w*`를 더하고 긴 테스트는 뺍니다. 그다음 웹 게이트.
- [ ] **6단계:** 문서: DEC-152가 U1-U9와 변경 A·B를 결정으로 기록하고, 준국영기업은 U6와 K3의 대상이 아니라는 사용자 결정, 그리고 주식·펀드·공매도·기업채권은 민간 자본시장이며 국가는 참여할 수 있어도 주인이 아니라는 사용자 결정도 함께 적습니다. DEC-133에는 증거금, 예금, 수수료가 민간은행에 있다는 수정도 넣습니다. 4a D4에는 변경 C(펀드 거래 계좌 포함)를, DEC-107에는 주식 소득(차익과 배당)에 대한 줄을 넣습니다. DEC-129, 130, 131, 132, 133, 134, 145는 설계 5절의 수정을 받고, DEC-145는 4a 5.1의 수정도 받습니다. `SYS_BANKING.md`와 `02_Data_Formats.md`가 따라갑니다 (섹션 버전 셋, 새 섹션 `agents.share_income`, 설정 키 둘, 명령 필드).
- [ ] **7단계:** 경로를 지정해 커밋하고 게이트 결과 줄과 함께 보고서를 씁니다.

**통과 기준:** 5단계의 결과 줄이 보고서에 있고 알려진 목록 외에 실패가 없으며, `reserve_coins_and_shares_hold_for_a_quarter`가 새 단언과 함께 통과합니다.

### 작업 9: 합류 때, 사용자 승인을 받고

패키지 빌더가 사용자 PC에서 돌리지 않습니다.

- [ ] **1단계 [사용자 결정]:** 설계 7절의 K1 검사: `cargo nextest run --profile long --run-ignored only -E 'test(/^private_banks_long::/)'`, 시드 셋, 30년, 푸시한 브랜치로 클라우드에서.
- [ ] **2단계 [사용자 결정]:** 같은 트리에서 `money_long` (기준에 두 레인이 다 들어 있으므로).
- [ ] **3단계:** 실행 픽스처: `fes-golden record`, 파일과 이유를 모두 적습니다. 실행 계획 3절 5항에 따라 마일스톤에서 합니다. 패키지를 M3 전에 푸시할 때만 여기서 하고 아니면 M3에서 합니다.

**통과 기준:** 시드 셋이 통과하거나, 실패한 주와 단언을 보고합니다.

---

## 설계 7절의 테스트가 도는 곳

| 설계의 검사 | 테스트 | 도는 곳 |
|---|---|---|
| 매주 동전 보존: 주식, 마진, 공매도, 대륙 간 | `coins_hold_through_a_margin_quarter`, `coins_hold_through_a_short_and_its_forced_buy_back`, `coins_hold_through_a_fund_short`, `far_share_is_bought_at_a_unified_exchange` | 로컬, 각각 10분 이내 |
| 거래 장소 | 작업 3의 테스트 여덟 | 로컬 |
| K1, 30년 | `private_banks_long`, 시드 셋 | **긴 실행: 합류 때, 클라우드, 사용자 승인 필요** (작업 9) |
| K1, 짧은 형태 | 새 단언이 든 `reserve_coins_and_shares_hold_for_a_quarter` | 로컬, 기본 실행에 포함 |
| 붕괴가 은행을 쓸어 냄 | `burst_wipes_a_bank_and_no_coin_is_lost` | 로컬 |
| 공매도가 프리미엄을 낮춤, 과열 때 펀드가 공매도 | `short_sale_lowers_the_premium`, `heated_market_makes_funds_sell_short_to_their_limit` | 로컬 |
| 초안 값으로 사례가 돎 | 위 전부를 400과 50으로 | 로컬 |

여기서 혼자 10분을 넘는 테스트가 나오면 `[profile.long]`에 올리고 합류 때로 미룹니다 (실행 계획 1절). 그럴 것으로 예상되는 테스트는 없습니다. 각 사례는 한 분기 이하만 돕니다.

## Planner의 선택, 2026-12-22 검토

하나씩 설계 문서, 이전 결정, 보고서, 코드와 대조했습니다. 다섯은 사용자 없이 정리됐고, 4번과 6번은 사용자가 2026-12-22에 정했습니다. 같은 날 검증 뒤에 사용자가 8번을 포함한 나머지도 쓰인 그대로 승인했습니다.

1. **정리됨 (P5, 4a E2).** 주식 붕괴는 그 대륙의 모든 국가에 신용 경색을 일으킵니다. P5는 경색이 "대륙의 시장에 대해" 온다고 하고, E2는 조건 없이 "주식 붕괴 뒤에 따라온다"고 합니다. 부채 비중 검사는 없어지는 원정대 거래소의 것이었습니다.
2. **정리됨, 그리고 바뀜 (M2, 3.2, T1).** 시장 가치는 발행 주식 전부가 아니라 지금의 국가별 값(가계 보유분)을 더한 것입니다. 작업 2 참고. 이 계획의 첫 초안은 M2를 반대로 읽었습니다.
3. **정리됨 (DEC-040, 4a N2).** 마을에는 우체국만 있고 은행 지점이 없습니다. 주식은 도시급부터 거래합니다. 설계 7절의 "마을 지점"은 틀린 표현이며 설계 문서는 그대로 둡니다. 테스트는 다른 국가의 도시 지점을 쓰고 마을에서는 거절되는 것을 확인합니다.
4. **사용자가 정함 2026-12-22 (민간 자본시장).** 증거금, 매도 대금, 면허 예금은 민간은행 요구불 금고에 두고, 수수료는 그 은행으로 가며, 공매도에 회사가 필요 없습니다. K1 감사 아래의 문단과 작업 4, 5 참고. 지금까지는 공매도 증거금이 국립 보관 계정에 있었습니다 (4a에서 구현된 DEC-133).
5. **정리됨 (S3, K1, 보고서).** 펀드 공매도: 증거금은 펀드 동전 안에서 같은 150%와 130%로 지키고, 펀드에게는 대출이 없으며(보고서: 공매도자는 주화를 빌리지 않음), 시장이 과열을 벗어나면 되삽니다 (S3는 "시장이 과열일 때"라고 함). 펀드가 자기 국가의 시설 주식만 공매도하는 것은 이 계획의 범위입니다. 제동은 어떤 주식이든 팔린 금액으로 작동하며, 넓히는 것은 밸런싱 때 정합니다.
6. **4번과 함께 정리됨.** 면허 예금은 그 대륙 민간은행의 자유 요구불예금입니다.
7. **정리됨 (기술 사항).** 주식시장의 `MarketHeated`와 `MarketBurst`는 대륙 노드를 가리킵니다. 노드 표에 대륙 노드가 있습니다 (`level_start(WorldLevel::Continent)`).
8. **2026-12-22 검증 뒤에 더한 것.** 먼 대륙 매수와 먼 대륙 면허 수수료는 새 지급 방식이 아니라 환전(`bring_across`, 작업 3) 뒤의 현지 지급입니다. 한 국가의 가계에는 지금 지급하는 코드가 그대로 지급합니다. home 동전 비용은 올림합니다. 은행 주식은 시장의 가치 밖에 둡니다. 펀드의 가치는 0 아래로 내려가지 않고, `raise_coins` 뒤에도 공매도로 낼 돈이 모자란 펀드는 가진 만큼만 내며 대출은 없습니다. 은행 주식의 첫 거래도 면허 시계를 시작합니다. 국가가 없는 대륙의 시장은 평온 상태로 남습니다.

## 사용자가 2026-12-22에 정한 질문

1. **민간은행의 뱅크런 [사용자 요청으로 2026-12-22 두 보고서와 대조].** 이 계획의 처음 답("뱅크런은 통화주의 계보에 맞지 않는다")은 너무 넓었습니다. 보고서에서 나오는 것은 이렇습니다.
   - **은행 자기자본이 지는 쪽의 런은 모든 분파에 맞습니다.** 1933년 안, Simons, Friedman(1948)은 대출을 저축자에게 판 지분 위에 올렸습니다. 대출이 부도나면 그 지분 값이 떨어지는 것으로 끝나고, 화폐량은 그대로이며 구제는 없습니다 (보고서 1의 전액 준비와 최종대부자 절, 보고서 2의 게임 규칙 표). Cochrane(2014, 원문)은 고정 가치를 약속하지 않는 청구권에는 런이 생기지 않는다고 봅니다. 엔진에는 이 형태들이 이미 있습니다. 은행 주식은 대륙 시장에서 값이 떨어집니다. 펀드 수익증권은 그때의 가치로 상환하되 "그 주에 들어온 동전만큼만" 지급하므로 (4a P4) 붕괴 때는 줄이 생깁니다. 정기예금은 손실을 비례해 부담하고 (T4 **[User]**) 중도 해지가 없습니다 (T7). 자본 하한 아래로 내려간 은행은 대출을 멈추고 보유자의 손실로 재자본화됩니다 (B1, B2, K3).
   - **요구하면 액면으로 내주면서 그동안 대출에 쓰는 청구권의 런**은 시카고 분파가 금지하는 것입니다 (Simons 1934·1936: 그런 청구권은 화폐임. 1933년 안. Friedman 1948. Cochrane). DEC-144와 U9("신용은 화폐를 만들지 않는다", 사용자 12-20)가 이 분파를 골랐습니다. 다른 분파는 금지하지 않습니다. Brunner와 Meltzer는 부분 준비를 두고 자본 요건, 공표된 최종대부 규칙, 폐쇄를 겁니다. Mints는 예금보험 쪽으로 기울었습니다. Friedman과 Schwartz(1986)는 100% 준비를 다시 주장하지 않습니다. Schwartz는 단일 은행 뱅크런을 "가짜" 위기로 분류합니다. 따라서 이것도 통화주의이지만 이 게임이 고른 분파는 아닙니다. 화폐량이 더는 주화량과 같지 않게 되고, 4b의 고정 주조 경로가 힘을 잃습니다 (Simons 1936. 보고서 2: 주화 규칙은 준화폐가 막혀 있을 때만 작동함).
   - 전액 준비에서는 요구불예금에 런이 나도 아무도 손해 보지 않습니다. 주화가 거기 있기 때문입니다. 그러니 이것은 플레이어가 저울질할 위험이 될 수 없습니다.

   **사용자가 정함 2026-12-22: 1b.** 변경 C의 거래 계좌로 민간은행의 펀드를 고를 수 있습니다 (작업 5a). 민간은행 요구불 금고는 계속 국립 보관 계정만큼 안전하고, 요구불예금의 뱅크런은 만들지 않으며, DEC-144, 4a D1·E1, U9는 그대로입니다.
2. **플레이어의 배당: 과세 [사용자 2026-12-22].** 작업 6a의 연 소득세에서 실현 차익과 함께 셉니다. 세율은 가계가 배당에 내는 것과 같습니다.

## 이 패키지에 없는 것

화면 (Codex, 클라이언트 계획). 밸런싱. 호가창, NPC의 대륙 간 거래, 자산 가격과 함께 오르는 자본 수요, 준화폐 규칙 (설계 8절). 국립은행에 맡긴 돈으로 읽는 국가 신뢰도 (사용자 2026-12-22): 4c 설계의 5.1b절로 적혔습니다 (규칙 E1~E9. 2026-12-22에 이 브랜치에 합쳤습니다). 세 번째 수치로 두는 것과 국채 가산금리에 작용하는 것은 사용자가 정했고, E2~E8도 같은 날 사용자가 승인했습니다. 맡긴 돈에서 국립은행에 진 빚은 빼고 셉니다. 구현은 4c 계획서의 작업 1A이며 패키지 C1에 있습니다. 그 절이 이 계획에서 읽는 것은 하나입니다. `MAIN_NATIONAL`(작업 5a)이면 플레이어 회사의 소득이 국립 보관 계정에 들어가 거기서 세어집니다 (E6). 민간 금고나 펀드를 거래 계좌로 두면 거기에 아무것도 더하지 않습니다. 이 계획에서 그 절을 기다리는 것은 없습니다.

## Antigravity 검증, 2026-12-22

Orca로 띄운 Antigravity 작업자가 이 계획서를 설계와 `75d3e2f7`의 코드에 대조해 읽었습니다 (보고서는 `.superpowers/sdd/unified-stock-market/agy-plan-review.md`이며 추적하지 않습니다). 지적 33건 가운데 23건이 이 계획서에 대한 것입니다: 차단 10, 주요 7, 경미 6. Planner가 차단 10건과 주요 14, 15, 17번, 19번 일부를 코드와 대조했고, 대조한 것은 사실이었습니다. 모든 지적은 위 본문에 반영했고, 규칙을 더하거나 고친 곳에는 **[Review 12-22]**를 붙였습니다. Planner가 달리 읽은 것은 셋입니다.

- 1번(작업 2가 없애는 접근자를 뒤 작업이 아직 부름)은 차단이 아니었습니다. 작업 2의 3단계가 컴파일러가 짚는 곳을 모두 고치게 하기 때문입니다. 다만 그 사이에 그 호출처가 무엇을 하는지 적혀 있지 않았고, 이제 적었습니다.
- 2번(받는 쪽 하나로는 한 국가의 가계를 나타낼 수 없음)은 새 지급 대상 타입이 아니라 먼저 환전하고 현지에서 내는 방식(`bring_across`)으로 풀었습니다.
- 30번의 줄 번호 정정은 받지 않았습니다. `term.rs:353`은 감사가 적은 대로 `fn eligible_buckets`입니다. 나머지 절반인 `short_loan_room`이 어느 검사를 읽는지는 받았습니다.

코드와 하나씩 대조하지 않고 그대로 받은 것: 16, 18, 20번과 26~29번. 작업 0이 빌드 전에 이 계획서의 줄 번호를 모두 다시 확인합니다.

## 자체 검토

- 설계 반영: U1-U3 작업 2. U4, U5, M3, M4 작업 3. U6, U9, K1-K4 감사와 작업 5 (K2의 표시는 작업 7). U7, S1, S2, S4 작업 4와 5. S3 작업 6. U8, D1은 규칙을 더하지 않으며 K3는 작업 8에서 고정. M1, M2, M5, M6, P1-P5 작업 2 (P1의 공매도 항과 P4의 공매도 잔고는 작업 4). 6절은 작업 1, 2, 4, 6, 7, 8, 9. 7절은 위 표.
- 이름: `stock_premium(continent)`, `record_short`, `short_loan_room`, `credit_limit_at`, `fund_short_permille`, `seller`, `MAIN_NATIONAL`, `year_income`, `collect_share_income`은 처음부터 끝까지 한 가지 뜻으로 씁니다.
- 사용자의 2026-12-22 결정: 변경 A와 B는 작업 5. 민간 자본시장은 작업 4와 5. 변경 C와 펀드는 작업 5a. 배당을 포함한 주식 소득세는 작업 6a. 모두 작업 8의 6단계가 기록합니다.
- 그 결정들 뒤 2026-12-22에 전체를 다시 읽었습니다. 그래서 바뀐 것: 펀드일 때 `player_account_in`은 지갑을 줍니다 (전에는 펀드의 동전 계정을 줬는데, 거기서는 플레이어의 돈을 지급할 수 없습니다). `ShortTable`의 버전은 `bank`의 뜻이 바뀌는 작업 4에서 올립니다. 먼 대륙 매도 대금은 거래 계좌를 따릅니다. 파일 지도와 작업 8의 6단계가 작업 5a와 6a가 건드리는 것을 적습니다.
- 2026-12-22에 Antigravity 검증을 반영해 고쳤습니다 (그 절 참고). 바뀐 이름: `pay_across` 대신 `bring_across`. `total_held`, `ShareIncomeView`, `share_income`은 새 이름. `pay_for_short`는 작업 5에서 `r`과 `dividend`를, 작업 6에서 매도자를 받습니다.
