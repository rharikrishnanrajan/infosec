# Prompt: Build the Infosec backend (Rust, Axum)

Paste everything below into your AI coding tool with **`D:\Infosec`** open as the workspace. Work in `D:\Infosec\backend` and `D:\Infosec\shared`. Read `docs/API_CONTRACT.md` first: it is the exact API to implement. It was written for the earlier name "Infoveri" and the Java build; the HTTP API still applies, and the app is now **Infosec**. Deployment is a separate prompt, so create no Docker, Kubernetes or Jenkins files.

---

## Role and goal

You are a senior Rust engineer. Build the backend for **Infosec**, a secure document management system for legal and investigation documents (cases, evidence, versions, approvals, audit trail).

## Workspace

A Cargo workspace at `D:\Infosec\Cargo.toml` with three members:

- `shared/`: request and response DTOs, enums and pure rules used by **both** backend and frontend. It must compile to `wasm32-unknown-unknown`: no Tokio, SQLx or server crates (put SQLx derives behind a `server` feature).
- `backend/`: the Axum server.
- `frontend/`: built by the frontend prompt. If it does not exist yet, list only `shared` and `backend` as members.

Commit `Cargo.lock`. Use stable Rust (pin it in `rust-toolchain.toml`), `#![forbid(unsafe_code)]`, and no `unwrap`, `expect` or `panic!` on request paths.

## Stack

Check the current stable version and docs of every crate before using it. Do not write APIs from memory.

| Need | Crate |
|---|---|
| HTTP server | `axum`, `tokio`, `tower`, `tower-http` (CORS, headers, trace, limits, request id) |
| Database | `sqlx` (Postgres, rustls, uuid, chrono, json, ipnetwork) |
| Passwords / JWT | `argon2` (Argon2id), `jsonwebtoken` (HS256 only) |
| Crypto | RustCrypto `aes-gcm`, `sha2`, `rand`, `base64`, `zeroize` |
| Storage calls | `reqwest` (rustls, streaming) |
| Email | `lettre` (Tokio, rustls) |
| File type and text | `infer`, `pdf-extract` or `lopdf`, `zip` + `quick-xml` (DOCX) |
| Validation and errors | `validator` or `garde`, `thiserror`, `serde` |
| Logs, metrics, docs | `tracing`, `metrics` + `metrics-exporter-prometheus`, `utoipa` + Swagger UI |

## Database (already created by `sql/infosec_supabase_setup.sql`)

- **Read that SQL file and map it exactly.** It is the source of truth for the 14 tables, enums, constraints and triggers.
- **Never create or alter schema** and never run migrations from the app.
- Connect with `sqlx::PgPool` through the Supabase **Session pooler** (port 5432, TLS required), as the `postgres` role. Keep the pool small (for example 10).
- Postgres enums: `#[derive(sqlx::Type)]` with `type_name` and `rename_all = "SCREAMING_SNAKE_CASE"`.
- All SQL uses bound parameters. Never build SQL from strings. If you use the compile-time `query!` macros, commit the offline `.sqlx` data so builds do not need a database.
- `documents.search_vector` is generated: never write it. Search with `websearch_to_tsquery('english', $1)`.
- A SECRET document must have `extracted_text` NULL (a constraint enforces it). Clear it when a document is reclassified to SECRET.
- `documents.current_version_id` is a deferred foreign key: insert the document and version, then set it, in one transaction.
- `audit_log`: insert only, leaving out `id`, `occurred_at`, `prev_hash`, `row_hash` (the trigger fills them). `select * from public.verify_audit_chain()` returns `(is_valid, first_broken_id)`.
- `document_versions` content is immutable; a signature can be written once.
- `users.locked_until` holds the lockout time. `users.token_version` is put in the JWT and increased on password change, reset or disable, so old tokens stop working.

## Configuration (environment variables only)

Real values live in **`D:\Infosec\.env`** (git-ignored). **Never open, print, log or commit it.** Load it with `dotenvy` in development. Variable names are in `.env.example`; use only those.

