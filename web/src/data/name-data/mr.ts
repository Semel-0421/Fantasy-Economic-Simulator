import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: mr name tables, same order and length as web/src/data/names.ts. Places are transliterated by sound.
const curatedPlaces: Record<string, string> = {
  k0: 'ऍल्डरमीयर', k1: 'केसरिन', k2: 'सोलवेन', k3: 'थालगार्ड', k4: 'एम्बरवेल',
  k0n0: 'वार्न', k0n1: 'हल्वेश', k0n2: 'कॉर्विथ', k0n3: 'ब्रॅनॉक', k0n4: 'एल्समीयर',
  k1n0: 'द्रविक', k1n1: 'सेरावेल', k1n2: 'मोरोफेन', k1n3: 'इस्त्रेल', k1n4: 'क्वेलमार्क',
  k2n0: 'अश्कर', k2n1: 'तामारिस', k2n2: 'ऑन्ड्रिया', k2n3: 'झेफ्रान', k2n4: 'कॅल्वोस',
  k3n0: 'ग्रिमहोल्ट', k3n1: 'नॉर्विक', k3n2: 'स्केल्डे', k3n3: 'रोथमार', k3n4: 'आयझनवाल्ड',
  k4n0: 'पिरान', k4n1: 'लुमेथ', k4n2: 'सिंड्रेल', k4n3: 'वॅरोमूर', k4n4: 'सोलेस',
  k0n0r0: 'ऍशफर्ड दरी', k0n0r1: 'ग्रेफेन', k0n0r0c0: 'ऍशफर्ड', k0n0r0c1: 'थॉर्नहोल्ड', k0n0r0c2: 'फर्नली',
  k0n0r0c3: 'ओकहर्स्ट', k0n0r0c4: 'सॉल्टमार्श', k0n0r1c4: 'रेव्हन्सगेट', k0n0r0c0v1: 'मिलब्रुक',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = 'अल बेल कोर दल एल फल गल हल इल केल लोर मेल नोर ओर पेल वेल'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = 'अ बा दे एन फा गा हा इ ला मे ना ओ रा से ता वे'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = 'बन डेन फेन गर लेन मेर मोन नर रेन रिस सर टेन टोर वल वेन विन'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['दरी', 'दलदल', 'टेकड्या', 'विस्तार', 'माळरान', 'खळगा', 'सीमाप्रदेश'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=धान्य|produce=फळे-भाज्या|livestock=पशुधन|fish=मासे|fibre=तंतू|timber=ओंडके|stone=दगड|clay=चिकणमाती|ore=धातुक|salt=मीठ|aether_stone=ईथर दगड
flour=पीठ|malt=माल्ट|meat=मांस|hides=कच्ची कातडी|leather=चामडे|yarn=सूत|cloth=कापडाचा तागा|lumber=कापलेले लाकूड|charcoal=लाकडी कोळसा|cut_stone=घडवलेला दगड|brick=वीट|iron=लोखंड|copper=तांबे|paper=कागद|glass=काच|aether_fuel=ईथर इंधन|rune_gears=रून गिअर|sunseed_oil=सूर्यबीज तेल|rune_steel=रून पोलाद|alchemic_reagent=कीमयागार अभिकर्मक|mana_wire=मन तार|alchemic_cement=कीमयागार सिमेंट|aether_cell=ईथर सेल
bread=भाकरी|porridge=लापशी|cheese=चीज|salt_fish=खारवलेले मासे|sausage=सॉसेज|pickles=लोणची|ale=एल|clothes=कपडे|shoes=बूट|pottery=मातीची भांडी|cookware=स्वयंपाकाची भांडी|candles=मेणबत्त्या|furniture=फर्निचर|pastries=पेस्ट्री|spirits=मद्य|fine_clothes=उंची कपडे|soap=साबण|books=पुस्तके|glassware=काचेची भांडी|mirrors=आरसे|canned_food=डबाबंद अन्न|aether_stove=ईथर चूल|aether_lamp=ईथर दिवा|herald_sheet=दूतपत्र|rune_clock=रून घड्याळ|rune_cutlery=रून पोलादी चमचे-सुऱ्या|resonance_horn=अनुनाद शिंग|stitching_engine=शिवण यंत्र|gear_cycle=गिअर सायकल|vigor_tonic=स्फूर्ती टॉनिक
hand_tools=हातची अवजारे|barrels=पिंपे|cart=गाडा|mill_gear=गिरणीचा गिअर|millstone=जाते|wagon=मालगाडी|aether_engine=ईथर इंजिन|aether_conduit=ईथर नलिका|rune_lathe=रून लेथ|precision_runetools=अचूक रून अवजारे|aether_dynamo=ईथर डायनॅमो|rune_frame=रून पोलादी सांगाडा
saffra=सफ्रा|mirel=मिरेल|luneth=लुनेथ|varn=वर्न|elowen=एलोवेन|solith=सोलिथ|argen=आर्जेन|keshite=केशाइट|dravine=द्रविन|mythar=मिथार
saffra_spice=सफ्रा मसाला|luneth_silk=लुनेथ रेशीम|varn_cloth=वर्न रंगवलेले कापड|solith_jewellery=सोलिथ दागिने|argen_plate=आर्जेन ताट|mirel_tea=मिरेल चहा|saffra_perfume=सफ्रा अत्तर|argen_fittings=आर्जेन जोडणी साहित्य|elowen_elixir=एलोवेन अमृत|keshite_bearings=केशाइट बेअरिंग|mythar_alloy=मिथार संमिश्र धातू|dravine_filament=द्रविन तंतू
`);
const facilities = nameTable(`
grain_farm=धान्य शेत|produce_farm=फळे-भाजी शेत|ranch=पशुपालन फार्म|hunting_lodge=शिकार झोपडी|fishery=मत्स्य क्षेत्र|fibre_farm=तंतू शेत|logging_camp=लाकूडतोड छावणी|quarry=दगडखाण|clay_pit=चिकणमाती खड्डा|mine=खाण|salt_works=मिठागर|aether_mine=ईथर खाण
mill=पीठगिरणी|malthouse=माल्ट घर|butchery=खाटीकखाना|tannery=कातडी कमावण्याचे केंद्र|spinnery=सूत कताई घर|weavery=विणकाम घर|sawmill=करवत गिरणी|charcoal_kiln=कोळसा भट्टी|stoneyard=दगड घडवण्याचे केंद्र|brickworks=वीटभट्टी|iron_smelter=लोखंड वितळवण्याची भट्टी|copper_smelter=तांबे वितळवण्याची भट्टी|paper_mill=कागद गिरणी|glassworks=काच कारखाना|aether_refinery=ईथर शुद्धीकरण केंद्र|gear_foundry=गिअर ओतशाळा|oil_press=तेल घाणा|reagent_works=अभिकर्मक कारखाना|steelworks=पोलाद कारखाना|wire_works=तार कारखाना|cement_kiln=सिमेंट भट्टी|cell_works=सेल कारखाना
bakery=बेकरी|porridge_kitchen=लापशी स्वयंपाकघर|brewery=मद्यनिर्मिती केंद्र|dairy=दुग्धशाळा|fish_salter=मासे खारवण्याचे केंद्र|pickler=लोणची केंद्र|sausage_maker=सॉसेज केंद्र|tailor=शिंपी|cobbler=चांभार|potter=कुंभार|ironmonger=लोखंडी सामानाचे दुकान|joinery=सुतारकाम केंद्र|chandlery=मेणबत्ती केंद्र|printing_house=छापखाना|glassblower=काच फुंकणारा|cannery=डबाबंदी कारखाना|lampworks=दिव्यांची कार्यशाळा|clockmaker=घड्याळजी|artifice_works=यंत्र कार्यशाळा|apothecary=औषधालय
toolsmith=अवजार लोहार|cooperage=पिंप कार्यशाळा|cartwright=गाडी कार्यशाळा|engine_works=इंजिन कारखाना|lathe_works=लेथ कारखाना|heavy_works=अवजड कारखाना
saffra_garden=सफ्रा बाग|mirel_terrace=मिरेल पायरी बाग|luneth_grove=लुनेथ राई|varn_field=वर्न शेत|elowen_bog=एलोवेन दलदल|solith_mine=सोलिथ खाण|argen_mine=आर्जेन खाण|keshite_dig=केशाइट उत्खनन|dravine_pit=द्रविन खड्डा|mythar_mine=मिथार खाण
spice_house=मसाल्याचे घर|silk_mill=रेशीम गिरणी|dye_works=रंगशाळा|goldsmith=सोनार|silversmith=चांदीकाम करणारा|tea_house=चहाघर|perfumery=अत्तर केंद्र|lapidary=रत्न घडवणारा|elixir_house=अमृत घर|mythar_forge=मिथार भट्टी|filament_works=तंतू कारखाना
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "mr", patterns, banned: new RegExp("चूतिया|भोसडी", "iu") };
