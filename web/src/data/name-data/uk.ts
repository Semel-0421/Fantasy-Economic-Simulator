import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// uk name tables, same order and length as web/src/data/names.ts.
// Places are transliterations of the English fantasy names; the syllable tables map one to one.
const curatedPlaces: Record<string, string> = {
  k0: 'Олдермір', k1: 'Кессрін', k2: 'Солвейн', k3: 'Талгард', k4: 'Ембервейл',
  k0n0: 'Варн', k0n1: 'Халвеш', k0n2: 'Корвіт', k0n3: 'Браннок', k0n4: 'Елсмір',
  k1n0: 'Дравік', k1n1: 'Серавел', k1n2: 'Морроуфен', k1n3: 'Істрел', k1n4: 'Куелмарк',
  k2n0: 'Ашкар', k2n1: 'Тамаріс', k2n2: 'Ондреа', k2n3: 'Зефран', k2n4: 'Калвос',
  k3n0: 'Грімгольт', k3n1: 'Норвік', k3n2: 'Скельде', k3n3: 'Хротмар', k3n4: 'Ізенвальд',
  k4n0: 'Пірран', k4n1: 'Лумет', k4n2: 'Сіндрел', k4n3: 'Варроумур', k4n4: 'Солас',
  k0n0r0: 'Ешфорд-Вейл', k0n0r1: 'Грейфен', k0n0r0c0: 'Ешфорд', k0n0r0c1: 'Торнгольд', k0n0r0c2: 'Ферлі',
  k0n0r0c3: 'Оукгерст', k0n0r0c4: 'Солтмарш', k0n0r1c4: 'Рейвенсгейт', k0n0r0c0v1: 'Міллбрук',
};

// starts: 'al bel cor dal el fal gal hal il kel lor mel nor or pel vel'
const starts = 'Ал Бел Кор Дал Ел Фал Гал Хал Іл Кел Лор Мел Нор Ор Пел Вел'.split(' ');
// middles: 'a ba de en fa ga ha i la me na o ra se ta ve'
const middles = 'а ба де ен фа га ха і ла ме на о ра се та ве'.split(' ');
// ends: 'ban den fen gar len mer mon nar ren ris sar ten tor val ven win'
const ends = 'бан ден фен гар лен мер мон нар рен ріс сар тен тор вал вен він'.split(' ');

