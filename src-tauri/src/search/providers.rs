//! Дополнительные провайдеры палитры: калькулятор, конвертер единиц,
//! эмодзи и веб-действия.

/// Безопасный рекурсивный вычислитель выражений: + - * / ^ % ( ), унарный минус,
/// функции sqrt, sin, cos, tan, abs, log, ln, константы pi, e.
pub fn calc(query: &str) -> Option<String> {
    let src = query.trim().replace(',', ".").replace(' ', "");
    if src.len() < 3 || src.len() > 80 {
        return None;
    }
    let has_digit = src.chars().any(|c| c.is_ascii_digit());
    let has_op = src.chars().any(|c| "+-*/^%()".contains(c))
        || src.chars().any(|c| c.is_ascii_alphabetic());
    if !has_digit || !has_op {
        return None;
    }
    // Только допустимые символы.
    if !src.chars().all(|c| c.is_ascii_digit() || ".+-*/^%()".contains(c) || c.is_ascii_alphabetic()) {
        return None;
    }
    let mut p = Parser::new(src.to_lowercase());
    let v = p.parse_expr()?;
    if !p.at_end() || !v.is_finite() {
        return None;
    }
    // Отбрасываем вырожденные случаи вроде "-5" (просто число с минусом).
    let digits_only = src.trim_start_matches('-').chars().all(|c| c.is_ascii_digit() || c == '.');
    if digits_only {
        return None;
    }
    let s = if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let t = format!("{:.6}", v);
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    Some(s)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn new(s: String) -> Self {
        Self { chars: s.chars().collect(), pos: 0 }
    }
    fn at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn parse_expr(&mut self) -> Option<f64> {
        let mut v = self.parse_term()?;
        loop {
            if self.eat('+') {
                v += self.parse_term()?;
            } else if self.eat('-') {
                v -= self.parse_term()?;
            } else {
                break;
            }
        }
        Some(v)
    }
    fn parse_term(&mut self) -> Option<f64> {
        let mut v = self.parse_power()?;
        loop {
            if self.peek() == Some('*') && self.chars.get(self.pos + 1) != Some(&'*') {
                self.pos += 1;
                v *= self.parse_power()?;
            } else if self.eat('/') {
                let d = self.parse_power()?;
                if d == 0.0 {
                    return None;
                }
                v /= d;
            } else if self.eat('%') {
                let d = self.parse_power()?;
                if d == 0.0 {
                    return None;
                }
                v %= d;
            } else {
                break;
            }
        }
        Some(v)
    }
    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if self.eat('^') {
            let exp = self.parse_power()?;
            return Some(base.powf(exp));
        }
        Some(base)
    }
    fn parse_unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.parse_unary()?);
        }
        if self.eat('+') {
            return self.parse_unary();
        }
        self.parse_primary()
    }
    fn parse_primary(&mut self) -> Option<f64> {
        if self.eat('(') {
            let v = self.parse_expr()?;
            if !self.eat(')') {
                return None;
            }
            return Some(v);
        }
        let c = self.peek()?;
        if c.is_ascii_digit() || c == '.' {
            let start = self.pos;
            while let Some(ch) = self.peek() {
                if ch.is_ascii_digit() || ch == '.' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let s: String = self.chars[start..self.pos].iter().collect();
            return s.parse::<f64>().ok();
        }
        if c.is_ascii_alphabetic() {
            let start = self.pos;
            while let Some(ch) = self.peek() {
                if ch.is_ascii_alphabetic() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let name: String = self.chars[start..self.pos].iter().collect();
            match name.as_str() {
                "pi" => return Some(std::f64::consts::PI),
                "e" => return Some(std::f64::consts::E),
                "sqrt" => {
                    let v = self.parse_primary()?;
                    return if v >= 0.0 { Some(v.sqrt()) } else { None };
                }
                "sin" => return Some(self.parse_primary()?.sin()),
                "cos" => return Some(self.parse_primary()?.cos()),
                "tan" => return Some(self.parse_primary()?.tan()),
                "abs" => return Some(self.parse_primary()?.abs()),
                "log" => {
                    let v = self.parse_primary()?;
                    return if v > 0.0 { Some(v.log10()) } else { None };
                }
                "ln" => {
                    let v = self.parse_primary()?;
                    return if v > 0.0 { Some(v.ln()) } else { None };
                }
                _ => return None,
            }
        }
        None
    }
}

/// Конвертер единиц: "10 км в мили", "5 kg to lb", "100 c в f".
pub fn convert_units(query: &str) -> Option<String> {
    let q = query.trim().to_lowercase().replace(',', ".");
    let parts: Vec<&str> = q.split_whitespace().collect();
    if parts.len() < 4 {
        return None;
    }
    let value: f64 = parts[0].parse().ok()?;
    let from = parts[1];
    // Ищем разделитель "в"/"in"/"to"/"->"/"→".
    let mut idx = 2;
    while idx < parts.len() && !matches!(parts[idx], "в" | "in" | "to" | "->" | "→") {
        idx += 1;
    }
    if idx + 1 >= parts.len() {
        return None;
    }
    let to = parts[idx + 1];

    // Температура — отдельно.
    let temp = |u: &str| -> Option<char> {
        match u {
            "c" | "ц" | "с" | "celsius" | "цельсий" | "цельсия" => Some('c'),
            "f" | "ф" | "fahrenheit" | "фаренгейт" | "фаренгейта" => Some('f'),
            "k" | "к" | "kelvin" | "кельвин" => Some('k'),
            _ => None,
        }
    };
    if let (Some(fc), Some(tc)) = (temp(from), temp(to)) {
        let c = match fc {
            'c' => value,
            'f' => (value - 32.0) * 5.0 / 9.0,
            _ => value - 273.15,
        };
        let out = match tc {
            'c' => c,
            'f' => c * 9.0 / 5.0 + 32.0,
            _ => c + 273.15,
        };
        return Some(format!("{} {}", fmt_num(out), to));
    }

    let (fam, factor) = unit_factor(from)?;
    let (fam2, factor2) = unit_factor(to)?;
    if fam != fam2 {
        return None;
    }
    let out = value * factor / factor2;
    Some(format!("{} {}", fmt_num(out), to))
}

fn fmt_num(v: f64) -> String {
    let s = format!("{:.4}", v);
    let t = s.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-" {
        "0".into()
    } else {
        t.replace('-', "-")
    }
}

