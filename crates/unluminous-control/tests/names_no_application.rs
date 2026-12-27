//! Nothing in this crate knows which application it is working for: every name comes from a `Program`.

use std::path::Path;

/// The lines of a source file that are code, up to its tests, which may name what they like.
fn code(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let lines = text.lines().enumerate().map(|(number, line)| (number + 1, line.trim_start()));
    lines
        .take_while(|(_, line)| !line.starts_with("#[cfg(test)]"))
        .filter(|(_, line)| !line.starts_with("//"))
}

#[test]
fn no_line_of_code_names_unluminous() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut named = Vec::new();
    let mut read = 0;
    for folder in [source.clone(), source.join("mcp")] {
        for entry in std::fs::read_dir(folder).expect("the source").flatten() {
            let path = entry.path();
            // The program the tests are about writes in a folder named after this crate.
            if path.extension().is_none_or(|extension| extension != "rs")
                || path.ends_with("sample.rs")
            {
                continue;
            }
            read += 1;
            let text = std::fs::read_to_string(&path).expect("a source file");
            for (number, line) in code(&text) {
                if line.to_lowercase().contains("unluminous") {
                    named.push(format!("{}:{number}: {line}", path.display()));
                }
            }
        }
    }
    assert!(read > 20, "only {read} files were read");
    assert!(named.is_empty(), "take the name from the `Program`:\n{}", named.join("\n"));
}
