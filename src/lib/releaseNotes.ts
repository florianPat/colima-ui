import { compareVersions } from "./announcements";

export interface VersionNotes {
  version: string;
  body: string;
}

/**
 * The sections of `latest.json`'s notes that are newer than the installed version.
 * `scripts/latest-json.mjs` writes one `# vX.Y.Z` line per release.
 */
export function notesSince(notes: string, installed: string, offered: string): VersionNotes[] {
  const [, ...parts] = notes.split(/^# v(\d+\.\d+\.\d+)[ \t]*$/m);
  if (!parts.length) return notes.trim() ? [{ version: offered, body: notes.trim() }] : [];
  const sections: VersionNotes[] = [];
  for (let i = 0; i < parts.length; i += 2) {
    sections.push({ version: parts[i], body: parts[i + 1].trim() });
  }
  return sections.filter((s) => (compareVersions(s.version, installed) ?? 0) > 0);
}
