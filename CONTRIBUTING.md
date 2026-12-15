# Contributing to OpenMedia

Read [AGENTS.md](AGENTS.md) first. It applies to humans and AI agents alike.

1. Read the relevant [wiki](docs/wiki/index.md) page before changing code.
2. Branch from `origin/main` (ideally in a git worktree under `.worktrees/`). Never commit to `main`.
3. Use conventional-commit prefixes (`feat(engine):`, `fix(ai):`, `docs(wiki):`).
4. All checks must pass before opening a PR:

```bash
yarn verify   # ts:check, lint, format:check, suffix:check, test, cargo fmt, clippy -D warnings, cargo test
```

5. Add a `CHANGELOG.md` entry; update the wiki if behavior or architecture changes.
6. Never commit secrets, and scrub personal data from fixtures.

## Adding a recipe

**In the app (everyone):** Settings > Recipe library > Share on GitHub. You sign in with a free GitHub account, the OpenMedia Worker opens a pull request for you, and the recipe is available in the next update after review and approval.

**By hand (developers):** add `recipes/community/<name>.json` (id `market.<name>`, never `market.official.*`) and open a pull request. The recipe must pass the validator (CI runs `.github/workflows/recipes.yml`); it needs `tags`, a `meta.summary` of up to 140 characters and a `meta.homepage` its own `match` patterns cover. Reviewers check that it does what the summary says, that the sites and selectors are reasonable, that no security UI (login, payment, warnings) is hidden, and that any script does only what the summary says and never sends data anywhere: the [script policy](docs/wiki/script-policy.md) does not apply to bundled recipes, so the review is the control. Community recipes may not carry `sponsorBlock` or `dislikeCount`. Official recipes (`recipes/official/`) also need DOM fixtures in `recipes/fixtures/<site>/`.

## Adding a collector

A collector is a data file (schema 2, [format](docs/wiki/collectors.md#format-schema-2)) that reads a site or API on a schedule while the app is open and shows what it finds as a dashboard and phone widgets. Everyone gets the ones in this repository with the next update of the app.

**In the app:** open the assistant bar in Chat mode (Pro) or tap _Create with the assistant_, describe what you want to track, accept the proposal, then choose **Share on GitHub** on the collector. The share Worker receives only that collector definition, never readings, history, profile data or credentials, validates it with the same rules as the app, and opens a reviewable pull request.

**By hand:** add `collectors/community/<slug>.json` with id `market.<slug>`, a `meta.summary` (1 to 140 plain characters) and an HTTPS `meta.homepage`. Study `collectors/official/nanotek-lk.json` and `docs/wiki/collector-playbook.md`. A good collector has a dashboard of 3 to 5 pages and 2 to 4 widgets. Add a scrubbed copy of one or two real pages it reads under `collectors/fixtures/<slug>/` (no personal content, no phone numbers or emails) and a test beside `src-tauri/src/collectors/tests/nanotek.rs` that runs the collector against them. The collector must pass `.github/workflows/collectors.yml`; locally: `cargo test --manifest-path src-tauri/Cargo.toml --lib collectors::`.

Reviewers check that it reads only what its summary describes, that every contacted host is appropriate and the request budget is polite (400 ms or more between requests, a tight `maxRequests`, an interval no shorter than the data changes), that no sensitive value is left unmarked, and that it works from a fresh install (no login required unless it declares a rendered read).

## License

By contributing you agree your contributions are licensed under [MPL-2.0](LICENSE). Each source file is covered by the license via the repository `LICENSE`; no per-file header is required.
