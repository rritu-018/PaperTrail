# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What is PaperTrail

Review-first document intake for invoices, receipts, credit notes and purchase orders. Extracts fields, validates arithmetic, sends uncertain items to human review, and exports approved data by default.

## Quick start

```bash
# Database
createdb papertrail

# API (runs migrations on startup)
cd backend && cp .env.example .env && cargo run --bin api

# Worker (separate terminal)
cd backend && cargo run --bin worker

# Frontend (separate terminal)
cd frontend && cp .env.example .env.local && npm install && npm run dev

# Optional: create demo account
cd backend && cargo run --bin seed
```

Open http://localhost:3000. Demo login: `demo@papertrail.local` / `PaperTrail-demo-2026`

## Commands

### Backend
```bash
cd backend
cargo run --bin api          # API server on :8080
cargo run --bin worker       # Background job processor
cargo run --bin seed         # Create demo account
cargo fmt --all -- --check   # Format check
cargo clippy --workspace --all-targets -- -D warnings  # Lint
cargo test --workspace -- --test-threads=1  # Unit tests
```

### Frontend
```bash
cd frontend
npm run dev          # Dev server on :3000
npm run build        # Production build
npm run lint         # ESLint
npm run typecheck    # TypeScript check
```

### Integration tests
```bash
createdb papertrail_test
export PAPERTRAIL_TEST_DATABASE_URL=postgres://papertrail@127.0.0.1:55432/papertrail_test
cd backend && cargo test -p papertrail-server --test integration -- --test-threads=1
```

## Architecture

```
Browser
  │
  ▼
Next.js (App Router) ──proxies──▶ Rust API (Axum)
  │                                   │
  │                                   ▼
  │                            PostgreSQL
  │                                   │
  │                                   ├── storage (local filesystem)
  │                                   └── worker (separate binary)
  ▼
UI (React 19 + Radix + Tailwind)
```

Two Rust crates:
- `papertrail-core` — domain models, amount parsing, extraction helpers, validation rules, duplicate scoring, CSV escaping (no database dependency)
- `papertrail-server` — Axum routes, SQLx persistence, auth, storage, providers, worker, demo seed

## Key directories

| Path | Purpose |
|------|---------|
| `backend/crates/papertrail-core/src/` | Domain logic (models, validation, parsing) |
| `backend/crates/papertrail-server/src/routes/` | API route handlers |
| `backend/crates/papertrail-server/src/services/` | Business logic (documents, jobs, worker, audit) |
| `backend/migrations/` | Database schema and migrations |
| `frontend/src/app/` | Next.js App Router pages (marketing, auth, app) |
| `frontend/src/components/` | Radix-based UI components |
| `frontend/src/lib/` | API client, formatters, document field metadata |

## Environment

- Backend: `backend/.env` — `DATABASE_URL` (required), `PAPERTRAIL_SIGNING_SECRET` (32+ chars for production)
- Frontend: `frontend/.env.local` — `PAPERTRAIL_API_URL=http://127.0.0.1:8080`

Optional: Set `OPENAI_API_KEY` with `PAPERTRAIL_PROVIDER=auto` or `PAPERTRAIL_PROVIDER=openai` for AI extraction instead of deterministic rules.

## Security model

- Every query is scoped by verified workspace id. Cross-workspace reads return 404.
- Uploads validated by magic bytes and PDF trailer; files never served from public directory.
- File URLs are HMAC-signed, bound to user + workspace + document, expire in 5 minutes.
- Audit events are append-only at the database level (trigger rejects UPDATE/DELETE).
- Passwords hashed with Argon2id; sessions use random 256-bit tokens with SHA-256 hashes stored.

## Important patterns

- Monetary values use `rust_decimal`, never floating point
- Human corrections are preserved through validation re-runs (`original_value`, `human_modified` columns)
- Job leases are 30 minutes; a dead worker job retries after lease expires
- Review overrides require owner/admin role and written reason (10+ chars), recorded as `waived` status