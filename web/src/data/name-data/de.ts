import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: de name tables (Latin script: English fantasy place names are kept, so no place/syllable tables).
const landforms = ['Tal', 'Sumpf', 'Hügel', 'Ufer', 'Heide', 'Senke', 'Mark'];

const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Getreide|produce=Obst und Gemüse|livestock=Vieh|fish=Fisch|fibre=Faser|timber=Rundholz|stone=Stein|clay=Ton|ore=Erz|salt=Salz|aether_stone=Ätherstein
flour=Mehl|malt=Malz|meat=Fleisch|hides=Häute|leather=Leder|yarn=Garn|cloth=Stoff|lumber=Schnittholz|charcoal=Holzkohle|cut_stone=Behauener Stein|brick=Ziegel|iron=Eisen|copper=Kupfer|paper=Papier|glass=Glas|aether_fuel=Ätherbrennstoff|rune_gears=Runenzahnräder|sunseed_oil=Sonnensaatöl|rune_steel=Runenstahl|alchemic_reagent=Alchemistisches Reagenz|mana_wire=Manadraht|alchemic_cement=Alchemistischer Zement|aether_cell=Ätherzelle
bread=Brot|porridge=Brei|cheese=Käse|salt_fish=Salzfisch|sausage=Wurst|pickles=Eingelegtes|ale=Ale|clothes=Kleidung|shoes=Schuhe|pottery=Töpferware|cookware=Kochgeschirr|candles=Kerzen|furniture=Möbel|pastries=Gebäck|spirits=Spirituosen|fine_clothes=Feine Kleidung|soap=Seife|books=Bücher|glassware=Glaswaren|mirrors=Spiegel|canned_food=Konserven|aether_stove=Ätherofen|aether_lamp=Ätherlampe|herald_sheet=Heroldsblatt|rune_clock=Runenuhr|rune_cutlery=Runenstahl-Besteck|resonance_horn=Resonanzhorn|stitching_engine=Nähmaschine|gear_cycle=Zahnrad-Fahrrad|vigor_tonic=Kräftigungstrank
hand_tools=Handwerkzeug|barrels=Fässer|cart=Karren|mill_gear=Mühlenzahnrad|millstone=Mühlstein|wagon=Fuhrwagen|aether_engine=Ätherantrieb|aether_conduit=Ätherleitung|rune_lathe=Runendrehbank|precision_runetools=Runen-Präzisionswerkzeug|aether_dynamo=Ätherdynamo|rune_frame=Runenstahlrahmen
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Saffra-Gewürz|luneth_silk=Luneth-Seide|varn_cloth=Varn-gefärbtes Tuch|solith_jewellery=Solith-Schmuck|argen_plate=Argen-Geschirr|mirel_tea=Mirel-Tee|saffra_perfume=Saffra-Parfüm|argen_fittings=Argen-Beschläge|elowen_elixir=Elowen-Elixier|keshite_bearings=Keshite-Lager|mythar_alloy=Mythar-Legierung|dravine_filament=Dravine-Faden
`);
const facilities = nameTable(`
grain_farm=Getreidefarm|produce_farm=Gemüsefarm|ranch=Viehranch|hunting_lodge=Jagdhütte|fishery=Fischerei|fibre_farm=Faserfarm|logging_camp=Holzfällerlager|quarry=Steinbruch|clay_pit=Tongrube|mine=Bergwerk|salt_works=Saline|aether_mine=Ätherbergwerk
mill=Mühle|malthouse=Mälzerei|butchery=Schlachterei|tannery=Gerberei|spinnery=Spinnerei|weavery=Weberei|sawmill=Sägewerk|charcoal_kiln=Köhlerei|stoneyard=Steinmetzhof|brickworks=Ziegelei|iron_smelter=Eisenhütte|copper_smelter=Kupferhütte|paper_mill=Papiermühle|glassworks=Glashütte|aether_refinery=Ätherraffinerie|gear_foundry=Zahnradgießerei|oil_press=Ölpresse|reagent_works=Reagenzienwerk|steelworks=Stahlwerk|wire_works=Drahtwerk|cement_kiln=Zementofen|cell_works=Zellenwerk
bakery=Bäckerei|porridge_kitchen=Breiküche|brewery=Brauerei|dairy=Molkerei|fish_salter=Fischsalzerei|pickler=Einlegerei|sausage_maker=Wurstmacherei|tailor=Schneiderei|cobbler=Schusterei|potter=Töpferei|ironmonger=Eisenwarenschmiede|joinery=Tischlerei|chandlery=Kerzenzieherei|printing_house=Druckerei|glassblower=Glasbläserei|cannery=Konservenfabrik|lampworks=Lampenwerkstatt|clockmaker=Uhrmacherei|artifice_works=Kunstwerkstatt|apothecary=Apotheke
toolsmith=Werkzeugschmiede|cooperage=Küferei|cartwright=Wagnerei|engine_works=Motorenwerk|lathe_works=Drehbankwerk|heavy_works=Schwerindustrie
saffra_garden=Saffra-Garten|mirel_terrace=Mirel-Terrasse|luneth_grove=Luneth-Hain|varn_field=Varn-Feld|elowen_bog=Elowen-Moor|solith_mine=Solith-Mine|argen_mine=Argen-Mine|keshite_dig=Keshite-Grabung|dravine_pit=Dravine-Grube|mythar_mine=Mythar-Mine
spice_house=Gewürzhaus|silk_mill=Seidenmühle|dye_works=Färberei|goldsmith=Goldschmiede|silversmith=Silberschmiede|tea_house=Teehaus|perfumery=Parfümerie|lapidary=Edelsteinschleiferei|elixir_house=Elixierhaus|mythar_forge=Mythar-Schmiede|filament_works=Fadenwerk|transmutation_works=Transmutationswerk
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "de", patterns, banned: new RegExp("\\b(?:scheiße|fotze)\\b", "iu") };
