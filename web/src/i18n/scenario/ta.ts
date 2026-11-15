// Plan 7D Task 3 (ta): translation of every scenario string. Keys are the exact English strings.
// Node/good keys and {placeholders} are kept; each key stands in apposition (name + common noun), so it takes no suffix.
export const scenarioTa: Record<string, string> = {
  'First Venture':
    'முதல் வணிகப் பயணம்',
  'Learn to trade: buy cheap, sell dear, deliver a contract.':
    'வர்த்தகம் கற்றுக்கொள்ளுங்கள்: மலிவாக வாங்கி விலை உயர்வாக விற்று, ஒரு ஒப்பந்தத்தை ஒப்படையுங்கள்.',
  'Shares and Bonds':
    'பங்குகளும் பத்திரங்களும்',
  'Grow coins through company shares and bonds.':
    'நிறுவனப் பங்குகள், பத்திரங்கள் மூலம் நாணயங்களைப் பெருக்குங்கள்.',
  'Licences and Trade Abroad':
    'உரிமங்களும் வெளிநாட்டு வர்த்தகமும்',
  'Licences and trade between nations.':
    'உரிமங்கள் வாங்கி நாடுகளுக்கிடையே வர்த்தகம் செய்யுங்கள்.',
  'Start in k0n0r0c1v2 with 500 coins and an empty cart. Buy cheap {grain} here, then take it to k0n0r0c1, one week away. A buyer in the town will soon ask for 30 {fibre}, also sold here. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.':
    'k0n0r0c1v2 என்ற கிராமத்தில் 500 நாணயங்களுடனும் காலி வண்டியுடனும் தொடங்குகிறீர்கள். இங்கே மலிவாக {grain} வாங்கி, ஒரு வாரப் பயணத் தொலைவில் உள்ள k0n0r0c1 என்ற நகரத்துக்கு எடுத்துச் செல்லுங்கள். விரைவில் அந்த நகரின் ஒரு வாங்குநர் 30 {fibre} கேட்பார்; அதுவும் இங்கே கிடைக்கும். உங்கள் முதல் விற்பனையில் நீங்கள் கொடுத்த விலையைவிட குறைந்தது 1.5 மடங்கு கிடைக்கும். அதன் பிறகு சாதாரண சந்தை விலைகள் பொருந்தும்.',
  'Make a profit on your first sale.':
    'முதல் விற்பனையில் லாபம் ஈட்டுங்கள்.',
  'Deliver the {fibre} order to k0n0r0c0.':
    '{fibre} ஆர்டரை k0n0r0c0 என்ற நகரத்தில் ஒப்படையுங்கள்.',
  'Earn 1,000 coins of net profit.':
    '1,000 நாணயங்கள் நிகர லாபம் ஈட்டுங்கள்.',
  'Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward} coins. The goods are sold in the village k0n0r0c1v2, one week back if you have none with you; then travel through k0n0r0 to reach the destination.':
    '{good}: {qty} பெட்டிகள், சேருமிடம்: {dest}, வாரம் {deadline} வரை ஒப்படையுங்கள். வாக்களிக்கப்பட்ட வெகுமதி: {reward} நாணயங்கள். பொருட்கள் k0n0r0c1v2 என்ற கிராமத்தில் விற்கப்படுகின்றன; உங்களிடம் இல்லையென்றால் ஒரு வாரம் பின்னால் செல்லுங்கள்; பிறகு k0n0r0 என்ற பகுதி வழியாகச் சேருமிடத்தை அடையுங்கள்.',
  'Robbers are waiting on the road from k0n0r0 to k0n0r0c0. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value. Choose your protection before you leave.':
    'k0n0r0 என்ற பகுதியிலிருந்து k0n0r0c0 என்ற நகரத்துக்குச் செல்லும் சாலையில் கொள்ளையர்கள் காத்திருக்கிறார்கள். காவலர்கள் தாக்குதல் வாய்ப்பை 70% குறைக்கிறார்கள். காப்பீடு இழந்த சரக்கு மதிப்பில் 80% திருப்பித் தருகிறது. புறப்படுவதற்கு முன் உங்கள் பாதுகாப்பைத் தேர்ந்தெடுங்கள்.',
  'Delivery complete. Promised {reward} coins; you received {paid} coins.':
    'ஒப்படைப்பு முடிந்தது. வாக்களிக்கப்பட்டது {reward} நாணயங்கள்; நீங்கள் பெற்றது {paid} நாணயங்கள்.',
  'Start at the bank in k0n0r0c0 with 10,000 coins. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop\'s small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value.':
    '10,000 நாணயங்களுடன் k0n0r0c0 என்ற நகரத்திலுள்ள வங்கியில் தொடங்குங்கள். நிறுவனப் பங்குகளை அல்லது நாட்டுப் பத்திரங்களை வாங்குங்கள். பங்கு விலைகள் கட்டடங்கள், ரொக்கம், இரண்டு ஆண்டு வருவாய் ஆகியவற்றைப் பிரதிபலித்து 100 பங்குகளாகப் பிரிக்கப்படும். ஒரு நிறுவனத்தில் அதிகபட்சம் 49 பங்குகள் வைத்திருக்கலாம், ஆனால் பட்டறையின் சிறு குழு வாரத்துக்குச் சில பங்குகளை மட்டுமே திரும்ப வாங்கும். உங்கள் இறுதிச் செல்வத்தில் நாணயங்கள், வைப்புகள், சந்தை விலையில் பங்குகள், முகமதிப்பில் பத்திரங்கள் அடங்கும்.',
  'Earn 500 coins of net profit.': '500 நாணயங்கள் நிகர லாபம் ஈட்டுங்கள்.',
  'The tool workshop in k0n0r1c0 offers shares for about 105 coins each. A large order may be coming. Buy shares now, or keep your cash.':
    'k0n0r1c0 என்ற நகரத்திலுள்ள கருவிப் பட்டறை ஒரு பங்கை சுமார் 105 நாணயங்களுக்கு வழங்குகிறது. பெரிய ஆர்டர் வரக்கூடும். இப்போதே பங்குகளை வாங்குங்கள், அல்லது ரொக்கத்தை வைத்திருங்கள்.',
  'The k0n0r1c0 workshop has won 6,000 coins of orders. Its cash and share price rise.':
    'k0n0r1c0 என்ற நகரத்திலுள்ள பட்டறை 6,000 நாணயங்கள் மதிப்பிலான ஆர்டர்களைப் பெற்றுள்ளது. அதன் ரொக்கமும் பங்கு விலையும் உயர்கின்றன.',
  'The workshop pays 10 coins for each share you hold.':
    'நீங்கள் வைத்திருக்கும் ஒவ்வொரு பங்குக்கும் பட்டறை 10 நாணயங்கள் செலுத்துகிறது.',
  'The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell your shares this week at the current price, or risk holding them.':
    'பட்டறை தன் கருவிகளை ஏற்றிச் சென்ற கப்பலை இழந்திருக்கலாம். அது உண்மையானால், அதன் ரொக்கத்தில் பெரும்பகுதியை இழக்கக்கூடும். இந்த வாரமே தற்போதைய விலையில் உங்கள் பங்குகளை விற்கலாம், அல்லது அபாயத்துடன் வைத்திருக்கலாம்.',
  'The workshop has lost 95% of its cash. Its shares now mainly reflect the value of its buildings.':
    'பட்டறை தன் ரொக்கத்தில் 95% இழந்துவிட்டது. இப்போது அதன் பங்கு விலை முக்கியமாக கட்டடங்களின் மதிப்பைப் பிரதிபலிக்கிறது.',
  'Buy k0n0 bonds at the bank: 4% annual interest paid weekly into your deposit, plus a special 8% coupon in week 17. Your final wealth counts bonds at face value.':
    'வங்கியில் k0n0 என்ற நாட்டின் பத்திரங்களை வாங்குங்கள்: ஆண்டுக்கு 4% வட்டி வாரந்தோறும் உங்கள் வைப்பில் சேரும், மேலும் 17-ஆம் வாரத்தில் சிறப்பு 8% கூப்பன். இறுதிச் செல்வத்தில் பத்திரங்கள் முகமதிப்பில் கணக்கிடப்படும்.',
  'Review your bonds before the week 17 coupon. Keep them for the payment, or sell some if you need cash. Only bonds you still hold earn the coupon.':
    '17-ஆம் வாரக் கூப்பனுக்கு முன் உங்கள் பத்திரங்களைச் சரிபாருங்கள். பணம் பெற அவற்றை வைத்திருங்கள், ரொக்கம் தேவைப்பட்டால் சிலவற்றை விற்கலாம். இன்னும் உங்களிடம் உள்ள பத்திரங்களுக்கு மட்டுமே கூப்பன் கிடைக்கும்.',
  'Two weeks until the special 8% coupon. Buy more bonds, keep your cash, or sell. Check how much you can invest before placing an order.':
    'சிறப்பு 8% கூப்பனுக்கு இன்னும் இரண்டு வாரங்கள் உள்ளன. மேலும் பத்திரங்கள் வாங்கலாம், ரொக்கத்தை வைத்திருக்கலாம், அல்லது விற்கலாம். ஆர்டர் செய்யும் முன் எவ்வளவு முதலீடு செய்யலாம் என்று பாருங்கள்.',
  'k0n0 pays the special 8% coupon on the bonds you still hold.':
    'k0n0 என்ற நாடு நீங்கள் இன்னும் வைத்திருக்கும் பத்திரங்களுக்குச் சிறப்பு 8% கூப்பனை வழங்குகிறது.',
  'Two weeks remain. Keep your investments or sell for cash. Your final wealth counts shares at market price and bonds at face value.':
    'இரண்டு வாரங்கள் மீதம். முதலீடுகளை வைத்திருக்கலாம் அல்லது ரொக்கத்துக்காக விற்கலாம். இறுதிச் செல்வத்தில் பங்குகள் சந்தை விலையிலும் பத்திரங்கள் முகமதிப்பிலும் கணக்கிடப்படும்.',
  'Start in k0n0r0c1v3 with 30,000 coins. Buy {salt} here and sell it in k0n1r0c0, where it is scarce. First buy the international trade licence here for 300 coins. Travel through k0n0r0c1, k0n0r0, k0n0, k0, k0n1 and k0n1r0 to k0n1r0c0, then buy that nation\'s licence for {salt} before you sell.':
    '30,000 நாணயங்களுடன் k0n0r0c1v3 என்ற கிராமத்தில் தொடங்குங்கள். இங்கே {salt} வாங்கி, அது அரிதாக உள்ள k0n1r0c0 என்ற நகரத்தில் விற்கலாம். முதலில் இங்கே சர்வதேச வர்த்தக உரிமத்தை 300 நாணயங்களுக்கு வாங்குங்கள். k0n0r0c1, k0n0r0, k0n0, k0, k0n1, k0n1r0 வழியாக k0n1r0c0 வரை பயணம் செய்து, விற்பதற்கு முன் அந்த நாட்டின் {salt} உரிமத்தை வாங்குங்கள்.',
  'Earn your first coin of net profit.':
    'முதல் நிகர லாப நாணயத்தை ஈட்டுங்கள்.',
  'Earn 3,000 coins of net profit after licence costs.':
    'உரிமச் செலவுகளுக்குப் பிறகு 3,000 நாணயங்கள் நிகர லாபம் ஈட்டுங்கள்.',
  'k0n1 is short of this salt and will pay much more for it over the next weeks. Traders have limited cash: expect to sell only about a dozen units in a week.':
    'k0n1 என்ற நாட்டில் இந்த உப்புக்குப் பற்றாக்குறை உள்ளது; வரும் வாரங்களில் அதற்கு மிக அதிகம் கொடுப்பார்கள். வணிகர்களிடம் பணம் குறைவு: வாரத்துக்கு சுமார் ஒரு டஜன் அலகுகள் மட்டுமே விற்கலாம் என எதிர்பாருங்கள்.',
  'Robbers are watching the road from k0 to k0n1. Guards reduce the attack chance by 70%. Insurance refunds 80% of lost cargo value.':
    'k0 என்ற கண்டத்திலிருந்து k0n1 என்ற நாட்டுக்குச் செல்லும் சாலையைக் கொள்ளையர்கள் கண்காணிக்கிறார்கள். காவலர்கள் தாக்குதல் வாய்ப்பை 70% குறைக்கிறார்கள். காப்பீடு இழந்த சரக்கு மதிப்பில் 80% திருப்பித் தருகிறது.',
  'Buy the k0n1 licence for this salt before selling. Traders cannot buy this good from you without it.':
    'விற்பதற்கு முன் k0n1 என்ற நாட்டின் இந்த உப்புக்கான உரிமத்தை வாங்குங்கள். அது இல்லாமல் வணிகர்கள் இந்தப் பொருளை உங்களிடமிருந்து வாங்க முடியாது.',
};
