import { describe, expect, it } from "vitest";
import { buildManifest, buildNotes, keyId } from "../../scripts/latest-json.mjs";
import { notesSince } from "./releaseNotes";

const release = (tag_name: string, body: string, extra = {}) => ({ tag_name, body, draft: false, prerelease: false, ...extra });

const releases = [
  release("v0.5.0", "five"),
  release("v0.10.0", "## Fixed\n# v9.9.9\r\n- ten", { draft: true }),
  release("v0.9.0", "nine"),
  release("v0.11.0", "someone else's draft", { draft: true }),
  release("v0.9.1", "beta", { prerelease: true }),
  release("krun-lab-20261229", "not an app release"),
];

describe("release notes from CI to the popup", () => {
  it("shows every skipped version, newest first", () => {
    const notes = buildNotes(releases, "0.10.0");
    expect(notesSince(notes, "0.5.0", "0.10.0")).toEqual([
      { version: "0.10.0", body: "## Fixed\n## v9.9.9\n- ten" },
      { version: "0.9.0", body: "nine" },
    ]);
    expect(notesSince(notes, "0.9.0", "0.10.0").map((s) => s.version)).toEqual(["0.10.0"]);
    expect(notesSince(notes, "0.10.0", "0.10.0")).toEqual([]);
  });

  it("keeps the last 20 releases", () => {
    const many = Array.from({ length: 30 }, (_, i) => release(`v1.${i}.0`, `body ${i}`));
    const sections = notesSince(buildNotes(many, "1.29.0"), "0.1.0", "1.29.0");
    expect(sections).toHaveLength(20);
    expect(sections[19].version).toBe("1.10.0");
  });

  it("shows notes without version headings as they are", () => {
    expect(notesSince("plain", "0.4.0", "0.5.0")).toEqual([{ version: "0.5.0", body: "plain" }]);
    expect(notesSince("", "0.4.0", "0.5.0")).toEqual([]);
  });

  it("refuses a signature of another key", () => {
    const file = (id: number) =>
      btoa(`untrusted comment: x\n${btoa(String.fromCharCode(69, 100, ...Array(8).fill(id), ...Array(32).fill(0)))}\n`);
    const manifest = (signature: string) =>
      buildManifest({ version: "0.10.0", signature, releases, repository: "o/r", pubkey: file(1), date: "2026-01-01T00:00:00Z" });
    expect(keyId(file(1))).toBe("0101010101010101");
    expect(() => manifest(file(2))).toThrow(/does not belong/);
    expect(manifest(file(1)).platforms["darwin-aarch64"].url).toBe(
      "https://github.com/o/r/releases/download/v0.10.0/ColimaUI_0.10.0_aarch64.app.tar.gz",
    );
  });
});
