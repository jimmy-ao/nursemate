# Nurse Mate application

## Overview

NurseMate is a nurse-friendly app for self-employed (independent) nurses who care for patients at home. It manages patients, their treatments, the nurse team and the schedule of home visits in one place. Its users are independent nurses, working alone or in a group that shares patients, mainly on iPhone.

## Features

The full spec, with entities and fields, is in [`docs/features.md`](docs/features.md). Keep it up to date when features change.

- **Patients:** first name, last name, birth date, home address (where care is given), structured health information (allergies, conditions, medications, general practitioner, emergency contact).
- **Treatments:** type, duration, action to perform (per patient, with a schedule).
- **Nurses:** first name, last name, phone number, email, location.
- **Cares:** a scheduled session of care; it must have a start, an end (after the start) and a treatment.
- **Group calendar:** all care for all nurses.
- **Personal calendar:** all care for the signed-in nurse.
- In both calendars, the first day and the last day of a care are visually distinct from the days in between.
- **Prescriptions:** photo of the prescription, stored in a private, encrypted S3 bucket via pre-signed URLs.
- **Medical handover:** notes between nurses of the same practice on what was done and what to watch.
- **Roles:** nurses only, no coordinator or admin. Nurses create and assign cares themselves.

Patient health information, home addresses, prescription photos and handover notes are sensitive personal data. Encrypt it, log every access to it, and never put it in logs, analytics or iCloud.

## Architecture principles (mandatory)

Every design and code change must follow these five principles. If a request conflicts with one of them, say so and propose an option that complies.

1. **Secure by design**
   - Least privilege everywhere: scoped IAM roles per service, no wildcard permissions, no long-lived access keys.
   - Encrypt data in transit (TLS 1.2+ only) and at rest (KMS-managed keys for databases, S3 and backups).
   - Authenticate and authorize every API request on the server; never trust the client. Validate all input.
   - Secrets live in AWS Secrets Manager or SSM Parameter Store, never in code, config files or the app bundle.
   - Keep audit logs of who accessed or changed patient records, without writing patient fields into logs.
   - Keep dependencies current and scanned (`cargo audit`, `npm audit`, Dependabot); threat-model new features that touch patient data.
2. **AWS Well-Architected Framework**: design and review against all six pillars.
   - Operational excellence: everything as code (Terraform), automated CI/CD, runbooks, structured logs and metrics.
   - Security: as above, plus WAF, private subnets for data stores, and GuardDuty and CloudTrail turned on.
   - Reliability: Multi-AZ for the database, automated backups with tested restores, health checks and retries with backoff.
   - Performance efficiency: right-size compute, cache static assets at CloudFront, measure before optimizing.
   - Cost optimization: tag every resource, set budgets and alerts, prefer managed and serverless where it fits.
   - Sustainability: scale to demand and remove idle resources.
3. **Apple App Store Review Guidelines** (check the current version before each release)
   - A privacy policy URL, linked in App Store Connect and inside the app (served by the frontend).
   - Accurate App Privacy details ("nutrition labels") and a privacy manifest (`PrivacyInfo.xcprivacy`) covering the app and its SDKs.
   - If users can create an account, they must be able to delete it from inside the app.
   - If third-party or social login is offered, offer Sign in with Apple or another privacy-focused equivalent as the guidelines require.
   - Health and patient data: never use it for advertising or data mining, never sell it, and do not store personal health information in iCloud. Medical apps must be accurate and clear about their limits.
   - Ask for permissions (camera, notifications and so on) only when needed, with clear purpose strings. A complete, working build with demo credentials for App Review.
4. **Best practices**
   - Small, tested, reviewed changes; CI runs build, tests, lint and security scans on every pull request.
   - Follow each language's idioms (see Conventions), document public APIs and keep an OpenAPI spec for the backend.
   - Accessibility: support Dynamic Type, VoiceOver and sufficient contrast in the iOS app and the web frontend.
   - Treat health data with healthcare-grade care and check which regulations apply where the app ships (for example HIPAA in the US or GDPR in the EU) before handling real data.
5. **French health regulations and professional rules** (the product targets French independent nurses, "infirmiers libéraux"). Check the official sources before each design decision and release: they change often.
   - **Phase rule: these are production gates, not build-phase requirements.** During the current build phase, with demo data only, you do not need the HDS addendum, the DPIA, Pro Santé Connect, INS or MSSanté, and simple sign-in is fine. Still design so they can be added without a rewrite (for example keep auth behind an interface ready for OIDC, and keep data in eu-west-1 from the start). Before **any production use or any real patient data**, every item below must be done and checked against the official sources.
   - **HDS hosting (Code de la santé publique, art. L.1111-8):** all personal health data is hosted only by a certified HDS host, under the current HDS referential (v2). AWS is HDS v2 certified; use **eu-west-1 (Ireland)** for all health data, with cross-region backup copies in **eu-north-1 (Stockholm)**, and keep every copy inside the EEA. These are the only EU regions the Archnops organization allows (Control Tower region guardrail, decided 2026-12-21); before any real data, confirm in AWS Artifact that the current HDS v2 certificate covers both. Sign the AWS HDS addendum and DPA before any real data. CloudFront and other global services must never cache or carry health data, only the static frontend.
   - **GDPR and CNIL:** health data is a special category (art. 9). Do a DPIA (AIPD) before launch, keep a record of processing, collect only what is needed, follow the CNIL guidance for health professionals' practices (including retention periods), and support access, correction and deletion requests. Name a DPO if required.
   - **Medical secrecy (art. L.1110-4):** only the nurses caring for a patient may see their data, sharing within the practice follows the rules for a care team, and every access is traced.
   - **ANS frameworks (Agence du Numérique en Santé):** follow the PGSSI-S security policy, use **Pro Santé Connect (e-CPS)** to authenticate health professionals, use the **INS** (Identité Nationale de Santé) and identity-vigilance rules (RNIV) for patient identity once integrated, and check eligibility for Ségur or other ANS referencing.
   - **Nursing practice rules:** respect the nurses' code of ethics (art. R.4312-1 and following) and the scope of practice: nurses carry out care on a medical prescription, so a treatment must be traceable to its prescription. Keep the nursing care record (dossier de soins) complete, dated and attributed; never let records be silently edited (corrections are new entries). Treatment types can later map to the NGAP nomenclature for billing.
   - **Messaging and e-prescriptions:** any exchange of health data with professionals outside the practice uses MSSanté. Plan support for the e-prescription (ordonnance numérique) alongside photos of paper prescriptions.

