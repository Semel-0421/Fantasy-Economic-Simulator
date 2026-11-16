# Plan 7E: 고해상도 에셋 규격 (4배 파일, 부드러운 축소) — 구현 계획

> **에이전트용:** 역할과 규칙은 `AGENTS.md`, `Docs/superpowers/agent-rules.md`. Claude는 계획과 검토, Codex가 구현(커밋 하나, `git commit -- <경로>`), Copilot이 푸시 전 검사, 푸시는 사용자 승인. 영어 원본: `2026-11-11-hires-asset-loader.md`.

**이유 (2026-11-11):** 사용자가 정통 픽셀 아트 대신 로컬 이미지 모델로 만든 "픽셀풍" 그림을 고르셨습니다(에셋 세션, `Docs/superpowers/plans/2026-11-11-ui-assets.md`). 이런 그림은 4배 크기로 받아서 줄여 보여 줍니다. Pixi 8.10.2에서 24px로 그려 본 결과, 최근접(nearest) 축소는 계단이 지고, 선형(linear)에 밉맵을 더한 방식이 가장 깔끔했습니다. 에셋 세션은 이 작업이 들어가기 전까지 PNG를 넣지 않으므로 `check:assets`는 계속 통과합니다.

**목표:** 로더, 지도, UI가 부드러운 가장자리의 4배 RGBA 파일을 받아, 기존 논리 크기로 매끄럽게 그립니다. 기기 픽셀 비율(DPR) 1과 2 모두에서 확인합니다. 에셋이 없는 동안은 아무것도 바뀌지 않습니다(지금 화면은 모두 코드로 그린 대체 그림).

## 규격 (요청대로 채택)
| 에셋 | 파일 크기 | 표시 크기 |
| --- | --- | --- |
| `goods/*.png` | 96x96 | 24x24 |
| `map/towns/*.png`, `map/caravans/*.png` | 128x128 | 32x32 |
| `map/markers/player.png` | 64x64 | 16x16 |
| `ui/frame.png` | 128x128, 9분할 테두리 16px, 가운데 투명 | 테두리는 화면에서 4px |
| `map/terrain/*.png`(도로 오버레이 포함) | 112x128 꼭짓점이 위인 육각형, 바깥 투명 | 28x32 |

모두 RGBA, 부드러운 가장자리 허용, 색 수 제한 없음, 파일당 200KB 미만. 오디오는 그대로입니다.

## Task 1 (Codex, gpt-6.1-sol, medium)
1. `web/src/assets/manifest.json`(과 타입): 이미지 항목마다 `size`(파일)와 `display`(논리) 표기, 예: `"size": "96x96", "display": "24x24"`. `web/public/assets/README.md`, `Docs/assets/art-list.md`(+ `.ko.md`) 표의 크기 열만 같은 숫자로 맞춤(그 문서의 나머지는 에셋 세션 담당, 더 고칠 것이 있으면 Planner를 통해 조율).
2. `web/src/assets/loader.ts`: 이미지를 `scaleMode: 'linear'`, `autoGenerateMipmaps: true`, 밉맵 필터 linear로 불러오고, 강제 `'nearest'` 제거. 텍스처를 쓰는 곳은 모두 파일 크기가 아니라 매니페스트의 `display` 크기로 그림(`sprite.width/height`): 마을·대상 스프라이트, 플레이어 표식, 지도 텍스처에 굽는 지형 스프라이트(`hex_draw.ts`; 굽기는 이미 최대 2배로 하므로 4배 파일이면 세부가 충분).
3. 상품 아이콘(DOM): 24x24 CSS px로 양피지 칩(`#E4D4AE` 토큰) 위에 표시, 어두운 틀 색 위에는 두지 않음; 이 이미지는 `image-rendering: auto`.
4. `ui/frame.png`: CSS `border-image`를 `slice: 16`, `border-width: 4px`로(원본 16px 테두리를 화면에 4px로), `image-rendering: auto`.
5. `web/scripts/check-assets.mjs` + `scripts/lib/png.mjs`: 매니페스트의 새 파일 크기로 검사; 이 PNG들은 반투명 가장자리 픽셀(부드러운 가장자리) 허용, RGBA·크기 상한·지형의 육각형 바깥 투명 검사는 유지. 스크립트의 통과·실패 예제도 갱신.
6. 테스트: 로더가 linear + 밉맵 사용; 스프라이트가 `display` 크기; check-assets가 96x96 부드러운 가장자리 예제는 통과시키고 잘못된 크기는 거부; 4배 예제 에셋을 만든 프로덕션 테스트가 DPR 1과 2에서 오류 없이, 스프라이트를 논리 크기로 그림(두 경우 스크린샷을 `web/test-results/hires/`에).
7. `web/`에서 게이트: lint, typecheck, test, build, smoke, test:ui. 에셋이 없을 때 영어와 모든 언어 화면 변화 없음. **커밋.**

## 검토 초점
- 파일 크기로 그려진 스프라이트(4배로 큼), 또는 밉맵 없는 선형 축소로 흐려짐.
- 틀 테두리 두께 오류(화면에서 4px이 아니라 16px).
- 에셋 검사가 너무 느슨함(잘못된 크기 통과) 또는 정상적인 부드러운 가장자리 파일을 거부.
- 에셋이 없는데 화면이 바뀜.
