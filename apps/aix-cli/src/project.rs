use std::path::Path;

use ignore::WalkBuilder;

const MAX_FILE_CHARS: usize = 8000;
const MAX_TREE_ENTRIES: usize = 200;

pub fn system_prompt(root: &Path) -> String {
    let mut prompt = String::new();
    prompt.push_str(
        "You are aix, a minimal coding agent. Use tools to inspect and modify the workspace. \
         Read before editing, and verify changes with tests when possible.\n",
    );
    prompt.push_str(&format!("Project root: {}\n", root.display()));

    if let Ok(text) = std::fs::read_to_string(root.join("AGENTS.md")) {
        prompt.push_str("\nProject instructions (AGENTS.md):\n");
        prompt.push_str(&truncate(&text, MAX_FILE_CHARS));
        prompt.push('\n');
    } else if let Ok(text) = std::fs::read_to_string(root.join("README.md")) {
        prompt.push_str("\nProject README (README.md):\n");
        prompt.push_str(&truncate(&text, MAX_FILE_CHARS / 2));
        prompt.push('\n');
    }

    prompt.push_str("\nProject files:\n");
    let mut count = 0;
    for entry in WalkBuilder::new(root)
        .max_depth(Some(3))
        .standard_filters(true)
        .build()
        .flatten()
    {
        let path = entry.path();
        if path == root {
            continue;
        }
        let relative = path.strip_prefix(root).unwrap_or(path);
        let name = relative.to_string_lossy().replace('\\', "/");
        if name == "target"
            || name.starts_with("target/")
            || name == "node_modules"
            || name.starts_with("node_modules/")
        {
            continue;
        }
        if count >= MAX_TREE_ENTRIES {
            prompt.push_str("...\n");
            break;
        }
        if entry
            .file_type()
            .map(|file_type| file_type.is_dir())
            .unwrap_or(false)
        {
            prompt.push_str(&format!("{name}/\n"));
        } else {
            prompt.push_str(&format!("{name}\n"));
        }
        count += 1;
    }

    prompt
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_instructions_and_project_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("AGENTS.md"), "run the tests").unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}").unwrap();

        let prompt = system_prompt(dir.path());

        assert!(prompt.contains("run the tests"));
        assert!(prompt.contains("src/main.rs"));
    }
}
