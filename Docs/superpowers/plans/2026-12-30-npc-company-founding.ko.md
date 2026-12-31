> **밸런스 패치 단계 직전에 짓고, 그 전에는 짓지 않습니다(리드 12-30, 사용자에게 알림, 2026-12-30 설계와 함께 승인).** 그때까지는 문서로만 둡니다.

# NPC가 세우는 회사: 구현 계획

> **작업 에이전트에게:** 필수 하위 스킬: superpowers:subagent-driven-development 또는 superpowers:executing-plans로 이 계획을 과제별로 구현합니다. 단계는 체크박스(`- [ ]`)로 추적합니다. 역할, 리뷰, 관문은 `AGENTS.md`와 `Docs/superpowers/agent-rules.md`를 따릅니다.

**목표:** 상인, 귀족 가문, 가업이 작업장을 가진 회사를 혼자서, 함께, 길드를 통해, 또는 주식으로 세웁니다. 이런 회사는 자기 빚을 스스로 책임지고, 주인에게 배당하며, 문을 닫거나 파산할 수 있습니다.

**구조:** 세운 회사는 보통의 `KIND_COMPANY` 행이며 새 장부에 항목 하나가 있습니다. 장부에는 회사의 종류, 상태, 구성원이 있습니다. 주말에 한 번 도는 처리가 장부의 모든 회사를 판정합니다. 멈춘 회사는 행의 종류가 바뀌는데, 대부분의 처리가 이미 그 종류를 묻습니다. `testing` 기능 아래의 검사가 그 주의 분개장을 읽고, 파산한 회사가 내면 안 되는 돈을 내면 실행을 멈춥니다. 회사 설립은 해마다 하는 투자의 새 부분입니다. 돈은 `transfer`로만 움직입니다.

**기술:** Rust, `engine/`(키는 fes-data, 규칙은 fes-sim). 새 의존성은 없습니다.

**설계서:** `Docs/superpowers/specs/2026-12-30-npc-company-founding-design.md`(2026-12-30 승인). NC2 같은 규칙 이름은 설계서의 이름입니다. 규칙은 설계서에 있고, 이 계획에는 파일, 이름, 설계서가 비워 둔 값, 시험이 있습니다. 둘 다 읽으십시오.

영어 원본: `2026-12-30-npc-company-founding.md`. 코드 블록은 원본과 같습니다.

## 전체 제약

- `Docs/superpowers/plans/2026-12-27-participant-dispositions.md`("성향 계획")의 전체 제약이 여기에도 적용됩니다. 첫 과제 전에 이름을 모두 찾아보고, 자리표시 값은 두 `config.csv`에 두고, 대응은 저장된 값만 읽고, 고정소수점과 순서 있는 맵만 쓰고, 돈을 만들거나 없애지 않고, 플레이어의 행에는 유형이 없고, `engine/clippy.toml`의 한도를 지키고, 실패하는 시험에서 시작하고, 시험은 짧게, 과제마다 커밋 하나, 묶음마다 풀 리퀘스트 하나입니다.
- 커밋 `c5679352`를 기준으로 썼습니다. 줄 번호도 그 커밋의 것입니다. 다른 뿌리를 적지 않은 경로는 `engine/fes-sim/src/` 아래에 있습니다. `tests/`는 `engine/fes-sim/tests/`, `fes-data/`는 `engine/fes-data/`입니다.
- "장부에 있다"는 그 집단의 항목이 `Companies`에 있다는 뜻입니다. 항목이 없는 회사는 아래의 모든 규칙에서 오늘과 똑같이 움직입니다.
- 회사를 도는 처리는 모두 집단 번호가 작은 것부터, 구성원은 장부의 순서대로, 시설과 회사채 행은 행 번호가 작은 것부터 봅니다. 병렬 작업 안에서 도는 것은 없으므로 작업자 수는 결과에 영향을 주지 않습니다. 병렬 작업이 상태를 알아야 하는 곳에서는 갈라지기 전에 상태를 읽습니다.
- `agents.company_members`와 `agents.company_shares`는 버전 1이며, 그 묶음이 합쳐질 때까지 그대로 둡니다. 섹션이 생기기 전의 저장 파일은 열리지 않습니다.
- 시험 파일은 모두 한 실행 파일의 모듈입니다. `tests/main.rs`에 `mod <name>;`을 더합니다. 시험은 `tests/common/companies.rs`(CF2)로 작은 세계를 심습니다. 돈과 상태를 서로 비교하거나 시험이 심은 수와 비교하며, 경제의 기록된 수치와는 비교하지 않습니다. 긴 실행도 벤치도 없습니다.

**관문**은 성향 계획과 같습니다. 과제 자신의 실행은 `engine/`에서 `cargo nextest run -p fes-sim --all-features <name>`이며 이름은 시험 파일의 이름입니다. 지금 있는 시험이 옛 규칙을 말하면 그 규칙을 바꾸는 과제에서 고치고 보고서에 이름을 적습니다. **묶음을 리뷰에 넘기는 때는** 그 묶음의 시험 파일, 과제에 적힌 이웃 파일, `tests/coin_conservation.rs`, `tests/save_continuation.rs`, `tests/serde_roundtrip.rs`가 모두 초록이고 서식과 Clippy가 깨끗할 때입니다.

## 묶음

| 묶음 | 과제 | 설계서 | 먼저 필요한 것 |
|---|---|---|---|
| A 장부, 상태, 주간 처리, 묶어 두기 | CF1-CF6 | NC1-NC3, NC12, NC15, NC17-NC19, NC30-NC32 | 성향, 길드, 위엄, 건축 경쟁 계획이 합쳐짐 |
| B 돈 | CF7-CF11 | NC4(2단계), NC9, NC10, NC24, NC25 | A |
| C 끝 | CF12-CF16 | NC11, NC13, NC14, NC26 | B |
| D 설립 | CF17-CF20 | NC3-NC8, NC16, NC20, NC27 | C |
| E 길드 | CF21, CF22 | NC28, NC29 | D가 합쳐짐 |
| F 주식 | CF23-CF27 | NC21, NC22 | D가 합쳐짐, E는 필요 없음 |

A부터 D까지는 한 브랜치의 풀 리퀘스트 네 개이고, 본선에는 함께 합칩니다. D 전에는 아무도 회사를 세우지 않고, C 전에는 멈춘 회사가 끝나지 않기 때문입니다. E와 F는 각각 따로 뒤따릅니다.

## 새 파일과 함께 쓰는 상태

| 파일 | 담는 것 |
|---|---|
| `fes-data/src/config/company.rs` | `CompanyRules`, 12절의 키 |
| `agents/companies.rs` | 다른 처리가 묻는 질문, 남겨 둘 돈, 회사를 멈추는 단계, 사건 |
| `agents/companies/book.rs` | `Companies`, 섹션 `agents.company_members` |
| `agents/companies/week.rs` | 주간 처리(NC31) |
| `agents/companies/freeze.rs` | NC32의 검사, `testing` 기능에만 있음 |
| `agents/companies/money.rs` | 배당, 주인이 받은 돈의 처리, 세금 빚, 시설 구하기 |
| `agents/companies/ends.rs` | 매각, 지급, 폐업, 기한 |
| `agents/companies/estates.rs` | 파산한 상인의 출자금 |
| `agents/companies/founding.rs` | 후보, 종류의 표, 실행 |
| `agents/companies/shares.rs` | `CompanyShareTable`, 섹션 `agents.company_shares`(F) |
| `agents/investment/companies.rs` | `investment.rs` 안에서만 보이는 `Investor`의 차례와 탐색 |
| `views/companies.rs` | NC17의 보기 |
| `testing/companies.rs`, `tests/common/companies.rs` | 시험이 쓰는 크레이트 내부 함수, 심은 회사 |
| `tests/company_{book,passes,freeze,week,view,money,tax,rescue,bankruptcy,limit,closing,estates,founding,kinds,world,guilds,shares,share_founding}.rs` | 시험 |

| 구조체 | 열 | 번호의 뜻 | 과제 |
|---|---|---|---|
| `Companies` | `entries: BTreeMap<i32, Company>` | 집단 | CF2 |
| `Company` | `kind: CompanyKind`, `form: StakeForm`, `state: CompanyState`, `since: i32`, `behind: bool`, `shares: i64`(주식회사가 아니면 0), `members: Vec<Member>` | - | CF2 |
| `Member` | `holder: Account`, `stake: i64`, `base: i64`, `liability: Liability`, `estate_since: i32` | 들어온 순서 | CF2 |
| `GroupTable` | `kind`가 12, 곧 `KIND_STOPPED_COMPANY`일 수 있음 | 집단 | CF3 |
| `DismissalCause` | 맨 뒤에 값 하나 더: `CompanyStopped` | - | CF5 |
| `CompanyShareTable` | `company`, `holder`, `count`, `since` | 행 | CF23 |

## 이 계획에서 정한 것

설계서가 짓는 사람에게 맡겼거나, 코드를 읽으며 나온 사항입니다. 길이 둘이면 더 작은 쪽을 골랐습니다.

