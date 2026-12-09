// Optional "smart" helpers. Everything here runs on this computer; the guide is searched by the
// Rust core. Teams are chosen from a small list or typed in by the user, with every spelling worth matching.
export type Team = { id: string; name: string; aliases: string[] };

const T = (id: string, name: string, ...aliases: string[]): Team => ({ id, name, aliases: [name, ...aliases] });

export const TEAMS: Team[] = [
  // Egypt
  T('eg-ahly', 'Al Ahly', 'الأهلي', 'الاهلي', 'Ahly', 'النادي الأهلي'),
  T('eg-zamalek', 'Zamalek', 'الزمالك', 'نادي الزمالك'),
  T('eg-pyramids', 'Pyramids', 'بيراميدز'),
  T('eg-masry', 'Al Masry', 'المصري', 'المصري البورسعيدي'),
  T('eg-ismaily', 'Ismaily', 'الإسماعيلي', 'الاسماعيلي'),
  T('eg-future', 'Future FC', 'فيوتشر', 'مودرن فيوتشر'),
  T('eg-ittihad', 'Al Ittihad Alexandria', 'الاتحاد السكندري', 'اتحاد الإسكندرية'),
  // Saudi
  T('sa-hilal', 'Al Hilal', 'الهلال', 'Hilal'),
  T('sa-nassr', 'Al Nassr', 'النصر', 'Nassr'),
  T('sa-ittihad', 'Al Ittihad', 'الاتحاد', 'Ittihad Jeddah'),
  T('sa-ahli', 'Al Ahli Saudi', 'الأهلي السعودي', 'Al-Ahli Jeddah'),
  // England
  T('en-arsenal', 'Arsenal', 'أرسنال', 'ارسنال'),
  T('en-chelsea', 'Chelsea', 'تشيلسي'),
  T('en-liverpool', 'Liverpool', 'ليفربول'),
  T('en-mancity', 'Manchester City', 'Man City', 'مانشستر سيتي'),
  T('en-manutd', 'Manchester United', 'Man United', 'Man Utd', 'مانشستر يونايتد'),
  T('en-spurs', 'Tottenham', 'Spurs', 'توتنهام'),
  // Spain
  T('es-real', 'Real Madrid', 'ريال مدريد', 'ريال'),
  T('es-barca', 'Barcelona', 'برشلونة', 'Barca', 'برشلونه'),
  T('es-atletico', 'Atletico Madrid', 'أتلتيكو مدريد', 'اتلتيكو'),
  // Italy / Germany / France
  T('it-juve', 'Juventus', 'يوفنتوس', 'Juve'),
  T('it-milan', 'AC Milan', 'ميلان', 'Milan'),
  T('it-inter', 'Inter', 'إنتر ميلان', 'انتر ميلان', 'Internazionale'),
  T('de-bayern', 'Bayern Munich', 'بايرن ميونخ', 'بايرن', 'Bayern'),
  T('fr-psg', 'Paris Saint-Germain', 'باريس سان جيرمان', 'PSG', 'باريس'),
  // National teams
  T('n-egypt', 'Egypt', 'منتخب مصر', 'مصر', 'Pharaohs'),
  T('n-saudi', 'Saudi Arabia', 'المنتخب السعودي', 'السعودية'),
  T('n-morocco', 'Morocco', 'المغرب', 'منتخب المغرب'),
  T('n-algeria', 'Algeria', 'الجزائر', 'منتخب الجزائر'),
  T('n-brazil', 'Brazil', 'البرازيل'),
  T('n-argentina', 'Argentina', 'الأرجنتين', 'الارجنتين'),
  T('n-france', 'France', 'فرنسا'),
];

export const teamById = (id: string, custom: Team[]): Team | undefined => TEAMS.find((t) => t.id === id) ?? custom.find((t) => t.id === id);
