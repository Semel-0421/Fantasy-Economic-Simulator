import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: tr name tables (Latin script: English fantasy place names are kept, so no place/syllable tables).
const landforms = ['Vadi', 'Bataklık', 'Tepeler', 'Kıyı', 'Bozkır', 'Çukur', 'Sınır'];

const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Tahıl|produce=Sebze ve meyve|livestock=Hayvan|fish=Balık|fibre=Lif|timber=Kütük|stone=Taş|clay=Kil|ore=Cevher|salt=Tuz|aether_stone=Eter taşı
flour=Un|malt=Malt|meat=Et|hides=Ham deri|leather=Deri|yarn=İplik|cloth=Kumaş|lumber=Kereste|charcoal=Odun kömürü|cut_stone=Yontulmuş taş|brick=Tuğla|iron=Demir|copper=Bakır|paper=Kâğıt|glass=Cam|aether_fuel=Eter yakıtı|rune_gears=Rün dişlileri|sunseed_oil=Güneştohumu yağı|rune_steel=Rün çeliği|alchemic_reagent=Simya reaktifi|mana_wire=Mana teli|alchemic_cement=Simya çimentosu|aether_cell=Eter hücresi
bread=Ekmek|porridge=Lapa|cheese=Peynir|salt_fish=Tuzlu balık|sausage=Sucuk|pickles=Turşu|ale=Bira|clothes=Giysi|shoes=Ayakkabı|pottery=Çanak çömlek|cookware=Mutfak eşyası|candles=Mum|furniture=Mobilya|pastries=Pasta|spirits=Sert içki|fine_clothes=İnce giysi|soap=Sabun|books=Kitap|glassware=Cam eşya|mirrors=Ayna|canned_food=Konserve|aether_stove=Eter sobası|aether_lamp=Eter lambası|herald_sheet=Haberci gazetesi|rune_clock=Rün saati|rune_cutlery=Rün çeliği çatal bıçak|resonance_horn=Rezonans borusu|stitching_engine=Dikiş makinesi|gear_cycle=Dişli bisiklet|vigor_tonic=Canlılık iksiri
hand_tools=El aletleri|barrels=Fıçı|cart=Araba|mill_gear=Değirmen dişlisi|millstone=Değirmen taşı|wagon=Yük arabası|aether_engine=Eter motoru|aether_conduit=Eter borusu|rune_lathe=Rün torna tezgâhı|precision_runetools=Hassas rün aletleri|aether_dynamo=Eter dinamosu|rune_frame=Rün çeliği iskelet
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Saffra baharatı|luneth_silk=Luneth ipeği|varn_cloth=Varn boyalı kumaş|solith_jewellery=Solith mücevheri|argen_plate=Argen sofra takımı|mirel_tea=Mirel çayı|saffra_perfume=Saffra parfümü|argen_fittings=Argen bağlantı parçaları|elowen_elixir=Elowen iksiri|keshite_bearings=Keshite rulmanları|mythar_alloy=Mythar alaşımı|dravine_filament=Dravine filamenti
`);
const facilities = nameTable(`
grain_farm=Tahıl çiftliği|produce_farm=Sebze çiftliği|ranch=Hayvan çiftliği|hunting_lodge=Av köşkü|fishery=Balıkçılık|fibre_farm=Lif çiftliği|logging_camp=Kereste ocağı|quarry=Taş ocağı|clay_pit=Kil ocağı|mine=Maden|salt_works=Tuzla|aether_mine=Eter madeni
mill=Değirmen|malthouse=Malt evi|butchery=Kasap|tannery=Tabakhane|spinnery=İplik atölyesi|weavery=Dokuma atölyesi|sawmill=Kereste fabrikası|charcoal_kiln=Kömür ocağı|stoneyard=Taş işleme atölyesi|brickworks=Tuğla ocağı|iron_smelter=Demir izabe tesisi|copper_smelter=Bakır izabe tesisi|paper_mill=Kâğıt fabrikası|glassworks=Cam fabrikası|aether_refinery=Eter rafinerisi|gear_foundry=Dişli dökümhanesi|oil_press=Yağ presi|reagent_works=Reaktif atölyesi|steelworks=Çelik fabrikası|wire_works=Tel fabrikası|cement_kiln=Çimento fırını|cell_works=Hücre fabrikası
bakery=Fırın|porridge_kitchen=Lapa mutfağı|brewery=Bira fabrikası|dairy=Süthane|fish_salter=Balık tuzlama atölyesi|pickler=Turşu atölyesi|sausage_maker=Sucuk atölyesi|tailor=Terzi|cobbler=Ayakkabıcı|potter=Çömlekçi|ironmonger=Nalbur|joinery=Marangozhane|chandlery=Mumhane|printing_house=Matbaa|glassblower=Cam üfleyici|cannery=Konserve fabrikası|lampworks=Lamba atölyesi|clockmaker=Saatçi|artifice_works=Mucit atölyesi|apothecary=Eczane
toolsmith=Alet demirci|cooperage=Fıçıcı|cartwright=Arabacı|engine_works=Motor atölyesi|lathe_works=Torna atölyesi|heavy_works=Ağır sanayi
saffra_garden=Saffra bahçesi|mirel_terrace=Mirel terası|luneth_grove=Luneth korusu|varn_field=Varn tarlası|elowen_bog=Elowen bataklığı|solith_mine=Solith madeni|argen_mine=Argen madeni|keshite_dig=Keshite kazısı|dravine_pit=Dravine çukuru|mythar_mine=Mythar madeni
spice_house=Baharat evi|silk_mill=İpek fabrikası|dye_works=Boyahane|goldsmith=Kuyumcu|silversmith=Gümüşçü|tea_house=Çay evi|perfumery=Parfümeri|lapidary=Mücevher işleme atölyesi|elixir_house=İksir evi|mythar_forge=Mythar demirhanesi|filament_works=Filament fabrikası|transmutation_works=Dönüşüm atölyesi
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "tr", patterns, banned: new RegExp("\\b(?:siktir|orospu)\\b", "iu") };
