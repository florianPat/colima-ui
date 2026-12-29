#!/usr/bin/env node
// Stops a release that installed apps could not find or could not verify.
//   node scripts/check-release.mjs v1.2.3
import { readFileSync } from "node:fs";

const tag = process.argv[2] ?? "";
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const version = read("src-tauri/Cargo.toml").match(/^version = "(.+)"/m)[1];
const { pubkey } = JSON.parse(read("src-tauri/tauri.conf.json")).plugins.updater;

const problems = [];
if (!/^v\d+\.\d+\.\d+$/.test(tag)) problems.push(`"${tag}" is not a release tag (expected vX.Y.Z)`);
else if (tag !== `v${version}`) problems.push(`tag ${tag} does not match version ${version} in src-tauri/Cargo.toml`);
if (!pubkey) problems.push("plugins.updater.pubkey in src-tauri/tauri.conf.json is empty: see docs/releasing.md, \"Update key\"");

for (const problem of problems) console.error(`error: ${problem}`);
process.exit(problems.length ? 1 : 0);
