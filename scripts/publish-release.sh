#!/bin/bash
# Usage: publish-release.sh X.Y.Z
# Called by release-plugin.mjs in the release workflow: publishes out/* with the notes in notes.md.
set -euo pipefail
version=$1 tag=v$1
# left by an earlier attempt
if [[ $(gh release view "$tag" --json isDraft --jq .isDraft 2>/dev/null) == true ]]; then gh release delete "$tag" --yes; fi
gh release create "$tag" --draft --verify-tag --title "ColimaUI $version" --notes-file notes.md out/*
gh api "repos/$GITHUB_REPOSITORY/releases?per_page=50" >releases.json
node scripts/latest-json.mjs "$version" out/*.sig releases.json >latest.json
gh release upload "$tag" latest.json
# Last, because installed apps read latest.json of the newest published release.
gh release edit "$tag" --draft=false --latest
(cd out && sha256sum ./*.dmg) >>"$GITHUB_STEP_SUMMARY"
