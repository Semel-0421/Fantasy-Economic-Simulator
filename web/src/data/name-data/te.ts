import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3 (te): name tables, same order and length as web/src/data/names.ts.
// Places are transliterated by sound; each English syllable maps to one entry, so a generated name is the same name in this script.
const curatedPlaces: Record<string, string> = {
  k0: 'అల్డర్‌మీర్', k1: 'కెస్రిన్', k2: 'సోల్వేన్', k3: 'తాల్గార్డ్', k4: 'ఎంబర్‌వేల్',
  k0n0: 'వార్న్', k0n1: 'హాల్వెష్', k0n2: 'కోర్విత్', k0n3: 'బ్రాన్నాక్', k0n4: 'ఎల్స్‌మీర్',
  k1n0: 'డ్రావిక్', k1n1: 'సెరవెల్', k1n2: 'మారోఫెన్', k1n3: 'ఇస్ట్రెల్', k1n4: 'క్వెల్‌మార్క్',
  k2n0: 'ఆష్కర్', k2n1: 'తమరిస్', k2n2: 'ఒండ్రియా', k2n3: 'జెఫ్రాన్', k2n4: 'కాల్వోస్',
  k3n0: 'గ్రిమ్‌హోల్ట్', k3n1: 'నార్విక్', k3n2: 'స్కెల్డే', k3n3: 'హ్రోత్‌మార్', k3n4: 'ఐసెన్‌వాల్డ్',
  k4n0: 'పైరాన్', k4n1: 'లుమెత్', k4n2: 'సిండ్రెల్', k4n3: 'వారోమూర్', k4n4: 'సొలేస్',
  k0n0r0: 'ఆష్‌ఫర్డ్ లోయ', k0n0r1: 'గ్రేఫెన్',
  k0n0r0c0: 'ఆష్‌ఫర్డ్', k0n0r0c1: 'థార్న్‌హోల్డ్', k0n0r0c2: 'ఫెర్న్లీ', k0n0r0c3: 'ఓక్‌హర్స్ట్', k0n0r0c4: 'సాల్ట్‌మార్ష్',
  k0n0r1c4: 'రేవెన్స్‌గేట్', k0n0r0c0v1: 'మిల్‌బ్రూక్',
};

const starts = 'అల్ బెల్ కోర్ డాల్ ఎల్ ఫాల్ గాల్ హాల్ ఇల్ కెల్ లోర్ మెల్ నోర్ ఓర్ పెల్ వెల్'.split(' ');
const middles = 'అ బ డె ఎన్ ఫ గ హ ఇ ల మె న ఒ ర సె త వె'.split(' ');
const ends = 'బన్ డెన్ ఫెన్ గార్ లెన్ మెర్ మోన్ నార్ రెన్ రిస్ సార్ టెన్ టోర్ వాల్ వెన్ విన్'.split(' ');
// Syllables are distinct on purpose; the generator still checks uniqueness on the final string and probes on a clash.

