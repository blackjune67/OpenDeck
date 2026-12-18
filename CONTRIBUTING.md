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

## Run from source

You’ll need an Apple Silicon Mac, Git and [stable Rust](https://rustup.rs). The dashboard is embedded in the binary,
so you only need Node.js to change the dashboard source. You can leave the deck unplugged. If it’s connected,
quit Ulanzi Studio and the installed OpenDeck app first.

```sh
git clone --branch develop https://github.com/blackjune67/OpenDeck.git
cd OpenDeck
cp -n config.example.json config.json
cargo build --locked --release
./target/release/opendeck
```

Keep the terminal open and visit [http://127.0.0.1:8765](http://127.0.0.1:8765). Dashboard changes are saved to
`config.json` in the current directory; the example includes sample SSH hosts and stocks you can replace in **Settings**.
Press `Ctrl+C` to stop.

- `--config PATH` uses another config file, and dashboard changes are saved there.
- If you built with `--target aarch64-apple-darwin`, run `./target/aarch64-apple-darwin/release/opendeck`.
- `./target/release/opendeck --snapshot PAGE` prints a page as JSON without a device, for example `--snapshot 6 --view macro`.
- After editing `dashboard_ui/`, rebuild the bundle with `(cd dashboard_ui && npm ci && npm run build)`, then rebuild the binary.
  Keep the bundle names `assets/index.js` and `assets/index.css`.

## Build a DMG

On an Apple Silicon Mac with stable Rust and the Xcode Command Line Tools, run the following from the repository root.
The script embeds the tracked dashboard bundle, so rebuild it first if you edited the UI.

```sh
./packaging/macos/build.sh
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
./packaging/macos/verify.sh "target/dmg/OpenDeck-${version}-arm64.dmg"
```

The filename uses the version in `Cargo.toml`; see the [versioning and release policy (Korean)](docs/public/versioning.md).
Verification mounts the image, copies the app into a temporary folder and tests the packaged service with isolated settings
and no physical deck. `./packaging/macos/build.sh --community` builds the community DMG and Homebrew Cask together.
Publishing, signing and notarization are handled by the maintainer.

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
A pull request into `main` (a release) needs a CodeRabbit review before it can be merged: the **CodeRabbit reviewed** check stays red until one arrives. Comment `@coderabbitai review` to ask for it, then re-run the failed check.
Reply to or resolve review comments before merge.

---

## 한국어 요약

- PR은 `develop` 브랜치로 보내 주세요. `main`은 배포용 브랜치입니다.
- `main`으로 가는 릴리스 PR은 CodeRabbit 리뷰를 받아야 병합할 수 있습니다. 리뷰가 없으면 `@coderabbitai review` 댓글로 요청하고, 리뷰가 달린 뒤 실패한 검사를 다시 실행해 주세요.
- 소스에서 실행하는 방법과 DMG를 만드는 방법은 위의 Run from source, Build a DMG 절을 참고해 주세요.
- 포크한 저장소에서 `develop`을 기준으로 브랜치를 만들어 주세요. PR 하나에는 변경 하나만 담아 주세요.
- PR을 열기 전에 위 명령으로 형식 검사, clippy, Rust 테스트, 대시보드 테스트를 실행해 주세요.
- `dashboard_ui/`를 고쳤다면 `npm run build`로 다시 빌드한 `dashboard_dist/`를 함께 커밋해 주세요.
- 덱 입력이나 배치를 바꿨다면 D200과 D200X 모두에서 동작해야 합니다.
- 개인 설정이나 시험용 설정(`config.json`, `config.*.json`), 인증서와 키, `.env` 같은 비밀 값, 빌드 결과물(`target/`, DMG), 편집기와 로그 파일은 커밋하지 마세요. 커밋 전에 `git status`를 확인해 주세요.
