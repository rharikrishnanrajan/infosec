# Prompt: Build the Infosec frontend (Rust, Leptos)

Paste everything below into your AI coding tool with **`D:\Infosec`** open as the workspace, and work in **`D:\Infosec\frontend`** (DTOs go in `D:\Infosec\shared`). First read `docs/DESIGN.md` and `docs/API_CONTRACT.md`. Both were written for the earlier name "Infoveri": the design and API still apply, the app is now **Infosec**. Deployment is a separate prompt.

---

## Role and goal

You are a senior Rust frontend engineer. Build the **entire frontend of Infosec**, a secure document management web app, for desktop and mobile. It is written in Rust, compiled to WebAssembly, and calls only the Infosec backend.

## Sources of truth
1. `docs/API_CONTRACT.md` for requests and responses. Do not invent endpoints.
2. `docs/DESIGN.md` for colors, typography, spacing, components, motion and accessibility.
3. The screen specs below. Values in `[brackets]` are placeholders; real data comes from the API.

The logo goes in `frontend/assets/logo.png`; if missing, use a shield icon and tell me.

## Tech stack
- **Leptos** (latest stable 0.8.x, not a 0.9 pre-release), **client-side rendering**, with **leptos_router**, built with **Trunk**.
- `gloo-net` for HTTP, `gloo-storage` for `sessionStorage`, `web-sys` and `wasm-bindgen` for browser APIs.
- `serde` with DTOs from the **`shared`** crate. Do not duplicate request or response types.
- **Tailwind CSS** through Trunk's Tailwind asset, themed from `docs/DESIGN.md`.
- `leptos_icons` + `icondata` (Lucide set); Inter font self-hosted.
- `pulldown-cmark` for the legal pages, dropping all raw HTML events.
- No Supabase client, no JavaScript framework, no third-party scripts or CDNs.
- Check current versions and docs before adding a crate. Do not write Leptos APIs from memory (older versions differ a lot).

## Configuration
- API base URL is `/api`, overridable at build time with `API_BASE_URL` (`option_env!`). No secrets ever go into the frontend: everything in WASM is public.
- `Trunk.toml`: serve on port 5173 and proxy `/api` to `http://localhost:8081/api`.
- Never read `D:\Infosec\.env` from the frontend or its build.

## Structure
```
frontend/
  index.html  Trunk.toml  styles/  assets/
  src/ main.rs  app/ (router, layouts, guards)  api/  components/
       features/ (auth, legal, dashboard, cases, documents, search, approvals, shares,
                  audit, reports, retention, users, profile, notifications)
       lib/ (formatters, permissions)
```

## Layout and responsiveness

- **Desktop (768 px and up):** sidebar (248 px) plus top bar (breadcrumb "Infosec / Page" and the notification bell) plus content. Sidebar items, in order, with role-based visibility: Dashboard, Cases, Documents (sub-items Approvals and Shared with me), Search, Audit log, Reports, Retention, Users and roles; then the user block (initials avatar, name, role) with Profile and **Log out** at the bottom. Audit log and Reports show for ADMIN and AUDITOR only. Users and roles shows for ADMIN only. Active item: purple fill, cyan bar on the left.
- **Mobile (below 768 px):** top bar with logo and bell, and a bottom navigation (Dashboard, Cases, Documents, Search, Audit) plus a **More** sheet for everything else (Approvals, Shared with me, Reports, Retention, Users and roles, Profile, Terms, Privacy, Log out). Flex rows stack into one column, buttons stay inline and grow to share the row, stat cards go two per row, table header rows are hidden and each row becomes label and value pairs, inputs are full width, buttons are at least 44 px high.
- Test at 390 px, 768 px and 1440 px.

## Screen specs (build all 19)

Every list screen has loading skeletons, an empty state and an error state. Every screen has a mobile layout as described above. API calls are in `docs/API_CONTRACT.md`.

