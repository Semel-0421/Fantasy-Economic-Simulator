# 플랜 4 UI 구현 계획: 은행 창구와 화폐 카드 (한국어 사본)

영문 원본은 `2026-12-13-finance-ui.md`이며 원본이 기준이다.

> **에이전트 작업자용:** 필수 하위 스킬: 이 계획을 작업 단위로 구현할 때는 superpowers:subagent-driven-development 또는 superpowers:executing-plans를 사용한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다.

**목표:** 웹 게임에 은행 탭을 넣는다. 탭에는 플랜 4a와 4c의 모든 플레이어 명령에 대한 창구가 있다. 4b와 4c의 사실을 보여 주는 읽기 전용 화폐 카드도 넣는다.

**구조:** 계획은 세 단계로 나뉜다. 각 단계는 그것이 보여 주는 엔진 계획 뒤에 만든다. 단계는 먼저 엔진의 새 조회를 워커 경계 너머로 옮긴다(wasm 조회 이름, TypeScript 스키마, 엔진 픽스처 테스트가 쓰는 샘플). 그다음 웹이 이미 쓰는 방식으로 패널을 만든다. `{ node, update(...) }`를 반환하는 함수, `el`과 `button`으로 만든 DOM, 문구 목록의 텍스트, `OrderActions`를 통한 주문이다. 화면에는 규칙이 없다. 수치는 조회에서, 비용은 `previewOrder`에서 온다.

