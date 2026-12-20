import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: ja name tables, same order and length as web/src/data/names.ts.
// Places are transliterations of the English fantasy names; the syllable tables map one to one.
const curatedPlaces: Record<string, string> = {
  k0: 'アルダーミア', k1: 'ケスリン', k2: 'ソルヴェイン', k3: 'タールガード', k4: 'エンバーヴェイル',
  k0n0: 'ヴァーン', k0n1: 'ハルヴェッシュ', k0n2: 'コーウィス', k0n3: 'ブラノック', k0n4: 'エルズミア',
  k1n0: 'ドラヴィク', k1n1: 'セラヴェル', k1n2: 'モローフェン', k1n3: 'イストレル', k1n4: 'クウェルマーク',
  k2n0: 'アシュカル', k2n1: 'タマリス', k2n2: 'オンドレア', k2n3: 'ゼフラン', k2n4: 'カルヴォス',
  k3n0: 'グリムホルト', k3n1: 'ノルヴィク', k3n2: 'スケルデ', k3n3: 'ロスマール', k3n4: 'イーゼンヴァルト',
  k4n0: 'ピラン', k4n1: 'ルメス', k4n2: 'シンドレル', k4n3: 'ヴァロウムーア', k4n4: 'ソレイス',
  k0n0r0: 'アッシュフォード谷', k0n0r1: 'グレイフェン', k0n0r0c0: 'アッシュフォード', k0n0r0c1: 'ソーンホールド', k0n0r0c2: 'ファーンリー',
  k0n0r0c3: 'オークハースト', k0n0r0c4: 'ソルトマーシュ', k0n0r1c4: 'レイヴンズゲート', k0n0r0c0v1: 'ミルブルック',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = 'アル ベル コル ダル エル ファル ガル ハル イル ケル ロル メル ノル オル ペル ヴェル'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = 'ア バ デ エン ファ ガ ハ イ ラ メ ナ オ ラー セ タ ヴェ'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = 'バン デン フェン ガル レン メル モン ナル レーン リス サル テン トル ヴァル ヴェン ウィン'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['谷', '沼沢', '丘陵', '河畔', '荒野', '窪地', '辺境'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name}${landform}` };
const goods = nameTable(`
grain=穀物|produce=野菜・果物|livestock=家畜|fish=魚|fibre=繊維|timber=原木|stone=石材|clay=粘土|ore=鉱石|salt=塩|aether_stone=エーテル石
flour=小麦粉|malt=麦芽|meat=肉|hides=原皮|leather=革|yarn=糸|cloth=布|lumber=木材|charcoal=木炭|cut_stone=切り石|brick=レンガ|iron=鉄|copper=銅|paper=紙|glass=ガラス|aether_fuel=エーテル燃料|rune_gears=ルーン歯車|sunseed_oil=太陽種油|rune_steel=ルーン鋼|alchemic_reagent=錬金試薬|mana_wire=魔力線|alchemic_cement=錬金セメント|aether_cell=エーテル電池
bread=パン|porridge=粥|cheese=チーズ|salt_fish=塩漬け魚|sausage=ソーセージ|pickles=漬物|ale=エール|clothes=衣服|shoes=靴|pottery=陶器|cookware=調理器具|candles=ろうそく|furniture=家具|pastries=焼き菓子|spirits=蒸留酒|fine_clothes=高級衣服|soap=石鹸|books=本|glassware=ガラス器|mirrors=鏡|canned_food=缶詰|aether_stove=エーテルストーブ|aether_lamp=エーテルランプ|herald_sheet=伝令紙|rune_clock=ルーン時計|rune_cutlery=ルーン鋼の食器|resonance_horn=共鳴ホルン|stitching_engine=縫製機関|gear_cycle=歯車自転車|vigor_tonic=活力強壮剤
hand_tools=手工具|barrels=樽|cart=荷車|mill_gear=粉挽き歯車|millstone=石臼|wagon=荷馬車|aether_engine=エーテル機関|aether_conduit=エーテル導管|rune_lathe=ルーン旋盤|precision_runetools=精密ルーン工具|aether_dynamo=エーテル発電機|rune_frame=ルーン鋼の骨組み
saffra=サフラ|mirel=ミレル|luneth=ルネス|varn=ヴァルン|elowen=エロウェン|solith=ソリス|argen=アルジェン|keshite=ケシテ|dravine=ドラヴィン|mythar=ミタール
saffra_spice=サフラの香辛料|luneth_silk=ルネスの絹|varn_cloth=ヴァルン染めの布|solith_jewellery=ソリスの宝飾品|argen_plate=アルジェンの食器|mirel_tea=ミレル茶|saffra_perfume=サフラの香水|argen_fittings=アルジェンの金具|elowen_elixir=エロウェンの霊薬|keshite_bearings=ケシテの軸受|mythar_alloy=ミタール合金|dravine_filament=ドラヴィンのフィラメント
`);
const facilities = nameTable(`
grain_farm=穀物農場|produce_farm=野菜農場|ranch=牧場|hunting_lodge=狩猟小屋|fishery=漁場|fibre_farm=繊維農場|logging_camp=伐採場|quarry=採石場|clay_pit=粘土採掘場|mine=鉱山|salt_works=塩田|aether_mine=エーテル鉱山
mill=製粉所|malthouse=製麦所|butchery=食肉処理場|tannery=なめし工房|spinnery=紡績所|weavery=織物所|sawmill=製材所|charcoal_kiln=炭焼き窯|stoneyard=石工所|brickworks=レンガ工場|iron_smelter=鉄製錬所|copper_smelter=銅製錬所|paper_mill=製紙所|glassworks=ガラス工場|aether_refinery=エーテル精製所|gear_foundry=歯車鋳造所|oil_press=搾油所|reagent_works=試薬工場|steelworks=製鋼所|wire_works=電線工場|cement_kiln=セメント窯|cell_works=電池工場
bakery=パン屋|porridge_kitchen=粥屋|brewery=醸造所|dairy=酪農場|fish_salter=魚の塩漬け工房|pickler=漬物工房|sausage_maker=ソーセージ工房|tailor=仕立屋|cobbler=靴屋|potter=陶工房|ironmonger=金物工房|joinery=家具工房|chandlery=ろうそく工房|printing_house=印刷所|glassblower=ガラス細工所|cannery=缶詰工場|lampworks=ランプ工房|clockmaker=時計工房|artifice_works=機巧工場|apothecary=薬種店
toolsmith=工具鍛冶|cooperage=樽工房|cartwright=荷車工房|engine_works=機関工場|lathe_works=旋盤工場|heavy_works=重工場
saffra_garden=サフラ農園|mirel_terrace=ミレル茶園|luneth_grove=ルネスの森|varn_field=ヴァルン畑|elowen_bog=エロウェン湿地|solith_mine=ソリス鉱山|argen_mine=アルジェン鉱山|keshite_dig=ケシテ採掘場|dravine_pit=ドラヴィン採取場|mythar_mine=ミタール鉱山
spice_house=香辛料工房|silk_mill=絹工房|dye_works=染色工房|goldsmith=金細工所|silversmith=銀細工所|tea_house=製茶所|perfumery=香水工房|lapidary=宝石細工所|elixir_house=霊薬工房|mythar_forge=ミタール鍛冶場|filament_works=フィラメント工場|transmutation_works=錬成工場
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "ja", patterns, banned: new RegExp("くそ|ちんこ|まんこ", "iu") };
