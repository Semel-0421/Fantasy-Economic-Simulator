# V44 네이티브 화면 독립 검증

[English](README.md) · [명령 39종 대응표](commands.csv)

Rust와 Tauri가 화면 리소스를 내장한다. 구형 웹 실행기와 시뮬레이션 엔진은 연결하지 않는다. 다섯 메뉴는 잠겨 있고 Tab → Enter → Esc로 연결 안내와 초점 복귀를 확인할 수 있다. 이 빌드는 거래·저장·복원을 지원하지 않는다.

## 독립 작업 폴더 만들기

Windows용 Rust MSVC와 rustfmt·Clippy, WebView2, Edge, Node 22 이상, npm을 준비한다. 원본 체크아웃의 그림과 아이콘은 Git LFS 실물 파일이어야 한다. 아래 예시는 저장소 루트에서 시작한다. 대상은 존재하지 않는 새 폴더여야 한다.

```powershell
Set-Location Tools/v44/native
node export.cjs D:/FES-work/V44-clean
Set-Location D:/FES-work/V44-clean/native
npm ci --no-audit --no-fund
npm run verify
.\target\debug\fes-v44-shell.exe
```

내보내기는 현재 화면 소스와 그림, 글꼴, 한국어 이름과 번역, 네이티브 코드와 검사 도구만 복사한다. 생성한 폴더는 검증용이다. 수정할 때는 브랜치의 원본을 사용한다. 원본 native 폴더에서 바로 npm ci와 npm run verify를 실행해도 된다. 캐시가 없는 첫 설치에는 패키지 다운로드가 필요하다. 실행 파일은 별도 서버나 Node 없이 열린다.

- node isolation.cjs는 프로젝트 내부 도구 경로, 외부 참조와 현재 대상의 Cargo 의존성을 검사한다. 잠금 파일의 다른 플랫폼용 전이 의존성은 활성 의존성과 구분한다.
- npm run build는 공유 화면과 전용 연결부, 로컬 번역 원본으로 dist를 만든다. locale의 초기 자료는 7465df8의 일곱 파일을 보존한 사본이다. 영어 이름은 누락된 번역의 대체값이다.
- npm test는 연결 차단·중복 입력·응답 유실·저장 경계와 오프라인 1280×720 및 1280×800 입력을 확인한다. 화면 테스트는 Edge를 사용하며 V44_CHROMIUM으로 다른 실행 파일을 지정할 수 있다.
- npm run verify는 위 검사와 서식, Clippy, 잠금 빌드, 실제 WebView2 실행을 포함한다. 기본 target 폴더를 사용한다. smoke.cjs는 전용 테스트 프로필과 일시적인 로컬 디버깅 포트를 사용한다. 타이틀 캡처는 title-native.png에 저장된다.

## 인계 범위

commands.csv의 화면 위치는 872c16b, Rust는 432a4a8, 검토는 3e34c90 기준이다. 기존 성공 4건, 기록 6건, 조건부 6건, 거절 3건, 미검증 20건이다. 네이티브에서는 모두 미검증이다. 화면의 24개 추가 양식과 명령 수를 혼동하지 않는다.

다음 단계에서 연결할 커밋, 지원 명령과 조회, 요청 식별자, 상태 버전, 실제 체결 기록, 슬롯 호환성을 먼저 확정한다. 현재 adapter.js는 연결을 제공하지 않는다. 시험 도구가 사용하는 응답과 슬롯 이름은 잠정 규약이다. 임의 잔액을 만들거나 응답이 유실된 주문을 자동 재전송하지 않는다. 설치 패키지와 배포 권리 검토는 별도다.
