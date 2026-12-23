# NARU 화보의 공개 범위와 Steam 유입 측정

## Steam에서 어디까지 허용되는가

### Takeaway
성인 남성을 독자로 정해도 작품의 주제와 실제 묘사가 등급에 중요하다. 성인 전용 분류 회피와 모든 연령 확인 절차 회피는 서로 다른 목표다. [Steam 설문](https://partner.steamgames.com/doc/gettingstarted/contentsurvey) [Steam 성숙 콘텐츠 분류](https://partner.steamgames.com/doc/api/ISteamUGC?language=english#EUGCContentDescriptorID)

### Cited Findings
- 설문은 General Content(지역별 등급 산출), Mature Content(이용자 설정에 따른 노출), 생성 AI로 구성된다. Valve가 상점과 빌드를 대조하며 접근 불가능한 성인 자료도 빌드에 올렸다면 신고해야 한다. [Content Survey](https://partner.steamgames.com/doc/gettingstarted/contentsurvey)
- 공개 UGC 문서의 다섯 명칭은 General Mature Content, Frequent Violence or Gore, Some Nudity or Sexual Content(부차적), Frequent Nudity or Sexual Content(주된 소재), Adult Only Sexual Content(노골적 성적 표현)다. **UGC에서는 후자 둘 다 18세 이상 확인 대상**이다. 이 문서는 창작마당 기준이며 상품 설문의 전체 판정표로 쓰기 어렵다. [Valve 분류 원문](https://partner.steamgames.com/doc/api/ISteamUGC?language=english#EUGCContentDescriptorID)
- 상품 설문에서 Adult Only Sexual Content를 표시하면 상점 공개 준비 심사 전에 빌드와 상점 모두 제출해야 하며 지연될 수 있다. 성인물의 표시·연령 제한 누락, 실존 인물의 나체·성적 이미지, 권리 미확보 자료, 아동 착취물, 판매 지역 법률 위반, 일부 결제망 기준 위반 콘텐츠는 금지된다. [심사](https://partner.steamgames.com/doc/store/review_process) [입점 규칙](https://partner.steamgames.com/doc/gettingstarted/onboarding)
- 독일에서 유효 등급 없는 게임은 2024년 11월 15일부터 숨겨진다. 설문 제출로 등급 산출 절차를 밟을 수 있다. [독일 안내](https://partner.steamgames.com/doc/gettingstarted/contentsurvey/germany)
- 상점 캡슐 등 공용 그래픽에서는 성인 이미지를 제외한다. 본편 스크린샷은 실제 플레이 5장 이상으로 구성하며 콘셉트 아트는 제외한다. 전체 연령 적합 표시는 자산 문서가 최소 4장, 성숙 소재 게임 심사 안내가 최소 5장을 권한다. 성숙한 예고편에도 전체 연령 표시를 하지 않는다. [자산 규격](https://partner.steamgames.com/doc/store/assets/standard) [심사](https://partner.steamgames.com/doc/store/review_process)
- 게임 밖에서 감상하는 아트북을 DLC로 제공할 수 있다. [DLC](https://partner.steamgames.com/doc/store/application/dlc)
- AI 도움으로 만든 이용자 소비용 동봉 그림은 Pre-Generated에 사용 방식을 설명한다. 실행 중 생성은 별도 안전장치 설명이 필요하고 실시간 생성 Adult Only Sexual Content는 허용하지 않는다. [AI 설문 및 FAQ](https://partner.steamgames.com/doc/gettingstarted/contentsurvey)

### Inferences
- 권고안은 성인임이 설정과 외형에서 명확한 NPC만 선별하고 화보 전체를 직업·항구·축제·복식 중심으로 편집하는 것이다. 성적 흥분을 목적으로 한 구도, 특정 신체 부위 집중, 행위 암시와 반복 노출은 제외한다. 화보를 별도 DLC로 만들면 화보 자체의 주제가 평가상 중요할 수 있다. 본편에는 실제 포함분만 넣고 전 연령 적합 플레이 화면 5장을 우선 준비한다.
- 외부 홍보 전용 시안과 동봉 파일을 구분하고 AI 작업 내역과 권리를 기록한다. 별도 판매라면 Steamworks 지원에 샘플과 전달 방식, 본편 연동 여부를 제시해 사전 확인한다.

### Gaps
- 독립 PDF 상품의 입점 가능 여부, DLC의 본편 등급 영향, 실제 비공개 설문 전체 문항, 한국 등 개별 지역의 최종 등급과 판매 가능 여부는 미확인이다. 공개 자료로 의상 면적이나 장수에 따른 합격선을 확정할 수 없다.

## X와 YouTube에서 무엇을 보여줄까

### Takeaway
공개용 개발일지는 제작 과정과 게임 속 쓰임을 보여주고 성적 호기심을 앞세운 썸네일과 문구는 피한다. [X 광고](https://help.x.com/en/business-and-advertising/adult-or-sexual-products-and-services) [YouTube 썸네일](https://support.google.com/youtube/answer/9229980?hl=en)

### Cited Findings
- X 일반 게시에서 성적 흥분 목적의 성인 나체·성적 행동에는 AI·애니메이션도 포함된다. 해당 콘텐츠는 경고가 필요하고 미성년자 노출이 제한되며 프로필 사진·배너에는 금지된다. 예술적 그림이나 해변 사진 등은 예외 사례로 든다. 가리거나 픽셀 처리한 성행위 암시도 경고 대상이다. [X 성인 콘텐츠](https://help.x.com/en/rules-and-policies/adult-content)
- X는 일반 게시 허용과 추천을 분리한다. 성적으로 도발적인 활동·나체 등은 수익화 제한 대상이며 유료 광고는 성적 암시 문구·자세와 선정적 게임 홍보도 금지한다. [추천](https://help.x.com/en/rules-and-policies/recommendations) [수익화](https://help.x.com/en/rules-and-policies/content-monetization-standards) [광고](https://help.x.com/en/business-and-advertising/adult-or-sexual-products-and-services)
- YouTube는 옷을 입어도 성적 만족 목적의 특정 신체 부위 묘사를 금지한다. 예술·교육 맥락은 개별 판단한다. 도발적 자세는 연령 제한 대상이 될 수 있고 제한 시 비로그인·18세 미만은 시청 불가다. [성적 콘텐츠](https://support.google.com/youtube/answer/2802002?hl=en) [연령 제한](https://support.google.com/youtube/answer/2802167?hl=en)
- 썸네일은 포즈·의상·시선 집중 지점도 심사한다. Shorts를 포함해 제목·썸네일·주제가 지나치게 성적이면 컴퓨터 그래픽도 광고에 부적합하다. 사실적으로 보이는 의미 있는 AI 변경은 공개가 필요하고 비현실적 그림은 일반적으로 제외된다. [썸네일](https://support.google.com/youtube/answer/9229980?hl=en) [광고 적합성](https://support.google.com/youtube/answer/6162278?hl=en) [AI 공개](https://support.google.com/youtube/answer/14328491?hl=en)
- Shorts 설명·댓글의 URL은 클릭할 수 없다. 관련 동영상과 채널 프로필 링크를 활용할 수 있고 긴 영상 설명 외부 링크에는 고급 기능이 필요하다. 음란물 등 위반 대상으로 안내하는 URL은 자막·우회 표기도 금지된다. [링크 위치](https://support.google.com/youtube/answer/13748639?hl=en) [외부 링크 정책](https://support.google.com/youtube/answer/9054257?hl=en)

### Inferences
- 같은 NPC를 X에서는 표정·팔레트 비교와 본편 링크로, Shorts에서는 작업 과정과 결과로 소개한다. 관련 영상으로 연결한 긴 개발일지에 게임 장면과 일반 공개 가능한 본편 링크를 둔다. 화면의 작은 편집기 미리보기와 자동 추출 프레임까지 점검한다.

### Gaps
- 경고에 따른 노출 감소율, 추천 여부, 수익화와 광고 승인 여부는 보장할 수 없다.

## 누구에게 도달했는지 어떻게 측정할까

### Takeaway
언어는 번역 실험에 활용하고 국가별 수요는 FES 자체 찜 보고서로 확인한다. [Steam 설문](https://store.steampowered.com/hwsurvey/) [지역별 찜](https://partner.steamgames.com/doc/marketing/wishlist)

### Cited Findings
- 2026년 11월 Steam 하드웨어·소프트웨어 조사 언어 비중은 영어 39.50%, 중국어 간체 21.90%, 러시아어 10.22%, 스페인어(스페인) 4.68%, 포르투갈어(브라질) 4.34%, 일본어 2.27%다. 국가별 트래픽 지도는 최근 7일의 전송량 지표다. [언어 조사](https://store.steampowered.com/hwsurvey/) [트래픽](https://store.steampowered.com/stats/content/)
- Steamworks의 앱별 Regional sales report에서 국가·지역별 찜을 본다. [Wishlists](https://partner.steamgames.com/doc/marketing/wishlist)
- UTM은 전체 방문, 봇·크롤러를 거른 Trusted Visits, 로그인 및 이상 방문 제외 조건의 Tracked Visits를 구분한다. 클릭 후 72시간 안의 찜·구매·활성화를 집계하고 방문 4일 후 전환이 확정된다. 소량 조합은 상세 표에 표시되지 않을 수 있다. [UTM Analytics](https://partner.steamgames.com/doc/marketing/utm_analytics)

### Inferences
- 동일 NPC와 언어에서 제작 과정과 게임 활용을 교차 비교한다. 본편 URL에 예컨대 `?utm_source=x&utm_medium=organic&utm_campaign=naru01&utm_content=process_en`을 붙이고 YouTube 긴 영상은 source를 youtube로 바꾼다. 링크 검사 후 4일 이상 지나 찜 수와 찜/Tracked Visits, Trusted Visits를 함께 본다. Shorts에서 긴 영상으로 이동했다면 마지막 Steam 링크의 실적이다.

### Gaps
- 언어·트래픽만으로 국가별 이용자 수, 성인 남성 구매력, 장르 선호를 추정할 수 없다. 실제 계정 자료와 캠페인 결과는 확인하지 않았다. 지역 보고서와 UTM 집계를 같은 개인의 행동으로 결합할 근거도 없다.