## Architecture diagrams (mandatory)

- Every change to the architecture (adding, removing or reconnecting an AWS service, a component or a data flow) must update the architecture diagram in the same change.
- Diagrams live in `docs/`. The main one is `docs/architecture/architecture.py` (diagram as code), rendered to `docs/architecture/architecture.png`. Commit both.
- Diagrams must use the official AWS service icons. Use the Python [`diagrams`](https://diagrams.mingrammer.com/) library (`diagrams.aws.*` nodes), which ships them.
- Regenerate with: `cd docs/architecture && uv run architecture.py` (needs Graphviz: `brew install graphviz`). The script declares its `diagrams` dependency inline, so uv installs it automatically.
- Label anything not yet decided as "(proposed)" in the diagram.

## Stack

- **Frontend hosting (AWS):** CloudFront, S3, Route 53, ACM, WAF. The frontend is served as static files from S3 behind CloudFront, with the domain in Route 53, TLS certificates from ACM and WAF in front of CloudFront.
- **Frontend framework:** React with TypeScript, built as a static single-page app (built with Vite; output in `frontend/dist/`, uploaded to S3).
- **Backend language:** Rust (stable toolchain, Cargo).

## Layout

> Being built in slices: foundations (sign-in, nurses, groups, audit log) come first. See `README.md` to run the app locally.

| Folder      | Part         | Stack |
|-------------|--------------|----------------|
| `ios/`      | iOS app      | Swift, SwiftUI, Xcode project, Swift Package Manager, XCTest |
| `backend/`  | API          | Rust with Axum on Tokio, PostgreSQL via SQLx, Serde, `tracing` for logs, `cargo test` |
| `frontend/` | Web frontend | React + TypeScript, built with Vite, React Router, Vitest and React Testing Library. Hosts the support and privacy policy pages the App Store listing needs, plus any web admin |
| `iac/`      | Infrastructure as code | Terraform (the repo `.gitignore` already covers Terraform state), including the AWS frontend hosting |
| `docs/`     | Documentation | Architecture diagrams (AWS icons) and other docs |

## Commands

- **iOS:** from `ios/`, with the project generated by `xcodegen` from `project.yml`: build `xcodebuild -scheme NurseMate build`, test `xcodebuild test -scheme NurseMate -destination 'platform=iOS Simulator,name=iPhone 17'`, lint `swiftlint`
- **Backend:** from `backend/`: `cargo build`, `cargo run`, `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`. Tests need the local database (`docker compose up -d --wait`) and `DATABASE_URL`. After an API change: `cargo run --bin openapi > openapi.json`. Container image for Lambda: `docker build --platform linux/arm64 -t nursemate-api .`
- **Frontend:** from `frontend/`: `npm ci`, `npm run dev`, `npm run build` (static files in `dist/`), `npm test`, `npm run lint`
- **IaC:** from `iac/`: `terraform fmt -check -recursive`, `terraform validate`, `uvx checkov -d . --config-file .checkov.yaml`, `terraform plan`. Never run `terraform apply` without the owner's go ahead.

## Conventions

- Swift: follow the Swift API Design Guidelines; types `UpperCamelCase`, everything else `lowerCamelCase`; one main type per file.
- Rust: `rustfmt` defaults and no `clippy` warnings; `snake_case` for functions, variables and modules, `UpperCamelCase` for types and traits; no `unwrap()` or `expect()` in request-handling code, return errors instead.
- Python: always use [uv](https://docs.astral.sh/uv/), never `pip`, `pip install` or a bare `python`. Run scripts with `uv run`, add dependencies with `uv add` (or inline script metadata for one-off scripts), and use `uvx` for Python CLI tools.
- TypeScript: strict mode, ESLint and Prettier; `camelCase` for values, `PascalCase` for types and React components; files in `kebab-case`.
- Keep each part self-contained in its folder. Shared API contracts live in the backend (for example an OpenAPI spec) and clients follow them.
- Branches: `feature/<short-name>`, `fix/<short-name>`, or `claude/<topic>` for Claude's work. Never push straight to `main`.
- Pull requests: small and focused, one change per PR, with a short summary and how it was tested. Tests and lint must pass before merge.

## Guardrails

- **Demo data only.** Never commit, log, seed or paste real patient data or any real personal health information. Use clearly fake names and records in fixtures, seeds, screenshots and tests.
- **Never commit secrets:** no API keys, certificates, provisioning profiles, `.env` files, `.tfvars` or signing credentials. Use environment variables or a secrets manager.
- Do not log patient fields (names, dates of birth, medications, vitals) in app or server logs.
- **All AWS infrastructure is created and changed through Terraform in `iac/`.** Never create or edit AWS resources in the console, with the AWS CLI or SDKs, or through an AWS MCP server; use those only to read. This includes the bucket that holds the Terraform state.
- Do not change production infrastructure, App Store Connect settings or release builds without the owner's explicit approval.
