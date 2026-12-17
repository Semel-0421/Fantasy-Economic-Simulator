# V44 데스크톱 준비판 · 0~2단계

[English](README.md) · [명령과 화면 대응표](commands.csv)

Steam용 Rust + Tauri 화면 준비판이다. 과거 V44를 실행하는 Play-V44.cmd와 별개다. 현재는 엔진이 연결되지 않아 다섯 메뉴가 잠겨 있다. Tab으로 연결 안내에 이동하고 Enter로 열고 Esc로 닫는다. 아직 새 게임, 주문, 턴 진행, 저장 및 복원을 지원하지 않는다.

## 실행과 확인

Windows에서 WebView2, Rust MSVC 빌드 도구, Node 22 이상, Git LFS가 필요하다. 저장소 루트에서 아래 순서로 실행한다. web 폴더에서는 프론트엔드 도구와 한국어 자료만 사용한다.

```powershell
git lfs pull --include="Tools/v44/art/**,Tools/v44/assets/**,Tools/v44/native/icons/**"
npm ci --prefix web
Set-Location Tools/v44/native
node build.cjs
cargo build --locked
.\target\debug\fes-v44-shell.exe
```

화면을 바꾸면 node build.cjs와 cargo build --locked를 다시 실행한다. 실행 파일은 리소스를 내장한다. 배포용 설치 패키지와 에셋 권리 검토는 별도다.

- node adapter.test.cjs는 미연결 차단, 연속 입력, 응답 유실, 슬롯 경계와 잘못된 응답을 확인한다. 테스트 입력은 앱에 포함되지 않는다.
- node test.cjs는 오프라인 1280×720과 1280×800 화면을 확인한다. 설치한 Chromium 경로를 V44_CHROMIUM으로 지정할 수 있다.
- node smoke.cjs는 빌드된 앱 전용 임시 프로필로 WebView2를 확인한다. 실행 파일 경로를 첫 인수로 넘길 수 있다. 테스트 중에만 로컬 디버깅 포트를 사용한다.

## 다음 연결 작업

commands.csv의 화면 줄 번호는 872c16b, Rust는 432a4a8, 백엔드 검토는 3e34c90 기준이다. 성공은 과거 시험의 직접 단언, 기록은 보고서 또는 진행 기록, 조건부는 실행 여부가 달라지는 시험이다. 거절과 미검증을 구분한다. 39개 명령 중 24개가 추가 양식이다. 네이티브에서 성공한 거래는 아직 없다.

데스크톱은 native/adapter.js를 사용한다. 상위 폴더 adapter.js는 과거 실행 경로 전용이다. 현재 연결부는 비어 있고 Rust 명령을 등록하지 않는다. 다음 단계에서 확정된 엔진에 맞게 세션, 요청 번호, 상태 버전, 영수증 확인과 슬롯 복구를 구현한다. 연결 가능 여부는 명시적 지원 응답으로 결정한다. 주소나 Tauri 전역 객체만으로 활성화하지 않는다. 응답 형식과 슬롯 이름은 화면 내부의 임시 규약이다. UI가 주문 결과나 잔액을 만들어 내지 않는다.
