import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3 (ta): name tables, same order and length as web/src/data/names.ts.
// Places are transliterated by sound; each English syllable maps to one entry, so a generated name is the same name in this script.
const curatedPlaces: Record<string, string> = {
  k0: 'அல்டர்மீர்', k1: 'கெஸ்ரின்', k2: 'சோல்வேன்', k3: 'தால்கார்ட்', k4: 'எம்பர்வேல்',
  k0n0: 'வார்ன்', k0n1: 'ஹால்வெஷ்', k0n2: 'கோர்விஸ்', k0n3: 'பிரானாக்', k0n4: 'எல்ஸ்மீர்',
  k1n0: 'டிராவிக்', k1n1: 'செரவெல்', k1n2: 'மொரோஃபென்', k1n3: 'இஸ்ட்ரெல்', k1n4: 'க்வெல்மார்க்',
  k2n0: 'ஆஷ்கர்', k2n1: 'தமரிஸ்', k2n2: 'ஒண்ட்ரியா', k2n3: 'ஜெஃப்ரான்', k2n4: 'கால்வோஸ்',
  k3n0: 'கிரிம்ஹோல்ட்', k3n1: 'நார்விக்', k3n2: 'ஸ்கெல்டே', k3n3: 'ஹ்ரோத்மார்', k3n4: 'ஐசன்வால்ட்',
  k4n0: 'பைரான்', k4n1: 'லுமெத்', k4n2: 'சிண்ட்ரெல்', k4n3: 'வேரோமூர்', k4n4: 'சோலேஸ்',
  k0n0r0: 'ஆஷ்ஃபோர்டு பள்ளத்தாக்கு', k0n0r1: 'கிரேஃபென்',
  k0n0r0c0: 'ஆஷ்ஃபோர்டு', k0n0r0c1: 'தோர்ன்ஹோல்டு', k0n0r0c2: 'ஃபெர்ன்லி', k0n0r0c3: 'ஓக்ஹர்ஸ்ட்', k0n0r0c4: 'சால்ட்மார்ஷ்',
  k0n0r1c4: 'ரேவன்ஸ்கேட்', k0n0r0c0v1: 'மில்புரூக்',
};

const starts = 'அல் பெல் கோர் டால் எல் ஃபால் கால் ஹால் இல் கெல் லோர் மெல் நோர் ஓர் பேல் வெல்'.split(' ');
const middles = 'அ ப டெ என் ஃப க ஹ இ ல மெ ந ஒ ர செ த வெ'.split(' ');
const ends = 'பன் டென் ஃபென் கார் லென் மெர் மோன் நார் ரென் ரிஸ் சார் தென் டோர் வால் வென் வின்'.split(' ');
// Syllables are distinct on purpose; the generator still checks uniqueness on the final string and probes on a clash.

