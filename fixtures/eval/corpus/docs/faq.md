# FAQ

## Where is the API key stored?

In the operating system keyring: Secret Service on Linux, Credential Manager on
Windows. The key is written once and never read back by the interface. There is
no plaintext fallback.

## Does Diffuse work offline?

Yes. The index, the search and the embedding model are local. Only the chat
request leaves the machine, and only to the provider you configured.

## Can it read scanned PDFs?

No. PDFs are read as text per page. Scanned images without a text layer are
marked `no_text`; OCR is not part of v1.

## Is there telemetry?

No telemetry, no account, no cloud sync. The profile is local: a display name
and initials.