fn unit_factor(unit: &str) -> Option<(&'static str, f64)> {
    let (fam, f) = match unit {
        // Длина (в метрах).
        "мм" | "mm" => ("len", 0.001),
        "см" | "cm" => ("len", 0.01),
        "дм" | "dm" => ("len", 0.1),
        "м" | "m" | "метр" | "метра" | "метров" => ("len", 1.0),
        "км" | "km" => ("len", 1000.0),
        "дюйм" | "дюйма" | "дюймов" | "inch" | "in" => ("len", 0.0254),
        "фут" | "фута" | "футов" | "ft" | "foot" => ("len", 0.3048),
        "ярд" | "ярда" | "ярдов" | "yd" | "yard" => ("len", 0.9144),
        "миля" | "мили" | "миль" | "mile" | "mi" => ("len", 1609.344),
        // Масса (в кг).
        "мг" | "mg" => ("weight", 1e-6),
        "г" | "g" | "грамм" | "грамма" | "граммов" => ("weight", 0.001),
        "кг" | "kg" | "килограмм" | "килограмма" | "килограммов" => ("weight", 1.0),
        "т" | "тонна" | "тонны" | "тонн" => ("weight", 1000.0),
        "фунт" | "фунта" | "фунтов" | "lb" | "lbs" | "pound" => ("weight", 0.45359237),
        "унция" | "унции" | "унций" | "oz" => ("weight", 0.028349523),
        // Данные (в байтах).
        "б" | "байт" | "байта" | "байтов" | "b" | "byte" => ("data", 1.0),
        "кб" | "kb" | "килобайт" | "килобайта" => ("data", 1024.0),
        "мб" | "mb" | "мегабайт" | "мегабайта" => ("data", 1024.0 * 1024.0),
        "гб" | "gb" | "гигабайт" | "гигабайта" => ("data", 1024.0 * 1024.0 * 1024.0),
        "тб" | "tb" | "терабайт" => ("data", 1024.0 * 1024.0 * 1024.0 * 1024.0),
        // Время (в секундах).
        "с" | "сек" | "секунда" | "секунды" | "секунд" | "s" | "sec" => ("time", 1.0),
        "мин" | "минута" | "минуты" | "минут" | "min" => ("time", 60.0),
        "ч" | "час" | "часа" | "часов" | "h" | "hour" => ("time", 3600.0),
        "день" | "дня" | "дней" | "сутки" | "d" | "day" => ("time", 86400.0),
        _ => return None,
    };
    Some((fam, f))
}

