# Prompt: Infosec deployment (Docker, Kubernetes, Jenkins) for Rust

Paste everything below into your AI coding tool with **`D:\Infosec`** open. Run it after prompts 01 and 02 produce working code.

---

## Role and goal
You are a senior DevOps engineer. Build Dockerfiles, Kubernetes manifests and a backend Jenkinsfile, all under `deploy/`. Do not change application behavior.

## Layout
```
D:\Infosec\
  Cargo.toml  Cargo.lock  rust-toolchain.toml   (workspace)
  shared\  backend\  frontend\  docs\  legal\  prompts\  sql\
  .env            real secrets: NEVER open, print, copy or commit
  .env.example  .gitignore  .gitattributes  .editorconfig  .dockerignore  README.md  docker-compose.yml
  deploy\
    docker\   backend.Dockerfile(.dockerignore)  frontend.Dockerfile(.dockerignore)  nginx.conf
    k8s\      base\  overlays\prod\   (Kustomize)
    jenkins\  Jenkinsfile.backend
    scripts\  dev.ps1  build-all.ps1  create-secrets.ps1  create-secrets.sh  deploy-frontend.sh
```
Images build with the **repository root** as context, because both need the workspace and `shared/`.

## Step 0: inspect first
Report crate and toolchain versions, health endpoints, the variables the backend reads (compare with `.env.example`), contract mismatches, blockers (hardcoded `localhost`, secrets in files) and any secret tracked by Git.

## Part A: hygiene
`.gitignore` (`target/`, `frontend/dist/`, `.env`, `.env.*` except examples, Kubernetes secret files, kubeconfig, IDE and log files), `.gitattributes` (LF for `*.sh`, `Jenkinsfile*`, `*.yaml`), `.editorconfig`, root `README.md`.

## Part B: local development
`docker-compose.yml` with `backend` (8081, `env_file: .env`, tmpfs `/tmp` of at least 256 MB) and `frontend` (8082:8080). No database container. `dev.ps1` runs `cargo run -p backend` and `trunk serve` (from `frontend`). `build-all.ps1` runs fmt, clippy, test and release builds.

## Part C: Docker
**Backend:** multi-stage. Build on a pinned official `rust` image (same version as `rust-toolchain.toml`), cache dependencies (`cargo-chef` or BuildKit cache mounts), `cargo build --release --locked -p backend`. Runtime on a pinned minimal image (distroless `cc` or debian slim) with CA certificates, non-root, port 8080, read-only root filesystem compatible.

**Frontend:** build stage installs pinned `trunk` and the `wasm32-unknown-unknown` target, copies `shared/`, `frontend/`, `legal/`, runs `trunk build --release`. Runtime: pinned `nginxinc/nginx-unprivileged` on 8080.

**nginx.conf:** fallback to `index.html`; long cache for hashed assets, none for `index.html`; correct `application/wasm` type; gzip; `/healthz`; security headers. **CSP:** `script-src 'self' 'wasm-unsafe-eval'` with no `unsafe-inline` or `unsafe-eval`. Trunk emits an inline startup script, so calculate its SHA-256 during the image build and add that hash to the CSP. Test that the app actually loads.

No secrets in images, build args or layers. Pinned tags, no `latest`. Report image sizes.

## Part D: Kubernetes (Kustomize)
- Namespace `webapps`; EKS cluster `EKS-1`, `us-east-1`, `t3.medium` nodes. These come from my earlier project: **confirm them with me**.
- `infosec-backend`: 2 replicas, `maxUnavailable: 0`, readiness `/health/ready`, liveness `/health/live`, requests 100m/128Mi, limits 1 CPU/512Mi, non-root, no privilege escalation, drop all capabilities, read-only root with `emptyDir` `/tmp` (256Mi+), Service, HPA 2 to 4, PodDisruptionBudget, Prometheus scrape of `/metrics` (never exposed through the ingress).
- `infosec-frontend`: 2 replicas, probe `/healthz`, same hardening.
- ALB Ingress: `/api` to backend, `/` to frontend, HTTPS with an ACM certificate placeholder, HTTP redirect.
- ConfigMap `infosec-config`: non-secret values only. Secret `infosec-secrets` (`DATABASE_URL`, `SUPABASE_SECRET_KEY`, `JWT_SECRET`, `FILE_ENCRYPTION_KEY_*`, `SMTP_USERNAME`, `SMTP_PASSWORD`): commit only an empty example. The create-secrets scripts read `.env` by an explicit allow-list and never print values.
- Optional NetworkPolicy allowing egress 443, 5432 (Supabase pooler) and 587 (SMTP).
- Validate with `kubectl kustomize` and a client dry run.

## Part E: Jenkins (backend only)
`deploy/jenkins/Jenkinsfile.backend`, triggered by the GitLab webhook when `backend/**`, `shared/**`, `Cargo.*`, `rust-toolchain.toml`, `deploy/docker/backend.*`, `deploy/k8s/**` or the Jenkinsfile change.

Variables: `REGISTRY`, `IMAGE_NAME=infosec-backend`, `K8S_NAMESPACE`, `AWS_REGION`, `EKS_CLUSTER`, `SONAR_PROJECT_KEY`. Tag `${BUILD_NUMBER}-${shortCommit}`.

Stages: checkout; `cargo fmt --check`; `cargo clippy -p backend -p shared --all-targets -- -D warnings`; `cargo test -p backend -p shared`; `cargo audit` and `cargo deny check`; SonarQube with Clippy report import (check what the installed SonarQube version supports, and ask if it cannot analyze Rust); Docker build; Trivy (fail on HIGH/CRITICAL); push; deploy on `main` with `kubectl rollout status` and undo on failure; smoke test; Slack notify (`slack-token`); clean up.

Use `withCredentials`, never echo secrets, scoped IAM (not AdministratorAccess), and never give Jenkins the encryption keys. The frontend is deployed manually with `deploy-frontend.sh`; no frontend pipeline.

## Part F: `docs/DEPLOYMENT.md`
Architecture, prerequisites, cluster setup, first and normal deployment, rollback, logs and metrics, common errors, security checklist (key backup, IAM, closed ports, HTTPS), cost.

## Rules and done when
Stop after each part with results and my manual steps. Use placeholders for unknown values and list them. Done when `docker compose up --build` runs and I can log in, both images run as non-root and pass health checks, manifests validate, the Jenkinsfile runs the backend flow, and no secret is in any tracked file, image or log.
