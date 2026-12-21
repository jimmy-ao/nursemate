# nursemate
NurseMate: your shift's best mate. A nurse-friendly app for managing patients and their care: care plans, medications, vitals and shift handovers in one place. Less paperwork, more patient time. Checkmate, chaos.

**Demo data only.** The app is being built and must not hold real patient data.

## Run it locally

You need Docker, Rust, Node.js 22 or later and Xcode 27.

1. Copy `.env.example` to `.env` and choose your own passwords.
2. Start the database and the local photo storage (a private S3 stand-in): `docker compose up -d --wait`
3. Start the API from `backend/`:

   ```bash
   set -a; . ../.env; set +a
   cargo run --bin seed-demo
   cargo run
   ```

4. Open `ios/NurseMate.xcodeproj` and run the `NurseMate` scheme in a simulator. Sign in as `camille.demo@example.com` with the `DEMO_PASSWORD` from your `.env`.
5. For the website, from `frontend/`: `npm ci`, then `npm run dev`

The project guide is in [`CLAUDE.md`](CLAUDE.md), the features in [`docs/features.md`](docs/features.md) and the infrastructure notes in [`iac/README.md`](iac/README.md).