/// Эмодзи: (символ, название, ключевые слова).
const EMOJI: &[(&str, &str, &str)] = &[
    ("😀", "Улыбка", "смех радость улыбка весело"),
    ("😂", "Слёзы от смеха", "смех слёзы шутка"),
    ("😍", "Влюблённые глаза", "любовь сердечки"),
    ("🙂", "Лёгкая улыбка", "улыбка ок хорошо"),
    ("😎", "В очках", "крутой очки"),
    ("🤔", "Задумчивость", "думаю размышление"),
    ("😢", "Плачет", "грусть печаль"),
    ("😡", "Злость", "гнев злость"),
    ("👍", "Палец вверх", "лайк отлично хорошо да"),
    ("👎", "Палец вниз", "дизлайк плохо нет"),
    ("👏", "Аплодисменты", "хлопать браво"),
    ("🙏", "Спасибо", "пожалуйста спасибо просьба"),
    ("👌", "Окей", "ок отлично"),
    ("💪", "Сила", "мышцы сила"),
    ("❤️", "Сердце", "любовь сердце"),
    ("🔥", "Огонь", "огонь жара горячо"),
    ("⭐", "Звезда", "звезда любимое"),
    ("✅", "Галочка", "готово выполнено да"),
    ("❌", "Крестик", "нет ошибка отмена"),
    ("⚠️", "Внимание", "внимание предупреждение"),
    ("💡", "Лампочка", "идея свет"),
    ("📌", "Кнопка", "закрепить пин"),
    ("📁", "Папка", "папка файлы"),
    ("📄", "Документ", "файл документ"),
    ("📝", "Заметка", "заметка запись"),
    ("📅", "Календарь", "календарь дата"),
    ("⏰", "Будильник", "будильник время"),
    ("🔍", "Поиск", "поиск лупа"),
    ("⚙️", "Настройки", "настройки шестерёнка"),
    ("🔒", "Замок", "замок безопасность"),
    ("🔑", "Ключ", "ключ доступ"),
    ("💻", "Компьютер", "компьютер ноутбук"),
    ("📱", "Телефон", "телефон мобильный"),
    ("✉️", "Письмо", "почта письмо email"),
    ("📞", "Телефонная трубка", "звонок телефон"),
    ("🚀", "Ракета", "запуск быстро ракета"),
    ("🎉", "Праздник", "праздник поздравляю"),
    ("🎁", "Подарок", "подарок"),
    ("☕", "Кофе", "кофе чай перерыв"),
    ("🍕", "Пицца", "пицца еда"),
    ("🍎", "Яблоко", "яблоко фрукт"),
    ("🌧️", "Дождь", "дождь погода"),
    ("☀️", "Солнце", "солнце погода ясно"),
    ("🌙", "Луна", "луна ночь"),
    ("⏳", "Песочные часы", "время ожидание"),
    ("💰", "Деньги", "деньги финансы"),
    ("📊", "График", "график аналитика"),
    ("🎵", "Музыка", "музыка нота"),
    ("🎬", "Кино", "кино фильм"),
    ("🏠", "Дом", "дом"),
    ("🚗", "Машина", "машина авто"),
    ("✈️", "Самолёт", "самолёт полёт"),
    ("🧠", "Мозг", "мозг идея"),
    ("👀", "Глаза", "смотреть глаза"),
    ("🤝", "Рукопожатие", "договор соглашение"),
];

pub fn emoji_hits(query: &str) -> Vec<(String, String)> {
    let q = query.trim().to_lowercase();
    if q.chars().count() < 2 {
        return vec![];
    }
    let mut out = Vec::new();
    for (sym, title, kw) in EMOJI {
        if title.to_lowercase().contains(&q) || kw.split_whitespace().any(|w| w.starts_with(&q)) {
            out.push((sym.to_string(), title.to_string()));
            if out.len() >= 6 {
                break;
            }
        }
    }
    out
}

/// Веб-действия для любого запроса: поиск в Яндексе/Google и перевод.
pub fn web_actions(query: &str) -> Vec<(String, String, String)> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let enc = urlencode(q);
    vec![
        (
            format!("Найти в Яндексе: {q}"),
            format!("url:https://yandex.ru/search/?text={enc}"),
            "Веб-поиск".into(),
        ),
        (
            format!("Найти в Google: {q}"),
            format!("url:https://www.google.com/search?q={enc}"),
            "Веб-поиск".into(),
        ),
        (
            format!("Перевести: {q}"),
            format!("url:https://translate.yandex.ru/?text={enc}"),
            "Перевод".into(),
        ),
    ]
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else if c == ' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_basic() {
        assert_eq!(calc("2+2*2").as_deref(), Some("6"));
        assert_eq!(calc("sqrt(16)+1").as_deref(), Some("5"));
        assert_eq!(calc("10/4").as_deref(), Some("2.5"));
        assert!(calc("привет").is_none());
        assert!(calc("42").is_none());
    }

    #[test]
    fn units_basic() {
        assert_eq!(convert_units("10 км в мили").as_deref(), Some("6.2137 мили"));
        assert_eq!(convert_units("100 c в f").as_deref(), Some("212 f"));
        assert_eq!(convert_units("1 гб в мб").as_deref(), Some("1024 мб"));
    }

    #[test]
    fn emoji_search() {
        assert!(!emoji_hits("серд").is_empty());
    }
}