**기술 스택:** 프레임워크 없는 TypeScript, Vite, Vitest(node), 브라우저 테스트와 화면 캡처용 Playwright(Vitest 경유), 조회 이름용 Rust `fes-wasm`, `fes-sim` 조회.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-ui-design.md` (규칙 id B, C, M, E, R). 초안 배치: `Docs/superpowers/specs/2026-12-13-finance-ui-mockup.html`. 엔진 계획: 이 폴더의 `2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4c-credibility.md`.

## 전역 제약

- 단계 순서: UI-4a(작업 1–5)는 플랜 4a의 마지막 작업이 끝나고 검토된 뒤에 시작한다. UI-4b(작업 6)는 플랜 4b 뒤, UI-4c(작업 7–8)는 플랜 4c 뒤에 시작한다. 각 단계는 끝난 엔진 계획이 있는 커밋에서 분기한다.
- 모든 작업의 웹 검사는 `web/`에서 실행한다. `npm run lint`; `npm run typecheck`; `npm test`; `npm run build`; `npm run deadcode`; `npm run dup`. 단계의 마지막 작업은 `npm run test:ui`도 실행한다.
- `engine/`을 건드리는 작업은 엔진 계획의 엔진 검사도 실행한다(`cargo fmt --check`; 알려진 기준선 목록 밖의 진단이 없는 clippy; 알려진 기준선 목록 밖의 실패가 없는 `cargo test --all-features`). 에이전트 규칙 16의 턴 벤치도 돌린다.
- 한도(GDD 05): 파일은 1,000줄 이하, 함수는 80줄 이하, 10줄이 넘는 100토큰 중복 블록 없음, `eslint-disable` 주석 없음.
- 문구(R1): 새 문자열은 모두 문구 목록 id이며, 같은 작업에서 `web/src/i18n/en.ts`와 나머지 20개 문구 목록에 추가한다. 새 id는 `bank.` 또는 `money.`로 시작한다. 매개변수는 기존 id처럼 `{arg1}`, `{arg2}`이다. 조각을 이어 붙여 문자열을 만들지 않는다. `tests/i18n.test.ts`가 새 id에 대해 대체 문구 없이 통과해야 한다.
- 화면에 규칙 없음(명세 2절, R6): TypeScript는 금리, 가격, 수수료, 한도, 자격을 계산하지 않는다. 화면에 필요한데 조회에 없는 수치는 그 단계의 연결 작업에서 조회에 추가한다.
- 명세 4.2의 고정 경고(정기예금, 펀드, 주화 비축)는 모든 언어에서 뜻이 같다. 영어 문구는 각 작업에 있다.
- R2–R4: 숫자는 `formatNumber`로; 금리는 연 단위; 컨트롤은 폰에서 높이 44 px 이상이고 키보드로 닿으며 이름표가 있다; 경고 수치는 색뿐 아니라 단어나 표시도 함께 가진다.
- 조회 필드 이름은 이 계획이 아니라 엔진 계획의 구현이 정한다. 여기의 테스트는 동작과 정확한 문구를 이름 붙인다. 구현자는 연결 작업이 쓰는 픽스처 JSON에서 입력을 가져온다.
- 배치는 초안이다(명세 3절). 간격, 구역 안의 순서, 문구는 바뀔 수 있다. 명세가 나열한 요소는 빠지지 않는다. 사용자에게 할 질문은 플래너에게 간다.
- 새 의존성 없음. 게임 안 AI나 네트워크 호출 없음.
- 경로를 지정해 커밋한다(`git commit -- <paths>`). `git add -A`는 쓰지 않는다. `Packages/`, `ProjectSettings/`, `.serena/`, 빌드 산출물은 스테이징하지 않는다. 푸시에는 Copilot의 관문과 사용자의 승인이 필요하다.

## 검토 초점

1. 플레이어가 창구가 없는 곳(길 위의 노드 또는 이동 중)에 있다. 은행 탭은 제목, 지갑 줄, 문장 하나를 보여 주며 빈 목록이나 오류가 없다. 작업 2에서 테스트한다.
2. 플레이어에게 회사가 없다. 국립은행 행은 이유와 함께 닫힌 채 보이고 열 수 없다. 작업 2에서 테스트한다.
3. 엔진이 거절한 주문(신용 경색, 자본 하한 아래의 은행, 잔액을 넘는 금액, 주식 매도에 쓸 돈이 없는 가계): 이유를 보여 주고 양식은 계속 쓸 수 있으며, 일부만 체결된 주식 매도는 몇 주가 팔렸는지 말한다. 작업 3과 4에서 테스트한다.
4. 375 px 너비에서 긴 단어, 오른쪽에서 왼쪽으로 쓰는 글, 수백만 단위 수치: 독일어, 아랍어, 한국어에서 가로 넘침이 없다. 작업 5, 6, 8의 브라우저 검사.
5. 조회가 없는 단계 이전의 저장본: 탭이나 카드가 이 저장본에서는 쓸 수 없다고 말하며 아무것도 던지지 않는다. 작업 2와 6에서 테스트한다.

## 파일 지도

| 파일 | 책임 |
|---|---|
| `engine/fes-wasm/src/lib.rs` | 조회 이름 `privateBanks`, `coinage`, `credibility` |
| `engine/fes-sim/src/views/private_banks.rs`와 4b, 4c 조회 파일 | 각 연결 작업의 점검 목록에서 빠진 필드를 추가한다 |
| `engine/fes-sim/tests/web_fixtures.rs` | 새 조회마다 샘플 하나를 `web/tests/fixtures/`에 쓴다 |
| `web/src/sim/types.ts` | 세 조회의 스키마 |
| `web/src/ui/tabs.ts`, `phone.ts`, `phone.css` | 탭 `bank` |
| `web/src/ui/bank.ts` | 창구 목록, 열린 창구, 뒤로 컨트롤, `update` |
| `web/src/ui/bank_words.ts` | 순수 함수: 행과 문구(node에서 테스트) |
| `web/src/ui/bank_money.ts` | 구역: 예금, 정기예금, 대출, 주거래 은행 |
| `web/src/ui/bank_invest.ts` | 구역: 펀드, 은행 주식, 정책 |
| `web/src/ui/bank_post.ts` | 구역: 우편환 |
| `web/src/ui/bank_hoard.ts` | 구역: 주화 비축(4c) |
| `web/src/ui/money_card.ts` | 화폐 카드와 그 순수 함수 |
| `web/src/ui/purse.ts`, `market.ts`, `reports.ts` | E1, E2, E3 |
| `web/src/main.ts` | 패널을 만들고 `refresh`에서 조회를 가져온다 |
| `web/src/i18n/*.ts` (문구 목록 21개) | 새 id |
| `web/tests/ui/bank.test.ts`, `money_card.test.ts` | 순수 함수의 node 테스트 |
| `web/tests/e2e/bank.test.ts`, `web/vitest.ui.config.ts` | 브라우저 테스트와 화면 캡처 |

구현자는 한도를 지키기 위해 파일을 더 나눠도 된다.

## 공유 이름

```ts
// web/src/sim/types.ts: 조회 이름이며 wasm `view` 호출이 받는 이름이기도 하다
'privateBanks'   // 4a PrivateBanksView
'coinage'        // 4b CoinageView
'credibility'    // 4c CredibilityView

// web/src/ui/bank_words.ts
export type CounterKind = 'national' | 'postal' | 'trade' | 'postOffice';
export interface CounterRow { kind: CounterKind; bank: number; open: boolean; title: string; detail: string; main: boolean }
export function counterRows(banks: Views['privateBanks'], purse: Views['purse'], money: Views['credibility'] | null): CounterRow[];
export function purseLine(purse: Views['purse'], banks: Views['privateBanks']): string;
export function costLine(before: Views['purse'], after: CommandPreview): string;
export function soldLine(asked: number, heldBefore: number, heldAfter: number): string | null;

// web/src/ui/bank.ts
export interface Section { node: HTMLDetailsElement; update(row: CounterRow, banks: Views['privateBanks'], purse: Views['purse']): void }
export function bankPanel(names: { node(n: number): string; nation(n: number): string }, actions: OrderActions):
  { node: HTMLElement; update(purse: Views['purse'], banks: Views['privateBanks'] | null, money: Views['credibility'] | null): void };

// web/src/ui/money_card.ts
export function moneyCard(names: { nation(n: number): string; continent(n: number): string }):
  { node: HTMLElement; update(purse: Views['purse'], coinage: Views['coinage'] | null, money: Views['credibility'] | null): void };
```

`OrderActions`(`preview`, `queue`, `ordered`)와 `CommandPreview`는 `web/src/ui/finance.ts`와 `web/src/sim/types.ts`에 이미 있는 것이다. 4c 단계 전에는 호출자가 `money`에 `null`을 넘긴다.

---

## 단계 UI-4a

### 작업 1: 은행 조회를 웹으로 옮긴다

명세: R6, 그리고 4.1과 4.2의 모든 수치.

**파일:**
- 수정: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/src/views/private_banks.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `engine/fes-sim/tests/private_banks_views.rs`, `web/src/sim/types.ts`
- 생성: `web/tests/fixtures/privateBanks.json` (`web_fixtures.rs`가 쓴다)

**인터페이스:**
- 사용: 4a의 `PrivateBanksView`와 그 조회 함수.
- 산출: wasm 조회 `privateBanks`; `viewSchemas.privateBanks`; `Views['privateBanks']`.
- 점검 목록. 조회는 아래 항목을 각각 필드로 줘야 한다. 4a가 내놓지 않은 것은 추가한다.
  - 플레이어의 노드에 대해: 어떤 창구가 있는지(국립 지점, 우편 지점, 우체국, 무역 지점), 국립 보관 예금이 플레이어에게 열려 있는지(4a O5), 이 국가에서 플레이어의 주거래 은행(4a D4), 여기서 상품 값을 치를 수 있는 예금의 은행(4a D5, 없으면 없음);
  - 여기 있는 국립은행에 대해: 플레이어의 보관 잔액, 정책 대출 금리와 빌려줄 수 있는 액수;
  - 민간 은행마다: 자본; 보증을 위해 쥔 돈; 대출 금리; 대출 중인지 아니면 대출하지 않는 이유(신용 경색, 자본 하한 아래); 플레이어의 담보로 허용되는 액수; 기간마다 공시 금리와 지금 대출로 나가 있는 비율; 펀드 좌 가치와 연 수수료; 주가, 주당 마지막 배당, 플레이어가 보유할 수 있는 최대 주식 수; 한계가 있는 정책 설정; 우편환 수수료와 여기서 우편환을 보낼 수 있는 노드;
  - 플레이어에 대해 은행마다: 요구불예금, 만기 주를 가진 열린 정기예금, 펀드 좌와 그 가치, 주식, 기다리는 우편환과 그것을 찾을 노드.

- [ ] **1단계: 실패하는 테스트.** `private_banks_views.rs`에: `here_lists_the_counters_of_the_players_node`(도시는 국립, 우편, 우체국, 무역을 주고, 마을은 우체국만 준다), `national_custody_opens_with_a_company`(처음에는 false, `FoundCompany` 뒤에는 true). `web/`에: `privateBanks`를 빈 객체 스키마로 `viewSchemas`에 추가해, `tests/types.test.ts`의 기존 반복문이 빠진 픽스처 때문에 실패하게 한다.
- [ ] **2단계:** `engine/`에서 `cargo test --all-features --test private_banks_views`, `web/`에서 `npx vitest run tests/types.test.ts`를 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.** 조회에 빠진 점검 목록 필드를 추가한다. `WasmSim::view`의 `match`에 `"privateBanks"`를 추가한다. `web_fixtures.rs`에서, 플레이어가 요구불예금, 정기예금, 펀드 좌, 은행 주식 하나, 기다리는 우편환 하나를 가진 월드에서 조회를 써서 샘플의 어떤 목록도 비지 않게 한다. 그 JSON을 보고 `types.ts`에 스키마를 쓴다.
- [ ] **4단계:** 엔진 검사, 벤치, 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 2: 은행 탭과 창구 목록

명세: B1–B4, R3, R4. 검토 초점 1, 2, 5.

**파일:**
- 생성: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`
- 수정: `web/src/ui/tabs.ts`, `web/src/ui/phone.ts`, `web/src/ui/phone.css`, `web/src/main.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: `Views['privateBanks']`(작업 1), `Views['purse']`.
- 산출: 공유 이름에 있는 `CounterKind`, `CounterRow`, `counterRows`, `purseLine`, `bankPanel`. `Tab`에 `'bank'`가 추가되며 `'finance'` 뒤에 둔다. 폰에서는 탭 줄에서 숨기고, `finance`와 `log`처럼 "more"를 통해 닿는다.
- `main.ts`는 `game.view('privateBanks')`를 가져온다. "Unknown view" 오류는 `null`이 된다. `legacyReportView`가 보고서에 하는 것과 같다.

- [ ] **1단계: 실패하는 테스트.** `bank.test.ts`에, 입력은 `tests/fixtures/privateBanks.json`에서 가져온다.
  - `lists the national, postal and trade counters in that order at a city`
  - `closes the national row with its reason without a company`: `open`은 false이고 `detail`은 `"Open after you found a company · custody deposit, policy loans"`이다
  - `shows only the post office at a village`: 행 하나, `detail`은 `"Money orders only"`이다
  - `gives no row where there is no counter`
  - `marks the main bank`
  - `words a private bank row`: `"Time deposit (52 weeks) about 3.6% a year · loans 6.9% a year · your deposits 3,000"`
  - `words the purse line`: `"Coins 12,400 · deposits 3,000 · loans 1,200"`
- [ ] **2단계:** `npx vitest run tests/ui/bank.test.ts`. 기대: FAIL, 모듈이 없다.
- [ ] **3단계: 구현.** `bank_words.ts`에 `counterRows`와 `purseLine`. `bankPanel`은 제목(노드 이름), 지갑 줄, 행마다 버튼 하나를 만든다(B4). 닫힌 행은 비활성 버튼이며 이유를 그대로 보여 준다. 행이 없으면 `"There is no bank or post office here."`를, `banks === null`이면 `"Banks are not available in this save."`를 보여 준다. 행을 열면 목록이 뒤로 컨트롤이 있는 빈 창구로 바뀐다. 작업 3과 4가 이를 채운다.
- [ ] **4단계:** 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 3: 예금, 정기예금, 대출, 주거래 은행

명세: C1–C4, C10, C11. 검토 초점 3.

**파일:**
- 생성: `web/src/ui/bank_money.ts`, `web/tests/e2e/bank.test.ts`
- 수정: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`, `web/vitest.ui.config.ts`(새 브라우저 테스트를 `include`에 추가), `web/src/i18n/*.ts`

**인터페이스:**
- 사용: `Section`, `CounterRow`, `OrderActions`; 4a가 내놓는 명령: `PrivateBankTransfer { bank, amount }`, `BankTransfer { amount }`(국립 보관 예금), `OpenTermDeposit { bank, term_weeks, amount }`, `TakeLoan { lender, amount }`, `RepayLoan { lender, amount }`, `SetMainBank { nation, bank }`.
- 산출: `depositSection`, `termSection`, `loanSection`, `mainBankControl`(각각 `Section`을 반환), `costLine`.
- 모든 구역은 한 경로를 따른다(C11). 입력이 들어오면 `actions.preview`를 부른다. `Error`면 그 메시지를 보여 주고 양식을 유지한다. `Ok`면 `previewOrder`가 준 `costLine`을 보여 준다. 실행 버튼은 `actions.queue`와 `actions.ordered`를 부른다.
- 고정 문구, 영어: `"You cannot take the money out before maturity. The rate is an estimate. Loan losses are shared by depositors."`

- [ ] **1단계: 실패하는 테스트.** `bank.test.ts`에:
  - `cost line reads the change in coins from the preview`: 전 12,400 후 11,321은 `"You pay 1,079 coins."`; 12,400과 14,400은 `"You receive 2,000 coins."`
  - `cost line counts a payment from a deposit`: 주화는 그대로이고 예금이 3,000에서 2,500이면 `"You pay 500 coins from your deposit."`
  - `term rows come from the view`: 기간이 26, 52, 104인 조회는 행 세 개, 기간이 둘인 조회는 행 두 개
  - `a lender that is not lending shows its reason in place of the borrow button`
  - `an empty or zero amount leaves the action disabled`
- [ ] **2단계:** `npx vitest run tests/ui/bank.test.ts`. 기대: FAIL.
- [ ] **3단계: 구현.** 구역 네 개와 `costLine`. 창구 제목(C1)은 자본, 보증을 위해 쥔 돈(무역은행), 플레이어의 주식을 보여 준다. 국립 창구에는 예금 구역(보관 예금)과 대출 구역(정책 대출)만 있다.
- [ ] **4단계: 브라우저 테스트.** `tests/e2e/bank.test.ts`의 `plays a deposit, a time deposit, a loan and a repayment`. `tests/e2e/ui.test.ts`의 방식을 따른다(빌드, 미리보기 서버, Chromium, `tests/e2e/fixtures/` 아래의 픽스처 페이지). 도시에서 요구불예금에 500을 넣고, 500의 26주 정기예금을 열고, 창구가 허용한다고 보여 주는 만큼 빌려서 갚는다. 허용되는 것이 없으면 버튼 자리에 이유가 서 있다고 단언한다. 주문마다 지갑 줄을 단언한다. `npx vitest run --config vitest.ui.config.ts tests/e2e/bank.test.ts`를 실행한다. 기대: PASS.
- [ ] **5단계:** 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 4: 펀드, 우편환, 은행 주식, 정책

명세: C5, C6, C8, C9. 검토 초점 3.

**파일:**
- 생성: `web/src/ui/bank_invest.ts`, `web/src/ui/bank_post.ts`
- 수정: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: 명령 `BuyFundUnits { bank, coins }`, `RedeemFundUnits { bank, units }`, `SendMoneyOrder { to_node, amount }`, `BuyBankShare { bank, count }`, `SellBankShare { bank, count }`, `SetBankPolicy { bank, policy }`.
- 산출: `fundSection`, `orderSection`, `shareSection`, `policySection`, `soldLine`.
- 창구에 어떤 구역이 있는지는 명세 4.2의 표를 따른다. 창구가 팔지 않는 구역은 만들지 않는다.
- 고정 문구, 영어: `"The value moves. Nothing is guaranteed."`

- [ ] **1단계: 실패하는 테스트.** `bank.test.ts`에:
  - `a counter has exactly the sections of its kind`: 국립 2, 우편 7(예금, 정기예금, 대출, 펀드, 우편환, 주식, 주거래 은행), 무역은 4c 전에 6(예금, 정기예금, 대출, 펀드, 주식, 주거래 은행), 지배 주주에게는 정책 구역이 더해져 7, 우체국 1
  - `the policy section appears only above 50 shares`
  - `the postal bank has no policy section at any holding`
  - `a share purchase above the view's limit is refused before it is sent`
  - `a partly filled sale says how many were sold`: 요청 10, 전 30주 후 24주이면 `"6 of 10 shares were sold. Households had no more money this week."`; 후 20주이면 `null`
  - `a money order offers only the destinations the view gives`
  - `orders waiting name the node to collect them`
- [ ] **2단계:** `npx vitest run tests/ui/bank.test.ts`. 기대: FAIL.
- [ ] **3단계: 구현.** 작업 3의 경로로 구역 네 개를 만든다. 주식 구역은 마지막으로 보낸 매도를 기억하고 다음 `update`에서 `soldLine`을 보여 준다. 정책 구역은 4a O4의 설정 네 개를 조회의 한계 안으로 제한한 입력으로 보여 준다.
- [ ] **4단계: 브라우저 테스트.** `tests/e2e/bank.test.ts`에 `buys fund units and sends a money order`를 추가한다. 기대: PASS.
- [ ] **5단계:** 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 5: 지갑, 시장, 그리고 단계 관문

명세: E1, E2, 7절. 검토 초점 4.

**파일:**
- 수정: `web/src/ui/purse.ts`, `web/src/ui/market.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: `Views['privateBanks']`.
- 산출: 은행별 행이 있는 `pursePanel(...).update(purse, banks)`; 시장의 "pay from deposit" 라벨이 값을 치르는 은행의 이름을 붙인다.

- [ ] **1단계: 실패하는 테스트:** `purse lists deposits by bank, time deposits, fund units at value and loans by lender`; `purse totals are unchanged by the new rows`; `pay from deposit names the bank`; `pay from deposit is absent where that bank has no branch`.
- [ ] **2단계:** 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.**
- [ ] **4단계: 화면 캡처.** `tests/e2e/bank.test.ts`의 `captures the 4a screens`: 도시와 마을의 창구 목록, 우편, 무역, 국립 창구, 그리고 지갑. 1280×800과 375×812에서, `en`과 `ko`로(`localStorage['fes-lang']`), `test-results/bank/4a-<screen>-<lang>-<width>.png`에 저장한다. `de`와 `ar`의 375×812에서는 `ui.test.ts`의 `screen()`처럼 가로 넘침이 없다고 단언한다.
- [ ] **5단계:** 웹 검사와 `npm run test:ui`를 실행한다. 기대: PASS.
- [ ] **6단계: 사용자 관문.** 화면 캡처를 플래너에게 넘기고, 플래너가 사용자에게 보여 준다. 사용자가 요청한 것을 반영하고 4단계와 5단계를 반복한다.
- [ ] **7단계:** Copilot의 푸시 전 관문. 커밋한다. 푸시는 사용자의 승인이 있을 때만 한다.

---

## 단계 UI-4b

### 작업 6: 화폐 카드

명세: M2, M3(순도는 4c로 미룸; 지금은 지금과 주조한 주화), M5, R6. 검토 초점 4, 5.

**파일:**
- 수정: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/reports.ts` 또는 `web/src/main.ts`(카드는 금융 탭에서 보고서 옆에 둔다), `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- 생성: `web/src/ui/money_card.ts`, `web/tests/ui/money_card.test.ts`, `web/tests/fixtures/coinage.json`(`web_fixtures.rs`가 쓴다)

**인터페이스:**
- 사용: 4b의 `CoinageView`: 대륙마다 `path_target`, `coin_supply`, `gap`(목표 − 공급), `issued`; 국가마다 `nation`, `continent`, `bullion_gold`, `bullion_silver`, `minted_coins`, 그리고 매장량과 채굴 수치.
- 산출: wasm 조회 `coinage`; `viewSchemas.coinage`; 공유 이름에 있는 `moneyCard`; 순수 함수 `supplyLine(continent)`, `overPathLine(continent): string | null`, `nationRows(coinage, money, continent)`.

- [ ] **1단계: 실패하는 테스트.** `money_card.test.ts`에:
  - `words supply and path`: `"Supply 5,720,000 · path target 5,300,000"`
  - `supply under the path has no warning line`: `gap`이 0 이상이면 `overPathLine`은 `null`이다
  - `supply over the path says so`: `gap`이 −420,000이면 `"Supply is 420,000 over the path. No standard coin is minted until it is back under."`
  - `rows are the nations of the player's continent only`
  - `a row shows gold and silver bullion and the coins minted at the last mint`
  - `a missing view says so`: `coinage === null`이면 카드의 텍스트는 `"Money figures are not available in this save."`이다
- [ ] **2단계:** 실행하고 `tests/types.test.ts`도 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.** 작업 1처럼 연결한다(조회 이름, 픽스처, 스키마). 카드: 대륙 이름이 있는 제목, 경로 목표를 표시한 공급 막대, `supplyLine`, 경고 색에 문구를 단 `overPathLine`, 국가 표. `main.ts`는 `coinage`를 가져온다. "Unknown view" 오류는 `null`이 된다.
- [ ] **4단계: 화면 캡처.** `tests/e2e/bank.test.ts`의 `captures the 4b money card`. 너비, 언어, 넘침 검사는 작업 5의 4단계와 같다. `test-results/bank/4b-money-<lang>-<width>.png`로 저장한다.
- [ ] **5단계:** 엔진 검사, 벤치, 웹 검사, `npm run test:ui`를 실행한다. 기대: PASS.
- [ ] **6단계: 사용자 관문.** 작업 5의 6단계와 같다.
- [ ] **7단계:** Copilot의 푸시 전 관문. 커밋한다. 푸시는 사용자의 승인이 있을 때만 한다.

---

## 단계 UI-4c

### 작업 7: 주화 비축

명세: C7, B2의 웃돈, R4, R6. 검토 초점 3.

**파일:**
- 수정: `engine/fes-wasm/src/lib.rs`, 4c 조회 파일, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- 생성: `web/src/ui/bank_hoard.ts`, `web/tests/fixtures/credibility.json`(`web_fixtures.rs`가 쓴다)

**인터페이스:**
- 사용: 4c의 `CredibilityView { nations, continents, player_hoards }`; 명령 `BuyHoard { bank, coins }`와 `SellHoard { bank, issuer, fineness, coins }`.
- 산출: wasm 조회 `credibility`; `viewSchemas.credibility`; `hoardSection`; `money`가 주어지면 `counterRows`가 무역은행 행에 웃돈을 더한다.
- 점검 목록. 조회는 대륙마다 다음을 줘야 한다. 표준 주화(발행국과 순도), 올해의 웃돈, 적용 중인 위험 가산(없으면 0), 비축 수수료. 플레이어의 비축 행마다: 발행국, 순도, 주화, 올해의 매도 가치. 4c가 내놓지 않은 것은 추가한다.
- 고정 문구, 영어: `"A hoard earns nothing."`과 `"Risk mark-up +{arg1}%: a debasement is near."`

- [ ] **1단계: 실패하는 테스트.** `bank.test.ts`에:
  - `the trade bank's row shows the premium`: `detail`은 `" · standard coin premium 1.08"`로 끝난다
  - `only the trade counter has the hoard section`
  - `the risk line appears only above zero and carries its words`
  - `hoard rows show this year's selling value from the view`
  - `the cost of a purchase is the preview's change in coins`
- [ ] **2단계:** 실행하고 `tests/types.test.ts`도 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.** 작업 1처럼 연결하고, 구역은 작업 3의 경로를 따른다. `pursePanel(...).update`는 `money`를 세 번째 인자로 받고, 지갑(E1)에 올해 가치로 계산한 비축이 더해진다.
- [ ] **4단계: 브라우저 테스트.** `tests/e2e/bank.test.ts`에 `buys and sells a hoard`를 추가한다. 기대: PASS.
- [ ] **5단계:** 엔진 검사, 벤치, 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 8: 4c의 화폐 카드, 화폐 뉴스, 그리고 단계 관문

명세: M1, M3(순도, 주화 신뢰도, 재정 신용도), M4, E3, 7절. 검토 초점 4.

**파일:**
- 수정: `web/src/ui/money_card.ts`, `web/src/ui/reports.ts`, `web/tests/ui/money_card.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: `Views['credibility']`(작업 7); 4c 작업 6의 기사 종류 여섯 개: `Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`.
- 산출:

```ts
export function headRows(money: Views['credibility'], continent: number): { label: string; value: string; warn: boolean }[];  // M1
export function happeningRows(money: Views['credibility'], continent: number): { mark: string; text: string }[];             // M4
export const MONEY_NEWS: readonly string[];                                                                                   // 여섯 종류
export function moneyNews(articles: Issue['articles']): Issue['articles'];                                                   // E3
```

- [ ] **1단계: 실패하는 테스트.** `money_card.test.ts`에:
  - `the head shows the standard coin, quality and trust`
  - `a figure under 1.0 is marked as a warning and has a word beside it`
  - `a clean-record bonus is marked as good`
  - `happening now lists emergencies with their year, this year's debasements and recoinages under way`
  - `nothing happening says so`: `"Nothing out of the ordinary."`
  - `the filter keeps exactly the six kinds`
- [ ] **2단계:** 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.** 국가 표에 순도, 주화 신뢰도, 재정 신용도가 더해진다. 신문 카드에는 선택한 호의 `moneyNews`를 보여 주는 "money news" 스위치가 더해진다.
- [ ] **4단계: 화면 캡처.** `captures the 4c screens`: 비축 구역이 열린 무역 창구, 화폐 카드, 필터를 켠 신문. 너비, 언어, 넘침 검사는 작업 5의 4단계와 같다. `test-results/bank/4c-<screen>-<lang>-<width>.png`로 저장한다.
- [ ] **5단계:** 웹 검사와 `npm run test:ui`를 실행한다. 기대: PASS.
- [ ] **6단계: 사용자 관문.** 작업 5의 6단계와 같다.
- [ ] **7단계:** Copilot의 푸시 전 관문. 커밋한다. 푸시는 사용자의 승인이 있을 때만 한다.
