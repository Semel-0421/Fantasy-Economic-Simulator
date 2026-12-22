# M2 · V44 클라우드 인수인계

codex/v44-m2-cloud는 M2 480d61a4를 기준으로 한 미검증 통합 브랜치다. 사용자 요청에 따라 빌드와 테스트보다 먼저 공유한다. 본선 병합과 설치는 하지 않았다.

## 작업 위치

저장소 루트에서 아래 순서로 준비한다. 실제 대상은 Tools/v44/native이며 web은 별도 클라이언트다. 상위 engine과 data의 상대 경로를 유지한다.

```sh
git lfs pull --include="Tools/v44/**"
cd Tools/v44/native
npm ci --no-audit --no-fund
npm run build
cargo build --release --locked
```

Node 22 이상, Rust 2024 에디션 지원 도구와 Tauri 2 환경이 필요하다. Linux는 WebKitGTK 4.1과 GTK 개발 패키지가 필요하다. LFS 원본을 받을 수 없으면 누락을 기록한다. Windows 배포본과 WebView2는 별도 Windows 환경에서 확인한다.

## 빌드 이후

Edge가 없으면 V44_CHROMIUM에 Chromium 실행 파일 경로를 지정한다. npm test와 cargo test --locked를 진행한다. Windows에서는 디버그 빌드 후 smoke.cjs 및 trip-live.cjs를 격리 프로필에서만 실행한다. 릴리스는 FES_V44_TEST_DIR를 무시한다. [상세 실행 절차](CLOUD.md)를 참조한다.

## 확인할 동작

- 민간은행의 공시 금리, 주문 취소, 미리보기, 정산, 잔액과 장부를 대조한다. 은행주 가격과 신주인수권 조건도 확인한다.
- 자유 지도 두 종류와 시나리오에서 지형 생성, 정착지 검색, 세 가지 경로 비교, 경유지 도착 후 재계산과 경로 변경을 확인한다. 지갑별 실제 결제는 구간마다 확정한다.
- 구판 저장과 이동 중 저장의 복사본을 사용한다. 경로 정보는 선택 사항이며 시나리오 명령으로 재생하지 않는다. 3장 초기 재고 보정과 대규모 자유 지도의 해상 연결도 포함했다.
- 광업권 구매 명령의 상회 화면 연결은 이번 작업본에서 확인되지 않았다. 후속 항목으로 구분한다.
