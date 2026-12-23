# Fantasy Economic Simulator 픽셀 아트 UI/UX 조사

2026년 12월 14일 · Planner 검토용 · 공모전 브라우저 빌드

## 1. 요약

1. Guild Night의 목재와 양피지, 계단형 테두리, 픽셀 제목으로 상인 화면의 개성을 만든다. 가격·수량·설명은 읽기 쉬운 실제 텍스트로 유지한다. 한국어에는 이미 제목용 Galmuri11과 본문용 시스템 글꼴이 적용된다. [T1, A1]
2. 상황에 맞는 안내로 첫 매수–이동–매도 과정을 찾게 한다. 시나리오 안내, 주문 미리보기, 경로 패널, 영수증을 재사용한다. Chroma는 긴 튜토리얼 없이 목표와 피드백을 이해할 수 있기를 요구한다. Craft & Technical Polish 배점은 25%다. [C1, U1]
3. 시장을 비교표로 다룬다. 수량을 정렬하고 거래 방향, 통화, 관측 주차를 명시한다. 선택하는 곳에서 즉시 지출과 예상 순수익을 보여 주고, 누락되거나 오래된 데이터는 명시한다. [G1, G2, T3, A1]
4. iframe 안에서 상인 패널을 재배치한다. 넓거나 낮거나 좁은 화면에서도 주차·위치·자금·적재량·다음 행동에 접근할 수 있게 한다. 갤러리 프레임 크기와 권한은 **미검증**이다. [C1, T2, A1]
5. 원본 픽셀 요소에는 가능한 곳에서 정수 배율을 쓴다. 기존 4배 삽화는 선형 축소를 유지한다. 연속 지도 확대와 소수 기기 배율에서 완전한 픽셀 정렬은 **미검증**이다. [T2, T4]
6. 주간 피드백은 짧게, 영수증은 다시 찾을 수 있게 한다. 추정치, 실제 정산, 비교 가능한 이력의 표기를 구분한다. 작성 중인 주문을 수정하고 주요 알림에 연결된 장소나 장부를 열 수 있게 한다. [G2, G4, G5, A1, U1]

**관찰**은 코드·파일을 확인하거나 토큰 값으로 계산한 결과다. **제안**은 설계 목표다. **미검증**은 근거로 확인하지 못한 동작·데이터·결과다. 레퍼런스 게임은 공개 사례를 바탕으로 조사했으며 직접 플레이 테스트하지 않았다. 웹 앱, 호스트 iframe, 테스트는 실행하지 않았다.

## 2. 현재 UI 감사

경로는 이 체크아웃의 저장소 루트 기준이다. 설계 의도와 표본 PNG 크기는 실행 동작과 별도로 확인했다.