| # | Screen and route | Layout and content |
|---|---|---|
| 1 | **Loading** (shown during the session check) | Full-screen `#050505` with a soft purple radial glow. Centered logo icon (about 210 px desktop, 150 px mobile) with a slow pulse and a faint cyan glow. Under it "Info" in white and "sec" in cyan (46 px bold desktop, 34 px mobile), then "SECURE DOCUMENT MANAGEMENT" in small muted capitals with wide letter spacing. A 4 px progress bar (purple to cyan) that slides, the line "Verifying secure connection…" (`role="status"`), and a footer "Encrypted storage · SHA-256 verified · Every action audited". No animation under reduced motion. |
| 2 | **Login** `/login` | Desktop: two halves. Left: hero with a diagonal gradient from `#3B0A6B` to `#050505`, small cyan label INFOSEC, heading "Legal and investigation documents, protected end to end", a short paragraph, three feature lines (role-based access per case; SHA-256 integrity checks and digital signatures; hash-chained audit log). Right: a 400 px card titled "Sign in" with fields "Email or badge ID" and "Password" (show and hide toggle), a primary "Sign in" button, a "Forgot password?" link, the note "Access is logged and monitored.", and small links Terms and Privacy. Mobile: compact hero on top, the form below. Show server errors (invalid credentials, locked account) inline. |
| 3 | **Reset password** `/forgot-password`, `/reset-password?token=` | Centered logo and a 400 px card. Request: email field, "Send reset link", "Back to sign in". The page always shows the same confirmation message, whether or not the email exists. Reset: new password and confirm fields with a strength hint, "Set password". The same page sets the first password from an invite link. |
| 4 | **Accept terms** `/accept-terms` | Shown after login while `legalAccepted` is false. Centered card "Before you continue": a two-line summary, links to the Terms and the Privacy Policy (open in a new tab), a checkbox "I have read and agree to the Terms and Conditions and the Privacy Policy", a primary "Continue" button disabled until checked, and a "Log out" link. On Continue, call `POST /legal/accept` with the versions from `GET /legal/status`. The route guard sends every protected route here until accepted. |
| 5 | **Dashboard** `/` | Title and subtitle, a search input on the right. Four stat cards (Active cases, Documents, Pending approvals, Integrity checks): muted label above a 32 px number. Below, two columns: a "Recent documents" card (2/3 width) as a table of title, type and classification tag, and a "Recent activity" card (1/3 width) with short lines such as "[Officer] uploaded FR-118 v2". |
| 6 | **Cases** `/cases` | Header with "New case" button (hidden without permission). A filter row (text filter, status select). Table: Case no. (link), Title, Officer, Status, Classification tag. Server-side paging. |
| 7 | **Create case** `/cases/new` | A form card (2/3 width): case number, title, description (textarea), classification select, lead officer select (from `GET /users/lookup`), buttons "Create case" and "Cancel". A right card explains access: only the lead officer sees the case until members are added. Show a 409 duplicate case number on the field. |
| 8 | **Case details** `/cases/:id` | A "Back to cases" link, the case number as the title, a subtitle (officer, status, classification). Left card "Documents" with an "Upload document" button and a table: Title, Type, Version, short SHA-256 in monospace, Status pill (Verified, Signed, Pending approval). Right column: a "Case team" card (member rows with access level; add, change and remove for EDIT-level users) and a "Chain of custody" card with a short explanation and an "Export report" button. |
| 9 | **Upload document** `/documents/upload` | Left card (2/3): a dashed drop zone ("Drag a PDF, image or Word file here", "Choose file"), then case select, document type select, title, classification select, tags (comma separated), buttons "Upload" and "Cancel". Right card (1/3): "What happens on upload" (1. SHA-256 is calculated, 2. file is encrypted and stored in a private bucket, 3. version is recorded, 4. audit entry is written) and a checkbox "Sign this document with my digital key". Check file type and size on the client; show upload progress. |
| 10 | **Document details** `/documents/:id` | Back link to the case, title with a classification tag. Left (2/3): a preview card (about 300 px high; PDF or image from the download endpoint as a blob, otherwise a "Preview not available" message), a "Version history" card (Version, Uploaded by, Date, shortened hash), and comments. Right (1/3): an **Integrity** card (hash verified, signed by, "Verify again" button showing the result of the verify endpoint), a **Share** card (user select, access, "Access expires" select, Share button, list of active shares with Revoke), an **Approval** card (status and "Request approval"), and legal hold status. |
| 11 | **Search** `/search` | A large search input, filter buttons (Case, Type, Classification, Date), a result count, then result cards: title link, classification tag, "type · case" line, a snippet with the matched words emphasized (render the snippet safely; allow only the highlight tag). |
| 12 | **Approvals** `/approvals` | Buttons Pending, Approved, Rejected. Left (2/3): a table of Document, Case, Requested by, Date, and small Approve and Reject buttons (only for roles that may decide). Right (1/3): a "Review comment" textarea, required when rejecting. Confirm dialog on reject. |
| 13 | **Shared with me** `/shared` | Table: Document, Shared by, Access, Expires, Status pill (Active, or Expiring soon in amber). |
| 14 | **Audit log** `/audit` | Header. A banner "Audit chain verified: no tampering detected" in cyan on a dark teal fill with a "Re-verify now" button (from `GET /audit/verify`; if invalid, show a red banner naming the first broken entry). A filter row (User, Action, Case, Date range). A table: Time, User, Action, Document, short entry hash in monospace. |
| 15 | **Reports** `/reports` | Two by two cards: Audit report, Chain of custody, Integrity summary, Access report. Each has a short description, a period select and an "Export" button. Download results through the API. |
| 16 | **Retention and legal hold** `/retention` | Left card (2/3): "Retention policies" table (Policy, Applies to, Keep for) and an "Add policy" button (ADMIN). Right card (1/3): "Documents on legal hold" rows with a Release button (confirm dialog), a "Place document on hold" button (reason required), and the note that a document on hold cannot be deleted or archived. |
| 17 | **Users and roles** `/admin/users` | Header with "Invite user". Left (2/3): table (Name, Role, Department, Status) with inline role and status changes. Right (1/3): a list of the six roles with one-line descriptions. ADMIN only. |
| 18 | **Profile and security** `/profile` | Left column: "Account" card (name, email, role read-only) and "Change password" card. Right column: "Digital signing key" card (fingerprint in monospace, Active pill, "Rotate key", "Download public key"; the private key is never uploaded) and a "Require two-step verification" checkbox card. Links to Terms and Privacy at the bottom. |
| 19 | **Error pages** `/403`, `*` | A centered card with a large cyan code (403 or 404), a heading ("Access denied" or "Page not found"), one explanatory sentence ("This attempt has been logged." for 403) and two buttons (Request access or Dashboard; Dashboard or Search). |

