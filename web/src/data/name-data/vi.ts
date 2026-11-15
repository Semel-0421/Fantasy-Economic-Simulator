import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: vi name tables. Latin script: the English fantasy place names are kept, so there are
// no curatedPlaces/starts/middles/ends. Same order and length as web/src/data/names.ts.

// landforms (7): a prefix before the place name
const landforms = ['Thung lũng', 'Đầm lầy', 'Đồi', 'Vùng', 'Đồng hoang', 'Trũng', 'Biên địa'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${landform} ${name}` };
const goods = nameTable(`
grain=Ngũ cốc|produce=Rau quả|livestock=Gia súc|fish=Cá|fibre=Sợi|timber=Gỗ tròn|stone=Đá|clay=Đất sét|ore=Quặng|salt=Muối|aether_stone=Đá ê-te
flour=Bột mì|malt=Mạch nha|meat=Thịt|hides=Da sống|leather=Da thuộc|yarn=Chỉ sợi|cloth=Vải|lumber=Gỗ xẻ|charcoal=Than củi|cut_stone=Đá đẽo|brick=Gạch|iron=Sắt|copper=Đồng|paper=Giấy|glass=Thủy tinh|aether_fuel=Nhiên liệu ê-te|rune_gears=Bánh răng rune|sunseed_oil=Dầu hạt mặt trời|rune_steel=Thép rune|alchemic_reagent=Thuốc thử giả kim|mana_wire=Dây mana|alchemic_cement=Xi măng giả kim|aether_cell=Pin ê-te
bread=Bánh mì|porridge=Cháo|cheese=Phô mai|salt_fish=Cá muối|sausage=Xúc xích|pickles=Dưa muối|ale=Bia ale|clothes=Quần áo|shoes=Giày|pottery=Đồ gốm|cookware=Dụng cụ nấu ăn|candles=Nến|furniture=Đồ nội thất|pastries=Bánh ngọt|spirits=Rượu mạnh|fine_clothes=Quần áo cao cấp|soap=Xà phòng|books=Sách|glassware=Đồ thủy tinh|mirrors=Gương|canned_food=Đồ hộp|aether_stove=Bếp ê-te|aether_lamp=Đèn ê-te|herald_sheet=Tờ tin sứ giả|rune_clock=Đồng hồ rune|rune_cutlery=Bộ dao nĩa thép rune|resonance_horn=Kèn cộng hưởng|stitching_engine=Máy may|gear_cycle=Xe đạp bánh răng|vigor_tonic=Thuốc bổ sinh lực
hand_tools=Dụng cụ cầm tay|barrels=Thùng gỗ|cart=Xe đẩy|mill_gear=Bánh răng cối xay|millstone=Cối đá|wagon=Xe ngựa chở hàng|aether_engine=Động cơ ê-te|aether_conduit=Ống dẫn ê-te|rune_lathe=Máy tiện rune|precision_runetools=Dụng cụ rune chính xác|aether_dynamo=Máy phát ê-te|rune_frame=Khung thép rune
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Gia vị saffra|luneth_silk=Lụa luneth|varn_cloth=Vải nhuộm varn|solith_jewellery=Trang sức solith|argen_plate=Bộ đồ ăn argen|mirel_tea=Trà mirel|saffra_perfume=Nước hoa saffra|argen_fittings=Phụ kiện argen|elowen_elixir=Thuốc tiên elowen|keshite_bearings=Vòng bi keshite|mythar_alloy=Hợp kim mythar|dravine_filament=Dây tóc dravine
`);
const facilities = nameTable(`
grain_farm=Trang trại ngũ cốc|produce_farm=Trang trại rau quả|ranch=Trại chăn nuôi|hunting_lodge=Chòi săn|fishery=Ngư trường|fibre_farm=Trang trại sợi|logging_camp=Trại đốn gỗ|quarry=Mỏ đá|clay_pit=Hố đất sét|mine=Mỏ|salt_works=Ruộng muối|aether_mine=Mỏ ê-te
mill=Cối xay|malthouse=Xưởng mạch nha|butchery=Lò mổ|tannery=Xưởng thuộc da|spinnery=Xưởng kéo sợi|weavery=Xưởng dệt|sawmill=Xưởng cưa|charcoal_kiln=Lò than củi|stoneyard=Xưởng đá|brickworks=Lò gạch|iron_smelter=Lò luyện sắt|copper_smelter=Lò luyện đồng|paper_mill=Xưởng giấy|glassworks=Xưởng thủy tinh|aether_refinery=Nhà máy tinh chế ê-te|gear_foundry=Xưởng đúc bánh răng|oil_press=Máy ép dầu|reagent_works=Xưởng thuốc thử|steelworks=Nhà máy thép|wire_works=Xưởng dây|cement_kiln=Lò xi măng|cell_works=Xưởng pin
bakery=Tiệm bánh mì|porridge_kitchen=Bếp cháo|brewery=Xưởng bia|dairy=Trại sữa|fish_salter=Xưởng muối cá|pickler=Xưởng muối dưa|sausage_maker=Xưởng xúc xích|tailor=Tiệm may|cobbler=Tiệm giày|potter=Xưởng gốm|ironmonger=Tiệm đồ sắt|joinery=Xưởng mộc|chandlery=Xưởng nến|printing_house=Nhà in|glassblower=Xưởng thổi thủy tinh|cannery=Xưởng đồ hộp|lampworks=Xưởng đèn|clockmaker=Tiệm đồng hồ|artifice_works=Xưởng chế tác|apothecary=Hiệu thuốc
toolsmith=Lò rèn dụng cụ|cooperage=Xưởng làm thùng|cartwright=Xưởng xe|engine_works=Xưởng động cơ|lathe_works=Xưởng máy tiện|heavy_works=Xưởng công nghiệp nặng
saffra_garden=Vườn saffra|mirel_terrace=Đồi chè mirel|luneth_grove=Rừng luneth|varn_field=Ruộng varn|elowen_bog=Đầm lầy elowen|solith_mine=Mỏ solith|argen_mine=Mỏ argen|keshite_dig=Hố đào keshite|dravine_pit=Hố dravine|mythar_mine=Mỏ mythar
spice_house=Nhà gia vị|silk_mill=Xưởng lụa|dye_works=Xưởng nhuộm|goldsmith=Tiệm vàng|silversmith=Tiệm bạc|tea_house=Quán trà|perfumery=Tiệm nước hoa|lapidary=Xưởng mài đá quý|elixir_house=Nhà thuốc tiên|mythar_forge=Lò rèn mythar|filament_works=Xưởng dây tóc
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "vi", patterns, banned: new RegExp("\\b(?:địt|lồn)\\b", "iu") };
