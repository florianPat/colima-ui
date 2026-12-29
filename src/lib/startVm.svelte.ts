import { colimaApi, type ColimaInstance, type StartConfig } from "./api";
import { dashboardState } from "../store.svelte";
import { loadCapabilities } from "../store/capabilities.svelte";
import { refetchAllResources, refreshManual } from "./dataPoller";
import { defaultProfile } from "./defaultProfile";
import { errorMessage, normalizeError } from "./errors";
import { globalToast } from "./globalToast";
import { t } from "./i18n.svelte";
import { normalizeDiskToGiB, normalizeMemoryToGiB } from "./normalizers";

/** Shared, so a start begun on one page still shows as running on the next. */
export const vmStart = $state({ busy: false });

/** The VM a start button should offer: none while any runs or none exists. */
export function stoppedVm(): ColimaInstance | undefined {
  const all = dashboardState.colimaInstances;
  if (all.some((i) => i.status === "Running")) return undefined;
  return all.find((i) => i.name === defaultProfile()) ?? all[0];
}

/** Restart an existing profile with what it already has. */
export function startConfigFor(profile: string): StartConfig {
  const inst = dashboardState.colimaInstances.find((i) => i.name === profile);
  return {
    profile,
    runtime: inst?.runtime || "docker",
    cpus: inst?.cpus || 2,
    memory: normalizeMemoryToGiB(inst?.memory),
    disk: normalizeDiskToGiB(inst?.disk),
    vm_type: "",
    kubernetes: inst?.kubernetes || false,
    kubernetes_version: "",
    arch: inst?.arch || "",
    mount_type: "",
    mounts: [],
    dns: [],
    network_address: false,
  };
}

export async function startVm(profile: string): Promise<void> {
  if (vmStart.busy) return;
  vmStart.busy = true;
  try {
    await colimaApi.startInstance(startConfigFor(profile));
    await Promise.allSettled([refreshManual(), refetchAllResources(), loadCapabilities()]);
  } catch (e) {
    const error = errorMessage(normalizeError(e));
    globalToast("error", t("vm.start_failed", { name: profile, error, default: 'Could not start "{name}": {error}' }));
  } finally {
    vmStart.busy = false;
  }
}