| 영역 | 관찰 및 시사점 |
| --- | --- |
| 방향 | `Docs/GDD/07_Merchant_UI_Concept.md:7–14,30–41`은 세계 지도·방문 가능한 지역 장면·거래 시트를 구분하고 주차·위치·자금·적재량의 상시 표시를 제안한다. `Docs/GDD/08_Windows_Direction.md:5–21`은 데스크톱 픽셀 아트를 유지하며 별도 WPF 프로토타입을 설명한다. `Docs/superpowers/plans/2026-11-09-plan7b-ui.md:36–41,93–97`에서 팔레트·간격·시나리오 안내를 정의한다. 웹 항구 파일럿은 `web/src/main.ts:418–419`에서 쿼리 옵션으로 열린다. 실제 공모전 진입점인지는 **미검증**이다. |
| 팔레트와 글꼴 | `web/src/ui/tokens.css:2–50`에 용도별 색, 4px 간격, 0/2px 모서리, 16px 본문과 120/200ms 지속 시간이 있다. `web/src/ui/styles.css:9–30,86–89`는 고정폭 숫자 기능과 수치 끝 정렬을 요청하고, 표 자체는 글자 0.9rem과 소수 rem 여백을 쓴다. `web/src/i18n/fonts.ts:4–21`, `web/src/i18n/font-profiles.ts:25`, `web/src/i18n/languages.ts:22`는 한국어 제목에 Galmuri11, 본문에 맑은 고딕/Apple SD Gothic Neo를 적용한다. 영어 기본값은 Pixelify Sans 제목과 Atkinson 계열 본문이다. `web/src/map/map.ts:44–53`의 지도 라벨은 외곽선 있는 14px 시스템 글꼴이다. 실제 숫자 폭과 가독성은 **미검증**이다. |
| 대비와 컨트롤 | 단색 토큰 대비는 짙은 목재/양피지 13.05:1, 짙은 잉크/금색 기본 버튼 4.12:1, 양피지/바다색 6.08:1이다. 금색 조합은 제안한 기본 텍스트 목표 4.5:1에 미달한다. 실제 렌더링 대비는 **미검증**이다. `web/src/ui/styles.css:18–30,60–65,118`은 호버, 포커스, 투명도 기반 비활성, 일부 모션 감소를 제공한다. 해당 규칙에는 별도 눌림 표현이 없다. `web/src/ui/market.ts:118–121,151–215`에 상태 역할과 확정/취소가 있다. |
| 아트와 샘플링 | `Docs/superpowers/plans/2026-11-11-hires-asset-loader.md:9–24`는 부드러운 4배 아트를 허용한다. `Docs/superpowers/plans/2026-11-11-ui-assets.md:20–33`이 에셋 분류를 확장하고 `Docs/superpowers/plans/2026-11-22-tag-tiles.md:27–52,155–163`은 지형과 특산품 표식을 구분한다. `web/public/assets`의 대표 PNG는 규격과 일치한다. 상품·시설 96→24 논리 px, 배지·등급 64→16, 문장·마을 128→32, 플레이어 64→16, 지형 112×128→28×32다. 프레임·곡물·평야의 보이는 RGBA 값은 각각 3종·1,465종·881종이다. 곡물에 반투명 픽셀이 있고 프레임 표본의 알파 경계는 뚜렷하다. 평야·해안·도로 오버레이 파일이 있어 이전 계획의 지형 누락 기록은 당시 상태다. `web/public/assets/README.md:36–45,201–207,236–258` 참조. `web/src/assets/loader.ts:18,35–55`, `web/src/ui/styles.css:120–125`의 선형 샘플링과 밉맵, 상품 CSS auto, 프레임 원본 16px 슬라이스와 4px 늘림 테두리는 4배 규격을 따른다. |
| 프레임과 지도 | `web/index.html:5`에서 뷰포트를 지정한다. `web/src/ui/phone.css:4–37`은 폭 900px 미만에서 고정 하단 시트, 표 내부 스크롤, 고정 첫 열을 둔다. `web/src/ui/shell.css:23–37`은 44px 지도 조작 영역과 데스크톱 지도 높이 하한 560px를 둔다. 낮은 프레임에서 확인이 필요하다. `web/src/map/map.ts:89–94,178–199,221–229,270–299,357–363`은 필요할 때 렌더링을 예약하고 해상도를 DPR 2로 제한하며, 화면 좌표계 라벨·연속 확대·크기 관찰을 사용한다. `web/src/map/labels.ts:17–41`은 라벨 겹침을 처리하고 `web/src/map/hex_draw.ts:244–256`은 지형 텍스처를 굽고 해상도를 선택한다. 실제 잘림, 떨림, 다시 그리기 비용, 임베드 입력은 **미검증**이다. |
| 경제 흐름 | `web/src/ui/market.ts:70–85,118–135,179–210`에 현지 상품/매수/매도/재고/보유 열과 예약 전 미리보기가 있다. 해당 표 생성부에는 기본 헤더가 있고 정렬 컨트롤은 없다. `web/src/ui/travel.ts:30–96`, `web/src/ui/hud.ts:103–130,175–181`은 이동과 주간 상태를 표시한다. `web/src/ui/reports.ts:50–72,85–106,167–227`에 재무제표, 현재 영수증, 공시 선택이 있다. 살펴본 시장 화면에는 여러 마을 비교나 주별 시계열이 없다. 다른 경로의 데이터와 취소 지원은 **미검증**이다. `web/src/main.ts:206–225,282–285`, `web/src/ui/guide.ts:5–14,26–67`은 시나리오 1의 건너뛸 수 있는 안내, 저장소 예외 처리, 포커스 처리를 연결한다. 실제 호스트에서의 소요 시간은 **미검증**이다. |

## 3. 레퍼런스 게임과 패턴

