## What changed

<!-- One or two sentences about the user-visible change. -->

## Why

<!-- The problem this solves. Link an issue when one exists. -->

## How it was tested

<!-- Paste the real commands and their results. -->

```bash
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Checklist

- [ ] The change works end to end in the browser, the CLI, or both.
- [ ] Tests cover the changed behavior (or the reason they cannot is explained).
- [ ] Documentation and the roadmap match the code.
- [ ] No API keys, tokens, private chats or personal data are included.
- [ ] I did not claim a test passed without running it.
