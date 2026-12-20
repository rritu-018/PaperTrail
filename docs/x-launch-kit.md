# PaperTrail X launch kit

Launch copy and a lightweight rollout plan for the public PaperTrail repository. The messaging below is based on the current README and implementation. It describes PaperTrail as a **self-hostable reference implementation**, not a hosted or production-certified service.

## Positioning

**Short description:** Review-first document intake for invoices, receipts, credit notes, and purchase orders.

**Launch angle:** PaperTrail keeps extracted fields, supporting evidence, validation results, and human corrections together until approved data is exported.

**Primary call to action:** Explore or contribute to the [MIT-licensed GitHub repository](https://github.com/rritu-018/PaperTrail).

**Audience:** Developers building document workflows, people working on finance operations tooling, and open-source contributors interested in Rust, OCR, review systems, and auditable data correction.

**Claims to avoid:**

- “Production-ready,” “enterprise-grade,” or “fully secure.” The README explicitly describes a reference implementation and lists deployment limits.
- Any customers, accuracy scores, processing benchmarks, or certifications. None are claimed by the project.
- “AI does the accounting.” The deterministic rules provider is the default; an optional OpenAI-compatible provider is supported. People review corrections and approval blockers.
- “Try the live app” or “hosted demo.” No hosted product URL is listed. The demo is run locally from the repository, and its workspace/data are fictional.
- Suggesting Docker Compose was verified. The README says the compose setup could not be built in the authoring environment; the manual setup is the verified path.

## Main launch post

> Meet PaperTrail: review-first intake for invoices, receipts, credit notes, and POs.
>
> It extracts fields, validates totals, routes uncertain cases to people, records corrections, and exports approved data by default.
>
> Rust + Next.js. MIT licensed.
> https://github.com/rritu-018/PaperTrail

**Suggested media:** attach `docs/screenshots/review-queue.png` to this post. It shows the review queue and is labelled as demo data. Alt text: “PaperTrail review queue with fictional supplier invoice data. The screen shows review status, validation issues, and duplicate status.”

## Suggested launch thread

Post 1 is the opener. Publish posts 2–6 as replies in the same thread. Each post is written to fit the standard 280-character limit, with room for the repository URL where included.

### 1 — Opener

> PaperTrail: a self-hostable, review-first document desk for invoices, receipts, credit notes, and purchase orders.
>
> It extracts fields, checks the arithmetic, sends uncertain cases to a person, and exports approved data by default.
>
> MIT licensed: https://github.com/rritu-018/PaperTrail

**Media:** attach `docs/screenshots/overview.png` or `docs/screenshots/document-library.png`. Keep one clear screenshot rather than a collage. Alt text: “PaperTrail fictional demo workspace showing document intake and review status.”

### 2 — The workflow

> The flow is deliberately review-first:
>
> Upload PDF/image -> OCR and field extraction -> validation -> human correction and approval -> CSV export.
>
> Missing values stay missing instead of being silently filled from a guess.

### 3 — Evidence and correction history

> Extracted fields retain evidence, source page, and a confidence basis. Corrections require a note and keep the previous value, new value, note, and actor in history.
>
> A later extraction run cannot silently overwrite a human edit.

### 4 — Validation and duplicates

> PaperTrail checks arithmetic, totals, dates, currency/amount sanity, document type, confidence, and duplicate candidates.
>
> Critical validation failures block approval. Duplicate candidates go to a person to confirm, dismiss, or defer.

### 5 — Build details

> The reference stack: Next.js App Router, Rust/Axum, PostgreSQL, and a separate database-backed worker. OCR uses Poppler + Tesseract; extraction uses deterministic rules by default, with an optional OpenAI-compatible provider.

### 6 — Honest scope and invitation

> PaperTrail is an MIT-licensed reference implementation, not a certified service. Demo data is fictional. The README covers deployment limits.
>
> I’d value feedback on the review flow and validation rules: https://github.com/rritu-018/PaperTrail

## Alternative shorter announcement

> Document extraction should leave a review trail.
>
> PaperTrail is an open-source document desk for invoices, receipts, credit notes, and POs.
>
> OCR, validation, human corrections, duplicate review, and approved-by-default CSV exports.
>
> Rust + Next.js: https://github.com/rritu-018/PaperTrail

## Profile copy

**Bio suggestion**

> Building PaperTrail: a review-first, self-hostable document intake desk. Rust + Next.js. Open-source reference project.

Add the repository URL to the profile website field if that account is dedicated to the project. X Help lists a 160-character bio maximum and recommends a 1500 × 500 header image; use the project’s existing branding if you already have a suitable banner.

## Posting sequence

1. **Before launch:** make sure the public repository opens, the README’s manual setup and known limitations are easy to find, and the screenshot contains only fictional demo data. Check the latest CI result and current `git status` before describing the project as tested.
2. **Launch post:** publish the main post with the review-queue screenshot, then add the thread replies in order. Pin the opener if you want it to be the first thing profile visitors see.
3. **Conversation:** reply to genuine questions with specific implementation details. Point to the README for setup and limitations; invite bug reports or contributions through GitHub.
4. **Follow-up:** share one focused technical detail later, such as how human edits survive reprocessing or how the job worker claims and retries work. Don’t repeat the full launch thread immediately.

No post time is specified here because the account’s audience and preferred launch date are unknown.

## Before you publish

- Confirm you want the public project account/name and repository URL shown as written.
- Decide whether you want a personal voice (“I built…”) or a team voice (“We built…”); the draft uses “I.”
- Review the thread against the current main branch, especially if the uncommitted local edits are going to be included in the launch version.
- Run the checks you intend to cite before launch. This draft itself does not claim that a fresh check was run.
- Keep a real hosted-demo link out until one exists and is tested.
- Never attach real invoices or receipts. The existing screenshots use fictional demo data.

## Current checkout note

At review time, the local checkout had uncommitted edits in four auth forms and `frontend/src/app/globals.css`, plus untracked `.claude/` content and `backend/crates/papertrail-server/tests/memory_harness.rs`. These were left untouched. Confirm whether those changes belong in the launch version before posting.

## References

- [PaperTrail README](../README.md) — functionality, setup, architecture, tests, and explicit limitations.
- [PaperTrail Security policy](../SECURITY.md) — vulnerability reporting and security limitations.
- [PaperTrail repository](https://github.com/rritu-018/PaperTrail) — public source and MIT license.
- [X Help: How to Post](https://help.x.com/en/using-x/how-to-post) — standard post length, media count, and longer-post rules.
- [X Help: Customize your profile](https://help.x.com/en/managing-your-account/how-to-customize-your-profile) — profile bio and header image guidance.
