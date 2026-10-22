# Contributing to PaperTrail

Thanks for taking the time to improve PaperTrail. This project is a reference
implementation, so correctness, clear documentation and honest limitations
matter more than shipping surface area.

## Development setup

Follow the manual setup in the [README](README.md#manual-local-setup). In short:

- Rust stable, Node.js 22+, PostgreSQL 15+, `poppler-utils` and `tesseract-ocr`
- API: `cd backend && cargo run --bin api`
- Worker: `cd backend && cargo run --bin worker`
- Web: `cd frontend && npm install && npm run dev`

Keep credentials in local `.env` files. They are gitignored and must never be
committed.

## Before opening a pull request

Run the checks that match your change:

```bash
cd backend
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace -- --test-threads=1

cd frontend
npm run lint
npm run typecheck
npm run build
```

The PostgreSQL integration suite truncates its test database, so point
`PAPERTRAIL_TEST_DATABASE_URL` at a disposable database only. See the
README for details.

## Guidelines

- Keep changes consistent with the surrounding Rust and TypeScript patterns.
- Add or update tests when behaviour changes, especially auth, workspace
  isolation, upload validation, review transitions, exports and job handling.
- Preserve the security model: never trust client MIME types, filenames or
  workspace identifiers; scope every query to a verified membership.
- Keep monetary values in `rust_decimal`, not floating point.
- Do not weaken critical validation blocks or silently replace human edits.
- Update the README when a documented command, route or limitation changes.

## Claims and demo data

Do not add invented customers, testimonials, benchmarks, accuracy percentages,
certifications or production guarantees. Demo workspaces and generated data must
remain clearly labelled. If something is not implemented, document the gap
instead of describing it as complete.

## Pull requests

Describe the user-facing change, list the checks you ran, and call out anything
you could not verify. Small, focused pull requests are easiest to review.