| # | 사항 | 결정 |
|---|---|---|
| C-a | 다른 처리가 묻는 방법 | 함수 둘입니다. `company_is_open(world, group)`은 행의 종류만 읽습니다. `keeps_out(world, group)`은 멈춘 회사와 빚이 밀린 회사에서 참이며 장부를 읽습니다. 처리마다 그 규칙에 필요한 좁은 쪽을 씁니다(CF3의 표) |
| C-b | 종류는 평생 그대로 | `CompanyKind`를 `StakeForm`과 책임 옆에 저장합니다. 책임만 보고 계산하면, 가업이 유한책임 출자금을 물려받을 때(NC14) 합명회사가 합자회사로 바뀌어 "종류는 평생 그대로"(NC20)에 어긋납니다 |
| C-c | `service_bonds`가 끝나지 않는 문제 | 두 번째 훑기(`agents/credit_system.rs:508`)는 부도가 날 때마다 처음부터 다시 시작하고, 회사채가 사라지기 때문에 끝납니다. 이제 장부에 있는 발행자는 모두 건너뜁니다. 첫 번째 반복(493)은 파산한 발행자를 건너뜁니다 |
| C-d | NC31이 도는 곳 | `pipeline.rs` 347줄 다음의 자기 호출입니다. 계약이 있어야 도는 블록 밖이고 `tax?` 뒤입니다. 사건은 같은 턴에 나갑니다(`finish:dispatch`, 358) |
| C-e | `finish:bond_evidence` | 310줄에서 NC31 바로 뒤로 옮깁니다. `stats/bond_evidence.rs:311`은 마감 잔액을 그 분기에 기록된 변화와 견주므로, 보관소에서 나온 돈과 폐업 때 갚은 회사채가 그 앞에 있어야 합니다. 두 자리 사이에서 회사채나 보관소를 쓰는 것은 NC31뿐입니다 |
| C-f | 무엇을 밀린 것으로 보는가 | `behind_weeks > 0`인 회사채, 그리고 채무자가 회사 행 자신(`Account::Group`)인 빚입니다. `Debt`, 딸린 통행료, 보관 청구, 자본 빚이 들며, 걷기가 이미 한 번 청구한 것만 셉니다(`accrual_turn < week`, 통행료는 같은 주도. `intermediation/arrears.rs:74`와 같음). 시설이 자기 이름으로 진 통행료는 세지 않습니다. 회사가 그것을 낼 수 있는 처리가 없어서, 세면 돈 많은 회사가 파산합니다. 압류 때 회사로 넘어갑니다(NC11, 3단계) |
| C-g | `finish:stats` 뒤의 지급 | 찾지 못했습니다. `economy/fiscal_year.rs`에는 이체가 없고, `economy/mining_rights.rs`의 하나뿐인 이체(655)는 `close_year`에서 닿지 않습니다. 검사는 두 번이면 충분합니다 |
| C-h | 판매세와 이익세가 `TransferKind::Tax`를 함께 씀 | 떼어 둔 몫에는 자기 표시가 있습니다. `journal.withheld_tax(index)`(`stats/journal.rs:369`)이며 파는 쪽이 내는 사람입니다. 검사는 그 주에 그 사람의 판매에서 떼어 둔 합까지만 `Tax`를 허용합니다 |
| C-i | 사치세(NC24) | 길드 묶음 E의 코드로 확인했습니다. 가게에서는 팔 때 떼어 둡니다. 주문에서는 주문의 맡긴 돈에서 냅니다(`agents/requests/settle.rs:52-65`). 두 경우 모두 파는 쪽은 나머지만 받으므로 `facility_profit`은 이미 세금을 뺀 값입니다. 규칙이 필요 없고, 시험은 CF9에 있습니다 |
| C-j | 금고의 돈(NC5, 열린 점 12 b) | 규칙을 그대로 둡니다. 상인은 실제로 금고에 돈을 남깁니다. `ready_coins`(`agents/merchants/coins_at_bank.rs:129`)가 현금과 자유로운 예치금을 세고, `draw`(145)가 꺼냅니다 |
| C-k | "계약이 열려 있는" 시설 | `has_open_commitments`(`agents/production/bankruptcy.rs:303`)는 갚을 어음과 요청만 보고 계약은 보지 않습니다. NC11과 NC26의 기다림은 `has_open_contract`(`agents/facilities/closing.rs:62`, `pub(crate)`로 바꿈)도 묻습니다 |
| C-l | 파산 중에 시설을 잃는 다른 길 | 영구 폐쇄(`can_close`, `agents/facilities/closing.rs:41`, `close_after_losses`와 `close_harvested`가 씀)는 파산한 회사의 시설에서 거절됩니다. 시설은 경매를 거쳐야 합니다 |
| C-m | 길드 회비 | `collect_dues`(`agents/regional_guilds/books.rs:222`)는 파산한 회사의 시설을 빚 없이 건너뜁니다. 회비는 NC32가 허용하는 종류가 아닙니다. `heir_of`(`agents/facilities/closing.rs:28`)는 닫힌 회사가 받을 환급금을 시설이 있는 고장의 가구에 보내므로, 닫힌 행에는 돈이 들어가지 않습니다 |
| C-n | 주식 병합의 비용 | `Consolidation`은 비공개로 둡니다. `agents/share_capital/companies.rs`에 읽는 함수 하나, `consolidation_cost(world, f) -> i64`를 더합니다. 병합할 때가 아니면 0입니다 |
| C-o | 은행의 처리 밖에서 갚는 돈 | `take_over`는 생산에서 돕니다. 거기서 구하며 갚은 돈은 `NpcRepaid::post`로 올립니다. 그러지 않으면 통계가 놓칩니다 |
| C-p | 연간 세금 빚과 밀린 세금 원장 | 원장 항목 없이도 받아들여집니다. `SettlementKey::from_debt`(`agents/intermediation/tax/allotment.rs:243`)는 가문에 대해 `None`입니다. 국고에 대해서는 `grow_arrear`(148)가 아무 일도 하지 않고 `record_company_tax_payment`가 일찍 돌아옵니다(474). 분기 세금을 처음 내는 분기의 회사는 두 빚을 한 열쇠 아래 함께 가질 수 있습니다. 그때 원장은 자기의 열린 합까지만 받고, 단언(495)은 그 합에 대해 합니다 |
| C-q | 1순위 | `settle_memberless_estate`(`agents/intermediation/custody/close.rs:101`)가 집단 자신의 돈으로 품삯, 의뢰인, 세금, 운영 빚과 통행료를 `rank_of`의 순서대로 갚습니다. 그대로 씁니다. 행이 진 자본 빚(`PayRank::Capital`)은 거기서처럼 회사채 뒤에 옵니다 |
| C-r | 끝날 때 열려 있는 분기 | 기말 재고와 `rank_tax = true`로 `assess_closing_company_tax`(`agents/intermediation/tax/weekly.rs:486`)를 부릅니다. 갚을 돈을 더하기 전에 합니다 |
| C-s | 가구의 회사채 행 | 행은 고장의 노드 번호를 보유자로 받고 한 행으로 남습니다. `pay_bond_holder`(429)가 지급합니다. 보유자 번호를 읽는 곳을 보았습니다. `holder_nation`은 노드의 나라를 알아야 하며 CF14에서 시험합니다 |
| C-t | 일찍 갚은 회사채 | `pay_bond_holder`는 할부 때처럼 원금만큼 `saved_year`를 낮춥니다. 읽어 본 통계 가운데 같은 크기의 할부를 전제하는 것은 없습니다. 증거 통계는 잔액의 차이를 씁니다(C-e) |
| C-u | 가문의 사업이 먼저 | `local_rule::year_of_works(ctx)`가 `InvestmentSystem::execute`의 맨 앞에서 돕니다. `payback_years`가 0일 때 일찍 돌아가는 곳(`agents/investment.rs:164`)보다 앞이며, 0턴 뒤의 새해 주입니다. 그 주에 `LocalRuleSystem`은 통행료와 구휼의 검토만 하고, 다른 주에는 `open_built`를 합니다 |
| C-v | 회사가 끝날 때 가질 수 있는 다른 것(열린 점 11) | CF14의 표입니다. 스스로 돈으로 바뀌는 권리는 기다립니다. 기한에 남은 것은 그 고장의 가구로 갑니다. 시설과 투기 사업의 주식은 보유자 번호가 더 작은 단위를 모르므로 나라의 가구로 갑니다 |
| C-w | 파산 재단의 행에 곧바로 들어온 돈 | 다음 `pay_estates`(`agents/merchants/exits/estate.rs:741`)가 나눕니다. 매번 행의 돈을 읽습니다. 규칙이 필요 없습니다 |
| C-x | "밀린 빚이 없다"(NC5) | `overdue_weeks > 0`인 대출이 없고, `due`가 지난 상환 청구 어음이 없고, `debt_ages`가 0입니다(`agents/merchants/exits/own_debts.rs:26`). 한도까지 기다리는 `Refusals`보다 엄격합니다 |
| C-y | 조합원의 탐색 | `weigh_new_facilities`가 직능을 선택으로 받습니다. 고장이 속한 지역의 직능 길드마다 그 길드의 합으로 한 번씩 부릅니다. 이미 넘겨 다니는 `best`가 서로 견줍니다. 유형별 예산은 필요 없습니다 |
| C-z | 멈춘 뒤의 첫 분기 | 해고 표시는 표시한 주 다음에 오는 분기 시작에 효력이 있습니다. 상인을 다시 받는 집단이 내지 않으면 `release_row`가 퇴직금을 회사의 빚으로 적으며, 이것은 1순위입니다 |
| C-aa | 연구와 권리(시대 묶음 D, 12-30 합류) | 이 계획은 그 합류 전에 쓰였습니다. 설계에는 이것이 없으므로 "판 돈과 재산은 채권자에게 간다"는 규칙으로 정했습니다. 멈춘 회사의 연구소는 매주 임금을 내므로 멈출 때 닫습니다. 기술에 대한 권리는 끝날 때까지 행에 남고 사용료도 계속 들어옵니다. 끝날 때는 닫는 다른 집단과 같이 `research::group_ended`로 나라에 넘어갑니다. 먼저 팔지는 않습니다. 필요하면 나중의 규칙입니다 |
| C-ab | 권리에 대한 세금과 나누어 주는 돈 | `Taxer::collect_on_rights`는 시설이 아니라 행에 세금을 매깁니다. 행이 내지 못한 몫은 다른 세금과 같은 세금 빚이고(CF9), 남는 돈은 가구가 아니라 소유주에게 갑니다(CF8) |
| C-ac | 소유주의 과시 소비(위엄 묶음 B) | 세운 회사도 거기서는 다른 개인 기업과 같습니다. 멈췄거나 밀린 동안에는 소유주가 과시하지 않습니다 |
| C-ad | 우편 요금과 추심 수수료 **[결정 12-30, 사용자]** | 파산한 회사나 그 작업장에 매길 수 없는 만큼은 무한 책임을 지는 구성원이 NC11 6단계의 몫과 순서대로 집니다. 무한 책임을 지는 구성원이 없으면 면제합니다. 요금이 생긴 주에 구성원이 우편에 `TransferKind::Fee`로 바로 냅니다. `base`대로 나누되 각자 `answers_with`까지만 내고, 모자란 만큼은 돈이 남은 구성원이 장부 순서대로 냅니다. 그래도 못 낸 만큼은 빚이 아니므로 새로 저장하는 것은 없습니다. CF13과 함께 짓습니다(`collect_postage`와 `charge_collection`이 같은 나누기를 부릅니다). 그때까지는 아무도 내지 않습니다 |

## 검토에서 볼 것

설계서가 함축하고, 어긋나면 가장 크게 다치는 입력입니다. 각각의 시험은 적힌 과제에 있습니다.

1. 회사채가 있는 회사가 파산합니다. 그 주가 끝나야 하고(C-c), 아무도 적지 않은 처리까지 포함해 어떤 처리도 돈을 가져가지 않아야 합니다(CF3, CF4).
2. 파산할 바로 그 주에 회사가 가장 오래된 빚을 갚을 돈을 얻습니다. 갚고 살아야 합니다(CF5).
3. 시설을 구하는 데 돈이 한 닢 모자랍니다. 아무것도 움직이지 않고 주식도 병합되지 않아야 합니다(CF11).
4. 상인과 그의 가업이 모두 구성원인데 상인이 파산합니다. 구성원 하나가 남고 저장 파일이 열려야 합니다(CF16).
5. 탐색과 지급 사이에 비용이 바뀌거나, 마지막 주식을 살 사람이 없습니다. 돈이 움직이지 않고 행도 생기지 않아야 합니다(CF18, CF25).

---

## A. 장부, 상태, 주간 처리, 묶어 두기

### 과제 CF1: 키(12절)

**파일:** 새로 만듦 `fes-data/src/config/company.rs`. 고침 `fes-data/src/config/{mod,fields,defaults,parity,credit}.rs`, 두 `config.csv`, 키를 나열하는 `engine/fes-data/tests`의 설정 시험.

**인터페이스, 만드는 것:**

```rust
pub struct CompanyRules { pub members_max: i64, pub least_stake: i64, pub merchant_keep_permille: i64, pub estate_years: i64,
    pub founders_part_permille: i64, pub shares: i64, pub sale_years: i64, pub unlimited_part_permille: i64 }   // config.company
pub limited_debt_share: Fx                                                                    // config, credit.limited_debt_permille
```

값은 설계서 12절과 같습니다. 거절하는 것: 2보다 작은 `members_max`, 1보다 작은 `least_stake`, 1보다 작은 `estate_years`나 `sale_years`, 1보다 작은 `shares`, 1에서 1000 밖의 `founders_part_permille`(설계서가 이 값으로 나눔), 0보다 작은 `merchant_keep_permille`, 0에서 1000 밖의 다른 `_permille`. 본보기는 `fes-data/src/config/dispositions.rs`의 `DispositionRules::read`입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_company_keys_have_the_values_of_the_design()   // each of the nine keys, both data sets
#[test] fn a_company_key_out_of_range_is_refused()            // each bound above, one step outside
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `cargo nextest run -p fes-data`로 통과. **5단계:** 커밋 "Add the keys of founded companies".

### 과제 CF2: 장부(NC2, NC12, NC18, NC19)

**파일:** 새로 만듦 `agents/companies.rs`, `agents/companies/book.rs`, `testing/companies.rs`, `tests/common/companies.rs`, `tests/company_book.rs`. 고침 `agents/mod.rs`, `agents/module.rs`, `lib.rs`(`TURN0_KEYS`, 58줄, 알파벳 순서), `testing.rs`, `tests/common/mod.rs`, `world/mod.rs`(열 때의 검사, `styles_are_sound` 옆, 738).

**인터페이스, 만드는 것:**

```rust
saved_enum! { CompanyKind { 0 => General, 1 => LimitedPartnership, 2 => LimitedCompany, 3 => JointStock } }
saved_enum! { CompanyState { 0 => Open, 1 => WindingUp, 2 => Bankrupt } }
impl Companies { pub fn get(&self, group: i32) -> Option<&Company>; pub(crate) fn get_mut(&mut self, group: i32) -> Option<&mut Company>;
    pub fn iter(&self) -> impl Iterator<Item = (i32, &Company)>;            // ascending group id
    pub(crate) fn insert(&mut self, group: i32, company: Company); pub(crate) fn remove(&mut self, group: i32) -> Option<Company>;
    pub fn stake_of(&self, holder: Account) -> Option<i32>; }               // the company the purse is in (NC3)
pub(crate) fn companies_are_sound(world: &WorldState) -> bool;
// tests/common/companies.rs
pub struct Plant { pub kind: CompanyKind, pub members: Vec<(Account, i64, Liability)>, pub cash: i64, pub facilities: usize }
pub fn plant(sim: &mut Simulation, node: i32, plant: Plant) -> i32;         // group id; coins come from the households of the node
```

