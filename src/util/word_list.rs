//! Names joined as a sentence lists them: "a", "a and b", "a, b and c".

pub fn word_list(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_two_names_are_joined_with_and() {
        assert_eq!(word_list(&[]), "");
        assert_eq!(word_list(&["a"]), "a");
        assert_eq!(word_list(&["a", "b"]), "a and b");
        assert_eq!(word_list(&["a", "b", "c"]), "a, b and c");
    }
}
