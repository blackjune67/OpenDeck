# Contributing to OpenDeck

Thanks for helping. This page explains where changes go and what to check before opening a pull request.
한국어 요약은 아래에 있습니다.

## Branches

| Branch | Purpose |
| --- | --- |
| `main` | Released code. Homebrew and DMG builds come from its version tags. |
| `develop` | Integration branch. **Open pull requests against `develop`.** |
| `feat/*`, `fix/*`, `chore/*`, `docs/*` | One change per branch, created from `develop`. |
| `hotfix/*` | Maintainers only: urgent fixes to a release, created from `main`. |

1. Fork the repository and create a branch from `develop`, for example `fix/knob-label-overflow`.
2. Keep one change per pull request. Link the issue in the description (`Refs #123`).
3. Open the pull request against `develop`, not `main`.

## Before you open a pull request

```sh
cargo fmt --check
cargo clippy --all-targets
cargo test --locked
(cd dashboard_ui && npm ci && npm test)
```

- If you changed anything in `dashboard_ui/`, rebuild the bundle and commit `dashboard_dist/` with your change:
  `(cd dashboard_ui && npm run build)`. Don't edit `dashboard_dist/` by hand.
- Changes to deck input or layout must work on both the D200 and the D200X.
  The dashboard shows D200X buttons and knobs only when the deck reports them.
- Never commit a personal `config.json`. Use `config.example.json` or test fixtures.
- Tests must not need a physical deck, a personal account or network access.

## Never commit

`.gitignore` blocks most of these, but check `git status` before you commit.

- Personal or scratch configs: `config.json`, `config.*.json` (only `config.example.json` is tracked), `*.backups/`
- Signing material and secrets: certificates and keys (`*.p12`, `*.pem`, `*.key`, `*.cer`), an exported Sparkle private key,
  notarization passwords, `.env` files
- Build output: `target/`, DMGs, `dashboard_ui/node_modules/`
- Editor, tool and log files: `.vscode/`, `.idea/`, `.DS_Store`, `*.log`, local notes

`dashboard_dist/` is the exception: it is generated, but the binary embeds it, so commit it after `npm run build`.

## Review

CI runs on every pull request. Maintainers review each pull request, and an automated reviewer (CodeRabbit) may comment.
Reply to or resolve review comments before merge.

---

## 한국어 요약

- PR은 `develop` 브랜치로 보내 주세요. `main`은 배포용입니다.
- 포크한 저장소에서 `develop`을 기준으로 브랜치를 만드세요. 변경 하나에 PR 하나를 권합니다.
- PR 전에 위 명령으로 형식 검사, clippy, Rust 테스트, 대시보드 테스트를 실행해 주세요.
- `dashboard_ui/`를 고쳤다면 `npm run build`로 다시 빌드한 `dashboard_dist/`를 함께 커밋해 주세요.
- D200과 D200X 모두에서 동작해야 합니다.
- 커밋하면 안 되는 것: 개인·시험용 설정(`config.json`, `config.*.json`), 인증서·키·`.env` 같은 비밀 값, 빌드 결과물(`target/`, DMG), 편집기·로그 파일. 커밋 전에 `git status`를 확인해 주세요.
