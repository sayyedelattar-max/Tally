# Microsoft Store submission checklist

Based on Tauri's Store guide and Microsoft Store Policies. Items marked ⚠ are things I could not verify from here.

## Before you submit
1. ⚠ Trademark and name: finish the USPTO / EUIPO / WIPO / Egypt checks for TIDYPLAY and TIDY PLAY (classes 9, 38, 42). Reserve the name in Partner Center (it also detects conflicts inside the Store). Note tidyplay.com belongs to an unrelated cleaning company; pick another domain.
2. Developer account: register at Partner Center (individual account). Check the current fee and verification steps there.
3. Publisher name: set `bundle.publisher` in `src-tauri/tauri.conf.json` (now "Sayed Elattar"). It must match what you register and must differ from the product name.
4. Code signing: the Store requires the linked installer to be code-signed by a trusted certificate. Options to compare yourself: a code-signing certificate from a CA, or Microsoft's Artifact/Trusted Signing service (⚠ check whether your country and account type are eligible). Without a signed installer the Store submission will fail.
5. Identifier: change `identifier` in `tauri.conf.json` (now `app.tally.player`) once, before the first public release. Changing it later moves user data. Also change the keychain service name in the same release (`src-tauri/src/lib.rs` line 18, `keyring::Entry::new("app.tally.player", ...)`) — do both together or users lose saved passwords.
6. Update signing key: replace the test key (see RELEASING.md).
7. Privacy page: enable GitHub Pages for the repo (Settings → Pages → branch main, folder /docs). The privacy URL is then https://sayyedelattar-max.github.io/Tally/privacy.html (⚠ confirm the exact URL in the Pages settings). The repo's Issues page is the support contact, so the repo or at least Issues must be public.

## Build
1. Tag a release (`git tag v0.1.0 && git push --tags`). The `release` workflow builds the normal installer and an offline installer (`..._offline.exe`) with WebView2 bundled, as the Store requires.
2. Sign the offline installer. Host it at a stable HTTPS URL (the GitHub release asset URL works).

## Partner Center
1. Apps and games → New product → "EXE or MSI app" → reserve the name.
2. Packages: add the installer URL, architecture x64, installer type Nullsoft (NSIS), silent install parameter `/S`.
3. Pricing: free. Properties: category, privacy policy URL, support contact.
4. Age ratings: complete the IARC questionnaire honestly (see LISTING.md).
5. Store listing (per language): paste text from LISTING.md, upload `store/assets` icons and four or more screenshots.
6. Notes for certification: paste from LISTING.md. Make sure the test playlist URL is public and the two streams play.
7. Submit. Expect a review of a few days. If rejected, the usual causes are: unsigned installer, installer not silent, offline WebView2 missing, missing privacy URL, description implying content, screenshots with third-party content.

## Free vs paid, and promo codes
- Free is the safest start for a new app in a sensitive category, and it avoids payment-related tax and policy steps.
- A one-time small price or "Pro" features can come later; Store in-app purchases and the Store's licensing APIs are a separate integration, not done here.
- Promo codes: ⚠ check Partner Center for the current rules. They normally apply to paid apps and in-app purchases, so they only matter if you charge.

## Policy points to keep true
- 10.1.1 accurate description; do not imply the app supplies content.
- 11.2 no third-party content or logos in the listing, icons or screenshots.
- 10.5.1 privacy policy URL (required for Win32 apps) and keep it up to date when you add features (for example if you add error reports, update the page first).
