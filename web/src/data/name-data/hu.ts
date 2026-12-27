import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Hungarian name tables (Latin script: English fantasy place names are kept, so no place/syllable tables).
const landforms = ['völgy', 'láp', 'domb', 'part', 'puszta', 'katlan', 'határ'];

const patterns: NameData["patterns"] = { place: (name,landform) => `${name}-${landform}` };
const goods = nameTable(`
grain=Gabona|produce=Zöldség és gyümölcs|livestock=Állatállomány|fish=Hal|fibre=Rostnövény|timber=Rönkfa|stone=Kő|clay=Agyag|ore=Érc|salt=Só|aether_stone=Éterkő
flour=Liszt|malt=Maláta|meat=Hús|hides=Nyersbőr|leather=Bőr|yarn=Fonal|cloth=Posztó|lumber=Fűrészáru|charcoal=Faszén|cut_stone=Faragott kő|brick=Tégla|iron=Vas|copper=Réz|paper=Papír|glass=Üveg|aether_fuel=Éterüzemanyag|rune_gears=Rúnafogaskerekek|sunseed_oil=Napmag-olaj|rune_steel=Rúnaacél|alchemic_reagent=Alkímiai reagens|mana_wire=Manavezeték|alchemic_cement=Alkímiai cement|aether_cell=Éterelem
bread=Kenyér|porridge=Zabkása|cheese=Sajt|salt_fish=Sózott hal|sausage=Kolbász|pickles=Savanyúság|ale=Sör|clothes=Ruházat|shoes=Cipő|pottery=Fazekasáru|cookware=Főzőedény|candles=Gyertya|furniture=Bútor|pastries=Péksütemény|spirits=Égetett szesz|fine_clothes=Finom ruha|soap=Szappan|books=Könyvek|glassware=Üvegáru|mirrors=Tükrök|canned_food=Konzerv|aether_stove=Éterkályha|aether_lamp=Éterlámpa|herald_sheet=Hírnöklap|rune_clock=Rúnaóra|rune_cutlery=Rúnaacél evőeszköz|resonance_horn=Rezonanciakürt|stitching_engine=Varrógép|gear_cycle=Fogaskerekes kerékpár|vigor_tonic=Erősítő ital
hand_tools=Kéziszerszám|barrels=Hordók|cart=Szekér|mill_gear=Malomfogaskerék|millstone=Malomkő|wagon=Teherkocsi|aether_engine=Éterhajtómű|aether_conduit=Étervezeték|rune_lathe=Rúnaesztergagép|precision_runetools=Rúna-precíziós szerszám|aether_dynamo=Éterdinamó|rune_frame=Rúnaacél keret
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Saffra-fűszer|luneth_silk=Luneth-selyem|varn_cloth=Varn-festett posztó|solith_jewellery=Solith-ékszer|argen_plate=Argen-tálalóedény|mirel_tea=Mirel-tea|saffra_perfume=Saffra-parfüm|argen_fittings=Argen-veretek|elowen_elixir=Elowen-elixír|keshite_bearings=Keshite-csapágyak|mythar_alloy=Mythar-ötvözet|dravine_filament=Dravine-szál
`);
const facilities = nameTable(`
grain_farm=Gabonafarm|produce_farm=Zöldségfarm|ranch=Marhatenyészet|hunting_lodge=Vadászház|fishery=Halászat|fibre_farm=Rostfarm|logging_camp=Fakitermelő tábor|quarry=Kőbánya|clay_pit=Agyagbánya|mine=Bánya|salt_works=Sófőzde|aether_mine=Éterbánya
mill=Malom|malthouse=Malátaház|butchery=Mészárszék|tannery=Tímárműhely|spinnery=Fonoda|weavery=Szövőde|sawmill=Fűrésztelep|charcoal_kiln=Szénégető|stoneyard=Kőfaragó udvar|brickworks=Téglagyár|iron_smelter=Vasolvasztó|copper_smelter=Rézolvasztó|paper_mill=Papírmalom|glassworks=Üveghuta|aether_refinery=Éterfinomító|gear_foundry=Fogaskeréköntöde|oil_press=Olajprés|reagent_works=Reagensgyár|steelworks=Acélmű|wire_works=Huzalgyár|cement_kiln=Cementégető|cell_works=Elemgyár
bakery=Pékség|porridge_kitchen=Kásakonyha|brewery=Sörfőzde|dairy=Tejüzem|fish_salter=Halsózó|pickler=Savanyító|sausage_maker=Kolbászkészítő|tailor=Szabóság|cobbler=Cipészet|potter=Fazekasság|ironmonger=Vaskereskedés|joinery=Asztalosműhely|chandlery=Gyertyaöntöde|printing_house=Nyomda|glassblower=Üvegfúvó|cannery=Konzervgyár|lampworks=Lámpagyár|clockmaker=Órásműhely|artifice_works=Mesterségmű-műhely|apothecary=Gyógyszertár
toolsmith=Szerszámkovács|cooperage=Kádárműhely|cartwright=Kocsigyártó|engine_works=Motorgyár|lathe_works=Esztergaműhely|heavy_works=Nehézipari üzem
saffra_garden=Saffra-kert|mirel_terrace=Mirel-terasz|luneth_grove=Luneth-liget|varn_field=Varn-mező|elowen_bog=Elowen-láp|solith_mine=Solith-bánya|argen_mine=Argen-bánya|keshite_dig=Keshite-ásatás|dravine_pit=Dravine-akna|mythar_mine=Mythar-bánya
spice_house=Fűszerház|silk_mill=Selyemmalom|dye_works=Festőde|goldsmith=Aranyműves|silversmith=Ezüstműves|tea_house=Teaház|perfumery=Illatszergyár|lapidary=Drágakőcsiszoló|elixir_house=Elixírház|mythar_forge=Mythar-kovácsműhely|filament_works=Szálgyár|transmutation_works=Transzmutációs műhely
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "hu", patterns, banned: new RegExp("\\b(?:kurva|picsa|geci)\\b", "iu") };