| 레퍼런스와 근거 | 가독성과 적용 방식 |
| --- | --- |
| **Songs of Syx** · 판타지 정착지 경제 게임. 교역 위키는 재고·수용량·생산/소비와 국고의 수입·지출 항목을 설명한다. 개발자 업데이트에서 교역 가격 툴팁과 미니맵 필터를 확인했다. 버전 71에서 교역 방식이 바뀌어 최신 화면과의 일치는 **미검증**이다. [G1] | 재고와 흐름을 묶고 가격을 상품 옆에 두며 설명은 포커스로 접근할 수 있는 상세에 둔다. 정착지 오버레이 필터에는 이름을 붙인다. |
| **OpenTTD** · 픽셀 아트 운송 경제 게임. 공식 0.4.7 사례에서 재무, 수입 그래프, 정렬 가능한 차량 목록, 여러 지도 모드를 볼 수 있다. 공식 설명은 창에 가려진 산업 상세 화면을 지적한다. 스타일 가이드와 매뉴얼은 창 접기·고정과 상태 표시줄 뉴스·이력을 설명한다. [G2] | 재무제표와 추세를 곁에 두고 활성 지도 모드를 표시한다. 상세를 고정 패널이나 한 시트에 담고 짧은 알림을 일지 이력에 연결한다. |
| **Dwarf Fortress** · 그래픽 기반 정착지·교역 시뮬레이션. 개발자 교역 미리보기에 검색과 접을 수 있는 그룹·용기 행이 나온다. 출발지 선택 화면 미리보기는 필터와 좁은 화면에서의 패널 폭 축소 및 장식 테두리 제거를 설명한다. 현재 출시판 동작은 **미검증**이다. [G3] | 집중된 상품 목록에서 검색하고 상세 분류는 요청 시 펼친다. 데이터 공간이 부족하면 장식이 차지하는 영역부터 줄인다. |
| **Clanfolk** · 픽셀 아트 정착지 경영 게임. 퍼블리셔 위키는 자원 즐겨찾기와 수량, 타일 호버 상세, 온도나 성장 등의 오버레이를 설명한다. [G4] | 자금과 적재량처럼 중요한 수치를 고정한다. 타일 상세는 호버, 키보드, 터치로 열 수 있게 하고 오버레이에 보이는 이름을 붙인다. |
| **Factorio** · 스프라이트 기반 경영 게임의 상호작용 사례. 생산 통계에 생산/소비 구분, 기간 조절, 필터가 있다. 개발자 사례는 행성·유형별 알림과 발생 위치 이동을 보여 준다. [G5] | 기간·단위·흐름 방향을 추세와 함께 표시한다. 주요 알림을 묶고 행 선택으로 각 위치를 살펴볼 수 있게 한다. |

레퍼런스의 가독성은 문서로 확인한 패턴을 이 게임에 적용한 해석이다. 게임 간 과업 소요 시간, 접근성, 한국어 가독성은 **미검증**이다.

## 4. 채택할 규칙

