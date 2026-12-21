import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: zh-Hans name tables, same order and length as web/src/data/names.ts.
// Places are transliterations of the English fantasy names; the syllable tables map one to one.
const curatedPlaces: Record<string, string> = {
  k0: '奥尔德米尔', k1: '凯斯林', k2: '索尔文', k3: '塔尔加德', k4: '恩伯韦尔',
  k0n0: '瓦恩', k0n1: '哈尔韦什', k0n2: '科尔威斯', k0n3: '布兰诺克', k0n4: '埃尔斯米尔',
  k1n0: '德拉维克', k1n1: '塞拉维尔', k1n2: '莫罗芬', k1n3: '伊斯特雷尔', k1n4: '奎尔马克',
  k2n0: '阿什卡尔', k2n1: '塔马里斯', k2n2: '翁德雷亚', k2n3: '泽弗兰', k2n4: '卡尔沃斯',
  k3n0: '格里姆霍尔特', k3n1: '诺维克', k3n2: '斯凯尔德', k3n3: '罗斯马尔', k3n4: '伊森瓦尔德',
  k4n0: '皮兰', k4n1: '卢梅斯', k4n2: '辛德雷尔', k4n3: '瓦罗穆尔', k4n4: '索拉斯',
  k0n0r0: '阿什福德谷', k0n0r1: '格雷芬', k0n0r0c0: '阿什福德', k0n0r0c1: '索恩霍尔德', k0n0r0c2: '弗恩利',
  k0n0r0c3: '奥克赫斯特', k0n0r0c4: '索尔特马什', k0n0r1c4: '雷文斯盖特', k0n0r0c0v1: '米尔布鲁克',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = '阿尔 贝尔 科尔 达尔 埃尔 法尔 加尔 哈尔 伊尔 凯尔 洛尔 梅尔 诺尔 奥尔 佩尔 韦尔'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = '阿 巴 德 恩 法 加 哈 伊 拉 梅 纳 奥 罗 塞 塔 维'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = '班 登 芬 加尔 莱恩 梅尔 蒙 纳尔 伦 里斯 萨尔 滕 托尔 瓦尔 文 温'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['谷', '沼泽', '丘陵', '河岸', '荒原', '洼地', '边境'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name}${landform}` };
const goods = nameTable(`
grain=谷物|produce=蔬果|livestock=牲畜|fish=鱼|fibre=纤维|timber=原木|stone=石材|clay=黏土|ore=矿石|salt=盐|aether_stone=以太石
flour=面粉|malt=麦芽|meat=肉|hides=生皮|leather=皮革|yarn=纱线|cloth=布料|lumber=木材|charcoal=木炭|cut_stone=切石|brick=砖|iron=铁|copper=铜|paper=纸|glass=玻璃|aether_fuel=以太燃料|rune_gears=符文齿轮|sunseed_oil=日籽油|rune_steel=符文钢|alchemic_reagent=炼金试剂|mana_wire=魔力线|alchemic_cement=炼金水泥|aether_cell=以太电池
bread=面包|porridge=粥|cheese=奶酪|salt_fish=咸鱼|sausage=香肠|pickles=腌菜|ale=艾尔啤酒|clothes=衣服|shoes=鞋|pottery=陶器|cookware=炊具|candles=蜡烛|furniture=家具|pastries=糕点|spirits=烈酒|fine_clothes=华服|soap=肥皂|books=书籍|glassware=玻璃器皿|mirrors=镜子|canned_food=罐头|aether_stove=以太炉|aether_lamp=以太灯|herald_sheet=传令报|rune_clock=符文钟|rune_cutlery=符文钢餐具|resonance_horn=共鸣号角|stitching_engine=缝纫机关|gear_cycle=齿轮自行车|vigor_tonic=活力补剂
hand_tools=手工具|barrels=木桶|cart=手推车|mill_gear=磨坊齿轮|millstone=磨盘|wagon=货运马车|aether_engine=以太引擎|aether_conduit=以太导管|rune_lathe=符文车床|precision_runetools=精密符文工具|aether_dynamo=以太发电机|rune_frame=符文钢框架
saffra=萨弗拉|mirel=米雷尔|luneth=卢内斯|varn=瓦恩|elowen=埃洛温|solith=索利斯|argen=阿尔金|keshite=克什特|dravine=德拉文|mythar=米塔尔
saffra_spice=萨弗拉香料|luneth_silk=卢内斯丝绸|varn_cloth=瓦恩染布|solith_jewellery=索利斯珠宝|argen_plate=阿尔金餐具|mirel_tea=米雷尔茶|saffra_perfume=萨弗拉香水|argen_fittings=阿尔金配件|elowen_elixir=埃洛温灵药|keshite_bearings=克什特轴承|mythar_alloy=米塔尔合金|dravine_filament=德拉文灯丝
`);
const facilities = nameTable(`
grain_farm=谷物农场|produce_farm=蔬果农场|ranch=牧场|hunting_lodge=猎人小屋|fishery=渔场|fibre_farm=纤维农场|logging_camp=伐木场|quarry=采石场|clay_pit=黏土坑|mine=矿山|salt_works=盐场|aether_mine=以太矿山
mill=磨坊|malthouse=麦芽坊|butchery=屠宰场|tannery=制革坊|spinnery=纺纱坊|weavery=织布坊|sawmill=锯木厂|charcoal_kiln=炭窑|stoneyard=石工场|brickworks=砖厂|iron_smelter=炼铁厂|copper_smelter=炼铜厂|paper_mill=造纸厂|glassworks=玻璃厂|aether_refinery=以太精炼厂|gear_foundry=齿轮铸造厂|oil_press=榨油坊|reagent_works=试剂厂|steelworks=炼钢厂|wire_works=线缆厂|cement_kiln=水泥窑|cell_works=电池厂
bakery=面包房|porridge_kitchen=粥铺|brewery=酿酒坊|dairy=乳品坊|fish_salter=鱼腌坊|pickler=腌菜坊|sausage_maker=香肠坊|tailor=裁缝铺|cobbler=鞋匠铺|potter=陶坊|ironmonger=铁器铺|joinery=木工坊|chandlery=蜡烛坊|printing_house=印刷坊|glassblower=玻璃吹制坊|cannery=罐头厂|lampworks=灯具坊|clockmaker=钟表匠|artifice_works=奇械工坊|apothecary=药铺
toolsmith=工具铁匠铺|cooperage=制桶坊|cartwright=车匠坊|engine_works=引擎厂|lathe_works=车床厂|heavy_works=重工厂
saffra_garden=萨弗拉园|mirel_terrace=米雷尔茶园|luneth_grove=卢内斯林|varn_field=瓦恩田|elowen_bog=埃洛温沼泽|solith_mine=索利斯矿|argen_mine=阿尔金矿|keshite_dig=克什特采掘场|dravine_pit=德拉文采脂场|mythar_mine=米塔尔矿
spice_house=香料坊|silk_mill=丝绸坊|dye_works=染坊|goldsmith=金匠铺|silversmith=银匠铺|tea_house=茶坊|perfumery=香水坊|lapidary=宝石琢磨坊|elixir_house=灵药坊|mythar_forge=米塔尔锻坊|filament_works=灯丝厂|transmutation_works=炼成厂
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "zh-Hans", patterns, banned: new RegExp("操你|傻逼", "iu") };
