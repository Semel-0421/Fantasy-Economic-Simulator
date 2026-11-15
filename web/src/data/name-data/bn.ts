import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: bn name tables, same order and length as web/src/data/names.ts. Places are transliterated by sound.
const curatedPlaces: Record<string, string> = {
  k0: 'অল্ডারমিয়ার', k1: 'কেসরিন', k2: 'সলভেন', k3: 'থালগার্ড', k4: 'এমবারভেল',
  k0n0: 'ভার্ন', k0n1: 'হালভেশ', k0n2: 'কর্উইথ', k0n3: 'ব্র্যানক', k0n4: 'এলসমিয়ার',
  k1n0: 'ড্রাভিক', k1n1: 'সেরাভেল', k1n2: 'মোরোফেন', k1n3: 'ইস্ট্রেল', k1n4: 'কুয়েলমার্ক',
  k2n0: 'আশকার', k2n1: 'তামারিস', k2n2: 'অন্ড্রিয়া', k2n3: 'জেফ্রান', k2n4: 'ক্যালভোস',
  k3n0: 'গ্রিমহোল্ট', k3n1: 'নরভিক', k3n2: 'স্কেল্ডে', k3n3: 'রথমার', k3n4: 'আইজেনওয়াল্ড',
  k4n0: 'পিরান', k4n1: 'লুমেথ', k4n2: 'সিন্ড্রেল', k4n3: 'ভ্যারোমুর', k4n4: 'সোলেস',
  k0n0r0: 'অ্যাশফোর্ড উপত্যকা', k0n0r1: 'গ্রেফেন', k0n0r0c0: 'অ্যাশফোর্ড', k0n0r0c1: 'থর্নহোল্ড', k0n0r0c2: 'ফার্নলি',
  k0n0r0c3: 'ওকহার্স্ট', k0n0r0c4: 'সল্টমার্শ', k0n0r1c4: 'রেভেনসগেট', k0n0r0c0v1: 'মিলব্রুক',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = 'অল বেল কর ডাল এল ফাল গাল হাল ইল কেল লর মেল নর অর পেল ভেল'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = 'অ বা দে এন ফা গা হা ই লা মে না ও রা সে তা ভে'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = 'বান ডেন ফেন গার লেন মের মন নার রেন রিস সার টেন টর ভাল ভেন উইন'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['উপত্যকা', 'জলাভূমি', 'টিলা', 'বিস্তার', 'প্রান্তর', 'খাদ', 'সীমান্ত'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=শস্য|produce=ফলমূল ও সবজি|livestock=গবাদি পশু|fish=মাছ|fibre=তন্তু|timber=গাছের গুঁড়ি|stone=পাথর|clay=কাদামাটি|ore=আকরিক|salt=লবণ|aether_stone=ইথার পাথর
flour=ময়দা|malt=মল্ট|meat=মাংস|hides=কাঁচা চামড়া|leather=চামড়া|yarn=সুতা|cloth=কাপড়|lumber=কাটা কাঠ|charcoal=কাঠকয়লা|cut_stone=কাটা পাথর|brick=ইট|iron=লোহা|copper=তামা|paper=কাগজ|glass=কাচ|aether_fuel=ইথার জ্বালানি|rune_gears=রুন গিয়ার|sunseed_oil=সূর্যবীজ তেল|rune_steel=রুন ইস্পাত|alchemic_reagent=রসায়নিক বিকারক|mana_wire=মানা তার|alchemic_cement=রসায়নিক সিমেন্ট|aether_cell=ইথার সেল
bread=রুটি|porridge=জাউ|cheese=পনির|salt_fish=লবণাক্ত মাছ|sausage=সসেজ|pickles=আচার|ale=এল|clothes=পোশাক|shoes=জুতা|pottery=মাটির পাত্র|cookware=রান্নার সরঞ্জাম|candles=মোমবাতি|furniture=আসবাব|pastries=পেস্ট্রি|spirits=কড়া পানীয়|fine_clothes=দামি পোশাক|soap=সাবান|books=বই|glassware=কাচের জিনিস|mirrors=আয়না|canned_food=টিনজাত খাবার|aether_stove=ইথার চুলা|aether_lamp=ইথার বাতি|herald_sheet=বার্তাবাহক পত্র|rune_clock=রুন ঘড়ি|rune_cutlery=রুন ইস্পাতের কাঁটাচামচ-ছুরি|resonance_horn=অনুনাদ শিঙা|stitching_engine=সেলাই যন্ত্র|gear_cycle=গিয়ার সাইকেল|vigor_tonic=তেজবর্ধক টনিক
hand_tools=হাতিয়ার|barrels=পিপা|cart=ঠেলাগাড়ি|mill_gear=কলের গিয়ার|millstone=জাঁতা|wagon=মালবাহী গাড়ি|aether_engine=ইথার ইঞ্জিন|aether_conduit=ইথার নল|rune_lathe=রুন লেদ|precision_runetools=নিখুঁত রুন যন্ত্র|aether_dynamo=ইথার ডায়নামো|rune_frame=রুন ইস্পাতের কাঠামো
saffra=সাফ্রা|mirel=মিরেল|luneth=লুনেথ|varn=ভার্ন|elowen=এলোওয়েন|solith=সোলিথ|argen=আর্জেন|keshite=কেশাইট|dravine=দ্রাভিন|mythar=মিথার
saffra_spice=সাফ্রা মশলা|luneth_silk=লুনেথ রেশম|varn_cloth=ভার্ন রঙ করা কাপড়|solith_jewellery=সোলিথ গয়না|argen_plate=আর্জেন থালা|mirel_tea=মিরেল চা|saffra_perfume=সাফ্রা আতর|argen_fittings=আর্জেন সরঞ্জাম|elowen_elixir=এলোওয়েন অমৃত|keshite_bearings=কেশাইট বিয়ারিং|mythar_alloy=মিথার সংকর ধাতু|dravine_filament=দ্রাভিন সুতো
`);
const facilities = nameTable(`
grain_farm=শস্যখেত|produce_farm=ফল-সবজির খামার|ranch=পশুখামার|hunting_lodge=শিকারের কুটির|fishery=মৎস্যক্ষেত্র|fibre_farm=তন্তুর খামার|logging_camp=কাঠ কাটার শিবির|quarry=পাথরের খাদান|clay_pit=কাদামাটির গর্ত|mine=খনি|salt_works=লবণ কারখানা|aether_mine=ইথার খনি
mill=আটাকল|malthouse=মল্টঘর|butchery=কসাইখানা|tannery=চামড়া কারখানা|spinnery=সুতা কাটার ঘর|weavery=তাঁতঘর|sawmill=করাতকল|charcoal_kiln=কাঠকয়লার ভাটা|stoneyard=পাথর কাটার কারখানা|brickworks=ইটভাটা|iron_smelter=লোহা গলানোর চুল্লি|copper_smelter=তামা গলানোর চুল্লি|paper_mill=কাগজকল|glassworks=কাচ কারখানা|aether_refinery=ইথার শোধনাগার|gear_foundry=গিয়ার ঢালাইঘর|oil_press=তেলের কল|reagent_works=বিকারক কারখানা|steelworks=ইস্পাত কারখানা|wire_works=তার কারখানা|cement_kiln=সিমেন্ট ভাটা|cell_works=সেল কারখানা
bakery=রুটির দোকান|porridge_kitchen=জাউ রান্নাঘর|brewery=মদ তৈরির কারখানা|dairy=দুগ্ধশালা|fish_salter=মাছ লবণ দেওয়ার ঘর|pickler=আচারঘর|sausage_maker=সসেজ তৈরির ঘর|tailor=দর্জি|cobbler=মুচি|potter=কুমোর|ironmonger=লোহার জিনিসের দোকান|joinery=কাঠমিস্ত্রির কারখানা|chandlery=মোমবাতির কারখানা|printing_house=ছাপাখানা|glassblower=কাচ ফোলানোর কারিগর|cannery=টিনজাত কারখানা|lampworks=বাতির কারখানা|clockmaker=ঘড়ির কারিগর|artifice_works=যন্ত্র কারখানা|apothecary=ওষুধের দোকান
toolsmith=হাতিয়ার কামার|cooperage=পিপার কারখানা|cartwright=গাড়ির কারখানা|engine_works=ইঞ্জিন কারখানা|lathe_works=লেদ কারখানা|heavy_works=ভারী কারখানা
saffra_garden=সাফ্রা বাগান|mirel_terrace=মিরেল ধাপ-বাগান|luneth_grove=লুনেথ কুঞ্জ|varn_field=ভার্ন খেত|elowen_bog=এলোওয়েন জলাভূমি|solith_mine=সোলিথ খনি|argen_mine=আর্জেন খনি|keshite_dig=কেশাইট খনন|dravine_pit=দ্রাভিন গর্ত|mythar_mine=মিথার খনি
spice_house=মশলাঘর|silk_mill=রেশমকল|dye_works=রঙের কারখানা|goldsmith=স্বর্ণকার|silversmith=রৌপ্যকার|tea_house=চা-ঘর|perfumery=আতরঘর|lapidary=রত্ন কাটার কারিগর|elixir_house=অমৃত ঘর|mythar_forge=মিথার কামারশালা|filament_works=সুতোর কারখানা
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "bn", patterns, banned: new RegExp("চোদা|মাগী", "iu") };