| Variable | Purpose |
|---|---|
| `APP_ENV` | `dev` or `prod` |
| `APP_BIND_ADDR` | default `0.0.0.0:8080` |
| `DATABASE_URL` | Session pooler `postgresql://postgres.cobiuuizvfloffsapjeq:PASSWORD@HOST:5432/postgres?sslmode=require` (copy the host from the dashboard; URL-encode the password) |
| `SUPABASE_URL` | `https://cobiuuizvfloffsapjeq.supabase.co` |
| `SUPABASE_SECRET_KEY` | `sb_secret_...`, backend only |
| `SUPABASE_BUCKET` | `documents` |
| `JWT_SECRET` | base64, at least 32 bytes |
| `FILE_ENCRYPTION_ACTIVE_KEY_ID`, `FILE_ENCRYPTION_KEY_<ID>` | for example `k1`; base64 of exactly 32 random bytes |
| `ADMIN_EMAIL`, `ADMIN_PASSWORD` | first run only |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `MAIL_FROM` | email (see prompt 05) |
| `APP_FRONTEND_URL`, `APP_CORS_ALLOWED_ORIGINS` | links and CORS |
| `APP_LEGAL_TERMS_VERSION`, `APP_LEGAL_PRIVACY_VERSION` | for example `1.0` |

The Supabase publishable key is **not used** anywhere. Load everything into one typed `Config` at startup; in `prod`, refuse to start if a required value is missing or malformed. Secrets must not appear in `Debug` output.

## Features

### 1. Authentication
- `POST /api/auth/login` with email or badge ID plus password. Argon2id, run in `spawn_blocking`. Same error and similar timing for unknown user and wrong password. Reject DISABLED and INVITED. Lock for 15 minutes after 5 failures.
- JWT HS256, algorithm pinned, `exp` 60 minutes, claims: user id, role, token version. An Axum extractor loads the user's current role, status and token version from the database.
- `GET /api/auth/me`, `POST /api/auth/forgot-password`, `POST /api/auth/reset-password`: random token, only its SHA-256 hash stored, `purpose` RESET (30 minutes) or INVITE (72 hours), single use, never reveal whether an email exists.
- `PUT /api/users/me`, password change, `PUT /api/users/me/signing-key`.
- **First admin:** if there are no users and both `ADMIN_*` values are set, create an ACTIVE ADMIN.

### 2. Access rules (all in one `access_policy` module with unit tests)
- ADMIN: manages users, departments, retention; sees all cases. AUDITOR: read-only everywhere including audit and reports.
- A case is open to its lead officer, its members, ADMIN and AUDITOR.
- Member levels: VIEW (read), COMMENT (+comments), UPLOAD (+documents and versions), EDIT (+metadata, team, approval requests).
- PUBLIC and CONFIDENTIAL documents need case access. SECRET needs lead officer, ADMIN, AUDITOR or EDIT.
- Only PROSECUTOR, COURT_CLERK or ADMIN approve or reject.
- An active share (not revoked, not expired) allows reading that one document.
- Every handler checks access on the server. Denied access to a case or document returns 403 and is audited.

### 3. REST API
Implement every endpoint in `docs/API_CONTRACT.md` exactly: paths, methods, field names, status codes, paging and error formats. If something conflicts with the schema, **stop and ask**.

### 4. Upload, encrypted storage, download
- Accept PDF, JPEG, PNG, TXT, DOC, DOCX. Check the **content**: magic bytes with `infer`; TXT must be valid UTF-8; DOCX must contain `word/document.xml`. Maximum **49 MiB** of plaintext (the Supabase Free plan allows 50 MB per object and encryption adds overhead). This overrides any 50 MB figure in the contract.
- Stream the multipart body: compute SHA-256 and size of the plaintext while encrypting into a temporary file (`tempfile`, removed automatically). Never hold the whole file in memory.
- Upload to `POST {SUPABASE_URL}/storage/v1/object/{bucket}/{path}` with header **`apikey: <secret key>`** and `Content-Type: application/octet-stream`. New `sb_secret_` keys are not JWTs: do not send them as a different Bearer token.
- Object path `{caseId}/{documentId}/v{versionNo}.ive`. No file name, title or type in the path.
- Generate UUIDs before upload. If the database step fails, delete the object; if the upload fails, write nothing.
- Extract search text from PDF, DOCX and TXT, **never for SECRET**. Parsers run in `spawn_blocking` with size and time limits, and a parser panic or failure must not fail the upload.
- Download: check access, decrypt as a stream, release each chunk only after its tag verifies, send `Content-Disposition: attachment`. On any failure abort the response and audit `DECRYPTION_FAILED`.
- `POST .../verify`: decrypt fully (`encryptionValid`), recompute SHA-256 and compare (`valid`), audit the result.
- Signatures: the client signs the SHA-256; the backend verifies with the user's stored public key (ECDSA P-256, `p256` crate) before saving.

