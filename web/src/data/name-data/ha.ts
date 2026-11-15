import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: ha name tables. Latin script: the English fantasy place names are kept, so there are
// no curatedPlaces/starts/middles/ends. Same order and length as web/src/data/names.ts.

// landforms (7): a prefix before the place name
const landforms = ['Kwari', 'Fadama', 'Tuddai', 'Yanki', 'Fili', 'Rami', 'Iyaka'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${landform} ${name}` };
const goods = nameTable(`
grain=Hatsi|produce=Kayan lambu da 'ya'yan itace|livestock=Dabbobi|fish=Kifi|fibre=Zare|timber=Gungume|stone=Dutse|clay=Yumɓu|ore=Tama|salt=Gishiri|aether_stone=Dutsen aether
flour=Gari|malt=Malt|meat=Nama|hides=Fatun dabbobi|leather=Fata|yarn=Zaren auduga|cloth=Yadi|lumber=Allunan katako|charcoal=Gawayi|cut_stone=Dutsen da aka sassaka|brick=Bulo|iron=Ƙarfe|copper=Tagulla|paper=Takarda|glass=Gilashi|aether_fuel=Mai na aether|rune_gears=Giya-giyan rune|sunseed_oil=Man irin rana|rune_steel=Ƙarfen rune|alchemic_reagent=Sinadarin alchemy|mana_wire=Wayar mana|alchemic_cement=Siminti na alchemy|aether_cell=Kwayar aether
bread=Burodi|porridge=Tuwo|cheese=Cuku|salt_fish=Kifin gishiri|sausage=Tsiran alade|pickles=Kayan tsami|ale=Giyar ale|clothes=Tufafi|shoes=Takalma|pottery=Tukwane|cookware=Kayan girki|candles=Kyandirori|furniture=Kayan daki|pastries=Kayan gasa mai zaki|spirits=Barasa|fine_clothes=Tufafi masu kyau|soap=Sabulu|books=Littattafai|glassware=Kayan gilashi|mirrors=Madubai|canned_food=Abincin gwangwani|aether_stove=Murhun aether|aether_lamp=Fitilar aether|herald_sheet=Takardar sarki|rune_clock=Agogon rune|rune_cutlery=Cokula da wuƙaƙen ƙarfen rune|resonance_horn=Ƙahon amsa-sauti|stitching_engine=Injin ɗinki|gear_cycle=Keken gear|vigor_tonic=Maganin ƙarfi
hand_tools=Kayan hannu|barrels=Ganguna|cart=Keken ɗaukar kaya|mill_gear=Giyar injin niƙa|millstone=Dutsen niƙa|wagon=Babban keken dawaki|aether_engine=Injin aether|aether_conduit=Bututun aether|rune_lathe=Na'urar rune ta sassaƙa|precision_runetools=Kayan rune na daidaito|aether_dynamo=Injin lantarki na aether|rune_frame=Firam ɗin ƙarfen rune
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Kayan yaji na saffra|luneth_silk=Siliki na luneth|varn_cloth=Yadi mai rini na varn|solith_jewellery=Kayan ado na solith|argen_plate=Kayan abinci na argen|mirel_tea=Shayin mirel|saffra_perfume=Turaren saffra|argen_fittings=Kayan haɗi na argen|elowen_elixir=Maganin elowen|keshite_bearings=Ƙwallon juyi na keshite|mythar_alloy=Gaurayen mythar|dravine_filament=Zaren dravine
`);
const facilities = nameTable(`
grain_farm=Gonar hatsi|produce_farm=Gonar kayan lambu|ranch=Gonar kiwo|hunting_lodge=Bukkar farauta|fishery=Wurin kamun kifi|fibre_farm=Gonar zare|logging_camp=Sansanin sare itace|quarry=Dutsen haƙa|clay_pit=Ramin yumɓu|mine=Mahaƙar ma'adinai|salt_works=Wurin gishiri|aether_mine=Mahaƙar aether
mill=Injin niƙa|malthouse=Gidan malt|butchery=Mayanka|tannery=Wurin sarrafa fata|spinnery=Wurin yin zare|weavery=Wurin saƙa|sawmill=Injin sare katako|charcoal_kiln=Murhun gawayi|stoneyard=Wurin sassaƙa dutse|brickworks=Wurin bulo|iron_smelter=Wurin narka ƙarfe|copper_smelter=Wurin narka tagulla|paper_mill=Masana'antar takarda|glassworks=Masana'antar gilashi|aether_refinery=Matatar aether|gear_foundry=Wurin zubar da giya|oil_press=Injin matse mai|reagent_works=Wurin sinadarai|steelworks=Masana'antar ƙarfe|wire_works=Masana'antar waya|cement_kiln=Tanderun siminti|cell_works=Masana'antar kwayoyin aether
bakery=Gidan burodi|porridge_kitchen=Kicin ɗin tuwo|brewery=Gidan giya|dairy=Gidan kiwon madara|fish_salter=Wurin gishirin kifi|pickler=Wurin tsamin kayan lambu|sausage_maker=Wurin tsiran alade|tailor=Maɗinki|cobbler=Mai takalmi|potter=Maƙerin tukwane|ironmonger=Mai kayan ƙarfe|joinery=Wurin kafinta|chandlery=Wurin kyandir|printing_house=Gidan bugu|glassblower=Mai busar gilashi|cannery=Masana'antar gwangwani|lampworks=Wurin fitila|clockmaker=Mai agogo|artifice_works=Wurin ƙere-ƙere|apothecary=Kantin magani
toolsmith=Maƙerin kayan aiki|cooperage=Wurin ganguna|cartwright=Wurin kekuna|engine_works=Wurin injuna|lathe_works=Wurin na'urar sassaƙa|heavy_works=Masana'anta mai nauyi
saffra_garden=Lambun saffra|mirel_terrace=Fili na mirel|luneth_grove=Daji na luneth|varn_field=Gonar varn|elowen_bog=Fadamar elowen|solith_mine=Mahaƙar solith|argen_mine=Mahaƙar argen|keshite_dig=Haƙar keshite|dravine_pit=Ramin dravine|mythar_mine=Mahaƙar mythar
spice_house=Gidan kayan yaji|silk_mill=Wurin siliki|dye_works=Wurin rini|goldsmith=Maƙerin zinariya|silversmith=Maƙerin azurfa|tea_house=Gidan shayi|perfumery=Wurin turare|lapidary=Mai yankan duwatsu masu daraja|elixir_house=Gidan magani|mythar_forge=Maƙerar mythar|filament_works=Wurin zaren
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "ha", patterns, banned: new RegExp("\\b(?:shege)\\b", "iu") };
