# Cairn

Local-first RAG desktop app for Arch Linux and Windows. Tauri 2 + Svelte 5,
Rust core. UI and design system derived from GitPad; GPL-3.0.

Status: v1 feature-complete. Core, settings, persisted chat, watcher, retrieval
and opt-in vision indexing are implemented; see `CHANGELOG.md` for what was
verified and what is still unverified.

```bash
cargo test --workspace
cargo run --release -p cairn-cli -- index <folder> --db /tmp/cairn.db
cargo run --release -p cairn-cli -- eval <folder> --db /tmp/cairn.db \
  --set fixtures/eval/questions.json
```

Use `--fake` with no model download for a deterministic smoke test.

```bash
npm ci && npm run tauri build -- --bundles appimage   # Linux
npm ci && npm run tauri build -- --bundles nsis       # Windows
makepkg -s                                           # packaging/PKGBUILD
```

Full context in `PROJECT.md`, `SPEC.md`, `STRUCTURE.md`, `TASK.md`,
`CHANGELOG.md`, `AGENTS.md`.

## Ollama da WSL/Linux

Se Ollama gira su Windows, di default ascolta solo `127.0.0.1` e da WSL non è
raggiungibile. Due opzioni:

1. **Networking mirrored** — in `C:\Users\<utente>\.wslconfig`:
   `[wsl2]`, `networkingMode=mirrored`. Poi base URL
   `http://127.0.0.1:11434/v1` sia su Windows sia in WSL.
2. **IP dell'host** — avvia Ollama su Windows con
   `OLLAMA_HOST=0.0.0.0:11434`, ricava l'IP da `/etc/resolv.conf`
   (`nameserver`) o `ip route show default` dentro WSL, e usa
   `http://<ip-host>:11434/v1`.

I modelli dell'utente (`qwen3.5:9b`, `deepseek-r1:8b`, spark 4B con thinking)
vanno scelti con `--model`; il ragionamento (`reasoning_content` o `<think>`)
viene mostrato in un blocco collassato e non entra nelle citazioni né nello
storico inviato. Una chiave cloud OpenAI-compatibile non è stata provata in
questo repo: i fallback sono coperti solo da server mock.

