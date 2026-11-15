import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: ur name tables, same order and length as names-ko.ts.
const curatedPlaces: Record<string, string> = {
  k0: 'ایلڈرمیئر', k1: 'کیسرن', k2: 'سولوین', k3: 'تھالگارڈ', k4: 'ایمبرویل', k0n0: 'وارن', k0n1: 'ہالویش', k0n2: 'کورویتھ', k0n3: 'برینوک', k0n4: 'ایلزمیئر', k1n0: 'ڈراوک', k1n1: 'سیراول', k1n2: 'موروفین', k1n3: 'اسٹریل', k1n4: 'کویلمارک', k2n0: 'آشکار', k2n1: 'تماریس', k2n2: 'اونڈریا', k2n3: 'زیفران', k2n4: 'کالووس', k3n0: 'گریمہولٹ', k3n1: 'نورویک', k3n2: 'اسکیلڈے', k3n3: 'روتھمار', k3n4: 'آئزنوالڈ', k4n0: 'پیران', k4n1: 'لومیتھ', k4n2: 'سنڈریل', k4n3: 'ویرومور', k4n4: 'سولس', k0n0r0: 'ایشفورڈ ویل', k0n0r1: 'گرے فین', k0n0r0c0: 'ایشفورڈ', k0n0r0c1: 'تھورن ہولڈ', k0n0r0c2: 'فرنلی', k0n0r0c3: 'اوک ہرسٹ', k0n0r0c4: 'سالٹ مارش', k0n0r1c4: 'ریونزگیٹ', k0n0r0c0v1: 'ملبروک',
};

const starts = 'آل بیل کور ڈال ایل فال گال ہال اِل کیل لور میل نور اور پیل ویل'.split(' ');
const middles = 'ا با ڈی ین فا گا ہا ای لا می نا او را سی تا وی'.split(' ');
const ends = 'بان ڈین فین گار لین میر مون نار رین رس سار ٹین ٹور وال وین ون'.split(' ');

