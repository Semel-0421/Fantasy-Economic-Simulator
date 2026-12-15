# 플랜 4 UI 구현 계획: 은행 창구와 화폐 카드 (한국어 사본)

영문 원본은 `2026-12-13-finance-ui.md`이며 원본이 기준이다.

> **에이전트 작업자용:** 필수 하위 스킬: 이 계획을 작업 단위로 구현할 때는 superpowers:subagent-driven-development 또는 superpowers:executing-plans를 사용한다. 단계는 추적용 체크박스(`- [ ]`) 문법을 쓴다.

> **[사용자 12-16]** 작업 2~5, 8과 작업 6, 7의 웹 부분은 `2026-12-15-ui-masterplan.md`의 UI-M4 단계에서 만든다. 엔진 부분은 플랜 4의 패키지 A6, B4, C4에 남는다. 화면이 보여 주는 내용, 문구, 검토 초점, 아래 테스트 사례는 그대로 유효하다. 은행 탭, 프레임워크 없는 패널, 파일 맵, 단계 관문은 UI-M4 지시서가 대신하며, 지시서는 빼는 항목을 하나하나 적어야 한다.

**목표:** 웹 게임에 은행 탭을 넣는다. 탭에는 플랜 4a와 4c의 모든 플레이어 명령에 대한 창구가 있다. 4b와 4c의 사실을 보여 주는 읽기 전용 화폐 카드도 넣는다.

**구조:** 계획은 세 단계로 나뉜다. 각 단계는 그것이 보여 주는 엔진 계획 뒤에 만든다. 단계는 먼저 엔진의 새 조회를 워커 경계 너머로 옮긴다(wasm 조회 이름, TypeScript 스키마, 엔진 픽스처 테스트가 쓰는 샘플). 그다음 웹이 이미 쓰는 방식으로 패널을 만든다. `{ node, update(...) }`를 반환하는 함수, `el`과 `button`으로 만든 DOM, 문구 목록의 텍스트, `OrderActions`를 통한 주문이다. 화면에는 규칙이 없다. 수치는 조회에서, 비용은 `previewOrder`에서 온다.

**기술 스택:** 프레임워크 없는 TypeScript, Vite, Vitest(node), 브라우저 테스트와 화면 캡처용 Playwright(Vitest 경유), 조회 이름용 Rust `fes-wasm`, `fes-sim` 조회.

**명세:** `Docs/superpowers/specs/2026-12-13-finance-ui-design.md` (규칙 id B, C, M, E, R). 초안 배치: `Docs/superpowers/specs/2026-12-13-finance-ui-mockup.html`. 엔진 계획: 이 폴더의 `2026-12-13-finance-4a-banking.md`, `-4b-coinage.md`, `-4c-credibility.md`.

## 전역 제약

