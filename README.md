# fsm-experiment

A real-time, type-safe Finite State Machine that invokes terminal commands and tracks their lifecycle over WebSockets (HTTP/2 + TLS).

---

## Prerequisites

- Rust (stable)
- Node.js + pnpm
- [mkcert](https://github.com/FiloSottile/mkcert)

---

## First-time Setup

### 1. Generate TLS certificates (dev)

Use mkcert so the certificate is signed by a locally-trusted CA — browsers then
accept it on every HTTPS origin (both the backend WS endpoint and the Vite dev
server reuse this one cert), with no manual "accept the risk" prompts.

```bash
mkcert -install                       # one-time: install the local CA
mkdir -p backend/certs
mkcert -cert-file backend/certs/cert.pem \
       -key-file  backend/certs/key.pem \
       localhost 127.0.0.1 ::1
```

Certs are gitignored and only needed locally. In production, point `certs/cert.pem` and `certs/key.pem` to real certificates — no code changes required.

---

## Running

There is no reverse proxy. The Axum backend terminates TLS, speaks HTTP/2, and
serves the built SvelteKit SPA itself — so the page and the WebSocket share one
h2 origin (`https://localhost:3000`). That shared origin is what lets the browser
upgrade the WebSocket to HTTP/2 via Extended CONNECT (RFC 8441).

> **Why same-origin?** Chrome only runs a WebSocket over HTTP/2 when it can reuse
> an existing pooled h2 session to that origin. Serving the page from the backend
> guarantees one. A WebSocket opened cross-origin (e.g. from the Vite dev server
> on `:5173` to `:3000`) silently falls back to an HTTP/1.1 handshake instead.

### Integrated app (HTTP/2 WebSocket)
One terminal. The backend serves the built SPA, so the WebSocket rides h2.
```bash
# 1. Build the SPA (adapter-static → frontend/build/). Re-run after frontend changes.
cd frontend && pnpm install && pnpm build

# 2. Serve everything from the backend
cd ../backend && TS_RS_EXPORT_DIR=../frontend/src/lib/types/ cargo run
```
Open `https://localhost:3000` — the WebSocket connects over **HTTP/2**.
Stop with `Ctrl-C`.

### Generate TypeScript types
```bash
cd backend
TS_RS_EXPORT_DIR=../frontend/src/lib/types/ cargo test
```

### Frontend dev server (hot reload)
For fast UI iteration with HMR. Needs **two terminals** — the backend must be
running alongside Vite.
```bash
# Terminal A — backend
cd backend && TS_RS_EXPORT_DIR=../frontend/src/lib/types/ cargo run

# Terminal B — Vite dev server
cd frontend && pnpm dev
```
Open `https://localhost:5173` — live reload, but the WebSocket connects
cross-origin to `wss://localhost:3000/api/ws` and so uses **HTTP/1.1**. Run the
integrated app above to exercise the h2 path. Stop each with `Ctrl-C`.

### Stopping / freeing ports
`Ctrl-C` stops a foreground `cargo run` / `pnpm dev`. If a port stays bound by a
stray process:
```bash
lsof -ti tcp:3000 | xargs kill   # backend
lsof -ti tcp:5173 | xargs kill   # vite
```