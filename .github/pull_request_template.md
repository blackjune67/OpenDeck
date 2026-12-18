Refs #

## What changed

-

## How it was tested

- [ ] `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test --locked`
- [ ] `cd dashboard_ui && npm test`
- [ ] Rebuilt `dashboard_dist/` with `npm run build` (only if `dashboard_ui/` changed)
- [ ] Checked both the D200 and the D200X (only for deck input or layout changes)

## Notes for reviewers

<!-- Risky areas: HID I/O (src/deck*), config saving and migration, dashboard server security, external commands, CI or packaging. -->
