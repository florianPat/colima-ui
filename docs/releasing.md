# Releases of this fork

One release holds everything: the app for Apple Silicon with the VM package inside. Installed apps find it through
`https://github.com/florianPat/colima-ui/releases/latest/download/latest.json`.

## Update key (once)

Every update is signed. Until the public key is configured, the app says that it cannot update itself, and
`release.yml` stops at its first step.

```bash
scripts/new-update-key.sh           # takes options for op, e.g. --account and --vault
git commit -m "chore(updates): Add the public update key" src-tauri/tauri.conf.json
```

The script needs the 1Password CLI. It creates the key and its password, stores both in 1Password and as secrets of the
fork, and writes the public key into `src-tauri/tauri.conf.json`. No copy stays on the disk.

If the key leaks, somebody else can sign updates.

### Replace the key

An installed app accepts only updates signed with the key it was built with. A change therefore takes one release in
between that is still signed with the **old** key and already contains the **new** public key. Apps that skip this
release cannot update any more and have to be installed again by hand.

- The copy in 1Password is lost: the GitHub secret cannot be read, but the workflow can still sign with it. Replace the
  key soon.
- Both are lost: every user has to install a new download by hand.

`scripts/latest-json.mjs` refuses a signature that does not match the public key, so this release needs a change there.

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