**Also build:** the notification panel opened from the bell (list, mark as read, mark all as read), toasts, confirmation dialogs, empty states and skeleton loaders. They are not in the specs above, so base them on `docs/DESIGN.md` and keep them consistent.

## Legal pages
- The texts are in `D:\Infosec\legal\` (do not edit). Copy them into the build with Trunk `copy-file` assets so they are served from `/legal/`.
- Public routes `/terms` and `/privacy` render the Markdown with a table of contents, a "last updated" line and a print button, reachable without logging in.
- Link them from the login page, accept-terms screen, profile, mobile More sheet and a footer.

## Behavior rules

- **Auth:** keep the JWT in memory and mirror it in `sessionStorage` so a refresh keeps the session; never `localStorage`. Attach it in one shared HTTP client wrapper. On 401, clear the session and go to `/login` with a return path. On 403 with code `LEGAL_ACCEPTANCE_REQUIRED`, go to `/accept-terms`. On any other 403, show the Access denied page.
- **Route guards and permissions:** a `ProtectedRoute` component and a permissions module (rules taken from the `shared` crate) decide what each role (ADMIN, INVESTIGATING_OFFICER, PROSECUTOR, COURT_CLERK, FORENSIC_ANALYST, AUDITOR) sees. Hide actions a role cannot use, but never rely on this for security; the server enforces access.
- **Roles:** only PROSECUTOR, COURT_CLERK and ADMIN see Approve and Reject. Case member levels (VIEW, COMMENT, UPLOAD, EDIT) decide who sees upload, edit and team buttons.
- **Tags and pills:** classification tags (Secret, Confidential, Public) and status pills use the colors and dot from `docs/DESIGN.md`. Color is never the only signal.
- **Hashes** are shown shortened (`a3f9…c21e`) in monospace with a "copy full hash" action.
- **Upload:** drag and drop plus file picker, client check of type (PDF, JPEG, PNG, TXT, DOC, DOCX) and size (max 49 MiB), progress bar, clear success and error messages. The optional "sign with my key" step uses the Web Crypto API (through `web-sys`, ECDSA P-256) to sign the SHA-256 hash with a private key the user supplies from a file; that key is **never sent to the server and never stored by the app**. If this is too large for a first version, build the UI, leave a clearly marked TODO, and tell me.
- **Download and preview:** through the backend endpoint with the JWT, fetched as a blob. The backend returns the decrypted original file. Never show storage paths or keys, and revoke blob URLs after use.
- **Tables:** server-side paging and sorting, debounced filters, filters kept in URL query parameters.
- **Forms:** inline validation tied to fields, submit disabled while saving, input kept on server errors.
- **Safe rendering:** never use `inner_html` for user data. Render the search snippet by splitting on the highlight tag and emitting text nodes and `<mark>` elements.
- **Dates and sizes:** shown in the user's locale and time zone.

## Accessibility and quality
- Visible labels, visible keyboard focus, `aria-label` on icon buttons, modals that trap focus and close with Escape, `role="status"` on loading, respect reduced motion.
- No browser console errors. Lighthouse accessibility 90+ on main screens.
- Keep the release WASM small (`opt-level = "z"`, LTO, `wasm-opt`) and report its compressed size.
- Tests: native unit tests for formatters, permissions and validation; `wasm-bindgen-test` for the legal gate, route guards and upload validation.
- For work before the backend is ready, a `mock` Cargo feature may return sample data. It must be off in release builds.
- `frontend/README.md`: install (`rustup target add wasm32-unknown-unknown`, `cargo install trunk --locked`), run, test, build, structure.

## Order of work
1. Trunk project, Tailwind theme, router, API client, auth context.
2. Shared components with a debug-only preview page.
3. Desktop shell, mobile shell, auth layout, loading screen.
4. Login, reset password, accept terms, legal pages, error pages, profile.
5. Dashboard, cases, create case, case details.
6. Upload, document details, search, shared with me, approvals.
7. Audit log, reports, retention, users and roles.
8. Notifications, toasts, dialogs, empty and loading states.
9. Tests, accessibility pass, README.

After each step run `cargo fmt --check`, `cargo clippy --target wasm32-unknown-unknown -p frontend -- -D warnings`, `cargo test` and `trunk build --release`, check at 390 px and 1440 px, and summarize. Stop and ask if the contract does not match.

## Done when
- All 19 screens match the specs at 390 px, 768 px and 1440 px.
- With the real backend I can log in, accept terms, create a case, upload a document, see its hash, search, request and decide an approval, share, verify integrity and see it all in the audit log.
- Role-based visibility works, and `/terms` and `/privacy` work when logged out.
- All checks pass.
