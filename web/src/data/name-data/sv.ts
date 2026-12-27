import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// sv name tables (Latin script: English fantasy place names are kept, so no place/syllable tables).
const landforms = ['Dal', 'Myr', 'Kulle', 'Strand', 'Hed', 'Sänka', 'Mark'];

const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Spannmål|produce=Frukt och grönsaker|livestock=Boskap|fish=Fisk|fibre=Fibrer|timber=Timmer|stone=Sten|clay=Lera|ore=Malm|salt=Salt|aether_stone=Etersten
flour=Mjöl|malt=Malt|meat=Kött|hides=Hudar|leather=Läder|yarn=Garn|cloth=Tyg|lumber=Sågat virke|charcoal=Träkol|cut_stone=Huggen sten|brick=Tegel|iron=Järn|copper=Koppar|paper=Papper|glass=Glas|aether_fuel=Eterbränsle|rune_gears=Runkugghjul|sunseed_oil=Solfröolja|rune_steel=Runstål|alchemic_reagent=Alkemiskt reagens|mana_wire=Manatråd|alchemic_cement=Alkemisk cement|aether_cell=Etercell
bread=Bröd|porridge=Gröt|cheese=Ost|salt_fish=Saltad fisk|sausage=Korv|pickles=Inlagda grönsaker|ale=Öl|clothes=Kläder|shoes=Skor|pottery=Keramik|cookware=Köksredskap|candles=Ljus|furniture=Möbler|pastries=Bakverk|spirits=Sprit|fine_clothes=Fina kläder|soap=Tvål|books=Böcker|glassware=Glasvaror|mirrors=Speglar|canned_food=Konserver|aether_stove=Eterspis|aether_lamp=Eterlampa|herald_sheet=Häroldsblad|rune_clock=Runklocka|rune_cutlery=Runstålsbestick|resonance_horn=Resonanshorn|stitching_engine=Sömnadsmaskin|gear_cycle=Kugghjulscykel|vigor_tonic=Kraftdryck
hand_tools=Handverktyg|barrels=Tunnor|cart=Kärra|mill_gear=Kvarnkugghjul|millstone=Kvarnsten|wagon=Fraktvagn|aether_engine=Etermotor|aether_conduit=Eterledning|rune_lathe=Runsvarv|precision_runetools=Runprecisionsverktyg|aether_dynamo=Eterdynamo|rune_frame=Runstålsram
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Saffra-krydda|luneth_silk=Luneth-siden|varn_cloth=Varn-färgat tyg|solith_jewellery=Solith-smycken|argen_plate=Argen-servis|mirel_tea=Mirel-te|saffra_perfume=Saffra-parfym|argen_fittings=Argen-beslag|elowen_elixir=Elowen-elixir|keshite_bearings=Keshite-lager|mythar_alloy=Mythar-legering|dravine_filament=Dravine-tråd
`);
const facilities = nameTable(`
grain_farm=Spannmålsgård|produce_farm=Grönsaksgård|ranch=Boskapsgård|hunting_lodge=Jaktstuga|fishery=Fiskeri|fibre_farm=Fibergård|logging_camp=Skogsavverkning|quarry=Stenbrott|clay_pit=Lertäkt|mine=Gruva|salt_works=Saltverk|aether_mine=Etergruva
mill=Kvarn|malthouse=Mälteri|butchery=Slakteri|tannery=Garveri|spinnery=Spinneri|weavery=Väveri|sawmill=Sågverk|charcoal_kiln=Kolmila|stoneyard=Stenhuggeri|brickworks=Tegelbruk|iron_smelter=Järnsmältverk|copper_smelter=Kopparsmältverk|paper_mill=Pappersbruk|glassworks=Glasbruk|aether_refinery=Eterraffinaderi|gear_foundry=Kugghjulsgjuteri|oil_press=Oljepress|reagent_works=Reagensverk|steelworks=Stålverk|wire_works=Trådverk|cement_kiln=Cementugn|cell_works=Cellverk
bakery=Bageri|porridge_kitchen=Grötkök|brewery=Bryggeri|dairy=Mejeri|fish_salter=Fisksalteri|pickler=Inläggeri|sausage_maker=Korvmakeri|tailor=Skrädderi|cobbler=Skomakeri|potter=Krukmakeri|ironmonger=Järnhandel|joinery=Snickeri|chandlery=Ljusstöperi|printing_house=Tryckeri|glassblower=Glasblåseri|cannery=Konservfabrik|lampworks=Lampverkstad|clockmaker=Urmakeri|artifice_works=Mekanikverkstad|apothecary=Apotek
toolsmith=Verktygssmedja|cooperage=Tunnbinderi|cartwright=Vagnmakeri|engine_works=Motorverkstad|lathe_works=Svarvverkstad|heavy_works=Tung industri
saffra_garden=Saffra-trädgård|mirel_terrace=Mirel-terrass|luneth_grove=Luneth-lund|varn_field=Varn-fält|elowen_bog=Elowen-mosse|solith_mine=Solith-gruva|argen_mine=Argen-gruva|keshite_dig=Keshite-utgrävning|dravine_pit=Dravine-brott|mythar_mine=Mythar-gruva
spice_house=Kryddhus|silk_mill=Sidenspinneri|dye_works=Färgeri|goldsmith=Guldsmedja|silversmith=Silversmedja|tea_house=Tehus|perfumery=Parfymeri|lapidary=Ädelstenssliperi|elixir_house=Elixirhus|mythar_forge=Mythar-smedja|filament_works=Trådverkstad|transmutation_works=Transmutationsverk
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "sv", patterns, banned: new RegExp("\\b(?:fan|skit|fitta)\\b", "iu") };
