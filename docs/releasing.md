# Releases of this fork

One release holds everything: the app for Apple Silicon with the VM package inside. Installed apps find it through
`https://github.com/florianPat/colima-ui/releases/latest/download/latest.json`.

## Update key (once)

Every update is signed. Until the public key is configured, the app says that it cannot update itself, and
`release.yml` stops at its first step.

1. Generate the pair outside the repository and choose a password:

   ```bash
   npx tauri signer generate -w ~/colima-ui-update.key
   ```

2. **Back up** `~/colima-ui-update.key` and the password in a password manager. If the key is lost, installed apps
   can never be updated again: every user has to install a new download by hand. If it leaks, somebody else can sign
   updates.
3. Store both as secrets of the fork:

   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY -R florianPat/colima-ui < ~/colima-ui-update.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R florianPat/colima-ui
   ```

4. Put the content of `~/colima-ui-update.key.pub` into `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` and
   commit it. This key is public.
5. Delete `~/colima-ui-update.key` once the backup is verified.

## VM package

`scripts/vm-bundle.env` pins the vmm-lab release and its sha256. To ship a newer one, publish the tar.gz as release
`krun-lab-YYYYMMDD[-N]` in vmm-lab first, then change both lines. Never rebuild a package under a used name.

`scripts/fetch-vm-bundle.sh` downloads it into `src-tauri/resources/stack/`; with a path it takes a local copy. A local
build without it works, but offers no VM update.

## Version

`version` in `src-tauri/Cargo.toml` is the only place. Use plain `X.Y.Z` and stay above the last upstream version that
was merged: the updater only moves up.

## Publish

```bash
scripts/release.sh 0.5.0            # version, commit, tag; the editor opens with the release notes
git push origin main v0.5.0         # starts release.yml
```

- The tag message becomes the release body, and users read it in the update popup. `latest.json` carries the last 20
  bodies, so somebody who skipped versions sees all of them. Later edits on GitHub appear with the next release.
- Never push upstream's tags (`git push --tags`): a tag brings its own old `release.yml`.
- A failed run can be started again; it replaces its own draft.
- Homebrew: copy the version and the checksum from the workflow summary into the cask. The draft is
  `packaging/homebrew/colima-ui-krun.rb`.

`scripts/package-macos.sh` builds the same files locally in `release-out/`, without the update signature.
