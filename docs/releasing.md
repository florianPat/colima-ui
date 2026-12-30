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

`scripts/vm-bundle.env` pins the vmm-lab release and its sha256. To ship a newer one, run
`install/release.sh` in vmm-lab first, then change both lines. Never rebuild a package under a used name.

`scripts/fetch-vm-bundle.sh` downloads it into `src-tauri/resources/stack/`; with a path it takes a local copy. A local
build without it works, but offers no VM update.

## Version

semantic-release takes the version from the commits since the last tag: `fix` and `perf` raise the last number, `feat` the
middle one, a `BREAKING CHANGE:` paragraph the first. Other types release nothing. The version in `src-tauri/Cargo.toml` is
only the one of local builds; the workflow sets the real one and does not commit it.

## Publish

```bash
gh workflow run release.yml -R florianPat/colima-ui --ref main
```

- It is started by hand, because every release asks all users to update.
- What would be released: `npm ci --prefix .github/release --ignore-scripts`, then
  `GH_TOKEN=$(gh auth token) node .github/release/node_modules/semantic-release/bin/semantic-release.js --dry-run --no-ci`
  on an up-to-date `main`.
- The subjects of the `feat`, `fix` and `perf` commits become the release body, and users read them in the update popup.
  `latest.json` carries the last 20 bodies, so somebody who skipped versions sees all of them. Later edits on GitHub
  appear with the next release.
- A file `docs/releases/X.Y.Z.md` replaces this body. Its version has to be the one that semantic-release chooses.
- Never push upstream's tags (`git push --tags`): semantic-release would continue from them.
- A failed run can be started again; it removes its tag and replaces its own draft.
- Homebrew: copy the version and the checksum of the `.dmg` into `Casks/packlama.rb` of `florianPat/homebrew-tap`. A copy
  is in `packaging/homebrew/packlama.rb`.

`scripts/release-local.sh` does the whole release on this Mac instead, much faster than GitHub's runners. It builds `main` as
pushed and asks 1Password for the update key at the end. Do not start it while the workflow runs.

`scripts/package-macos.sh` builds the same files locally in `release-out/`, without the update signature.
