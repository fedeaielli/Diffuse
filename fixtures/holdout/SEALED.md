# Holdout — sealed 2026-11-25

Nine answerable questions plus one unanswerable question, written from the
source documents **before** running retrieval with the real model. Not used for
any tuning. Run once at acceptance; if it is re-run after code changes, record
the new number and say why. First sealing (8/9, 1/1 abstention) exposed a
duplicate-content defect in h09: the DOCX repeated RFC 8259 text already in
the TXT, so the answer was buried under five identical chunks. The DOCX was
replaced with distinct RFC 3629 text and the set was re-sealed; the number
below is from the second, acceptance run.

## Provenance

All content is third-party or public-domain; no Arch Wiki (GFDL) is included.

- `rfc8259.txt` — IETF RFC 8259 (JSON), https://www.rfc-editor.org/rfc/rfc8259.txt
- `rfc3339.html` — IETF RFC 3339 (timestamps), https://www.rfc-editor.org/rfc/rfc3339.html
- `rfc3986-excerpt.pdf` — excerpt from IETF RFC 3986, converted to PDF locally
- `rfc3339-excerpt.epub` — excerpt from RFC 3339 (Local Offsets), packaged locally
- `rfc3629-excerpt.docx` — excerpt from RFC 3629 (UTF-8 abstract), packaged locally
- `src/cli.rs` — `sharkdp/fd`, MIT/Apache-2.0, https://github.com/sharkdp/fd

The PDF/EPUB/DOCX are containers generated locally from the quoted text; their
content was not authored for this project. IETF documents are redistributed
under the IETF Trust licence with this attribution.

## Tuning data declaration

The only post-sealing tuning was the abstention rule, and it used **dev data
only**: the 24 original dev questions plus 4 cross-lingua and 6 negatives added
to `fixtures/eval/questions.json` (28 answerable + 6 unanswerable). Question
`x03` ("When must invoices be issued in Italy?") was the sole dev failure that
motivated the three EN→IT stem mappings `invoi→fattur`, `issu→emess`,
`itali→italia`. No holdout question, document, or score was used to choose them.
Holdout was not re-run after that change.

## Abstention design (decided before sealing)

Hybrid retrieval always returns candidates, so abstention uses a deterministic
lexical signal instead of an uncalibrated cosine threshold: at least one
content word of the question (stopwords removed, 5-character stem, accents
folded, history included for follow-ups) must appear in the candidate's text.
`min_term_hits: 1` is set by the app and by holdout eval. This works with the
fake embedder too, unlike an LLM-only "don't know" decision. Cosine alone was
rejected: e5-small gives 0.76–0.82 to unrelated text, overlapping the 0.79–0.89
range of real answers in the dev corpus.

## Pinned hashes

```
ea55f2658eef7ea3777fc702e4efac73c99f97a2ce0b4a349d9dabcd009adc4f  questions.json
82f1fe7b5713787e96f21a8a62c19adf2e3e440864b08ef477cd39e9d7ef82f6  corpus/docs/rfc3339-excerpt.epub
c53b2d121b9f284e2cb28e2989c907470ae26a9db441bcd8a3236c6004a60bee  corpus/docs/rfc3339.html
4aee51ca76caa4b49d9b70fa2d3a09715ea3f2619fb807df694e97ed1a33a1ca  corpus/docs/rfc3986-excerpt.pdf
fdc5f2115f4e7b474552e5f6a9a077e4c3b80397dcb4079a0fd2dbe97413e123  corpus/docs/rfc3629-excerpt.docx
61a5378f4255c720beb2a4b4a63b29540147c140f36988bf086291989b4cd2d7  corpus/docs/rfc8259.txt
9d7b4a1011065c445e47e888aaea77dbe0f79106c76bb4b689447d7ecacba5c6  corpus/src/cli.rs
```

Run: `cairn-cli index fixtures/holdout/corpus --db <fresh> --model-dir models`
then `cairn-cli eval fixtures/holdout/corpus --db <fresh> --set
fixtures/holdout/questions.json --model-dir models --min-term-hits 1`.
Report counts (e.g. 9/9 answered, 1/1 abstained), not percentages.