### 5. File encryption ("IVE1", in its own `crypto` module)
Keys: 256-bit master keys from the environment behind a `KeyProvider` trait (`EnvKeyProvider` now; KMS later). A fresh random 256-bit data key per file version, zeroized after use.

```
bytes 0-3    ASCII "IVE1"
bytes 4-7    header length N, u32 big-endian
next N bytes header JSON: {"v":1,"alg":"AES-256-GCM","kid":"<id>","wdek":"<base64>","np":"<base64 of 8 random bytes>","cs":1048576}
rest         chunks, each = AES-256-GCM ciphertext || 16-byte tag
```
- `wdek` = 12-byte random nonce || AES-256-GCM(master key, data key), AAD = `"IVE1-wrap|" + storage_path`.
- Chunks are 1 MiB (last may be shorter; an empty file has one empty chunk). Nonce = `np` || chunk index (u32 BE). AAD = SHA-256(header bytes) || index (u32 BE) || last-flag (1 byte).
- Reject unknown `v`, `alg`, `kid`, a wrong `cs` and an oversized header before allocating.
- Tests: empty, 1 byte, 1 MiB, 1 MiB+1, 10 MB; any flipped byte; truncation; reordered chunks; swapped path; wrong and unknown key; rotation from `k1` to `k2`.
- Do not invent other schemes or write your own cipher.

### 6. Other features
- Shares, comments, approvals, legal holds, retention policies, notifications, search, audit endpoints, dashboard, reports, chain of custody, share-expiry notices (a Tokio background task).
- **Legal gate:** `GET /api/legal/status` and `POST /api/legal/accept` (current versions only). Acceptance is an audit entry `TERMS_ACCEPTED` with `{termsVersion, privacyVersion}`. One middleware returns `LEGAL_ACCEPTANCE_REQUIRED` as the contract describes.
- Audit every upload, download, share, signature, approval decision, legal hold, login result, terms acceptance and denial. Never put file content, keys or tokens in `details`.

### 7. Quality and protection
- One `AppError` type producing the contract's error JSON. No SQL, paths or internal messages in responses.
- Validate every DTO; page size at most 100.
- Rate-limit login, forgot and reset per IP and per identifier (behind a trait), 429 with `Retry-After`. Trust `X-Forwarded-For` only from a configured proxy.
- CORS for the configured origins only; security headers; `Cache-Control: no-store` on API responses.
- `/health/live`, `/health/ready` (checks the database), `/metrics` (not public). Swagger UI in `dev` only.
- Structured logs with a request id; no personal data or secrets. Graceful shutdown.

## Order of work
1. Workspace, config, health endpoints, database connection, `.gitignore`.
2. `shared` types and database models; a startup test that queries every table and enum.
3. Errors, auth, JWT, admin bootstrap, access policy, audit, legal gate.
4. Users, departments, profile, cases, members.
5. Encryption module with tests, **then** storage and the document flow.
6. Shares, comments, approvals, holds, retention, notifications.
7. Search, audit, dashboard, reports.
8. Email (prompt 05), rate limiting, background task.
9. Tests, Swagger, `backend/README.md`.

After each step run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`, then summarize what changed, what to test and which endpoints work. Stop and ask when something conflicts.

## Done when
- `cargo run -p backend` connects to Supabase and the first admin can log in.
- I can create a user and case, upload a PDF, see its hash, download it, verify it, and see each step in an audit log that verifies as valid.
- A user without access gets 403 and the denial is audited.
- The stored object is unreadable ciphertext; tampering makes download and verification fail.
- All contract endpoints work and all checks pass.
