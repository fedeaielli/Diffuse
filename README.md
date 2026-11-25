# Cairn

Local-first RAG desktop app for Arch Linux and Windows. Tauri 2 + Svelte 5,
Rust core. UI and design system derived from GitPad; GPL-3.0.

Status: core validated (M0.5). The desktop UI is not implemented yet.

```bash
cargo test --workspace
cargo run --release -p cairn-cli -- index <folder> --db /tmp/cairn.db
cargo run --release -p cairn-cli -- eval <folder> --db /tmp/cairn.db \
  --set fixtures/eval/questions.json
```

Use `--fake` with no model download for a deterministic smoke test. Full
context in `PROJECT.md`, `SPEC.md`, `STRUCTURE.md`, `TASK.md`, `AGENTS.md`.
