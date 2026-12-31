import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// th name tables, same order and length as web/src/data/names.ts.
// Places are transliterations of the English fantasy names; the syllable tables map one to one.
const curatedPlaces: Record<string, string> = {
  k0: 'อัลเดอร์เมียร์', k1: 'เคสริน', k2: 'โซลเวน', k3: 'ทัลการ์ด', k4: 'เอมเบอร์เวล',
  k0n0: 'วาร์น', k0n1: 'ฮัลเวช', k0n2: 'คอร์วิธ', k0n3: 'แบรนน็อก', k0n4: 'เอลส์เมียร์',
  k1n0: 'ดราวิก', k1n1: 'เซราเวล', k1n2: 'มอร์โรว์เฟน', k1n3: 'อิสเทรล', k1n4: 'ควอลล์มาร์ก',
  k2n0: 'แอชคาร์', k2n1: 'ทามาริส', k2n2: 'ออนเดรีย', k2n3: 'เซฟราน', k2n4: 'คัลวอส',
  k3n0: 'กริมโฮลต์', k3n1: 'นอร์วิก', k3n2: 'สเกลเด', k3n3: 'โรธมาร์', k3n4: 'ไอเซนวัลด์',
  k4n0: 'ไพร์ราน', k4n1: 'ลูเมธ', k4n2: 'ซินเดรล', k4n3: 'วาร์โรว์มัวร์', k4n4: 'โซเลซ',
  k0n0r0: 'หุบเขาแอชฟอร์ด', k0n0r1: 'เกรย์เฟน', k0n0r0c0: 'แอชฟอร์ด', k0n0r0c1: 'ธอร์นโฮลด์', k0n0r0c2: 'เฟิร์นลีย์',
  k0n0r0c3: 'โอกเฮิร์สต์', k0n0r0c4: 'ซอลต์มาร์ช', k0n0r1c4: 'เรเวนส์เกต', k0n0r0c0v1: 'มิลล์บรูค',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = 'อัล เบล คอร์ ดัล เอล ฟัล กัล ฮัล อิล เคล ลอร์ เมล นอร์ ออร์ เพล เวล'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = 'อา บา เด เอน ฟา กา ฮา อี ลา เม นา โอ รา เซ ทา เว'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = 'บัน เดน เฟน การ์ เลน เมอร์ มอน นาร์ เรน ริส ซาร์ เทน ทอร์ วัล เวน วิน'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a word before the name, as Thai puts the head noun first)