// landforms: 'Vale', 'Fen', 'Downs', 'Reach', 'Moor', 'Hollow', 'March' (a suffix after the name)
const landforms = ['Долина', 'Болото', 'Пагорби', 'Узбережжя', 'Пустош', 'Улоговина', 'Марка'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=Зерно|produce=Овочі та фрукти|livestock=Худоба|fish=Риба|fibre=Волокно|timber=Колоди|stone=Камінь|clay=Глина|ore=Руда|salt=Сіль|aether_stone=Ефірний камінь
flour=Борошно|malt=Солод|meat=М’ясо|hides=Шкури|leather=Шкіра|yarn=Пряжа|cloth=Тканина|lumber=Пиломатеріали|charcoal=Деревне вугілля|cut_stone=Тесаний камінь|brick=Цегла|iron=Залізо|copper=Мідь|paper=Папір|glass=Скло|aether_fuel=Ефірне паливо|rune_gears=Рунічні шестерні|sunseed_oil=Олія сонячного насіння|rune_steel=Рунна сталь|alchemic_reagent=Алхімічний реагент|mana_wire=Мана-дріт|alchemic_cement=Алхімічний цемент|aether_cell=Ефірна комірка
bread=Хліб|porridge=Каша|cheese=Сир|salt_fish=Солона риба|sausage=Ковбаса|pickles=Соління|ale=Ель|clothes=Одяг|shoes=Взуття|pottery=Кераміка|cookware=Кухонне начиння|candles=Свічки|furniture=Меблі|pastries=Випічка|spirits=Міцні напої|fine_clothes=Святковий одяг|soap=Мило|books=Книги|glassware=Скляний посуд|mirrors=Дзеркала|canned_food=Консерви|aether_stove=Ефірна піч|aether_lamp=Ефірна лампа|herald_sheet=Листок оповісника|rune_clock=Рунічний годинник|rune_cutlery=Прибори з рунної сталі|resonance_horn=Резонансний ріг|stitching_engine=Швейна машина|gear_cycle=Шестерневий велосипед|vigor_tonic=Тонізувальний еліксир
hand_tools=Ручні інструменти|barrels=Бочки|cart=Віз|mill_gear=Млинова шестерня|millstone=Жорна|wagon=Фургон|aether_engine=Ефірний двигун|aether_conduit=Ефірний трубопровід|rune_lathe=Рунічний токарний верстат|precision_runetools=Точні рунічні інструменти|aether_dynamo=Ефірна динамо-машина|rune_frame=Рама з рунної сталі
saffra=Саффра|mirel=Мірел|luneth=Лунет|varn=Варн|elowen=Еловен|solith=Соліт|argen=Арген|keshite=Кешит|dravine=Дравін|mythar=Мітар
saffra_spice=Спеція саффра|luneth_silk=Шовк лунет|varn_cloth=Тканина, пофарбована варном|solith_jewellery=Прикраси із соліту|argen_plate=Сервіз з аргену|mirel_tea=Чай мірел|saffra_perfume=Парфуми саффра|argen_fittings=Фурнітура з аргену|elowen_elixir=Еліксир еловену|keshite_bearings=Підшипники з кешиту|mythar_alloy=Сплав мітару|dravine_filament=Нитка дравіну
`);
const facilities = nameTable(`
grain_farm=Зернова ферма|produce_farm=Овочева ферма|ranch=Ранчо|hunting_lodge=Мисливська хатина|fishery=Рибний промисел|fibre_farm=Ферма волокна|logging_camp=Лісозаготівля|quarry=Кар’єр каменю|clay_pit=Глиняний кар’єр|mine=Рудник|salt_works=Соляні промисли|aether_mine=Ефірний рудник
mill=Млин|malthouse=Солодовня|butchery=Бійня|tannery=Гарбарня|spinnery=Прядильня|weavery=Ткальня|sawmill=Тартак|charcoal_kiln=Вугільна піч|stoneyard=Каменотесня|brickworks=Цегельний завод|iron_smelter=Залізоплавильня|copper_smelter=Мідеплавильня|paper_mill=Паперова фабрика|glassworks=Скляний завод|aether_refinery=Ефірний очисний завод|gear_foundry=Ливарня шестерень|oil_press=Олійниця|reagent_works=Завод реагентів|steelworks=Сталеливарний завод|wire_works=Дротовий завод|cement_kiln=Цементна піч|cell_works=Завод комірок
bakery=Пекарня|porridge_kitchen=Кашоварня|brewery=Пивоварня|dairy=Молочна ферма|fish_salter=Рибосолильня|pickler=Засолювальня|sausage_maker=Ковбасна|tailor=Кравецька|cobbler=Шевська|potter=Гончарня|ironmonger=Залізна крамниця|joinery=Столярня|chandlery=Свічкарня|printing_house=Друкарня|glassblower=Склодувня|cannery=Консервний завод|lampworks=Лампова майстерня|clockmaker=Годинникова майстерня|artifice_works=Майстерня механізмів|apothecary=Аптека
toolsmith=Інструментальна кузня|cooperage=Бондарня|cartwright=Возова майстерня|engine_works=Моторний завод|lathe_works=Токарний завод|heavy_works=Важкий завод
saffra_garden=Сад саффра|mirel_terrace=Чайна тераса мірел|luneth_grove=Гай лунет|varn_field=Поле варну|elowen_bog=Болото еловену|solith_mine=Рудник соліту|argen_mine=Рудник аргену|keshite_dig=Розкоп кешиту|dravine_pit=Яма дравіну|mythar_mine=Рудник мітару
spice_house=Дім спецій|silk_mill=Шовкова фабрика|dye_works=Фарбувальня|goldsmith=Золотарська майстерня|silversmith=Срібна майстерня|tea_house=Чайний дім|perfumery=Парфумерна|lapidary=Огранювальна майстерня|elixir_house=Дім еліксирів|mythar_forge=Кузня мітару|filament_works=Завод ниток|transmutation_works=Завод трансмутації
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "uk", patterns, banned: new RegExp("хуй|хуї|пізд|бляд|єбан", "iu") };