- **[사용자 12-14]** 작업 순서, 작업을 묶은 패키지, 검사, 장기 테스트, 빼거나 옮긴 것은 `2026-12-14-plan4-execution.md`(한국어: `.ko.md`)가 정한다. 이 계획의 문장이 그와 다르면 그 파일을 따른다.
- 단계 순서 **[사용자 12-16]**: `2026-12-14-plan4-execution.md`의 U 갈래 표를 따른다. 화면은 그 뷰를 내는 엔진 패키지(A6, B4, C4) 뒤에 시작한다.
- 웹 검사는 `web/`에서 실행한다. 패키지마다 `npm run lint`; `npm run typecheck`; `npm test`. 단계의 끝에는 `npm run build`; `npm run deadcode`; `npm run dup`; `npm run test:ui`도 실행한다.
- 작업 1, 6, 7의 엔진 부분(뷰 이름, 견본, 빠진 필드)은 엔진 패키지 A6, B4, C4에서 엔진 패키지 관문 아래 만든다.
- 한도(GDD 05): 파일은 1,000줄 이하, 함수는 80줄 이하, 10줄이 넘는 100토큰 중복 블록 없음, `eslint-disable` 주석 없음.
- 문구(R1): 새 문자열은 모두 문구 목록 id이며, 같은 작업에서 `web/src/i18n/en.ts`와 나머지 20개 문구 목록에 추가한다. 새 id는 `bank.` 또는 `money.`로 시작한다. 매개변수는 기존 id처럼 `{arg1}`, `{arg2}`이다. 조각을 이어 붙여 문자열을 만들지 않는다. `tests/i18n.test.ts`가 새 id에 대해 대체 문구 없이 통과해야 한다.
- 화면에 규칙 없음(명세 2절, R6): TypeScript는 금리, 가격, 수수료, 한도, 자격을 계산하지 않는다. 화면에 필요한데 조회에 없는 수치는 그 단계의 연결 작업에서 조회에 추가한다.
- 명세 4.2의 고정 경고(정기예금, 펀드, 주화 비축)는 모든 언어에서 뜻이 같다. 영어 문구는 각 작업에 있다.
- R2–R4: 숫자는 `formatNumber`로; 금리는 연 단위; 컨트롤은 폰에서 높이 44 px 이상이고 키보드로 닿으며 이름표가 있다; 경고 수치는 색뿐 아니라 단어나 표시도 함께 가진다.
- 조회는 플랜 4a 작업 11(`PrivateBanksView`), 플랜 4b 작업 4(`CoinageView`), 플랜 4c 작업 6(`CredibilityView`)의 구조체이다. 이 계획은 필드 이름을 거기 쓰인 대로 부른다. 웹에서 튜플은 배열이고 `Fx`는 1.0이 65,536인 원시 숫자이다. `bank_words.ts`의 도우미 `percent(raw: number): string` 하나가 원시 비율을 소수점 한 자리 백분율로 바꾸고(`0.036`은 `"3.6"`), `ratio(raw: number): string`은 소수점 두 자리를 준다(`"1.08"`).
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
// web/src/sim/types.ts: view names, also the names the wasm `view` call takes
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

> **[사용자 12-14]** 엔진 패키지 A6에서 한다. UI 패키지는 따로 없다.

**목표:** 웹이 모양을 짐작하지 않고 은행 조회를 읽게 한다. 양쪽의 모양이 같고, 엔진이 쓰는 샘플로 확인한다. `view('privateBanks')`가 플랜 4a 작업 11의 구조체를 돌려주고 타입 테스트가 빈 목록 없는 샘플에서 통과하면 끝난다.

명세: R6.

