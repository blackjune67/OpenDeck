# Runtime orchestration

## OVERVIEW
Runs side effects, owns the hardware connection lifecycle, and serializes dashboard requests with device events (score 8: event-loop boundary).

## WHERE TO LOOK
| Change | Location |
|---|---|
| Loop ordering, HTTP mailbox, reply timing | `event_loop.rs` |
| Applying disk edits and web config operations | `config_sync.rs` |
| Connect, disconnect, and retry | `connection.rs` |
| Intent execution, worker completions, pending feeds | `executor.rs` |
| Timers and redraw decisions | `scheduler.rs` |
| Runtime scheduler and config regressions | `tests.rs` |

## CONVENTIONS
- The loop checks connection, synchronizes config, handles input and updates, refreshes/draws, recovers errors, publishes, then releases accumulated replies.
- Keep the queue bounded and drain a batch per iteration; a screen preview can enqueue multiple icon requests together.
- `run` returns an unavailable reply when the mailbox cannot accept a request or its response times out.
- When disconnected, wait briefly for API requests instead of taking the device input path. The web dashboard still responds.
- `sync_config` processes outside edits first and advances its previous-config comparison after a changed request.
- `draw` publishes the screen only when `Output::poll` reports a completed transfer.

## ANTI-PATTERNS
- Don't execute slow provider fetches inline in the device loop.
- Don't reply before publishing the state the caller is about to refetch.
- Don't add I/O into `Schedule`/`Redraw`; those derive decisions from supplied time and state.

## CHECK
Run `cargo test --locked runtime::tests` from the repository root.
