# Architecture

Diffuse keeps the whole index on the local machine.

## Storage

One SQLite file holds projects, files, chunks, embeddings and chat history.
The same file provides FTS5 full-text search with a `unicode61` tokenizer.

## Retrieval

Text search returns BM25-ranked chunks. Embeddings come from the local
`multilingual-e5-small` model, 384 dimensions, stored as normalized `f32`
vectors.

The two lists are merged with reciprocal rank fusion, k = 60. There is no
reranker and no semantic link graph in v1.

## Index updates

The file watcher keeps the index current while the window is open. Each
committed file bumps a generation counter, which invalidates the in-memory
vector cache.
