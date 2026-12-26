// English for every screen. Korean stays the source text; this only rewrites what is drawn.
// '#' stands for a number '{}' for any text without a ' · ' joint and
// '{*}' for any text at all; both are translated in turn.
;(function(){
  try{ window.english=JSON.parse(localStorage.getItem('v44-plan4-options')||'{}').language==='en' }catch{}
  if(!window.english)return
  document.documentElement.lang='en'
  const table={
    // Title and settings
    '세상을 살 수 있는데':'Why Save the World','굳이 구해야 할까?':'When You Can Buy It?','불러오는 중…':'Loading…','저장하는 중…':'Saving…','한 주가 지나갑니다…':'A week passes…','시나리오 세계를 준비하고 있습니다. 몇 분이 걸릴 수 있습니다…':'Preparing the scenario. This can take a few minutes…','판타지 경제 샌드박스':'A Fantasy Economic Sandbox',
    '자유 모드':'Free Mode','새 게임':'New game','이어하기':'Continue','수동 저장':'Manual save','대형 자유 모드':'Large World','5대륙 · 새 게임':'5 continents',
    '대형 이어하기':'Continue Large','별도 수동 저장':'Own save','시나리오':'Scenarios','세 가지 여정':'Three journeys',
    '환경 설정':'Settings','화면':'Display','소리':'Sound','조작':'Controls','저장 기록 확인 중…':'Checking saves…',
    '상단 길잡이':'Guide','일부 저장 칸을 확인할 수 없습니다.':'Some save slots could not be checked.',
    '저장 기록이 있습니다.':'Saved game found.','저장 기록이 없습니다.':'No saved games.','배경 음악':'Music','효과음':'Sound effects',
    '화면 전환 효과':'Screen transitions','인물 외형':'Character look','인간':'Human','엘프':'Elf','퍼리':'Furry','화면 크기':'Window size',
    '선택하세요':'Choose','전체 화면':'Full screen','언어':'Language','한국어':'Korean',
    'Tab 이동':'Tab move','Enter 선택':'Enter select','Esc 복귀':'Esc back',
    'F1 상담':'F1 Advice','F2 자료실':'F2 Library','F3 길잡이':'F3 Guide','F10 설정':'F10 Settings',
    '화면 크기를 적용했습니다.':'Window size applied.','화면 크기를 적용하지 못했습니다.':'The window size could not be applied.',
    '다음에 게임을 켤 때 적용됩니다.':'Applies the next time you start the game.',
    '닫기':'Close','취소':'Cancel','이전':'Prev','다음':'Next','돌아가기':'Back',
    // Bars
    '목표':'Goals','출발지':'From','#주차':'Week #','세계 #주차':'World week #','현금 # 코인':'Cash #','새로고침':'Refresh','업무·금융':'Services',
    '상회':'Company','진행 계약':'Contract','납품 의뢰':'Requests','한 주 진행':'Next week','저장':'Save','이동 중':'On the road',
    '현재지 들어가기':'Enter town','축소':'Zoom out','확대':'Zoom in','현 위치':'Here','월드맵':'World map','마을·도시':'Town',
    '거래 장부':'Ledger','자료실':'Library','상담':'Advice','설정':'Settings','처음으로':'Title',
    '업무·금융에서 국제은행 환전':'Change money: Services','항구 선박 매매':'Ships: ports','교역로 약도 · 목적지 선택으로 항로 확인':'Pick a destination',
    '경로를 유지합니다.':'Route kept.','경로 안내를 종료했습니다.':'Route guidance ended.',
    // Market and receipts
    '매도':'Sell','매입':'Buy','시장 시세':'Market prices','코인':'coins','보유품':'your goods','상품':'Goods','시장가':'Price','재고':'Stock','보유량':'Held','품절':'Sold out',
    '하급':'Low','중급':'Medium','상급':'High','최상급':'Finest','상품 이름 검색':'Search goods','상품 · 납품처 검색':'Search goods or towns','시설 · 위치 검색':'Search businesses or towns','재고 있는 상품만':'In stock only','정렬 기준':'Sort by','#건':'# items','조건에 맞는 항목이 없습니다.':'Nothing matches.','수레에 보유한 상품이 없습니다.':'There are no goods in your cart.',
    '매도 주문':'Sell order','매입 주문':'Buy order','현금 부족분은 예금으로 결제':'Pay any shortfall from my deposit','거래 조건 확인 중…':'Checking the market…',
    '수량':'Quantity','미리보기':'Preview','거래할 상품이 없습니다.':'Nothing to trade.','최근 주문':'Latest order',
    '매입 한도 #개':'You can buy up to #','매도 가능 #개':'You can sell #','현지 매입 수요':'Local buyers','#코인 × #개':'# units at # coins','없음':'none',
    '수레가 가득 찼습니다.':'Your cart is full.','보유금이 부족합니다.':'You do not have enough cash.','거래 면허가 필요합니다.':'You need a trade licence.',
    '시장 재고가 없습니다.':'The market has no stock.','수레에 이 상품이 없습니다.':'This is not in your cart.',
    '이번 주 매입품은 거래 장부에서 매입을 취소하세요.':'Bought this week: cancel the purchase in the ledger instead.',
    '현재 현지 매입 수요가 없습니다.':'Nobody here is buying this now.','현재 거래할 수 없습니다.':'You cannot trade this now.',
    '실제 매도 단가는 미리보기에서 확인하세요.':'Preview the order to see the actual price.','시세를 확인하지 못했습니다.':'Prices could not be checked.',
    '매도 미리보기':'Sell preview','매입 미리보기':'Buy preview','주문 수량':'Ordered','예상 체결 수량':'Expected','체결 수량':'Traded','단가':'Unit price','#개 × #':'# at #',
    '수수료·세금':'Fees and tax','받을 금액':'You receive','지불액':'You pay','# 코인':'# coins','거래 전 잔액':'Cash before','거래 후 잔액':'Cash after','거래 전 보유량':'Held before','거래 후 보유량':'Held after',
    '현금 부족분은 예금에서 지불합니다.':'Your deposit covers any shortfall.','주문하면 다음 주로 넘어갑니다.':'Ordering moves on to next week.','이번 주에 바로 거래합니다.':'The trade happens at once, this week.',
    '주문 후 다음 주로':'Order and go to next week','주문 확정':'Confirm order',
    '{*} #개를 팔아 +#':'Sold {*} ×#: +#','{*} #개를 사서 -#':'Bought {*} ×#: -#',
    '매입을 취소했습니다.':'Purchase cancelled.','저장했습니다.':'Game saved.','저장 기록을 불러왔습니다.':'Game loaded.','대형 저장 기록을 불러왔습니다.':'Large game loaded.',
    '이번 주 거래':'this week','마감':'Closed','취소 완료':'Cancelled','확인 필요':'Unclear','주문 / 체결':'Ordered / traded','#개 / #개':'# / #','체결 내역':'Trades','거래 금액':'Amount','수수료':'Fee','세금':'Tax',
    '순액':'Net','예금 변동':'Deposit change','취득 원가':'Cost basis','영수증 ##':'Receipt ##','전체 매입 취소':'Cancel whole purchase',
    '이번 주에 매입한 #개 전체 취소 시 #코인을 돌려받습니다.':'Cancel the # units bought this week and get # coins back.',
    '이 영수증을 확인할 수 없습니다. 거래 장부의 기록은 유지됩니다.':'This receipt is not available. The ledger entry remains.','영수증 조회에 실패했습니다. 다시 시도해 주세요.':'The receipt could not be read. Try again.',
    '## {*} #개 매입 취소':'Cancel ## {*} ×#','주문 주':'Order week','결과 주':'Result week','구분':'Type','주문량':'Ordered','체결량':'Traded','거래액':'Amount','잔액':'Cash','영수증':'Receipt','취소됨':'Void','# (세금 포함)':'# (with tax)',
    '거래 내역이 없습니다.':'No trades yet.','이동 · 계약 · 상회 · 금융':'Travel, contracts, company and finance','처리 주':'Week','내역':'Details','처리 후 현지 현금':'Local cash after',
    '매입 취소 ##':'Purchase cancelled ##','환불 # 코인':'refund # coins',
    // Weeks and saving
    '이번 주에는 이동하지 않습니다. 도착 예정일이 #주차로 늦춰집니다.':'You stay put this week. Arrival moves to week #.','한 주 대기':'Wait a week','대기 확정':'Wait',
    '#주차를 마칩니다. 이동과 납품, 계약 기한이 처리됩니다.':'Week # ends. Travel, deliveries and deadlines are settled.','진행 확정':'End week',
    '처음으로 돌아갈까요?':'Return to the title screen?','저장하지 않은 진행 내역은 사라집니다.':'Unsaved progress will be lost.',
    '저장 기록을 덮어쓸까요?':'Overwrite the saved game?','덮어쓰기':'Overwrite','통합판 일반 자유 기록이 교체됩니다.':'Your Free Mode save will be replaced.',
    '통합판 대형 자유 기록이 교체됩니다.':'Your Large World save will be replaced.','통합판 시나리오 기록이 교체됩니다.':'Your scenario save will be replaced.',
    '저장 칸을 확인할 수 없어 저장하지 않았습니다.':'Not saved: the save slot could not be checked.','처리 중…':'Working…','요청을 처리하지 못했습니다.':'The request failed.',
    '5대륙을 준비하고 있습니다. 잠시 기다려 주세요…':'Preparing five continents. Please wait…','저장한 진행 내역을 복원하고 있습니다…':'Restoring your game…','지형과 교역로를 배치하고 있습니다…':'Laying out land and trade routes…',
    // Travel
    '이동 경로':'Your route','출발':'Start','경유지 도착':'Stop reached','최종 목적지 · {}':'To {}','최종 목적지에 도착했습니다.':'You have arrived.','현재 위치와 맞지 않아 경로 안내를 종료했습니다.':'Route guidance ended: you left the route.',
    '이동 중 → {}':'On the road → {}','다음 구간 → {}':'Next leg → {}','첫 구간 → {}':'First leg → {}','첫 구간':'First leg','다음 #':'Next #','남은 전체 # 코인':'left to pay # coins','예상액 미확인':'cost unknown',
    '최소 구간':'Fewest legs','최단 시간':'Fastest','최저 비용':'Cheapest','기존 경로':'Kept route','#구간':'# legs','#주':'# weeks','{} 환산':'In {} currency','현재 화물·선박·환율 기준':'for your cargo, ship and exchange rate now','기본 운임':'Base fare',
    '기존 경로 유지':'Route kept','비용 재조회 필요':'check costs again','경로 비교 불가':'No comparison','최소 구간 표시 중':'showing the fewest legs','경로 비교':'Compare routes','이동 구간':'Legs',
    '기본 # 코인':'Base # coins','{} # 코인':'{} # coins','도로':'Road','산길':'Mountain path','강':'River','바다':'Sea','경로 없음':'No route',
    '정착지 정보':'Town info','시세':'Prices','시세 미확인':'Prices unknown','실시간':'live','#주 전':'# weeks ago','#주차 관측':'seen in week #',
    '#주 남음':'# weeks left','#주차 처리 후 도착':'Arrives after week #','한 주 이동':'Travel on','호위':'Guards','보험':'Insurance',
    '뱃삯·통행료·선택 비용 포함':'Includes passage, tolls and options','한 구간씩 출발합니다.':'you travel one leg at a time.','비용 재계산':'Recalculate','경로 변경 적용':'Use this route','경로 유지':'Keep route','안내 종료':'End guidance','목적지 찾기':'Find a town','장부 닫기':'Close','출발 견적':'Quote',
    '화물을 실은 상태에서는 대기할 수 없습니다.':'You cannot wait with cargo on board.','이번 주에는 이미 이동 또는 대기를 선택했습니다.':'You have already moved or waited this week.',
    '이동 견적':'Travel quote','{} → {}':'{} → {}','기본 소요 시간':'Travel time','도착 처리':'Arrival','뱃삯':'Passage','출발 비용 소계':'Departure cost','통행료 (통행증)':'Toll (travel pass)','{} 지불 합계':'Total in {}','예상 잔액 # 코인':'Leaves # coins','부족 # 코인':'Short by # coins',
    '출발지 지갑':'Cash here','통행증 지갑':'Cash for the pass','지불 합계에 통행료가 포함됩니다. 구매한 통행증은 환불되지 않습니다.':'The total includes the toll. Travel passes are not refunded.','출발하면 한 주가 진행됩니다.':'Setting out moves on to next week.','출발 확정':'Set out',
    '화물을 반출하려면 교역 면허가 필요합니다.':'You need a trade licence to take cargo out.','이동 비용을 낼 잔액이 부족합니다.':'You cannot afford this trip.','적재량과 출발 조건을 확인하세요.':'Check your cargo and the departure rules.',
    '출발 비용 #':'cost #','통행증 #':'pass #','이동 중 한 주 대기':'Waited a week on the road','도착':'Arrived','현금 손실 #':'cash lost #','화물 손실 #':'cargo lost #','손실 없음 #':'no loss','보상 #':'compensation #','계약 종료 ##':'contract ended ##',
    // Map
    '도시':'City','마을':'Village','지방':'Region','국가':'Nation','대륙':'Continent','{} ##':'{} ##','항구':'Port','국제은행':'Intl. bank','국립은행':'National bank','시장':'Market','길드':'Guild','토지':'Land','목적지':'To','의뢰':'Request','납품처':'Delivery',
    '아우렐리아':'Aurelia','보레알리스':'Borealis','{} 왕국':'{} Kingdom','국경':'Border','지역 경계':'Region','육로':'Land','해로':'Sea','선택 경로':'Route','시장 들어가기':'Enter market','현지 인물':'People','현지 상장 시설':'Listed businesses','상장된 시설이 없습니다.':'No listed businesses.','제#호':'No. #',
    '바닷길 연결':'sea routes','직행 목적지 #곳':'# direct destinations','경로 개략도':'route sketch','지형 생성 실패':'Terrain failed','경로 개략도 표시 중':'showing the route sketch','경로 계속 · {}':'Continue to {}','목적지 검색':'Search towns','지명 · 번호 · 특산품 · 시설 · 인물':'Name, goods, person','특산품':'Specialities','시설':'Business',
    '공개 시설':'Public places','담당 NPC':'Person','직업':'job','초기화':'Clear','모든 조건 일치':'all filters match','상장 조회 실패':'listing unavailable','#곳 · # / #':'# places · #/#','#곳':'# places','검색 결과가 없습니다.':'No results.',
    '해안':'Coast','숲':'Forest','구릉':'Hills','산악':'Mountains','목초지':'Pasture','평원':'Plains','에테르 광맥':'Aether vein','담당 인물':'People','지정된 특산품 없음':'No specialities','{} (보유)':'{} (yours)','{} (회수 대상)':'{} (reclaimable)','{} (매물)':'{} (for sale)','상장':'listed','상장 목록 조회 실패':'Listing unavailable','시설 정보 미확인':'No places known yet','관측 상품 가격':'Seen prices','소속 미확인':'Unknown nation','지형 미확인':'Unknown terrain','특산품 미확인':'Unknown specialities','인물 배치 미확인':'Unknown people','확인한 시세가 없습니다.':'No prices seen yet.','그 밖의 시설은 현지에서 확인하세요.':'Visit to see other places.','배치된 지역 대표 없음':'No local representative','지역 대표':'Local representative','주민':'Resident','구직자':'Job seeker','관할 기록':'Records',
    // Requests
    '잔여량':'Left','개당 보수':'Pay each','기한':'Due','기한 부족':'Too late','현재 조회할 수 있는 의뢰가 없습니다.':'There are no requests right now.','진행 중인 계약':'Current contract','의뢰 조건':'Request terms','의뢰 #':'Request #','의뢰인':'Client','정착지':'Town','거리':'Distance',
    '최소 등급':'Minimum grade','미확인':'Unknown','수레 보유량':'In your cart','이 계약이 끝나야 다음 의뢰를 받을 수 있습니다.':'Finish this contract before you take another request.','이동 중에는 수락할 수 없습니다.':'You cannot accept on the road.',
    '수락 가능한 의뢰가 없습니다.':'There is no request to accept.','납품처 지도':'Show on map','#개':'# units','보증금':'Security deposit','납품 기한':'Deliver','#주차까지':'By week #',
    '지금 수락하면 빨라도 #주차에 납품합니다. 보증금을 잃을 수 있습니다.':'if you accept now, you deliver in week # at the earliest. You may lose your security deposit.','기한 경과':'Overdue','계약 정산 대기 중':'waiting for settlement','이번 주 마감':'Due this week',
    '납품하지 못하면 보증금을 잃을 수 있습니다.':'you may lose your security deposit if you do not deliver.','기한 안에 납품처에서 계약 수량을 모두 갖추면 주간 처리 때 자동 납품을 시도합니다.':'Be at the delivery town with the full quantity in time, and it is delivered when the week ends.',
    '계약 조건':'Contract terms','수락하면 한 주가 진행되며 임의 취소할 수 없습니다.':'Accepting takes one week and cannot be undone.','계약 수락':'Accept contract','그래도 수락':'Accept anyway','{} #개 계약':'{} ×# contracted','보증금 #':'security deposit #',
    '이동 중에는 의뢰를 받을 수 없습니다.':'You cannot take requests on the road.','이미 진행 중인 계약이 있습니다.':'You already have a contract.','남은 의뢰 수량을 초과했습니다.':'The request does not need that many.',
    '의뢰를 수락할 수 없습니다. 보증금과 현금을 확인하세요.':'You cannot accept this request. Check the security deposit and your cash.',
    // Company
    '상회 개요':'Overview','보유 시설 #':'Owned #','현지 매물 #':'For sale here #','회수 #':'Reclaim #','개인 상인':'Independent trader','현재 거점에 본사를 세우면 보유 시설이 상회에 편입됩니다.':'Set up a head office here and your businesses join the company.','본사':'Head office',
    '상회 자금':'Company cash','개인 현금':'Your cash','보유 시설':'Businesses owned','수레 화물':'Cart','#종':'# kinds','시설을 선택하면 운영 자금과 창고 재고를 확인할 수 있습니다.':'Choose a business to see its cash and warehouse stock.','위치':'Town','단계':'Level','운영비':'Cash',
    '품목 수':'Kinds','요구액':'Asking price','미공개':'not public','보유한 시설이 없습니다.':'You own no businesses.','이곳에는 매입 후보가 없습니다.':'Nothing is for sale here.','상회 운영':'Run the company','시설 관리':'Business','업무':'Action','상회 설립':'Found a company',
    '시설 매입':'Buy business','운영 자금':'Business cash','운영 방식':'Management','납품 의뢰 게시':'Post requests','시설 확장':'Expand business','광업권 구매·갱신':'Buy or renew mining right','업종 전환':'Change business type','창고 입출고':'Move cargo','교역':'Trade','농업':'Farming',
    '공업':'Industry','금융':'Finance','직접 관리':'Run by you','자동 관리':'Runs itself','방식 미확인':'Management unknown','주력 분야':'Main field','출자금':'Investment','출자금은 개인 지갑에서 상회로 이전됩니다.':'The investment moves from your cash to the company.',
    '매도 조건은 확인 시 심사합니다.':'the terms are checked when you preview.','방향':'Direction','시설에 입금':'Pay in','시설에서 인출':'Take out','금액':'Amount','납부할 세금을 제외한 금액만 인출할 수 있습니다.':'You can take out only what is not owed in tax.','변경할 방식':'New management',
    '게시 여부':'Posting','허용':'On','중단':'Off','유효 기간이 1년 이하로 남으면 갱신할 수 있습니다. 수수료는 현지 개인 지갑에서 지불합니다.':'You can renew in the last year. The fee comes from your local cash.','한 단계 확장합니다. 필요한 비용을 확인하세요.':'Adds one level. Check the cost first.',
    '새 업종':'New type','파산 후 인수한 시설에서 입지에 맞는 업종을 선택하세요.':'For a business bought after bankruptcy: choose a type that suits the place.','회수 기간에는 출고만 가능합니다.':'You can only take goods out while reclaiming.','수레':'Cart','창고':'Warehouse',
    '보유 상품':'Goods','요청 수량':'Quantity','창고가 비어 있습니다.':'The warehouse is empty.','수레가 비어 있습니다.':'Your cart is empty.','재고와 적재 한도에 따라 일부만 옮겨질 수 있습니다.':'Only part may move if stock or room runs short.','의뢰 허용':'Requests on','의뢰 중단':'Requests off',
    '창고 #종':'Warehouse: # kinds','광업권 없음':'No mining right','광업권 #주차에 만료':'Mining right expired in week #','광업권 #주차까지 유효':'Mining right valid up to week #','입출고와 자금 이동은 현지에서 가능합니다.':'Go there to move goods or cash.',
    '창고가 있는 거점으로 이동하세요.':'Travel to the town with the warehouse.','보유 시설이나 현지 매물을 선택하세요.':'Choose a business you own or one for sale.','상회 업무 확인':'Confirm company action','현재 현금':'Cash now','예상 잔액':'Expected cash',
    '이번 주에 바로 처리합니다.':'Done at once, this week.','확정하면 한 주가 진행됩니다. 주간 정산으로 최종 잔액과 재고가 달라질 수 있습니다.':'Confirming takes one week. The weekly settlement can change your final cash and stock.','즉시 이동':'Move now',
    '확정 후 다음 주로':'Confirm and go to next week','출자 # 코인':'invested # coins','인출 # 코인':'took out # coins','입금 # 코인':'paid in # coins','갱신':'renewal','신규':'new','#주차까지 유효':'valid up to week #','입고 {}':'Stored {}','출고 {}':'Took out {}','요청 #개':'# units requested','실제 #개':'# units moved',
    '업무를 선택하세요.':'Choose an action.','창고에 적재 공간이 부족합니다.':'There is not enough room in the warehouse.','해당 마을에서만 이용할 수 있습니다.':'You must be in that town.','이 시나리오에서는 이용할 수 없습니다.':'Not available in this scenario.',
    '지금은 이번 주 명령을 입력할 수 없습니다.':'You cannot give this week\'s order right now.','대기 중인 명령이 있어 즉시 거래할 수 없습니다.':'Another order is still waiting, so you cannot trade now.','주간 정산 때 실행되는 명령입니다.':'This runs when the week ends.','보유 현금이 부족합니다.':'You do not have enough cash.',
    '옮길 화물이 없거나 적재 공간이 부족합니다.':'There is nothing to move, or not enough room.','가동 중인 솔리스·아르젠 광산에서만 광업권이 필요합니다.':'Only a working solith or argen mine needs a mining right.','이 지역에는 광업권을 발급할 국가가 없습니다.':'No nation grants mining rights here.',
    '광업권 만료까지 1년 넘게 남았습니다. 마지막 1년 동안 갱신할 수 있습니다.':'The right has more than a year left. You can renew in its last year.','더 이상 확장할 수 없는 시설입니다.':'This business cannot grow further.','업종을 전환할 수 없는 시설입니다.':'This business cannot change its type.',
    '이곳에는 해당 업종을 설치할 수 없습니다.':'That type of business is not possible here.','판매자가 현지에서 대금을 받을 수 없습니다.':'The seller cannot be paid here.','기존 운영자의 미정산 내역으로 매입할 수 없습니다.':'The current owner must settle their bills first.',
    '이미 회사를 설립했습니다.':'You already have a company.','소유한 시설이 아닙니다.':'You do not own this business.','매입 제안액이 판매 희망가보다 낮습니다.':'Your offer is below the asking price.','세금을 제외한 시설의 인출 가능액을 초과했습니다.':'The business does not hold that much after tax.',
    '사업 명령을 실행할 수 없습니다. 현재 위치와 시설 상태, 입력값을 확인하세요.':'That is not possible. Check where you are, the business and your entries.',
    // Services screen
    '금액은 0보다 커야 합니다.':'Enter an amount above zero.','무역은행에서 거래하세요.':'Use a trade bank.',
    '해당 주화의 유통량을 초과했습니다.':'The order exceeds the amount of that coin in circulation.',
    '이번 주 무역은행의 매도 한도에 도달했습니다.':'The trade bank has reached its sale limit this week.',
    '비축한 해당 주화의 액면을 초과했습니다.':'The order exceeds the face value of that coin you hold.',
    '타일 경로 미공개':'Tile path unavailable','연결 개략도':'Schematic connection',
    '목초지':'Pasture','숲':'Forest','구릉':'Hills','산악':'Mountains','해안':'Coast','수역':'Water',
    '외해 인접':'Open sea nearby','포장도로':'Paved road','간선도로':'Highway','포장 #/4':'Paving #/4',
    '도로 공사':'Road works','포장 공사':'Paving works','간선도로 공사':'Highway works',
    '플레이어':'Player','권리자 없음':'No holder','완공':'Complete','공사 중':'Under construction',
    '#주차 예정':'Due week #','#주차까지':'Until week #','유지비 의무':'Upkeep required',
    '포장 소실 시 권리 종료':'Right lapses if paving is lost','지도 타일':'Map tile','시설과 공사':'Sites and works',
    '바닥 막대는 도로':'Bars show roads','점은 시설과 공사':'Dots show sites and works',
    '호위 선택을 확인해 주세요.':'Check your choice of guards.','이동 경로를 확인해 주세요.':'Check the travel route.',
    '화물과 수량을 확인해 주세요.':'Check the goods and quantity.','이동 경로를 선택해 주세요.':'Choose a travel route.',
    '목적지와 호위·보험 선택을 확인해 주세요.':'Check the destination, guards and insurance.',
    '실제 통행료가 견적과 일치하지 않습니다.':'The tolls did not match the quote.',
    '실제 출발 내역이 견적과 일치하지 않습니다.':'The departure did not match the quote.',
    '육로 전체 견적':'Full overland quote','타일 #':'Tile #','이번 주 도보 이동':'Walk this week',
    '화물이 있으면 대기할 수 없습니다.':'Unload the cart before waiting on the road.',
    '버릴 화물':'Goods to discard','화물 버리기':'Discard goods','최저 비용':'Lowest cost','최단 시간':'Shortest time',
    '가장 안전':'Safest','기본 요금 #':'Base fee #','운송 #':'Carriage #','호위 #':'Guards #','보험 #':'Insurance #',
    '#주차 도착':'Arrives week #','이 경로는 보험에 가입할 수 없습니다.':'Insurance is unavailable on this route.',
    '이 경로로 출발':'Depart by this route','이동 #%':'Travel #%','남은 시간 #%':'Time left #%',
    '대기 중인 도보 이동':'Queued steps','대기 이동 후 남은 시간 #%':'Time left after queued steps #%',
    '호위 없이 견적':'Quote without guards','호위 포함 견적':'Quote with guards','도달 가능한 타일':'Reachable tiles',
    '이동을 확정하면 한 주가 진행됩니다.':'Confirming travel advances one week.',
    '현재 잔액으로 도달할 타일이 없습니다.':'No tile is reachable with your current cash.','이동 확정':'Confirm travel',
    '이동을 장부에 기록했습니다.':'Travel was recorded in the ledger.',
    '버린 화물을 장부에 기록했습니다.':'Discarded goods were recorded in the ledger.',
    '보유 화물 안에서 버릴 수량을 입력해 주세요.':'Choose a quantity from the goods you carry.',
    '화물을 버릴까요?':'Discard goods?','버리기 확정':'Confirm discard',
    '{*} #개를 되찾을 수 없습니다. 확정하면 한 주가 진행됩니다.':'You cannot recover {*} # units. Confirming advances one week.',
    '이동 중 한 주 대기':'Waited a week on the road',
    '발행인은 #까지만 더 빚질 수 있습니다.':'The issuer may owe only # more.',
    '지불 합계 #':'Total paid #','수령 합계 #':'Total received #','우체국':'Post office',
    '{} 주당 #':'{} · # a share','매수':'Buy','추천':'Recommended','잔액 부족':'Insufficient cash',
    '통행료 {*}':'Tolls {*}','이번 주에는 이동하지 않습니다.':'You stay put this week.',
    '도보 이동':'Walk','농지':'Farmland','광산':'Mine','솔리스 #':'Solith #','아르젠 #':'Argen #',
    '공표 보고서':'Published reports','공표 보고서 닫기':'Close published reports',
    '증권 시장 공시':'Securities market releases','증권 시장 조회 중…':'Loading securities markets…',
    '공시된 증권 시장이 없습니다.':'No securities markets have been published.','대륙 시장':'Continental market',
    '현재 위치에서 거래할 수 없습니다.':'Trading is unavailable here.','현지 은행 지점에서 거래할 수 있습니다.':'Trade at a local bank branch.',
    '이 통합 거래소에서 환전하여 거래할 수 있습니다.':'Trade with conversion at this unified exchange.',
    '시장 국면':'Market phase','안정':'Stable','과열':'Boom','급락':'Crash','공시 없음':'No release',
    '가격 프리미엄':'Price premium','레버리지':'Leverage','신용 증가율':'Credit growth','공매도 잔고 비율':'Short interest',
    '대륙 내 통합 거래소':'Unified exchanges on the continent','현재 통합 거래소':'Current unified exchange','통합 거래소':'Unified exchange',
    '거래 가능한 상장 시설':'Tradable listed facilities','상장 종목':'Listings','표시할 상장 종목이 없습니다.':'No listings to display.','매물 {}':'For sale {}','보유 {}':'Held {}',
    '증권 시장을 조회하지 못했습니다. 닫았다 다시 여세요.':'Could not load securities markets. Close and reopen the list.',
    '미상환 공매도':'Open short positions','미상환 공매도가 없습니다.':'There are no open short positions.',
    '공매도 대금 #':'Short sale proceeds #','진입 단가 #':'Entry price #','추가 대차 한도 {}':'Additional borrowing limit {}','최대 {}':'Up to {}',
    '증거금 #':'Margin #','필요 증거금 #':'Required margin #','추가 납입 기준 #':'Margin call level #',
    '증거금 추가 납입 필요':'Margin top-up required','증거금 충족':'Margin sufficient',
    '#주차 진행 시 강제 상환 기준 확인':'Forced cover check when week # advances',
    '이번 주 판매 한도 #':'Weekly sale limit #','판매 완료 #':'Sold #','매수 가능 #':'Available to buy #',
    '가격 #':'Price #','전량 매도 수수료 #':'Full sale fee #',
    '미상환 {}':'Open {}','발행 {}':'Issued {}','현재 주가 기준 상환 평가액 #':'Cover value at current price #',
    '공매도 면허와 조건':'Short-sale licence and terms','첫 거래 후 #주':'# weeks after first trade',
    '최소 예금 #':'Minimum deposit #','면허 비용 #':'Licence fee #','개설 증거금 #%':'Initial margin #%',
    '유지 증거금 #%':'Maintenance margin #%','연 대여 수수료 #%':'Annual borrowing fee #%',
    '증거금 보충 기한 #주':'Margin call period # weeks','면허 보유':'Licensed','첫 거래 없음':'No trades yet',
    '면허 신청까지 #주':'# weeks until eligible for a licence','거래 기간 충족':'Trading history requirement met',
    '첫 거래 #주차':'First trade week #','#주 경과':'# weeks elapsed',
    '현지 창구':'Local counters','주거래 은행':'Main bank','상품 결제 계좌':'Account for goods payments',
    '정책 대출 금리 #%':'Policy loan rate #%','대출 가능액 #':'Borrowing limit #','목적지 #곳':'# destinations',
    '주당 상환':'Weekly payment','연체 #주':'# weeks in arrears','대출 금리':'Lending rate','대출 여력':'Lendable capital',
    '신용 잔액':'Outstanding credit','대출 상태':'Lending status','대출 가능':'Lending','신용 경색':'Credit crunch','자본 기준 미달':'Below capital floor',
    '공시 정기예금 금리':'Advertised time deposit rates','정기예금 대출 운용 비율':'Time deposits lent',
    '증거금 조건':'Margin terms','신용 비중 #‰':'Credit share #‰','레버리지 한도 #‰':'Leverage limit #‰',
    '추가 증거금 기준 #‰':'Margin call threshold #‰','담보인정비율 #‰':'Loan to value #‰',
    '올해 주식 소득':'Share income this year','현재 주식 소득세':'Current share income tax',
    '은행이 매도 대금을 지급할 수 없습니다.' :'The bank cannot pay for that sale.',
    '주화 비축':'Coin hoard','주화 비축 매수':'Buy coin hoard','주화 비축 매도':'Sell coin hoard',
    '수수료 차감 전':'Before fees','비축 액면':'Hoard face value','비축 액면 #':'Hoard face value #','비축 #':'Hoard #',
    '무역은행 지점에서 거래합니다. 비축 주화에는 이자가 붙지 않습니다.':'Trade at a trade bank branch. Hoards do not earn interest.',
    '주문 직후 예상 현금 #':'Projected cash after the order #','수수료율 #‰':'Fee rate #‰','위험 가산율 #‰':'Risk markup #‰',
    '표준 주화':'Standard coinage','순도 #‰':'Fineness #‰','품질 #%':'Quality #%','신뢰 #%':'Trust #%','표준 할증 #%':'Standard premium #%',
    '화폐 공급':'Money supply','유통 #':'In circulation #','목표 #':'Target #','차이 #':'Gap #','발행 주화':'Issued coinage',
    '국가별 주조':'National minting','주조액 #':'New coinage #','주조 차익 #':'Mint income #','금속 매입 #':'Metal purchases #',
    '보유 금속':'Metal reserves','주화·재정 신용':'Coinage and fiscal credit','주화 #%':'Coinage #%','재정 #%':'Fiscal #%','순도 저하':'Debased','재주조 중':'Recoinage underway','재주조 중단':'Recoinage paused',
    '업무 분야':'Field' ,'위탁·길드':'Consignment and guild','은행·환전':'Bank and exchange','토지·선박':'Land and ships','면허·정책':'Licences and policy','경매·공시':'Auctions and reports','채권·주식':'Bonds and shares','선단·공매도':'Fleets and short sales',
    '자산·부채':'Assets and debts','마을 안내':'Town guide','민간은행':'Private bank','상회 필요':'Company needed','사용 불가':'Unavailable','대상 #건':'# choices','대상 없음':'No choices','대상 선택':'Choose','장소 선택':'Place','자산·부채 및 보유 내역':'Assets, debts and holdings',
    '상단 자금':'Your money','현지 현금':'Local cash','미설립':'not founded',
    '지갑과 예금은 통화와 국가별로 표시합니다. 공매도 증거금 등 인출이 제한된 금액도 예금에 포함됩니다.':'Cash is listed by currency and deposits by nation. Deposits include money you cannot take out, such as margin on short sales.',
    '주식은 보유 수량과 현재 단가, 채권은 액면 금액입니다.':'Shares show the number held and the price now. Bonds show their face value.',
    '현재 게임에서는 공시 조정을 사용할 수 없습니다. 자료실에서 공개된 기업 공시를 열람할 수 있습니다.':'Adjusting reports is turned off in this game. You can read published company reports in the library.','이동을 마친 뒤 신청할 수 있습니다.':'You can apply once you arrive.',
    '현재 선택할 대상이 없습니다.':'There is nothing to choose right now.','현재 이용할 수 없습니다.':'Not available now.','이동을 마친 뒤 마을을 확인하세요.':'Look around the town once you arrive.','시장 있음':'Has a market','시장 없음':'No market',
    '이용할 장소가 없습니다.':'There is no place to use.','이곳에서 신청할 업무가 없습니다.':'There is nothing to do here.','현재 창구에서 신청할 수 없습니다.':'Not available at this counter now.','보유 중':'yours','입금':'Deposit','출금':'Withdraw','토지 매입':'Buy land','토지 매각':'Sell land',
    '길드 가입·갱신':'Join or renew guild','현재 거점 현금':'Cash here','발행 대륙 지갑에서 납입합니다. 실제 인수량은 잔액과 보유 한도에 따라 달라집니다.':'You pay from your cash on the issuing continent. The number you get depends on that cash and the holding limit.',
    '주문 직후 예상':'Expected right after the order','현금 변동 없음':'no change in cash','확정하면 한 주가 진행됩니다. 처리 결과와 정산 후 잔액은 장부에 기록됩니다.':'Confirming takes one week. The result and your cash after settlement go into the ledger.',
    '주문 전 현금':'Cash before the order','정산 후 현금':'Cash after settlement','정산 후 잔액에는 이번 주의 다른 수입과 지출도 포함됩니다.':'Cash after settlement includes the week\'s other income and spending.','은행 주문 확인':'Confirm bank order','업무 확인':'Confirm',
    '즉시 처리':'Do it now','은행 처리 결과':'Bank result','은행 주문 처리 결과를 장부에 기록했습니다.':'The bank result is in the ledger.','{} 미체결':'{}: not filled','이번 주에 거래된 수량이 없습니다.':'nothing was traded this week.','{} 처리 완료':'{}: done',
    '장부에서 결과를 확인하세요.':'see the ledger for the result.','시나리오 계약 수락':'Scenario contract accepted','은행 선택':'Bank','은행 업무':'Bank service','{} (주거래)':'{} (main bank)','현지 지점 있음':'Branch in this town','현지 지점 없음':'No branch in this town',
    '다른 국가':'In another nation','목적지 ##':'Destination ##','보통예금':'Deposit','대출 잔액':'Loan left','대출 가능액':'You can borrow','정기예금 만기':'Term deposits due','수령 대기 우편환':'Money orders to collect','펀드 · 은행주':'Fund and bank shares','펀드 총액':'Fund size','수수료율':'Fee rate',
    '보유 좌수':'Units held','#좌':'# units','평가액':'Value','은행주 기준가':'Bank share price','보유 은행주':'Bank shares held','최근 수령 배당':'Last dividend','신주인수권 만료':'Rights expire','이 은행에서 받은 대출을 먼저 상환하세요.':'Repay your loan from this bank first.',
    '신용 경색으로 신규 대출을 중단했습니다.':'Credit crunch: the bank has stopped making new loans.','현재 이 은행에서 대출을 받을 수 없습니다.':'This bank will not lend to you now.','이동이 끝난 뒤 주문할 수 있습니다.':'You can order once you arrive.',
    '이 은행에서 지금 신청할 수 있는 업무가 없습니다.':'This bank has nothing to offer you now.','우편은행':'Postal bank','무역은행':'Trade bank','회사가 없을 때 이 국가에서 발생하는 수입을 받을 은행입니다.':'While you have no company, this bank receives your income from this nation.',
    '수수료가 함께 차감됩니다. 다음 주부터 목적지 우체국에서 수령할 수 있습니다.':'The fee is taken as well. Collect the money at the destination post office from next week.',
    '만기 전에는 인출할 수 없습니다. 실제 이자는 은행의 대출 운용 실적에 따라 달라집니다.':'You cannot take it out early. The interest you get depends on how the bank\'s loans do.','한도 내에서 매수할 수 있는 정수 좌수만 매수합니다.':'Buys as many whole units as the limit allows.',
    '펀드의 지급 여력에 따라 일부만 환매되거나 전액이 남을 수 있습니다.':'If the fund is short of cash, only part or none is paid out.','현지 매수 자금이 부족하면 남은 주식은 계속 보유합니다.':'If local buyers run out of money, you keep the rest.',
    '먼저 만료되는 권리부터 행사합니다. 발행 대륙의 현금과 보유 한도에 따라 수량이 줄어들 수 있습니다.':'Uses the rights that expire first. Your cash on the issuing continent and the holding limit can lower the number.',
    '선택한 항목만 변경합니다. 천분율(‰) 단위로 입력하세요.':'Changes only this item. Enter it in per mille (‰).','판매할 상품을 수레에 싣고 현지 시장을 확인하세요.':'Load goods to sell and check the local market.',
    '위탁 판매 중인 상품과 수레의 빈 공간을 확인하세요.':'Check your consigned goods and the room in your cart.','가입을 받는 길드가 있는 도시에서 회비를 준비하세요.':'Bring the fee to a city with a guild that takes members.',
    '현지 길드에 가입하고 수레 또는 길드 창고의 재고를 확인하세요.':'Join the local guild and check your cart or its warehouse.','은행 지점에서 입출금할 수 있어요. 인출할 때는 증거금을 제외한 잔액을 확인하세요.':'Use a bank branch. Money held as margin cannot be withdrawn.',
    '은행 지점에서 기존 대출을 상환하고 담보 여력을 확인하세요.':'At a bank branch, repay your old loan and check your collateral.','대출받은 은행의 지점에서 남은 대출금과 현지 현금을 확인하세요.':'Go to a branch of the lending bank and check the loan and your local cash.',
    '환전할 통화의 잔액과 현지 환전소를 확인하세요.':'Check your cash in that currency and the local money changer.','여유 토지가 있는 지역에서 매입비를 준비하세요.':'Go where plots are for sale and bring enough cash.','현재 지역에 소유한 토지가 있는지 확인하세요.':'Check that you own land here.',
    '선박이 없다면 항구에서 구입할 수 있어요.':'If you have no ship, you can buy one in a port.','보유 선박이 정박한 항구로 이동하세요.':'Go to the port where your ship is docked.','면허 발급지로 이동해 현지 규제 품목을 확인하세요.':'Go where licences are issued and check which goods need one.',
    '교역 면허 발급지와 이미 보유한 면허를 확인하세요.':'Check where trade licences are issued and which you hold.','상회를 설립한 뒤 현지 국가의 정책을 선택하세요.':'Found a company, then choose a policy of this nation.',
    '공사 중이 아닌 인접 도로의 상태를 확인하세요.':'Check the nearby roads that are not under construction.','압류 시설이 경매에 나온 지역으로 이동하세요.':'Go where a seized business is up for auction.',
    '상회를 설립해야 합니다. 공시 조정이 허용된 게임에서만 이용할 수 있어요.':'You need a company. Works only in games that allow adjusting reports.','현지 은행에서 발행 가능한 채권을 확인하세요.':'Check which bonds the local bank can issue.',
    '보유 채권을 취급하는 은행 지점을 방문하세요.':'Visit a bank branch that handles your bonds.','시설 주식 거래소에서 매물이 있는 시설을 확인하세요.':'Check which businesses have shares for sale at the exchange.',
    '시설·선단이 발행한 미행사 권리가 필요합니다.':'You need unused rights issued by a business or fleet.','보유한 시설 주식의 거래소로 이동하세요.':'Go to the exchange that trades your shares.',
    '대륙 거래소에서 선단 주식 매물을 확인하세요.':'Check the fleet shares for sale at the continent\'s exchange.','선단 주식을 보유한 대륙의 거래소를 방문하세요.':'Visit the exchange on the continent of your fleet shares.',
    '해당 거래소의 첫 거래 시점과 예금, 면허 비용을 확인하세요.':'Check your first trade at that exchange, your deposit and the licence cost.','면허를 취득한 뒤 대여 수량과 증거금 한도를 확인하세요.':'Get a licence, then check the shares you can borrow and the margin limit.',
    '미상환 수량이 있는 거래소에서 매물과 결제 가능한 예금을 확인하세요.':'At the exchange where you owe shares, check the shares for sale and the deposit you can pay from.',
    // Consignment, guild and national bank
    '수레 #개':'# in the cart','회수 가능 #개':'# can be taken back','담보 #개':'# held as collateral','가입':'join','#주 차 만료':'expires in week #','#주차 만료':'expires in week #','맡기기':'store','찾기':'take out',
    '은행 지점에서 이용할 수 있습니다.':'Available at a bank branch','현금':'Cash','예금':'Deposit','예금 #':'On deposit #','{*} · 주당 # · 납부 예정액 # · 연체 #주':'{*} · # a week · # due next · # weeks late',
    '{*} · 주당 # · 납부 예정액 # · 연체 #주 · {*}':'{*} · # a week · # due next · # weeks late · {*}','{*} · 주당 # · 연체 #주':'{*} · # a week · # weeks late','상환':'Repay','잔액 #':'# left','신규 대출':'New loan','#주 분할 상환':'repaid over # weeks','보유 #':'# held',
    '판매 위탁':'Consign goods','판매 후 정산됩니다. 시장 여유에 따라 일부만 맡길 수 있습니다.':'You are paid once the goods sell. If the market is short of room, it takes only part.','위탁품 회수':'Take back goods',
    '담보 물품은 회수할 수 없습니다. 수레 여유 공간을 확인하세요.':'Goods held as collateral stay. Check the room in your cart.','1년 회비 #':'Yearly fee #','길드 창고 이용':'Guild warehouse',
    '현지 길드 회원만 이용할 수 있습니다. 적재 한도에 따라 일부만 이동합니다.':'Members of the local guild only. If room is short, only part is moved.','예금 입출금':'Deposit or withdraw','증거금과 은행 사정에 따라 출금이 제한됩니다.':'Margin and the bank\'s cash can limit withdrawals.',
    '환전':'Exchange money','국제은행에서 현지 통화와 교환합니다. 환산액 10,000당 수수료 #':'Swap money with the local currency at an international bank. The fee is # per 10,000 converted.','대출 신청':'Take a loan',
    '이자가 포함된 금액을 #주 동안 갚습니다. 담보와 은행 사정에 따라 제한됩니다.':'You repay it with interest over # weeks. Collateral and the bank\'s cash set the limit.','대출 상환':'Repay loan',
    // Private banks
    '은행과 거래 조건을 다시 선택하세요.':'Choose the bank and the terms again.','선단':'Fleet','주당 약 {} 코인':'about {} coins a share','주당 {} 코인':'{} coins a share','주당 {}':'{} a share','시설·선단 신주인수권 행사':'Use business and fleet rights',
    '발행사별 첫 권리부터 행사합니다. 발행 대륙의 현금과 권리 수량에 따라 일부만 인수할 수 있습니다.':'Starts with each issuer\'s first right. Your cash on the issuing continent and the rights you hold can limit the number.','청약 수량':'Shares wanted','보통예금 입금':'Pay into deposit',
    '보통예금 출금':'Take from deposit','입금액':'Amount','출금액':'Amount','정기예금 가입':'Open term deposit','공시 연 {}':'advertised {} a year','연 {}':'{} a year','예치액':'Amount','대출액':'Amount','상환액':'Amount','펀드 매수':'Buy fund units','매수 한도':'Spend up to',
    '펀드 환매':'Cash in fund units','신청 좌수':'Units','은행주 매수':'Buy bank shares','매수 수량':'Shares','은행주 매도':'Sell bank shares','매도 신청 수량':'Shares','우편환':'Money order','수수료 #‰':'fee #‰','송금액':'Amount','주거래은행 지정':'Make this your main bank',
    '신주인수권 행사':'Use bank share rights','{} 변경':'Change {}','정기예금 마진':'term deposit margin','대출금리 조정':'loan rate adjustment','배당률':'dividend rate','투자 비중':'investment ratio','현재 #‰':'now #‰','변경값(‰)':'New value (‰)',
    '거래 수량이나 정책 범위를 확인하세요.':'Check the quantity or the policy range.','{} 현금 # → #':'{} cash # → #','신청 좌수 전액 환매':'all units asked for cashed in','해당 국가의 주거래은행 지정':'main bank set for this nation','우편환 발송':'money order sent',
    '목적지 우체국에서 수령':'collect at the destination post office','만기 시 지급':'paid when due','정책 변경 명령 적용':'policy change applied','#좌 중 #좌 환매':'of # units, # cashed in','#주 인수':'# shares taken up','# 코인 지불':'# coins paid','주당 상환 #':'repay # a week',
    '주간 정산 기준 펀드 좌수 {} → {}':'Fund units after settlement {} → {}','주간 정산 기준 보유 주식 {} → {}':'Shares after settlement {} → {}','주간 정산 기준 보통예금 {} → {}':'Deposit after settlement {} → {}','주간 정산 기준 대출 잔액 {} → {}':'Loan after settlement {} → {}',
    '주간 정산 기준 {} {} → {}':'{} after settlement {} → {}',
    // Results, holdings and investments
    '목록을 다시 열고 대상과 수량을 확인하세요.':'Open the list again and check your choice and quantity.','주간 처리에 실패했습니다.':'The week could not be processed.','처리 결과가 일치하지 않아 변경을 취소했습니다.':'The result did not match, so the change was cancelled.',
    '미상환 수량':'Shares owed','보유 수량':'Shares held','미상환 수량 #주 → #주':'Shares owed # → #','보유 수량 #주 → #주':'Shares held # → #','변동 #개':'change # units','처리 직후 위탁 #개':'# consigned afterwards','지불 #':'paid #','수령 #':'received #','수수료 #':'fee #',
    '회비 #':'dues #','만료 #주차':'expires in week #','거래 액면 #':'face value traded #','대출':'Loan','채권':'Bond','국채':'State bond','회사채':'Company bond','주식':'Shares','공매도':'Short sale','은행':'bank','위탁':'Consigned','거점':'Town','어음':'Bill',
    '만기 #주차':'due in week #','면허':'Licence','판매':'Sale','대륙 간 교역':'Trade between continents','상단 ## 회사채':'Company ## bond','보유 액면 #':'face value held #','보유 #주':'# shares held','매물 #주':'# shares for sale','미상환 #주':'# shares owed',
    '시설 주식':'Business shares','선단 주식':'Fleet shares','액면 금액':'Face value','수량(주)':'Shares','채권 매수':'Buy bonds','현지 은행에서 발행 여력이 있는 채권을 현금으로 매수합니다.':'Buy bonds the local bank can still issue, for cash.','채권 매도':'Sell bonds',
    '현지 은행에서 매수 제안이 있어야 매도할 수 있습니다.':'You can sell only if there is an offer to buy at the local bank.','시설 주식 매수':'Buy business shares','현지 은행에서 거래합니다. 매물과 현금을 확인하세요.':'Traded at the local bank. Check the shares for sale and your cash.',
    '시설 주식 매도':'Sell business shares','회사가 먼저 사고 현지 가계도 여유 자금으로 매수합니다. 체결되지 않은 주식은 계속 보유합니다.':'The company buys first, then local households can buy with their available funds. You keep any unsold shares.','공매도 면허 구입':'Buy short-selling licence','첫 거래 후 #주':'# weeks after your first trade','최소 예금 #':'deposit of at least #',
    '비용 #':'cost #','면허와 예금 증거금이 필요합니다. 주가가 오르면 손실이 발생합니다.':'You need a licence and a margin deposit. You lose money if the price rises.','공매도 상환':'Return borrowed shares',
    '예금으로 주식을 다시 사서 빌린 주식을 갚습니다.':'Uses your deposit to buy shares and give back the ones you borrowed.','선단 주식 매수':'Buy fleet shares','대륙 거래소에서 거래합니다. 매물과 현금을 확인하세요.':'Traded at the continent\'s exchange. Check the shares for sale and your cash.',
    '선단 주식 매도':'Sell fleet shares','대륙 거래소에서 보유한 수량까지 매도할 수 있습니다.':'Sell up to what you hold at the continent\'s exchange.',
    // Land, licences and policy
    '한 필지 # 코인':'One plot # coins','보유 #필지':'# plots owned','잔여 #필지':'# plots left','국가 간':'Between nations','대륙 간':'Between continents','통행료':'Toll','면허 가격':'Licence price','화폐 발행량':'Money supply','{} 확대':'{}: raise','{} 축소':'{}: lower',
    '면허 대상 {} 추가':'Goods needing a licence: add {}','면허 대상 {} 해제':'Goods needing a licence: remove {}','면허 대상 {}':'Goods needing a licence: {}','추가':'add','해제':'remove','품목 {}':'{}','{} 방면':'To {}','최소 # 코인':'at least # coins',
    '내 입찰 # 코인':'your bid # coins','재무 활동을 영업 활동으로':'Show financing as operations','보험 준비금':'Insurance reserve','한 필지 매입':'Buy one plot','한 필지 매각':'Sell one plot','품목 면허 구입':'Buy goods licence',
    '면허 발급지에서 현지 규제 품목의 면허를 1년간 취득하거나 갱신합니다.':'Where licences are issued, get or renew a one-year licence for goods restricted there.','무역 면허 구입':'Buy trade licence',
    '면허 발급지에서 국외 운송 면허를 1년간 취득하거나 갱신합니다.':'Where licences are issued, get or renew a one-year licence to carry goods abroad.','선박 구입':'Buy ship',
    '항구에서 한 척만 보유할 수 있습니다. 압류선은 가격이 다를 수 있습니다.':'Bought in a port. You can own only one ship. A seized ship may have a different price.','선박 정가':'List price','선박 매각':'Sell ship','선박이 정박한 항구에서 매각합니다.':'Sold in the port where it is docked.',
    '정책 로비':'Lobby','회사 설립 후 현지 정부에 정책 변경을 요청합니다. 비용을 지불해도 변경이 보장되지 않습니다.':'Once you have a company, ask the local government for a policy change. Paying does not guarantee it.','로비 비용(코인)':'Lobbying cost (coins)','도로 포장':'Pave road',
    '인접한 육로를 포장합니다. 공사 기간은 #주입니다.':'Paves a road from this town. The work takes # weeks.','경매 입찰':'Auction bid','현지 압류 시설에 입찰합니다. 기존 입찰액보다 높은 금액을 입력하세요.':'Bid for a seized business here. Enter more than the current bid.',
    '공시 조정':'Adjust reports','회사 설립 후 공시를 조정하면 적발 위험이 있습니다. 0 실버를 입력하면 해제합니다.':'With a company you can adjust its reports, but you may be caught. Enter 0 silver to stop.',
    '이번 주 거래를 시작할 수 없습니다.':'Trading cannot start this week.','예금 사용 여부를 확인하세요.':'Check whether to use your deposit.','품목을 확인하세요.':'Check the goods.','영수증 번호를 확인하세요.':'Check the receipt number.',
    '거래를 처리할 수 없습니다.':'The trade could not be processed.','거래 영수증을 확인할 수 없습니다.':'The trade receipt could not be checked.','{} #개':'{} ×#','{} #주 → #주':'{} # → #','펀드 좌수':'Fund units','보유 주식':'Shares held','{} #':'{} #',
    // More refusals
    '이 주식은 상장된 대륙의 은행 지점에서 거래하세요.':'Trade these shares at a bank branch on their listed continent.',
    '다른 대륙의 주식은 통합 거래소에서 거래하세요.':'Trade shares from another continent at a unified exchange.',
    '이동 경로를 확인할 수 없습니다.':'The route could not be checked.',
    '이 화물을 운송하려면 경로에 필요한 무역 면허를 갖춰야 합니다.':'You need the trade licences required to carry these goods on this route.',
    '정착지에서 여정을 계획하세요.':'Plan the journey from a settlement.',
    '목적지가 다른 대륙에 있습니다.':'The destination is on another continent.',
    '목적지까지 갈 수 있는 육로가 없습니다.':'There is no land route to the destination.',
    '전 구간이 도로인 여정에만 보험을 들 수 있습니다.':'Only journeys that follow roads the whole way can be insured.',
    '오솔길에서는 보험에 가입할 수 없습니다.':'No insurance on a trail.',
    '{*}에 먼저 들러 앞으로 갈 길을 확인하세요.':'Stop at {*} first and ask about the road ahead.',
    '대륙을 확인할 수 없습니다.':'The continent could not be found.',
    '해당 대륙에 속한 은행을 선택하세요.':'Choose a bank from this continent.',
    '주식이 속한 국가의 은행을 선택하세요.':'Choose a bank from the country where the share is issued.',
    '이 대륙의 공매도 면허를 이미 보유하고 있습니다.':'You already hold this continent’s short-selling licence.',
    '첫 거래로부터 1년이 지나야 공매도 면허를 살 수 있습니다.':'You can buy a short-selling licence one year after your first trade.',
    '공매도 면허를 사려면 이 은행에 예금이 필요합니다.':'You need a deposit at this bank to buy a short-selling licence.',
    '이 공매도 포지션은 다른 은행이 맡고 있습니다.':'Another bank holds this short position.',
    '이 대륙의 공매도 면허가 필요합니다.':'You need this continent’s short-selling licence.',
    '빌릴 수 있는 주식 수량을 초과했습니다.':'You cannot borrow that many shares.',
    '이 은행의 예금이 공매도 증거금에 부족합니다.':'Your deposit at this bank does not cover the short-sale margin.',
    '이 은행의 예금으로 상환할 주식을 살 수 없습니다.':'Your deposit at this bank cannot pay for the shares to cover the short.',
    '국제은행의 해당 통화 보유액이 부족합니다.':'The international banks hold too little of that currency.',
    '채권은 #부터 거래할 수 있습니다.':'Bonds trade at a face value of # or more.',
    '수확이 끝난 뒤에 시설의 업종을 전환할 수 있습니다.':'You can repurpose the facility after its harvest.',
    '상장 대륙의 은행 지점이나 통합 거래소에서 거래합니다.':'Trade at a bank branch on the listed continent or at a unified exchange.',
    '엔진 연결 대기 중':'Waiting for the game engine','남은 매입 가능 수량은 0개입니다.':'No more can be sold here now.','결과 확인 중입니다. 다시 누르면 영수증만 조회합니다.':'Checking the result. Press again to look up the receipt only.','영수증을 확인할 수 없어 변경을 중단했습니다.':'Stopped: the receipt could not be checked.','이전 요청을 확인했습니다. 상태를 다시 조회하세요.':'The last request was found. Refresh to see it.',
    '다른 명령에 이미 사용된 요청 번호입니다.':'This order number was already used for another action.','매입 영수증을 찾을 수 없습니다.':'The purchase receipt was not found.','취소 기간이 지났거나 이미 취소된 매입입니다.':'It is too late, or the purchase was already cancelled.',
    '매입한 수량이 모두 수레에 있어야 취소할 수 있습니다.':'You can cancel only while all of it is in your cart.','이동 중에만 기다릴 수 있습니다.':'You can wait only on the road.','수레에 상품이 있으면 이동 중에 기다릴 수 없습니다.':'You cannot wait on the road with goods in your cart.',
    '이번 주에는 이미 이동하거나 기다렸습니다.':'You have already moved or waited this week.','국립은행을 이용하려면 회사를 설립하세요.':'Found a company to use the national bank.','은행에서 제공하지 않는 서비스입니다.':'The bank does not offer this.',
    '보유한 은행주 수량을 초과했습니다.':'You do not hold that many bank shares.','보유한 펀드 좌수를 초과했습니다.':'You do not hold that many fund units.','펀드 1좌를 매수하기에 부족한 금액입니다.':'That does not buy one fund unit.',
    '신청한 좌수로는 환매 대금이 발생하지 않습니다.':'That many units would pay out no coins.','현지 가계가 보유한 은행주 수량을 초과했습니다.':'Local households do not hold that many bank shares.','우편은행 주식은 절반까지만 보유할 수 있습니다.':'You can own at most half of the postal bank.',
    '이번 주에는 이곳에서 은행주를 매도할 수 없습니다.':'You cannot sell bank shares here this week.','은행의 대출 여력이 부족합니다.':'The bank does not have enough left to lend.','담보가 부족합니다.':'You do not have enough collateral.','예금 잔액이 부족합니다.':'Your deposit is too small.',
    '공매도 증거금은 인출할 수 없습니다.':'Margin on short sales cannot be withdrawn.','재고와 적재 공간을 확인하세요.':'Check the stock and the room.','환전 금액이 너무 작습니다.':'The amount is too small to exchange.','현재 공시 조정이 비활성화되어 있습니다.':'Adjusting reports is turned off.',
    '금액과 이용 조건을 확인하세요.':'Check the amount and the terms.',
    // Library
    '주간':'Weekly','월간':'Monthly','연간':'Yearly','현지 거래가':'Local trades','지역 비교':'Compare towns','경제 지표':'Economy','기업 공시':'Company reports','신문':'News','연대기':'Chronicle','상단 이동':'Caravans','자료 선택':'Choose a report',
    '주간 거래 요약':'Weekly trade summary','월간 거래 요약':'Monthly trade summary','연간 거래 요약':'Yearly trade summary','아직 열람할 수 있는 기록이 없습니다.':'There is nothing to read yet.',
    '#년 #월':'Year #, month #','#년':'Year #','#년 #분기':'Year #, Q#','#년 연간':'Year #, full year','체결 #건':'# trades','매입 지출 #':'Spent #','판매 수령 #':'Received #','매입 단가 #':'Bought at #','판매 단가 #':'Sold at #',
    '상품 체결 주 기준 · 월은 분기마다 4·4·5주 · 금액은 코인 · 수수료 반영 · 판매 수령액은 이익과 다릅니다.':'By the week of the trade · the months of a quarter have 4, 4 and 5 weeks · amounts in coins, fees included · money received is not profit.',
    '현재 정착지에서 직접 체결한 가격 · 수수료 제외 · 여행 중에는 조회할 수 없습니다.':'The prices of your own trades in this town · before fees · not available on the road.',
    '여행 중에는 마지막으로 확인한 시세만 표시됩니다.':'On the road you see only the last prices you checked.','현재 마을은 실시간 시세, 다른 마을은 마지막으로 확인한 시세입니다.':'Live prices for this town, and the last prices you checked for the others.',
    '{*} 시세 · 지역 비교를 다시 누르면 모든 마을이 표시됩니다.':'Prices in {*} · press Compare towns again to show every town.','보유 기업이 열람할 수 있는 지역별 발표 자료입니다.':'Regional figures that your companies may read.',
    '접촉한 기업의 최신 공개 보고서와 보유 기업의 결산 자료 · 금액 단위는 코인입니다.':'The latest public reports of companies you have dealt with, and the accounts of your own · amounts in coins.',
    '현재 열람 가능한 신문입니다. 논조와 의혹은 각 신문의 보도 내용입니다.':'The papers you can read now. Their tone and their suspicions are their own.','상단이 도착하기 전에 일어난 지역 사건입니다.':'What happened here before your caravan arrived.',
    '지도에서 공개된 이동 경로와 도착 예정일입니다.':'Caravans seen on the map, with the week they are due.','통화 미상':'Unknown currency','거래지 ##':'Town ##','통화 ##':'Currency ##','상품 ##':'Goods ##','기업 ##':'Company ##','보유 기업 ##':'Your company ##','대상 ##':'About ##',
    '대출 # 코인':'Loans # coins','발행 채권 # 코인':'Bonds issued # coins','기록 턴 #':'Turn #','#주차 예정':'due in week #','인구 가중 모형 고용률(만분율)':'Employment, weighted by population (per 10,000)','관측 임금 지급액(주화)':'Wages paid, as observed (coins)','관측 임금 미지급 발생액(주화)':'Wages left unpaid, as observed (coins)',
    '흉작':'Crop failure','광산 고갈':'Mine worked out','도로 개통':'New road','호황':'Boom','정부 결정':'Government decision','계약':'Contract','파산':'Bankruptcy','부정 적발':'Fraud exposed','통계 발표':'Statistics released','위험 신호':'Warning sign','부정 의혹':'Fraud rumour','계약 파기':'Broken contract',
    '관보':'The Gazette','낙관지':'The Optimist','비관지':'The Pessimist','긍정':'good news','부정':'bad news','중립':'neutral',
    // Scenarios
    '첫 장사':'First Venture','주식과 채권':'Shares and Bonds','면허와 해외 무역':'Licences and Trade Abroad','마을에서 산 상품을 팔고 도구 납품 계약을 완수하세요.':'Sell goods bought in a village and deliver an order of tools.','공방의 주가와 국채 이자를 살펴 투자 수익을 올리세요.':'Watch a workshop\'s share price and the interest on state bonds, and make your money grow.',
    '무역 면허를 갖추고 이웃 나라에 장신구를 판매하세요.':'Get your trade licences and sell jewellery in the nation next door.','시나리오 선택':'Choose a scenario','제#장':'Chapter #','시작 자금 #코인':'You start with # coins','첫 장사 시작':'Start chapter 1','주식과 채권 시작':'Start chapter 2','면허와 해외 무역 시작':'Start chapter 3','최근 시나리오 이어하기':'Continue last scenario',
    '납품 계약':'Delivery contract','#주 마감':'due by week #','납품 완료':'Delivered','미납품':'Not delivered','수락함':'Accepted','납품 대기':'waiting for delivery','총 #주':'# weeks in all','최종 결산':'Final accounts','전 목표 달성':'every goal met','미달성 목표 있음':'some goals missed',
    '목표 달성 # / #':'Goals met # / #','#주 달성':'Met in week #','미달성':'Missed','진행 중':'In progress','순이익 #코인':'Net profit # coins','#코인':'# coins','{*} +#코인':'{*} +# coins','상단 소식':'Caravan news','여정의 시작':'How it began','지도로 돌아가기':'Back to the map',
    '시작 자금':'Starting funds','총수입':'Revenue','매입비':'Purchases','여비':'Travel','호위·보험료':'Guards and insurance','손실':'Losses','기타 조정 비용':'Other costs','현금과 예금':'Cash and deposit','순이익':'Net profit','납품 계약 수락':'Accept delivery contract','이 시나리오의 납품 계약을 수락할까요?':'Accept the delivery contract for this scenario?','수락':'Accept',
    // Advice and guide
    '베아트리스':'Beatrice','제나':'Jenna','리나':'Rina','모니카':'Monica','베티':'Betty','보니':'Bonnie','그레타':'Greta','노아':'Noah','카린':'Karin','클로에':'Chloe',
    '상회 대표':'Company head','면허 담당자':'Licensing officer','회계사':'Accountant','경매인':'Auctioneer','은행원':'Bank clerk','창고지기':'Warehouse keeper','공방 주인':'Workshop owner','길잡이':'Pathfinder','증권 중개인':'Stockbroker','길드 접수원':'Guild receptionist',
    '상회의 출자금과 개인 지갑은 따로 관리해요. 설립 전에 본사 위치와 출자금을 확인하세요.':'Company money and your own purse are kept apart. Before you found a company, check where its head office will be and how much you put in.',
    '품목 면허와 국외 운송용 교역 면허는 용도가 달라요. 출발 전에 목적지의 조건부터 확인하세요.':'A goods licence is for restricted goods; a trade licence lets you carry goods abroad. Check what your destination asks for before you set out.',
    '매도액 전체가 이익은 아니에요. 매입 원가와 수수료, 여비까지 함께 확인하세요.':'What you are paid is not all profit. Count what the goods cost you, the fees and the travel too.',
    '입찰만으로 소유권이 넘어오지는 않아요. 현지 경매의 최소 금액과 내 입찰액부터 비교하세요.':'A bid alone does not make it yours. Start by comparing the lowest bid allowed here with your own.',
    '예금에 공매도 증거금이 포함될 수 있어요. 인출 전에 예금과 대출 상환액을 확인하세요.':'Part of your deposit may be margin for a short sale. Check your deposit and your loan payments before you take money out.',
    '수레와 창고 사이에서 옮길 때는 빈 공간이 중요해요. 실제로 옮긴 수량은 장부에서 확인하세요.':'Free space matters when you move goods between cart and warehouse. The ledger shows how much really moved.',
    '시설을 고르면 운영 방식과 의뢰 게시 여부를 바꿀 수 있어요. 운영비 입금과 확장은 현지에서 가능해요.':'Choose a business to change how it is run and whether it posts requests. To pay money in or expand it, you have to be there.',
    '목적지까지 몇 주가 걸리는지 확인하세요. 지도에서 견적을 내면 첫 구간에 필요한 비용을 볼 수 있어요.':'Check how many weeks the trip takes. Get a quote on the map to see what the first leg costs.',
    '거래소에 나온 수량과 보유 수량을 구분하세요. 표시된 단가는 체결을 보장하지 않아요.':'Shares for sale and shares you hold are two different numbers. And a listed price is no promise of a trade.',
    '의뢰를 수락하면 한 주가 흘러요. 마감 주와 이동 시간을 확인하고 보증금을 준비하세요.':'Accepting a request takes a week. Check the deadline and travel time, and have the security deposit ready.',
    '마지막 결산에서 비용과 수익을 대조해 보세요.':'Compare your costs and your income in the final accounts.','수락한 계약의 목적지와 마감 주를 먼저 확인하세요.':'First check where your contract must be delivered, and by which week.','목표에 표시된 기간은 세계 주차와 별도로 계산해요.':'The weeks in the goals are counted apart from the world\'s weeks.',
    '이동이 끝날 때까지 #회 남았어요.':'# weeks of travel left.','거래 요약에서 매입 지출과 판매 수령액을 따로 볼 수 있어요.':'The trade summary shows what you spent and what you received separately.','현지 현금 # 코인':'Local cash # coins',
    '첫 거래를 준비하려면':'Your first trade','월드맵에서 현재지 들어가기를 누르고 시장을 여세요. 상품을 골라 한 개부터 가격과 수수료를 확인해 보세요.':'Press Enter town on the world map and open the market. Pick a product and check the price and the fee, starting with a single unit.','견적만 확인하고 취소하면 자금은 그대로예요.':'If you only look at the preview and cancel, you spend nothing.',
    '이익을 확인하려면':'Your profit','매입한 상품은 매입 수요가 있는 시장에서 팔 수 있어요. 가격표에 적힌 시세와 실제 주문 견적을 비교해 보세요.':'Sell where someone is buying your goods. Compare the listed price with your order preview.','거래 장부에서 매입비와 운송비를 함께 확인하세요. 판매 수령액 전체가 이익은 아니에요.':'The ledger shows what goods and travel cost. What you are paid is not all profit.',
    '의뢰를 마치려면':'Finishing a request','납품 의뢰에서 목적지와 기한을 먼저 살펴보세요. 수락할 때 보증금이 필요해요.':'Under Requests, check the destination and deadline first. Accepting needs a security deposit.','필요한 등급과 수량을 수레에 싣고 마감 전에 도착하세요. 경로가 여러 구간이면 매번 다음 길을 선택하세요.':'Bring the right grade and quantity before the deadline. On a long route, choose each next leg.',
    '상회와 자금을 관리하려면':'Company and money','개인 지갑, 은행 예금, 상회 자금은 따로 관리해요. 업무·금융의 자산·부채에서 내역을 확인하세요.':'Your purse, deposit and company cash are kept apart. See Services, Assets and debts.','대상 목록이 비었다면 해당 업무의 이용 조건을 확인하세요. 공매도에는 거래 이력과 증거금이 필요해요.':'If a list is empty, check its conditions. Short selling needs a trading record and margin.',
    '기록을 남기려면':'Saving your game','일반 자유·대형 자유·시나리오에 한 칸씩 있어요. 모든 장이 한 칸을 공유해요.':'Free Mode, Large World and Scenarios have one save slot each. All the chapters share one slot.',
    // People: roles and records
    '주민에게 인사하기':'Say hello','구직자 면담':'Meet job seeker','지역 기록 보기':'Read record','이번 주에 만날 사람이 없습니다.':'There is nobody to meet this week.','지역 기록':'Local record','첫 상행 안내':'First-journey guidance','현지 소개':'Local introduction','역참 행선표':'Post station schedule','관할 공문':'Official notice','기명 자료':'Signed papers','왕실':'Royal court','영지':'Domain',
    '첫 상행에서만 길잡이':'Guides you on your first journey only','길드 창구와 중개 기록':'Guild desk and brokerage records','빵 매대의 당사자':'Runs the bread stall','계곡의 여관을 방문했을 때만 지역 소식':'Local news, only when you visit the inn in the valley','강변 장터에서 본인이 만든 옷을 내놓을 때':'When selling clothes of her own making at the riverside market',
    '해안 마을에서 어획물을 내놓은 당사자일 때':'When selling her own catch in the coastal village','전시 중인 유물의 배경':'The story behind the relics on show','예금·인출':'Deposits and withdrawals','증권·공매도·공개 공시 해설':'Explains securities, short selling and public reports','분지의 상인에게 환전 안내':'Advises traders in the hollow on changing money','환전 가능한 창구에서만 응대':'only at a desk that changes money','대출 심사·상환':'Loan checks and repayment','경매 진행':'Runs the auctions',
    '황야를 건너는 상인의 보험 상담':'Insurance advice for traders crossing the moor','실제 계약이 있을 때만 사고 접수':'takes claims only on a policy in force','분지에서 만나는 도매상':'A wholesaler met in the hollow','거래 당사자일 때만 견적':'quotes only for her own deals','구릉의 위탁상':'A consignment dealer in the hills','본인에게 맡긴 물품만 회수 상담':'advises on taking back only goods left with her',
    '강변 역참에서 근무 중일 때만 출발 운임을 안내':'Quotes departure fares only while on duty at the riverside post station','갈베렌 분지에서 자기 기업의 거래 상대일 때만 접견':'Receives only those who trade with her company, in Galveren Hollow','실제로 만난 교역 상대':'A trader you have really met','왕실 의전과 청원 전달':'Court ceremony and the passing on of petitions','품목·무역 면허':'Goods and trade licences','세금·통행세 근거':'The rules for taxes and tolls',
    '공표 통계':'Published statistics','학회 교육·지표 해설':'Society lessons and an explanation of the figures','시내 일반 취재':'General reporting in town','팔라반 해안 방문 시 해안 취재':'coastal reporting when visiting the coast at Fallaban','방파제가 확인된 장면에서만 방파제 언급':'mentions the breakwater only where there is one','시장 시황':'Market conditions','발행·정정':'Publishing and corrections','서신 전달만':'Delivers letters only',
    '계약된 호위·경비 상담':'Advice on guards and escorts under contract','평야와 구릉이 맞닿은 밭에서 농산물 상담':'Farm produce advice, in the fields where plain meets hills','산지의 광산 감독':'A mine overseer in the mountains','담당 광산 확인 시에만 갱내 상담':'talks about the tunnels only for her own mine','구릉 마을의 공방주':'A workshop owner in a hill village','본인 공방이 확인될 때만 시설 상담':'talks about businesses only for her own workshop',
    '왕실 알현·국가 명의 서신':'Royal audiences and letters in the nation\'s name','지역 청원·영주 접견':'Local petitions and audiences with the ruler',
    // Refusals of the session and the save file
    '마을을 확인하세요.':'Check the town.','이곳에서는 인사할 수 없습니다.':'You cannot greet anyone here.','만료되거나 중복된 요청입니다.':'This request is out of date or was sent twice.','시장 정보가 변경되었습니다.':'The market has changed.','거래 방향을 확인하세요.':'Choose to buy or to sell.','품목과 수량을 확인하세요.':'Check the goods and the quantity.','수량을 확인하세요.':'Check the quantity.',
    '매입 취소는 영수증 전체에만 적용됩니다.':'You can cancel only the whole receipt.','이동이 끝난 뒤 이용하세요.':'Available when your journey is over.','장부를 확인하세요.':'Check the ledger.','계약을 선택하세요.':'Choose a contract.','계약을 수락할 수 없습니다.':'The contract cannot be accepted.','지원하지 않는 요청입니다.':'This request is not supported.','게임을 먼저 시작하세요.':'Start a game first.',
    '경로 정보를 확인하세요.':'Check the route.','현재 위치와 경로가 맞지 않습니다.':'The route does not start where you are.','시나리오를 선택하세요.':'Choose a scenario.','종료된 시나리오입니다.':'This scenario is over.','시나리오 기록이 손상됐거나 현재 데이터와 맞지 않습니다.':'The scenario save is damaged or does not match this version.','시나리오를 저장할 수 없습니다.':'The scenario could not be saved.','시나리오에서는 대기할 수 없습니다.':'You cannot wait in a scenario.',
    '저장 형식이나 데이터가 맞지 않습니다.':'The save format or data does not match.','저장 파일을 읽거나 쓸 수 없습니다.':'The save file could not be read or written.','한 주를 진행할 수 없습니다.':'The week could not be advanced.','진행한 주를 확인할 수 없습니다.':'The new week could not be checked.','목적지와 호위·보험 선택을 확인해 주세요.':'Check your destination, guards and insurance.','이동 비용을 확인할 수 없습니다.':'The travel cost could not be checked.',
    '실제 출발 내역이 견적과 일치하지 않습니다.':'The departure did not match the quote.','세션이 중단되었습니다.':'The game has stopped.','요청을 처리할 수 없습니다.':'The request could not be processed.','화면 크기를 선택하세요.':'Choose a window size.',
    // Refusals
    '수량은 1 이상의 정수로 입력하세요.':'Enter a whole number of 1 or more.','사업 명령의 입력값을 확인하세요.':'Check your entries.','의뢰 번호를 확인하세요.':'Check the delivery request number.','현재 수락할 수 없는 의뢰입니다.':'This request cannot be accepted now.','위치 미확인':'Unknown place',
    '의뢰 처리 중 오류가 발생했습니다.':'The delivery request failed.','의뢰 수락 결과를 확인할 수 없습니다.':'It could not be checked whether the request was accepted.','사업 명령 처리 중 오류가 발생했습니다.':'The action failed.','광업권 발급 내역을 확인할 수 없습니다.':'The mining right could not be checked.','창고 이동량을 확인할 수 없습니다.':'The amount moved could not be checked.','사업 명령 처리 결과를 확인할 수 없습니다.':'The result of the action could not be checked.',
    '아직 도착하지 않았습니다.':'You have not arrived yet.','수량을 1개 이상 입력하세요.':'Enter a quantity of 1 or more.','이 시장에서는 해당 상품을 거래하지 않습니다.':'This market does not trade that.','이동 중에는 이용할 수 없습니다.':'Not available on the road.',
    '이 나라에서 해당 상품을 판매하려면 허가가 필요합니다.':'You need a permit to sell that here.','수레에 적재 공간이 부족합니다.':'There is not enough room in your cart.','사용 가능한 자금이 부족합니다.':'You do not have enough money.','이용 가능한 재고가 없습니다.':'There is no stock.',
    '이 상품을 매입하려는 사람이 없습니다.':'Nobody wants to buy this.','현지 매입 한도에 도달했습니다.':'Local buyers want no more.','현지 매입 한도에 도달했습니다. 남은 매입 가능 수량은 0개입니다.':'Local buyers want no more.','요청이 거절되었습니다.':'The request was refused.',
    '이번 주에는 이 주식을 살 자금이 있는 매수자가 없습니다.':'Nobody can pay for a share this week.',
    '주식 매도 결과를 확인할 수 없습니다.':'The share sale result could not be verified.',
    '출발할 수 없습니다. 직행 경로, 적재량, 허가와 통화별 잔액을 확인하세요.':'You cannot set out. Check the direct route, cargo, permits and your cash in each currency.','보유량과 판매 허가, 현지 매입 수요를 확인하세요.':'Check your goods, permits and local buyers.','재고와 보유금, 적재량을 확인하세요.':'Check the stock, your cash and your cart.',
    '응답 대기 시간이 지났습니다.':'The game did not answer in time.','응답을 확인할 수 없습니다.':'The answer could not be read.','이전 요청을 처리하고 있습니다.':'Still working on the last request.','이전 버전의 저장 기록은 열 수 없습니다. 파일은 그대로 보관됩니다.':'Saves from older versions cannot be opened. The file is kept.'
  }
  Object.assign(table,{
    '이번 주에 매입한 #개 전체 취소 시 환불액은 #입니다.':'Cancel the # units bought this week for a refund of #.',
    '금액을 확인하세요.':'Check the amount.','로비 비용':'Lobbying cost','입찰액':'Bid','조정액':'Adjustment',
    '국제은행에서 현지 통화와 교환합니다. 환산액 #당 수수료 #':'Exchange for the local currency at an international bank. The fee is # per # converted.',
    '상품 체결 주 기준 · 월은 분기마다 4·4·5주 · 수수료 반영 · 판매 수령액은 이익과 다릅니다.':'By trade week · the months of a quarter have 4, 4 and 5 weeks · fees included · money received is not profit.',
    '접촉한 기업의 최신 공개 보고서와 보유 기업의 결산 자료.':'The latest public reports of companies you have dealt with, and the accounts of your own.',
    '관측 임금 지급액':'Wages paid, as observed','관측 임금 미지급 발생액':'Wages left unpaid, as observed',
    '신청한 좌수로는 환매 대금이 발생하지 않습니다.':'That many units would pay out nothing.'
  })
  // The old templates still translate legacy wire labels. Formatted amounts supply their own units.
  const swapped=new Set(['#코인 × #개','# × #개',
    '국제은행에서 현지 통화와 교환합니다. 환산액 #당 수수료 #'])
  for(const [key,value] of Object.entries(table)){
    const display=key.replace(/(#|\{\}) ?코인/g,'$1')
    if(display!==key && display!=='#' && display!=='{}' && !Object.hasOwn(table,display))
      table[display]=value.replace(/(#|\{\}) coins?\b/g,'$1')
  }
  // {} stays inside one piece: it never runs over a joint or into the next sentence.
  const numeric='[+-]?[\\d,]+(?:\\.\\d+)?'
  const goldSilver=`${numeric}(?: ?(?:골드|gold)(?: ${numeric} ?(?:실버|silver))?| ?(?:실버|silver))?`
  const koreanAmount=new RegExp(`^${numeric}(?: ?골드(?: ${numeric} ?실버)?| ?실버)$`)
  const patterns=Object.keys(table).filter(k=>/#|\{\*?\}/.test(k))
    .sort((a,b)=>b.replace(/#|\{\*?\}/g,'').length-a.replace(/#|\{\*?\}/g,'').length)
    .map(k=>[k,RegExp('^'+k.replace(/[.*+?^$()|[\]\\]/g,'\\$&').replaceAll('##','(#\\d+)').replace(/(?<!\()#/g,`(${goldSilver})`).replaceAll('{\\*}','(.+?)').replaceAll('{}','((?:(?! · | / |\\. ).)+?)')+'$')])
  const korean=/[가-힣]/
  function translate(text){
    if(!korean.test(text))return text
    if(koreanAmount.test(text))return text.replace(/ ?골드/,' gold').replace(/ ?실버/,' silver')
    if(Object.hasOwn(table,text))return table[text]
    for(const [key,pattern] of patterns){
      const found=pattern.exec(text)?.slice(1)
      if(!found)continue
      if(swapped.has(key))found.reverse()
      return table[key].replace(/##|#|\{\*?\}/g,()=>translate(found.shift())).replace(/(?<![\d,.])1 (coin|unit|week|leg|place|kind|share|plot|choice|item|trade|direct destination)s\b/g,'1 $1')
    }
    for(const mark of [' · ',' / '])
      if(text.includes(mark))return text.split(mark).map(translate).join(mark)
    return text
  }
  function whole(raw){
    const text=raw.replace(/\s+/g,' ').trim()
    // Keep the joints: ' · ' may start or end a piece that sits beside an element.
    const [,start,body,end]=/^((?:[·/✓] )?)(.*?)((?: [·/])?)$/.exec(text)
    return /^\s*/.exec(raw)[0]+start+translate(body)+end+/\s*$/.exec(raw)[0]
  }
  window.translateEnglish=whole
  function draw(node){
    if(node.nodeType===3){
      if(korean.test(node.data)){const next=whole(node.data);if(next!==node.data)node.data=next}
      return
    }
    if(node.nodeType!==1)return
    for(const name of ['placeholder','aria-label','title','alt']){
      const value=node.getAttribute(name)
      if(value&&korean.test(value)){const next=whole(value);if(next!==value)node.setAttribute(name,next)}
    }
    node.childNodes.forEach(draw)
  }
  // Runs before the browser paints, so Korean never flashes.
  new MutationObserver(list=>{for(const m of list)m.type==='childList'?m.addedNodes.forEach(draw):draw(m.target)})
    .observe(document.documentElement,{subtree:true,childList:true,characterData:true})
  draw(document.body)
})()
