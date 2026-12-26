# Steam PC판 UI·디자인·에셋 사전 조사 · 2026년 12월 15일

**사용자 승인 완료 · 2026-12-15.** 명령 전수 대조와 주문·복구 검토를 반영한 보완 기획서를 사용자가 승인했다. 이 판본을 UI·UX·에셋 종합 마스터플랜의 기준으로 사용한다. 앞선 검토 판정은 당시 버전의 기록이다. [미확정 안건](2026-12-15-ui-open-decisions.ko.md)에 선택지로 남긴 대기 주문 저장 방식과 플레이어 공개 명령 범위 등은 별도로 결정한다. 구현·에셋 제작·출시 검증은 별도 단계다.

**육각 월드맵에서 목적지를 선택하면 항로 장부가 열리고, 현재 거점에 들어가면 마을 풍경이 열린다.** 다음 기획에서 가장 중요한 구분은 보고 있는 곳, 실제로 있는 곳, 이미 주문한 행동이다. 시세를 열람하거나 목적지를 고른 것만으로 거래나 이동이 이뤄져서는 안 된다. 이후 모든 화면 명세에서 현재지·열람 대상·확정한 행동을 구분해 표시한다.

[명령 39개 대조표](2026-12-15-ui-command-audit.ko.md) · [정산·복구 검증안](2026-12-15-ui-order-recovery.ko.md)

[문서 색인](2026-12-15-ui-document-index.ko.md) · [경제 시스템](2026-12-15-ui-system-matrix.ko.md) · [화면 흐름](2026-12-15-ui-screen-flow.ko.md) · [에셋](2026-12-15-ui-asset-inventory.ko.md) · [미확정 안건](2026-12-15-ui-open-decisions.ko.md)

