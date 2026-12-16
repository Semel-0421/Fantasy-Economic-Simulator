# Windows 시스템 UI 레퍼런스

2026-12-04 · 조사 범위는 플레이 중 공통 메뉴, 저장·불러오기, 설정·조작 안내, 알림·확인창이다.

## 공식 자료에서 확인한 사례

| 게임 | 확인한 화면과 동작 | FES에서 검토할 방향 |
| --- | --- | --- |
| 대항해시대 IV HD | 도시와 항해 중 모두 공통 `기능` 명령으로 저장·불러오기에 접근한다. [공식 매뉴얼](https://www.gamecity.ne.jp/manual/dk4HeN38/jp/2100.html) | 세계 지도와 길드·시장·항구 등 장소 화면에서 같은 메뉴를 열 수 있게 한다. |
| 신장의 야망 천상기 HD / 람세기 | 천상기의 중앙 기능 메뉴 뒤로 전략 지도가 보이며, 자동 저장은 맨 위 슬롯을 쓴다. 람세기의 매뉴얼은 슬롯 화면과 덮어쓰기 확인 절차를 보여준다. [천상기 메뉴](https://steamcdn-a.akamaihd.net/steam/apps/370730/manuals/steam-nobu6HD-jp-mnl.pdf#page=7) · [람세기 저장 화면](https://cdn.akamai.steamstatic.com/steam/apps/628120/manuals/Nobunaga9WPK.pdf#page=6) | 현재 장소가 뒤에 보이는 공통 메뉴를 열고, 자동 저장과 수동 슬롯의 용도를 명확히 표시한다. |
| Eastward | 고해상도 UI를 추가했고, 게임 내 설정에서 그래픽 모드를 바꿀 수 있다. [공식 업데이트와 비교 이미지](https://store.steampowered.com/news/posts/?appgroupname=Eastward&appids=977880&enddate=1658318745&feed=steam_community_announcements) | 배경과 프레임은 도트풍을 살리고, 본문·금액·단축키는 Windows 배율에서도 또렷하게 읽히게 한다. |
| Anno 117: Pax Romana | 공식 접근성 소개는 UI 크기, 키 재지정, 알림 표시 시간 조절을 안내한다. [Ubisoft 접근성 소개](https://news.ubisoft.com/en-us/article/2FfSSEUp1jtg9isC9NxowP/anno-117-pax-romana-accessibility-spotlight) | 설정에서 표시, 소리, 조작을 찾아가기 쉽게 묶고, 배율 변경이 장부의 숫자와 열에 미치는 영향을 확인한다. |
| Against the Storm | 계절 변경과 상인 도착처럼 플레이에 영향을 주는 이벤트별로 자동 일시정지를 설정할 수 있다. [개발사 업데이트](https://eremitegames.com/camps-update-1/) | 거래 완료는 화면에 짧게 표시하고 기록에서 다시 읽게 한다. 계약 만료처럼 지금 결정해야 하는 알림에는 관련 계약을 여는 동작을 붙인다. |
| Forza Horizon 4 | 저장되지 않은 변경이 있을 때 나가기와 복귀 선택을 보여주는 확인창이 있다. [Xbox 공식 화면](https://learn.microsoft.com/en-us/xbox/images/gaming-accessibility/forza-unsaved-changes.png) | 어떤 저장 슬롯이 덮어써지는지, 종료나 불러오기로 어떤 진행분을 잃는지 확인창 안에 보여준다. |

## 시안에서 검토할 흐름

1. 장소 장면에서 공통 `시스템 메뉴`를 연다. `계속하기`, `저장`, `불러오기`, `설정`, `시작 화면으로`가 보인다. `계속하기`로 돌아오면 메뉴를 열었던 장소와 패널이 복원된다.
2. 저장 화면의 슬롯에는 장소, 게임 내 주차, 실제 저장 시각을 보여준다. 기존 슬롯을 고르면 해당 저장의 정보와 `덮어쓰기`/`취소`를 함께 제시한다. 저장 슬롯과 시각 표시는 시안용 가정이다.
3. 길드·시장의 패널을 닫는 기존 `Esc` 흐름과 공통 메뉴를 여는 동작을 함께 검토한다. 우선 후보는 가장 위 패널부터 닫고, 장소 장면에 도달하면 다음 `Esc`로 시스템 메뉴를 여는 방식이다. 화면에 보이는 시스템 메뉴 버튼은 장소 내부에서도 사용할 수 있다.

공개 매뉴얼과 개발사 자료를 기준으로 조사했다. 각 게임을 실행하여 입력 순서와 Windows 배율별 가독성을 검증하는 작업은 시안 평가 범위에 남아 있다.
