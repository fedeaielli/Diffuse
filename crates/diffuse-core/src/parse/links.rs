use std::path::{Component, Path, PathBuf};

/// Wiki-link targets in a Markdown document. Fenced code is data, not a link.
pub fn wiki_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut fenced = false;
    while index < bytes.len() {
        if bytes[index] == b'`'
            && index + 2 < bytes.len()
            && bytes[index + 1] == b'`'
            && bytes[index + 2] == b'`'
        {
            fenced = !fenced;
            index += 3;
            continue;
        }
        if !fenced && bytes[index] == b'[' && index + 1 < bytes.len() && bytes[index + 1] == b'[' {
            let start = index + 2;
            if let Some(end) = text.get(start..).and_then(|rest| rest.find("]]")) {
                let target = text[start..start + end].trim();
                if !target.is_empty() {
                    links.push(target.to_string());
                }
                index += end + 4;
                continue;
            }
        }
        index += 1;
    }
    links.sort();
    links.dedup();
    links
}

/// Resolves a target relative to the source file, never outside the project.
/// A target without an extension means another Markdown file.
pub fn normalize_link(source_rel: &str, target: &str) -> Option<String> {
    let target = target.trim().replace('\\', "/");
    if target.is_empty() || target.starts_with('/') {
        return None;
    }
    let mut path: PathBuf = Path::new(source_rel).parent().unwrap_or(Path::new("")).to_path_buf();
    for component in Path::new(&target).components() {
        match component {
            Component::Normal(part) => path.push(part),
            Component::ParentDir if !path.pop() => return None,
            Component::ParentDir => {}
            _ => return None,
        }
    }
    let mut resolved = path.to_string_lossy().replace('\\', "/");
    if resolved.starts_with('/') || resolved.split('/').any(|part| part == "..") {
        return None;
    }
    let last = resolved.rsplit('/').next().unwrap_or("");
    if !last.contains('.') {
        resolved.push_str(".md");
    }
    (!resolved.is_empty()).then_some(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_wiki_links_and_skips_code() {
        let text = "See [[a]] and [[a]], [[dir/b]]\n```\n[[ignored]]\n```\n[[c|label]]";
        assert_eq!(wiki_links(text), vec!["a", "c|label", "dir/b"]);
        assert_eq!(wiki_links("città [[b]]"), vec!["b"]);
    }

    #[test]
    fn resolves_relative_targets_and_refuses_escapes() {
        assert_eq!(normalize_link("notes/a.md", "b"), Some("notes/b.md".into()));
        assert_eq!(normalize_link("notes/a.md", "../b"), Some("b.md".into()));
        assert_eq!(normalize_link("notes/a.md", "dir/b.md"), Some("notes/dir/b.md".into()));
        assert_eq!(normalize_link("a.md", "/etc/passwd"), None);
        assert_eq!(normalize_link("a.md", "../../outside"), None);
        assert_eq!(normalize_link("a.md", ""), None);
    }
}
