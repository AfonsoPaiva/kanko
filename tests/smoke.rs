use std::{env, fs, process::Command};

const BIN: &str = env!("CARGO_BIN_EXE_kanko");

fn check(name: &str, file: &str, content: &str) -> (bool, String) {
    let dir = env::temp_dir().join(format!("kanko_test_{}_{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    assert!(Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());
    fs::write(dir.join(file), content).unwrap();
    assert!(Command::new("git").args(["add", "-f", file]).current_dir(&dir).status().unwrap().success());
    let out = Command::new(BIN).arg("check").current_dir(&dir).output().unwrap();
    let _ = fs::remove_dir_all(&dir);
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[test]
fn allows_clean_rust_js_and_python() {
    for (id, file, code) in [
        ("rs", "lib.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }\n"),
        ("js", "app.js", "export const sum = (a, b) => a + b;\n"),
        ("py", "app.py", "def sum_values(a, b):\n    return a + b\n"),
    ] {
        let (ok, err) = check(id, file, code);
        assert!(ok, "{file} should pass, got: {err}");
    }
}

#[test]
fn blocks_secrets_across_languages() {
    let cases = [
        ("aws_rs", "config.rs", format!("const KEY: &str = \"AKIA{}\";\n", "0".repeat(16)), "AWS Key"),
        ("stripe_js", "pay.js", format!("const key = 'sk_live_{}';\n", "a".repeat(24)), "Stripe Key"),
        ("openai_py", "ai.py", format!("API_KEY = 'sk-{}'\n", "b".repeat(24)), "OpenAI Key"),
        ("db_py", "db.py", format!("DB_URL = 'postgres://admin{}@localhost/app'\n", ":secret123"), "Password in URI"),
        ("env", ".env", "SECRET=1\n".into(), "Forbidden File"),
    ];
    for (id, file, code, expected) in cases {
        let (ok, err) = check(id, file, &code);
        assert!(!ok && err.contains(expected), "{file} expected [{expected}], got: {err}");
    }
}
