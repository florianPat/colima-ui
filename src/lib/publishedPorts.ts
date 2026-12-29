export interface PortEntry {
  label: string;
  /** Set for a TCP port that answers on this Mac's localhost. */
  url: string | null;
}

const LOCALHOST_BINDS = ["", "0.0.0.0", "127.0.0.1", "::", "[::]", "::1", "[::1]"];

/** Splits a `docker ps` Ports string; the IPv4 and IPv6 bind of one port become one entry. */
export function publishedPorts(ports: string): PortEntry[] {
  const entries = new Map<string, PortEntry>();
  for (const part of (ports || "").split(",").map((p) => p.trim()).filter(Boolean)) {
    const match = part.match(/^(?:(.*):)?(\d+)->(\d+)\/(\w+)$/);
    if (!match || !LOCALHOST_BINDS.includes(match[1] ?? "") || match[2] === "0") {
      entries.set(part, { label: part, url: null });
      continue;
    }
    const [, , host, container, protocol] = match;
    const scheme = host === "443" || container === "443" ? "https" : "http";
    const label = `${host}→${container}${protocol === "tcp" ? "" : `/${protocol}`}`;
    entries.set(label, { label, url: protocol === "tcp" ? `${scheme}://localhost:${host}` : null });
  }
  return [...entries.values()];
}
