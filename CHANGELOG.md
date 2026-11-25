# Changelog

## 0.1.0 — M2: settings, provider, contesto

### Aggiunto

- `cairn-core::settings`: un `settings.json` atomico (tmp + rename), default su
  file corrotto, clamp al salvataggio, normalizzazione della Base URL e chiave
  di consenso vision `host:port`.
- Profili Compact/Standard/Roomy/Custom con parametri di query; il profilo non
  cambia più la dimensione dei chunk (che è una scelta di indice).
- Allocatore di contesto a token reali (`chat::allocate`): paga output, system e
  64 token di struttura, salta i chunk che non entrano, non li tronca.
- `prompt_preview` read-only e meter live via evento `chat://budget`.
- Comandi Tauri: `settings_get/set`, `secret_has/set`, `provider_test`,
  `prompt_preview`, `index_reset`, `db_info`, `db_vacuum`, `logs_tail`.
- Keyring OS (`keyring` 4, Secret Service su Linux) con fallback di sessione o
  `CAIRN_API_KEY`; il frontend vede solo `set` e il backend.
- Pannello destro reale: Provider, Generation, Retrieval, Index, Advanced.
- Settings modal 960×660: Appearance (3 temi + accento), Indexing (esclusioni,
  dimensione massima, watcher, DB, vacuum, reset), Logs (redatti), About.
- `index_project_with`: esclusioni gitignore-style e limite di dimensione file
  presi dalle impostazioni; `Chunker::with_overlap`.
- Log a livello Info con `reqwest`/`tokenizers`/`hyper`/`zbus` a Warn: i loro
  trace stampavano corpi di richiesta e testo tokenizzato su disco.

### Verificato

- `cargo test --workspace`: 35 test core, 6 Tauri (1 ignored), tutti verdi.
- Gate retrieval fake: recall 1.000, MRR 0.893, 28 domande.
- `npm run check`: 0 errori; `npm run build`: 147 moduli.
- Avvio reale WebKitGTK (`WEBKIT_DISABLE_DMABUF_RENDERER=1`): il pannello monta,
  `prompt_preview` carica il tokenizer, `settings_get` crea `settings.json`.
- Keyring assente in questa macchina: `secret_state` risponde in 0,09 s e cade
  sul fallback, nessun blocco.

### Non verificato

- Click-through del pannello e della modal (serve la finestra con occhi):
  verificati solo type-check, build e avvio.
- Provider cloud reale: nessuna chiave disponibile.
