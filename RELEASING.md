# Releasing

1. Generate your own update-signing key once (keep the private key secret, never commit it):
   `cd app && npx tauri signer generate -w ~/elara-update.key`
2. Put the printed **public key** in `src-tauri/tauri.conf.json` → `plugins.updater.pubkey`.
3. In GitHub → Settings → Secrets → Actions add `TAURI_SIGNING_PRIVATE_KEY` (the key file's contents) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Bump `version` in `src-tauri/tauri.conf.json`, commit, then `git tag v0.2.0 && git push --tags`.
   The `release` workflow builds the installer, signs the update and publishes it with `latest.json`.
5. Installed apps find the new version through `releases/latest/download/latest.json`.

Windows code signing (to avoid the SmartScreen warning) is separate from the update key: it needs a code-signing certificate
(or Microsoft Store distribution, which signs for you).
