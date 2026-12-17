# Handoff

The state of this repo for whoever works on it next, human or agent. Rewrite this file at the end of every working session; do not append a diary. Keep it under one screen.

Last updated: 2026-12-07 (launch: B1, B2, B4 and B6 done)

## Status

Owner account: OlyraCreations (`294754306+OlyraCreations@users.noreply.github.com`). Every commit uses this identity, with no AI co-author lines, and merges are done locally (`docs/standards/11-wave-launch.md`, Part A).

Current milestone: M4 Wave-ready done on branch `m4-wave-ready`; M0 and M1 merged into `main`, both apps' M2 and M3 merged in their repos.
Open issues: 10 here (#3 to #12), 25 across CuraFund, every one with editable files, testable acceptance criteria and a `complexity:` label. `docs/THREAT_MODEL.md` links its open items to them.
On 2026-12-04 a real Android phone enrolled, was funded, approved claim 15 and withdrew on these testnet contracts.
Contracts unchanged since M1: 93 tests, testnet ids in `deployments/testnet.json`.

## Done in the last session

- Issue standard and task form updated from Drips' "Creating Meaningful Issues" guide (Trivial, Medium and High complexity; what a pull request must include).
- `docs/THREAT_MODEL.md` (T1 to T15) and links to it from `SECURITY.md` and the README.
- The issues above, created on GitHub with `complexity: trivial | medium | high` labels.

## In progress

- Nothing.

## Next step

Repo upkeep, spread out so the history grows steadily: security checks (Dependabot, dependency review, ClamAV scan) were added on 2026-12-17. Week of 2026-12-21: add a release workflow and tag `v0.1.0` (branch `chore/release-workflow`). Week of 2026-12-28: add `roadmap.md` (branch `docs/roadmap`). The release branch is prepared locally; before tagging, rename `## [Unreleased]` in CHANGELOG.md to `## [0.1.0] - <date>`, because the release workflow takes its notes from that section. The roadmap is written that week from the open issues.

Next: launch. Run Part B of `docs/standards/11-wave-launch.md` across the three CuraFund repos, in order, without waiting to be asked. Known gaps on 2026-12-04:

1. **B1 done** on 2026-12-06: the rewritten history (backups in `wave-orgs/curafund/history-backup-2026-12-04/`) was force-pushed by the owner; GitHub's contributors list shows only OlyraCreations on all four repos.
2. **B2 done** on 2026-12-04: every merged branch deleted locally and on GitHub; `git ls-remote --heads origin` lists only `main`.
3. **B4 done** on 2026-12-07: clinic web live at https://curafund-clinic-web.vercel.app and the patient web build at https://curafund-patient-app.vercel.app, both on the owner's Vercel team `olyracreations`, linked from the READMEs. Deploy from the CLI with `npx vercel deploy --prod --scope olyracreations`: Vercel could not connect to the `curafund` GitHub org, so pushes do not deploy. The patient build copies `.env.example` (public testnet values) at build time. Owner decision 2026-12-07: the patient web preview stays live without the per-screen warning until a contributor does patient-app#13.
4. **B6 done** on 2026-12-06: the threat model (assets, actors, trust assumptions, attacks, open items T1 to T15 linked to issues) now lives at `docs/THREAT_MODEL.md`, linked from `SECURITY.md` and the README.
5. **B5, B7, B8.** Check the live sites, metadata and CI, then run the drips-wave-readiness skill on every repo until each is READY.
6. **B11 and B12.** Write `wave-orgs/curafund/drips-application-answers.txt`; the owner (OlyraCreations) then applies.

## Open questions

- None blocking. The four threats that needed the owner (T5, T7, T8, T11) were decided on 2026-12-01, and patient keys stay on the phone (patient-app decision, M3); see `docs/DECISIONS.md`.

## Things that will bite you

- On Windows, always set `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-gnu` before `cargo`, `rustup` or `stellar` in this folder; otherwise rustup downloads the MSVC toolchain, which cannot link here.
- `.cargo/config.toml` adds a linker flag for Windows GNU only; setting other `RUSTFLAGS` rebuilds every host crate (over ten minutes, about 2 GB in `target/`). Drive C: is nearly full.
- The visit script mints test USDC with the `curafund-usdc-issuer` identity, so it only works with a deployment made by `deploy-testnet.sh` on this machine's Stellar CLI keys (or one that copies them).
- `cargo audit` ignores two advisories that only reach the test host; re-check both at every soroban-sdk upgrade.

## Do not change without asking

- The repo and organization names.
- Error codes and event fields in `SPEC.md` once a version is tagged.
