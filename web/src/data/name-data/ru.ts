import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: ru name tables, same order and length as web/src/data/names.ts.
// Places are transliterations of the English fantasy names; the syllable tables map one to one.
const curatedPlaces: Record<string, string> = {
  k0: 'Олдермир', k1: 'Кессрин', k2: 'Солвейн', k3: 'Талгард', k4: 'Эмбервейл',
  k0n0: 'Варн', k0n1: 'Халвеш', k0n2: 'Корвит', k0n3: 'Браннок', k0n4: 'Элсмир',
  k1n0: 'Дравик', k1n1: 'Серавел', k1n2: 'Морроуфен', k1n3: 'Истрел', k1n4: 'Куэллмарк',
  k2n0: 'Ашкар', k2n1: 'Тамарис', k2n2: 'Ондреа', k2n3: 'Зефран', k2n4: 'Калвос',
  k3n0: 'Гримхольт', k3n1: 'Норвик', k3n2: 'Скельде', k3n3: 'Хротмар', k3n4: 'Изенвальд',
  k4n0: 'Пирран', k4n1: 'Лумет', k4n2: 'Синдрел', k4n3: 'Варроумур', k4n4: 'Солас',
  k0n0r0: 'Эшфорд-Вейл', k0n0r1: 'Грейфен', k0n0r0c0: 'Эшфорд', k0n0r0c1: 'Торнхолд', k0n0r0c2: 'Ферли',
  k0n0r0c3: 'Оакхерст', k0n0r0c4: 'Солтмарш', k0n0r1c4: 'Рейвенсгейт', k0n0r0c0v1: 'Миллбрук',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = 'Ал Бел Кор Дал Эл Фал Гал Хал Ил Кел Лор Мел Нор Ор Пел Вел'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = 'а ба де эн фа га ха и ла ме на о ра се та ве'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = 'бан ден фен гар лен мер мон нар рен рис сар тен тор вал вен вин'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['Долина', 'Болото', 'Холмы', 'Прибрежье', 'Пустошь', 'Лощина', 'Марка'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Зерно|produce=Овощи и фрукты|livestock=Скот|fish=Рыба|fibre=Волокно|timber=Брёвна|stone=Камень|clay=Глина|ore=Руда|salt=Соль|aether_stone=Эфирный камень
flour=Мука|malt=Солод|meat=Мясо|hides=Шкуры|leather=Кожа|yarn=Пряжа|cloth=Ткань|lumber=Пиломатериалы|charcoal=Древесный уголь|cut_stone=Тёсаный камень|brick=Кирпич|iron=Железо|copper=Медь|paper=Бумага|glass=Стекло|aether_fuel=Эфирное топливо|rune_gears=Рунические шестерни|sunseed_oil=Масло солнечного семени|rune_steel=Рунная сталь|alchemic_reagent=Алхимический реагент|mana_wire=Мана-провод|alchemic_cement=Алхимический цемент|aether_cell=Эфирная ячейка
bread=Хлеб|porridge=Каша|cheese=Сыр|salt_fish=Солёная рыба|sausage=Колбаса|pickles=Соленья|ale=Эль|clothes=Одежда|shoes=Обувь|pottery=Керамика|cookware=Кухонная утварь|candles=Свечи|furniture=Мебель|pastries=Выпечка|spirits=Крепкие напитки|fine_clothes=Нарядная одежда|soap=Мыло|books=Книги|glassware=Стеклянная посуда|mirrors=Зеркала|canned_food=Консервы|aether_stove=Эфирная печь|aether_lamp=Эфирная лампа|herald_sheet=Листок глашатая|rune_clock=Рунические часы|rune_cutlery=Приборы из рунной стали|resonance_horn=Резонансный рог|stitching_engine=Швейная машина|gear_cycle=Шестерённый велосипед|vigor_tonic=Тонизирующий эликсир
hand_tools=Ручные инструменты|barrels=Бочки|cart=Телега|mill_gear=Мельничная шестерня|millstone=Жёрнов|wagon=Фургон|aether_engine=Эфирный двигатель|aether_conduit=Эфирный трубопровод|rune_lathe=Рунический токарный станок|precision_runetools=Точные рунические инструменты|aether_dynamo=Эфирная динамо-машина|rune_frame=Рама из рунной стали
saffra=Саффра|mirel=Мирел|luneth=Лунет|varn=Варн|elowen=Эловен|solith=Солит|argen=Арген|keshite=Кешит|dravine=Дравин|mythar=Митар
saffra_spice=Специя саффра|luneth_silk=Шёлк лунет|varn_cloth=Ткань, окрашенная варном|solith_jewellery=Украшения из солита|argen_plate=Сервиз из аргена|mirel_tea=Чай мирел|saffra_perfume=Духи саффра|argen_fittings=Фурнитура из аргена|elowen_elixir=Эликсир эловена|keshite_bearings=Подшипники из кешита|mythar_alloy=Сплав митара|dravine_filament=Нить дравина
`);
const facilities = nameTable(`
grain_farm=Зерновая ферма|produce_farm=Овощная ферма|ranch=Ранчо|hunting_lodge=Охотничья заимка|fishery=Рыбный промысел|fibre_farm=Ферма волокна|logging_camp=Лесоповал|quarry=Каменоломня|clay_pit=Глиняный карьер|mine=Рудник|salt_works=Соляные промыслы|aether_mine=Эфирный рудник
mill=Мельница|malthouse=Солодовня|butchery=Бойня|tannery=Кожевня|spinnery=Прядильня|weavery=Ткацкая|sawmill=Лесопилка|charcoal_kiln=Угольная печь|stoneyard=Каменотёсная|brickworks=Кирпичный завод|iron_smelter=Железоплавильня|copper_smelter=Медеплавильня|paper_mill=Бумажная фабрика|glassworks=Стекольный завод|aether_refinery=Эфирный очистной завод|gear_foundry=Литейная шестерён|oil_press=Маслобойня|reagent_works=Завод реагентов|steelworks=Сталелитейный завод|wire_works=Проволочный завод|cement_kiln=Цементная печь|cell_works=Завод ячеек
bakery=Пекарня|porridge_kitchen=Кашеварня|brewery=Пивоварня|dairy=Молочная ферма|fish_salter=Рыбосолильня|pickler=Засолочная|sausage_maker=Колбасная|tailor=Портняжная|cobbler=Сапожная|potter=Гончарная|ironmonger=Скобяная лавка|joinery=Столярная|chandlery=Свечная|printing_house=Типография|glassblower=Стеклодувная|cannery=Консервный завод|lampworks=Ламповая мастерская|clockmaker=Часовая мастерская|artifice_works=Мастерская механизмов|apothecary=Аптека
toolsmith=Инструментальная кузня|cooperage=Бондарня|cartwright=Тележная мастерская|engine_works=Моторный завод|lathe_works=Токарный завод|heavy_works=Тяжёлый завод
saffra_garden=Сад саффра|mirel_terrace=Чайная терраса мирел|luneth_grove=Роща лунет|varn_field=Поле варна|elowen_bog=Болото эловена|solith_mine=Рудник солита|argen_mine=Рудник аргена|keshite_dig=Раскоп кешита|dravine_pit=Яма дравина|mythar_mine=Рудник митара
spice_house=Дом специй|silk_mill=Шёлковая фабрика|dye_works=Красильня|goldsmith=Золотых дел мастерская|silversmith=Серебряных дел мастерская|tea_house=Чайный дом|perfumery=Парфюмерная|lapidary=Огранщик|elixir_house=Дом эликсиров|mythar_forge=Кузня митара|filament_works=Завод нитей|transmutation_works=Завод трансмутации
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "ru", patterns, banned: new RegExp("хуй|пизд|бляд", "iu") };