**파일:**
- 수정: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`
- 생성: `web/tests/fixtures/privateBanks.json` (`web_fixtures.rs`가 쓴다)

**인터페이스:**
- 사용: 4a의 `PrivateBanksView`와 그 조회 함수.
- 산출: wasm 조회 `privateBanks`; `viewSchemas.privateBanks`; `Views['privateBanks']`.
- 조회의 모양은 플랜 4a 작업 11에서 정해진다. 거기에 이름이 있는 필드가 4a가 내놓은 것에 없으면 여기서 엔진 쪽에 테스트와 함께 추가한다.

- [ ] **1단계: 실패하는 테스트.** `web/`에: `privateBanks`를 빈 객체 스키마로 `viewSchemas`에 추가해, `tests/types.test.ts`의 기존 반복문이 빠진 픽스처 때문에 실패하게 한다.
- [ ] **2단계:** `web/`에서 `npx vitest run tests/types.test.ts`를 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.** `WasmSim::view`의 `match`에 `"privateBanks"`를 추가한다. `web_fixtures.rs`에서, 플레이어가 요구불예금, 정기예금, 펀드 좌, 은행 주식 하나, 기다리는 우편환 하나를 가진 월드에서 조회를 써서 샘플의 어떤 목록도 비지 않게 한다. 그 JSON을 보고 `types.ts`에 스키마를 쓴다.
- [ ] **4단계:** 엔진 검사, 벤치, 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 2: 은행 탭과 창구 목록

> **[사용자 12-16]** 작업 2, 3, 4: UI-M4에서, 엔진 패키지 A6 뒤에 한다.

**목표:** 플레이어에게 "여기서 돈으로 무엇을 할 수 있나?"에 답하는 한 곳을 준다. 은행 탭이 플레이어의 노드에 있는 창구를 정해진 순서로 보여 주고, 두 은행을 비교할 수 있는 수치를 곁들이며, 닫힌 창구는 이유를 말하고, 창구가 없는 곳에서는 그렇게 분명히 말하면 끝난다.

명세: B1–B4, R3, R4. 검토 초점 1, 2, 5.

**파일:**
- 생성: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`
- 수정: `web/src/ui/tabs.ts`, `web/src/ui/phone.ts`, `web/src/ui/phone.css`, `web/src/main.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: `Views['privateBanks']`(작업 1), `Views['purse']`.
- 산출: 공유 이름에 있는 `CounterKind`, `CounterRow`, `counterRows`, `purseLine`, `bankPanel`. `Tab`에 `'bank'`가 추가되며 `'finance'` 뒤에 둔다. 폰에서는 탭 줄에서 숨기고, `finance`와 `log`처럼 "more"를 통해 닿는다.
- `main.ts`는 `game.view('privateBanks')`를 가져온다. "Unknown view" 오류는 `null`이 된다. `legacyReportView`가 보고서에 하는 것과 같다.

- [ ] **1단계: 실패하는 테스트.** `bank.test.ts`에, 입력은 각각 `tests/fixtures/privateBanks.json`에 이름 붙은 `here`와 `banks[]`의 필드를 설정한 것이다.
  - `lists the national, postal and trade counters in that order at a city`: `national_branch`, `postal_branch`, `trade_branch`가 true
  - `closes the national row with its reason without a company`: `national_open`이 false이면 `open`은 false이고 `detail`은 `"Open after you found a company · custody deposit, policy loans"`이다
  - `shows only the post office at a village`: `post_office`만 true이면 행 하나, `detail`은 `"Money orders only"`이다
  - `gives no row where there is no counter`: `nation`이 −1
  - `marks the main bank`: `bank`가 `here.main_bank`와 같은 행은 `main`이 true이다
  - `words a private bank row`: `terms`가 `[[26, 1442], [52, 2359], [104, 2621]]`, `loan_rate`가 4522, `player.deposit`이 3000이면 `"Time deposit (52 weeks) about 3.6% a year · loans 6.9% a year · your deposits 3,000"`이다(행은 52주 기간을 인용하고, 52주가 없으면 가장 긴 기간을 인용한다)
  - `words the purse line`: 지역 주화 12,400, `here.custody` 0, 은행들의 `player.deposit` 합 3,000, 대출 1,200이면 `"Coins 12,400 · deposits 3,000 · loans 1,200"`이다
- [ ] **2단계:** `npx vitest run tests/ui/bank.test.ts`. 기대: FAIL, 모듈이 없다.
- [ ] **3단계: 구현.** `bank_words.ts`에 `counterRows`와 `purseLine`. `bankPanel`은 제목(노드 이름), 지갑 줄, 행마다 버튼 하나를 만든다(B4). 닫힌 행은 비활성 버튼이며 이유를 그대로 보여 준다. 행이 없으면 `"There is no bank or post office here."`를, `banks === null`이면 `"Banks are not available in this save."`를 보여 준다. 행을 열면 목록이 뒤로 컨트롤이 있는 빈 창구로 바뀐다. 작업 3과 4가 이를 채운다.
- [ ] **4단계:** 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 3: 예금, 정기예금, 대출, 주거래 은행

**목표:** 플레이어가 돈을 맡기고, 모으고, 빌리게 하며, 주문을 보내기 전에 비용을 보게 한다. 창구에서 예금, 정기예금, 대출, 주거래 은행 선택이 동작하고, 각각 엔진 미리보기의 비용이나 엔진이 거절한 이유를 보여 주며, 정기예금 경고가 화면에 있으면 끝난다.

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
  - `term rows come from the view`: 기간이 26, 52, 104인 `terms`는 행 세 개, 기간이 둘이면 행 두 개; `term_lent_permille`이 740이면 줄은 `"74% of this bank's time deposits are out on loan."`이다
  - `a lender that is not lending shows its reason in place of the borrow button`: `lending`이 1이면 `"This bank has stopped lending in the credit crunch."`, `lending`이 2이면 `"This bank is under its capital floor and is not lending."`; `lending`이 0이고 `loan_room`이 0이면 `"Your collateral allows no loan here."`
  - `an empty or zero amount leaves the action disabled`
- [ ] **2단계:** `npx vitest run tests/ui/bank.test.ts`. 기대: FAIL.
- [ ] **3단계: 구현.** 구역 네 개와 `costLine`. 창구 제목(C1)은 자본, 보증을 위해 쥔 돈(무역은행), 플레이어의 주식을 보여 준다. 국립 창구에는 예금 구역(보관 예금)과 대출 구역(정책 대출)만 있다.
- [ ] **4단계: 브라우저 테스트.** `tests/e2e/bank.test.ts`의 `plays a deposit, a time deposit, a loan and a repayment`. `tests/e2e/ui.test.ts`의 방식을 따른다(빌드, 미리보기 서버, Chromium, `tests/e2e/fixtures/` 아래의 픽스처 페이지). 도시에서 요구불예금에 500을 넣고, 500의 26주 정기예금을 열고, 창구가 허용한다고 보여 주는 만큼 빌려서 갚는다. 허용되는 것이 없으면 버튼 자리에 이유가 서 있다고 단언한다. 주문마다 지갑 줄을 단언한다. `npx vitest run --config vitest.ui.config.ts tests/e2e/bank.test.ts`를 실행한다. 기대: PASS.
- [ ] **5단계:** 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 4: 펀드, 우편환, 은행 주식, 정책

**목표:** 플레이어가 같은 창구에서 투자하고, 돈을 보내고, 은행을 소유하게 한다. 펀드 좌, 우편환, 은행 주식, (지배 주주에게는) 정책 설정이 동작하고, 각 창구가 자기 종류의 구역만 정확히 보여 주며, 일부만 체결된 주식 매도가 몇 주가 팔렸는지 말하면 끝난다.

명세: C5, C6, C8, C9. 검토 초점 3.

**파일:**
- 생성: `web/src/ui/bank_invest.ts`, `web/src/ui/bank_post.ts`
- 수정: `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: 4a가 내놓는 명령 `BuyFundUnits { bank, coins }`, `RedeemFundUnits { bank, units }`, `SendMoneyOrder { to_node, amount }`, `BuyBankShare { bank, count }`, `SellBankShare { bank, count }`, `SetBankPolicy { bank, policy }`.
- 산출: `fundSection`, `orderSection`, `shareSection`, `policySection`, `soldLine`.
- 창구에 어떤 구역이 있는지는 명세 4.2의 표를 따른다. 창구가 팔지 않는 구역은 만들지 않는다.
- 고정 문구, 영어: `"The value moves. Nothing is guaranteed."`

