# Diffuse

Local-first RAG for your own files. Ask questions, get answers with citations
to the file and line or PDF page. Built for Arch Linux and Windows.

**Status:** features complete through M5; packaging and cross-platform
verification are in progress. See `TASK.md`.

## What it is

Diffuse indexes a folder you own into a local SQLite database: FTS5 text plus
`multilingual-e5-small` embeddings. A chat sends the retrieved passages to any
OpenAI-compatible endpoint — Ollama, llama.cpp, LM Studio, vLLM/Unsloth or a
cloud provider — and shows the sources it used. The index never leaves the
machine; the provider only receives the passages needed for the answer.

No editor, no Git client, no cloud account. The UI is the GitPad design system,
adapted to a RAG workspace.

## Install

- **Arch Linux:** `packaging/PKGBUILD` installs the published AppImage as
  `diffuse-bin`. The release workflow fills in the version and SHA-256; copy it
  next to the AppImage (or use the `PKGBUILD` artifact) and run `makepkg -si`.
- **AppImage:** download `Diffuse_<version>_amd64.AppImage`, `chmod +x`, run.
  Needs `webkit2gtk-4.1`, `gtk3`, `libsoup3`, `libsecret` and a running Secret
  Service (`gnome-keyring` or KWallet) from the distro.
- **Windows:** run `Diffuse_<version>_x64-setup.exe`. SmartScreen warns because
  the build is not code-signed: choose *More info* → *Run anyway*. WebView2 is
  bootstrapped by the installer if missing.

The embedding model is not bundled: the app downloads the pinned
`multilingual-e5-small` ONNX (SHA-256 checked) or imports an `.onnx` file
offline from Settings → Models. No Python or extra inference runtime is needed.

## Requirements

- Arch Linux: `webkit2gtk-4.1`, `gtk3`, `libsoup3`, `openssl`, `libsecret`,
  `gnome-keyring` (or KWallet), `rust`, `nodejs`, `npm`.
- Windows 10/11: Rust, Node.js, WebView2 (the installer bootstraps it).
- An OpenAI-compatible endpoint for chat; local endpoints often need no key,
  unless the server itself is configured with one.

## Development

```bash
npm ci
npm run dev            # Vite frontend
npm run tauri dev      # desktop shell

npm run check
npm test
cargo test --workspace

npm run tauri build    # AppImage / NSIS
```

The CLI is a development tool:

```bash
cargo run -p diffuse-cli -- index <dir> --db /tmp/diffuse.db --fake
cargo run -p diffuse-cli -- eval <dir> --db /tmp/diffuse.db \
  --set fixtures/eval/questions.json --fake
```

## Docs

- `PROJECT.md` — product and principles
- `SPEC.md` — technical decisions
- `STRUCTURE.md` — modules, schema, commands
- `TASK.md` — milestones and risks
- `DESIGN.md` — visual contract
- `AGENTS.md` — rules for contributors and agents
- `MODE.md` — ponytail ultra

## License

GPL-3.0-only. Diffuse is derived from
[GitPad](https://github.com/fedeaielli/gitpad), also GPL-3.0. See `NOTICE`.