- `StakeForm`과 `Liability`는 `agents/intermediation/partnership/records.rs`의 것입니다. `StakeForm::Traded`는 거기 이미 있습니다. `Company`와 `Member`에는 `saved_record!`를 씁니다.
- 여는 것을 거절하는 경우: 영업 중인데 `KIND_COMPANY`가 아니거나 멈췄는데 `KIND_STOPPED_COMPANY`가 아닌 행의 항목, 플레이어의 행, 항목이 없는 종류 12의 행, 없는 보유자, `Merchant`, `Noble`, `Group`이 아닌 보유자, 자신이 장부에 있는 보유자, 한 회사에 두 번 나오는 보유자, 음수인 출자금이나 바탕 출자금, `Traded`가 아니거나 구성원이 있는 `JointStock`과 그 반대, 다른 종류에서 0보다 크거나 `JointStock`에서 0인 `shares`, `LimitedCompany`의 무한책임 구성원, 무한책임인 가문이나 파산 재단. `General` 회사의 유한책임 구성원은 허용합니다. 물려받은 것입니다(C-b). 묶음 F 전에는 `Traded` 항목을 모두 거절합니다.
- 아무도 떠나지 않습니다(NC12). CF13, CF15, CF16의 것 말고는 구성원을 빼는 함수가 없습니다.
- `estate_since`는 출자금이 파산 재단에 온 주이고, 아니면 -1입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_book_comes_back_from_a_save_as_it_was()          // four members of three sorts, all states, order of members kept
#[test] fn a_bad_book_is_refused()                            // one case for each refusal above, pattern of tests/old_save.rs
#[test] fn a_save_without_the_book_is_refused()
#[test] fn a_dormant_or_hired_merchant_keeps_its_stake()      // NC12: state changes, entry unchanged
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `old_save`, `serde_roundtrip`과 함께 통과. **5단계:** 커밋 "Keep a book of founded companies".

### 과제 CF3: 새 행 종류와 모든 처리(NC1, NC3, NC15, NC30)

**파일:** 새로 만듦 `tests/company_passes.rs`. 고침 `agents/groups.rs`와 표에 있는 모든 파일.

**인터페이스, 만드는 것:**

```rust
pub const KIND_STOPPED_COMPANY: u8 = 12;                                    // agents/groups.rs; in blocks_new_business (133)
pub(crate) fn company_is_open(world: &WorldState, group: i32) -> bool;      // false only for kind 12
pub(crate) fn is_bankrupt(world: &WorldState, group: i32) -> bool;          // book
pub(crate) fn keeps_out(world: &WorldState, group: i32) -> bool;            // stopped or behind
pub(crate) fn owner_stopped(world: &WorldState, f: usize) -> Option<CompanyState>;  // of the facility's group, OWNER_NPC only
```

| 처리 | 있는 곳 | 더하는 검사 |
|---|---|---|
| 회사채 지급 | `agents/credit_system.rs` `service_bonds` 493, 두 번째 훑기 508 | 파산하면 건너뜀. 두 번째 훑기는 장부의 회사를 지나침(C-c) |
| 주마다 걷는 밀린 빚 | `agents/intermediation/arrears.rs` `paid_by_rank` 413 | 파산한 회사면 참 |
| 늦은 빚의 이자 | `agents/intermediation/interest.rs` `grow_late_debts` 93 | 파산한 채무자는 건너뜀 |
| 고용한 상인의 품삯 | `agents/intermediation/hiring.rs` `run_payroll` 400 | 파산하면 품삯 전부가 `Wage` 종류의 `Debt`가 됨 |
| 미리 내는 회사세 | `agents/intermediation/tax/weekly.rs` `prepay` 425 | 파산하면 건너뜀 |
| 분기 세금 | `assess_continuing_company_tax` 503과 `ExitAction::FacilityReturn` | 파산한 회사면 `rank_tax = true` |
| 시설의 배당 | `agents/production/upkeep.rs` 167(`pay_dividend` 앞), `pay_holders` 286 | 주인이 파산한 동안 없음. 갈라지기 전에 상태를 읽음 |
| 압류 | `agents/production/bankruptcy.rs` `go_bankrupt` 77, `agents/bank_npc.rs` 262 | 둘 다 파산한 주인을 지나침 |
| 상계 | `agents/bank_npc.rs` `set_off_claim`, 256의 호출 | 파산한 주인에게는 하지 않음 |
| 영구 폐쇄 | `agents/facilities/closing.rs` `can_close` 41 | 주인이 파산한 동안 거짓(C-l) |
| 투표 | `agents/policy_system.rs` `owner_speaks` 238, `gather_merchants` 277, `gather_groups` 308(목록 329) | `company_is_open`. 종류 12는 목록에 넣지 않음 |
| 주식 내놓기와 되사기 | `agents/asset_markets.rs` `groups_trade` 611, `list` 641, `buy_back` 658 | 둘 다 `keeps_out` |
| 플레이어나 펀드가 파는 주식 | `agents/asset_prices.rs` `ShareBuyers::of` 317 | `keeps_out`이면 회사 몫 0 |
| 시설의 돈으로 되사기 | `agents/share_capital/companies.rs` `buy_back_facilities` 849 | `owner_stopped` |
| 상품 담보 대출 | `agents/credit/secured.rs` `cash_short_consignors` 789와 `finance_consignments` | 시설과 고용한 상인에 대해 주인의 `company_is_open` |
| 보관소, 예금, 회사채 매수 | `economy/national_credibility.rs` `entrusts_at` 30, `agents/private_banks/term.rs` `npc_deposits` 667, `agents/bond_desk.rs` `group_buys` 63 | `keeps_out` |
| 투자, 새 회사채, 로비, 제조법 검토 | `agents/investment.rs`, `agents/bond_desk.rs` `raise` 478, `agents/policy_system.rs`, `agents/eras/review.rs` 181 | `keeps_out` |
| 시설 돕기 | `agents/credit_system.rs` `tops_up` 596, `agents/production/bankruptcy.rs` `take_over` 113 | `tops_up`: `keeps_out`. `take_over`: 빚이 밀린 회사도 시설을 구할 수 있으므로 `company_is_open` |
| 나라가 주는 작업장 | `agents/subsidies.rs` `existing_producer` 428 | 장부의 회사를 모두 지나침 |
| 전략 보조금 | `agents/strategic_subsidy.rs` `count_levels` 94 | `owner_stopped` |
| 길드 회비 | `agents/regional_guilds/books.rs` `collect_dues` 222 | 파산한 회사의 시설을 건너뜀(C-m) |
| 새 연구소와 연구 과제 | `agents/research/choice.rs` `looks` 218 | `keeps_out` |
| 소유주의 과시 소비 | `agents/splendour/owners.rs` `may_show` 33 | `keeps_out`이면 거짓(C-ac) |
| 권리에 대한 세금 | `agents/income_tax.rs` `collect_on_rights` 452 | 닫힌 회사는 건너뜀. 마지막 해의 세금은 끝날 때 매김(C-r) |
| 고용 | `agents/intermediation/hiring/lifecycle.rs` 656, `same_owner` 920 | 종류 12를 끝난 다른 종류처럼 다룸 |
| 조합 찾기 | `agents/merchant_membership.rs` `find` 110, `list_open_groups` 124 | 장부의 회사를 지나침(NC15) |
| 나라 노드에서 찾는 대표 투자자 | `agents/investment.rs` `richest_at` 726 | 장부의 회사를 지나침(NC1) |

- `KIND_COMPANY`나 `KIND_CLOSED_COMPANY`를 부르는 다른 곳을 검색으로 찾았습니다. `agents/contract_system.rs:730,780`, `agents/contract_system/signing.rs:86`, `agents/dispositions.rs:88`, `agents/intermediation/hiring/succession.rs:968,984`, `agents/intermediation/relocation.rs:160`, `agents/private_banks/invest.rs:301`, `agents/trade_books.rs:327`, `commands/facility.rs:319`, `economy/markets.rs:227,275`, `economy/markets/bid_pass.rs:96,136`, `probe/census.rs:114`, `world/mod.rs:345`. 이미 있는 장부, 소유권, 상품을 지키는 줄에서는 종류 12를 `KIND_COMPANY`처럼, 새 일을 시작하는 줄에서는 `KIND_CLOSED_COMPANY`처럼 다룹니다. 과제의 보고서에 줄마다 고른 쪽을 적습니다.
- `agents/dispositions.rs`의 `types_of`는 회사처럼 종류 12에도 유형을 거절합니다.
- 필요한 것이 없어 표에 없는 것: `levy_surplus`는 상인 행에서만 걷습니다.
- 회사채 손실 처리(`default_company`, 555)에는 항목이 없는 발행자만 닿습니다.

- [ ] **1단계: 실패하는 시험**(각각 같은 회사를 영업 중, 밀림, 정리 중, 파산으로 심고 처리 하나만 돌립니다)**:**

