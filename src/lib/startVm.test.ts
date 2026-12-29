import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { dashboardState } from "../store.svelte";
import { colimaApi, type ColimaInstance, type SystemInfo } from "./api";
import { startVm, stoppedVm, vmStart } from "./startVm.svelte";

vi.mock("./dataPoller", () => ({ refreshManual: vi.fn(), refetchAllResources: vi.fn() }));
vi.mock("../store/capabilities.svelte", () => ({ loadCapabilities: vi.fn() }));

const vm = (name: string, status: string) =>
  ({ name, status, runtime: "docker", arch: "aarch64", cpus: 11, memory: 8 * 1024 ** 3, disk: 100 * 1024 ** 3 }) as ColimaInstance;

describe("start button for a stopped VM", () => {
  beforeEach(() => { dashboardState.systemInfo = { default_profile: "krun" } as SystemInfo; });
  afterEach(() => {
    dashboardState.systemInfo = null;
    dashboardState.colimaInstances = [];
    vi.restoreAllMocks();
  });

  it("offers the default profile, and nothing while a VM runs or none exists", () => {
    expect(stoppedVm()).toBeUndefined();
    dashboardState.colimaInstances = [vm("dev", "Stopped"), vm("krun", "Stopped")];
    expect(stoppedVm()?.name).toBe("krun");
    dashboardState.colimaInstances = [vm("dev", "Running"), vm("krun", "Stopped")];
    expect(stoppedVm()).toBeUndefined();
  });

  it("starts once with the values the profile has, and is usable again after a failure", async () => {
    dashboardState.colimaInstances = [vm("krun", "Stopped")];
    const start = vi.spyOn(colimaApi, "startInstance").mockRejectedValue(new Error("no disk"));

    await Promise.all([startVm("krun"), startVm("krun")]);

    expect(start).toHaveBeenCalledTimes(1);
    expect(start.mock.calls[0][0]).toMatchObject({ profile: "krun", cpus: 11, memory: 8, disk: 100 });
    expect(vmStart.busy).toBe(false);
  });
});