| 규칙 | 이유와 근거 |
| --- | --- |
| **그리드와 배율** | 4 CSS px 간격과 2px 선을 유지한다. 기능성 픽셀 아트는 정수 그리드로 그리고 가능한 곳에서 시작점을 맞춰 1×/2×/3×로 표시한다. 정수 CSS 픽셀도 기기에서 소수점 픽셀로 변환될 수 있다. 비정수 확대에서 CSS `pixelated`는 정수 배율을 거친 뒤 다시 샘플링할 수 있다. 원본 픽셀 비트맵에 한정하고 4배 DOM 에셋은 `auto`를 쓴다. 게임 표면을 통째로 확대·축소하는 대신 뷰포트에 맞춰 재배치한다. [T2] |
| **글꼴과 숫자** | Galmuri11의 문서상 기준은 12px다. DPR 1과 확대 100%에서 24/36 CSS px 제목을 검토한다. 12px는 선택적 장식에만 쓰고 필수 본문·표·컨트롤은 기존 가독성 중심 시스템 글꼴로 16 CSS px 이상을 제안한다. WCAG는 확대와 대비를 요구하며 16px는 프로젝트 목표다. 행간 약 1.5, 한국어 어절 줄바꿈과 긴 문자열의 안전한 줄바꿈을 적용하고 복잡한 음절, 긴 라벨, 숫자, 마이너스, 통화를 확인한다. 숫자 헤더와 수치를 정렬하고 지원되는 글꼴의 고정폭 숫자를 쓴다. 통화·단위·정밀도는 일관되게 유지한다. 심사 기기의 Galmuri 힌팅과 가독성은 **미검증**이다. [T1, T3, A1, U1] |
| **팔레트와 상태** | 기존 토큰에서 8–12개 용도별 색으로 시작한다. 목재·양피지를 바탕으로, 금색을 주요 행동에, 바다색·적갈색을 서로 다른 상태에 쓴다. 청색·황토색도 강조색 후보다. “재고 없음”, `↑ +3`, `−2`처럼 문자·부호·형태를 함께 쓴다. 회색조와 적색·녹색·청색 계열 색각 이상 시뮬레이션으로 확인한다. 일반 텍스트 4.5:1 이상, 기준을 충족하는 큰 텍스트 3:1 이상, 적용 대상인 필수 UI 그래픽은 인접 색과 3:1 이상을 목표로 한다. 호버 테두리, 눌림 안쪽 테두리, 선택 지속 표시, 별도 포커스 외곽선을 둔다. 비활성 컨트롤은 톤을 낮추고 사유를 보이게 둔다. 최종 색각 구분은 **미검증**이다. [A1, U1] |
| **프레임과 아이콘** | 기존 9분할 프레임을 대화상자나 대표 시트에 재사용한다. 원본 슬라이스 16px과 표시 모서리 4px를 유지한다. 단색 가장자리는 늘리고 무늬는 이음새 확인 후 반복한다. 데이터 안쪽은 단순하게 둔다. 상태 아이콘 16px, 상품·시설 24px, 마을·문장 32px를 공간에 맞춰 쓴다. 아이콘 컨트롤에 이름을 주고 공간이 허용하면 보이는 라벨도 둔다. GDD에 따라 주요 터치 영역은 44px로 둔다. WCAG 2.2 AA는 예외를 포함해 일반적으로 24×24 CSS px를 요구한다. 호버 설명은 포커스나 탭으로도 연다. [T3, A1, U1] |
| **모션과 피드백** | 선택, 주문 예약, 완료에 120–200ms의 짧은 테두리나 채움 변화를 한 번 쓴다. 결과 텍스트와 영수증을 유지한다. 모션 감소 모드에서 움직임과 반복을 정적 처리 표시로 바꾼다. 중요한 변화는 포커스를 가져가지 않고 알린다. 답이 필요한 결정에 모달을 쓰고 Escape, 내부 포커스 유지, 닫힌 후 복귀를 제공한다. [A1, U1] |
| **iframe과 PixiJS** | 자식 뷰포트의 폭과 높이로 넓은 분할, 낮은 분할, 좁은 시트를 택한다. 추후 1280×800, 900×500, 899×500, 768×450, 390×640과 지도 외 컨트롤의 320 CSS px 리플로우를 확인한다. 실제 데이터 표에는 필요할 때 내부 스크롤을 둔다. 브라우저 확대, 텍스트 200%, DPR 1/1.25/1.5/2, 키보드, 터치를 실제 교차 출처 호스트에서 확인한다. 렌더러 해상도는 내부 버퍼 크기, 텍스처 원본 필터는 스프라이트 샘플링을 제어한다. 원본 픽셀 에셋에 한해 최근접 샘플링을 적용한다. 4배 지도 삽화는 선형 필터와 밉맵을 유지하고 월드 히트 테스트를 유지한 채 멈춘 화면 좌표 마커의 스냅을 검토한다. 필요 시 렌더링, 지형 굽기, 라벨 표시 제한을 유지한다. 추후 프로파일링에서 필요성이 드러날 때 아틀라스나 배칭을 검토한다. 실제 뷰포트 제약, 렌더링 품질과 성능은 **미검증**이다. [T2, T4, A1] |

## 5. 우선순위별 권고

효과와 작업량은 계획용 추정이며, 파일은 예상 변경 위치다.

