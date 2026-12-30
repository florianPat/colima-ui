export interface LogLine {
  number: number;
  text: string;
  level: "error" | "warn" | null;
}

// eslint-disable-next-line no-control-regex
const ANSI = /\x1b\[[0-9;?]*[A-Za-z]/g;

export function parseLog(raw: string): LogLine[] {
  const text = raw.replace(ANSI, "").replace(/\r?\n$/, "");
  if (!text) return [];
  return text.split(/\r?\n/).map((line, i) => ({
    number: i + 1,
    text: line,
    level: /error|fatal|panic/i.test(line) ? "error" : /warn/i.test(line) ? "warn" : null,
  }));
}
