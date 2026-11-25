# Changelog

## 0.1.0 — M7: packaging e qualità

### Aggiunto

- `npm run tauri build -- --bundles appimage` produce un AppImage da 114,73 MiB.
- `packaging/PKGBUILD`: build Arch da `v0.1.0` (npm + cargo, installa binario,
  `.desktop` e icona); sintassi verificata con `bash -n`.
- `.github/workflows/release.yml`: matrix Linux/Windows su tag `v*`, bundle
  AppImage e NSIS con upload degli artifact; `ci.yml` esegue anche `npm test`.
- 4 test vitest (focus trap, navigazione listbox, rubber band, tre temi e
  reduced motion) e un test Rust per `../..` e symlink fuori root.
- Rimosso `resist()` non usato e con bug a `min = 0`; resta `rubberband()`.

### Misurato

- Ambiente: Arch Linux x86_64, 8 core (taskset 0-7), model e5-small fp32,
  rustc 1.100.0. Metodo: 3 DB nuovi per run, `ru_maxrss` per il core; sampler
  `/proc` ogni 0,5 s per 130 s e somma `VmRSS` dell'albero cairn+WebKit per l'app.
- Core, 1213 chunk del repo GitPad: 14,0 / 11,5 / 14,1 chunk/s (mediana 14,0,
  min–max 11,5–14,1); picco RSS 1387 / 1388 / 1387 MB (mediana 1387).
- App, 6 run: 2038,3 / 1738,8 / 1743,1 / 1735,4 / 1966,2 / 1966,7 MB
  (mediana 1854,7, min–max 1735,4–2038,3). Gate provvisorio 2000 MB:
  5 run dentro, 1 fuori del 1,9%.
- Release binario 51 MB, `ldd` senza `libonnxruntime` (ORT linkato statico).
  AppImage avviato con `APPIMAGE_EXTRACT_AND_RUN=1`: indicizzato un progetto
  (`a.md` → `indexed`, 1 chunk) senza server Vite.
- Gate retrieval fake: recall@5 1.000, MRR 0.893, 28 domande (senza regressione).
- `cargo test --workspace` (45 test), `src-tauri cargo test` (10 test),
  `npm test` (4 test), `npm run check` e `npm run build` verdi.

### Non verificabile qui

- NSIS: richiede `windows-latest`, non cross-compilabile da Linux.
- PKGBUILD: `makepkg` presente ma `makechrootpkg` assente; packaging chroot
  non eseguito.
- Provider LLM/vision cloud reali (nessuna chiave); click-through UI senza
  automazione di input; GPU del gruppo render non accessibile.
- Holdout: già consumato una sola volta alla sigillatura (9/9 risposte,
  1/1 astensione, MRR 0,944 in `SEALED.md` e `baseline.json`); non rieseguito.

### Rischio residuo

- Un run su 6 supera il gate app provvisorio di 2,0 GB. La varianza è nel
  webview/ORT, non nella cache vettoriale; il gate non è stato ricalibrato.


## 0.1.0 — M6b: immagini via vision

### Aggiunto

- `cairn_core::vision`: richiesta non-streaming a un endpoint
  OpenAI-compatibile con un prompt fisso; risposta sanificata (caratteri di
  controllo rimossi, righe vuote compattate, cap 4000 caratteri).
- Le immagini vengono decodificate e ri-codificate in PNG prima dell'invio:
  EXIF, XMP, commenti e byte in coda non lasciano la macchina. Cap 10 MB.
- Indicizzazione immagini: `IndexOptions.vision` è `None` di default, quindi
  senza consenso l'immagine resta `skipped` e non viene mai letta per intero.
  Con consenso il testo OCR diventa il contenuto del file e il parser è
  `vision:v1:<modello>`, così cambiare modello forza il re-indice.
- Comandi `vision_status` e `vision_consent`: il consenso è per progetto e
  legato a `host:port`; cambiare provider o spegnere l'interruttore lo chiude.
  UI nell'Indexing tab con avviso privacy.
- Dipendenze `image` (solo png/jpeg/gif/webp, nessun codec video) e `base64`
  per il data URL: nessuna delle due era già nel workspace.

### Verificato

- `cargo test --workspace`: 45 test core; `src-tauri`: 9 test.
- Test core: immagine senza consenso → `skipped`, 0 chunk; con un provider
  HTTP finto → 1 file indicizzato, testo OCR nei chunk; GIF multi-frame →
  un solo PNG; cap dimensione e sanificazione; consenso invalidato da host e
  progetto diversi.
