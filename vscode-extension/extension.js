const vscode = require("vscode");
const { execFile } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const DEFAULT_TOML = `[general]
mode = "tui"
risk_threshold = 50
min_attestation_words = 4
max_review_hunks = 5
ignore_paths = ["*.lock", "package-lock.json", "yarn.lock", "pnpm-lock.yaml"]

[secrets]
enabled = true
strict_block = true
entropy_threshold = 4.5
allowlist_patterns = []
rules_file = ".kanko.secrets"

[heuristics]
large_addition_lines = 30
sensitive_paths = ["*auth/*", "*migrations/*", "Dockerfile", "Cargo.toml", "package.json"]
`;

const DEFAULT_SECRETS = `# Custom Kanko secret rules (Format: Rule Name :: Regex)\n# Internal Token :: \\bMYCORP_[A-Za-z0-9]{24}\\b\n`;

function kankoBin() {
  const cfg = vscode.workspace.getConfiguration("kanko").get("binaryPath", "kanko");
  if (cfg !== "kanko") return cfg;
  const bin = process.platform === "win32" ? "kanko.exe" : "kanko";
  const cargo = path.join(os.homedir(), ".cargo", "bin", bin);
  return fs.existsSync(cargo) ? cargo : "kanko";
}

function run(bin, cwd, args) {
  return new Promise((resolve) => {
    execFile(bin, args, { cwd }, (err, stdout, stderr) => {
      resolve({ code: err ? (err.code ?? 1) : 0, stdout: stdout.trim(), stderr: stderr.trim() });
    });
  });
}

const runKanko = (cwd, args) => run(kankoBin(), cwd, args);

function activeRepo() {
  return vscode.extensions.getExtension("vscode.git")?.exports?.getAPI(1)?.repositories?.[0] || null;
}

function repoRoot(repo) {
  return repo?.rootUri?.fsPath || vscode.workspace.workspaceFolders?.[0]?.uri?.fsPath || null;
}

function detectMode(cwd) {
  const hook = path.join(cwd, ".git", "hooks", "pre-commit");
  const text = fs.existsSync(hook) ? fs.readFileSync(hook, "utf8") : "";
  if (!text.includes("kanko")) return "off";
  if (text.includes("--mode commit-msg")) return "commit-msg";
  if (text.includes("--mode tui")) return "tui";
  const cfg = path.join(cwd, ".kanko.toml");
  const toml = fs.existsSync(cfg) ? fs.readFileSync(cfg, "utf8") : "";
  return /^\s*mode\s*=\s*"commit-msg"/m.test(toml) ? "commit-msg" : "tui";
}

const editorMarkers = new Set();

