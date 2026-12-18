# 배포와 검증

WebAssembly 빌드와 GitHub Pages 배포는 중단했습니다. 마지막 Pages 배포본은 그대로 둡니다. 목표는 Tauri 셸을 쓰는 네이티브 Rust 클라이언트이고, V44 데스크톱 셸은 아직 엔진에 연결되지 않았습니다.

## 워크플로

- `.github/workflows/engine.yml`은 네이티브 엔진 검사를 실행합니다.
- `.github/workflows/web.yml`과 `.github/workflows/release.yml`에는 아직 wasm 빌드 단계가 남아 있습니다. wasm 크레이트가 삭제되었으므로, 엔진 없이 도는 웹 검사(`npm run lint`, `npm run typecheck`, `npm test`)만 남기도록 고치기 전까지 이 작업들은 실패합니다. 그 수정은 아직 병합되지 않은 `codex/remove-wasm` 브랜치에 있습니다.
- 태그를 만들어도 웹 ZIP이나 itch.io 빌드를 올리지 않습니다.

## 푸시 전 점검

[공유 규칙 4절](agent-rules.ko.md#4-점검-내용-구현자가-돌리고-antigravity가-검토)을 따릅니다. 턴 시간은 사용자가 요청할 때만 측정합니다(규칙 16).
