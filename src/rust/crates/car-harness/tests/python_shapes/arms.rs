use super::*;

// A guard may itself end in a literal. Only inspect the pattern, skipping
// nested expressions and the body (whose final comma is optional for blocks).
pub(super) fn mark_arms(lines: &mut [Counts], mut arms: &[Token<'_>]) {
    let mut pattern = true;
    let mut body = false;
    while let Some((token, rest)) = arms.split_first() {
        if open(token.text) {
            arms = &arms[group_end(arms)..];
            if body && token.text == "{" {
                pattern = true;
                body = false;
            }
            continue;
        }
        match token.text {
            "if" if pattern => pattern = false,
            "=>" => {
                pattern = false;
                body = true;
            }
            "," if body => {
                pattern = true;
                body = false;
            }
            _ if pattern
                && token.string.is_some()
                && rest
                    .first()
                    .is_some_and(|next| matches!(next.text, "|" | "if" | "=>")) =>
            {
                mark(lines, arms, 12);
            }
            _ => {}
        }
        arms = rest;
    }
}