| 순위 | 변경과 관련 파일 | 플레이어가 보는 변화 | 위험과 추후 확인 |
| --- | --- | --- | --- |
| **1 · 효과 매우 큼 / 작업 중간** | 기존 안내와 HUD를 첫 교역로에 연결한다. `web/src/main.ts`, `web/src/ui/{guide,hud,travel,week_end}.ts`, `web/src/i18n/{en,ko}.ts`를 사용한다. [C1, U1] | 명확한 목표, 매수할 수 있는 상품, 도착 예정 주차, 매도 영수증을 본다. 선택형 힌트가 다음 행동을 가리킨다. | **미검증:** 재고가 있고 이동할 수 있으며 10분 안에 실제로 매도할 수 있는 시드. 새 영어·한국어 iframe 세션에서 건너뛰기와 저장소 차단을 포함해 확인한다. |
| **2 · 효과 매우 큼 / 작업 중간** | `web/src/ui/{shell,phone,styles}.css`, `web/src/ui/{phone,tabs,hud}.ts`, 기존 DOM 지도 컨트롤에서 iframe 배치와 표 영역을 재배치한다. [T2, A1] | 낮은 프레임에서도 시장, 확정/취소, 날짜, 다음 주를 쓸 수 있다. 좁은 화면에서 한 시트가 스크롤되고 시세 비교 중 첫 열이 남는다. 지도 없이도 경로 목록을 쓸 수 있다. | 고정 시트가 포커스를 가리거나 스크롤을 막을 수 있다. 실제 호스트에서 899/900px 경계, 낮은 창, 키보드, 터치, 크기 변경을 확인한다. 공식 iframe 크기와 권한은 **미검증**이다. |
| **3 · 효과 큼 / 작업 중간** | 수량을 반영한 현지·목적지 비교와 거래 수정 흐름을 `web/src/ui/{market,travel,reports,finance}.ts`, `web/src/main.ts`, `web/src/i18n/{en,ko}.ts`에 제안한다. 엔진 미리보기와 영수증을 재사용한다. [G1–G3, A1, U1] | 표를 검색·정렬하고 통화·관측 주차·이동비를 보며 매수가와 예상 매도가를 비교한다. 자금·적재량·도착 예정 주차를 확인하고 확정 전 수량을 고치거나 취소한다. 결과는 영수증에 남는다. | 다른 통화를 차감하려면 명시적으로 사용할 수 있는 환율이 필요하다. 재고·수요·시세 경과 주차·추정치·현금 정산을 구분한다. 값이 없으면 미확인으로 표시하고 차익을 생략한다. 원격 시세 범위, 이동비 제공, 예약 주문 취소는 **미검증**이다. 예약 뒤 취소는 엔진이 지원할 때만 노출한다. |
| **4 · 효과 큼 / 작업 작음** | `web/src/ui/{tokens,styles,shell,phone,presentation}.css`, `web/src/i18n/fonts.ts`, `web/src/ui/dialog.ts`에서 가독성 있는 글꼴과 상태 규칙을 정한다. [T1, T3, A1] | 선명한 픽셀 제목, 읽기 쉬운 숫자, 구분 가능한 포커스와 눌림, 대비가 좋은 주요 행동, 보이는 비활성 사유를 확인한다. | 큰 글자가 좁은 도구 모음이나 라벨을 줄바꿈시킬 수 있다. 확대 상태 한영 화면과 실제 배경에 대한 대비를 확인한다. 토큰 계산은 관찰 결과이며 실제 접근성은 **미검증**이다. |
| **5 · 효과 중상 / 작업 중간** | `web/src/assets/{manifest.json,loader.ts}`, `web/src/ui/styles.css`, `web/src/map/{map,camera,hex_draw}.ts`, `web/public/assets`의 대표 PNG에 대해 종류별 원본 픽셀·4배 아트 샘플링을 명시한다. [T2–T4] | 계단형 프레임과 기능성 표식은 선명하고, 상품·지형은 삽화의 디테일을 유지한다. 확대 중 화면 좌표 라벨이 안정적으로 유지된다. | 일괄 최근접 샘플링은 노이즈를, 움직이는 지오메트리 반올림은 떨림을 만들 수 있다. 에셋을 교체하기 전에 여러 DPR과 확대 배율로 비교한다. 렌더러별 결과와 성능은 **미검증**이다. |
| **6 · 효과 중간 / 작업 중상** | 선택 상품이나 장부에 주간 증감과 열람 가능한 이력, 중요 알림에 일지 링크를 둔다. `web/src/ui/{reports,market,chronicle,hud}.ts`, `web/src/main.ts`를 쓰고 우선순위 변경 시 `web/src/map/labels.ts`를 검토한다. [G2, G4, G5, A1] | 최신 주와 이전 비교 가능 주, 부호 있는 변화량, 날짜와 통화가 있는 짧은 이력을 본다. 알림에서 영향을 받은 장소를 찾는다. | 비교 가능한 이력은 **미검증**이다. 관측 누락은 빈 구간으로 표시하고 현금과 발생액, 주간과 분기를 구분한다. 작은 그래프는 텍스트로도 제공한다. 시계열이 부족하면 증감부터 시작한다. |

