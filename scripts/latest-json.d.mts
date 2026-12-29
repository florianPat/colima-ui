interface Release { tag_name: string; body: string | null; draft: boolean; prerelease: boolean }
export function buildNotes(releases: Release[], version: string): string;
export function keyId(encoded: string): string;
export function buildManifest(input: {
  version: string; signature: string; releases: Release[]; repository: string; pubkey: string; date: string;
}): { version: string; notes: string; pub_date: string; platforms: Record<string, { signature: string; url: string }> };