- [ ] **1단계: 실패하는 테스트.** `bank.test.ts`에:
  - `a counter has exactly the sections of its kind`: 국립 2, 우편 7(예금, 정기예금, 대출, 펀드, 우편환, 주식, 주거래 은행), 무역은 4c 전에 6(예금, 정기예금, 대출, 펀드, 주식, 주거래 은행), 지배 주주에게는 정책 구역이 더해져 7, 우체국 1
  - `the policy section appears only above half of the shares`: `shares_outstanding`이 10,000일 때 `player.shares`가 5,000이면 없고 5,001이면 나타나며, 각 입력은 `policy_min`과 `policy_max`로 제한된다
  - `the postal bank has no policy section at any holding`
  - `a share purchase above the view's limit is refused before it is sent`: `share_cap`이 5,000이고 `player.shares`가 4,998이면 2는 허용하고 3은 거절한다
  - `words the holding as a part of the bank`: `shares_outstanding` 10,000 가운데 `player.shares` 1,200이고 `share_price`가 550502이면 `"You hold 1,200 of 10,000 shares (12.0%). A share costs 8.40."` `right_price` 8.40에 `right` 240이고 그 권리가 다음 턴에 사라지면 "You may buy 240 new shares at 8.40 until next turn."이 보이고, `TakeUpRight { issuer_kind, issuer, count: 240 }`을 보내는 버튼도 보인다. `right`가 0이면 둘 다 보이지 않는다.
  - `words the last dividend`: `last_dividend` 1,260과 `player.last_dividend` 151이면 `"Last quarter's dividend: 1,260 in all, 151 to you."`
  - `says how the share count changed this year`: `share_event` 1이면 `"This bank sold new shares this year. Your part of it is smaller."`; 2이면 `"This bank gave its holders new shares at no cost this year. Your part of it is unchanged."`; 3이면 `"This bank's shares were consolidated this year. Your part of it is unchanged."`; 4이면 `"This bank bought back and cancelled shares this year. Your part of it is larger."`; 5이면 `"This bank's shares were cancelled this year when its capital was gone."`; 0이면 줄이 없다
  - `a partly filled sale says how many were sold`: 요청 10, 전 30주 후 24주이면 `"6 of 10 shares were sold. Households had no more money this week."`; 후 20주이면 `null`
  - `a money order offers only the destinations the view gives`: 선택지는 `here.order_destinations`이고, 수수료 줄은 `here.order_fee_permille` 10을 `"Fee 1.0%"`로 읽는다
  - `orders waiting name the node to collect them`