const landforms = ['หุบเขา', 'หนองบึง', 'เนินเขา', 'ริมน้ำ', 'ทุ่งโล่ง', 'แอ่งดิน', 'แดนชายขอบ'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${landform}${name}` };
const goods = nameTable(`
grain=ธัญพืช|produce=ผักผลไม้|livestock=ปศุสัตว์|fish=ปลา|fibre=เส้นใย|timber=ไม้ซุง|stone=หิน|clay=ดินเหนียว|ore=แร่|salt=เกลือ|aether_stone=หินอีเธอร์
flour=แป้ง|malt=มอลต์|meat=เนื้อสัตว์|hides=หนังสัตว์ดิบ|leather=หนังฟอก|yarn=เส้นด้าย|cloth=ผ้า|lumber=ไม้แปรรูป|charcoal=ถ่านไม้|cut_stone=หินตัด|brick=อิฐ|iron=เหล็ก|copper=ทองแดง|paper=กระดาษ|glass=แก้ว|aether_fuel=เชื้อเพลิงอีเธอร์|rune_gears=เฟืองอักษรรูน|sunseed_oil=น้ำมันเมล็ดตะวัน|rune_steel=เหล็กกล้ารูน|alchemic_reagent=น้ำยาเล่นแร่แปรธาตุ|mana_wire=สายมานา|alchemic_cement=ซีเมนต์เล่นแร่แปรธาตุ|aether_cell=เซลล์อีเธอร์
bread=ขนมปัง|porridge=โจ๊ก|cheese=ชีส|salt_fish=ปลาเค็ม|sausage=ไส้กรอก|pickles=ของดอง|ale=เอล|clothes=เสื้อผ้า|shoes=รองเท้า|pottery=เครื่องปั้นดินเผา|cookware=เครื่องครัว|candles=เทียน|furniture=เฟอร์นิเจอร์|pastries=ขนมอบ|spirits=สุรากลั่น|fine_clothes=เสื้อผ้าชั้นดี|soap=สบู่|books=หนังสือ|glassware=เครื่องแก้ว|mirrors=กระจกเงา|canned_food=อาหารกระป๋อง|aether_stove=เตาอีเธอร์|aether_lamp=ตะเกียงอีเธอร์|herald_sheet=ใบประกาศ|rune_clock=นาฬิการูน|rune_cutlery=ช้อนส้อมเหล็กกล้ารูน|resonance_horn=แตรสั่นพ้อง|stitching_engine=เครื่องจักรเย็บผ้า|gear_cycle=จักรยานเฟือง|vigor_tonic=ยาบำรุงกำลัง
hand_tools=เครื่องมือช่าง|barrels=ถังไม้|cart=เกวียน|mill_gear=เฟืองโรงสี|millstone=หินโม่|wagon=เกวียนใหญ่|aether_engine=เครื่องยนต์อีเธอร์|aether_conduit=ท่อนำอีเธอร์|rune_lathe=เครื่องกลึงรูน|precision_runetools=เครื่องมือรูนความแม่นยำ|aether_dynamo=ไดนาโมอีเธอร์|rune_frame=โครงเหล็กกล้ารูน
saffra=ซาฟฟรา|mirel=มิเรล|luneth=ลูเนธ|varn=วาร์น|elowen=เอโลเวน|solith=โซลิธ|argen=อาร์เจน|keshite=เคไชต์|dravine=ดราไวน์|mythar=ไมธาร์
saffra_spice=เครื่องเทศซาฟฟรา|luneth_silk=ไหมลูเนธ|varn_cloth=ผ้าย้อมวาร์น|solith_jewellery=เครื่องประดับโซลิธ|argen_plate=จานชามอาร์เจน|mirel_tea=ชามิเรล|saffra_perfume=น้ำหอมซาฟฟรา|argen_fittings=อุปกรณ์ติดตั้งอาร์เจน|elowen_elixir=ยาอายุวัฒนะเอโลเวน|keshite_bearings=ตลับลูกปืนเคไชต์|mythar_alloy=โลหะผสมไมธาร์|dravine_filament=ไส้หลอดดราไวน์
`);
const facilities = nameTable(`
grain_farm=ไร่ธัญพืช|produce_farm=สวนผักผลไม้|ranch=ฟาร์มปศุสัตว์|hunting_lodge=กระท่อมนายพราน|fishery=ท่าประมง|fibre_farm=ไร่เส้นใย|logging_camp=ค่ายตัดไม้|quarry=เหมืองหิน|clay_pit=บ่อดินเหนียว|mine=เหมืองแร่|salt_works=นาเกลือ|aether_mine=เหมืองอีเธอร์
mill=โรงสี|malthouse=โรงมอลต์|butchery=โรงเชือด|tannery=โรงฟอกหนัง|spinnery=โรงปั่นด้าย|weavery=โรงทอผ้า|sawmill=โรงเลื่อย|charcoal_kiln=เตาเผาถ่าน|stoneyard=ลานตัดหิน|brickworks=โรงอิฐ|iron_smelter=โรงถลุงเหล็ก|copper_smelter=โรงถลุงทองแดง|paper_mill=โรงงานกระดาษ|glassworks=โรงงานแก้ว|aether_refinery=โรงกลั่นอีเธอร์|gear_foundry=โรงหล่อเฟือง|oil_press=โรงหีบน้ำมัน|reagent_works=โรงงานน้ำยา|steelworks=โรงงานเหล็กกล้า|wire_works=โรงงานสายไฟ|cement_kiln=เตาซีเมนต์|cell_works=โรงงานเซลล์
bakery=ร้านขนมปัง|porridge_kitchen=ครัวโจ๊ก|brewery=โรงหมักเอล|dairy=ฟาร์มนม|fish_salter=โรงดองปลาเค็ม|pickler=โรงดองผัก|sausage_maker=โรงไส้กรอก|tailor=ร้านตัดเสื้อ|cobbler=ร้านซ่อมรองเท้า|potter=โรงปั้นหม้อ|ironmonger=ร้านเครื่องเหล็ก|joinery=โรงงานเฟอร์นิเจอร์|chandlery=โรงทำเทียน|printing_house=โรงพิมพ์|glassblower=โรงเป่าแก้ว|cannery=โรงงานกระป๋อง|lampworks=โรงงานตะเกียง|clockmaker=ร้านทำนาฬิกา|artifice_works=โรงงานกลไก|apothecary=ร้านขายยา
toolsmith=ช่างตีเครื่องมือ|cooperage=โรงทำถัง|cartwright=โรงทำเกวียน|engine_works=โรงงานเครื่องยนต์|lathe_works=โรงงานกลึง|heavy_works=โรงงานหนัก
saffra_garden=สวนซาฟฟรา|mirel_terrace=ไร่ชามิเรล|luneth_grove=ป่าลูเนธ|varn_field=ทุ่งวาร์น|elowen_bog=หนองเอโลเวน|solith_mine=เหมืองโซลิธ|argen_mine=เหมืองอาร์เจน|keshite_dig=หลุมขุดเคไชต์|dravine_pit=บ่อดราไวน์|mythar_mine=เหมืองไมธาร์
spice_house=โรงเครื่องเทศ|silk_mill=โรงทอไหม|dye_works=โรงย้อมผ้า|goldsmith=ช่างทอง|silversmith=ช่างเงิน|tea_house=โรงชา|perfumery=โรงน้ำหอม|lapidary=ช่างเจียระไนอัญมณี|elixir_house=โรงยาอายุวัฒนะ|mythar_forge=โรงตีไมธาร์|filament_works=โรงงานไส้หลอด|transmutation_works=โรงงานแปรธาตุ
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "th", patterns, banned: new RegExp("ควย|เหี้ย|แม่ง|ไอ้สัส", "iu") };