```rust
#[test] fn a_bankrupt_company_with_bonds_does_not_hold_up_the_week()   // service_bonds returns; the bonds stay; no interest
#[test] fn a_company_without_an_entry_is_written_off_as_before()
#[test] fn no_claim_on_a_bankrupt_company_is_paid_or_grows()           // tax, wage and toll debt, bond: outstanding unchanged after a week
#[test] fn a_wage_worked_for_a_bankrupt_company_is_a_debt()
#[test] fn a_waiting_facility_pays_no_dividend_and_is_not_seized_or_closed()
#[test] fn a_stopped_company_does_not_vote()                            // nor its facility, nor its hired merchant
#[test] fn a_company_behind_buys_deposits_entrusts_and_tops_up_nothing()
#[test] fn households_take_all_shares_a_stopped_company_would_have_bought()
#[test] fn the_state_gives_no_workshop_to_a_founded_company()          // it has the only one of its type: the new one goes to another row
#[test] fn an_open_company_gets_the_strategic_subsidy_a_stopped_one_does_not()
#[test] fn a_company_at_the_nation_node_is_no_association_and_no_investor_of_other_towns()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `systems_credit`, `systems_production`, `systems_finance_a`, `systems_finance_b`, `systems_finance_c`, `royal_vote`, `guild_dues`, `stock_market`과 함께 통과. **5단계:** 커밋 "Stop the business of a stopped company in every pass".

### 과제 CF4: 돈을 묶습니다(NC32)

**파일:** 새로 만듦 `agents/companies/freeze.rs`, `tests/company_freeze.rs`. 고침 `pipeline.rs`(`finish:stats` 앞, 357), CF5가 만든 뒤의 `agents/companies/week.rs`(첫 호출. 그때까지는 시험이 함수를 부름).

**인터페이스, 만드는 것:**

```rust
#[cfg(feature = "testing")] pub(crate) fn check(world: &WorldState, from: usize) -> usize;   // records of this turn from index `from`; next index
```

- 이번 턴의 `journal.records()`를 순서대로 한 번 읽습니다. 내는 사람이 파산한 회사의 행이거나, 집단이 그런 회사인 `OWNER_NPC` 시설이면 돈이 묶여 있습니다. 어긋나면 내는 사람, 받는 사람, 종류, 금액, 턴을 적고 멈춥니다.
- 첫 호출은 NC31의 맨 처음이며, 그 주 전체를 그 주가 시작될 때 이미 파산해 있던 회사에 대해 봅니다. 둘째는 `finish:stats` 바로 앞이며, NC31이 돌려준 번호부터 봅니다.

| 내는 쪽 | 허용하는 종류 |
|---|---|
| 회사의 행 | `MarketCommission`, `StorageFee`. `Tax`는 그 주 자기 판매에서 떼어 둔 합까지(C-h). `FxFee`는 다른 화폐로 받을 때의 것만(자기 상품을 판 값, 외국에서 받는 빚). 자기 시설에는 아무것도 못 냄 |
| 시설 | `Purchase`, `Wage`, `WeeklyWage`, `Rent`, `Upkeep`, `StorageFee`, `StorageReimbursement`, `MarketCommission`, `FxFee`, `CarriageFreight`, `RoadToll`, `ShipperToll`, `RouteFee`, `EscortFee`, `MiningRight`, `AgencyCommission`, `AgencyPenalty`, `CarriageDamages`, `DelayPenalty`, `Premium`, `Claim`, `MakersPart`, `Royalty`, `Interest`, `Repay`. `Tax`는 자기 판매에서 떼어 둔 합까지. 회사의 행에는 `Purchase`만 |

- 시설의 `FxFee`는 판매의 부대비용이거나 외국에서 산 재료의 비용이며, 둘 다 NC32가 시설에 허용합니다.
- 회사 행의 `FxFee`는 바로 앞의 기록이 같은 `InternationalReserve`에서 그 행에 낸 `Purchase`일 때 판매의 수수료입니다(`post_fill`, `economy/settlement/exchange.rs:372-387`이 둘을 잇달아 적습니다). 외국에서 받는 빚에 붙는 수수료도 허용합니다. 이때는 받는 쪽이 수수료를 내므로(`FeePayer::Recipient`, `agents/contract_system/payment.rs:72-85`), 받는 쪽이 그 행인 `ExchangePayment`의 `FxFee`를 검사가 허용합니다. 이 두 기록이 서로 어떻게 놓이는지는 빌더가 이 둘째 경우의 테스트를 쓰기 전에 읽습니다. 행의 그 밖의 `FxFee`는 실행을 멈춥니다(답 1).
- 시설에서 행으로 가는 `Purchase`는 자기 회사의 진열대에서 시장 값으로 산 재료입니다(답 2). 답은 "리드에게 남긴 것"의 1에 있습니다.
- `TransferKind`를 와일드카드 없이 `match`합니다. 나중에 더한 종류는 누가 정할 때까지 컴파일되지 않습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] #[should_panic(expected = "frozen")] fn a_payment_from_the_row_stops_the_run()
#[test] #[should_panic(expected = "frozen")] fn a_payment_by_a_job_buffer_stops_the_run()        // transfer_buffered
#[test] #[should_panic(expected = "frozen")] fn a_dividend_of_a_waiting_facility_stops_the_run()
#[test] #[should_panic(expected = "frozen")] fn a_tax_on_profit_of_a_waiting_facility_stops_the_run()
#[test] fn wage_inputs_and_loan_of_a_waiting_facility_pass()
#[test] fn the_exchange_fee_of_a_sale_of_the_row_passes()              // the same fee without a sale before it stops the run
#[test] fn an_input_bought_from_the_companys_own_shelf_passes()       // Purchase, facility to row
#[test] fn an_open_company_is_not_looked_at()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `pipeline`과 함께 통과. **5단계:** 커밋 "Stop a test run when a bankrupt company pays". 이 뒤의 모든 과제는 이 검사 아래에서 돕니다.

### 과제 CF5: 주간 처리와 멈춤(NC30, NC31, NC11 1단계, NC13 앞부분)

**파일:** 새로 만듦 `agents/companies/week.rs`, `tests/company_week.rs`. 고침 `pipeline.rs`(347 다음에 새 호출 `finish:companies`, `finish:bond_evidence`는 310에서 그 바로 뒤로, C-e), `economy/national_credibility.rs`(`take_out` 162 → `pub(crate)`), `agents/intermediation/state.rs`(`DismissalCause` 271: `6 => CompanyStopped`).

**인터페이스, 만드는 것:**

```rust
pub(crate) fn close_week(ctx: &mut SimContext) -> usize;                                      // journal index after it, for CF4
struct Standing { working: u32, oldest_debt: i32, behind_weeks: i32 }                         // per company; built in one read of each table
pub(crate) fn stop(ctx: &mut SimContext, group: i32, state: CompanyState);                    // the one door to WindingUp and Bankrupt
```

- `close_week`는 시설, 열린 빚, 회사채 행을 한 번씩 읽은 뒤 번호가 작은 회사부터 장부를 돕니다. NC31의 1단계부터 5단계까지입니다. 4단계와 5단계는 `ends::step`을 부르며, 묶음 C 전에는 아무 일도 하지 않습니다.
- 밀림과 빚의 나이는 C-f대로입니다. 파산은 `week - accrual_turn >= company_default_weeks`이고, 회사채는 `service_bonds`가 오늘 하는 비교(508)입니다.
- 밀림 표시를 할 때 보관소의 돈을 모두 곧바로 꺼냅니다(`take_out`). 멈출 때와 같은 호출입니다.
- `stop`은 상태와 `since`(정리 중이었으면 그대로), 행 종류 12, 보관소에서 꺼내기, 그리고 이 행이 고용한 상인마다 행 순서로 `mark(..., DismissalCause::CompanyStopped)`를 합니다. 영업 중으로 돌아가지 않습니다.
- `stop`은 회사의 연구소도 닫습니다. `group_ended`(`agents/research.rs` 194)에서 연구소를 지우는 부분을 `research::houses_ended(world, group)`로 떼어 쓰고, `group_ended`도 이것을 부릅니다. 권리와 점수는 끝날 때까지 남습니다(C-aa).
- 일하는 시설은 `group`이 그 회사이고 `owner == OWNER_NPC`이고 `level > 0`인 시설입니다.
- 계약이 없는 세계에서도 같은 처리가 돌며, 그때 빚은 비어 있습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn tax_alone_26_weeks_behind_leads_to_bankruptcy()                // no bond; 25 weeks do not
#[test] fn a_debt_paid_in_its_last_week_saves_the_company()
#[test] fn a_company_newly_behind_gets_its_custody_back_pays_and_goes_on()  // mark set, custody 0, next week debt 0, mark gone
#[test] fn a_company_newly_behind_deposits_and_entrusts_nothing_next_week()
#[test] fn the_last_workshop_lost_in_january_ends_the_deposits_that_week()  // winding up in the week itself
#[test] fn custody_and_deposit_come_back_after_a_stop()                   // custody in the step, the deposit at its date
#[test] fn a_hired_merchant_goes_home_at_the_next_quarter()               // and one on a trip after it
#[test] fn a_winding_up_company_that_goes_bankrupt_keeps_its_week()
#[test] fn the_bond_evidence_still_agrees_in_a_quarter_with_a_stop()
#[test] fn the_pass_runs_without_contracts()
#[test] fn research_houses_close_at_the_stop_and_the_fee_of_a_right_goes_on()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `pipeline`, `credibility_custody`, `merchant_exits`, `company_freeze`와 함께 통과. **5단계:** 커밋 "Judge every founded company once a week".

### 과제 CF6: 사건, 보기, 문서(NC17)

**파일:** 새로 만듦 `views/companies.rs`, `tests/company_view.rs`. 고침 `views.rs`, `event_record.rs`, `tests/web_fixtures.rs`(모든 사건의 본보기가 있음), `Docs/GDD/03_Decisions.md`(새 DEC-160: 법인격과 네 종류. DEC-087: 멈춘 회사에는 보조금 없음), `Docs/GDD/02_Data_Formats.md`(키, 섹션 `agents.company_members`), `Docs/GDD/systems/SYS_INTEREST_GROUPS.md`(28줄과 회사의 주인), `Docs/GDD/systems/SYS_BANKING.md`(멈춘 회사의 상태), `Docs/GDD/systems/SYS_STATE_ECONOMY.md`(누가 작업장을 받는가). 이 문서들에는 한국어판이 없습니다.

**인터페이스, 만드는 것:**

```rust
pub struct CompanyFounded { pub company: i32, pub kind: CompanyKind, pub node: i32, pub facility: i32, pub owners: Vec<(Account, i64)> }
pub struct CompanyBankrupt { pub company: i32, pub proceeds: i64, pub paid: i64, pub lost: i64, pub by_members: i64 }
pub struct CompanyClosed { pub company: i32, pub paid_out: i64 }
pub struct CompanyView { pub node: i32, pub kind: CompanyKind, pub state: CompanyState, pub owners: Vec<OwnerView>, pub price: Option<i64> }
pub struct OwnerView { pub holder: Account, pub amount: i64, pub permille: i64 }
impl CompanyView { pub fn of(ctx: &SimContext, company: i32) -> Option<Self>; pub fn company_of(ctx: &SimContext, holder: Account) -> Option<i32>; }
```

구호품을 쓰는 습관은 보기에 없습니다. `price`는 F 전에는 `None`이고, F 뒤에도 멈춘 회사는 `None`이며 "거래 정지"로 읽습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_view_shows_owners_with_parts_that_add_up()        // 1000 permille by split
#[test] fn the_view_shows_the_company_of_a_house_a_family_and_a_merchant()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현하고 문서를 고칩니다. **4단계:** `web_fixtures`와 함께 통과. **5단계:** 커밋 "Show founded companies and write down their form".

## B. 돈

### 과제 CF7: 남겨 둘 돈(NC10)

**파일:** 새로 만듦 `tests/company_money.rs`. 고침 `agents/companies.rs`, `agents/credit_system.rs` 620, `agents/bond_desk.rs` 72, `agents/asset_markets.rs` 672, `agents/eras/review.rs` 195, `agents/research/choice.rs` 207, `economy/national_credibility.rs` 133.

**인터페이스, 만드는 것:** `pub(crate) fn reserve_of(world: &WorldState, config: &SimulationConfig, group: i32) -> i64;`

장부에 있으면 `keeps_out`일 때 0, 아니면 `group_start_cash(config, KIND_PRIVATE_ENTERPRISE)`입니다. 나머지는 자기 종류의 `group_start_cash`입니다. 다섯 곳과 `Owner::choose`(`agents/research/choice.rs` 207)가 이 함수를 부릅니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_founded_company_keeps_the_start_cash_of_a_family()   // each of the five places, 100,000 planted by key
#[test] fn a_company_behind_or_stopped_keeps_nothing_back()
#[test] fn research_leaves_the_reserve_of_a_family()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `systems_credit`, `credibility_custody`와 함께 통과. **5단계:** 커밋 "Give a founded company the reserve of a family".

### 과제 CF8: 주인에게 주는 배당(NC9)

**파일:** 새로 만듦 `agents/companies/money.rs`. 고침 `agents/production/mod.rs`(690-701), `agents/production/upkeep.rs`(`pass_on_dividends` 389), `agents/credit_system.rs`(읽는 함수 하나), `agents/merchants/exits/own_debts.rs`(`credit_capital` 244 → `pub(crate)`).

**인터페이스, 만드는 것:**

```rust
pub(crate) fn pay_owners(world: &mut WorldState, config: &SimulationConfig, group: i32, received: i64);    // step 4 of NC9
pub(crate) fn pay_owner(world: &mut WorldState, config: &SimulationConfig, from: i32, owner: Account, part: i64, kind: TransferKind);
pub(crate) fn due_this_week(world: &WorldState, config: &SimulationConfig, group: i32) -> i64;             // credit_system.rs: interest and instalment
```

- `received`는 이번 주 배당 가운데 바깥 주주의 몫을 뺀 뒤 행에 닿은 돈입니다. `pay_holders`(286)와 뺄셈(698-700)이 이미 순액을 줍니다.
- 주는 돈은 `min(received의 payout_permille, 돈 - due_this_week)`이며 0보다 작지 않습니다. `keeps_out`이거나 행의 세금 빚이 하나라도 열려 있으면 주지 않습니다. 구성원에게는 `stake`로 `split`합니다. 구성원이 없으면 오늘처럼 자리한 고장의 가구가 받습니다. 나누어지지 않는 돈은 남습니다.
- 갈림은 `pass_on_dividends`와 `collect_on_rights`가 함께 부르는 `upkeep::pay_out`(421)에 둡니다. 장부에 있는 집단은 `pay_owners`로 가고, 나머지는 오늘과 같습니다. 그래서 권리에서 나온 이익도 같은 규칙으로 소유주에게 가고, `keeps_out`인 동안에는 주지 않습니다.
- `pay_owner`는 돈을 옮기고(`Dividend`, CF15에서는 `Transfer`) 적습니다. 자기 장사를 하는 상인은 `move_merchant_capital(row, +part)`, 상단의 상인은 `credit_capital`, 가문은 `earner`가 `Dividend`를 세므로 더 할 일이 없고, 가업은 받은 몫의 `payout_permille`를 자기 노드의 가구에 넘깁니다. 파산 재단(`KIND_MERCHANT_ESTATE`)은 아무것도 넘기지 않습니다.
- 모든 시설이 낸 뒤에 번호가 작은 회사부터 봅니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_payout_leaves_what_the_bonds_need_this_week()        // net 100, coins 500, bonds 40: 50. coins 60: 20
#[test] fn outside_holders_come_first_and_half_of_the_rest_goes_on() // 49% outside, 100 paid: half of 51
#[test] fn a_family_passes_on_its_part_and_an_estate_does_not()
#[test] fn a_dividend_changes_no_profit_of_the_member_or_its_employer()
#[test] fn nothing_is_paid_while_a_debt_is_behind_or_tax_is_owed()
#[test] fn a_company_without_members_pays_the_households_of_its_place()
#[test] fn the_gain_on_a_right_goes_to_the_owners_by_the_same_rule()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `systems_production`, `share_capital`과 함께 통과. **5단계:** 커밋 "Pay the owners of a founded company".

### 과제 CF9: 세금 빚(NC24)

**파일:** 새로 만듦 `tests/company_tax.rs`. 고침 `agents/income_tax.rs`(`pay` 447), `agents/nobles.rs`(`tax_shares` 59 → `pub(crate)`), `agents/local_rule.rs`(`earner` 346), `agents/intermediation/tax/allotment.rs`(C-p).

**인터페이스, 만드는 것:**

```rust
pub(crate) struct TaxPart { pub to: Account, pub due: i64 }
pub(crate) fn tax_parts(world: &WorldState, services: &Services, node: i32, due: i64) -> Vec<TaxPart>;     // houses, then the state; after collected_at and share_at
pub(crate) fn pay_company_tax(world: &mut WorldState, services: &Services, payer: Account, node: i32, due: i64);   // money.rs; a facility of the company, or its row
```

- `pay`는 집단이 장부에 있는 시설이면 시설의 돈에서 자르는 곳(453) 앞에서 `pay_company_tax`를 부릅니다.
- `pay`는 행에 대해서도 이것을 부릅니다(권리에 대한 세금, 460). 이때는 시설의 돈이 없으므로 회사의 돈에서 내고 나머지는 빚이 됩니다. 내는 쪽의 돈에서 자르는 규칙은 장부에 있는 회사에는 더 쓰지 않습니다.
- 몫은 `collect_tax`나 `collect_allotted_tax`가 쓰는 순서로 한 번만 계산합니다. 먼저 모든 몫을 시설의 돈에서, 다음에 모자란 것을 회사의 돈에서 내고, 그래도 모자란 것은 받는 쪽마다 `Debt { kind: Tax, debtor: Group, creditor }` 하나가 됩니다. 파산한 회사는 몫 전부가 빚이 됩니다.
- `earner`는 가문이 직접 받는 `CompanyTax`를 셉니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_tax_of_a_village_is_shared_once()       // 100: 20, 20, 20 less 10, 40 = 90. Facility 50, company 20: state gets 20, one debt of 20
#[test] fn no_receiver_gets_more_than_its_part_when_the_debt_is_collected_later()
#[test] fn arrears_count_as_income_of_the_lord()
#[test] fn a_bankrupt_company_owes_the_whole_tax_and_pays_none()
#[test] fn a_yearly_tax_debt_loads_and_grows()         // no ledger entry
#[test] fn a_company_that_starts_the_quarterly_tax_keeps_both_debts_apart()   // C-p, same nation and week
#[test] fn luxury_tax_withheld_is_not_taxed_again()    // C-i: shop and order
#[test] fn a_tax_on_rights_the_row_cannot_pay_becomes_a_debt()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `tax_collection`, `order_tax`, `lord_relief`와 함께 통과. **5단계:** 커밋 "Let a founded company owe the tax its facility cannot pay".

### 과제 CF10: 한 해 안의 자기 차례(NC4, 2단계)

**파일:** 새로 만듦 `agents/investment/companies.rs`. 고침 `agents/investment.rs`(`invest_at` 309, `list_new_groups` 258). 시험은 `tests/company_money.rs`에 둡니다.

대표 투자자 다음에, 그 고장에 자리한 장부의 영업 중인 회사가 번호 순서로 `invest_for(company, place, Scope::Town)`을 거짓이 나오거나 `investment_projects_per_node`를 다 쓸 때까지 합니다. 목록은 그 고장의 첫 차례 전에 만들므로 올해 세운 회사는 기다립니다. `invest_for`는 이런 회사에 `reserve_of`를 쓰고(386), `keeps_out`이면 거짓을 돌려줍니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_founded_company_invests_though_a_richer_group_is_there()
#[test] fn the_place_carries_out_no_more_projects_than_its_limit()    // investor and two companies together
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `investment_cap`, `era_founding`과 함께 통과. **5단계:** 커밋 "Give founded companies a turn in the yearly investment".

### 과제 CF11: 시설 구하기(NC25), B의 문서

**파일:** 새로 만듦 `tests/company_rescue.rs`. 고침 `agents/companies/money.rs`, `agents/bank_npc.rs`(`service_npc_into`, 255와 256 사이), `agents/production/bankruptcy.rs`(`take_over` 113), `agents/share_capital/companies.rs`(C-n), `Docs/GDD/03_Decisions.md`(DEC-080: 세운 회사의 차례. DEC-097: 남겨 둘 돈, 대출이 있어도 도움), `Docs/GDD/systems/SYS_STATE_ECONOMY.md`(세금 빚, 받는 쪽별 나눔, 영주의 밀린 세금은 소득), `Docs/GDD/systems/SYS_PRODUCTION.md`(투자).

**인터페이스, 만드는 것:** `pub(crate) fn rescue(world: &mut WorldState, config: &SimulationConfig, f: usize, fund: i64) -> bool;`

- `rescue`는 아무것도 움직이기 전에 행의 돈이 `fund + consolidation_cost(f)`를 덮는지 봅니다. 그다음 `fund`로 `refill_as_paid_issue`, 이어서 `move_facility_capital(f, fund)`를 합니다. 남겨 둘 돈을 두지 않습니다. 거짓이면 아무것도 바뀌지 않았습니다.
- `service_npc_into`에서 `fund`는 `due`에 현금이 0보다 모자란 만큼을 더한 값입니다. 그 뒤 설계서의 4단계부터 6단계까지를 시설 자신이 갚을 때의 호출(228-242)로 하고 돌아갑니다. 파산한 회사에는 묻지 않습니다(CF3).
- 장부에 있는 회사의 `take_over`는 대출이 있든 없든 `fund`가 시작 현금에 모자란 돈과 대출의 `due`를 더한 값이고, `restart_facility`를 부르지 않으며, 갚은 돈을 올립니다(C-o). 다른 집단은 오늘과 같습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_company_with_the_coins_keeps_a_facility_whose_loan_is_overdue()   // due 0, overdue_weeks 0, balance less the payment, same week
#[test] fn without_them_it_loses_that_facility_and_lives_on()
#[test] fn a_rescue_with_a_consolidation_pays_both_or_nothing()     // due 30, cost 5: 34 moves nothing, 35 pays 30 and 5
#[test] fn a_rescue_changes_no_company_tax_of_the_year()            // with a loan and without
#[test] fn a_rescue_in_production_is_in_the_bank_statistics()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현하고 문서를 고칩니다. **4단계:** `systems_banks`, `share_capital`, `facility_closing`과 함께 통과. **5단계:** 커밋 "Let a founded company save its facility".

## C. 끝

### 과제 CF12: 모든 것의 매각(NC11, 2단계부터 4단계)

**파일:** 새로 만듦 `agents/companies/ends.rs`, `tests/company_bankruptcy.rs`. 고침 `agents/production/bankruptcy.rs`(`seize_facility_in` 201), `agents/facilities/closing.rs`(`has_open_contract`, `heir_of`), `agents/private_banks/invest.rs`(`Seller` 41이 멈춘 회사를 받음).

**인터페이스, 만드는 것:**

```rust
pub(crate) fn step(ctx: &mut SimContext, group: i32);                  // steps 4 and 5 of NC31
fn seize(ctx: &mut SimContext, group: i32, f: usize) -> bool;          // false while it waits
fn sell_rest(ctx: &mut SimContext, group: i32);
```

- `seize`는 설계서의 순서대로 합니다. `has_open_commitments`나 `has_open_contract`인 동안 기다림, `leave_board`, 시설의 돈으로 대출을 잔액 전부까지 갚음(`reduce_loan`, `NpcRepaid::post`), 나머지를 주식에 따라 마지막 배당으로 냄(`pay_holders`), 시설의 빚과 딸린 통행료의 채무자를 회사로 바꿈, `seize_facility_in`. 시설의 빚은 채무자를 바꾸어 넘기며, 내서 넘기지 않습니다.
- `sell_rest`: 상품은 진열대에 남아 다른 파는 사람의 것처럼 팔립니다. 자기 회사의 기다리는 시설에도, 다른 화폐로도 팔립니다(CF4). 회사채는 `sell_bonds`를 거쳐 `resell`로 팔고, 사는 쪽은 거기서처럼 가구와 펀드입니다. 정리 중인 회사와 파산한 회사에 모두 돕니다.
- 경매, 사는 사람이 넣는 시작 현금, `distribute_auction_proceeds`(`agents/bank_system.rs:557`)는 그대로입니다. 회사의 몫은 행에 들어옵니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_lender_gets_the_coins_and_the_board_money_first()     // 80 and 20 on the board, loan 150: 100 before the auction, holders and buyer 0
#[test] fn a_waiting_facility_is_seized_in_the_week_its_contract_ends()  // grace passed before: not seized; a quarter in between adds tax to the debts, moves no coin
#[test] fn its_coins_above_the_buffer_go_to_lender_and_outside_holders_at_the_seizure()
#[test] fn no_coin_leaves_the_row_until_the_payment()                // two facilities, custody, hired merchant, second loan overdue; a fund and the player sell shares; a quarter ends
#[test] fn the_keeper_takes_commission_and_storage_from_the_price_of_the_goods()
#[test] fn a_toll_the_facility_owed_is_owed_by_the_company_after_the_seizure()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `systems_banks`, `private_banks_invest`, `company_freeze`와 함께 통과. **5단계:** 커밋 "Sell what a bankrupt company owns".

### 과제 CF13: 지급, 구성원, 마지막(NC11, 5단계부터 7단계. 책임지는 돈)

**파일:** 고침 `agents/companies/ends.rs`, `agents/credit_system.rs`(`pay_bond_holder` 429 → `pub(crate)`), `economy/treasure.rs`(`is_saved` 386: `ShareIssue`), `agents/intermediation/partnership/assets.rs`(행의 K*를 읽는 함수 하나).

**인터페이스, 만드는 것:**

```rust
fn ready(ctx: &SimContext, group: i32) -> bool;                        // nothing to sell, custody, deposits, hired merchants 0
fn pay_all(ctx: &mut SimContext, group: i32) -> Paid;                  // Paid { ranks: i64, bonds: i64, open: i64 }
pub(crate) fn answers_with(world: &WorldState, config: &SimulationConfig, member: &Member) -> i64;
fn finish(ctx: &mut SimContext, group: i32, end: CompanyState);        // claims end, entry goes, kind 7, event
```

- 순서: `assess_closing_company_tax`(C-r), 1순위는 `settle_memberless_estate`(C-q), 회사채는 액면과 밀린 이자를 더한 값으로 `split`, 자본 빚, 그다음 `open > 0`이면 구성원. 구성원의 돈도 같은 호출로 넘겨 냅니다. 남는 돈은 CF15의 방식으로 나눕니다.
- 구성원: 첫 번째로 `base`에 따라, 각자 `answers_with`까지. 모자란 것은 돈이 남은 사람에게서 장부 순서로. 행에 `ShareIssue`로 내고 `move_merchant_capital(row, -paid)`를 합니다. 상단의 상인은 `min(K*, 돈)`이며 `agents/labor_market.rs:163`처럼 `book_move(..., Purpose::Levy)`를 합니다. 금고의 돈은 현금 다음에 `draw`로 꺼냅니다.
- `answers_with`는 유한책임 구성원, 가문, 파산 재단에서 0입니다.
- `assess_closing_company_tax` 다음에 올해 권리에서 나온 이익(`rights.books.gains`)의 세금을 매기며, 같은 1순위입니다. `finish`는 `research::group_ended`를 부릅니다. 권리는 나라로 가고 점수는 누구의 이름도 아니게 됩니다(C-aa).
- 갚지 못한 것은 오늘의 부도처럼 끝납니다. 행이 없어지고, `BondDefaulted`, `record_default`, `BillRoom::note_default`, `discard_company_tax_allotment`, `CompanyBankrupt`가 이어집니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn bonds_share_what_is_left_by_face_and_interest()             // 300 and 100 with 200: 150 and 50
#[test] fn the_merchant_of_a_limited_partnership_pays_and_the_house_does_not()
#[test] fn members_pay_nothing_when_the_property_is_enough_and_get_the_surplus()
#[test] fn a_member_short_of_coins_is_made_up_by_the_others_in_order()
#[test] fn a_merchant_of_a_trading_company_pays_from_its_own_capital_only()   // the employer's profit is unchanged
#[test] fn coins_in_the_vault_answer_too()
#[test] fn every_coin_is_there_after_a_bankruptcy()
#[test] fn a_closed_row_owes_and_owns_nothing()
#[test] fn the_rights_of_an_ended_company_are_the_states_and_their_last_year_is_taxed()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `systems_credit`, `merchant_exits`, `merchant_vaults`와 함께 통과. **5단계:** 커밋 "Pay the creditors of a bankrupt company, then ask its members".

### 과제 CF14: 기한과 남은 것(NC26, 열린 점 11)

**파일:** 새로 만듦 `tests/company_limit.rs`. 고침 `agents/companies/ends.rs`, `agents/asset_prices.rs`(노드 번호를 위한 `holder_nation` 39, C-s), `economy/markets/lots/succession.rs`와 `economy/markets/storage.rs`(공개 범위만).

두 상태 모두 `week - since >= sale_years * 52`이면 이 순서로 합니다.

| 가진 것 | 기한 전 | 기한에 |
|---|---|---|
| 경매에 나온 시설 | 기다림 | `set_facility_title(world, f, OWNER_BANK, -1)` |
| 계약을 기다리는 시설 | 기다림 | 기다림. 풀리면 압류하고 `auction_weeks`의 경매를 한 번 한 뒤 위와 같음 |
| 자유로운 상품, 외국과 나르는 사람에게 있는 것 포함 | 팖. 외국에서는 `settle_abroad`(`agents/merchants/exits/estate.rs:561`)처럼 `reserve_for_foreign_settlement` | `take_company_stock`(`agents/cargo/tax.rs:171`), 그다음 `free_lots`와 `move_titled`로 그 고장의 가구에 |
| 예약, 담보, 위탁된 상품 | 기다림 | 기다린 뒤 위와 같음 |
| 회사채 | 팖 | 행 전체의 보유자를 그 고장의 노드로 |
| 예금, 보관소 | 돈을 기다림 | 기다림 |
| 환어음, 맡긴 돈, 지급 중인 재단 청구, 진행 중인 땅 사업 | 기다림. 돈이나 시설로 끝남 | 기다림 |
| 남이 회사에 진 빚, 재단에 대한 청구, 의뢰인 상품 | 때가 되면 받음 | 그 고장의 가구로(`pass_estate_rights` 693, `inherit_client_goods` 655) |
| 행이 가진 시설 주식, 투기 사업 주식, 펀드 몫 | `sell_holdings`의 길로 팖 | 보유자 번호로 나라의 가구에, 돈 없이 |
| 채굴권 | 시설과 함께 감 | 남을 수 없음 |
| 기술에 대한 권리 | 사용료가 들어옴 | 끝날 때 나라로(CF13). 아무것도 붙잡지 않음 |
| 밀린 보관료 | 1순위 | `close_market_fee_account`(`economy/markets/storage.rs:289`) |

기한에는 "기다림" 칸의 것이 없어지는 순간 `ready`가 참입니다. 그다음 지급(파산)이나 폐업(정리 중)이 옵니다. 집단이 없는 시설의 나중 값은 오늘처럼 나라의 은행으로 갑니다. 목록은 행 번호 순서로, 상품은 시장 노드와 묶음 번호 순서로 봅니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_facility_nobody_buys_ends_the_wait_after_its_years()
#[test] fn at_the_limit_nothing_is_left_on_the_row()                   // both states: coins, custody, deposits, goods, bonds, claims, shares
#[test] fn a_bond_goes_to_the_households_with_its_unpaid_interest()     // 50 of interest; the next payment reaches them
#[test] fn a_reserved_lot_and_a_facility_with_a_contract_wait_then_leave()
#[test] fn goods_in_another_currency_are_settled_there()                // the exchange fee of the sale does not stop the run
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `merchant_exits`, `stock_market`과 함께 통과. **5단계:** 커밋 "End a stopped company after its years".

### 과제 CF15: 폐업(NC13)

**파일:** 새로 만듦 `tests/company_closing.rs`. 고침 `agents/companies/ends.rs`, `agents/intermediation/partnership/figures.rs`(출자금과 바탕 출자금만으로 계산하는 `parts` 106).

**인터페이스, 만드는 것:** `fn shares_at_end(coins: i64, members: &[Member]) -> Vec<i64>;`와 `fn owed(ctx: &mut SimContext, group: i32) -> i64;`(1순위, 자본 빚, 모든 회사채의 액면과 이자. 행의 화폐로).

- `ready`이면 세금을 매기고, `coins >= owed`이면 `pay_all`, 나누기, `finish`를 합니다. 아니면 `stop(..., Bankrupt)`이고 같은 주에 지급합니다.
- `shares_at_end`는 `CompanyFigures::parts`의 규칙을 씁니다. 남는 돈은 `stake`로, 손실은 `base`로 나눕니다. 0보다 작은 몫은 0이 되고 나머지가 `base`로 떠안습니다. `pay_owner`가 `Transfer`로 내므로 소득이 아닙니다. 구성원이 없으면 그 고장의 가구가 받습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_loss_is_shared_by_base()                      // stakes 150 and 50, 100 left: 75 and 25
#[test] fn a_long_bond_is_paid_at_once_at_the_closing()     // coins 200, bond 100 with 400 weeks: 100 and interest; members the rest; never bankrupt
#[test] fn with_too_few_coins_it_is_bankrupt_that_week()    // 90
#[test] fn the_members_may_found_again_after_the_end()      // stake_of is None
#[test] fn the_open_quarter_is_taxed_before_the_payment()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `company_bankruptcy`, `merchant_exits`와 함께 통과. **5단계:** 커밋 "Close a founded company and divide its coins".

### 과제 CF16: 파산한 상인의 출자금(NC14, NC12), C의 문서

**파일:** 새로 만듦 `agents/companies/estates.rs`, `tests/company_estates.rs`. 고침 `agents/merchants/exits/liquidation.rs`(`settle_bankruptcy` 36, 재단이 없는지 보는 검사 107), `agents/merchants/exits/estate.rs`(`end_idle` 837), `Docs/GDD/03_Decisions.md`(DEC-097: 손실 처리 대신 파산), `Docs/GDD/systems/SYS_BANKING.md`(파산, 폐업 때 일찍 갚는 회사채, 재무 보고), `Docs/superpowers/specs/2026-12-23-merchant-exits-design.md`와 그 `.ko.md`(5.2).

**인터페이스, 만드는 것:**

```rust
pub(crate) fn to_estate(world: &mut WorldState, merchant: i32, estate: Option<i32>);   // None: passes on at once
pub(crate) fn pass_on(world: &mut WorldState, estate: i32);                            // claims paid, or estate_years over
```

- `to_estate`: 보유자가 `Account::Group(estate)`, 책임이 `Liability::Limited`, `estate_since`가 그 주가 됩니다. 재단의 주간 처리는 `end_idle` 앞에서 행 순서로 `pass_on`을 부릅니다.
- 물려받는 쪽은 상인 행의 `agents.group`이며, `KIND_PRIVATE_ENTERPRISE`이고 플레이어의 것이 아니고 다른 회사에 들지 않았을 때입니다. 이미 구성원이면 출자금과 바탕 출자금을 더하고 책임은 그대로 둡니다. 아니면 목록 끝에 `Limited`로 들어옵니다. 물려받을 쪽이 없으면 재단을 뺀 다른 구성원이 `stake`로 나누고(`split`), 아무도 없으면 빈 항목으로 남습니다.
- `end_idle`에 조건 하나가 더해집니다. 장부에 출자금이 없어야 합니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn an_estate_with_a_stake_does_not_end_and_shares_its_dividend()     // coins reach creditors by rank
#[test] fn the_family_that_is_a_member_already_gets_the_stake_added()       // one member, old liability, the save loads
#[test] fn a_family_that_was_no_member_enters_limited()
#[test] fn a_company_of_the_opening_world_and_another_estate_get_none()      // others take it by stake
#[test] fn without_an_estate_the_stake_passes_in_the_same_week()
#[test] fn a_company_whose_last_member_is_gone_pays_the_households()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현하고, 한국어판이 있는 문서는 두 언어로 고칩니다. **4단계:** `merchant_exits`와 함께 통과. **5단계:** 커밋 "Pass on the stake of a bankrupt merchant".

## D. 설립

### 과제 CF17: 누가 세울 수 있는가(NC3, NC5)

**파일:** 새로 만듦 `agents/companies/founding.rs`, `tests/company_founding.rs`. 고침 `agents/investment.rs`(`execute` 162), `agents/local_rule.rs`(`execute` 48, `held_back` 290), `agents/local_rule/farm.rs`(275, 283 → `pub(crate)`). `tests/lord_works.rs`, `tests/lord_farm.rs`, `tests/dispositions_world.rs`는 `LocalRuleSystem`만 따로 돌리므로 `testing/companies.rs`를 거쳐 `year_of_works`도 불러야 합니다.

**인터페이스, 만드는 것:**

```rust
pub(crate) fn year_of_works(ctx: &mut SimContext);                                   // local_rule.rs (C-u)
pub(crate) struct Founder { pub purse: Account, pub spare: i64 }
pub(crate) fn candidates(world: &WorldState, services: &Services, node: i32) -> Vec<Founder>;   // sorted; at least least_stake
```

- 조건과 여윳돈은 NC5의 표와 같습니다. "밀린 것"은 C-x입니다. 상인의 빚은 대출, 상환 청구 어음, 자기 빚이며 각각 열린 금액으로 셉니다.
- 가문: `year_of_works` 뒤의 `held_back`에 올해 몫이 들어 있습니다.
- 모든 고장의 상인을 한 해에 한 번 행 순서로 읽어 집이 있는 고장별로 모읍니다. 정렬은 여윳돈이 큰 것부터, 다음으로 상인, 가문, 가업, 마지막으로 번호입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn an_improver_sets_its_works_aside_before_it_founds()       // 600, keep 100: 400 set aside, spare 100; still 400 at the week's end
#[test] fn a_merchant_with_coins_only_in_the_vault_is_a_candidate()
#[test] fn who_may_not_found()                                       // royal house, hired, dormant, overdue, with a stake, the player's family, under the least stake
#[test] fn the_order_is_spare_then_sort_then_id()
#[test] fn the_works_run_though_the_payback_key_is_zero()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `lord_works`, `lord_farm`, `lord_relief`, `lord_toll`, `dispositions_world`와 함께 통과. **5단계:** 커밋 "Find who can found a company, after the works of the houses".

### 과제 CF18: 혼자서, 함께(NC4, NC6, NC7, NC8, NC16, NC20)

**파일:** 새로 만듦 `tests/company_kinds.rs`. 고침 `agents/investment/companies.rs`, `agents/companies/founding.rs`, `agents/investment.rs`(`invest_at`, 집단 -1로 쓸 수 있는 `weigh_new_facilities` 531).

**인터페이스, 만드는 것:**

```rust
pub(crate) fn kind_for(world: &WorldState, founders: &[Founder], guild: bool) -> (CompanyKind, Vec<Liability>);   // the table of NC20
impl Investor<'_> { fn found_companies(&mut self, node: i32, left: &mut i32) -> bool;                             // steps 3 to 6, at most one
    fn best_new(&mut self, node: i32, cash: i64, trade: Option<i32>) -> Option<Project>; }                       // group -1
