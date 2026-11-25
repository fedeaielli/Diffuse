# Impostazioni predefinite di indicizzazione.
# Il chunker usa il tokenizer e5, non una stima a caratteri.

CHUNK_TOKENS = 320
OVERLAP_TOKENS = 45

# Il watcher aspetta mezzo secondo prima di applicare un cambiamento.
DEBOUNCE_MS = 500

MAX_TEXT_BYTES = 2 * 1024 * 1024
MAX_PDF_BYTES = 100 * 1024 * 1024

# Un chunk non supera mai 480 token raw, qualunque cosa dica la configurazione.
HARD_CHUNK_LIMIT = 480
