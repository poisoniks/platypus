# Windows engine builds and signing

`.github/workflows/release-engine.yml` builds `platypus-windows-x64.exe` from
`x86_64-pc-windows-msvc` and publishes it with a `.sha256` sidecar under the
`engine-v<ENGINE_VERSION>` GitHub Release.

Existing release assets are immutable: never replace a shipped unsigned binary
with signed bytes under the same version.

If Authenticode signing is enabled in the future (for example via Azure Artifact
Signing), wire it as a dedicated signing job gated on a protected GitHub
environment (`windows-signing`, restricted to `engine-v*` tags) so that:

- Only the signing job receives OIDC credentials; the build job uploads an
  unsigned intermediate and the publish job downloads only the signed
  `platypus-windows-x64` artifact.
- RFC 3161 timestamping is enforced and signature + publisher verification runs
  before publishing.

For current build verification, run `bun test tests/release-engine-workflow.test.js`
and `node --test tests/launcher-download.test.mjs`.
