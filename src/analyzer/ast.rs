use tree_sitter::{Language, Node, Parser};

/// AST analysis of a hunk's changed code: comment/string-stripped views and structural risks.
pub struct AstInfo {
    pub code_only: String,
    pub non_literal: String,
    pub risks: Vec<&'static str>,
}

const NET_CALLS: &[&str] = &[
    "fetch(",
    "reqwest::",
    "axios.",
    "http.Get",
    "http.Post",
    "http.Do",
    "requests.",
    "urllib",
    "TcpStream::",
    "net.Dial",
    "WebSocket",
];

fn language(file: &str) -> Option<Language> {
    match file.rsplit('.').next()? {
        "rs" => Some(tree_sitter_rust::LANGUAGE.into()),
        "ts" | "js" | "mjs" | "cjs" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        "tsx" | "jsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        "py" => Some(tree_sitter_python::LANGUAGE.into()),
        "go" => Some(tree_sitter_go::LANGUAGE.into()),
        _ => None,
    }
}

pub fn inspect(file: &str, changed: &str) -> Option<AstInfo> {
    let mut parser = Parser::new();
    parser.set_language(&language(file)?).ok()?;
    let tree = parser.parse(changed, None)?;
    let (mut code_only, mut non_literal) = (changed.as_bytes().to_vec(), changed.as_bytes().to_vec());
    let mut flags = [false; 3];
    walk(
        tree.root_node(),
        changed.as_bytes(),
        0,
        &mut code_only,
        &mut non_literal,
        &mut flags,
    );
    let labels = ["nested loops", "concurrency/async", "network I/O"];
    let risks = labels.into_iter().zip(flags).filter_map(|(l, hit)| hit.then_some(l)).collect();
    Some(AstInfo {
        code_only: String::from_utf8_lossy(&code_only).into_owned(),
        non_literal: String::from_utf8_lossy(&non_literal).into_owned(),
        risks,
    })
}

fn blank(buf: &mut [u8], range: std::ops::Range<usize>) {
    for b in &mut buf[range] {
        if *b != b'\n' {
            *b = b' ';
        }
    }
}

fn walk(node: Node, src: &[u8], loops: usize, code_only: &mut [u8], non_literal: &mut [u8], flags: &mut [bool; 3]) {
    let kind = node.kind();
    if matches!(kind, "comment" | "line_comment" | "block_comment") {
        blank(code_only, node.byte_range());
        blank(non_literal, node.byte_range());
        return;
    }
    if matches!(
        kind,
        "string" | "string_literal" | "raw_string_literal" | "interpreted_string_literal" | "template_string"
    ) {
        blank(non_literal, node.byte_range());
        return;
    }
    let is_loop = matches!(
        kind,
        "for_expression"
            | "while_expression"
            | "loop_expression"
            | "for_statement"
            | "while_statement"
            | "for_in_statement"
            | "do_statement"
    );
    let loops = loops + usize::from(is_loop);
    if loops >= 2 {
        flags[0] = true;
    }
    if matches!(kind, "async_block" | "go_statement" | "await_expression")
        || node.utf8_text(src).is_ok_and(|t| {
            (matches!(
                kind,
                "function_item" | "function_declaration" | "function_definition" | "arrow_function"
            ) && t.starts_with("async"))
                || (matches!(kind, "call_expression" | "call")
                    && (t.contains("spawn(") || t.contains("Thread(") || t.contains("Promise.all(")))
        })
    {
        flags[1] = true;
    }
    if matches!(kind, "call_expression" | "call") && node.utf8_text(src).is_ok_and(|t| NET_CALLS.iter().any(|n| t.contains(n))) {
        flags[2] = true;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(child, src, loops, code_only, non_literal, flags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_comments_and_strings_and_flags_ast_structures() {
        let rust = "// SELECT * FROM users; x.unwrap()\nlet msg = \"avoid .unwrap()\";\nfor i in 0..3 { for j in 0..3 { reqwest::get(u).await; } }\n";
        let info = inspect("src/net.rs", rust).unwrap();
        assert!(!info.code_only.contains("SELECT"));
        assert!(!info.non_literal.contains(".unwrap()"));
        assert_eq!(info.risks, vec!["nested loops", "concurrency/async", "network I/O"]);

        let py = "conn.execute(\"DELETE FROM sessions\")\n# sudo rm -rf\n";
        let py_info = inspect("db.py", py).unwrap();
        assert!(py_info.code_only.contains("DELETE"));
        assert!(!py_info.code_only.contains("sudo"));
    }
}
