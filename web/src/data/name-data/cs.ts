import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// cs name tables (Latin script: English fantasy place names are kept, so no place/syllable tables).
const landforms = ['Údolí', 'Bažina', 'Pahorek', 'Břeh', 'Vřesoviště', 'Kotlina', 'Hranice'];

const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Obilí|produce=Ovoce a zelenina|livestock=Dobytek|fish=Ryby|fibre=Vlákno|timber=Surové dřevo|stone=Kámen|clay=Hlína|ore=Ruda|salt=Sůl|aether_stone=Éterický kámen
flour=Mouka|malt=Slad|meat=Maso|hides=Syrové kůže|leather=Useň|yarn=Příze|cloth=Látka|lumber=Řezivo|charcoal=Dřevěné uhlí|cut_stone=Tesaný kámen|brick=Cihly|iron=Železo|copper=Měď|paper=Papír|glass=Sklo|aether_fuel=Éterické palivo|rune_gears=Runová ozubená kola|sunseed_oil=Olej ze slunečních semen|rune_steel=Runová ocel|alchemic_reagent=Alchymistické činidlo|mana_wire=Manový drát|alchemic_cement=Alchymistický cement|aether_cell=Éterický článek
bread=Chléb|porridge=Kaše|cheese=Sýr|salt_fish=Solené ryby|sausage=Klobása|pickles=Nakládaná zelenina|ale=Pivo|clothes=Oděvy|shoes=Boty|pottery=Keramika|cookware=Kuchyňské nádobí|candles=Svíčky|furniture=Nábytek|pastries=Pečivo|spirits=Lihoviny|fine_clothes=Jemné oděvy|soap=Mýdlo|books=Knihy|glassware=Skleněné zboží|mirrors=Zrcadla|canned_food=Konzervy|aether_stove=Éterická kamna|aether_lamp=Éterická lampa|herald_sheet=Heroldský list|rune_clock=Runové hodiny|rune_cutlery=Runový příbor|resonance_horn=Rezonanční roh|stitching_engine=Šicí stroj|gear_cycle=Kolo s ozubenými koly|vigor_tonic=Povzbuzující elixír
hand_tools=Ruční nářadí|barrels=Sudy|cart=Povoz|mill_gear=Mlýnské soukolí|millstone=Mlýnský kámen|wagon=Nákladní vůz|aether_engine=Éterický motor|aether_conduit=Éterické potrubí|rune_lathe=Runový soustruh|precision_runetools=Přesné runové nástroje|aether_dynamo=Éterické dynamo|rune_frame=Runový ocelový rám
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Koření Saffra|luneth_silk=Hedvábí Luneth|varn_cloth=Látka barvená Varnem|solith_jewellery=Šperky ze Solithu|argen_plate=Nádobí z Argenu|mirel_tea=Čaj Mirel|saffra_perfume=Parfém Saffra|argen_fittings=Kování z Argenu|elowen_elixir=Elixír Elowen|keshite_bearings=Ložiska Keshite|mythar_alloy=Slitina Mythar|dravine_filament=Vlákno Dravine
`);
const facilities = nameTable(`
grain_farm=Obilná farma|produce_farm=Zeleninová farma|ranch=Dobytčí ranč|hunting_lodge=Lovecká chata|fishery=Rybářství|fibre_farm=Farma na vlákna|logging_camp=Dřevorubecký tábor|quarry=Lom|clay_pit=Hliniště|mine=Důl|salt_works=Solivar|aether_mine=Éterický důl
mill=Mlýn|malthouse=Sladovna|butchery=Řeznictví|tannery=Koželužna|spinnery=Přádelna|weavery=Tkalcovna|sawmill=Pila|charcoal_kiln=Milíř|stoneyard=Kamenický dvůr|brickworks=Cihelna|iron_smelter=Železárna|copper_smelter=Měděná huť|paper_mill=Papírna|glassworks=Sklárna|aether_refinery=Éterická rafinerie|gear_foundry=Slévárna ozubených kol|oil_press=Olejna|reagent_works=Závod na činidla|steelworks=Ocelárna|wire_works=Drátovna|cement_kiln=Cementárna|cell_works=Závod na články
bakery=Pekárna|porridge_kitchen=Kašovna|brewery=Pivovar|dairy=Mlékárna|fish_salter=Solírna ryb|pickler=Nakládárna|sausage_maker=Uzenářství|tailor=Krejčovství|cobbler=Švec|potter=Hrnčířství|ironmonger=Železářství|joinery=Truhlářství|chandlery=Svíčkárna|printing_house=Tiskárna|glassblower=Sklářská dílna|cannery=Konzervárna|lampworks=Lampářská dílna|clockmaker=Hodinářství|artifice_works=Dílna umělých přístrojů|apothecary=Lékárna
toolsmith=Kovárna nářadí|cooperage=Bednářství|cartwright=Kolářství|engine_works=Továrna na motory|lathe_works=Soustružna|heavy_works=Těžký průmysl
saffra_garden=Zahrada Saffra|mirel_terrace=Terasa Mirel|luneth_grove=Háj Luneth|varn_field=Pole Varn|elowen_bog=Rašeliniště Elowen|solith_mine=Důl Solith|argen_mine=Důl Argen|keshite_dig=Naleziště Keshite|dravine_pit=Jáma Dravine|mythar_mine=Důl Mythar
spice_house=Kořenářský dům|silk_mill=Hedvábnická přádelna|dye_works=Barvírna|goldsmith=Zlatnictví|silversmith=Stříbrnictví|tea_house=Čajovna|perfumery=Parfumerie|lapidary=Brusírna drahokamů|elixir_house=Dům elixírů|mythar_forge=Kovárna Mythar|filament_works=Závod na vlákna|transmutation_works=Transmutační dílna
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "cs", patterns, banned: new RegExp("\\b(?:kurva|píča|čurák|zmrd)\\b", "iu") };
