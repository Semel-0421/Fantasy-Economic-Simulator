import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: hi name tables, same order and length as web/src/data/names.ts. Places are transliterated by sound.
const curatedPlaces: Record<string, string> = {
  k0: 'ऐल्डरमीयर', k1: 'केसरिन', k2: 'सोलवेन', k3: 'थालगार्ड', k4: 'एम्बरवेल',
  k0n0: 'वार्न', k0n1: 'हल्वेश', k0n2: 'कॉर्विथ', k0n3: 'ब्रैनॉक', k0n4: 'एल्समीयर',
  k1n0: 'द्रविक', k1n1: 'सेरावेल', k1n2: 'मोरोफेन', k1n3: 'इस्त्रेल', k1n4: 'क्वेलमार्क',
  k2n0: 'अश्कर', k2n1: 'तामारिस', k2n2: 'ओन्ड्रिया', k2n3: 'ज़ेफ़्रान', k2n4: 'कैल्वोस',
  k3n0: 'ग्रिमहोल्ट', k3n1: 'नॉर्विक', k3n2: 'स्केल्डे', k3n3: 'रोथमार', k3n4: 'आइज़नवाल्ड',
  k4n0: 'पिरान', k4n1: 'लुमेथ', k4n2: 'सिंड्रेल', k4n3: 'वैरोमूर', k4n4: 'सोलेस',
  k0n0r0: 'ऐशफ़ोर्ड घाटी', k0n0r1: 'ग्रेफ़ेन', k0n0r0c0: 'ऐशफ़ोर्ड', k0n0r0c1: 'थॉर्नहोल्ड', k0n0r0c2: 'फ़र्नली',
  k0n0r0c3: 'ओकहर्स्ट', k0n0r0c4: 'सॉल्टमार्श', k0n0r1c4: 'रेवन्सगेट', k0n0r0c0v1: 'मिलब्रुक',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = 'अल बेल कोर दल एल फल गल हल इल केल लोर मेल नोर ओर पेल वेल'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = 'अ बा दे एन फा गा हा इ ला मे ना ओ रा से ता वे'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = 'बन डेन फेन गर लेन मेर मोन नर रेन रिस सर टेन टोर वल वेन विन'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['घाटी', 'दलदल', 'टीले', 'विस्तार', 'बंजर भूमि', 'खोह', 'सीमांत'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=अनाज|produce=फल-सब्ज़ी|livestock=पशुधन|fish=मछली|fibre=रेशा|timber=लट्ठे|stone=पत्थर|clay=मिट्टी|ore=अयस्क|salt=नमक|aether_stone=ईथर पत्थर
flour=आटा|malt=माल्ट|meat=मांस|hides=कच्ची खाल|leather=चमड़ा|yarn=सूत|cloth=कपड़े का थान|lumber=चिरी लकड़ी|charcoal=लकड़ी का कोयला|cut_stone=तराशा पत्थर|brick=ईंट|iron=लोहा|copper=तांबा|paper=काग़ज़|glass=काँच|aether_fuel=ईथर ईंधन|rune_gears=रून गियर|sunseed_oil=सूर्यबीज तेल|rune_steel=रून स्टील|alchemic_reagent=कीमियाई अभिकर्मक|mana_wire=मन तार|alchemic_cement=कीमियाई सीमेंट|aether_cell=ईथर सेल
bread=रोटी|porridge=दलिया|cheese=पनीर|salt_fish=नमकीन मछली|sausage=सॉसेज|pickles=अचार|ale=एल|clothes=कपड़े|shoes=जूते|pottery=मिट्टी के बर्तन|cookware=रसोई के बर्तन|candles=मोमबत्तियाँ|furniture=फ़र्नीचर|pastries=पेस्ट्री|spirits=शराब|fine_clothes=बढ़िया कपड़े|soap=साबुन|books=किताबें|glassware=काँच के बर्तन|mirrors=आईने|canned_food=डिब्बाबंद भोजन|aether_stove=ईथर चूल्हा|aether_lamp=ईथर दीपक|herald_sheet=संदेशवाहक पत्र|rune_clock=रून घड़ी|rune_cutlery=रून स्टील के छुरी-काँटे|resonance_horn=अनुनाद सींग|stitching_engine=सिलाई मशीन|gear_cycle=गियर साइकिल|vigor_tonic=स्फूर्ति टॉनिक
hand_tools=हाथ के औज़ार|barrels=पीपे|cart=ठेला|mill_gear=चक्की का गियर|millstone=चक्की का पाट|wagon=माल गाड़ी|aether_engine=ईथर इंजन|aether_conduit=ईथर नली|rune_lathe=रून खराद|precision_runetools=सटीक रून औज़ार|aether_dynamo=ईथर डायनेमो|rune_frame=रून स्टील ढाँचा
saffra=सफ़्रा|mirel=मिरेल|luneth=लुनेथ|varn=वर्न|elowen=एलोवेन|solith=सोलिथ|argen=आर्जेन|keshite=केशाइट|dravine=द्रविन|mythar=मिथार
saffra_spice=सफ़्रा मसाला|luneth_silk=लुनेथ रेशम|varn_cloth=वर्न रंगा कपड़ा|solith_jewellery=सोलिथ गहने|argen_plate=आर्जेन थाली|mirel_tea=मिरेल चाय|saffra_perfume=सफ़्रा इत्र|argen_fittings=आर्जेन फिटिंग|elowen_elixir=एलोवेन अमृत|keshite_bearings=केशाइट बेयरिंग|mythar_alloy=मिथार मिश्रधातु|dravine_filament=द्रविन तंतु
`);
const facilities = nameTable(`
grain_farm=अनाज का खेत|produce_farm=फल-सब्ज़ी का खेत|ranch=पशुपालन फ़ार्म|hunting_lodge=शिकार कुटी|fishery=मत्स्य क्षेत्र|fibre_farm=रेशा खेत|logging_camp=लकड़ी कटाई शिविर|quarry=पत्थर खदान|clay_pit=मिट्टी का गड्ढा|mine=खान|salt_works=नमक कारखाना|aether_mine=ईथर खान
mill=चक्की घर|malthouse=माल्ट घर|butchery=बूचड़खाना|tannery=चर्म शोधनशाला|spinnery=सूत कताई घर|weavery=बुनाई घर|sawmill=आरा मिल|charcoal_kiln=कोयला भट्टी|stoneyard=पत्थर तराश कार्यशाला|brickworks=ईंट भट्टा|iron_smelter=लोहा गलाने की भट्टी|copper_smelter=तांबा गलाने की भट्टी|paper_mill=काग़ज़ मिल|glassworks=काँच कारखाना|aether_refinery=ईथर रिफ़ाइनरी|gear_foundry=गियर ढलाईघर|oil_press=तेल कोल्हू|reagent_works=अभिकर्मक कारखाना|steelworks=इस्पात कारखाना|wire_works=तार कारखाना|cement_kiln=सीमेंट भट्टी|cell_works=सेल कारखाना
bakery=बेकरी|porridge_kitchen=दलिया रसोई|brewery=शराब भट्टी|dairy=डेयरी|fish_salter=मछली नमकीन घर|pickler=अचार घर|sausage_maker=सॉसेज घर|tailor=दर्ज़ी|cobbler=मोची|potter=कुम्हार|ironmonger=लोहे के सामान की दुकान|joinery=बढ़ईगीरी|chandlery=मोमबत्ती कार्यशाला|printing_house=छापाखाना|glassblower=काँच फूँकने वाला|cannery=डिब्बाबंदी कारखाना|lampworks=दीपक कार्यशाला|clockmaker=घड़ीसाज़|artifice_works=यंत्र कार्यशाला|apothecary=औषधालय
toolsmith=औज़ार लोहार|cooperage=पीपा कार्यशाला|cartwright=गाड़ी कार्यशाला|engine_works=इंजन कारखाना|lathe_works=खराद कारखाना|heavy_works=भारी कारखाना
saffra_garden=सफ़्रा बाग़|mirel_terrace=मिरेल सीढ़ीदार बागान|luneth_grove=लुनेथ वन|varn_field=वर्न खेत|elowen_bog=एलोवेन दलदल|solith_mine=सोलिथ खान|argen_mine=आर्जेन खान|keshite_dig=केशाइट खुदाई|dravine_pit=द्रविन गड्ढा|mythar_mine=मिथार खान
spice_house=मसाला घर|silk_mill=रेशम मिल|dye_works=रंगाई घर|goldsmith=सुनार|silversmith=चाँदी का कारीगर|tea_house=चाय घर|perfumery=इत्र घर|lapidary=रत्न तराश|elixir_house=अमृत घर|mythar_forge=मिथार भट्टी|filament_works=तंतु कारखाना
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "hi", patterns, banned: new RegExp("चूतिया|भोसड़ी", "iu") };