**독립 검토 후 정리.** 기획용 기준 자료다. 생산시설 창구는 미구현이며 은행 진입 방식과 상태 관리 주체는 미정이다. 데스크톱 통합판은 미검증이다. [검토 결과](2026-12-15-ui-review-antigravity.ko.md)와 [검증 제안](2026-12-15-ui-open-decisions.ko.md#integration)을 함께 본다.

## 1. 사용자 승인과 적용 범위

PC 목표에는 이번 세션 사용자 요청 §3·4를 우선한다. 아래 G는 Docs/GDD, S는 Docs/superpowers/specs, P는 Docs/superpowers/plans, R은 Docs/superpowers/research다. 연도 생략 시 2026년이며 금융 문서 기준은 원격 추적본 `origin/rust-port`의 d32552d다. 승인·코드·검토·병합·출시는 별개다.

| 상태 | 결정 및 경계 | 근거 |
|---|---|---|
| 사용자 승인 완료 | Windows Steam PC 우선. 키보드·마우스와 넓은 세계의 교역 정보가 중심이다. 웹 공통 코드 재사용을 고려한다. | G/08_Windows_Direction 사용자 방향, 요청 §3 |
| 사용자 승인 완료 | Rust 네이티브 작업 스레드, Tauri 2, TypeScript/Vite, PixiJS 8/WebGL2, Svelte 5 확장, HTML/CSS 창구, 일괄 이진 전달과 선택 갱신. 제품 전환 구현은 미확인이다. | 요청 §3, D:/FES-frame-lab/STACK.ko.md |
| 사용자 승인 완료 | 기본 지도 A, 원격 목적지 선택 후 장부 B. 현재지 진입 후 현지 시설을 이용하고 나가면 이전 카메라로 돌아간다. 목적지 선택만으로 위치·주차가 바뀌지 않는다. | S/12-15-world-map-decision, 요청 §4, G/07_Merchant_UI_Concept |
| 사용자 승인 완료 | 밝은 중세 판타지 교역 분위기의 통일된 도트풍. 장날 B는 어두운 상단 바를 유지하고 밝은 목재·바다와 청록·붉은 차양을 쓴다. | S/12-14-pixel-ui-design §2·7 |
| 사용자 승인 완료 | 원격지는 마지막 방문 시세와 경과 주차만 보여준다. 원격 재고·수요·추정 이익은 숨긴다. 첫 거래 안내는 시나리오 1과 자유 모드 공용이며 심사 전용 동선은 두지 않는다. | S/12-14-pixel-ui-design §2 |
| 사용자 승인 완료 | 항구 시범판 조작 조건에 한정한다. 매입은 재고·자금·예약 공간, 판매는 화물·남은 수요를 확인한다. 둘러보기는 무료다. 고정 주차 연출은 시범판에 한정한다. | G/06_Design_Additions §6, .superpowers/sdd/2026-12-04-harbor-pilot/task-1-report.md |
| 사용자 승인 완료 | 은행 시안의 배치까지만 승인됐다. 상세 문서는 검토 대상이다. | S/12-13-finance-ui-design 머리말과 목업 |
| 설계 확정 | 실물 화폐와 경제주체별 역할, 통계 범위를 구분한다. 금융 용어는 DEC-142~144와 Plan 4를 대조한다. | G/03_Decisions, S/12-13-finance 계열 |
| 검토 중 | 긴 장부에 한해 TanStack Virtual 검토. 일반 시장 표에는 도입 결정이 없다. | 요청 §3, STACK.ko.md 플레이어 개선 순서 2 |
| 미승인 제안 | 도트 UI 작업 목록 전체, 영수증·시세 수첩 세부 배치와 이동 준비 상세 동작. | P/12-14-pixel-ui 상태, R/12-14-merchant-game-ux 제안 1~3 |

## 2. 계획별 구현과 의존 관계

별도 표시가 없으면 `.superpowers/sdd/2026-<날짜>-<이름>/progress.md`가 근거다. 과거 검증은 당시 버전에만 적용한다.

| 상태 | 근거와 화면에 미치는 영향 |
|---|---|
| 구현 완료 | 11-09-plan5-web-shell 1c64f89, 11-10-plan6-scenarios 작업 9, 11-09-plan7b-ui 작업 1~10과 당시 검증 816ad96, 11-10-plan7d-korean 1026997. 시작·언어·조작·접근성의 참고 기준이다. 7c 출시 작업 4943f64는 웹판 대상이다. |
| 구현 완료 | 11-11-hires-asset-loader db84d17, 11-22-tag-tiles 작업 3, web/src/map/hex_layout.ts. 공급 경로 151/231개. 모든 지형 경계의 시각 승인 여부는 확인 불가다(11-22-hex-joins 작업 4). |
| 구현 완료 | 11-19-forecast-output-market과 11-22-stock-decay는 당시 수렴 미해결과 감모율 0을 기록한다. 실제 감모 효과를 단정하지 않는다. Plan 2 근거는 12-09-wholesaler/plan3-baseline.ko.md다. |
| 구현 진행 중 | 12월 Plan 3은 f26bd28에 13단계까지 반영됐다. 14단계 보고서는 승인 전 측정이다. Plan 4 준비 작업은 별도이며 금융 UI 각 묶음은 A2·A6·B4·C4에 각각 의존한다. 경제 시스템 표 §4 참조. |
| 폐기 또는 후속 결정으로 대체 | WPF와 Godot 비교는 참고 기록으로 남긴다. PC 기술은 결정됐다. 지도 상시 패널과 길드의 밤 페이지 배경은 후속 지도·색상 결정과 충돌하는 범위에서만 대체됐다. |
| 확인 불가 | 제품판 Steam 오버레이·컨트롤러·DPI·저장 호환성, 원본 도트 여부와 상업 이용 권리. R/12-15-steam-client-evidence 및 인벤토리 참조. |

## 3. 실측으로 판단할 수 있는 범위

- 현재 웹은 `web/src/sim/bridge.ts` 뒤의 Worker/Wasm, TypeScript DOM, PixiJS와 Vite를 쓴다. `web/src/main.ts`가 여러 뷰를 갱신한다. 명령 의미·ID·번역·장면 데이터는 호환 범위에서 재사용한다. 네이티브 Rust 상태 소유권·저장 경로·비동기 완료·Svelte 상태는 별도 통합 검증이 필요하다. 이번 조사에서 공개 API는 바꾸지 않았다.
- `D:/FES-transfer-lab/REPORT.ko.md` §1~3. Tauri JSON 12건 중앙값은 일괄 4.275ms, 웹 순서 11.700ms, 순차 25.000ms다. 별도 상단 3,026개 합산은 JSON 4.325ms, 정수 배열 2.567ms다. 배열 생성 비용은 제외됐다. 독립 측정값을 더하지 않는다.
- `D:/FES-frame-lab/REPORT.ko.md` 본측정·한계. 육각 타일 8,132개, 거점 1,580개, 방향별 경로 3,150개, 표시 상단 최대 400개다. 경제 연산 비중은 Godot 96.8%, Tauri 98.0%다. 12회 모두 25→26주가 가장 느렸다(1.16~2.26초). Tauri 전체 중앙값/p95 774.00/1,401.70ms에는 GPU 읽기가 포함된다. CPU 부하가 달랐고 추가 측정에서는 순위가 바뀌었다.
- `D:/FES-frame-lab/STACK.ko.md`와 프레임 실측 절차. GTX 1070, 1280×720, 직접 WebGL2에서 초당 약 75회 콜백이다. 경로 400개와 첫 이벤트 16건은 실험용 표본이다. 플레이어 결과와 원기록은 보존해야 한다. PixiJS·Svelte·출시 그래픽·전체 UI·Steam은 실측 범위 밖이다.

## 4. 작업 폴더 현황

로컬 원격 추적본 기준이다. fetch·체크아웃·빌드·테스트·푸시를 하지 않았다. 변경 수는 미추적 폴더를 묶은 Git short status 행 수다. 0이어도 Git 제외 보고서는 존재할 수 있다. 병행 작업이 포함되며 루트에는 이미 스테이징된 변경이 있다.

`git rev-list --left-right --count HEAD...origin/rust-port` → 1 / 16 · `origin/rust-port` d32552d

| 작업 폴더 | HEAD | 브랜치 | 변경 행 |
|---|---|---|---:|
| `D:/Fantasy Economic Simulator` | 817874a | rust-port | 327 |
| `C:/Users/Administrator/orca/workspaces/Fantasy Economic Simulator/formula-checks` | 1921593 | Semel-0421/formula-checks | 1 |
| `C:/Users/Administrator/orca/workspaces/Fantasy Economic Simulator/plan3-impl` | f26bd28 | codex/plan3-impl | 28 |
| `C:/Users/Administrator/orca/workspaces/Fantasy Economic Simulator/plan3-step11` | b02a255 | claude/plan3-step11 | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715` | 10fae3e | claude/plan4a-prep | 21 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715/.superpowers/wt/4b` | dba3151 | claude/plan4b-pure | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715/.superpowers/wt/4c` | bdfa4ab | claude/plan4c-pure | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dazzling-mayer-0ca715/.superpowers/wt/4m` | ece3d23 | claude/plan4m-pure | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/dreamy-spence-344580` | 2d53566 | detached | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/formula-checks-f7-db44f0` | 6325b8b | claude/formula-checks-f7-db44f0 | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/nice-ellis-802ae9` | f56f32a | claude/nice-ellis-802ae9 | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/sleepy-fermi-5ad389` | f56f32a | claude/youthful-davinci-55fe5a | 0 |
| `D:/Fantasy Economic Simulator/.claude/worktrees/trusting-elgamal-48c4bc` | d973787 | claude/trusting-elgamal-48c4bc | 0 |
| `D:/fes-archive-v18` | b766883 | codex/archive-v18 | 1 |
| `D:/FES-work/health-aa11298` | aa11298 | detached | 4 |
| `D:/FES-work/step13-profile` | aa11298 | detached | 49 |
