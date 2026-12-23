# Godot 4와 Tauri 2의 Steam 연동 근거

2026-12-15 · [영문판](2026-12-15-steam-client-evidence.md) · [비교 보고서](2026-12-15-godot-vs-tauri.ko.md)

Windows판을 대상으로 Valve의 지원 범위, 프레임워크의 기능, 개발자 경험을 분리했다. 공개 자료에서 보증을 찾지 못한 기능은 실제 빌드로 확인해야 한다.

## 오버레이와 화면 출력

Valve는 Steam에서 실행한 대부분의 게임에 오버레이가 자동으로 연결된다고 설명한다. DirectX 7~12, OpenGL, Metal, Vulkan을 지원하며 소프트웨어 렌더링은 제외한다. 디버거에서 시작할 때는 OpenGL 또는 D3D 장치를 만들기 전에 `SteamAPI_Init`을 호출하는 지침도 있다. 브라우저는 프레임 출력을 멈추거나 화면 일부만 갱신할 수 있다. Valve가 예로 든 대안은 별도 네이티브 창에서 Chromium 출력을 텍스처로 받아 매 프레임 그리고 입력을 넘기는 구조다. 별도 개발 부담이 크다. [Valve 오버레이 문서와 FAQ](https://partner.steamgames.com/doc/features/overlay)

[Godot 렌더러](https://docs.godotengine.org/en/stable/tutorials/rendering/renderers.html)는 지원 목록의 그래픽 API로 직접 출력할 수 있다. [Tauri Windows판](https://v2.tauri.app/reference/webview-versions/)은 WebView2를 쓴다. Valve 문서는 브라우저 전반에 대한 주의를 담고 있으며 두 프레임워크의 개별 호환성을 보증하지 않는다. Godot의 출력 방식이 Valve 설명에 더 가깝다는 판단까지 가능하다.

[Tauri 이슈](https://github.com/tauri-apps/tauri/issues/6196)와 [WebView2 토론](https://github.com/MicrosoftEdge/WebView2Feedback/discussions/4019)은 같은 개발자의 과거 사례로 한 건으로 본다. 현재 Tauri 2에서 재현되는지는 알 수 없다. 이벤트가 있을 때만 그리는 앱은 [BOverlayNeedsPresent](https://partner.steamgames.com/doc/api/ISteamUtils#BOverlayNeedsPresent)로 화면 갱신 필요 여부를 알 수 있다. WebView2의 최종 출력을 앱에서 제어할 수 있는지도 별도로 확인해야 한다.

## Steam Input과 Steam Deck

[ISteamInput](https://partner.steamgames.com/doc/api/isteaminput)은 기기 입력을 행동과 행동 세트로 관리한다. 지도, 장부, 거래 확인마다 행동을 연결하고 키보드와 패드 사이를 전환해 봐야 한다. [Deck 권장 사항](https://partner.steamgames.com/doc/steamhardware/recommendations)은 패드 탐색과 오프라인 플레이, PC와 기기 사이의 저장 연속성을 다룬다. [호환성 심사](https://partner.steamgames.com/doc/steamhardware/compat)에서는 문자 입력을 포함한 조작과 1280×800에서 가장 작은 글자의 실제 높이 9픽셀 이상을 확인한다.

[GodotSteam 배포처](https://store.godotengine.org/asset/godotsteam/godotsteam-gdextension/)는 커뮤니티 확장과 내보내기 방법을 안내한다. [기존 저장소의 이전 공지](https://github.com/GodotSteam/GodotSteam)도 참고한다. [steamworks-rs](https://docs.rs/steamworks/latest/steamworks/)는 Tauri의 Rust 쪽에서 검토할 바인딩이다. 두 도구는 제삼자가 관리한다. SDK 함수를 호출할 수 있어도 오버레이 표시와 입력 처리는 직접 확인해야 한다.

## 저장, 오프라인, 배포

[Steam Cloud](https://partner.steamgames.com/doc/features/cloud)는 경로를 설정하는 Auto-Cloud와 API 연동을 제공한다. 저장 위치, 변경 감지, 충돌 처리 방식을 정한다. Valve는 새 계정의 첫 실행을 포함해 인터넷 없이 싱글플레이를 시험하도록 권한다. 로컬 플레이가 동기화 성공을 기다리지 않게 한다.

[Steamworks API 개요](https://partner.steamgames.com/doc/sdk/api)에 따르면 Steam 출시와 API 채택은 별개의 선택이다. Windows x64 SDK를 직접 연결할 때는 해당 라이브러리와 `steam_api64.dll` 배치를 확인한다. 래퍼를 써도 실제로 로드되는 DLL을 확인한다. [Tauri 설치 문서](https://tauri.app/distribute/windows-installer/)에 나온 WebView2 자동 업데이트판과 버전 고정판은 Steam DLL과 별개의 배포 결정이다.

클라이언트에서 한 곳이 Steam 재실행 검사, 초기화, 콜백과 종료를 맡도록 제안한다. 긴 턴 중에도 콜백을 처리하고 로컬 저장을 마친 후 종료한다. 실제 배포 파일로 Steam 실행과 직접 실행, 런타임 탐색, 오버레이, 패드, 저장 충돌과 오프라인 시작을 확인한다. 이번 자료에는 두 조합의 비교 실험이나 호환성 인증 결과가 없다.