// landforms (a suffix after the name): Vale, Fen, Downs, Reach, Moor, Hollow, March
const landforms = ['లోయ', 'బురదనేల', 'మెట్టలు', 'తీరం', 'బీడుభూమి', 'పల్లం', 'సరిహద్దు'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=ధాన్యం|produce=పండ్లు కూరగాయలు|livestock=పశువులు|fish=చేప|fibre=నార|timber=దుంగలు|stone=రాయి|clay=మట్టి|ore=ఖనిజం|salt=ఉప్పు|aether_stone=ఈథర్ రాయి
flour=పిండి|malt=మాల్ట్|meat=మాంసం|hides=పచ్చి చర్మం|leather=తోలు|yarn=నూలు|cloth=వస్త్రం|lumber=కోసిన కలప|charcoal=బొగ్గు|cut_stone=చెక్కిన రాయి|brick=ఇటుక|iron=ఇనుము|copper=రాగి|paper=కాగితం|glass=గాజు|aether_fuel=ఈథర్ ఇంధనం|rune_gears=రూన్ గేర్లు|sunseed_oil=సూర్యవిత్తన నూనె|rune_steel=రూన్ ఉక్కు|alchemic_reagent=రసవాద కారకం|mana_wire=మన తీగ|alchemic_cement=రసవాద సిమెంట్|aether_cell=ఈథర్ సెల్
bread=రొట్టె|porridge=గంజి|cheese=జున్ను|salt_fish=ఉప్పు చేప|sausage=సాసేజ్|pickles=ఊరగాయలు|ale=ఏల్|clothes=బట్టలు|shoes=చెప్పులు|pottery=మట్టి పాత్రలు|cookware=వంట పాత్రలు|candles=కొవ్వొత్తులు|furniture=ఫర్నిచర్|pastries=పేస్ట్రీలు|spirits=మద్యం|fine_clothes=మేలైన బట్టలు|soap=సబ్బు|books=పుస్తకాలు|glassware=గాజు సామాన్లు|mirrors=అద్దాలు|canned_food=డబ్బా ఆహారం|aether_stove=ఈథర్ పొయ్యి|aether_lamp=ఈథర్ దీపం|herald_sheet=దూత పత్రిక|rune_clock=రూన్ గడియారం|rune_cutlery=రూన్ ఉక్కు చెంచా కత్తులు|resonance_horn=ప్రతిధ్వని కొమ్ము|stitching_engine=కుట్టు యంత్రం|gear_cycle=గేర్ సైకిల్|vigor_tonic=శక్తి టానిక్
hand_tools=చేతి పనిముట్లు|barrels=పీపాలు|cart=బండి|mill_gear=మిల్లు గేరు|millstone=తిరగలి|wagon=సరకు బండి|aether_engine=ఈథర్ ఇంజిన్|aether_conduit=ఈథర్ గొట్టం|rune_lathe=రూన్ లేత్|precision_runetools=ఖచ్చితమైన రూన్ పనిముట్లు|aether_dynamo=ఈథర్ డైనమో|rune_frame=రూన్ ఉక్కు చట్రం
saffra=సఫ్రా|mirel=మిరెల్|luneth=లునెత్|varn=వర్న్|elowen=ఎలోవెన్|solith=సోలిత్|argen=ఆర్జెన్|keshite=కెషైట్|dravine=ద్రవిన్|mythar=మిథార్
saffra_spice=సఫ్రా మసాలా|luneth_silk=లునెత్ పట్టు|varn_cloth=వర్న్ అద్దిన వస్త్రం|solith_jewellery=సోలిత్ నగలు|argen_plate=ఆర్జెన్ పళ్ళెం|mirel_tea=మిరెల్ టీ|saffra_perfume=సఫ్రా పరిమళం|argen_fittings=ఆర్జెన్ అమరికలు|elowen_elixir=ఎలోవెన్ అమృతం|keshite_bearings=కెషైట్ బేరింగులు|mythar_alloy=మిథార్ మిశ్రమ లోహం|dravine_filament=ద్రవిన్ తంతు
`);
const facilities = nameTable(`
grain_farm=ధాన్యం పొలం|produce_farm=పండ్లు కూరగాయల పొలం|ranch=పశువుల క్షేత్రం|hunting_lodge=వేట కుటీరం|fishery=చేపల క్షేత్రం|fibre_farm=నార పొలం|logging_camp=కలప నరికే శిబిరం|quarry=రాతి క్వారీ|clay_pit=మట్టి గుంత|mine=గని|salt_works=ఉప్పు కొలను|aether_mine=ఈథర్ గని
mill=పిండి మిల్లు|malthouse=మాల్ట్ గృహం|butchery=కసాయి దుకాణం|tannery=తోలు శుద్ధి కేంద్రం|spinnery=నూలు వడికే కేంద్రం|weavery=నేత కేంద్రం|sawmill=కలప కోత మిల్లు|charcoal_kiln=బొగ్గు బట్టీ|stoneyard=రాతి చెక్కే కేంద్రం|brickworks=ఇటుక బట్టీ|iron_smelter=ఇనుము కరిగించే కేంద్రం|copper_smelter=రాగి కరిగించే కేంద్రం|paper_mill=కాగితం మిల్లు|glassworks=గాజు కర్మాగారం|aether_refinery=ఈథర్ శుద్ధి కేంద్రం|gear_foundry=గేర్ పోత కేంద్రం|oil_press=నూనె గానుగ|reagent_works=కారకాల కర్మాగారం|steelworks=ఉక్కు కర్మాగారం|wire_works=తీగల కర్మాగారం|cement_kiln=సిమెంట్ బట్టీ|cell_works=సెల్ కర్మాగారం
bakery=బేకరీ|porridge_kitchen=గంజి వంటశాల|brewery=మద్యం తయారీ కేంద్రం|dairy=పాల కేంద్రం|fish_salter=చేప ఉప్పు కేంద్రం|pickler=ఊరగాయ కేంద్రం|sausage_maker=సాసేజ్ కేంద్రం|tailor=టైలర్|cobbler=చెప్పులు కుట్టేవాడు|potter=కుమ్మరి|ironmonger=ఇనుప సామాన్ల దుకాణం|joinery=వడ్రంగి కేంద్రం|chandlery=కొవ్వొత్తుల కేంద్రం|printing_house=ముద్రణాలయం|glassblower=గాజు ఊదేవాడు|cannery=డబ్బా ఆహార కర్మాగారం|lampworks=దీపాల కేంద్రం|clockmaker=గడియారాల వాడు|artifice_works=యంత్ర కేంద్రం|apothecary=ఔషధశాల
toolsmith=పనిముట్ల కమ్మరి|cooperage=పీపాల కేంద్రం|cartwright=బండ్ల కేంద్రం|engine_works=ఇంజిన్ కర్మాగారం|lathe_works=లేత్ కర్మాగారం|heavy_works=భారీ కర్మాగారం
saffra_garden=సఫ్రా తోట|mirel_terrace=మిరెల్ మెట్ల తోట|luneth_grove=లునెత్ వనం|varn_field=వర్న్ పొలం|elowen_bog=ఎలోవెన్ చిత్తడి|solith_mine=సోలిత్ గని|argen_mine=ఆర్జెన్ గని|keshite_dig=కెషైట్ తవ్వకం|dravine_pit=ద్రవిన్ గుంత|mythar_mine=మిథార్ గని
spice_house=మసాలా గృహం|silk_mill=పట్టు మిల్లు|dye_works=రంగుల కేంద్రం|goldsmith=స్వర్ణకారుడు|silversmith=వెండి పనివాడు|tea_house=టీ గృహం|perfumery=పరిమళ కేంద్రం|lapidary=రత్నాల సానబెట్టేవాడు|elixir_house=అమృత గృహం|mythar_forge=మిథార్ కొలిమి|filament_works=తంతు కర్మాగారం
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "te", patterns, banned: new RegExp("లంజ|దెంగు", "iu") };
