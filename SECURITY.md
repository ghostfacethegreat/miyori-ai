# Security policy

Miyori is an early-stage project. Please do not publish secrets, API keys, local chat logs, or private user data in issues or pull requests.

## Reporting

For a suspected vulnerability, use GitHub's private vulnerability reporting for this repository if it is enabled. Until then, contact the repository owner privately through GitHub rather than opening a public issue with exploit details.

Please include:

- The Miyori version (`miyori version`) and platform.
- A minimal reproduction.
- The impact you believe it has.
- Whether any real credential or personal data was exposed (never include the value itself).

This is a volunteer project; there is no bug bounty or guaranteed response time.

## Security model

- The browser server binds to loopback by default. Binding beyond loopback requires `MIYORI_SERVER_TOKEN`, and every API call must then present it.
- Provider credentials live in a private `0600` secrets file or a documented environment variable, never in SQLite, logs, the browser bundle or the repository.
- Settings writes reject secret-like keys.
- Tool permission requests are never auto-approved.
- Skills are prompt contracts; arbitrary downloaded skill code is not executed.
- Avatar uploads are size-limited and validated as binary glTF 2.
- The server serves only the built frontend and the avatar directory, not arbitrary filesystem paths.
- A workspace is a working directory, not an OS sandbox.
- Miyori makes no claim of security certification or regulatory compliance.

## Supported versions

Security fixes are applied to the latest release and `main`. Pre-alpha releases may not receive backports.
