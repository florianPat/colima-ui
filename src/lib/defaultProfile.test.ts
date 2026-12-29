import { afterEach, describe, expect, it } from "vitest";
import { dashboardState } from "../store.svelte";
import { defaultProfile, onKrunStack } from "./defaultProfile";

const info = {
  colima_installed: true, colima_version: "", docker_installed: true, docker_version: "",
  lima_installed: true, lima_version: "",
};

describe("defaultProfile", () => {
  afterEach(() => { dashboardState.systemInfo = null; });

  it("falls back to colima's own default", () => {
    expect(defaultProfile()).toBe("default");
    expect(onKrunStack()).toBe(false);
  });

  it("follows the backend", () => {
    dashboardState.systemInfo = { ...info, default_profile: "krun" };
    expect(defaultProfile()).toBe("krun");
    expect(onKrunStack()).toBe(true);
  });
});
