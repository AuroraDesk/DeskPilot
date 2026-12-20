/// Транслитерация кириллица → латиница для поиска.
pub fn cyrillic_to_latin(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let lc = c.to_lowercase().next().unwrap_or(c);
        match lc {
            'а' => out.push_str("a"),
            'б' => out.push_str("b"),
            'в' => out.push_str("v"),
            'г' => out.push_str("g"),
            'д' => out.push_str("d"),
            'е' | 'ё' => out.push_str("e"),
            'ж' => out.push_str("zh"),
            'з' => out.push_str("z"),
            'и' => out.push_str("i"),
            'й' => out.push_str("y"),
            'к' => out.push_str("k"),
            'л' => out.push_str("l"),
            'м' => out.push_str("m"),
            'н' => out.push_str("n"),
            'о' => out.push_str("o"),
            'п' => out.push_str("p"),
            'р' => out.push_str("r"),
            'с' => out.push_str("s"),
            'т' => out.push_str("t"),
            'у' => out.push_str("u"),
            'ф' => out.push_str("f"),
            'х' => out.push_str("kh"),
            'ц' => out.push_str("ts"),
            'ч' => out.push_str("ch"),
            'ш' => out.push_str("sh"),
            'щ' => out.push_str("shch"),
            'ъ' => {}
            'ы' => out.push_str("y"),
            'ь' => {}
            'э' => out.push_str("e"),
            'ю' => out.push_str("yu"),
            'я' => out.push_str("ya"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyrillic_to_latin_basic() {
        assert_eq!(cyrillic_to_latin("Привет"), "privet");
    }

    #[test]
    fn latin_passes_through() {
        assert_eq!(cyrillic_to_latin("Hello"), "hello");
    }
}