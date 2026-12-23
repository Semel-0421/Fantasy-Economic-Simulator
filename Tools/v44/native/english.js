// English for the trade-loop screens. Korean stays the source text; this only rewrites what is drawn.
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
    '선택하세요':'Choose','전체 화면':'Full screen','언어':'Language','영어 · 교역 화면만':'English · trade screens only','한국어':'Korean',
    'Tab 이동':'Tab move','Enter 선택':'Enter select','Esc 복귀':'Esc back',
    'F1 상담':'F1 Advice','F2 자료실':'F2 Library','F3 길잡이':'F3 Guide','F10 설정':'F10 Settings',
    '화면 크기를 적용했습니다.':'Window size applied.','화면 크기를 적용하지 못했습니다.':'The window size could not be applied.',
    '다음에 게임을 켤 때 적용됩니다.':'Applies the next time you start the game.',
    '닫기':'Close','취소':'Cancel','이전':'Prev','다음':'Next','돌아가기':'Back',
    // Bars
    '목표':'Goals','출발지':'From','#주차':'Week #','세계 #주차':'World week #','현금 # 코인':'Cash # coins','새로고침':'Refresh','업무·금융':'Services',
    '상회':'Company','진행 계약':'Contract','납품 의뢰':'Requests','한 주 진행':'Next week','저장':'Save','이동 중':'On the road',
    '현재지 들어가기':'Enter town','축소':'Zoom out','확대':'Zoom in','현 위치':'Here','월드맵':'World map','마을·도시':'Town',
    '거래 장부':'Ledger','자료실':'Library','상담':'Advice','설정':'Settings','처음으로':'Title',
    '업무·금융에서 국제은행 환전':'Exchange money under Services','항구 선박 매매':'buy ships in ports','교역로 약도 · 목적지 선택으로 항로 확인':'Pick a destination',
    '경로를 유지합니다.':'Route kept.','경로 안내를 종료했습니다.':'Route guidance ended.',
    // Market and receipts
    '매도':'Sell','매입':'Buy','시장 시세':'Market prices','코인':'coins','보유품':'your goods','상품':'Goods','시장가':'Price','재고':'Stock','보유량':'Held','품절':'Sold out',
    '하급':'Low','중급':'Medium','상급':'High','최상급':'Finest','상품 이름 검색':'Search goods','상품 · 납품처 검색':'Search goods or towns','시설 · 위치 검색':'Search businesses or towns','재고 있는 상품만':'In stock only','정렬 기준':'Sort by','#건':'# found','조건에 맞는 항목이 없습니다.':'Nothing matches.','수레에 보유한 상품이 없습니다.':'There are no goods in your cart.',
    '매도 주문':'Sell order','매입 주문':'Buy order','현금 부족분은 예금으로 결제':'Pay any shortfall from my deposit','거래 조건 확인 중…':'Checking the market…',
    '수량':'Quantity','미리보기':'Preview','거래할 상품이 없습니다.':'Nothing to trade.','최근 주문':'Latest order','아직 주문한 상품이 없습니다.':'No orders yet.',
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
    '매도 결과를 장부에서 확인하세요.':'Sold. See the ledger for details.','장부에서 주문 결과를 확인하세요.':'Bought. See the ledger for details.',
    '매입을 취소했습니다.':'Purchase cancelled.','저장했습니다.':'Game saved.','저장 기록을 불러왔습니다.':'Game loaded.','대형 저장 기록을 불러왔습니다.':'Large game loaded.',
    '이번 주 거래':'this week','마감':'Closed','취소 완료':'Cancelled','확인 필요':'Check','주문 / 체결':'Ordered / traded','#개 / #개':'# / #','체결 내역':'Trades','거래 금액':'Amount','수수료':'Fee','세금':'Tax',
    '순액':'Net','예금 변동':'Deposit change','취득 원가':'Cost basis','영수증 ##':'Receipt ##','전체 매입 취소':'Cancel whole purchase',
    '이번 주에 매입한 #개 전체 취소 시 #코인을 돌려받습니다.':'Cancel all # units bought this week and get # coins back.',
    '이 영수증을 확인할 수 없습니다. 거래 장부의 기록은 유지됩니다.':'This receipt is not available. The ledger entry remains.','영수증 조회에 실패했습니다. 다시 시도해 주세요.':'The receipt could not be read. Try again.',
    '## {*} #개 매입 취소':'Cancel ## {*} ×#','주문 주':'Order week','결과 주':'Result week','구분':'Type','주문량':'Ordered','체결량':'Traded','거래액':'Amount','잔액':'Cash','영수증':'Receipt','취소됨':'Cancelled','# (세금 포함)':'# (with tax)',
    '거래 내역이 없습니다.':'No trades yet.','이동 · 계약 · 상회 · 금융':'Travel, contracts, company and finance','처리 주':'Week','내역':'Details','처리 후 현지 현금':'Local cash after',
    '매입 취소 ##':'Purchase cancelled ##','환불 # 코인':'refund # coins',
    // Weeks and saving
    '이번 주에는 이동하지 않습니다. 도착 예정일이 #주차로 늦춰집니다.':'You stay put this week. Arrival moves to week #.','한 주 대기':'Wait a week','대기 확정':'Wait',
    '#주차를 마칩니다. 이동과 납품, 계약 기한이 처리됩니다.':'Week # ends. Travel, deliveries and deadlines are settled.','진행 확정':'End week',
    '처음으로 돌아갈까요?':'Return to the title?','저장하지 않은 진행 내역은 사라집니다.':'Unsaved progress will be lost.',
    '저장 기록을 덮어쓸까요?':'Overwrite the saved game?','덮어쓰기':'Overwrite','통합판 일반 자유 기록이 교체됩니다.':'Your Free Mode save will be replaced.',
    '통합판 대형 자유 기록이 교체됩니다.':'Your Large World save will be replaced.','통합판 시나리오 기록이 교체됩니다.':'Your scenario save will be replaced.',
    '저장 칸을 확인할 수 없어 저장하지 않았습니다.':'Not saved: the save slot could not be checked.','처리 중…':'Working…','요청을 처리하지 못했습니다.':'The request failed.',
    '5대륙을 준비하고 있습니다. 잠시 기다려 주세요…':'Preparing five continents. Please wait…','저장한 진행 내역을 복원하고 있습니다…':'Restoring your game…','지형과 교역로를 배치하고 있습니다…':'Laying out land and trade routes…',
    // Travel
    '이동 경로':'Your route','출발':'Start','경유지 도착':'Stop reached','최종 목적지 · {}':'To {}','최종 목적지에 도착했습니다.':'You have arrived.','현재 위치와 맞지 않아 경로 안내를 종료했습니다.':'Route guidance ended: you left the route.',
    '이동 중 → {}':'On the road → {}','다음 구간 → {}':'Next leg → {}','첫 구간 → {}':'First leg → {}','첫 구간':'First leg','다음 #':'Next #','남은 전체 # 코인':'total # coins','예상액 미확인':'cost unknown',
    '최소 구간':'Fewest legs','최단 시간':'Fastest','최저 비용':'Cheapest','기존 경로':'Kept route','#구간':'# legs','#주':'# weeks','{} 환산':'In {} coins','현재 화물·선박·환율 기준':'for your current cargo and ship','기본 운임':'Base fare',
    '기존 경로 유지':'Route kept','비용 재조회 필요':'check costs again','경로 비교 불가':'No comparison','최소 구간 표시 중':'showing the fewest legs','경로 비교':'Compare routes','이동 구간':'Legs',
    '기본 # 코인':'Base # coins','{} # 코인':'{} # coins','도로':'Road','산길':'Mountain path','강':'River','바다':'Sea','경로 없음':'No route',
    '정착지 정보':'Town info','시세':'Prices','시세 미확인':'Prices unknown','실시간':'live','#주 전':'# weeks ago','#주차 관측':'seen in week #',
    '#주 남음':'# weeks left','#주차 처리 후 도착':'Arrives after week #','한 주 이동':'Travel on','호위':'Guards','보험':'Insurance',
    '뱃삯·통행료·선택 비용 포함':'Includes passage, tolls and options','한 구간씩 출발합니다.':'you travel one leg at a time.','비용 재계산':'Recalculate','경로 변경 적용':'Use this route','경로 유지':'Keep route','안내 종료':'End guidance','목적지 찾기':'Find a town','장부 닫기':'Close','출발 견적':'Quote',
    '화물을 실은 상태에서는 대기할 수 없습니다.':'You cannot wait with cargo on board.','이번 주에는 이미 이동 또는 대기를 선택했습니다.':'You already moved or waited this week.',
    '이동 견적':'Travel quote','{} → {}':'{} → {}','기본 소요 시간':'Travel time','도착 처리':'Arrival','뱃삯':'Passage','출발 비용 소계':'Departure cost','통행료 (통행증)':'Toll (travel pass)','{} 지불 합계':'Total in {}','예상 잔액 # 코인':'Leaves # coins','부족 # 코인':'Short by # coins',
    '출발지 지갑':'Cash here','통행증 지갑':'Cash for the pass','지불 합계에 통행료가 포함됩니다. 구매한 통행증은 환불되지 않습니다.':'The total includes the toll. Travel passes are not refunded.','출발하면 한 주가 진행됩니다.':'Setting out takes one week.','출발 확정':'Set out',
    '화물을 반출하려면 교역 면허가 필요합니다.':'You need a trade licence to take cargo out.','이동 비용을 낼 잔액이 부족합니다.':'You cannot afford this trip.','적재량과 출발 조건을 확인하세요.':'Check your cargo and the departure rules.',
    '출발 비용 #':'cost #','통행증 #':'pass #','이동 중 한 주 대기':'Waited a week on the road','도착':'Arrived','현금 손실 #':'cash lost #','화물 손실 #':'cargo lost #','손실 없음 #':'no loss','보상 #':'compensation #','계약 종료 ##':'contract ended ##',
    // Map
    '도시':'City','마을':'Village','지방':'Region','국가':'Nation','대륙':'Continent','{} ##':'{} ##','항구':'Port','국제은행':'Intl. bank','국립은행':'National bank','시장':'Market','길드':'Guild','토지':'Land','목적지':'To','의뢰':'Request','납품처':'Delivery',
    '아우렐리아':'Aurelia','보레알리스':'Borealis','{} 왕국':'{} Kingdom','국경':'Border','지역 경계':'Region','육로':'Land','해로':'Sea','선택 경로':'Route','시장 들어가기':'Enter market','현지 인물':'People','현지 상장 시설':'Listed businesses','상장된 시설이 없습니다.':'No listed businesses.','제#호':'No. #',
    '바닷길 연결':'sea routes','직행 목적지 #곳':'# direct destinations','경로 개략도':'route sketch','지형 생성 실패':'Terrain failed','경로 개략도 표시 중':'showing the route sketch','경로 계속 · {}':'Continue to {}','목적지 검색':'Search towns','지명 · 번호 · 특산품 · 시설 · 인물':'Name, goods, person','특산품':'Specialities','시설':'Business',
    '공개 시설':'Public places','담당 NPC':'Person','직업':'job','초기화':'Clear','모든 조건 일치':'all filters match','상장 조회 실패':'listing unavailable','#곳':'# places','검색 결과가 없습니다.':'No results.',
    '해안':'Coast','숲':'Forest','구릉':'Hills','산악':'Mountains','목초지':'Pasture','평원':'Plains','에테르 광맥':'Aether vein','담당 인물':'People in charge','지정된 특산품 없음':'No specialities','{} (보유)':'{} (yours)','{} (회수 대상)':'{} (reclaimable)','{} (매물)':'{} (for sale)','상장':'listed','상장 목록 조회 실패':'Listing unavailable','시설 정보 미확인':'No known places','관측 상품 가격':'Seen prices','소속 미확인':'Unknown nation','지형 미확인':'Unknown terrain','특산품 미확인':'Unknown specialities','인물 배치 미확인':'Unknown people','확인한 시세가 없습니다.':'No prices seen yet.','그 밖의 시설은 현지에서 확인하세요.':'Visit to see other places.','배치된 지역 대표 없음':'No local representative','지역 대표':'Local representative','주민':'Resident','구직자':'Job seeker','관할 기록':'Records',
    // Requests
    '잔여량':'Left','개당 보수':'Pay each','기한':'Due','기한 부족':'Too late','현재 조회할 수 있는 의뢰가 없습니다.':'There are no requests right now.','진행 중인 계약':'Current contract','의뢰 조건':'Request terms','의뢰 #':'Request #','의뢰인':'Client','정착지':'Town','거리':'Distance',
    '최소 등급':'Lowest grade','미확인':'Unknown','수레 보유량':'In your cart','이 계약이 끝나야 다음 의뢰를 받을 수 있습니다.':'Finish this contract before you take another request.','이동 중에는 수락할 수 없습니다.':'You cannot accept on the road.',
    '수락 가능한 의뢰가 없습니다.':'There is no request to accept.','납품처 지도':'Show on map','#개':'# units','보증금':'Bond','납품 기한':'Deliver','#주차까지':'By week #',
    '지금 수락하면 빨라도 #주차에 납품합니다. 보증금을 잃을 수 있습니다.':'if you accept now, you deliver in week # at the earliest. You may lose your bond.','기한 경과':'Past due','계약 정산 대기 중':'waiting for settlement','이번 주 마감':'Due this week',
    '납품하지 못하면 보증금을 잃을 수 있습니다.':'you may lose your bond if you do not deliver.','기한 안에 납품처에서 계약 수량을 모두 갖추면 주간 처리 때 자동 납품을 시도합니다.':'Be at the delivery town with the full quantity in time, and it is delivered when the week ends.',
    '계약 조건':'Contract terms','수락하면 한 주가 진행되며 임의 취소할 수 없습니다.':'Accepting takes one week and cannot be undone.','계약 수락':'Accept contract','그래도 수락':'Accept anyway','{} #개 계약':'{} ×# contracted','보증금 #':'bond #',
    '이동 중에는 의뢰를 받을 수 없습니다.':'You cannot take requests on the road.','이미 진행 중인 계약이 있습니다.':'You already have a contract.','남은 의뢰 수량을 초과했습니다.':'The request does not need that many.',
    '의뢰를 수락할 수 없습니다. 보증금과 현금을 확인하세요.':'You cannot accept this request. Check the bond and your cash.',
    // Company
    '상회 개요':'Overview','보유 시설 #':'Owned #','현지 매물 #':'For sale here #','회수 #':'Reclaim #','개인 상인':'Independent trader','현재 거점에 본사를 세우면 보유 시설이 상회에 편입됩니다.':'Set up a head office here and your businesses join the company.','본사':'Head office',
    '상회 자금':'Company cash','개인 현금':'Your cash','보유 시설':'Businesses owned','수레 화물':'Cart','#종':'# kinds','시설을 선택하면 운영 자금과 창고 재고를 확인할 수 있습니다.':'Choose a business to see its cash and warehouse stock.','위치':'Town','단계':'Level','운영비':'Cash',
    '품목 수':'Kinds','요구액':'Asking price','미공개':'not public','보유한 시설이 없습니다.':'You own no businesses.','이곳에는 매입 후보가 없습니다.':'Nothing is for sale here.','상회 운영':'Run the company','시설 관리':'Business','업무':'Action','상회 설립':'Found a company',
    '시설 매입':'Buy business','운영 자금':'Business cash','운영 방식':'Management','납품 의뢰 게시':'Post requests','시설 확장':'Expand business','광업권 구매·갱신':'Buy or renew mining right','업종 전환':'Change trade','창고 입출고':'Move cargo','교역':'Trade','농업':'Farming',
    '공업':'Industry','금융':'Finance','직접 관리':'Run by you','자동 관리':'Runs itself','방식 미확인':'Management unknown','주력 분야':'Main field','출자금':'Investment','출자금은 개인 지갑에서 상회로 이전됩니다.':'The investment moves from your cash to the company.',
    '매도 조건은 확인 시 심사합니다.':'the terms are checked when you preview.','방향':'Direction','시설에 입금':'Pay in','시설에서 인출':'Take out','금액':'Amount','납부할 세금을 제외한 금액만 인출할 수 있습니다.':'You can take out only what is not owed in tax.','변경할 방식':'New management',
    '게시 여부':'Posting','허용':'On','중단':'Off','유효 기간이 1년 이하로 남으면 갱신할 수 있습니다. 수수료는 현지 개인 지갑에서 지불합니다.':'You can renew in the last year. The fee comes from your local cash.','한 단계 확장합니다. 필요한 비용을 확인하세요.':'Adds one level. Check the cost first.',
    '새 업종':'New trade','파산 후 인수한 시설에서 입지에 맞는 업종을 선택하세요.':'For a business bought after bankruptcy: choose a trade that suits the place.','회수 기간에는 출고만 가능합니다.':'You can only take goods out while reclaiming.','수레':'Cart','창고':'Warehouse',
    '보유 상품':'Goods','요청 수량':'Quantity','창고가 비어 있습니다.':'The warehouse is empty.','수레가 비어 있습니다.':'Your cart is empty.','재고와 적재 한도에 따라 일부만 옮겨질 수 있습니다.':'Only part may move if stock or room runs short.','의뢰 허용':'Requests on','의뢰 중단':'Requests off',
    '창고 #종':'Warehouse: # kinds','광업권 없음':'No mining right','광업권 #주차에 만료':'Mining right expired in week #','광업권 #주차까지 유효':'Mining right valid through week #','입출고와 자금 이동은 현지에서 가능합니다.':'Go there to move goods or cash.',
    '창고가 있는 거점으로 이동하세요.':'Travel to the town with the warehouse.','보유 시설이나 현지 매물을 선택하세요.':'Choose a business you own or one for sale.','상회 업무 확인':'Confirm company action','현재 현금':'Cash now','예상 잔액':'Expected cash',
    '이번 주에 바로 처리합니다.':'Done at once, this week.','확정하면 한 주가 진행됩니다. 주간 정산으로 최종 잔액과 재고가 달라질 수 있습니다.':'Confirming takes one week. The weekly settlement can change your final cash and stock.','즉시 이동':'Move now',
    '확정 후 다음 주로':'Confirm and go to next week','출자 # 코인':'invested # coins','인출 # 코인':'took out # coins','입금 # 코인':'paid in # coins','갱신':'renewal','신규':'new','#주차까지 유효':'valid through week #','입고 {}':'Stored {}','출고 {}':'Took out {}','요청 #개':'# units asked','실제 #개':'# units moved',
    '업무를 선택하세요.':'Choose an action.','창고에 적재 공간이 부족합니다.':'There is no room in the warehouse.','해당 마을에서만 이용할 수 있습니다.':'You must be in that town.','이 시나리오에서는 이용할 수 없습니다.':'Not available in this scenario.',
    '지금은 이번 주 명령을 입력할 수 없습니다.':'You cannot act this week right now.','대기 중인 명령이 있어 즉시 거래할 수 없습니다.':'Another order is still waiting.','주간 정산 때 실행되는 명령입니다.':'This runs when the week ends.','보유 현금이 부족합니다.':'You do not have enough cash.',
    '옮길 화물이 없거나 적재 공간이 부족합니다.':'There is nothing to move, or no room.','가동 중인 솔리스·아르젠 광산에서만 광업권이 필요합니다.':'Only a working solith or argen mine needs a mining right.','이 지역에는 광업권을 발급할 국가가 없습니다.':'No nation grants mining rights here.',
    '광업권 만료까지 1년 넘게 남았습니다. 마지막 1년 동안 갱신할 수 있습니다.':'The right has more than a year left. You can renew in its last year.','더 이상 확장할 수 없는 시설입니다.':'This business cannot grow further.','업종을 전환할 수 없는 시설입니다.':'This business cannot change its trade.',
    '이곳에는 해당 업종을 설치할 수 없습니다.':'That trade is not possible here.','판매자가 현지에서 대금을 받을 수 없습니다.':'The seller cannot be paid here.','기존 운영자의 미정산 내역으로 매입할 수 없습니다.':'The current owner must settle their bills first.',
    '이미 회사를 설립했습니다.':'You already have a company.','소유한 시설이 아닙니다.':'You do not own this business.','매입 제안액이 판매 희망가보다 낮습니다.':'The seller asks more.','세금을 제외한 시설의 인출 가능액을 초과했습니다.':'The business does not hold that much after tax.',
    '사업 명령을 실행할 수 없습니다. 현재 위치와 시설 상태, 입력값을 확인하세요.':'That is not possible. Check where you are, the business and your entries.',
    // Refusals
    '수량은 1 이상의 정수로 입력하세요.':'Enter a whole number of 1 or more.','사업 명령의 입력값을 확인하세요.':'Check your entries.','의뢰 번호를 확인하세요.':'Check the request number.','현재 수락할 수 없는 의뢰입니다.':'This request cannot be accepted now.','위치 미확인':'Unknown place',
    '의뢰 처리 중 오류가 발생했습니다.':'The request failed.','의뢰 수락 결과를 확인할 수 없습니다.':'The result of the request could not be checked.','사업 명령 처리 중 오류가 발생했습니다.':'The action failed.','광업권 발급 내역을 확인할 수 없습니다.':'The mining right could not be checked.','창고 이동량을 확인할 수 없습니다.':'The amount moved could not be checked.','사업 명령 처리 결과를 확인할 수 없습니다.':'The result of the action could not be checked.',
    '아직 도착하지 않았습니다.':'You have not arrived yet.','수량을 1개 이상 입력하세요.':'Enter a quantity of 1 or more.','이 시장에서는 해당 상품을 거래하지 않습니다.':'This market does not trade that.','이동 중에는 이용할 수 없습니다.':'Not available on the road.',
    '이 나라에서 해당 상품을 판매하려면 허가가 필요합니다.':'You need a permit to sell that here.','수레에 적재 공간이 부족합니다.':'There is no room in your cart.','사용 가능한 자금이 부족합니다.':'You do not have enough money.','이용 가능한 재고가 없습니다.':'There is no stock.',
    '이 상품을 매입하려는 사람이 없습니다.':'Nobody wants to buy this.','현지 매입 한도에 도달했습니다.':'Local buyers want no more.','현지 매입 한도에 도달했습니다. 남은 매입 가능 수량은 0개입니다.':'Local buyers want no more.','요청이 거절되었습니다.':'The request was refused.',
    '출발할 수 없습니다. 직행 경로, 적재량, 허가와 통화별 잔액을 확인하세요.':'You cannot set out. Check the route, cargo, permits and cash.','보유량과 판매 허가, 현지 매입 수요를 확인하세요.':'Check your goods, permits and local buyers.','재고와 보유금, 적재량을 확인하세요.':'Check the stock, your cash and your cart.',
    '응답 대기 시간이 지났습니다.':'The game did not answer in time.','응답을 확인할 수 없습니다.':'The answer could not be read.','이전 요청을 처리하고 있습니다.':'Still working on the last request.','이전 버전의 저장 기록은 열 수 없습니다. 파일은 그대로 보관됩니다.':'Saves from older versions cannot be opened. The file is kept.'
  }
  // '# units at # coins' reads the other way round in Korean.
  const swapped=new Set(['#코인 × #개'])
  const patterns=Object.keys(table).filter(k=>/#|\{\*?\}/.test(k))
    .sort((a,b)=>b.replace(/#|\{\*?\}/g,'').length-a.replace(/#|\{\*?\}/g,'').length)
    .map(k=>[k,RegExp('^'+k.replace(/[.*+?^$()|[\]\\]/g,'\\$&').replaceAll('##','(#\\d+)').replace(/(?<!\()#/g,'(-?[\\d,]+)').replaceAll('{\\*}','(.+?)').replaceAll('{}','((?:(?! · ).)+?)')+'$')])
  const korean=/[가-힣]/
  function translate(text){
    if(!korean.test(text))return text
    if(Object.hasOwn(table,text))return table[text]
    for(const [key,pattern] of patterns){
      const found=pattern.exec(text)?.slice(1)
      if(!found)continue
      if(swapped.has(key))found.reverse()
      return table[key].replace(/##|#|\{\*?\}/g,()=>translate(found.shift())).replace(/(?<![\d,.])1 (coin|unit|week|leg|place|kind|direct destination)s\b/g,'1 $1')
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
    for(const name of ['placeholder','aria-label','title']){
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