- [ ] **2단계:** `npx vitest run tests/ui/bank.test.ts`. 기대: FAIL.
- [ ] **3단계: 구현.** 작업 3의 경로로 구역 네 개를 만든다. 주식 구역은 마지막으로 보낸 매도를 기억하고 다음 `update`에서 `soldLine`을 보여 준다. 정책 구역은 4a O4의 설정 네 개를 조회의 한계 안으로 제한한 입력으로 보여 준다.
- [ ] **4단계: 브라우저 테스트.** `tests/e2e/bank.test.ts`에 `buys fund units and sends a money order`를 추가한다. 기대: PASS.
- [ ] **5단계:** 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 5: 지갑, 시장, 그리고 단계 관문

> **[사용자 12-16]** UI-M4에서, 엔진 패키지 A6 뒤에 한다.

**목표:** 지갑과 시장이 새 계좌와 맞게 하고, 실제 화면을 사용자 앞에 놓는다. 지갑이 은행별로 보유를 나열하고, 예금에서 치르면 은행 이름을 말하고, 캡처가 사용자에게 가 있고, 사용자가 요청한 것이 반영되면 끝난다.

명세: E1, E2, E4, E5, 7절. 검토 초점 4.

**파일:**
- 수정: `web/src/ui/purse.ts`, `web/src/ui/market.ts`, `web/src/ui/finance.ts`, `web/src/ui/reports.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: `Views['privateBanks']`; `Views['shares']`. 이 조회의 보유 항목은 4a 작업 10A 뒤에 `outstanding`과 `change`를 가진다. 이벤트 `ShareCountChanged`는 `player_coins`를 가진다. `Views['companyFilings']`는 `quarterly_share_changes`를 가지며, 대차대조표는 `outside_equity`를 가진다. 보유 항목은 `right`와 `right_price`도 가지며, 공시 재무제표의 전량 소각 행은 `short_realised`를 가진다(4a K4a, K9a). 명령은 `TakeUpRight { issuer_kind, issuer, count }`이다.
- 산출: 은행별 행이 있는 `pursePanel(...).update(purse, banks)`; 시장의 "pay from deposit" 라벨이 값을 치르는 은행의 이름을 붙인다.

- [ ] **1단계: 실패하는 테스트:** `purse lists deposits by bank, time deposits, fund units at value and loans by lender`; `purse totals are unchanged by the new rows`; `pay from deposit names the bank`; `pay from deposit is absent where that bank has no branch`. 거래소 목록은: `a holding shows its part of the company`(`outstanding` 120 가운데 `count` 12이면 `"12 of 120 shares (10.0%)"`); `a holding says how the share count changed this year`(`change` 1이면 `"This company sold new shares this year. Your part of it is smaller."`, 2이면 `"This company gave its holders new shares at no cost this year. Your part of it is unchanged."`, 3이면 `"This company's shares were consolidated this year. Your part of it is unchanged."`, 4이면 `"This company bought back and cancelled shares this year. Your part of it is larger."`, 0이면 줄이 없다). 기록은: `a write-off tells what the player was paid`(`change` 5이고 `player_coins` 100인 `ShareCountChanged`는 `"The shares of this company were cancelled in its bankruptcy. You were paid 100."`을 주고, `player_coins`가 −120이면 `"The shares you sold short were cancelled in the company's bankruptcy. You paid 120 to close the sale."`을 준다). 공시 재무제표는: `a filing lists the quarter's share changes`(`change` 5, `proceeds` 3,000, `loan_repaid` 2,000, `residual` 1,000, `holders_loss` 7,480, `short_shares` 10, `short_gain` 680인 행이 각 수치를 제 머리글 아래에 보여 준다); `a filing shows the outside holders' part beside equity`. 인수권은: `right` 2에 `right_price` 60인 거래소 보유 항목은 "You may buy 2 new shares at 60 until next turn."과 같은 버튼을 보여 준다. 공시 재무제표의 전량 소각 행에서 `short_realised` 830은 "Realised by the short seller: 830"으로 보인다.
- [ ] **2단계:** 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.**
- [ ] **4단계: 화면 캡처.** `tests/e2e/bank.test.ts`의 `captures the 4a screens`: 도시와 마을의 창구 목록, 우편, 무역, 국립 창구, 그리고 지갑. 1280×800과 375×812에서, `en`과 `ko`로(`localStorage['fes-lang']`), `test-results/bank/4a-<screen>-<lang>-<width>.png`에 저장한다. `de`와 `ar`의 375×812에서는 `ui.test.ts`의 `screen()`처럼 가로 넘침이 없다고 단언한다.
- [ ] **5단계:** 웹 검사와 `npm run test:ui`를 실행한다. 기대: PASS.
- [ ] **6단계: 사용자 관문.** 화면 캡처를 플래너에게 넘기고, 플래너가 사용자에게 보여 준다. 사용자가 요청한 것을 반영하고 4단계와 5단계를 반복한다.
- [ ] **7단계:** Copilot의 푸시 전 관문. 커밋한다. 푸시는 사용자의 승인이 있을 때만 한다.

---

## 단계 UI-4b

### 작업 6: 화폐 카드

> **[사용자 12-16]** 웹 부분은 UI-M4에서 한다. 이 작업의 엔진 파일은 패키지 B4에서 한다.

**목표:** 물가가 왜 움직이는지, 곧 화폐가 얼마나 있고 그것이 따라야 할 경로와 어떤지를 플레이어에게 보여 준다. 화폐 카드가 플레이어의 대륙에 대해 공급과 경로 목표를 보여 주고, 공급이 경로를 넘으면 그렇게 말하고, 국가마다 금은 지금과 마지막 주조를 나열하고, 사용자가 캡처를 봤으면 끝난다.

명세: M2, M3(순도는 4c로 미룸; 지금은 지금과 주조한 주화), M5, R6. 검토 초점 4, 5.

**파일:**
- 수정: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/reports.ts` 또는 `web/src/main.ts`(카드는 금융 탭에서 보고서 옆에 둔다), `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- 생성: `web/src/ui/money_card.ts`, `web/tests/ui/money_card.test.ts`, `web/tests/fixtures/coinage.json`(`web_fixtures.rs`가 쓴다)

**인터페이스:**
- 사용: 4b의 `CoinageView`: 대륙마다 `path_target`, `coin_supply`, `gap`(목표 − 공급), `issued`; 국가마다 `nation`, `continent`, `bullion_solith`, `bullion_argen`, `bullion_target`, `struck_solith`, `struck_argen`, `minted_coins`.
- 산출: wasm 조회 `coinage`; `viewSchemas.coinage`; 공유 이름에 있는 `moneyCard`; 순수 함수 `supplyLine(continent)`, `overPathLine(continent): string | null`, `nationRows(coinage, money, continent)`.

- [ ] **1단계: 실패하는 테스트.** `money_card.test.ts`에:
  - `words supply and path`: `"Supply 5,720,000 · path target 5,300,000"`
  - `supply under the path has no warning line`: `gap`이 0 이상이면 `overPathLine`은 `null`이다
  - `supply over the path says so`: `gap`이 −420,000이면 `"Supply is 420,000 over the path. No standard coin is minted until it is back under."`
  - `rows are the nations of the player's continent only`
  - `a row shows solith and argen bullion and the coins minted at the last mint`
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

