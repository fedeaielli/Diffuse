# Provider API

Diffuse talks to any OpenAI-compatible endpoint.

## Models

`GET /v1/models` lists the model ids the provider offers. If the endpoint does
not implement the route, the model id can be typed manually.

## Chat

Requests go to `/v1/chat/completions` with `stream: true`. The reply is a
server-sent events stream: each `data:` line carries a delta.

## Auth and timeouts

`Authorization: Bearer <key>` is sent only when a key exists. Local loopback
endpoints work without a key.

Connect timeout is 10 seconds, read timeout 120 seconds. If the stream is idle
for 60 seconds, the request is aborted and the partial answer is kept.
