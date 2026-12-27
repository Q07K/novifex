//! The skills that come with the app. Each one is a folder in `engine/skills` with a `SKILL.md`.

/// Name of the folder and text of its `SKILL.md`.
pub const SKILLS: [(&str, &str); 5] = [
    ("make-page", include_str!("../skills/make-page/SKILL.md")),
    (
        "make-variants",
        include_str!("../skills/make-variants/SKILL.md"),
    ),
    (
        "improve-page",
        include_str!("../skills/improve-page/SKILL.md"),
    ),
    (
        "design-system",
        include_str!("../skills/design-system/SKILL.md"),
    ),
    (
        "picture-to-code",
        include_str!("../skills/picture-to-code/SKILL.md"),
    ),
];

#[cfg(test)]
mod tests {
    use super::SKILLS;
    use novifex_rules::context::weigh;

    #[test]
    fn small_enough_and_named_like_their_folder() {
        for (folder, text) in SKILLS {
            let front = text
                .strip_prefix("---\n")
                .and_then(|t| t.split_once("\n---\n"));
            let (front, body) = front.unwrap_or_else(|| panic!("{folder} has no front matter"));
            let value = |key: &str| {
                front
                    .lines()
                    .find_map(|l| l.strip_prefix(key))
                    .unwrap_or("")
            };
            assert_eq!(value("name: "), folder);
            assert!(
                (40..220).contains(&value("description: ").len()),
                "{folder}"
            );
            assert!(weigh(body) < 1200, "{folder} has {} tokens", weigh(body));
            assert!(
                body.contains("## ") && body.contains("- [ ] "),
                "{folder} ends with a list to check"
            );
        }
    }

    /// A chat may not have the tools for design, because the skill was only used later in it.
    #[test]
    fn they_do_not_count_on_tools_that_may_be_missing() {
        for (folder, text) in SKILLS {
            let uses = ["`artifact`", "`check_design`"];
            let uses = uses.iter().any(|name| text.contains(name));
            assert_eq!(uses, text.contains("\nneeds: design\n"), "{folder}");
            for sentence in text.split(['.', '\n']) {
                let names = ["`artifact`", "`check_design`", "The checks", "the checks"];
                if names.iter().any(|n| sentence.contains(n)) {
                    assert!(
                        sentence.to_lowercase().contains("if ") || sentence.contains("Repair what"),
                        "{folder}: {sentence}"
                    );
                }
            }
        }
    }
}