> **[사용자 12-16]** 작업 7(웹 부분)과 8: UI-M4에서 한다. 이 작업의 엔진 파일은 패키지 C4에서 한다.

**목표:** 가격과 위험을 보면서 플레이어가 저축을 화폐 악화로부터 지키게 한다. 무역 창구가 비축 주화를 팔고 되사며, 웃돈, 단어를 단 위험 가산, 수수료를 보여 주고, 비용을 엔진의 미리보기에서 가져오고, 지갑이 비축을 올해 가치로 보여 주면 끝난다.

명세: C7, B2의 웃돈, R4, R6. 검토 초점 3.

**파일:**
- 수정: `engine/fes-wasm/src/lib.rs`, `engine/fes-sim/tests/web_fixtures.rs`, `web/src/sim/types.ts`, `web/src/ui/bank.ts`, `web/src/ui/bank_words.ts`, `web/src/main.ts`, `web/tests/ui/bank.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`
- 생성: `web/src/ui/bank_hoard.ts`, `web/tests/fixtures/credibility.json`(`web_fixtures.rs`가 쓴다)

**인터페이스:**
- 사용: 4c의 `CredibilityView { nations, continents, player_hoards }`; 명령 `BuyHoard { bank, coins }`와 `SellHoard { bank, issuer, fineness, coins }`.
- 산출: wasm 조회 `credibility`; `viewSchemas.credibility`; `hoardSection`; `money`가 주어지면 `counterRows`가 무역은행 행에 웃돈을 더한다.
- 조회의 모양은 플랜 4c 작업 6에서 정해진다. 거기에 이름이 있는 필드가 4c가 내놓은 것에 없으면 여기서 엔진 쪽에 테스트와 함께 추가한다.
- 고정 문구, 영어: `"A hoard earns nothing."`과 `"Risk mark-up +{arg1}%: a debasement is near."`

