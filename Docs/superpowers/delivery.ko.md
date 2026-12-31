# 배포와 검증

WebAssembly 빌드와 GitHub Pages 배포는 중단했습니다. 마지막 Pages 배포본은 그대로 둡니다. 목표는 Tauri 셸을 쓰는 네이티브 Rust 클라이언트이고, V44 데스크톱 셸은 아직 엔진에 연결되지 않았습니다.

## 워크플로

- `.github/workflows/engine.yml`은 풀 리퀘스트, `rust-port` 푸시, 수동 실행(`gh workflow run engine.yml --ref <브랜치>`)에서 네이티브 엔진 검사를 실행합니다. 작업 브랜치 푸시로는 아무것도 시작되지 않습니다.
- `.github/workflows/web.yml`(`rust-port` 푸시, 수동 실행)과 `.github/workflows/release.yml`(`v*` 태그)은 `web/`에서 엔진이 필요 없는 검사만 실행합니다: `npm ci`, `npm run lint`, `npm run typecheck`, `npm test`. 브라우저 테스트, 동작 확인, 배포용 웹 빌드는 중단했으므로 통과해도 브라우저에서 플레이할 수 있다는 뜻은 아닙니다.
- 태그를 만들어도 웹 ZIP이나 itch.io 빌드를 올리지 않습니다.

## 병합 전 점검

[공유 규칙 4절](agent-rules.ko.md#4-점검-내용-구현자가-돌리고-antigravity가-검토)을 따릅니다. 턴 시간은 사용자가 요청할 때만 측정합니다(규칙 16).
