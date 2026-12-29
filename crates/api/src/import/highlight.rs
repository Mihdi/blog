//! Splits code into tokens the front-end can colour with a handful of classes.

use content::doc::Token;
use std::sync::LazyLock;
use syntect::parsing::{ParseState, ScopeStack, SyntaxSet};

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// Scope prefixes and their class, most specific first.
const CLASSES: [(&str, &str); 19] = [
    ("comment", "c"),
    ("punctuation.definition.comment", "c"),
    ("constant.character.escape", "e"),
    ("string", "s"),
    ("punctuation.definition.string", "s"),
    ("constant.numeric", "n"),
    ("constant", "n"),
    ("entity.name.function", "f"),
    ("support.function", "f"),
    ("variable.function", "f"),
    ("entity.name.tag", "k"),
    ("entity.other.attribute-name", "t"),
    ("entity.name", "t"),
    ("support.type", "t"),
    ("support.class", "t"),
    ("keyword.operator", "o"),
    ("keyword", "k"),
    ("storage", "k"),
    ("punctuation", "o"),
];

pub fn tokenise(code: &str, lang: &str) -> Vec<Vec<Token>> {
    let set = &*SYNTAXES;
    let syntax = set.find_syntax_by_token(lang);
    let mut state = syntax.map(ParseState::new);
    let mut stack = ScopeStack::new();
    let mut lines = Vec::new();
    for line in code.trim_end_matches('\n').split('\n') {
        let mut tokens: Vec<Token> = Vec::new();
        let line_nl = format!("{line}\n");
        let ops = state
            .as_mut()
            .and_then(|s| s.parse_line(&line_nl, set).ok());
        let mut from = 0;
        for (at, op) in ops.unwrap_or_default() {
            push(&mut tokens, class(&stack), &line_nl[from..at]);
            from = at;
            // A scope that cannot be applied only costs some colour.
            let _ = stack.apply(&op);
        }
        push(&mut tokens, class(&stack), &line_nl[from..]);
        lines.push(tokens);
    }
    lines
}

fn push(tokens: &mut Vec<Token>, k: &str, v: &str) {
    let v = v.trim_end_matches('\n');
    if v.is_empty() {
        return;
    }
    match tokens.last_mut() {
        Some(last) if last.k == k => last.v.push_str(v),
        _ => tokens.push(Token {
            k: k.to_owned(),
            v: v.to_owned(),
        }),
    }
}

fn class(stack: &ScopeStack) -> &'static str {
    for scope in stack.as_slice().iter().rev() {
        let name = scope.build_string();
        for (prefix, class) in CLASSES {
            if name.starts_with(prefix) {
                return class;
            }
        }
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_every_character() {
        let code = "fn main() {\n    let x = \"é\"; // ok\n}\n";
        let back: Vec<String> = tokenise(code, "rust")
            .iter()
            .map(|l| l.iter().map(|t| t.v.as_str()).collect())
            .collect();
        assert_eq!(back.join("\n") + "\n", code);
        assert!(tokenise(code, "rust")[0].iter().any(|t| t.k == "k"));
        assert_eq!(tokenise("a\nb", "no-such-language").len(), 2);
    }
}