- E2E reale: app avviata con consenso per `/tmp/cairn-vision-project`, un PNG
  e una nota. Il server finto ha ricevuto **una** richiesta con
  `data:image/png;base64`, il DB ha `foto.png` `indexed` con parser
  `vision:v1:vision-test`, chunk `OCR: fattura elettronica XML` e embedding.
  `nota.md` indicizzato come testo. Nessuna richiesta senza consenso.

### Non verificato

- Provider vision reale (nessuna chiave): il formato della richiesta è quello
  OpenAI-compatibile standard, ma la qualità OCR non è misurata.
- Toggle UI cliccato a mano: il percorso backend è esercitato, il click no.
- OCR di PDF scansionati resta v1.1.


## 0.1.0 — M4: watcher, cache vettoriale

### Aggiunto

- Watcher per progetto (`notify-debouncer-full`, 500 ms) che esegue lo stesso
  indice incrementale dell'indicizzazione manuale: solo i file con hash o parser
  cambiato vengono ri-embeddati. Pausa da `index.watcher_paused`, nessun watcher
  quando non c'è progetto, riavvio idempotente.
- Gate `INDEX_RUNNING`: un solo indice alla volta. Due run concorrenti potevano
  calcolare gli orfani da liste `keep` diverse e cancellare righe appena scritte.
- Cache vettoriale in-process (`VectorCache`) con `Arc` condiviso, chiave
  `(project_id, generation, model, dim)`. Un reindex cambia `generation`, quindi
  la voce vecchia non può servire vettori stantii; le generazioni precedenti
  dello stesso progetto vengono scartate.
- `CAIRN_MEASURE_CHAT`: domanda headless dopo l'indice, per verificare il
  percorso di invio senza cliccare la finestra.

### Corretto

- Le citazioni dei file di testo mostravano `L?`: `fetch_chunks` e `neighbours`
  passavano `None` a `label()` invece di `start_line`/`end_line`. Ora `L2–5`.
- Senza provider il fallback "Sources only" non produceva chip cliccabili;
  ora tutte le fonti recuperate vengono salvate come citazioni non validate.

### Verificato

- `cargo test --workspace`: 39 test core; `src-tauri`: 9 test.
- Watcher reale: modifica di un file in `/tmp/cairn-watch-test` → evento,
  debounce, indice incrementale, `files.status=indexed`, 1 chunk, 1 embedding.
- Chat headless senza provider: chat creata dal titolo della domanda, due righe
  persistite, risposta completa (`incomplete=0`), citazione `chunk_id=1` con
  locator `L1–10`, `tokens_out=62`.
- Eval dev reale (corpus 7 file, 28 domande, release, 8 core, 1 run):
  recall@5 1.000, MRR 0.833, p95 27 ms, 5/6 astensioni. Baseline precedente:
  MRR 0.792 su 24 domande, quindi non confrontabile 1:1; nessuna regressione.
- `npm run check`: 0 errori; `npm run build`.

### Non verificato

- Limite inotify su alberi molto grandi: il watch ricorsivo include anche
  `node_modules`/`.git`, che l'indice ignora ma il watcher no.
- Picco RSS dopo la cache: la misura 1734 MB è precedente alla cache.


## 0.1.0 — M5/M6: chat persistente, rigenera

### Aggiunto

- Migrazione `PRAGMA user_version = 2`: `chats` e `messages`, FK a cascata su
  progetto e chat, indice su `updated_at`. Le migrazioni v1 restano intatte.
- `citations_json` conserva `chunk_id` oltre a numero, path, locator e anteprima.
- Il turno viene scritto prima della risposta: la riga assistant nasce vuota con
  `incomplete = 1` e si completa a stream finito. Stop ed errori lasciano un
  turno incompleto visibile invece di sparire.
- Comandi `list_chats`, `chat_messages`, `chat_rename`, `chat_delete`,
  `chat_regenerate`; `chat_stream` accetta `chat_id` e crea la chat al primo
  messaggio, emettendo `chat://started` subito.
- Token reali per turno (`tokens_in` dal provider, `tokens_out` dal tokenizer).
- Storia di retrieval: ultimi 3 turni utente, così "e il secondo?" usa la
  domanda precedente.
- Sidebar con chat reali, titolo modificabile, elimina con conferma, Rigenera
  sull'ultima risposta, badge "risposta incompleta" e conteggio token.

### Verificato

- `cargo test --workspace`: 37 test core; `src-tauri`: 7 test.
- Migrazione su un DB reale preesistente: `user_version` 0 → 2, tabelle create,
  nessuna riga di indice toccata.
- `npm run check`: 0 errori; `npm run build`: 148 moduli (117,75 kB JS).

### Non verificato

- Invio e Rigenera cliccati nella finestra: serve il modello ONNX (~470 MB, non
  scaricato) e un provider; la persistenza è coperta dai test DB.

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
