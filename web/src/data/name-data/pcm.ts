import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: pcm name tables. Latin script: the English fantasy place names are kept, so there are
// no curatedPlaces/starts/middles/ends. Same order and length as web/src/data/names.ts.

// landforms (7): a suffix after the place name
const landforms = ['Valley', 'Swamp', 'Hills', 'Reach', 'Moor', 'Hollow', 'Border'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Grain|produce=Veg and fruit|livestock=Animals|fish=Fish|fibre=Fibre|timber=Wood log|stone=Stone|clay=Clay|ore=Ore|salt=Salt|aether_stone=Aether stone
flour=Flour|malt=Malt|meat=Meat|hides=Animal skin|leather=Leather|yarn=Thread|cloth=Cloth|lumber=Plank wood|charcoal=Charcoal|cut_stone=Cut stone|brick=Brick|iron=Iron|copper=Copper|paper=Paper|glass=Glass|aether_fuel=Aether fuel|rune_gears=Rune gear|sunseed_oil=Sunseed oil|rune_steel=Rune steel|alchemic_reagent=Alchemy chemical|mana_wire=Mana wire|alchemic_cement=Alchemy cement|aether_cell=Aether cell
bread=Bread|porridge=Pap|cheese=Cheese|salt_fish=Salt fish|sausage=Sausage|pickles=Pickle|ale=Ale|clothes=Clothes|shoes=Shoe|pottery=Clay pot|cookware=Cooking pot|candles=Candle|furniture=Furniture|pastries=Pastry|spirits=Strong drink|fine_clothes=Fine clothes|soap=Soap|books=Book|glassware=Glass ware|mirrors=Mirror|canned_food=Canned food|aether_stove=Aether stove|aether_lamp=Aether lamp|herald_sheet=Herald paper|rune_clock=Rune clock|rune_cutlery=Rune steel spoon and knife|resonance_horn=Resonance horn|stitching_engine=Sewing machine|gear_cycle=Gear bicycle|vigor_tonic=Strength tonic
hand_tools=Hand tools|barrels=Barrel|cart=Cart|mill_gear=Mill gear|millstone=Grinding stone|wagon=Big cart|aether_engine=Aether engine|aether_conduit=Aether pipe|rune_lathe=Rune lathe|precision_runetools=Fine rune tools|aether_dynamo=Aether dynamo|rune_frame=Rune steel frame
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Saffra spice|luneth_silk=Luneth silk|varn_cloth=Varn dye cloth|solith_jewellery=Solith jewellery|argen_plate=Argen plate|mirel_tea=Mirel tea|saffra_perfume=Saffra perfume|argen_fittings=Argen fittings|elowen_elixir=Elowen medicine|keshite_bearings=Keshite bearings|mythar_alloy=Mythar alloy|dravine_filament=Dravine thread
`);
const facilities = nameTable(`
grain_farm=Grain farm|produce_farm=Veg farm|ranch=Ranch|hunting_lodge=Hunter camp|fishery=Fishing place|fibre_farm=Fibre farm|logging_camp=Wood cutting camp|quarry=Quarry|clay_pit=Clay pit|mine=Mine|salt_works=Salt place|aether_mine=Aether mine
mill=Mill|malthouse=Malt house|butchery=Butcher shop|tannery=Skin tannery|spinnery=Spinning house|weavery=Weaving house|sawmill=Sawmill|charcoal_kiln=Charcoal kiln|stoneyard=Stone yard|brickworks=Brick yard|iron_smelter=Iron smelter|copper_smelter=Copper smelter|paper_mill=Paper mill|glassworks=Glass factory|aether_refinery=Aether refinery|gear_foundry=Gear foundry|oil_press=Oil press|reagent_works=Chemical works|steelworks=Steel works|wire_works=Wire works|cement_kiln=Cement kiln|cell_works=Cell works
bakery=Bakery|porridge_kitchen=Pap kitchen|brewery=Brewery|dairy=Dairy|fish_salter=Fish salter|pickler=Pickle maker|sausage_maker=Sausage maker|tailor=Tailor|cobbler=Shoe maker|potter=Potter|ironmonger=Iron shop|joinery=Carpenter shop|chandlery=Candle maker|printing_house=Print house|glassblower=Glass blower|cannery=Cannery|lampworks=Lamp works|clockmaker=Clock maker|artifice_works=Gadget works|apothecary=Chemist shop
toolsmith=Tool smith|cooperage=Barrel maker|cartwright=Cart maker|engine_works=Engine works|lathe_works=Lathe works|heavy_works=Heavy works
saffra_garden=Saffra garden|mirel_terrace=Mirel terrace|luneth_grove=Luneth grove|varn_field=Varn field|elowen_bog=Elowen swamp|solith_mine=Solith mine|argen_mine=Argen mine|keshite_dig=Keshite dig|dravine_pit=Dravine pit|mythar_mine=Mythar mine
spice_house=Spice house|silk_mill=Silk mill|dye_works=Dye works|goldsmith=Gold smith|silversmith=Silver smith|tea_house=Tea house|perfumery=Perfume shop|lapidary=Gem cutter|elixir_house=Elixir house|mythar_forge=Mythar forge|filament_works=Thread works
`);
export const names: NameData = { ...englishNames, goods, facilities, landforms, curatedPlaces: { ...englishNames.curatedPlaces, k0n0r0: patterns.place("Ashford", landforms[0]!) }, code: "pcm", patterns, banned: new RegExp("\\b(?:fuck|shit)\\b", "iu") };
