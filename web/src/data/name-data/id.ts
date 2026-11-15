import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: id name tables (Latin script: English fantasy place names are kept, so no place/syllable tables).
const landforms = ['Lembah', 'Rawa', 'Bukit', 'Tepian', 'Padang', 'Cekungan', 'Perbatasan'];

const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Biji-bijian|produce=Sayur dan buah|livestock=Ternak|fish=Ikan|fibre=Serat|timber=Kayu gelondongan|stone=Batu|clay=Tanah liat|ore=Bijih|salt=Garam|aether_stone=Batu eter
flour=Tepung|malt=Malt|meat=Daging|hides=Kulit mentah|leather=Kulit samak|yarn=Benang|cloth=Kain|lumber=Kayu olahan|charcoal=Arang|cut_stone=Batu potong|brick=Bata|iron=Besi|copper=Tembaga|paper=Kertas|glass=Kaca|aether_fuel=Bahan bakar eter|rune_gears=Roda gigi rune|sunseed_oil=Minyak biji surya|rune_steel=Baja rune|alchemic_reagent=Reagen alkimia|mana_wire=Kawat mana|alchemic_cement=Semen alkimia|aether_cell=Sel eter
bread=Roti|porridge=Bubur|cheese=Keju|salt_fish=Ikan asin|sausage=Sosis|pickles=Acar|ale=Bir ale|clothes=Pakaian|shoes=Sepatu|pottery=Gerabah|cookware=Peralatan masak|candles=Lilin|furniture=Perabot|pastries=Kue pastri|spirits=Minuman keras|fine_clothes=Pakaian halus|soap=Sabun|books=Buku|glassware=Peralatan kaca|mirrors=Cermin|canned_food=Makanan kaleng|aether_stove=Kompor eter|aether_lamp=Lampu eter|herald_sheet=Lembar pewarta|rune_clock=Jam rune|rune_cutlery=Peralatan makan baja rune|resonance_horn=Terompet resonansi|stitching_engine=Mesin jahit|gear_cycle=Sepeda roda gigi|vigor_tonic=Tonik tenaga
hand_tools=Perkakas tangan|barrels=Tong|cart=Gerobak|mill_gear=Roda gigi penggiling|millstone=Batu giling|wagon=Kereta barang|aether_engine=Mesin eter|aether_conduit=Saluran eter|rune_lathe=Mesin bubut rune|precision_runetools=Perkakas rune presisi|aether_dynamo=Dinamo eter|rune_frame=Rangka baja rune
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Rempah saffra|luneth_silk=Sutra luneth|varn_cloth=Kain celup varn|solith_jewellery=Perhiasan solith|argen_plate=Peralatan makan argen|mirel_tea=Teh mirel|saffra_perfume=Parfum saffra|argen_fittings=Perlengkapan argen|elowen_elixir=Eliksir elowen|keshite_bearings=Bantalan keshite|mythar_alloy=Paduan mythar|dravine_filament=Filamen dravine
`);
const facilities = nameTable(`
grain_farm=Ladang biji-bijian|produce_farm=Kebun sayur|ranch=Peternakan|hunting_lodge=Pondok pemburu|fishery=Perikanan|fibre_farm=Kebun serat|logging_camp=Kamp penebangan|quarry=Tambang batu|clay_pit=Lubang tanah liat|mine=Tambang|salt_works=Tambak garam|aether_mine=Tambang eter
mill=Penggilingan|malthouse=Rumah malt|butchery=Rumah jagal|tannery=Penyamakan|spinnery=Pemintalan|weavery=Penenunan|sawmill=Penggergajian|charcoal_kiln=Tungku arang|stoneyard=Bengkel batu|brickworks=Pembakaran bata|iron_smelter=Peleburan besi|copper_smelter=Peleburan tembaga|paper_mill=Pabrik kertas|glassworks=Pabrik kaca|aether_refinery=Kilang eter|gear_foundry=Pengecoran roda gigi|oil_press=Pemeras minyak|reagent_works=Bengkel reagen|steelworks=Pabrik baja|wire_works=Pabrik kawat|cement_kiln=Tungku semen|cell_works=Pabrik sel
bakery=Toko roti|porridge_kitchen=Dapur bubur|brewery=Pabrik bir|dairy=Peternakan susu|fish_salter=Penggaraman ikan|pickler=Pembuat acar|sausage_maker=Pembuat sosis|tailor=Penjahit|cobbler=Pembuat sepatu|potter=Pembuat gerabah|ironmonger=Toko besi|joinery=Pertukangan kayu|chandlery=Pembuat lilin|printing_house=Percetakan|glassblower=Peniup kaca|cannery=Pabrik kalengan|lampworks=Bengkel lampu|clockmaker=Tukang jam|artifice_works=Bengkel rekayasa|apothecary=Apotek
toolsmith=Pandai perkakas|cooperage=Pembuat tong|cartwright=Pembuat gerobak|engine_works=Bengkel mesin|lathe_works=Bengkel bubut|heavy_works=Industri berat
saffra_garden=Kebun saffra|mirel_terrace=Teras mirel|luneth_grove=Hutan luneth|varn_field=Ladang varn|elowen_bog=Rawa elowen|solith_mine=Tambang solith|argen_mine=Tambang argen|keshite_dig=Galian keshite|dravine_pit=Lubang dravine|mythar_mine=Tambang mythar
spice_house=Rumah rempah|silk_mill=Pabrik sutra|dye_works=Pencelupan|goldsmith=Pandai emas|silversmith=Pandai perak|tea_house=Rumah teh|perfumery=Toko parfum|lapidary=Pengasah permata|elixir_house=Rumah eliksir|mythar_forge=Tempa mythar|filament_works=Pabrik filamen
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "id", patterns, banned: new RegExp("\\b(?:kontol|memek)\\b", "iu") };
