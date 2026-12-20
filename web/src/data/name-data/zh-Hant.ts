import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: zh-Hant name tables, same order and length as web/src/data/names.ts.
// Places are transliterations of the English fantasy names; the syllable tables map one to one.
const curatedPlaces: Record<string, string> = {
  k0: '奧爾德米爾', k1: '凱斯林', k2: '索爾文', k3: '塔爾加德', k4: '恩伯韋爾',
  k0n0: '瓦恩', k0n1: '哈爾韋什', k0n2: '科爾威斯', k0n3: '布蘭諾克', k0n4: '埃爾斯米爾',
  k1n0: '德拉維克', k1n1: '塞拉維爾', k1n2: '莫羅芬', k1n3: '伊斯特雷爾', k1n4: '奎爾馬克',
  k2n0: '阿什卡爾', k2n1: '塔馬里斯', k2n2: '翁德雷亞', k2n3: '澤弗蘭', k2n4: '卡爾沃斯',
  k3n0: '格里姆霍爾特', k3n1: '諾維克', k3n2: '斯凱爾德', k3n3: '羅斯馬爾', k3n4: '伊森瓦爾德',
  k4n0: '皮蘭', k4n1: '盧梅斯', k4n2: '辛德雷爾', k4n3: '瓦羅穆爾', k4n4: '索拉斯',
  k0n0r0: '阿什福德谷', k0n0r1: '格雷芬', k0n0r0c0: '阿什福德', k0n0r0c1: '索恩霍爾德', k0n0r0c2: '弗恩利',
  k0n0r0c3: '奧克赫斯特', k0n0r0c4: '索爾特馬什', k0n0r1c4: '雷文斯蓋特', k0n0r0c0v1: '米爾布魯克',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = '阿爾 貝爾 科爾 達爾 埃爾 法爾 加爾 哈爾 伊爾 凱爾 洛爾 梅爾 諾爾 奧爾 佩爾 韋爾'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = '阿 巴 德 恩 法 加 哈 伊 拉 梅 納 奧 羅 塞 塔 維'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = '班 登 芬 加爾 萊恩 梅爾 蒙 納爾 倫 里斯 薩爾 滕 托爾 瓦爾 文 溫'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['谷', '沼澤', '丘陵', '河岸', '荒原', '窪地', '邊境'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name}${landform}` };
const goods = nameTable(`
grain=穀物|produce=蔬果|livestock=牲畜|fish=魚|fibre=纖維|timber=原木|stone=石材|clay=黏土|ore=礦石|salt=鹽|aether_stone=以太石
flour=麵粉|malt=麥芽|meat=肉|hides=生皮|leather=皮革|yarn=紗線|cloth=布料|lumber=木材|charcoal=木炭|cut_stone=切石|brick=磚|iron=鐵|copper=銅|paper=紙|glass=玻璃|aether_fuel=以太燃料|rune_gears=符文齒輪|sunseed_oil=日籽油|rune_steel=符文鋼|alchemic_reagent=鍊金試劑|mana_wire=魔力線|alchemic_cement=鍊金水泥|aether_cell=以太電池
bread=麵包|porridge=粥|cheese=起司|salt_fish=鹹魚|sausage=香腸|pickles=醃菜|ale=艾爾啤酒|clothes=衣服|shoes=鞋|pottery=陶器|cookware=炊具|candles=蠟燭|furniture=傢俱|pastries=糕點|spirits=烈酒|fine_clothes=華服|soap=肥皂|books=書籍|glassware=玻璃器皿|mirrors=鏡子|canned_food=罐頭|aether_stove=以太爐|aether_lamp=以太燈|herald_sheet=傳令報|rune_clock=符文鐘|rune_cutlery=符文鋼餐具|resonance_horn=共鳴號角|stitching_engine=縫紉機關|gear_cycle=齒輪腳踏車|vigor_tonic=活力補劑
hand_tools=手工具|barrels=木桶|cart=手推車|mill_gear=磨坊齒輪|millstone=磨盤|wagon=貨運馬車|aether_engine=以太引擎|aether_conduit=以太導管|rune_lathe=符文車床|precision_runetools=精密符文工具|aether_dynamo=以太發電機|rune_frame=符文鋼框架
saffra=薩弗拉|mirel=米雷爾|luneth=盧內斯|varn=瓦恩|elowen=埃洛溫|solith=索利斯|argen=阿爾金|keshite=克什特|dravine=德拉文|mythar=米塔爾
saffra_spice=薩弗拉香料|luneth_silk=盧內斯絲綢|varn_cloth=瓦恩染布|solith_jewellery=索利斯珠寶|argen_plate=阿爾金餐具|mirel_tea=米雷爾茶|saffra_perfume=薩弗拉香水|argen_fittings=阿爾金配件|elowen_elixir=埃洛溫靈藥|keshite_bearings=克什特軸承|mythar_alloy=米塔爾合金|dravine_filament=德拉文燈絲
`);
const facilities = nameTable(`
grain_farm=穀物農場|produce_farm=蔬果農場|ranch=牧場|hunting_lodge=獵人小屋|fishery=漁場|fibre_farm=纖維農場|logging_camp=伐木場|quarry=採石場|clay_pit=黏土坑|mine=礦山|salt_works=鹽場|aether_mine=以太礦山
mill=磨坊|malthouse=麥芽坊|butchery=屠宰場|tannery=製革坊|spinnery=紡紗坊|weavery=織布坊|sawmill=鋸木廠|charcoal_kiln=炭窯|stoneyard=石工場|brickworks=磚廠|iron_smelter=鍊鐵廠|copper_smelter=鍊銅廠|paper_mill=造紙廠|glassworks=玻璃廠|aether_refinery=以太精煉廠|gear_foundry=齒輪鑄造廠|oil_press=榨油坊|reagent_works=試劑廠|steelworks=鍊鋼廠|wire_works=線纜廠|cement_kiln=水泥窯|cell_works=電池廠
bakery=麵包房|porridge_kitchen=粥鋪|brewery=釀酒坊|dairy=乳品坊|fish_salter=魚醃坊|pickler=醃菜坊|sausage_maker=香腸坊|tailor=裁縫鋪|cobbler=鞋匠鋪|potter=陶坊|ironmonger=鐵器鋪|joinery=木工坊|chandlery=蠟燭坊|printing_house=印刷坊|glassblower=玻璃吹製坊|cannery=罐頭廠|lampworks=燈具坊|clockmaker=鐘錶匠|artifice_works=奇械工坊|apothecary=藥鋪
toolsmith=工具鐵匠鋪|cooperage=製桶坊|cartwright=車匠坊|engine_works=引擎廠|lathe_works=車床廠|heavy_works=重工廠
saffra_garden=薩弗拉園|mirel_terrace=米雷爾茶園|luneth_grove=盧內斯林|varn_field=瓦恩田|elowen_bog=埃洛溫沼澤|solith_mine=索利斯礦|argen_mine=阿爾金礦|keshite_dig=克什特採掘場|dravine_pit=德拉文採脂場|mythar_mine=米塔爾礦
spice_house=香料坊|silk_mill=絲綢坊|dye_works=染坊|goldsmith=金匠鋪|silversmith=銀匠鋪|tea_house=茶坊|perfumery=香水坊|lapidary=寶石琢磨坊|elixir_house=靈藥坊|mythar_forge=米塔爾鍛坊|filament_works=燈絲廠|transmutation_works=鍊成廠
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "zh-Hant", patterns, banned: new RegExp("幹你娘|白痴|操你", "iu") };
