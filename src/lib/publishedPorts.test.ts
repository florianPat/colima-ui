import { describe, it, expect } from "vitest";
import { publishedPorts } from "./publishedPorts";
import { isSafeExternalUrl } from "./external-links";

describe("publishedPorts", () => {
  it("links each published TCP port once, with https for 443", () => {
    const ports = publishedPorts(
      "0.0.0.0:32768->80/tcp, [::]:32768->80/tcp, :::443->443/tcp, 127.0.0.1:8443->443/tcp",
    );
    expect(ports).toEqual([
      { label: "32768→80", url: "http://localhost:32768" },
      { label: "443→443", url: "https://localhost:443" },
      { label: "8443→443", url: "https://localhost:8443" },
    ]);
    expect(ports.every((p) => isSafeExternalUrl(p.url!))).toBe(true);
  });

  it("does not link what a browser cannot open on localhost", () => {
    for (const ports of ["9000/tcp", "0.0.0.0:5353->53/udp", "192.168.1.5:80->80/tcp", "0.0.0.0:0->80/tcp"]) {
      expect(publishedPorts(ports).map((p) => p.url)).toEqual([null]);
    }
    expect(publishedPorts("")).toEqual([]);
  });
});