**첫 10분 제안.** 0–2분에 영어 플레이 화면에서 주차·자금·위치·적재량·목표를 확인한다. 2–4분에 상품을 골라 수량·합계·통화를 보고 한 번 취소한 뒤 의도한 주문을 확정한다. 4–7분에 목적지를 비교하고 관측 주차와 도착 예정 주차를 확인한 뒤 도착까지 진행한다. 7–10분에 매도를 미리 보고 정산한 뒤 영수증을 찾아 예상 차익과 실제 현금을 구분한다. 심사자는 이후 도움 없이 계속하거나 계약·은행 패널 중 하나를 살펴볼 수 있다. 소요 시간과 성립 여부는 **미검증**이다. [C1, U1]

## 6. 사용자 결정이 필요한 선택

1. **공모전 시작점** — 영어 시나리오 1을 추천할 것인가, 기회와 경로가 검증된 짧은 전용 시나리오를 만들 것인가?
2. **픽셀 아트 적용 범위** — 픽셀 프레임과 기존 4배 지도·상품 삽화를 유지할 것인가, 첫 교역로의 에셋을 원본 픽셀 아트로 교체할 것인가?
3. **시장 정보 범위** — 알려진 목적지의 마지막 관측 시세와 관측 시점만 공개할 것인가, 재고·수요와 이동비를 반영한 예상 차익까지 보여 줄 것인가?

## 7. 출처

본문 출처 번호는 아래 URL을 가리킨다. 저장소 경로와 줄 번호는 2절에 적었다. 브라우저·호스트·플레이 결과는 미검증이다.

- [C1] [Chroma Awards Season 2 terms](https://chromaawards.com/terms) · [Puzzle & Strategy category](https://chromaawards.com/prizes/game-puzzle-strategy)
- [G1] [Songs of Syx project trading wiki](https://songsofsyx.com/wiki/index.php/Trading) · [Developer announcement archive](https://store.steampowered.com/oldnews/?appgroupname=Songs+of+Syx&appids=1162750&enddate=1793516400&feed=steam_community_announcements) · [Version 71 trade changes](https://store.steampowered.com/news/app/1162750/view/529882384083977658)
- [G2] [OpenTTD official screenshot and caption](https://www.openttd.org/screenshots/0.4.7-many_windows) · [GUI style guide](https://wiki.openttd.org/en/Development/GUI%20Style%20Guide) · [News manual](https://wiki.openttd.org/en/Archive/Manual/News%20messages)
- [G3] [Dwarf Fortress developer trade preview archive](https://store.steampowered.com/news/posts/?appids=975370&enddate=1632413751&feed=steam_community_announcements) · [Embark UI development post](https://store.steampowered.com/news/app/975370/view/4639224265623959693)
- [G4] [Clanfolk publisher page](https://hoodedhorse.com/games/clanfolk) · [Publisher-hosted main screen guide](https://wiki.hoodedhorse.com/Clanfolk/Main_Game_Screen)
- [G5] [Factorio production statistics wiki](https://wiki.factorio.com/Production_statistics) · [Wube alert and remote-view development post](https://www.factorio.com/blog/post/fff-400)
- [T1] [Galmuri author repository and size table](https://github.com/quiple/galmuri#summary-of-supported-ranges) · [Author's Korean font page](https://quiple.dev/font/galmuri) · [W3C Korean layout requirements](https://www.w3.org/TR/klreq/)
- [T2] [W3C CSS Images sampling specification](https://www.w3.org/TR/css-images/#the-image-rendering) · [MDN image rendering](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/image-rendering) · [MDN viewport concepts](https://developer.mozilla.org/en-US/docs/Web/CSS/Guides/CSSOM_view/Viewport_concepts) · [MDN WebGL device-pixel guidance](https://developer.mozilla.org/en-US/docs/Web/API/WebGL_API/WebGL_best_practices#devicepixelratio_and_high-dpi_rendering)
- [T3] [MDN nine-slice borders](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/border-image-slice) · [MDN tabular numerals](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/font-variant-numeric)
- [T4] [PixiJS 8.10.2 TextureSource API](https://pixijs.download/v8.10.2/docs/rendering.TextureSource.html) · [PixiJS 8 performance guidance](https://pixijs.com/8.x/guides/concepts/performance-tips)
- [A1] [WCAG 2.2 and contrast formula](https://www.w3.org/TR/WCAG22/) · [WAI table tutorial](https://www.w3.org/WAI/tutorials/tables/) · [WAI modal dialog pattern](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) · [WAI status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) · [MDN reduced motion](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@media/prefers-reduced-motion)
- [U1] [Game Accessibility Guidelines, basic](https://gameaccessibilityguidelines.com/basic/) · [Nielsen Norman Group usability heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/)