- [ ] **1단계: 실패하는 테스트.** `bank.test.ts`에:
  - `the trade bank's row shows the premium`: 플레이어의 대륙에서 `standard_premium`이 70779이면 `detail`은 `" · standard coin premium 1.08"`로 끝난다
  - `only the trade counter has the hoard section`
  - `the risk line appears only with the mark-up and carries its words`: `risk_markup`이 true이고 `risk_permille`이 100이면 `"Risk mark-up +10%: a debasement is near."`; `risk_markup`이 false이면 줄이 없다
  - `hoard rows show this year's selling value from the view`: `value`가 432인 400주화 행은 432를 읽는다
  - `the cost of a purchase is the preview's change in coins`
- [ ] **2단계:** 실행하고 `tests/types.test.ts`도 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.** 작업 1처럼 연결하고, 구역은 작업 3의 경로를 따른다. `pursePanel(...).update`는 `money`를 세 번째 인자로 받고, 지갑(E1)에 올해 가치로 계산한 비축이 더해진다.
- [ ] **4단계: 브라우저 테스트.** `tests/e2e/bank.test.ts`에 `buys and sells a hoard`를 추가한다. 기대: PASS.
- [ ] **5단계:** 엔진 검사, 벤치, 웹 검사를 실행한다. 기대: PASS. 커밋한다.

