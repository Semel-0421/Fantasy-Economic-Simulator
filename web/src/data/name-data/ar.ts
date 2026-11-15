import type { NameData } from '../name-types';
import { nameTable } from '../name-table';
import { englishNames } from './en';
// Plan 7D Task 3: ar name tables, same order and length as names-ko.ts.
const curatedPlaces: Record<string, string> = {
  k0: 'ألدرمير', k1: 'كيسرين', k2: 'سولفين', k3: 'ثالغارد', k4: 'إمبرفيل', k0n0: 'فارن', k0n1: 'هالفيش', k0n2: 'كورويث', k0n3: 'برانوك', k0n4: 'إلزمير', k1n0: 'درافيك', k1n1: 'سيرافل', k1n2: 'موروفن', k1n3: 'إيسترل', k1n4: 'كويلمارك', k2n0: 'أشكار', k2n1: 'تاماريس', k2n2: 'أوندريا', k2n3: 'زيفران', k2n4: 'كالفوس', k3n0: 'غريمهولت', k3n1: 'نورفيك', k3n2: 'سكيلدي', k3n3: 'هروثمار', k3n4: 'إيزنفالد', k4n0: 'بيران', k4n1: 'لوميث', k4n2: 'سيندريل', k4n3: 'فاروومور', k4n4: 'سولاس', k0n0r0: 'وادي أشفورد', k0n0r1: 'غريفن', k0n0r0c0: 'أشفورد', k0n0r0c1: 'ثورنهولد', k0n0r0c2: 'فيرنلي', k0n0r0c3: 'أوكهيرست', k0n0r0c4: 'سولتمارش', k0n0r1c4: 'رافنزغيت', k0n0r0c0v1: 'ميلبروك',
};

const starts = 'أل بيل كور دال إل فال غال هال إيل كيل لور ميل نور أور بل فيل'.split(' ');
const middles = 'ا با دي ان فا غا ها ي لا مي نا و را سي تا في'.split(' ');
const ends = 'بان دن فن غار لن مير مون نار رن ريس سار تن تور فال فين وين'.split(' ');

const landforms = ['وادي', 'مستنقع', 'تلال', 'امتداد', 'سهل', 'منخفض', 'تخوم'];


