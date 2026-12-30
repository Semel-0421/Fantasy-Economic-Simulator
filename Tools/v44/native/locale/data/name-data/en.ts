import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
// UI-only names for the shipped full-scale key namespace; engine keys and save bytes stay intact.
const curatedPlaces: Record<string, string> = {
  k0: 'Aldermere', k1: 'Kessrin', k2: 'Solvane', k3: 'Thalgard', k4: 'Embervale',
  k0n0: 'Varn', k0n1: 'Halvesh', k0n2: 'Corwyth', k0n3: 'Brannock', k0n4: 'Elsmere',
  k1n0: 'Dravik', k1n1: 'Seravel', k1n2: 'Morrowfen', k1n3: 'Ystrel', k1n4: 'Quellmark',
  k2n0: 'Ashkar', k2n1: 'Tamaris', k2n2: 'Ondrea', k2n3: 'Zephran', k2n4: 'Calvos',
  k3n0: 'Grimholt', k3n1: 'Norvik', k3n2: 'Skelde', k3n3: 'Hrothmar', k3n4: 'Isenwald',
  k4n0: 'Pyrran', k4n1: 'Lumeth', k4n2: 'Cindrel', k4n3: 'Varrowmoor', k4n4: 'Solace',
  k0n0r0: 'Ashford Vale', k0n0r1: 'Greyfen',
  k0n0r0c0: 'Ashford', k0n0r0c1: 'Thornhold', k0n0r0c2: 'Fernley', k0n0r0c3: 'Oakhurst', k0n0r0c4: 'Saltmarsh',
  k0n0r1c4: 'Ravensgate', k0n0r0c0v1: 'Millbrook',
};
const starts = 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'.split(' ');
const middles = 'a ba de en fa ga ha i la me na o ra se ta ve'.split(' ');
const ends = 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'.split(' ');
const landforms = ['Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March'];
const banned = /fag|nig|cum|tit|rap|nazi|kkk|shit|fuck|dick|cock|slut|whor|ass/i;


const goods = nameTable(`
grain=Grain|produce=Produce|livestock=Livestock|fish=Fish|fibre=Fibre|timber=Timber|stone=Stone|clay=Clay|ore=Ore|salt=Salt|aether_stone=Aether stone
flour=Flour|malt=Malt|meat=Meat|hides=Hides|leather=Leather|yarn=Yarn|cloth=Cloth|lumber=Lumber|charcoal=Charcoal|cut_stone=Cut stone|brick=Brick|iron=Iron|copper=Copper|paper=Paper|glass=Glass|aether_fuel=Aether fuel|rune_gears=Rune gears|sunseed_oil=Sunseed oil|rune_steel=Rune steel|alchemic_reagent=Alchemic reagent|mana_wire=Mana wire|alchemic_cement=Alchemic cement|aether_cell=Aether cell
bread=Bread|porridge=Porridge|cheese=Cheese|salt_fish=Salt fish|sausage=Sausage|pickles=Pickles|ale=Ale|clothes=Clothes|shoes=Shoes|pottery=Pottery|cookware=Cookware|candles=Candles|furniture=Furniture|pastries=Pastries|spirits=Spirits|fine_clothes=Fine clothes|soap=Soap|books=Books|glassware=Glassware|mirrors=Mirrors|canned_food=Canned food|aether_stove=Aether stove|aether_lamp=Aether lamp|herald_sheet=Herald sheet|rune_clock=Rune clock|rune_cutlery=Rune-steel cutlery|resonance_horn=Resonance horn|stitching_engine=Stitching engine|gear_cycle=Gear cycle|vigor_tonic=Vigor tonic
hand_tools=Hand tools|barrels=Barrels|cart=Cart|mill_gear=Mill gear|millstone=Millstone|wagon=Wagon|aether_engine=Aether engine|aether_conduit=Aether conduit|rune_lathe=Rune lathe|precision_runetools=Precision rune tools|aether_dynamo=Aether dynamo|rune_frame=Rune-steel frame
saffra=Saffra|mirel=Mirel|luneth=Luneth|varn=Varn|elowen=Elowen|solith=Solith|argen=Argen|keshite=Keshite|dravine=Dravine|mythar=Mythar
saffra_spice=Saffra spice|luneth_silk=Luneth silk|varn_cloth=Varn-dyed cloth|solith_jewellery=Solith jewellery|argen_plate=Argen plate|mirel_tea=Mirel tea|saffra_perfume=Saffra perfume|argen_fittings=Argen fittings|elowen_elixir=Elowen elixir|keshite_bearings=Keshite bearings|mythar_alloy=Mythar alloy|dravine_filament=Dravine filament
`);
const facilities = nameTable(`
grain_farm=Grain farm|produce_farm=Produce farm|ranch=Ranch|hunting_lodge=Hunting lodge|fishery=Fishery|fibre_farm=Fibre farm|logging_camp=Logging camp|quarry=Quarry|clay_pit=Clay pit|mine=Mine|salt_works=Salt works|aether_mine=Aether mine
mill=Mill|malthouse=Malthouse|butchery=Butchery|tannery=Tannery|spinnery=Spinnery|weavery=Weavery|sawmill=Sawmill|charcoal_kiln=Charcoal kiln|stoneyard=Stoneyard|brickworks=Brickworks|iron_smelter=Iron smelter|copper_smelter=Copper smelter|paper_mill=Paper mill|glassworks=Glassworks|aether_refinery=Aether refinery|gear_foundry=Gear foundry|oil_press=Oil press|reagent_works=Reagent works|steelworks=Steelworks|wire_works=Wire works|cement_kiln=Cement kiln|cell_works=Cell works
bakery=Bakery|porridge_kitchen=Porridge kitchen|brewery=Brewery|dairy=Dairy|fish_salter=Fish salter|pickler=Pickler|sausage_maker=Sausage maker|tailor=Tailor|cobbler=Cobbler|potter=Potter|ironmonger=Ironmonger|joinery=Joinery|chandlery=Chandlery|printing_house=Printing house|glassblower=Glassblower|cannery=Cannery|lampworks=Lampworks|clockmaker=Clockmaker|artifice_works=Artifice works|apothecary=Apothecary
toolsmith=Toolsmith|cooperage=Cooperage|cartwright=Cartwright|engine_works=Engine works|lathe_works=Lathe works|heavy_works=Heavy works
saffra_garden=Saffra garden|mirel_terrace=Mirel terrace|luneth_grove=Luneth grove|varn_field=Varn field|elowen_bog=Elowen bog|solith_mine=Solith mine|argen_mine=Argen mine|keshite_dig=Keshite dig|dravine_pit=Dravine pit|mythar_mine=Mythar mine
spice_house=Spice house|silk_mill=Silk mill|dye_works=Dye works|goldsmith=Goldsmith|silversmith=Silversmith|tea_house=Tea house|perfumery=Perfumery|lapidary=Lapidary|elixir_house=Elixir house|mythar_forge=Mythar forge|filament_works=Filament works|transmutation_works=Transmutation works
`);
export const englishNames: NameData = {code: "en", goods, facilities, curatedPlaces, starts, middles, ends, landforms, banned, patterns: { place: (name,landform) => `${name} ${landform}` }};