### 작업 8: 4c의 화폐 카드, 화폐 뉴스, 그리고 단계 관문

**목표:** 누구의 돈이 왜 무너지는지 플레이어에게 보여 주고, 그에 관한 뉴스를 찾게 한다. 화폐 카드가 표준 주화, 품질, 신뢰, 국가마다 순도와 평판 둘을 보여 주고 경고마다 단어를 곁들이며, 지금 벌어지는 일을 보여 주고, 신문을 여섯 종류의 화폐 뉴스로 좁힐 수 있고, 사용자가 캡처를 봤으면 끝난다.

명세: M1, M3(순도, 주화 신뢰도, 재정 신용도), M4, E3, 7절. 검토 초점 4.

**파일:**
- 수정: `web/src/ui/money_card.ts`, `web/src/ui/reports.ts`, `web/tests/ui/money_card.test.ts`, `web/tests/e2e/bank.test.ts`, `web/src/i18n/*.ts`

**인터페이스:**
- 사용: `Views['credibility']`(작업 7); 4c 작업 6의 기사 종류 여섯 개: `Debasement`, `RecoinageStarted`, `RecoinageCompleted`, `StandardCoinChanged`, `EmergencyStarted`, `EmergencyEnded`.
- 산출:

```ts
export function headRows(money: Views['credibility'], continent: number): { label: string; value: string; warn: boolean }[];  // M1
export function happeningRows(money: Views['credibility'], continent: number): { mark: string; text: string }[];             // M4
export const MONEY_NEWS: readonly string[];                                                                                   // the six kinds
export function moneyNews(articles: Issue['articles']): Issue['articles'];                                                   // E3
```

- [ ] **1단계: 실패하는 테스트.** `money_card.test.ts`에:
  - `the head shows the standard coin, quality and trust`
  - `a figure under 1.0 is marked as a warning and has a word beside it`: `quality`가 60948이면 `"0.93"`을 읽고 `warn`이 true이며 단어는 `"weak"`이다; 65536이면 `"1.00"`이고 `warn`이 false이다
  - `a clean-record bonus is marked as good`: `bonus`가 0을 넘으면 그 국가의 주화 신뢰도를 좋음으로 표시한다
  - `happening now lists emergencies with their year, this year's debasements and recoinages under way`: `emergency_kind`가 1이고 `emergency_year`가 2이면 표시는 `"War"`이고 텍스트는 `"year 2"`로 끝난다; `debased_this_year`와 `recoining`은 각각 한 행을 준다
  - `nothing happening says so`: `"Nothing out of the ordinary."`
  - `the filter keeps exactly the six kinds`
- [ ] **2단계:** 실행한다. 기대: FAIL.
- [ ] **3단계: 구현.** 국가 표에 순도, 주화 신뢰도, 재정 신용도가 더해진다. 신문 카드에는 선택한 호의 `moneyNews`를 보여 주는 "money news" 스위치가 더해진다.
- [ ] **4단계: 화면 캡처.** `captures the 4c screens`: 비축 구역이 열린 무역 창구, 화폐 카드, 필터를 켠 신문. 너비, 언어, 넘침 검사는 작업 5의 4단계와 같다. `test-results/bank/4c-<screen>-<lang>-<width>.png`로 저장한다.
- [ ] **5단계:** 웹 검사와 `npm run test:ui`를 실행한다. 기대: PASS.
- [ ] **6단계: 사용자 관문.** 작업 5의 6단계와 같다.
- [ ] **7단계:** Copilot의 푸시 전 관문. 커밋한다. 푸시는 사용자의 승인이 있을 때만 한다.
