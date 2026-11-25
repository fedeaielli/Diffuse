use crate::model::{Edge, EdgeKind, FileKind};

/// Deterministic link graph, v1: Markdown links, wikilinks, tags and image
/// references. Imports are deliberately absent: alias resolution is v2.
pub fn extract(text: &str, kind: FileKind) -> Vec<Edge> {
    if kind != FileKind::Markdown && kind != FileKind::Text {
        return Vec::new();
    }
    let mut out = Vec::new();
    scan_wikilinks(text, &mut out);
    scan_markdown_links(text, &mut out);
    if kind == FileKind::Markdown {
        scan_tags(text, &mut out);
    }
    out
}

fn external(target: &str) -> bool {
    let t = target.trim().to_ascii_lowercase();
    t.starts_with("http:") || t.starts_with("https:") || t.starts_with("mailto:") || t.starts_with("data:")
}

fn clean_target(raw: &str) -> Option<String> {
    let mut t = raw.trim();
    if t.starts_with('<') && t.ends_with('>') {
        t = &t[1..t.len() - 1];
    }
    if external(t) || t.is_empty() {
        return None;
    }
    let t = t.split('#').next().unwrap_or(t).split('?').next().unwrap_or(t).trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

fn push(out: &mut Vec<Edge>, src: &str, target: &str, kind: EdgeKind) {
    if let Some(dst) = clean_target(target) {
        out.push(Edge {
            src_path: src.to_string(),
            dst_path: dst,
            kind,
        });
    }
}

fn scan_wikilinks(text: &str, out: &mut Vec<Edge>) {
    let mut rest = text;
    while let Some(i) = rest.find("[[") {
        let after = &rest[i + 2..];
        if let Some(j) = after.find("]]") {
            let target = &after[..j];
            let target = target.split('|').next().unwrap_or(target);
            push(out, "", target, EdgeKind::Wikilink);
            rest = &after[j + 2..];
        } else {
            break;
        }
    }
}

fn scan_markdown_links(text: &str, out: &mut Vec<Edge>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let image = bytes[i] == b'!';
        let open = if image { i + 1 } else { i };
        if open >= bytes.len() || bytes[open] != b'[' {
            i += 1;
            continue;
        }
        if let Some(close_rel) = text[open..].find(']') {
            let close = open + close_rel;
            if close + 1 < bytes.len() && bytes[close + 1] == b'(' {
                if let Some(end_rel) = text[close + 2..].find(')') {
                    let target = &text[close + 2..close + 2 + end_rel];
                    push(
                        out,
                        "",
                        target,
                        if image { EdgeKind::Image } else { EdgeKind::Link },
                    );
                    i = close + 3 + end_rel;
                    continue;
                }
            }
        }
        i += 1;
    }
}

fn scan_tags(text: &str, out: &mut Vec<Edge>) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
            let mut j = i + 1;
            while j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'-')
            {
                j += 1;
            }
            if prev_ok && j > i + 1 {
                out.push(Edge {
                    src_path: String::new(),
                    dst_path: format!("tag:{}", &text[i + 1..j]),
                    kind: EdgeKind::Tag,
                });
                i = j;
                continue;
            }
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_only_v1_edge_kinds() {
        let md = "[guida](docs/guida.md) [[Note]] ![schermo](img/a.png) #cairn \
                  https://esempio.it/x [remote](https://altro.it)";
        let edges = extract(md, FileKind::Markdown);
        assert!(edges.iter().any(|e| e.kind == EdgeKind::Link && e.dst_path == "docs/guida.md"));
        assert!(edges.iter().any(|e| e.kind == EdgeKind::Wikilink && e.dst_path == "Note"));
        assert!(edges.iter().any(|e| e.kind == EdgeKind::Image));
        assert!(edges.iter().any(|e| e.kind == EdgeKind::Tag));
        assert_eq!(edges.iter().filter(|e| e.dst_path.starts_with("http")).count(), 0);
    }

    #[test]
    fn code_has_no_link_edges_in_v1() {
        assert!(extract("import x from './y'", FileKind::Text).is_empty());
    }
}
