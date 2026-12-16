// Text of the Storage Optimization / Graphics mod (أحمد معلش (AhmedM3lsh)).
// The launcher's own catalogs (`locales/*.ts`) must cover every `t()` string
// in all 13 languages; the mod's text is kept apart so that rule still holds:
// `m()` uses the launcher catalog when it has the text, then this Arabic
// table, then English. Placeholders are `{0}`, `{1}`, as in `t()`.
import { getLanguage, t } from './i18n'
import { esc } from './ui'

const AR: Readonly<Record<string, string>> = {
  'Storage': 'التخزين',
  'Checking drives…': 'جارٍ فحص الأقراص…',
  'Scan drives': 'فحص الأقراص',
  'Scan again': 'إعادة الفحص',
  'Find the game files that cause the most hard disk reads and place them on a faster drive, keeping free space on every drive.':
    'اعثر على ملفات اللعبة التي تسبب أكثر قراءات للهارد وضعها على قرص أسرع، مع ترك مساحة فارغة على كل قرص.',
  'Hard disk': 'هارد ميكانيكي',
  'Unknown': 'غير معروف',
  'System': 'النظام',
  '{0} GB free of {1} GB': '{0} غيغابايت فارغة من {1} غيغابايت',
  'Always kept free: {0} GB': 'تُترك فارغة دائمًا: {0} غيغابايت',
  '{0} GB free now': '{0} غيغابايت فارغة الآن',
  '{0} GB after the selected copies': '{0} غيغابايت بعد النسخ المحددة',
  'keeps {0} GB free': 'يحتفظ بـ {0} غيغابايت فارغة',
  'High': 'عالية',
  'Medium': 'متوسطة',
  'Low': 'منخفضة',
  'random reads': 'قراءات عشوائية',
  'sequential': 'متتابعة',
  'mixed': 'مختلطة',
  'Linked to SSD': 'مربوط بالـ SSD',
  'Fast copy ready': 'النسخة السريعة جاهزة',
  'On SSD': 'على الـ SSD',
  'Target drive for {0}': 'القرص الهدف لـ {0}',
  'Default (256 GB)': 'الافتراضي (256 غيغابايت)',
  '{0} GB': '{0} غيغابايت',
  'DirectStorage cache': 'كاش DirectStorage',
  'Holds {0} GB of decoded textures · cap now {1} · recommended {2} GB (keeps {3} GB free on {4}:)':
    'يحتوي {0} غيغابايت من الخامات المفكوكة · الحد الحالي {1} · المقترح {2} غيغابايت (يترك {3} غيغابايت فارغة على {4}:)',
  'This cache holds decoded game textures, not shaders: moving it never rebuilds shaders. A new folder starts empty and fills again while you play.':
    'هذا الكاش يحتوي خامات اللعبة المفكوكة وليس الشيدرز: نقله لا يعيد بناء الشيدرز أبدًا. المجلد الجديد يبدأ فارغًا ويمتلئ مرة أخرى أثناء اللعب.',
  'Use {0} GB': 'استخدم {0} غيغابايت',
  'Choose cache folder…': 'اختر مجلد الكاش…',
  'Use the cache folder': 'استخدم مجلد الكاش الأصلي',
  'How to place files': 'طريقة وضع الملفات',
  'Fast copies (recommended)': 'نسخ سريعة (مستحسن)',
  'No administrator rights. VODKA reads the copy on the fast drive; the original stays on the hard disk for safety, so this does not free hard disk space. Delete the copies any time with Restore all.':
    'بدون صلاحيات مسؤول. يقرأ VODKA النسخة الموجودة على القرص السريع، ويبقى الأصل على الهارد للأمان، لذلك لا يوفّر هذا مساحة على الهارد. احذف النسخ في أي وقت بـ "استعادة الكل".',
  'Links (frees hard disk space)': 'روابط (توفّر مساحة على الهارد)',
  'The original is kept as .vodka-bak until you delete the backups, then replaced by a junction (folders) or a symbolic link (files; asks for administrator approval once unless Developer Mode is on).':
    'يُحتفظ بالأصل باسم .vodka-bak حتى تحذف النسخ الاحتياطية، ويوضع مكانه Junction (للمجلدات) أو Symbolic Link (للملفات؛ يطلب موافقة المسؤول مرة واحدة إلا إذا كان وضع المطوّر مفعّلًا).',
  'Compare every byte after copying (slower; size, date and spread samples are always compared)':
    'قارن كل بايت بعد النسخ (أبطأ؛ الحجم والتاريخ وعينات موزعة تُقارن دائمًا)',
  'File or folder': 'ملف أو مجلد',
  'Size': 'الحجم',
  'Streaming priority': 'أولوية البث',
  'Now on': 'موجود الآن على',
  'Copy to': 'انسخ إلى',
  'No SSD with free space above its headroom was found.': 'لم يُعثر على SSD به مساحة فارغة أكبر من الحد المحجوز.',
  'Recommended plan ({0})': 'الخطة المقترحة ({0})',
  'Copy {0} items ({1})': 'انسخ {0} عنصرًا ({1})',
  'Restore all': 'استعادة الكل',
  'Delete backups ({0})': 'احذف النسخ الاحتياطية ({0})',
  'Move VODKA core to {0}: ({1})': 'انقل نواة VODKA إلى {0}: ({1})',
  'The selection would leave a drive below its kept free space. Untick some items or choose another drive.':
    'الاختيار سيترك قرصًا أقل من المساحة المحجوزة. ألغِ تحديد بعض العناصر أو اختر قرصًا آخر.',
  '{0} {1} items; failed: {2}': '{0} {1} عنصرًا؛ فشل: {2}',
  '{0} {1} items.': '{0} {1} عنصرًا.',
  'Placed': 'تم وضع',
  'Restored': 'تمت استعادة',
  'Copying': 'جارٍ النسخ',
  'Restoring': 'جارٍ الاستعادة',
  'Deleting backups': 'جارٍ حذف النسخ الاحتياطية',
  'Copying the core': 'جارٍ نسخ النواة',
  'Copy game files to faster drives': 'نسخ ملفات اللعبة إلى أقراص أسرع',
  'Copies are verified (size, date and data) before VODKA uses them. The originals stay where they are.':
    'يتم التحقق من النسخ (الحجم والتاريخ والبيانات) قبل أن يستخدمها VODKA. تبقى الأصول في مكانها.',
  'Each copy is verified, then the original is renamed to .vodka-bak and replaced by a link. Keep the backups until you have tested the game.':
    'يتم التحقق من كل نسخة، ثم يُعاد تسمية الأصل إلى .vodka-bak ويوضع مكانه رابط. احتفظ بالنسخ الاحتياطية حتى تجرّب اللعبة.',
  'Copy': 'نسخ',
  'Restore': 'استعادة',
  'Fast copies are deleted and linked files moved back to their original place. Originals are never deleted.':
    'تُحذف النسخ السريعة وتعود الملفات المربوطة إلى مكانها الأصلي. لا تُحذف الأصول أبدًا.',
  'Delete backups': 'حذف النسخ الاحتياطية',
  'Deletes the .vodka-bak originals ({0}) of linked files. Do this only after the game ran well; Restore all then copies the files back from the fast drive.':
    'يحذف الأصول .vodka-bak ({0}) للملفات المربوطة. افعل ذلك فقط بعد أن تعمل اللعبة جيدًا؛ عندها تنسخ "استعادة الكل" الملفات من القرص السريع.',
  'Freed {0}.': 'تم تحرير {0}.',
  'Move the VODKA core': 'نقل نواة VODKA',
  'Copies {0} to {1}VODKA (without its data, cache and logs folders) and starts the game from there. The old folder is kept.':
    'ينسخ {0} إلى {1}VODKA (بدون مجلدات data وcache وlogs) ويشغّل اللعبة من هناك. يبقى المجلد القديم.',
  'The VODKA core now runs from {0}VODKA.': 'نواة VODKA تعمل الآن من {0}VODKA.',
  'DirectStorage cache cap set to {0} GB.': 'تم ضبط حد كاش DirectStorage على {0} غيغابايت.',
  'Folder for the DirectStorage cache (choose an SSD)': 'مجلد كاش DirectStorage (اختر SSD)',
  // Credits.
  'Credits': 'الشكر والمساهمون',
  'Original launcher & core': 'اللانشر والنواة الأصليان',
  'by': 'من تطوير',
  'based on': 'مبني على',
  'License: GPL-3.0-or-later.': 'الترخيص: GPL-3.0-or-later.',
  'VODKA source': 'سورس VODKA',
  'larp source': 'سورس larp',
  'Support VODKA': 'ادعم VODKA',
  'Modified by': 'تعديل',
  'Changes in this modified version ({0})': 'التغييرات في هذه النسخة المعدّلة ({0})',
  'Multi-Drive Storage Manager & HDD Optimization: verified fast copies on SSDs (LARP_FAST_DIRS), optional links, restore all, DirectStorage cache folder and a safe automatic cache cap.':
    'مدير التخزين متعدد الأقراص وتحسين الهارد: نسخ سريعة مُتحقق منها على الـ SSD (LARP_FAST_DIRS)، وروابط اختيارية، واستعادة الكل، ومجلد لكاش DirectStorage وحد آمن تلقائي للكاش.',
  'Graphics Presets (Very Low to Ultra) & Ray Tracing Controls.': 'إعدادات رسومات جاهزة (من منخفض جدًا إلى Ultra) والتحكم في تتبع الأشعة.',
  'Close': 'إغلاق',
  'Community fixes included (open pull requests to skuza-oss/vodka, GPL-3.0-or-later)': 'إصلاحات المجتمع المضمّنة (طلبات دمج مفتوحة على skuza-oss/vodka، رخصة GPL-3.0-or-later)',
  'VODKA by skuza · mod by': 'VODKA من skuza · تعديل',
  // Performance panel.
  'Performance': 'الأداء',
  'Auto': 'تلقائي',
  'Every switch here is runtime-only: changing it never rebuilds shaders. Changes apply the next time you start the game.':
    'كل الخيارات هنا وقت تشغيل فقط: تغييرها لا يعيد بناء الشيدرز أبدًا. التغييرات تُطبّق في التشغيل التالي للعبة.',
  'List translators at normal priority': 'مترجمات القوائم بأولوية عادية',
  'LARP_THIN_PRIORITY=normal. Fewer hitches on 6-core CPUs. On by default.': 'LARP_THIN_PRIORITY=normal. تقطيع أقل على معالجات 6 أنوية. مفعّل افتراضيًا.',
  'Fewer translators while streaming is busy': 'مترجمات أقل أثناء ضغط البث',
  'LARP_THIN_STREAM_YIELD=1. Fewer stalls while driving fast. On by default.': 'LARP_THIN_STREAM_YIELD=1. توقفات أقل أثناء القيادة السريعة. مفعّل افتراضيًا.',
  'Hard disk read cache': 'كاش قراءة الهارد',
  'LARP_DSTORAGE_ARCHIVES=1. Keeps plain and zlib reads of files on hard disks in the DirectStorage cache (on the drive chosen above), so they are read from the SSD next time. Counts toward the cache cap.':
    'LARP_DSTORAGE_ARCHIVES=1. يحفظ القراءات العادية وقراءات zlib لملفات الهارد في كاش DirectStorage (على القرص المختار بالأعلى)، فتُقرأ من الـ SSD المرة التالية. يُحسب ضمن حد الكاش.',
  'Retire command allocators': 'تدوير الـ command allocators',
  'LARP_ALLOCATOR_RESETS=600. May lower memory over long sessions, but can cost frame time and cause bright eye-adaptation flashes. Off by default.':
    'LARP_ALLOCATOR_RESETS=600. قد يقلل الذاكرة في الجلسات الطويلة، لكنه قد يكلّف زمن الفريم ويسبب ومضات تكيّف ضوء ساطعة. مقفول افتراضيًا.',
  'Memory log': 'سجل الذاكرة',
  'Dark interiors fix: no split lighting': 'إصلاح الأماكن المظلمة: بدون تقسيم الإضاءة',
  'LARP_LIGHTING_SPLIT=0. Stops indoor stripes, white wash and glitches in dark rooms that appeared with v0.7.4. On by default; may cost a little fps.': 'LARP_LIGHTING_SPLIT=0. يوقف الخطوط والإضاءة البيضاء والجليتشات في الأماكن المظلمة التي ظهرت مع v0.7.4. مفعّل افتراضيًا؛ قد يكلّف فريمات قليلة.',
  'Fine global illumination grid': 'شبكة إضاءة شاملة دقيقة',
  'Gives Low, Medium and High global illumination the grid of Ultra (skuza-oss/vodka#1123 by Jaerin): stops flickering indirect light indoors. Skipped automatically when the output is too large (native 4K). On by default.': 'يعطي الإضاءة الشاملة Low وMedium وHigh شبكة Ultra (skuza-oss/vodka#1123 من Jaerin): يوقف رعشة الإضاءة غير المباشرة في الأماكن المغلقة. يُتخطى تلقائيًا إذا كانت الدقة كبيرة جدًا (4K أصلي). مفعّل افتراضيًا.',
  'LARP_MEM_LOG=1. Writes a memory line every 10 s to launcher.log, to find what grows. Off by default.': 'LARP_MEM_LOG=1. يكتب سطر ذاكرة كل 10 ثوانٍ في launcher.log لمعرفة ما يكبر. مقفول افتراضيًا.',
  'Shader compile threads': 'خيوط تجميع الشيدرز',
  'Prepare shaders (--jobs) and in-game compiling. Auto picks from the CPU and free memory; on 12 GB RAM 4 to 6 is a good manual choice.':
    'لتجهيز الشيدرز (--jobs) والتجميع داخل اللعبة. التلقائي يختار حسب المعالج والذاكرة الفارغة؛ على 12 جيجا رام اختيار 4 إلى 6 مناسب.',
  'Discord Rich Presence': 'حالة ديسكورد (Rich Presence)',
  'Shows "Playing GTA VI" and the elapsed time in Discord while the game runs. Needs a Discord application ID (create one free at discord.com/developers and paste its ID). Nothing happens when Discord is closed.':
    'يعرض "Playing GTA VI" والوقت المنقضي في ديسكورد أثناء اللعب. يحتاج معرّف تطبيق ديسكورد (أنشئه مجانًا من discord.com/developers والصق المعرّف). لا يحدث شيء إذا كان ديسكورد مغلقًا.',
  'Discord application ID': 'معرّف تطبيق ديسكورد',  // Ray tracing level.
  'Ray tracing': 'تتبع الأشعة',
  'Game default': 'افتراضي اللعبة',
  'Off (safe minimum)': 'إيقاف (الحد الأدنى الآمن)',
  'Ultra': 'فائق',
  'The game lights its world with ray-traced global illumination: switching ray tracing off entirely breaks indoor lighting, so Off keeps the lowest safe ray tracing level.':
    'اللعبة تضيء عالمها بإضاءة شاملة بتتبع الأشعة: إيقاف تتبع الأشعة تمامًا يفسد الإضاءة الداخلية، لذلك "إيقاف" يُبقي أقل مستوى آمن لتتبع الأشعة.',
  'Ultra traces reflections at full resolution, a PC-only path: heavy on video memory.':
    'Ultra يتتبع الانعكاسات بدقة كاملة، وهو مسار خاص بالـ PC: يستهلك ذاكرة فيديو كثيرة.',
  'Ray tracing: {0}': 'تتبع الأشعة: {0}',
  'Applies at the next start. Untested title settings: if something looks wrong, choose Game default.':
    'يُطبّق عند التشغيل التالي. إعدادات لم تُختبر بالكامل: إن ظهر خلل اختر "افتراضي اللعبة".',
}

function fill(text: string, args: (string | number)[]): string {
  return text.replace(/\{(\d+)\}/g, (whole, index) => (Number(index) < args.length ? String(args[Number(index)]) : whole))
}

/** The mod's text in the player's language. */
export function m(source: string, ...args: (string | number)[]): string {
  const language = getLanguage()
  if (language === 'en') return fill(source, args)
  const catalog = t(source, ...args)
  if (catalog !== fill(source, args)) return catalog
  if (language === 'ar' && Object.hasOwn(AR, source)) return fill(AR[source], args)
  return fill(source, args)
}

/** [`m`] escaped for HTML. */
export function mx(source: string, ...args: (string | number)[]): string {
  return esc(m(source, ...args))
}