// landforms (a suffix after the name): Vale, Fen, Downs, Reach, Moor, Hollow, March
const landforms = ['பள்ளத்தாக்கு', 'சதுப்பு', 'மேடுகள்', 'கரை', 'தரிசு நிலம்', 'பள்ளம்', 'எல்லை'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=தானியம்|produce=பழம் காய்கறி|livestock=கால்நடை|fish=மீன்|fibre=நார்|timber=மரத்தடி|stone=கல்|clay=களிமண்|ore=தாது|salt=உப்பு|aether_stone=ஈதர் கல்
flour=மாவு|malt=மால்ட்|meat=இறைச்சி|hides=பச்சைத் தோல்|leather=தோல்|yarn=நூல்|cloth=துணி|lumber=அறுத்த மரம்|charcoal=கரி|cut_stone=செதுக்கிய கல்|brick=செங்கல்|iron=இரும்பு|copper=செம்பு|paper=காகிதம்|glass=கண்ணாடி|aether_fuel=ஈதர் எரிபொருள்|rune_gears=ரூன் பற்சக்கரங்கள்|sunseed_oil=சூரியவிதை எண்ணெய்|rune_steel=ரூன் எஃகு|alchemic_reagent=ரசவாத வினைப்பொருள்|mana_wire=மனா கம்பி|alchemic_cement=ரசவாத சிமெண்ட்|aether_cell=ஈதர் மின்கலம்
bread=ரொட்டி|porridge=கஞ்சி|cheese=பாலாடைக்கட்டி|salt_fish=உப்பு மீன்|sausage=தொத்திறைச்சி|pickles=ஊறுகாய்|ale=ஏல்|clothes=ஆடைகள்|shoes=காலணிகள்|pottery=மண்பாண்டம்|cookware=சமையல் பாத்திரங்கள்|candles=மெழுகுவர்த்திகள்|furniture=மரச்சாமான்கள்|pastries=இனிப்பு பேஸ்ட்ரிகள்|spirits=மது|fine_clothes=உயர்தர ஆடைகள்|soap=சோப்பு|books=புத்தகங்கள்|glassware=கண்ணாடிப் பொருட்கள்|mirrors=கண்ணாடிகள்|canned_food=டப்பா உணவு|aether_stove=ஈதர் அடுப்பு|aether_lamp=ஈதர் விளக்கு|herald_sheet=தூதர் செய்தித்தாள்|rune_clock=ரூன் கடிகாரம்|rune_cutlery=ரூன் எஃகு உணவுக் கரண்டிகள்|resonance_horn=அதிர்வு ஊதுகொம்பு|stitching_engine=தையல் இயந்திரம்|gear_cycle=பற்சக்கர மிதிவண்டி|vigor_tonic=வலிமை டானிக்
hand_tools=கைக்கருவிகள்|barrels=பீப்பாய்கள்|cart=வண்டி|mill_gear=ஆலை பற்சக்கரம்|millstone=அரைக்கல்|wagon=சரக்கு வண்டி|aether_engine=ஈதர் இயந்திரம்|aether_conduit=ஈதர் குழாய்|rune_lathe=ரூன் கடைசல்|precision_runetools=துல்லிய ரூன் கருவிகள்|aether_dynamo=ஈதர் டைனமோ|rune_frame=ரூன் எஃகு சட்டகம்
saffra=சஃப்ரா|mirel=மிரெல்|luneth=லுனெத்|varn=வர்ன்|elowen=எலோவென்|solith=சோலித்|argen=ஆர்ஜென்|keshite=கெஷைட்|dravine=திராவின்|mythar=மிதார்
saffra_spice=சஃப்ரா மசாலா|luneth_silk=லுனெத் பட்டு|varn_cloth=வர்ன் சாயமிட்ட துணி|solith_jewellery=சோலித் நகைகள்|argen_plate=ஆர்ஜென் தட்டு|mirel_tea=மிரெல் தேநீர்|saffra_perfume=சஃப்ரா நறுமணம்|argen_fittings=ஆர்ஜென் பொருத்திகள்|elowen_elixir=எலோவென் அமிழ்தம்|keshite_bearings=கெஷைட் தாங்கிகள்|mythar_alloy=மிதார் கலவை உலோகம்|dravine_filament=திராவின் இழை
`);
const facilities = nameTable(`
grain_farm=தானியப் பண்ணை|produce_farm=பழம் காய்கறிப் பண்ணை|ranch=கால்நடைப் பண்ணை|hunting_lodge=வேட்டைக் குடில்|fishery=மீன்பிடித் தளம்|fibre_farm=நார்ப் பண்ணை|logging_camp=மரம் வெட்டும் முகாம்|quarry=கல்குவாரி|clay_pit=களிமண் குழி|mine=சுரங்கம்|salt_works=உப்பளம்|aether_mine=ஈதர் சுரங்கம்
mill=மாவு ஆலை|malthouse=மால்ட் இல்லம்|butchery=இறைச்சிக்கடை|tannery=தோல் பதனிடும் நிலையம்|spinnery=நூற்பு நிலையம்|weavery=நெசவு நிலையம்|sawmill=மர அறுவை ஆலை|charcoal_kiln=கரிச் சூளை|stoneyard=கல் செதுக்கும் பட்டறை|brickworks=செங்கல் சூளை|iron_smelter=இரும்பு உருக்கு ஆலை|copper_smelter=செம்பு உருக்கு ஆலை|paper_mill=காகித ஆலை|glassworks=கண்ணாடி ஆலை|aether_refinery=ஈதர் சுத்திகரிப்பு நிலையம்|gear_foundry=பற்சக்கர வார்ப்பகம்|oil_press=எண்ணெய் செக்கு|reagent_works=வினைப்பொருள் ஆலை|steelworks=எஃகு ஆலை|wire_works=கம்பி ஆலை|cement_kiln=சிமெண்ட் சூளை|cell_works=மின்கல ஆலை
bakery=ரொட்டிக் கடை|porridge_kitchen=கஞ்சி சமையலறை|brewery=மது ஆலை|dairy=பால் பண்ணை|fish_salter=மீன் உப்பிடும் நிலையம்|pickler=ஊறுகாய் நிலையம்|sausage_maker=தொத்திறைச்சி நிலையம்|tailor=தையல்காரர்|cobbler=செருப்புத் தைப்பவர்|potter=குயவர்|ironmonger=இரும்புப் பொருள் கடை|joinery=தச்சுப் பட்டறை|chandlery=மெழுகுவர்த்திப் பட்டறை|printing_house=அச்சகம்|glassblower=கண்ணாடி ஊதுபவர்|cannery=டப்பா உணவு ஆலை|lampworks=விளக்குப் பட்டறை|clockmaker=கடிகாரப் பட்டறை|artifice_works=இயந்திரப் பட்டறை|apothecary=மருந்தகம்
toolsmith=கருவிக் கொல்லர்|cooperage=பீப்பாய்ப் பட்டறை|cartwright=வண்டிப் பட்டறை|engine_works=இயந்திர ஆலை|lathe_works=கடைசல் ஆலை|heavy_works=கனரக ஆலை
saffra_garden=சஃப்ரா தோட்டம்|mirel_terrace=மிரெல் படிநிலைத் தோட்டம்|luneth_grove=லுனெத் தோப்பு|varn_field=வர்ன் வயல்|elowen_bog=எலோவென் சதுப்பு|solith_mine=சோலித் சுரங்கம்|argen_mine=ஆர்ஜென் சுரங்கம்|keshite_dig=கெஷைட் அகழ்வு|dravine_pit=திராவின் குழி|mythar_mine=மிதார் சுரங்கம்
spice_house=மசாலா இல்லம்|silk_mill=பட்டு ஆலை|dye_works=சாயப் பட்டறை|goldsmith=பொற்கொல்லர்|silversmith=வெள்ளிக் கொல்லர்|tea_house=தேநீர் இல்லம்|perfumery=வாசனைத் திரவியப் பட்டறை|lapidary=ரத்தினம் தீட்டுபவர்|elixir_house=அமிழ்த இல்லம்|mythar_forge=மிதார் உலைக்களம்|filament_works=இழை ஆலை
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "ta", patterns, banned: new RegExp("புண்டை|ஓத்தா", "iu") };