const landforms = ['وادی', 'دلدل', 'ٹیلے', 'پھیلاؤ', 'میدان', 'گڑھا', 'سرحد'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=اناج|produce=پھل اور سبزیاں|livestock=مویشی|fish=مچھلی|fibre=ریشہ|timber=لکڑی کے لٹھے|stone=پتھر|clay=مٹی|ore=خام دھات|salt=نمک|aether_stone=ایتھر پتھر
flour=آٹا|malt=مالٹ|meat=گوشت|hides=کچی کھال|leather=چمڑا|yarn=دھاگا|cloth=کپڑا|lumber=چیری ہوئی لکڑی|charcoal=لکڑی کا کوئلہ|cut_stone=تراشا ہوا پتھر|brick=اینٹ|iron=لوہا|copper=تانبا|paper=کاغذ|glass=شیشہ|aether_fuel=ایتھر ایندھن|rune_gears=رون گیئر|sunseed_oil=سورج بیج کا تیل|rune_steel=رون فولاد|alchemic_reagent=کیمیائی ری ایجنٹ|mana_wire=مانا تار|alchemic_cement=کیمیائی سیمنٹ|aether_cell=ایتھر سیل
bread=روٹی|porridge=دلیہ|cheese=پنیر|salt_fish=نمکین مچھلی|sausage=ساسیج|pickles=اچار|ale=ایل|clothes=ملبوسات|shoes=جوتے|pottery=مٹی کے برتن|cookware=باورچی خانے کے برتن|candles=موم بتیاں|furniture=فرنیچر|pastries=پیسٹری|spirits=شراب|fine_clothes=عمدہ ملبوسات|soap=صابن|books=کتابیں|glassware=شیشے کے برتن|mirrors=آئینے|canned_food=ڈبہ بند خوراک|aether_stove=ایتھر چولہا|aether_lamp=ایتھر چراغ|herald_sheet=قاصد اخبار|rune_clock=رون گھڑی|rune_cutlery=رون فولاد کے کانٹے چھری|resonance_horn=گونج بگل|stitching_engine=سلائی مشین|gear_cycle=گیئر سائیکل|vigor_tonic=طاقت ٹانک
hand_tools=ہاتھ کے اوزار|barrels=پیپے|cart=ٹھیلا|mill_gear=چکی کا گیئر|millstone=چکی کا پاٹ|wagon=مال گاڑی|aether_engine=ایتھر انجن|aether_conduit=ایتھر نالی|rune_lathe=رون خراد|precision_runetools=درست رون اوزار|aether_dynamo=ایتھر ڈائنمو|rune_frame=رون فولاد کا ڈھانچا
saffra=سافرا|mirel=میریل|luneth=لونیتھ|varn=وارن|elowen=ایلووین|solith=سولتھ|argen=ارجن|keshite=کیشائٹ|dravine=ڈراوین|mythar=میتھار
saffra_spice=سافرا مسالہ|luneth_silk=لونیتھ ریشم|varn_cloth=وارن رنگا کپڑا|solith_jewellery=سولتھ زیورات|argen_plate=ارجن تھال|mirel_tea=میریل چائے|saffra_perfume=سافرا عطر|argen_fittings=ارجن فٹنگز|elowen_elixir=ایلووین اکسیر|keshite_bearings=کیشائٹ بیئرنگ|mythar_alloy=میتھار مرکب دھات|dravine_filament=ڈراوین تنت
`);
const facilities = nameTable(`
grain_farm=اناج کا کھیت|produce_farm=پھل سبزی کا کھیت|ranch=مویشی فارم|hunting_lodge=شکار کی جھونپڑی|fishery=ماہی گیری کا مقام|fibre_farm=ریشے کا کھیت|logging_camp=لکڑی کٹائی کا کیمپ|quarry=پتھر کی کان|clay_pit=مٹی کا گڑھا|mine=کان|salt_works=نمک کا کارخانہ|aether_mine=ایتھر کان
mill=چکی|malthouse=مالٹ گھر|butchery=قصاب خانہ|tannery=دباغت خانہ|spinnery=دھاگا کاتنے کا گھر|weavery=کھڈی گھر|sawmill=آرا مشین|charcoal_kiln=کوئلے کی بھٹی|stoneyard=پتھر تراش ورکشاپ|brickworks=اینٹوں کا بھٹہ|iron_smelter=لوہا پگھلانے کی بھٹی|copper_smelter=تانبا پگھلانے کی بھٹی|paper_mill=کاغذ کی مل|glassworks=شیشے کا کارخانہ|aether_refinery=ایتھر ریفائنری|gear_foundry=گیئر ڈھلائی گھر|oil_press=تیل کا کولہو|reagent_works=ری ایجنٹ کارخانہ|steelworks=فولاد کا کارخانہ|wire_works=تار کا کارخانہ|cement_kiln=سیمنٹ کی بھٹی|cell_works=سیل کا کارخانہ
bakery=نان بائی|porridge_kitchen=دلیہ باورچی خانہ|brewery=شراب سازی گھر|dairy=ڈیری فارم|fish_salter=مچھلی نمکین گھر|pickler=اچار گھر|sausage_maker=ساسیج گھر|tailor=درزی|cobbler=موچی|potter=کمہار|ironmonger=لوہے کے سامان کی دکان|joinery=بڑھئی کی ورکشاپ|chandlery=موم بتی کی ورکشاپ|printing_house=چھاپہ خانہ|glassblower=شیشہ گر|cannery=ڈبہ بندی کا کارخانہ|lampworks=چراغ ساز ورکشاپ|clockmaker=گھڑی ساز|artifice_works=آلات کی ورکشاپ|apothecary=دواخانہ
toolsmith=اوزار لوہار|cooperage=پیپا ورکشاپ|cartwright=گاڑی ورکشاپ|engine_works=انجن کارخانہ|lathe_works=خراد کارخانہ|heavy_works=بھاری کارخانہ
saffra_garden=سافرا باغ|mirel_terrace=میریل زینہ دار باغ|luneth_grove=لونیتھ جھنڈ|varn_field=وارن کھیت|elowen_bog=ایلووین دلدل|solith_mine=سولتھ کان|argen_mine=ارجن کان|keshite_dig=کیشائٹ کھدائی|dravine_pit=ڈراوین گڑھا|mythar_mine=میتھار کان
spice_house=مسالہ گھر|silk_mill=ریشم مل|dye_works=رنگائی گھر|goldsmith=سنار|silversmith=چاندی ساز|tea_house=چائے خانہ|perfumery=عطر خانہ|lapidary=جوہری|elixir_house=اکسیر گھر|mythar_forge=میتھار بھٹی|filament_works=تنت کارخانہ
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "ur", patterns, banned: new RegExp("چوتیا|بھوسڑی", "iu") };
