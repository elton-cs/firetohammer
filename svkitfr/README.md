# Hammer to Fire — Frontend (`svkitfr`)

Static SvelteKit SPA for **Hammer to Fire**, an audio Bible recording and live listening platform (NLT).

## Pages

- **`/live`** — Synchronized live verse stream over SSE (`/api/verses/stream`) with live audio playback.
- **`/record`** — Browser `.webm` audio recorder for Bible verses (with random unrecorded verse picker).
- **`/read` & `/read/[book]/[chapter]`** — Bible reader by book and chapter with verse-level recording playback.
- **`/feed`** — Community feed of accepted recordings with sorting, voting, and reporting.
- **`/profile` & `/users/[id]`** — User profile, recording management, and listening stats.
- **`/admin`** — Admin panel for moderating recordings, resolving reports, and setting the live **Listen Range**.

## Stack

- **Svelte 5** (runes mode) + **SvelteKit** (`ssr = false`, `@sveltejs/adapter-static`)
- **Tailwind CSS v4**
- **Bun** + **Vite**

## Local Development

Start the Rust backend on `127.0.0.1:3000`, then run:

```sh
bun install
bun run dev
```

In development, Vite proxies `/api/*` requests to `http://127.0.0.1:3000`.

## Environment & Production Build

See [`.env.example`](./.env.example):

- `VITE_API_BASE_URL` — Backend origin for production builds (e.g. `https://backend.mydomain.com`). Leave empty locally to use the Vite proxy.
- If a `.env.prod` file exists in `svkitfr/`, `vite.config.ts` loads `VITE_*` variables from it automatically during builds.

Build the static SPA (outputs to `build/`):

```sh
bun run build
```

Type-check and lint:

```sh
bun run check
bun run lint
```

### Cloudflare Pages

- **Root directory**: `svkitfr`
- **Build command**: `bun run build`
- **Build output directory**: `build`
- **Environment variable**: `VITE_API_BASE_URL=https://backend.mydomain.com`
