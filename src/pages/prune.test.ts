import { describe, it, expect } from "vitest";
import containers from "../../src-tauri/src/commands/containers.rs?raw";
import volumes from "../../src-tauri/src/commands/volumes.rs?raw";
import en from "../locales/en.json";

describe("prune dialogs describe the command that runs", () => {
  it("volume prune has no --all, so named volumes stay", () => {
    expect(volumes).toContain('vec!["volume".into(), "prune".into(), "-f".into()]');
    expect(en.volumes.prune_confirm).toContain("Named volumes stay");
  });

  it("image prune has --all, so tagged images go too", () => {
    expect(containers).toContain('vec!["image".into(), "prune".into(), "-a".into(), "-f".into()]');
    expect(en.images.prune_confirm).toContain("tagged ones too");
  });
});
