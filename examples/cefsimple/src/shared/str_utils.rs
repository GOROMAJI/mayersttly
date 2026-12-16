//! Comparisons for native display callbacks. Scheme prefixes include the colon.
pub(crate) fn has_scheme(url: &str, scheme: &str) -> bool {
    url.get(..scheme.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(scheme))
}

pub(crate) fn address_changed(stored: &str, incoming: &str) -> bool {
    stored != incoming
}

pub(crate) fn update_title(stored: &mut String, title: &String) -> bool {
    if stored == title {
        return false;
    }
    stored.clone_from(title);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_is_an_ascii_prefix_with_a_colon() {
        for url in ["mayersttly:newtab", "MAYERSTTLY:newtab", "MayErSttLy:"] {
            assert!(has_scheme(url, "mayersttly:"));
        }
        for url in [
            "https://mayersttly:",
            "",
            "mayer",
            "mayersttlyX:",
            "0123456789я",
        ] {
            assert!(!has_scheme(url, "mayersttly:"));
        }
    }

    #[test]
    fn address_compares_the_original_input() {
        let url = "https://example.org/a";
        assert!(!address_changed(url, url));
        assert!(address_changed(url, "HTTPS://example.org/a"));
        assert!(address_changed(url, "https://example.org/A"));
        assert!(address_changed(url, "https://example.org/a#new"));
    }

    #[test]
    fn matching_titles_are_skipped() {
        let mut stored = String::from("Новости");
        assert!(!update_title(&mut stored, &String::from("Новости")));
        assert!(update_title(&mut stored, &String::from("Почта")));
        assert_eq!(stored, "Почта");
        assert!(update_title(&mut stored, &String::new()));
        assert!(!update_title(&mut stored, &String::new()));
    }

    #[test]
    fn collector_title_sequences() {
        for (group, expected) in [(1, 100), (10, 10), (100, 1)] {
            let mut stored = String::new();
            let updates = (0..100)
                .filter(|i| update_title(&mut stored, &format!("title-{}", i / group)))
                .count();
            assert_eq!(updates, expected);
        }
    }
}
