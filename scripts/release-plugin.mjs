/**
 * The steps of semantic-release that are special to this app. A file of our own instead of @semantic-release/exec:
 * that one puts the notes, and with them foreign commit messages, into a shell command.
 */
import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";

/** The popup and the release page show the version themselves. */
export const withoutHeading = (notes) => notes.replace(/^#+ .*\n+/, "").trim();

export function verifyRelease(_config, { nextRelease, env }) {
  if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `version=${nextRelease.version}\n`);
}

export function publish(_config, { nextRelease, cwd, env }) {
  const run = (file, ...args) => execFileSync(file, args, { cwd, env, stdio: "inherit" });
  const written = `${cwd}/docs/releases/${nextRelease.version}.md`;
  const notes = existsSync(written) ? readFileSync(written, "utf8") : withoutHeading(nextRelease.notes);
  writeFileSync(`${cwd}/notes.md`, `${notes.trim()}\n`);
  try {
    run("scripts/publish-release.sh", nextRelease.version);
  } catch (error) {
    // With the tag in place the next run would find nothing to release.
    run("gh", "api", "-X", "DELETE", `repos/${env.GITHUB_REPOSITORY}/git/refs/tags/${nextRelease.gitTag}`);
    throw error;
  }
  return { name: `ColimaUI ${nextRelease.version}`, url: `https://github.com/${env.GITHUB_REPOSITORY}/releases/tag/${nextRelease.gitTag}` };
}