pub(crate) fn carry_out(ctx, node: i32, project: &Project, founders: &[Founder]) -> Option<i32>;
```

- `best_new`: 먼저 `best_project`(371)처럼 고장이 찼는지 보고, 가업이 없는 고장이면 가업의 출자금을 돈에서 빼고, -1로 `weigh_new_facilities`를 합니다. 증축은 내놓지 않습니다.
- 순서: `members_max`까지의 가장 큰 합을 먼저 봅니다. 없으면 5단계와 6단계로 갑니다. 있으면 첫 후보 혼자, 다음에 2명, 3명으로 늘립니다. 사업을 찾은 첫 수가 세웁니다.
- `carry_out`: `Founder::Group(-1)`로 `founding_cost`를 다시 계산하고 합보다 크면 그만둡니다. 출자금은 `split(cost, spare)`입니다. 현금이 덮지 못하는 만큼 금고에서 `draw`합니다. 그다음 행(`node`는 그 고장, 분류 -1, 돈 0), `ShareIssue`로 출자금, `move_merchant_capital(row, -stake)`, 장부, `record_founding`, 새 집단의 `found_facility`, `CompanyFounded`입니다. 새 시설은 `facilities_at`과 `read_uses`에, 집단은 `list_new_groups`로 더합니다.
- 습관(NC8): 가장 큰 출자금이 가업의 것이면 행의 `aid_habit`을 그 가업의 습관으로 놓습니다. 아니면 뽑지 않은 채로 두고 `draw_habits`가 뽑습니다.
- 길드(NC16): 할 일이 없습니다. 회원 자격은 `GuildIndex`에서 나옵니다. 광산은 첫 요금을 `founding_cost` 안에서 냅니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn who_can_pay_founds_alone_though_others_have_coins()
#[test] fn with_three_needed_exactly_three_join()                  // stakes add up to the cost; row 0 coins, facility its start cash
#[test] fn a_cost_above_the_sum_moves_nothing()                    // no row, no coin
#[test] fn at_most_one_founding_per_place_and_year()
#[test] fn a_place_that_is_full_founds_nothing()
#[test] fn each_founding_gets_its_kind_and_liabilities()            // every row of the table of NC20 and both "if" clauses
#[test] fn a_company_takes_the_habit_of_its_largest_family()        // else the drawn one, the same after a load
#[test] fn the_new_workshop_is_in_the_guild_of_its_trade()
#[test] fn a_stake_is_no_loss_and_no_living_of_a_house()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `investment_cap`, `era_founding`, `regional_guilds`, `metals_rights`와 함께 통과. **5단계:** 커밋 "Found companies alone or together".

### 과제 CF19: 유한책임의 값(NC27)

**파일:** 고침 `agents/bond_desk.rs`(`CompanyRooms::room` 746, `company_room` 694), `agents/companies.rs`. 시험은 `tests/company_kinds.rs`에 둡니다.

**인터페이스, 만드는 것:** `pub(crate) fn debt_share(world: &WorldState, config: &SimulationConfig, group: i32) -> Fx;`

장부에 있으면, 재단을 뺀 무한책임 구성원이 전체 `base`의 `unlimited_part_permille` 이상을 가질 때 `company_debt_share`이고, 아니면 `limited_debt_share`입니다. 구성원이 없는 회사는 낮은 쪽입니다. 장부에 없으면 오늘과 같습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn a_limited_company_gets_half_the_room_of_a_partnership()
#[test] fn a_house_with_950_and_a_merchant_with_50_gets_the_lower_room()
#[test] fn a_company_over_its_limit_sells_no_new_bond_and_repays_as_agreed()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `systems_credit`과 함께 통과. **5단계:** 커밋 "Lend less where nobody answers".

### 과제 CF20: 1단계부터 4단계까지의 전체 세계, D의 문서

**파일:** 새로 만듦 `tests/company_world.rs`. 고침 `Docs/GDD/03_Decisions.md`(DEC-080: 창업자에게 차례가 있음. DEC-097: 낮은 한도), `Docs/GDD/systems/SYS_BANKING.md`(유한책임 회사의 한도), `Docs/GDD/systems/SYS_PRODUCTION.md`, `Docs/superpowers/specs/2026-12-27-participant-dispositions-design.md`와 그 `.ko.md`(새해 주에는 사업이 투자보다 먼저).

- [ ] **1단계: 작은 표본 세계의 시험**(`build_sample`, 새해 앞뒤의 몇 주, 상태마다 회사를 심음)**:**

```rust
#[test] fn coins_are_the_same_through_every_step_of_a_company()     // founding of each kind, payout, tax debt, rescue, bankruptcy, closing, member's bankruptcy
#[test] fn one_worker_and_eight_give_the_same_week()
#[test] fn a_save_in_each_state_continues_the_same()
#[test] fn no_closed_row_has_coins_custody_deposits_goods_or_bonds()
```

- [ ] **2단계:** 찾아낸 것을 고치고 문서를 고칩니다. **3단계:** 합치기 전에 늘 하듯 전체 시험을 한 번 돌립니다. **4단계:** 커밋 "Check founded companies in the whole world". 그 뒤 A부터 D까지 함께 합칩니다.

## E. 길드

### 과제 CF21: 조합 출자 회사(NC28)

**파일:** 새로 만듦 `tests/company_guilds.rs`. 고침 `agents/investment/companies.rs`, `agents/companies/founding.rs`.

**인터페이스, 만드는 것:** `struct GuildPurses { families: BTreeMap<i32, Vec<Founder>> }`(직능 길드 → 그 가업들, 여윳돈과 번호로 정렬). 한 해에 한 번 `GuildIndex::member_of`(`agents/regional_guilds.rs:133`)로 시설을 한 번 훑어 만듭니다.

- 고장마다 `guild_region(place)`의 모든 직능 길드를 번호 순서로 봅니다. 가장 큰 합을 먼저 봅니다. 사업을 찾은 길드가 있으면 n = 2, 3, … `members_max`로, 길드마다 그 직능과 첫 n명의 합으로 `best_new`를 하고, 사업이 있는 첫 n이 세웁니다. 직능은 `trade_of`입니다. 길드가 없는 직능은 찾지 않습니다(C-y).
- 가업의 조건은 NC5와 NC3과 같고, 그 고장의 나라에 속해야 합니다. 올해 이미 회사에 든 쪽은 지나칩니다.
- `kind_for(..., guild = true)`는 유한회사입니다. 길드의 행은 아무것도 내지 않습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_fewest_families_of_the_guild_found_what_the_place_cannot()   // two of four, stakes by spare
#[test] fn never_a_family_of_another_trade_or_region_a_company_or_the_player()
#[test] fn the_guilds_coins_are_unchanged()
#[test] fn a_place_that_can_pay_itself_does_not_ask_the_guild()
#[test] fn a_member_who_loses_its_workshop_keeps_its_stake()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `regional_guilds`, `company_founding`과 함께 통과. **5단계:** 커밋 "Let families of one guild found a workshop".

### 과제 CF22: 누가 길드를 쥐고 있는가(NC29), E의 문서

**파일:** 고침 `views/guilds.rs`(`GuildFacts` 14, `facts` 61), `Docs/GDD/systems/SYS_INTEREST_GROUPS.md`, `Docs/superpowers/specs/2026-12-27-regional-guilds-opinion-hedge-design.md`와 그 `.ko.md`(8.1과 V3). 시험은 `tests/company_guilds.rs`에 둡니다.

**인터페이스, 만드는 것:** `GuildFacts`에 `companies_permille: i64`와 `largest_owner_permille: i64`를 더하며, 회원 시설 전체에 대한 몫입니다. 주인은 집단이고 플레이어의 시설은 한 주인입니다. 회사는 `KIND_COMPANY`나 종류 12입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_view_shows_the_part_of_companies_and_of_the_largest_owner()   // 4 workshops: 3 of companies, 2 of one: 750 and 500
#[test] fn a_guild_without_a_member_shows_zero()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현하고 문서를 고칩니다. **4단계:** `regional_guilds`와 함께 통과. **5단계:** 커밋 "Show who holds a guild".

## F. 주식

### 과제 CF23: 표와 값(NC22)

**파일:** 새로 만듦 `agents/companies/shares.rs`, `tests/company_shares.rs`. 고침 `lib.rs`(`TURN0_KEYS`), `agents/share_capital.rs`(`ShareIssuer` 22: `Company(i32)`), `agents/share_capital/companies.rs`(`listing_room` 95, `paid_issue_facility` 339: `is_lords_farm`처럼 0과 거절), `agents/investing.rs`(`holder_purse` 89, `holders_are_sound` 95), `agents/companies/book.rs`(`Traded`를 받음), `agents/companies/money.rs`(주식에 따른 배당), `agents/companies/ends.rs`(주식 소각).

**인터페이스, 만드는 것:**

```rust
native_table! CompanyShareTable "agents.company_shares", 1 { company: i32, holder: i32, count: i64, since: i32 }   // since: week an estate got them, else -1
pub fn merchant_holder(row: i32) -> i32;                                  // HOUSE_HOLDER_BASE + HOLDERS + row
pub(crate) fn net_worth(world: &WorldState, services: &Services, company: i32) -> i64;
pub(crate) fn share_price(world, services, company: i32) -> Option<i64>;  // None once stopped
pub(crate) fn share_value(world, services, company: i32) -> i64;          // no premium, no floor, at least 0: for holders' books
```

- `agents/private_banks/shares.rs`처럼 만듭니다. 값은 NC22대로, `asking_price`로 본 시설에서 대출을 빼고, 돈, 증권, 보관소, 예금을 더하고, 회사채, 밀린 이자, 모든 빚을 뺀 뒤 주식 수로 나누고 대륙의 프리미엄을 곱합니다. `LEAST_SHARE_PRICE`보다 작지 않습니다.
- `merchant_holder`는 가문 위의 빈 범위를 씁니다(`agents/investing.rs:63-84`). `holder_purse`가 이것을 알아야 합니다. 그러지 않으면 `holder_nation`이 그 번호를 나라로 읽습니다.
- 여는 것을 거절하는 경우: 한 회사에 두 번 나오는 보유자, 1보다 작은 수, `Company.shares`와 다른 합, `JointStock`이 아닌 회사, 모르는 보유자. `Company.shares`는 `company.shares`에서 시작하고 CF26의 발행마다 늘어납니다.
- 배당은 `count`로 나누고, 주인 쪽의 기록은 `pay_owner`가 합니다. 끝날 때는 주식에 따라 돈을 나눈 뒤 행을 없앱니다. 구성원이 내는 돈은 없습니다(NC11, 6단계).
- 시설의 공개 매수(DEC-134)는 `listing_room`이 0이므로 이런 회사를 지나칩니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn the_shares_come_back_from_a_save_and_bad_ones_are_refused()
#[test] fn the_price_is_what_the_company_is_worth_per_share()       // each term planted once; the floor; none once stopped
#[test] fn a_joint_stock_company_lists_no_shares_of_its_facilities()
#[test] fn a_dividend_goes_by_shares_and_a_family_passes_on_its_part()
#[test] fn shareholders_pay_nothing_in_a_bankruptcy_and_lose_their_shares()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `share_capital`, `private_banks_ownership`, `company_book`과 함께 통과. **5단계:** 커밋 "Keep the shares of joint-stock companies".

### 과제 CF24: 거래와 읽는 곳(NC22, NC14)

**파일:** 고침 `agents/companies/shares.rs`, `agents/companies/estates.rs`, `commands/private_bank.rs`(`BuyBankShare` 325 옆), `commands/player_command.rs`(263, 504, 654), `agents/private_banks/{fund,invest}.rs`, `agents/asset_markets.rs`(`fundamentals` 363), `stats/disclosure.rs`, `stats/statement_history.rs`, `views/companies.rs`, `views/private_banks.rs`(248, 플레이어의 주식), `agents/share_income.rs`(주식 소득세와 연간 보고), `agents/balance_sheet.rs`(142, 플레이어의 담보), `agents/bank_seizure.rs`(148, 은행이 플레이어에게서 가져가는 것).

**인터페이스, 만드는 것:** `BuyCompanyShare { company: i32, count: i64 }`, `SellCompanyShare { company: i32, count: i64 }`: 은행 주식처럼 그 대륙의 은행 지점에서.

- 사는 주문은 가구에게서 먼저, 다음에 주식이 가장 많은 펀드에게서 채우며, 같으면 은행 번호가 작은 쪽입니다. 둘이 가진 것보다 클 때만 거절합니다. 파는 주문은 가구에게 갑니다.
- `sell_holdings`는 회사채, 시설 주식, 회사 주식을 표의 순서대로 팔고 멈춘 회사는 지나칩니다. 사는 쪽도 지나칩니다.
- 주식회사는 첫날부터 공개 회사입니다. `fundamentals`는 가구가 가진 주식만 셉니다. 병합, 공매도, 되사기는 없습니다.
- 파산 재단: `to_estate`는 출자금처럼 주식도 옮깁니다. 재단은 가구에 돈이 있는 만큼 주마다 팝니다. 청구를 다 갚았거나 `estate_years`가 지났을 때 남은 것은 가업으로, 없으면 상인의 집이 있는 고장의 가구로 갑니다. `end_idle`은 회사 주식도 묻습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn an_order_larger_than_the_households_hold_takes_the_rest_from_the_funds()   // 20 with 5: 15 from the fund with most
#[test] fn after_the_stop_nobody_trades()                         // player's orders refused; no fund, household or estate buys or sells
#[test] fn a_stopped_share_counts_at_its_value_in_a_funds_books()
#[test] fn an_estate_with_200_shares_and_no_buyer_lives_on_and_passes_on_the_dividend()
#[test] fn unsold_shares_of_an_estate_go_to_the_family_or_the_households()
#[test] fn a_joint_stock_company_is_public_from_the_first_day()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `stock_market`, `private_banks_fund`, `private_banks_invest`, `merchant_exits`와 함께 통과. **5단계:** 커밋 "Trade the shares of joint-stock companies".

### 과제 CF25: 주식으로 세우기(NC21)

**파일:** 새로 만듦 `tests/company_share_founding.rs`. 고침 `agents/investment/companies.rs`, `agents/companies/founding.rs`.

**인터페이스, 만드는 것:** `struct ShareOffer { price: i64, founders: Vec<i64>, funds: Vec<(i32, i64)> }`와 `fn plan_offer(world, services, cost: i64, founders: &[Founder], nation: i32) -> Option<ShareOffer>;`(순수 함수. 주식이 하나라도 팔리지 않거나 창업자의 몫이 모자라면 `None`).

- 한 해의 6단계이며, 3단계부터 5단계까지가 아무것도 세우지 못했을 때입니다. 찾는 합은 `min(spare + 지금 사는 펀드의 돈, spare * 1000 / founders_part_permille)`이고, 가업이 없는 고장이면 그 출자금을 뺍니다.
- 값: 비용을 `company.shares`로 나누어 올림합니다. 창업자는 여윳돈에 따라 온전한 주식을 사며, 각자 낼 수 있는 만큼까지입니다. 펀드의 돈은 `sell_to_funds`(`agents/private_banks/shares.rs:484`)가 세는 방식으로, 돈이 많은 쪽부터, 같으면 은행 번호가 작은 쪽부터 씁니다. `fund_waits`도 거기와 같습니다.
- 모두 채워진 제안만, 출자금 대신 주식을 쓰는 `carry_out`으로 실행합니다. 올림에서 남은 돈은 행에 남습니다.
- 습관: 주식이 가장 많은 창업자가 가업이면 그 습관입니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn with_one_coin_too_few_in_the_funds_nothing_happens()         // no share, no row, no coin
#[test] fn the_founders_need_their_part_in_whole_shares()               // 500 shares: 150; 1000 shares, five with 30,450 at 508: 295, no founding
#[test] fn the_coins_too_many_are_the_first_cash_of_the_company()
#[test] fn a_guild_that_can_pay_comes_before_the_market()               // written by whichever of E and F is built second
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `company_founding`, `private_banks_ownership`과 함께 통과. **5단계:** 커밋 "Found companies by offering shares".

### 과제 CF26: 나중에 더하는 자본(NC22)

**파일:** 고침 `agents/investment.rs`(`invest_for` 390-401), `agents/investment/companies.rs`, `agents/companies/shares.rs`. 시험은 `tests/company_shares.rs`에 둡니다.

**인터페이스, 만드는 것:** `fn issue_for(world, services, company: i32, gap: i64) -> bool;`

자기 차례에 가장 좋은 사업이 본전을 뽑는데 돈과 빚 여유가 모자라면, 모자란 만큼 이번 주 값으로 올림한 수의 새 주식을 나라의 펀드에 전부 팔거나 전혀 팔지 않습니다. `keeps_out`이거나, `net_worth <= 0`이거나, 값이 `share_value`보다 낮으면(프리미엄이 1보다 작으면) 하지 않습니다. `ShareIssue`로 행에 들어오며 이익이 아닙니다. 사업은 같은 호출에서 실행합니다. 플레이어의 몫을 따로 두지 않습니다.

- [ ] **1단계: 실패하는 시험:**

```rust
#[test] fn no_issue_at_a_premium_of_600_permille()
#[test] fn an_issue_pays_for_the_project_in_the_same_week_or_does_not_happen()
#[test] fn no_issue_for_working_cash_or_while_behind()
#[test] fn an_issue_lowers_the_players_part_but_not_its_value()
```

- [ ] **2단계:** 실행이 실패합니다. **3단계:** 구현. **4단계:** `company_money`, `stock_market`과 함께 통과. **5단계:** 커밋 "Let a joint-stock company raise capital for a project".

### 과제 CF27: 주식이 있는 전체 세계, F의 문서

**파일:** 고침 `tests/company_world.rs`(네 시험 모두에 상태마다 주식회사 하나), `Docs/GDD/03_Decisions.md`(DEC-129, DEC-134, DEC-145 8항과 756줄의 K4a 글), `Docs/GDD/02_Data_Formats.md`(섹션 `agents.company_shares`), `Docs/GDD/systems/SYS_BANKING.md`와 `Docs/GDD/systems/SYS_MARKETS.md`(회사 주식), `Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md`와 그 `.ko.md`(U2).

- [ ] **1단계:** 네 시험을 넓힙니다. 주식을 모르는 처리가 있으면 실행이 실패합니다. **2단계:** 고치고 문서를 고칩니다. **3단계:** 합치기 전에 늘 하듯 전체 시험을 한 번 돌립니다. **4단계:** 커밋 "Check joint-stock companies in the whole world".

## 밸런싱으로 넘기는 것

설계서 13절의 목록 그대로입니다. 이 계획에서 더하는 것: 압류 때 시설 자신의 통행료 빚이 얼마나 자주 남는지(C-f), 멈춘 뒤 회사가 계약을 몇 주나 기다리는지(C-k).

## 규칙마다 짓는 과제

| 규칙 | 과제 |
|---|---|
| NC1 | CF3, CF18 |
| NC2 | CF2 |
| NC3 | CF2, CF17 |
| NC4 | CF10, CF18, CF21, CF25 |
| NC5 | CF17 |
| NC6 | CF18 |
| NC7 | CF18 |
| NC8 | CF18, CF25 |
| NC9 | CF8, CF23 |
| NC10 | CF7 |
| NC11 | CF5, CF12, CF13 |
| NC12 | CF2, CF16 |
| NC13 | CF5, CF15 |
| NC14 | CF16, CF24 |
| NC15 | CF3 |
| NC16 | CF18 |
| NC17 | CF6, CF24 |
| NC18 | CF2, CF12, CF13 |
| NC19 | CF2, CF18 |
| NC20 | CF18, CF21, CF25 |
| NC21 | CF25 |
| NC22 | CF23, CF24, CF26 |
| NC24 | CF9 |
| NC25 | CF11 |
| NC26 | CF14 |
| NC27 | CF19 |
| NC28 | CF21 |
| NC29 | CF22 |
| NC30 | CF3, CF5 |
| NC31 | CF5, CF12, CF15 |
| NC32 | CF4 |

NC23은 설계서에서 빠졌습니다.

| "계획이 정할 것"(13절) | 정한 곳 |
|---|---|
| `service_bonds`가 끝나지 않음 | C-c, CF3 |
| "밀림"의 검사 | C-a, CF3 |
| 병합의 비용 | C-n, CF11 |
| `refill_as_paid_issue`가 늦게 거절함 | CF11 |
| NC32의 종류, 통계 뒤의 지급 | C-g, C-h, CF4 |
| NC31에는 자기 호출이 필요함 | C-d, CF5 |
| 일찍 갚은 회사채 | C-e, C-t, CF5 |
| 은행의 처리 밖에 있는 `take_over` | C-o, CF11 |
| 투자가 일찍 돌아감 | C-u, CF17 |
| 원장 항목이 없는 세금 빚 | C-p, CF9 |
| 끝날 때 열려 있는 분기 | C-r, CF13, CF15 |
| 해고 표시, 원인, 퇴직금 | C-z, CF5 |
| 가구의 회사채 행 | C-s, CF14 |
| 다른 화폐로 파는 상품 | CF14 |
| `KIND_COMPANY`를 부르는 곳, 종류 12가 있는 저장 파일 | CF2, CF3 |
| 열린 점 11 | C-v, C-w, CF14 |

## 리드에게 남긴 것

**1. 리드가 답한 것(12-30).** 설계서의 문장과 다른 곳에서는 이 답을 따릅니다(설계서 16절).

| # | 사항 | 보여 주는 곳 | 답 |
|---|---|---|---|
| 1 | 회사의 행이 상품을 다른 화폐로 팔면 파는 쪽이 환전 수수료를 `FxFee`라는 따로 된 기록으로 내는데, NC32에 이 이름이 없습니다 | `economy/settlement/exchange.rs:383`, `economy/pricing/foreign.rs:439, 504` | 행이 자기 상품을 팔 때 값에서 떼이는 것에는 수수료, 그 진열대에 밀린 보관료, 판매가 적는 세금과 함께 그 판매의 환전 수수료도 들어갑니다. 외국에서 받는 빚에 붙는 수수료도 같으며, 받는 쪽이 냅니다(`agents/contract_system/payment.rs:81`)(CF4, CF12, CF14) |
| 2 | 기다리는 시설이 자기 회사가 진열대에 내놓은 재료를 살 수 있습니다. NC32는 시설의 재료값을 허용하지만 시설에서 행으로 가는 돈은 허용하지 않습니다 | NC32의 "시설과 회사 사이". `Purchase`는 어느 진열대인지 말하지 않음 | 시설에서 행으로 가는 `Purchase`를 허용합니다. 값은 모든 구매처럼 시장 값입니다. 상품과 바꾸는 돈이지 나눠 주는 돈이 아닙니다(CF4, CF12) |
| 3 | 기다리는 시설의 길드 회비가 두 목록 어디에도 없습니다 | `agents/regional_guilds/books.rs:222` | C-m을 그대로 둡니다. 파산한 회사의 시설은 회비를 내지 않고 빚도 생기지 않습니다(CF3) |
| 4 | NC25는 시설의 빚을 회사의 빚이라고 하지만, 시설 이름으로 진 통행료는 시설에서만 냅니다 | `agents/intermediation/arrears.rs:190` | C-f를 그대로 둡니다. 이런 통행료로는 회사가 "밀림"이 되지 않고, 압류 때 회사로 넘어갑니다(CF5, CF12) |

**2. 설계서에 필요한 수정.**

- 종류를 저장해야 합니다(C-b). "`StakeForm`과 책임으로 적는다"로는 유한책임 출자금을 물려받은 뒤 종류가 평생 그대로 남지 않습니다.
- `StakeForm::Traded`는 이미 있습니다(NC2는 더한다고 적었습니다).
- 4절과 NC9가 말하는 배당 합의 결함은 고쳐졌습니다. `agents/production/upkeep.rs`의 `pay_holders` 286, `pass_on_dividends` 389입니다.
- `has_open_commitments`는 열린 계약을 보지 않습니다(NC11, 3단계. C-k).
- NC30의 표에 영구 폐쇄와 길드 회비가 없습니다(C-l, C-m).
- NC24의 사치세는 확인했고 규칙이 필요 없습니다(C-i). 열린 점 12 (b)는 정해졌습니다. 금고 규칙은 남습니다(C-j).
- `03_Decisions.md`에서 K4a의 줄은 712가 아니라 이제 756입니다.
- 옮겨 간 줄, `agents/` 안에서: `bank_npc.rs` `service_npc_into` 208, `local_rule.rs` `held_back` 290, `earner` 346, `policy_system.rs` 238, 277, 308, `subsidies.rs` `open_producer` 343, `existing_producer` 428, `regional_guilds.rs` 22, 33, 108, 133, `intermediation/tax/weekly.rs` 425, 486, `intermediation/hiring.rs` 400, `merchants/exits/estate.rs` `inherit_goods` 610, `end_idle` 837, `nobles.rs` `collect_tax` 210, `income_tax.rs` `pay` 447, `credit/secured.rs` 789.

**3. 확인하지 못한 것.** 아무것도 짓거나 돌리지 않았습니다. 데이터 파일과 `engine/fes-data/tests`가 작업 폴더에 없어서 CF1의 설정 시험 이름은 찾아봐야 합니다. `finish:stats` 뒤에 돈을 내는 사건 처리기는 검색으로만 찾았고, 없었습니다.
