# Contributing to OpenMedia

Read [AGENTS.md](AGENTS.md) first. It applies to humans and AI agents alike.

1. Read the relevant [wiki](docs/wiki/index.md) page before changing code.
2. Branch from `origin/main` (ideally in a git worktree under `.worktrees/`). Never commit to `main`.
3. Use conventional-commit prefixes (`feat(engine):`, `fix(ai):`, `docs(wiki):`).
4. All checks must pass before opening a PR:

```bash
yarn verify   # ts:check, lint, format:check, test, cargo fmt, clippy -D warnings, cargo test
```

5. Add a `CHANGELOG.md` entry; update the wiki if behavior or architecture changes.
6. Never commit secrets, and scrub personal data from fixtures.

## Adding a recipe

**In the app (everyone):** Settings > Recipe library > Share on GitHub. You sign in with a free GitHub account, the OpenMedia Worker opens a pull request for you, and the recipe is available in the next update after review and approval.

**By hand (developers):** add `recipes/community/<name>.json` (id `market.<name>`, never `market.official.*`) and open a pull request. The recipe must pass the validator (CI runs `.github/workflows/recipes.yml`); it needs `tags`, a `meta.summary` of up to 140 characters and a `meta.homepage` its own `match` patterns cover. Reviewers check that it does what the summary says, that the sites and selectors are reasonable, that no security UI (login, payment, warnings) is hidden, and that any script does only what the summary says and never sends data anywhere: the [script policy](docs/wiki/script-policy.md) does not apply to bundled recipes, so the review is the control. Community recipes may not carry `sponsorBlock` or `dislikeCount`. Official recipes (`recipes/official/`) also need DOM fixtures in `recipes/fixtures/<site>/`.

## Adding a collector

**In the app:** preview the collector you wrote or accepted, then choose Share on GitHub. The Worker receives only that collector definition—not readings, history, profile data or credentials—and opens a reviewable pull request.

**By hand:** add `collectors/community/<slug>.json` with id `market.<slug>`, a `meta.summary` (1–140 plain characters) and an HTTPS `meta.homepage`. HTTP collectors also require a scrubbed response fixture at `collectors/fixtures/<slug>.json`; page collectors do not, but must set a concrete public HTTPS `source.url` covered by a `source.match` pattern. Optional widgets must reference an extracted field, use a supported placement and valid `on` patterns, and set `crossHost: true` to display outside the source hosts. The collector must pass `.github/workflows/collectors.yml`. Reviewers check that it reads only the values its summary describes, every contacted host is appropriate, and no script sends data anywhere or exposes sensitive data. Shared submissions cannot include scripts; a maintainer may review a directly opened PR containing one.

## Adding a dashboard

**In the app:** preview a local dashboard and choose **Share dashboard**. The preview is exactly the dashboard definition sent to the Worker; collected readings, history and profile data are never included. The Worker opens a reviewable pull request.

**By hand:** add `dashboards/community/<slug>.json` with a non-official `market.<slug>` id, a non-empty `meta.summary` (up to 140 characters) and an HTTPS `meta.homepage`. It must pass `.github/workflows/dashboards.yml`. Reviewers check that it displays only data from its listed collectors, has no external references or executable behavior, and uses accessible text and labels.

## License

By contributing you agree your contributions are licensed under [MPL-2.0](LICENSE). Each source file is covered by the license via the repository `LICENSE`; no per-file header is required.