const patterns: NameData["patterns"] = { place: (name,landform) => `${name} ${landform}` };
const goods = nameTable(`
grain=حبوب|produce=خضروات وفواكه|livestock=ماشية|fish=سمك|fibre=ألياف|timber=جذوع الأشجار|stone=حجر|clay=طين|ore=خام|salt=ملح|aether_stone=حجر الأثير
flour=دقيق|malt=مالت|meat=لحم|hides=جلود خام|leather=جلد مدبوغ|yarn=خيوط|cloth=قماش|lumber=خشب منشور|charcoal=فحم نباتي|cut_stone=حجر منحوت|brick=طوب|iron=حديد|copper=نحاس|paper=ورق|glass=زجاج|aether_fuel=وقود الأثير|rune_gears=تروس رونية|sunseed_oil=زيت بذور الشمس|rune_steel=فولاذ روني|alchemic_reagent=كاشف كيميائي سحري|mana_wire=سلك المانا|alchemic_cement=أسمنت كيميائي سحري|aether_cell=خلية أثير
bread=خبز|porridge=عصيدة|cheese=جبن|salt_fish=سمك مملح|sausage=نقانق|pickles=مخللات|ale=جعة إيل|clothes=ملابس|shoes=أحذية|pottery=فخار|cookware=أدوات طبخ|candles=شموع|furniture=أثاث|pastries=معجنات|spirits=مشروبات روحية|fine_clothes=ملابس فاخرة|soap=صابون|books=كتب|glassware=أواني زجاجية|mirrors=مرايا|canned_food=أطعمة معلبة|aether_stove=موقد الأثير|aether_lamp=مصباح الأثير|herald_sheet=صحيفة المنادي|rune_clock=ساعة رونية|rune_cutlery=أدوات مائدة من الفولاذ الروني|resonance_horn=بوق الرنين|stitching_engine=آلة خياطة|gear_cycle=دراجة التروس|vigor_tonic=منشّط الحيوية
hand_tools=أدوات يدوية|barrels=براميل|cart=عربة|mill_gear=ترس الطاحونة|millstone=حجر الرحى|wagon=عربة نقل|aether_engine=محرك الأثير|aether_conduit=أنبوب الأثير|rune_lathe=مخرطة رونية|precision_runetools=أدوات رونية دقيقة|aether_dynamo=مولد الأثير|rune_frame=هيكل من الفولاذ الروني
saffra=سافرا|mirel=ميريل|luneth=لونيث|varn=فارن|elowen=إيلوين|solith=سوليث|argen=أرجين|keshite=كيشايت|dravine=دريفين|mythar=ميثار
saffra_spice=توابل سافرا|luneth_silk=حرير لونيث|varn_cloth=قماش مصبوغ بفارن|solith_jewellery=مجوهرات سوليث|argen_plate=أطباق أرجين|mirel_tea=شاي ميريل|saffra_perfume=عطر سافرا|argen_fittings=تجهيزات أرجين|elowen_elixir=إكسير إيلوين|keshite_bearings=محامل كيشايت|mythar_alloy=سبيكة ميثار|dravine_filament=فتيل دريفين
`);
const facilities = nameTable(`
grain_farm=مزرعة حبوب|produce_farm=مزرعة خضروات وفواكه|ranch=مزرعة ماشية|hunting_lodge=كوخ صيد|fishery=مصيدة أسماك|fibre_farm=مزرعة ألياف|logging_camp=معسكر قطع الأخشاب|quarry=مقلع|clay_pit=حفرة طين|mine=منجم|salt_works=ملاحة|aether_mine=منجم الأثير
mill=طاحونة|malthouse=مصنع المالت|butchery=مسلخ|tannery=مدبغة|spinnery=مغزل|weavery=مشغل نسيج|sawmill=منشرة|charcoal_kiln=فرن الفحم|stoneyard=ورشة نحت الحجر|brickworks=مصنع الطوب|iron_smelter=مصهر الحديد|copper_smelter=مصهر النحاس|paper_mill=مصنع الورق|glassworks=مصنع الزجاج|aether_refinery=مصفاة الأثير|gear_foundry=مسبك التروس|oil_press=معصرة زيت|reagent_works=مصنع الكواشف|steelworks=مصنع الفولاذ|wire_works=مصنع الأسلاك|cement_kiln=فرن الأسمنت|cell_works=مصنع الخلايا
bakery=مخبز|porridge_kitchen=مطبخ العصيدة|brewery=مصنع الجعة|dairy=مصنع ألبان|fish_salter=مملحة الأسماك|pickler=مصنع المخللات|sausage_maker=مصنع النقانق|tailor=خياط|cobbler=إسكافي|potter=فخاري|ironmonger=حدّاد أدوات منزلية|joinery=ورشة نجارة|chandlery=مشغل الشموع|printing_house=مطبعة|glassblower=نافخ الزجاج|cannery=مصنع المعلبات|lampworks=مشغل المصابيح|clockmaker=صانع ساعات|artifice_works=ورشة الابتكارات|apothecary=صيدلية
toolsmith=حدّاد الأدوات|cooperage=ورشة البراميل|cartwright=ورشة العربات|engine_works=مصنع المحركات|lathe_works=مصنع المخارط|heavy_works=المصنع الثقيل
saffra_garden=بستان سافرا|mirel_terrace=مدرجات ميريل|luneth_grove=بستان لونيث|varn_field=حقل فارن|elowen_bog=مستنقع إيلوين|solith_mine=منجم سوليث|argen_mine=منجم أرجين|keshite_dig=حفرة كيشايت|dravine_pit=حفرة دريفين|mythar_mine=منجم ميثار
spice_house=بيت التوابل|silk_mill=مصنع الحرير|dye_works=مصبغة|goldsmith=صائغ ذهب|silversmith=صائغ فضة|tea_house=بيت الشاي|perfumery=محل العطور|lapidary=صقّال الأحجار|elixir_house=بيت الإكسير|mythar_forge=حدادة ميثار|filament_works=مصنع الفتائل
`);
export const names: NameData = { ...englishNames, goods, facilities, starts, middles, ends, landforms, curatedPlaces: curatedPlaces, code: "ar", patterns, banned: new RegExp("كس أم|شرموط", "iu") };
