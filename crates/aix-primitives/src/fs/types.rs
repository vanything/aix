use aix_core::primitive::PrimitiveError;

const TYPES: &[(&str, &[&str])] = &[
    ("rust", &["*.rs"]),
    ("python", &["*.py", "*.pyi"]),
    ("javascript", &["*.js", "*.jsx", "*.mjs", "*.cjs"]),
    ("typescript", &["*.ts", "*.tsx", "*.mts", "*.cts"]),
    ("go", &["*.go"]),
    ("java", &["*.java"]),
    ("kotlin", &["*.kt", "*.kts"]),
    ("scala", &["*.scala", "*.sc"]),
    ("c", &["*.c", "*.h"]),
    (
        "cpp",
        &["*.cc", "*.cpp", "*.cxx", "*.hh", "*.hpp", "*.hxx", "*.h"],
    ),
    ("csharp", &["*.cs"]),
    ("ruby", &["*.rb", "*.rake", "Gemfile"]),
    ("php", &["*.php"]),
    ("swift", &["*.swift"]),
    ("lua", &["*.lua"]),
    ("shell", &["*.sh", "*.bash", "*.zsh", "*.fish"]),
    ("html", &["*.html", "*.htm"]),
    ("css", &["*.css", "*.scss", "*.sass", "*.less"]),
    ("json", &["*.json", "*.jsonc"]),
    ("yaml", &["*.yml", "*.yaml"]),
    ("toml", &["*.toml"]),
    ("markdown", &["*.md", "*.markdown"]),
    ("sql", &["*.sql"]),
    ("xml", &["*.xml"]),
    ("proto", &["*.proto"]),
    ("terraform", &["*.tf", "*.tfvars"]),
    ("docker", &["Dockerfile", "Dockerfile.*", "*.dockerfile"]),
];

pub fn globs_for(types: &[String]) -> Result<Vec<String>, PrimitiveError> {
    let mut patterns = Vec::new();
    for name in types {
        let Some((_, globs)) = TYPES
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
        else {
            let known = TYPES
                .iter()
                .map(|(known, _)| *known)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(PrimitiveError::Failed(format!(
                "unknown file type `{name}`; known types: {known}"
            )));
        };
        patterns.extend(globs.iter().map(|glob| (*glob).to_string()));
    }
    Ok(patterns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_known_types() {
        let globs = globs_for(&["rust".to_string(), "TypeScript".to_string()]).unwrap();
        assert_eq!(globs, ["*.rs", "*.ts", "*.tsx", "*.mts", "*.cts"]);
    }

    #[test]
    fn rejects_unknown_types_with_a_hint() {
        let result = globs_for(&["brrainfuck".to_string()]);
        assert!(matches!(result, Err(PrimitiveError::Failed(_))));
        if let Err(PrimitiveError::Failed(message)) = result {
            assert!(message.contains("known types:"));
        }
    }

    #[test]
    fn empty_types_expand_to_nothing() {
        assert!(globs_for(&[]).unwrap().is_empty());
    }
}
