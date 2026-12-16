# 상인 게임의 화면과 거래 경험 자료집

2026-12-14 · [Fantasy Economic Simulator](2026-12-14-merchant-game-ux.ko.md) · [English](2026-12-14-merchant-game-ux-sources.md)

게임 40종을 한 번씩 세었다. G01–10은 교역과 운송, G11–20은 경영과 정보 탐색, G21–32는 상점과 일상·진행 경험, G33–40은 역할 선택과 거래 제도를 비교한다. 유사성은 과업 기준이다. 출처에서 설명한 기능과 연구자가 제안하는 적용을 열로 구분했다. 게임을 직접 조작하거나 현행 버전의 기능을 보증하지 않는다.

## 게임별 근거와 적용 범위

| 번호 | 원문 | 문서·화면에 나온 내용 | FES 설계에 적용할 점 |
|---|---|---|---|
| G01 | [Merchant of the Skies](https://store.steampowered.com/app/1040070/) | 설정한 교역로로 자동 운송·판매 | 다음 거래 때 직전 선택을 알아보기 쉽게 유지 |
| G02 | [Patrician IV](https://store.steampowered.com/app/57620/) | 건설과 고용이 수요에 영향 | 변동 원인은 확인된 사건만 인용 |
| G03 | [Port Royale 3](https://store.steampowered.com/app/205610/) | 수요와 공급에 따른 변동 가격 | 과거 가격과 체결가에 서로 다른 이름 사용 |
| G04 | [Port Royale 4](https://store.steampowered.com/app/1024650/) | 해도에서 위험 구간을 고려해 항로 계획 | 경로 옆에 확인 가능한 이동 조건 배치 |
| G05 | [Vagrus — The Riven Realms](https://store.steampowered.com/app/909660/) | 여행에 보급·사기·활력이 필요 | 출발 전에 기간과 현재 짐을 함께 확인 |
| G06 | [Sailing Era](https://store.steampowered.com/app/2161440/) | 항구 성장으로 거래 품목 확대 | 항구명과 보고 있는 상품의 연결 유지 |
| G07 | [Avorion](https://store.steampowered.com/app/445220/) | 장착 시스템으로 여러 구역의 교역 정보 탐지 | 정보의 출처를 명시하고 FES 관측 범위 유지 |
| G08 | [X4: Foundations](https://store.steampowered.com/app/392160/) | 경제 변화에 따라 교역로 변화 | 다시 방문할 때 기록 날짜 노출 |
| G09 | [OpenTTD](https://wiki.openttd.org/en/Manual/Orders#full-load) | 정차지별 전체·일부 화물 적재 대기 조건 | 명령의 실행 조건을 동사 옆에 표시 |
| G10 | [Transport Fever 2](https://www.transportfever2.com/wiki/gamemanual/linesvehicles.html) | 정차지별 화물 종류와 적재율 제한 | 보유량과 주문 수량을 다른 열로 표시 |
| G11 | [Anno 1800](https://www.anno-union.com/updates/game-update-6-december-10-2019/) | 통계 탭이 생산·재고·인구·재정을 구분 | 한 번에 한 질문을 풀고 기간 표시 유지 |
| G12 | [Victoria 3](https://store.steampowered.com/news/posts/?enddate=1642093862&feed=steam_community_announcements) | 개발 일지 29의 중첩 툴팁과 고정 방식 | 탭이나 키로도 열 수 있는 단계별 상세 |
| G13 | [Offworld Trading Company](https://forums.offworldgame.com/473685/otc-beta-8-with-new-and-improved-buyout-mode-is-now-available) | 베타 8 건물 설명에 미사용 자원 표시 | 막힌 이유를 해당 행동 옆에서 설명 |
| G14 | [Against the Storm](https://eremitegames.com/quality-of-life-update-1-7/) | 작업자별 생산 속도·확률을 건물 통계에서 조회 | 요약에서 근거가 있는 상세로 연결 |
| G15 | [Factorio](https://www.factorio.com/blog/post/fff-337) | 통계 항목 강조와 전력 막대의 수치 병기 | 강조를 지워도 수량이 읽혀야 함 |
| G16 | [Cities: Skylines II](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/traffic-ai) | 교통 전체 흐름에서 구간별 상세로 이동 | 지도 선택과 경로 목록의 대상 일치 |
| G17 | [Manor Lords](https://wiki.hoodedhorse.com/Manor_Lords/Field) | 건설 중 작물별 비옥도 표시 | 지금 고르는 대상과 관련된 표식만 강조 |
| G18 | [Workers & Resources: Soviet Republic](https://wiki.hoodedhorse.com/Workers_Resources_Soviet_Republic/General) | 자원 항목에 포인터를 올리면 미니맵에 위치 표시 | 목록에서 지도 이동을 명시적 버튼으로 제공 |
| G19 | [Stellaris](https://www.paradoxinteractive.com/games/stellaris/news/galactic-paragons-available-now) | 3.8에서 알림별 표시·정지 설정 | 읽기용 사건은 진행을 막지 않게 함 |
| G20 | [OpenRCT2](https://docs.openrct2.io/en/latest/playing/main_interface/) | 방문객 목록과 하단 소식 영역 구분 | 주간 소식과 상세 기록에 다른 역할 부여 |
| G21 | [Moonlighter](https://store.steampowered.com/app/606150/) | S05·S06의 상품 가격표와 선택 상세 | 가격은 상품 옆, 근거는 선택 후 제공 |
| G22 | [Recettear](https://store.steampowered.com/app/70400/) | 조달 방법과 판매가를 정해 대출 상환 | 목표를 보여 주되 조달은 자유롭게 |
| G23 | [Touhou Mystia’s Izakaya](https://store.steampowered.com/app/1584090/) | 처음 만난 희귀 손님의 선호를 수첩에 기록 | 방문으로 얻은 지식이 쌓이는 즐거움 |
| G24 | [Potionomics](https://store.steampowered.com/app/1874490/) | S07의 재료 목록과 하단 상세 영역 | 개별 등급은 선택과 함께 확인 |
| G25 | [Winkeltje](https://store.steampowered.com/app/949290/) | 판타지 가게 장식과 매입·판매 병행 | 차양은 상점 정체성에만 활용 |
| G26 | [PlateUp!](https://store.steampowered.com/app/1599600/) | 영업 종료 후 재배치와 개선 | 주말을 다음 결정을 준비하는 순간으로 사용 |
| G27 | [Townscaper](https://store.steampowered.com/app/1291340/) | 배치한 블록이 주변과 어울리는 건물로 변화 | 선택에 대한 짧고 즉각적인 시각 반응 |
| G28 | [Ratopia](https://store.steampowered.com/app/2244130/) | 시민마다 재산과 특성이 다름 | 숫자의 주체를 명시 |
| G29 | [Stardew Valley](https://store.steampowered.com/app/413150/) | 마을 회관 복구와 기업 합류 중 선택 | 자유 모드 안내를 선택 사항으로 유지 |
| G30 | [ISLANDERS](https://store.steampowered.com/app/1046030/) | 주변 배치로 점수를 얻고 다음 건물 해금 | 결과와 새로 가능한 행동을 인접 배치 |
| G31 | [Travellers Rest](https://store.steampowered.com/app/1139980/) | 가구와 장식으로 선술집 평판 개선 | 장식은 장소에서, 수치는 일정한 바탕에 |
| G32 | [Yes, Your Grace](https://store.steampowered.com/app/1115690/) | 매 턴 청원과 한정된 자원 사이에서 선택 | 기한이 있는 의뢰의 수량과 날짜를 함께 표시 |
| G33 | [Horizon’s Gate](https://store.steampowered.com/app/1224290/) | 탐험과 교역 등 진로 선택 | 추천 경로를 강제하지 않음 |
| G34 | [Rise of Industry](https://store.steampowered.com/app/671440/) | 생산·운송과 도시 간 거래가 연결 | 출발지와 판매지를 구분 |
| G35 | [Mount & Blade II: Bannerlord](https://store.steampowered.com/app/261550/) | 중세 샌드박스에서 거래·제작·영지 관리 병행 | 다른 활동 뒤 비교 문맥 복원 |
| G36 | [EVE Online](https://support.eveonline.com/hc/en-us/articles/203218932-Buy-and-Sell-Orders) | 주문 매칭과 잔량 등록을 구분 | FES는 실제 체결량만 표시하고 잔량 처리는 증거가 있을 때만 설명 |
| G37 | [Black Desert · 검은사막](https://www.kr.playblackdesert.com/ko-KR/Adventure/History?_groupMasterNo=290) | 과거 업데이트의 매물 없는 상품 구매 예약 | 예약과 취득을 명확히 구분 |
| G38 | [Battle Brothers](https://battlebrothersgame.com/dev-blog-54-progress-update-village-screens-and-worldmap-terrain/) | 개발 일지 54의 마을 배경과 선택 가능한 건물 | 장면과 행동 목록에서 동일한 장소명 사용 |
| G39 | [Uncharted Waters Origin · 대항해시대 오리진](https://uwo.floor.line.games/kr/bbs/guide/guide_kr/1/detail/1768290872519007107) | 시세 범위 기반 판매 추천과 이전 행사 판매 순위 | FES에는 과거 관측의 범위와 시점만 적용 |
| G40 | [Dread Delusion](https://store.steampowered.com/app/1574240/) | 한 마을에서 거래·의뢰·휴식 가능 | 활동 전환 중 현재 위치 고정 |

같은 게임의 보충 자료도 확인했다. [OpenTTD의 화물 분포](https://wiki.openttd.org/en/Manual/Passenger%20and%20cargo%20distribution)는 물량과 용량에 따라 경로를 표시하며 [Transport Fever 2의 노선 통계](https://wiki.transportfever2.com/gamemanual/statisticsdatalayers.html)는 적재량과 연간 수지를 함께 제공한다. 수송량과 성과를 구분하는 참고 사례다.

## 공식 화면 12장 · 게임 7종

번호는 직접 본 Steam 축소 이미지로 연결된다. 주소가 바뀌면 게임명 링크로 공식 갤러리를 연다. 장면과 구도를 보는 용도이며, 작은 글자의 가독성이나 입력 동작은 판단하지 않았다. 링크만 보존했다.

| 화면 | 공식 갤러리 | 직접 본 요소 | 적용 가설 |
|---|---|---|---|
| [S01](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1040070/ss_2576be3cb481aba0f6b86c9bd09ac1db952af911.600x338.jpg?t=1708453499) | [Merchant of the Skies](https://store.steampowered.com/app/1040070/) | 도시 위 표식과 오른쪽 위 목표가 떨어져 있다 | 현재 목표를 지명과 겹치지 않게 둔다 |
| [S02](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1040070/ss_e0dfcd8ff9a8e9a71dc6b9314789238aea424552.600x338.jpg?t=1708453499) | [Merchant of the Skies](https://store.steampowered.com/app/1040070/) | 배와 상인 사이 주문 칸, 별도 세율·금액 | 누가 무엇을 주는지 표시한다. 작은 팝업 여러 개는 피한다 |
| [S03](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2161440/ss_037a7c860fa8791824217f82749a90cce4f250b6.600x338.jpg?t=1727606618) | [Sailing Era](https://store.steampowered.com/app/2161440/) | 왼쪽 선단, 오른쪽 거래소, 가운데 선택 상품과 합계·확정 | 양쪽을 비교하고 마지막 행동은 하나로 모은다 |
| [S04](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/606150/ss_c0221de85444acca32ce4441b11a78105d8a9928.600x338.jpg?t=1796732654) | [Moonlighter](https://store.steampowered.com/app/606150/) | 녹색 차양이 넓은 옅은 길과 구분된다 | 멀리서도 파악할 시장 표식 한 개 |
| [S05](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/606150/ss_6264f9e73fe2db8a427c5bc3d250123eaef79456.600x338.jpg?t=1796732654) | [Moonlighter](https://store.steampowered.com/app/606150/) | 밝은 가격표가 상품 바로 위에 붙는다 | 가격과 상품의 시각적 거리를 줄인다 |
| [S06](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/606150/ss_99f46056bb1d647adf3ea8f044bf016a8a3da428.600x338.jpg?t=1796732654) | [Moonlighter](https://store.steampowered.com/app/606150/) | 선택 모서리와 재료별 필요량·보유량, 체크와 X가 보인다 | 수량과 기호를 같이 남긴다 |
| [S07](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1874490/ss_961ad531b6f58e0aece88bbd998a4ff7e9870ab6.600x338.jpg?t=1750960791) | [Potionomics](https://store.steampowered.com/app/1874490/) | 시장 그림 옆에 가격과 수량, 하단에 선택 상품 확대 | 가로가 좁으면 상세를 아래로 보낸다 |
| [S08](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/909660/ss_5dddb4a8ff0d2a70dfcd70f2a2e433529b615982.600x338.jpg?t=1795528857) | [Vagrus](https://store.steampowered.com/app/909660/) | 왼쪽 도시 그림, 오른쪽 구역 목록, 위쪽 자원 띠 | 장소 그림을 접어도 방문처 이름을 유지한다 |
| [S09](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1584090/ss_17951bdeec7bd57a66c75a537ee8fab1988c1800.600x338.jpg?t=1788596587) | [Touhou Mystia’s Izakaya](https://store.steampowered.com/app/1584090/) | 차양과 등불이 상단을 감싸고 중앙 작업대가 밝다 | 등불과 천은 패널 위쪽에 한정한다 |
| [S10](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1584090/ss_d02091aa97e667c89192be809022185b0263bab6.600x338.jpg?t=1788596587) | [Touhou Mystia’s Izakaya](https://store.steampowered.com/app/1584090/) | 같은 색상의 반복 좌석과 테이블, 강한 색은 인물에 집중 | 행 배경을 통일해 선택을 살린다 |
| [S11](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1024650/ss_ae911bcd80ba151129125497c65ee1928e5e0890.600x338.jpg?t=1770282220) | [Port Royale 4](https://store.steampowered.com/app/1024650/) | 해안 끝의 밝은 등대가 낮은 건물에서 솟는다 | 항구는 작은 실루엣으로 식별한다 |
| [S12](https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2161440/ss_132872473538071f794314b2b7c68e84b52bc577.600x338.jpg?t=1727606618) | [Sailing Era](https://store.steampowered.com/app/2161440/) | 조선소 왼쪽 메뉴의 선택띠와 모서리 표식 | 배경 명도와 별도로 선택 표시를 남긴다 |

## 플레이어 토론 8건 · 게임 5종

게시일은 원글 기준이다. 사례를 찾기 위한 목적 표집으로, 게시자의 문제와 답글의 해석을 함께 보존했다. 댓글은 시스템의 검증 자료로 쓰지 않는다. Elite Dangerous는 토론에만 포함되며 G 표의 40종과 따로 센다.

| 원문 | 게임 | 게시일 | 경험과 반례·제약 |
|---|---|---|---|
| [P01](https://steamcommunity.com/app/359320/discussions/0/3942399078931399326/) | Elite Dangerous | 2023-11-06 | 가격 비교 뒤 도착가 불일치. Legacy 이용자이며 과거 정보라는 답은 댓글 해석 |
| [P02](https://steamcommunity.com/app/261550/discussions/0/4290314417256986160/) | Bannerlord | 2024-03-22 | 즉시 이동해도 모피 가격이 달랐다고 보고. 다른 이용자는 최신 정보로 문제가 없었다고 답함 |
| [P03](https://steamcommunity.com/app/261550/discussions/0/2149847049319804212/) | Bannerlord | 2020-03-30 | 시세 확인법을 찾지 못함. 댓글은 판매 중 툴팁 안내. 출시 초기 경험 |
| [P04](https://steamcommunity.com/app/392160/discussions/0/3276939184062131864/) | X4 | 2022-04-02 | 판매와 같은 액수의 음수를 손실로 의심. 댓글은 계좌 간 이전으로 해석 |
| [P05](https://steamcommunity.com/app/392160/discussions/0/3883851089742089856/?ctp=1) | X4 | 2023-10-24 | 판매액을 이익으로 읽기 어려워 두 기록을 대조. 자동 수익이라는 답도 규모는 설명하지 못함 |
| [P06](https://steamcommunity.com/app/916440/discussions/0/3976176932761477467/) | Anno 1800 | 2023-11-18 | 반복 운송 방법 질문. 댓글에서 미니맵 옆 경로 아이콘 안내 |
| [P07](https://steamcommunity.com/app/916440/discussions/0/596288191849576756/) | Anno 1800 | 2025-10-10 | 위험 항로를 매번 수정. 댓글에서 작은 조절점 드래그 안내 |
| [P08](https://steamcommunity.com/app/529340/discussions/0/4356744224516057089/) | Victoria 3 | 2024-04-08 | 점검 부담을 호소. 경보만 보는 이용자와 매주 확인하는 이용자가 공존 |
