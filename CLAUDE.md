# CLAUDE.md

## Overview

NurseMate is a nurse-friendly app for managing patients and their care: care plans, medications, vitals and shift handovers in one place. Its users are ward nurses working shifts, mainly on iPhone and iPad.

## Stack and layout (PROPOSAL, not yet decided)

> Nothing below is built yet. This is a proposed stack. Update this section once the stack is confirmed, and remove this note.

| Folder      | Part         | Proposed stack |
|-------------|--------------|----------------|
| `ios/`      | iOS app      | Swift, SwiftUI, Xcode project, Swift Package Manager, XCTest |
| `backend/`  | API          | TypeScript, Node.js LTS, Fastify, PostgreSQL, Prisma, Vitest |
| `frontend/` | Web frontend | TypeScript, Next.js, React. Hosts the support and privacy policy pages the App Store listing needs, plus any web admin |
| `infra/`    | Infrastructure | Terraform (the repo `.gitignore` already covers Terraform state) |

## Commands (proposed, fill in as each part is set up)

- **iOS:** build `xcodebuild -scheme NurseMate build`, test `xcodebuild test -scheme NurseMate -destination 'platform=iOS Simulator,name=iPhone 16'`, lint `swiftlint`
- **Backend:** from `backend/`: `npm ci`, `npm run dev`, `npm test`, `npm run lint`
- **Frontend:** from `frontend/`: `npm ci`, `npm run dev`, `npm run build`, `npm test`, `npm run lint`
- **Infra:** from `infra/`: `terraform fmt -check`, `terraform validate`, `terraform plan`. Never run `terraform apply` without the owner's go ahead.

## Conventions

- Swift: follow the Swift API Design Guidelines; types `UpperCamelCase`, everything else `lowerCamelCase`; one main type per file.
- TypeScript: strict mode, ESLint and Prettier; `camelCase` for values, `PascalCase` for types and React components; files in `kebab-case`.
- Keep each part self-contained in its folder. Shared API contracts live in the backend (for example an OpenAPI spec) and clients follow them.
- Branches: `feature/<short-name>`, `fix/<short-name>`, or `claude/<topic>` for Claude's work. Never push straight to `main`.
- Pull requests: small and focused, one change per PR, with a short summary and how it was tested. Tests and lint must pass before merge.

## Guardrails

- **Demo data only.** Never commit, log, seed or paste real patient data or any real personal health information. Use clearly fake names and records in fixtures, seeds, screenshots and tests.
- **Never commit secrets:** no API keys, certificates, provisioning profiles, `.env` files, `.tfvars` or signing credentials. Use environment variables or a secrets manager.
- Do not log patient fields (names, dates of birth, medications, vitals) in app or server logs.
- Do not change production infrastructure, App Store Connect settings or release builds without the owner's explicit approval.
