#!/usr/bin/env node
/**
 * The manifest that installed apps read, with the notes of the last releases.
 *
 *   node scripts/latest-json.mjs <version> <signature file> <releases.json> > latest.json
 *
 * `releases.json` is the answer of GitHub's `/releases` API.
 */
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const MAX_RELEASES = 20;
const VERSION_TAG = /^v(\d+)\.(\d+)\.(\d+)$/;

const numbers = (tag) => tag.match(VERSION_TAG).slice(1).map(Number);
const newestFirst = (a, b) => {
  const [x, y] = [numbers(a.tag_name), numbers(b.tag_name)];
  return y[0] - x[0] || y[1] - x[1] || y[2] - x[2];
};

/** One `# vX.Y.Z` section per release. The app splits at exactly these lines. */
export function buildNotes(releases, version) {
  return releases
    .filter((r) => VERSION_TAG.test(r.tag_name) && !r.prerelease && (!r.draft || r.tag_name === `v${version}`))
    .sort(newestFirst)
    .slice(0, MAX_RELEASES)
    .map((r) => `# ${r.tag_name}\n\n${(r.body ?? "").replace(/\r/g, "").replace(/^# (?=v\d)/gm, "## ").trim()}`)
    .join("\n\n");
}

/** The key id inside a base64 encoded minisign file; key and signature must agree. */
export function keyId(encoded) {
  const line = Buffer.from(encoded, "base64").toString("utf8").split("\n")[1] ?? "";
  return Buffer.from(line, "base64").subarray(2, 10).toString("hex");
}

export function buildManifest({ version, signature, releases, repository, pubkey, date }) {
  if (!keyId(pubkey) || keyId(signature) !== keyId(pubkey)) {
    throw new Error("the signature does not belong to plugins.updater.pubkey: installed apps would refuse this update");
  }
  const url = `https://github.com/${repository}/releases/download/v${version}/Packlama_${version}_aarch64.app.tar.gz`;
  return {
    version,
    notes: buildNotes(releases, version),
    pub_date: date,
    platforms: { "darwin-aarch64": { signature, url } },
  };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [version, signatureFile, releasesFile] = process.argv.slice(2);
  const config = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  const manifest = buildManifest({
    version,
    signature: readFileSync(signatureFile, "utf8").trim(),
    releases: JSON.parse(readFileSync(releasesFile, "utf8")),
    repository: process.env.GITHUB_REPOSITORY || "florianPat/colima-ui",
    pubkey: config.plugins.updater.pubkey,
    date: new Date().toISOString(),
  });
  console.log(JSON.stringify(manifest, null, 2));
}
