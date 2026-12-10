/// Port of the `slugify` npm package with its default options: transliterate, keep the case,
/// drop unsupported characters, and join words with dashes.
pub fn slugify(name: &str) -> String {
    let transliterated: String = name
        .chars()
        .map(|character| match character {
            '$' => "dollar".to_owned(),
            '%' => "percent".to_owned(),
            '&' => "and".to_owned(),
            '<' => "less".to_owned(),
            '>' => "greater".to_owned(),
            '|' => "or".to_owned(),
            '¢' => "cent".to_owned(),
            '£' => "pound".to_owned(),
            '¤' => "currency".to_owned(),
            '¥' => "yen".to_owned(),
            '©' => "(c)".to_owned(),
            '®' => "(r)".to_owned(),
            '€' => "euro".to_owned(),
            '₹' => "indian rupee".to_owned(),
            character if character.is_ascii() => character.to_string(),
            character => deunicode::deunicode_char(character)
                .unwrap_or("")
                .to_owned(),
        })
        .collect();

    let kept: String = transliterated
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric()
                || character.is_whitespace()
                || "$*_+~.()'\"!-:@".contains(*character)
        })
        .collect();

    kept.split_whitespace().collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn it_keeps_the_case_and_joins_words() {
        assert_eq!(slugify("My Birthday Party"), "My-Birthday-Party");
    }

    #[test]
    fn it_transliterates_accents_and_symbols() {
        assert_eq!(slugify("  Fête & Café  "), "Fete-and-Cafe");
    }

    #[test]
    fn it_drops_unsupported_characters() {
        assert_eq!(slugify("a/b?c#d"), "abcd");
    }
}
