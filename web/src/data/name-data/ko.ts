import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 2/4 (Claude): Korean name tables, same order and length as web/src/data/names.ts.
// Places are transliterations of the English fantasy names; syllables map one-to-one so a generated name is
// the same name in Korean. Goods and generic words are translated.
const curatedPlaces: Record<string, string> = {
  k0: '알더미어', k1: '케스린', k2: '솔베인', k3: '탈가드', k4: '엠버베일',
  k0n0: '반', k0n1: '할베시', k0n2: '코르위스', k0n3: '브래녹', k0n4: '엘스미어',
  k1n0: '드라빅', k1n1: '세라벨', k1n2: '모로펜', k1n3: '이스트렐', k1n4: '퀠마크',
  k2n0: '아시카르', k2n1: '타마리스', k2n2: '온드레아', k2n3: '제프란', k2n4: '칼보스',
  k3n0: '그림홀트', k3n1: '노르빅', k3n2: '스켈데', k3n3: '흐로스마르', k3n4: '이젠발트',
  k4n0: '피란', k4n1: '루메스', k4n2: '신드렐', k4n3: '배로무어', k4n4: '솔러스',
  k0n0r0: '애시퍼드 계곡', k0n0r1: '그레이펜',
  k0n0r0c0: '애시퍼드', k0n0r0c1: '손홀드', k0n0r0c2: '펀리', k0n0r0c3: '오크허스트', k0n0r0c4: '솔트마시',
  k0n0r1c4: '레이븐스게이트', k0n0r0c0v1: '밀브룩',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = '알 벨 코르 달 엘 팔 갈 할 일 켈 로르 멜 노르 오르 펠 벨'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = '아 바 데 엔 파 가 하 이 라 메 나 오 라 세 타 베'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = '반 덴 펜 가르 렌 메르 몬 나르 렌 리스 사르 텐 토르 발 벤 윈'.split(' ');
// Note: 'bel'/'vel' -> 벨, 'ra'/'la' -> 라, 'len'/'ren' -> 렌 collide in Hangul. The generator must check
// uniqueness on the Korean string and probe to the next index on a clash, exactly as for English.

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['계곡', '습지', '구릉', '강변', '황야', '분지', '변경'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=곡물|produce=채소·과일|livestock=가축|fish=생선|fibre=섬유|timber=원목|stone=석재|clay=점토|ore=광석|salt=소금|aether_stone=에테르석
flour=밀가루|malt=맥아|meat=고기|hides=원피|leather=가죽|yarn=실|cloth=천|lumber=목재|charcoal=숯|cut_stone=다듬은 돌|brick=벽돌|iron=철|copper=구리|paper=종이|glass=유리|aether_fuel=에테르 연료|rune_gears=룬 톱니|sunseed_oil=해씨 기름|rune_steel=룬강철|alchemic_reagent=연금 시약|mana_wire=마력선|alchemic_cement=연금 시멘트|aether_cell=에테르 전지
bread=빵|porridge=죽|cheese=치즈|salt_fish=절인 생선|sausage=소시지|pickles=절임|ale=에일|clothes=옷|shoes=신발|pottery=도기|cookware=조리 도구|candles=양초|furniture=가구|pastries=과자|spirits=증류주|fine_clothes=고급 옷|soap=비누|books=책|glassware=유리 그릇|mirrors=거울|canned_food=통조림|aether_stove=에테르 난로|aether_lamp=에테르 등|herald_sheet=전령지|rune_clock=룬 시계|rune_cutlery=룬강철 식기|resonance_horn=공명 축음기|stitching_engine=재봉 기관|gear_cycle=톱니 자전거|vigor_tonic=활력 강장제
hand_tools=수공구|barrels=통|cart=수레|mill_gear=방아 톱니|millstone=맷돌|wagon=짐마차|aether_engine=에테르 기관|aether_conduit=에테르 도관|rune_lathe=룬 선반|precision_runetools=정밀 룬공구|aether_dynamo=에테르 발전기|rune_frame=룬강철 골조
saffra=사프라|mirel=미렐|luneth=루네스|varn=바른|elowen=엘로웬|solith=솔리스|argen=아르젠|keshite=케시트|dravine=드라빈|mythar=미타르
saffra_spice=사프라 향신료|luneth_silk=루네스 비단|varn_cloth=바른 염색 천|solith_jewellery=솔리스 장신구|argen_plate=아르젠 식기|mirel_tea=미렐 차|saffra_perfume=사프라 향수|argen_fittings=아르젠 부속|elowen_elixir=엘로웬 영약|keshite_bearings=케시트 베어링|mythar_alloy=미타르 합금|dravine_filament=드라빈 필라멘트
`);
const facilities = nameTable(`
grain_farm=곡물 농장|produce_farm=채소 농장|ranch=목장|hunting_lodge=사냥막|fishery=어장|fibre_farm=섬유 농장|logging_camp=벌목장|quarry=채석장|clay_pit=점토 채취장|mine=광산|salt_works=염전|aether_mine=에테르 광산
mill=제분소|malthouse=맥아 제조소|butchery=도축장|tannery=무두질 공방|spinnery=방적소|weavery=직조소|sawmill=제재소|charcoal_kiln=숯가마|stoneyard=석공소|brickworks=벽돌 공장|iron_smelter=철 제련소|copper_smelter=구리 제련소|paper_mill=제지소|glassworks=유리 공장|aether_refinery=에테르 정제소|gear_foundry=톱니 주조소|oil_press=착유소|reagent_works=시약 공장|steelworks=제강소|wire_works=전선 공장|cement_kiln=시멘트 가마|cell_works=전지 공장
bakery=제빵소|porridge_kitchen=죽 가게|brewery=양조장|dairy=낙농장|fish_salter=생선 절임소|pickler=절임 공방|sausage_maker=소시지 공방|tailor=재단소|cobbler=제화점|potter=도공방|ironmonger=철물 공방|joinery=가구 공방|chandlery=양초 공방|printing_house=인쇄소|glassblower=유리 세공소|cannery=통조림 공장|lampworks=등 공방|clockmaker=시계 공방|artifice_works=기교 공장|apothecary=약제소
toolsmith=공구 대장간|cooperage=통 공방|cartwright=수레 공방|engine_works=기관 공장|lathe_works=선반 공장|heavy_works=중공업 공장
saffra_garden=사프라 재배지|mirel_terrace=미렐 다원|luneth_grove=루네스 숲|varn_field=바른 밭|elowen_bog=엘로웬 습지|solith_mine=솔리스 광산|argen_mine=아르젠 광산|keshite_dig=케시트 채굴장|dravine_pit=드라빈 채취장|mythar_mine=미타르 광산
spice_house=향신료 공방|silk_mill=비단 공방|dye_works=염색 공방|goldsmith=금세공소|silversmith=은세공소|tea_house=제다소|perfumery=향수 공방|lapidary=보석 세공소|elixir_house=영약 공방|mythar_forge=미타르 대장간|filament_works=필라멘트 공장|transmutation_works=연성 공장
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "ko", patterns, banned: new RegExp("씨발|병신", "iu") };
