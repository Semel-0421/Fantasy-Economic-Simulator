import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// pl name tables (Latin script: English fantasy place names are kept, so no place/syllable tables).
const landforms = ['Dolina', 'Moczary', 'Wzgórza', 'Brzeg', 'Wrzosowisko', 'Kotlina', 'Pogranicze'];

const patterns: NameData["patterns"] = { place: (name,landform) => `${landform} ${name}` };
const goods = nameTable(`
grain=Zboże|produce=Owoce i warzywa|livestock=Bydło|fish=Ryby|fibre=Włókno|timber=Surowe drewno|stone=Kamień|clay=Glina|ore=Ruda|salt=Sól|aether_stone=Kamień eteru
flour=Mąka|malt=Słód|meat=Mięso|hides=Skóry surowe|leather=Skóra wyprawiona|yarn=Przędza|cloth=Tkanina|lumber=Tarcica|charcoal=Węgiel drzewny|cut_stone=Ciosany kamień|brick=Cegła|iron=Żelazo|copper=Miedź|paper=Papier|glass=Szkło|aether_fuel=Paliwo eteryczne|rune_gears=Zębatki runiczne|sunseed_oil=Olej ze słonecznego ziarna|rune_steel=Stal runiczna|alchemic_reagent=Odczynnik alchemiczny|mana_wire=Drut many|alchemic_cement=Cement alchemiczny|aether_cell=Ogniwo eteryczne
bread=Chleb|porridge=Kasza|cheese=Ser|salt_fish=Solone ryby|sausage=Kiełbasa|pickles=Kiszonki|ale=Piwo|clothes=Odzież|shoes=Obuwie|pottery=Garncarstwo|cookware=Naczynia kuchenne|candles=Świece|furniture=Meble|pastries=Wypieki|spirits=Mocne trunki|fine_clothes=Wytworna odzież|soap=Mydło|books=Książki|glassware=Wyroby szklane|mirrors=Lustra|canned_food=Konserwy|aether_stove=Piec eteryczny|aether_lamp=Lampa eteryczna|herald_sheet=Gazetka heroldów|rune_clock=Zegar runiczny|rune_cutlery=Sztućce ze stali runicznej|resonance_horn=Róg rezonansowy|stitching_engine=Maszyna do szycia|gear_cycle=Rower zębatkowy|vigor_tonic=Tonik witalny
hand_tools=Narzędzia ręczne|barrels=Beczki|cart=Wóz|mill_gear=Przekładnia młyńska|millstone=Kamień młyński|wagon=Furmanka|aether_engine=Silnik eteryczny|aether_conduit=Przewód eteryczny|rune_lathe=Tokarka runiczna|precision_runetools=Precyzyjne narzędzia runiczne|aether_dynamo=Dynamo eteryczne|rune_frame=Rama ze stali runicznej
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Przyprawa saffra|luneth_silk=Jedwab luneth|varn_cloth=Tkanina barwiona varn|solith_jewellery=Biżuteria solith|argen_plate=Zastawa argen|mirel_tea=Herbata mirel|saffra_perfume=Perfumy saffra|argen_fittings=Okucia argen|elowen_elixir=Eliksir elowen|keshite_bearings=Łożyska keshite|mythar_alloy=Stop mythar|dravine_filament=Włókno dravine
`);
const facilities = nameTable(`
grain_farm=Gospodarstwo zbożowe|produce_farm=Gospodarstwo warzywne|ranch=Ranczo|hunting_lodge=Chata myśliwska|fishery=Rybołówstwo|fibre_farm=Plantacja włókien|logging_camp=Obóz drwali|quarry=Kamieniołom|clay_pit=Glinianka|mine=Kopalnia|salt_works=Warzelnia soli|aether_mine=Kopalnia eteru
mill=Młyn|malthouse=Słodownia|butchery=Rzeźnia|tannery=Garbarnia|spinnery=Przędzalnia|weavery=Tkalnia|sawmill=Tartak|charcoal_kiln=Wypalarnia węgla|stoneyard=Skład kamieniarski|brickworks=Cegielnia|iron_smelter=Huta żelaza|copper_smelter=Huta miedzi|paper_mill=Papiernia|glassworks=Huta szkła|aether_refinery=Rafineria eteru|gear_foundry=Odlewnia zębatek|oil_press=Tłocznia oleju|reagent_works=Wytwórnia odczynników|steelworks=Stalownia|wire_works=Druciarnia|cement_kiln=Piec cementowy|cell_works=Wytwórnia ogniw
bakery=Piekarnia|porridge_kitchen=Kuchnia kaszowa|brewery=Browar|dairy=Mleczarnia|fish_salter=Solarnia ryb|pickler=Kiszarnia|sausage_maker=Wędliniarnia|tailor=Krawiectwo|cobbler=Szewc|potter=Garncarnia|ironmonger=Sklep żelazny|joinery=Stolarnia|chandlery=Świecarnia|printing_house=Drukarnia|glassblower=Dmuchalnia szkła|cannery=Wytwórnia konserw|lampworks=Wytwórnia lamp|clockmaker=Zegarmistrz|artifice_works=Warsztat artefaktów|apothecary=Apteka
toolsmith=Kuźnia narzędzi|cooperage=Bednarnia|cartwright=Kołodziejnia|engine_works=Wytwórnia silników|lathe_works=Wytwórnia tokarek|heavy_works=Zakłady ciężkie
saffra_garden=Ogród saffra|mirel_terrace=Taras mirel|luneth_grove=Gaj luneth|varn_field=Pole varn|elowen_bog=Torfowisko elowen|solith_mine=Kopalnia solith|argen_mine=Kopalnia argen|keshite_dig=Odkrywka keshite|dravine_pit=Kopalnia dravine|mythar_mine=Kopalnia mythar
spice_house=Dom przypraw|silk_mill=Jedwabnia|dye_works=Farbiarnia|goldsmith=Złotnik|silversmith=Srebrnik|tea_house=Herbaciarnia|perfumery=Perfumeria|lapidary=Szlifiernia kamieni|elixir_house=Dom eliksirów|mythar_forge=Kuźnia mythar|filament_works=Wytwórnia włókien
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "pl", patterns, banned: new RegExp("\\b(?:kurw\\w*|chuj\\w*|pierdol\\w*)\\b", "iu") };
