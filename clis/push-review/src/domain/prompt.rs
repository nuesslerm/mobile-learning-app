//! What the model is asked. A change to the text is benchmarked first (`docs/audits/2026-09-02-token-diet-decision-log.md`).

/// The names a finding's rule may have, as `prompt.md` lists them.
pub const RULES: [&str; 8] = ["layers", "one-job", "comments", "tests", "logging", "waits", "secrets", "bug"];

pub fn for_part(part: &str) -> String {
    format!("{}{part}", include_str!("prompt.md"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_rules_a_finding_may_name_when_the_prompt_is_built_then_it_explains_each_and_ends_with_the_push() {
        let prompt = for_part("## a.rs\n1 +x\n");
        for rule in RULES {
            assert!(prompt.contains(&format!("\n- {rule}: ")), "{rule}");
        }
        assert!(prompt.ends_with("The push:\n## a.rs\n1 +x\n"));
    }
}