function activate(ctx) {
  const diag = vscode.languages.createDiagnosticCollection("kanko");
  const bar = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
  bar.text = "$(shield) Kanko";
  bar.tooltip = "Configure Kanko";
  bar.command = "kanko.menu";
  bar.show();
  ctx.subscriptions.push(diag, bar);

  let timer;
  let lastLeak = "";
  let reviewing = false;
  const watchedDirs = new Set();

  async function scan(cwd, all = true) {
    if (!cwd) return null;
    const res = await runKanko(cwd, all ? ["check", "--json", "--all"] : ["check", "--json"]);
    diag.clear();
    if (!res.stdout) return null;
    let report;
    try {
      report = JSON.parse(res.stdout);
    } catch {
      return null;
    }

    const byFile = new Map();
    const push = (file, line, msg, sev) => {
      const uri = vscode.Uri.file(path.join(cwd, file));
      const l = Math.max(0, (line || 1) - 1);
      const d = new vscode.Diagnostic(new vscode.Range(l, 0, l, 200), msg, sev);
      d.source = "kanko";
      byFile.set(uri.toString(), { uri, items: [...(byFile.get(uri.toString())?.items || []), d] });
    };
    for (const l of report.leaks) push(l.file, l.line, `Secret leak: ${l.kind}`, vscode.DiagnosticSeverity.Error);
    for (const f of report.flagged) push(f.file, f.start, `Risk ${f.score}: ${f.questions.join(" | ")}`, vscode.DiagnosticSeverity.Warning);
    for (const { uri, items } of byFile.values()) diag.set(uri, items);
    return report;
  }

  async function checkLeaks(repo = activeRepo()) {
    if (reviewing) return;
    const cwd = repoRoot(repo);
    const report = await scan(cwd, true);
    if (!cwd || !report) return;
    bar.tooltip = `Kanko (${detectMode(cwd)}) - click to configure`;
    if (!report.leaks.length) {
      lastLeak = "";
      return;
    }
    const first = report.leaks[0];
    const key = `${first.file}:${first.line}:${first.kind}:${report.leaks.length}`;
    if (key === lastLeak) return;
    lastLeak = key;
    const pick = await vscode.window.showErrorMessage(`Kanko: ${first.kind} detected in ${first.file}:${first.line}`, "Go to Line");
    if (pick === "Go to Line") {
      const doc = await vscode.workspace.openTextDocument(path.join(cwd, first.file));
      const ed = await vscode.window.showTextDocument(doc);
      const pos = new vscode.Position(Math.max(0, first.line - 1), 0);
      ed.revealRange(new vscode.Range(pos, pos), vscode.TextEditorRevealType.InCenter);
    }
  }

  const schedule = (repo) => {
    clearTimeout(timer);
    timer = setTimeout(() => checkLeaks(repo), 300);
  };

  async function runReview(cwd, autoStage) {
    if (reviewing) return false;
    reviewing = true;
    try {
      if (autoStage) {
        const repo = activeRepo();
        if (repo && repo.state.indexChanges.length === 0 && repo.state.workingTreeChanges.length > 0) {
          await run("git", cwd, ["add", "-A"]);
        }
      }
      const report = await scan(cwd, false);
      if (!report || !report.flagged.length) return true;
      if (report.leaks.length) {
        const first = report.leaks[0];
        vscode.window.showErrorMessage(`Kanko blocked: ${first.kind} in ${first.file}:${first.line}`);
        return false;
      }

      const seen = [];
      for (let i = 0; i < report.flagged.length; i++) {
        const fl = report.flagged[i];
        const uri = vscode.Uri.file(path.join(cwd, fl.file));
        const tracked = (await run("git", cwd, ["cat-file", "-e", `HEAD:${fl.file}`])).code === 0;
        if (tracked) await vscode.commands.executeCommand("git.openChange", uri).catch(() => vscode.window.showTextDocument(uri));
        else await vscode.window.showTextDocument(uri);

        let err = "";
        let value = "";
        while (true) {
          value = await vscode.window.showInputBox({
            title: `Kanko ${i + 1}/${report.flagged.length} | ${fl.file} (risk ${fl.score})`,
            prompt: err || fl.questions.join(" | "),
            placeHolder: "Describe what this change does (Esc to cancel commit)...",
            value,
            ignoreFocusOut: true,
          });
          if (value === undefined) return false;
          const args = ["attest", "--file", fl.file, "--text", value, ...seen.flatMap((s) => ["--seen", s])];
          const res = await runKanko(cwd, args);
          if (res.code === 0) {
            seen.push(res.stdout);
            break;
          }
          err = res.stderr || "Explanation rejected - try again";
        }
      }
      return (await runKanko(cwd, ["attest", "--stamp"])).code === 0;
    } finally {
      reviewing = false;
    }
  }

  async function watchHook(cwd) {
    if (!cwd || watchedDirs.has(cwd)) return;
    const res = await run("git", cwd, ["rev-parse", "--git-dir"]);
    if (res.code !== 0 || !res.stdout) return;
    watchedDirs.add(cwd);
    const gitDir = path.resolve(cwd, res.stdout);
    const editor = path.join(gitDir, "kanko-editor");
    const pending = path.join(gitDir, "kanko-pending");
    const reviewingFile = path.join(gitDir, "kanko-reviewing");

    fs.writeFileSync(editor, String(process.pid));
    editorMarkers.add(editor);

    const handlePending = async () => {
      if (reviewing || !fs.existsSync(pending)) return;
      fs.writeFileSync(reviewingFile, String(process.pid));
      try { fs.unlinkSync(pending); } catch {}
      try {
        await runReview(cwd, false);
      } finally {
        try { fs.unlinkSync(reviewingFile); } catch {}
      }
    };

    const watcher = fs.watch(gitDir, (_, name) => {
      if (!name || name === "kanko-pending") handlePending();
    });
    ctx.subscriptions.push({ dispose: () => { watcher.close(); try { fs.unlinkSync(editor); } catch {} } });
    handlePending();
  }

  async function setMode(cwd, mode) {
    const res = await runKanko(cwd, ["init", "--mode", mode]);
    if (res.code === 0) {
      bar.tooltip = `Kanko (${mode}) - click to configure`;
      vscode.window.showInformationMessage(`Kanko: mode set to ${mode}.`);
    } else {
      vscode.window.showErrorMessage(res.stderr || "Failed to update Kanko hooks.");
    }
  }

  async function switchMode() {
    const cwd = repoRoot(activeRepo());
    if (!cwd) return vscode.window.showWarningMessage("Kanko: open a Git repository first.");
    const pick = await vscode.window.showQuickPick(
      [
        { label: "tui", description: "Auto-popup review on VS Code Commit (or TUI in terminal)" },
        { label: "commit-msg", description: "Validate commit message directly without review popup" },
      ],
      { title: `Kanko: Select Mode (current: ${detectMode(cwd)})` },
    );
    if (pick) await setMode(cwd, pick.label);
  }

  async function openConfigFile(cwd, name, fallback) {
    const file = path.join(cwd, name);
    if (!fs.existsSync(file)) fs.writeFileSync(file, fallback);
    const doc = await vscode.workspace.openTextDocument(file);
    await vscode.window.showTextDocument(doc);
  }

  async function openMenu() {
    const cwd = repoRoot(activeRepo());
    if (!cwd) return vscode.window.showWarningMessage("Kanko: open a Git repository first.");
    const mode = detectMode(cwd);
    const nextMode = mode === "commit-msg" ? "tui" : "commit-msg";
    const items = [
      { id: "mode", label: `$(arrow-swap) Switch Mode -> ${nextMode}`, description: `Current: ${mode}` },
      { id: "review", label: "$(eye) Review Changes", description: "Run attestation review now" },
      { id: "toml", label: "$(settings-gear) Edit .kanko.toml", description: "Thresholds, entropy, ignore paths, strict_block" },
      { id: "secrets", label: "$(key) Edit .kanko.secrets", description: "Add custom secret regex rules" },
      mode === "off"
        ? { id: "install", label: "$(plug) Install Git Hooks", description: "Enable Kanko in this repository" }
        : { id: "uninstall", label: "$(trash) Uninstall Git Hooks", description: "Remove Kanko hooks from this repository" },
      { id: "settings", label: "$(tools) Extension Settings", description: "Configure kanko.binaryPath" },
    ];
    const pick = await vscode.window.showQuickPick(items, { title: `Kanko (${mode})` });
    if (!pick) return;
    if (pick.id === "mode") return setMode(cwd, nextMode);
    if (pick.id === "install") return setMode(cwd, "tui");
    if (pick.id === "review") {
      if (await runReview(cwd, true)) vscode.window.showInformationMessage("Kanko: verified. You can now commit.");
      return;
    }
    if (pick.id === "toml") return openConfigFile(cwd, ".kanko.toml", DEFAULT_TOML);
    if (pick.id === "secrets") return openConfigFile(cwd, ".kanko.secrets", DEFAULT_SECRETS);
    if (pick.id === "uninstall") {
      const res = await runKanko(cwd, ["uninstall"]);
      vscode.window.showInformationMessage(res.stdout || "Kanko hooks removed.");
      bar.tooltip = `Kanko (${detectMode(cwd)}) - click to configure`;
      return;
    }
    if (pick.id === "settings") vscode.commands.executeCommand("workbench.action.openSettings", "kanko");
  }

  ctx.subscriptions.push(
    vscode.commands.registerCommand("kanko.menu", openMenu),
    vscode.commands.registerCommand("kanko.review", async () => {
      const cwd = repoRoot(activeRepo());
      if (!cwd) return vscode.window.showWarningMessage("Kanko: open a Git repository first.");
      if (await runReview(cwd, true)) vscode.window.showInformationMessage("Kanko: verified. You can now commit.");
    }),
    vscode.commands.registerCommand("kanko.switchMode", switchMode),
    vscode.workspace.onDidSaveTextDocument(() => schedule(activeRepo())),
  );

  const git = vscode.extensions.getExtension("vscode.git")?.exports?.getAPI(1);
  if (git) {
    const attach = (r) => {
      watchHook(r.rootUri.fsPath);
      ctx.subscriptions.push(r.state.onDidChange(() => schedule(r)));
    };
    git.repositories.forEach(attach);
    ctx.subscriptions.push(git.onDidOpenRepository((r) => { attach(r); schedule(r); }));
  }
  watchHook(repoRoot(activeRepo()));
  checkLeaks();
}

function deactivate() {
  for (const f of editorMarkers) {
    try { fs.unlinkSync(f); } catch {}
  }
}

module.exports = { activate, deactivate };
