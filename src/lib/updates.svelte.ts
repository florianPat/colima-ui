/** Updates of the app and of the VM package inside it: daily check, popup, progress. */

import type { Update } from "@tauri-apps/plugin-updater";
import { invokeThinShell } from "./api/client";
import { isRunningInTauri } from "./env";
import { getAppSetting, setAppSetting } from "./settingsStore.svelte";

export interface DetachedRun {
  state: "idle" | "running" | "interrupted" | "finished";
  bundle: string;
  code: number | null;
  steps: string[];
  log: string;
}

/** Mirrors `UpdateStatus` in `src-tauri/src/commands/stack.rs`. */
export interface UpdateStatus {
  updaterConfigured: boolean;
  updateNeedsAdmin: boolean;
  installed: string | null;
  bundled: string | null;
  offered: boolean;
  setup: boolean;
  adopted: boolean;
  run: DetachedRun;
  migration: DetachedRun;
}

export interface AffectedContainer {
  name: string;
  returns: boolean;
}

export const UPDATES_ENABLED_KEY = "updates.enabled";
export const SKIPPED_VERSION_KEY = "updates.skipped_version";
/** The chosen options from the start of the first-run setup until its end, so that it survives a restart. */
export const SETUP_KEY = "setup.stack";
export const APP_VERSION: string = __APP_VERSION__;

const DAY_MS = 24 * 60 * 60 * 1000;
/** Timers stand still while the Mac sleeps, so "daily" is a clock comparison. */
const TICK_MS = 60 * 60 * 1000;
const FOLLOW_MS = 1000;

export const updates = $state({
  status: null as UpdateStatus | null,
  available: null as { version: string; notes: string } | null,
  checking: false,
  upToDate: false,
  error: null as string | null,
  downloading: false,
  /** 0 to 1, or null while the size is unknown. */
  progress: null as number | null,
  startingStack: false,
  popup: null as "app" | "stack" | null,
  /** The first status has arrived or failed, so it is known whether the setup is needed. */
  loaded: false,
  setupOpen: false,
});

let pending: Update | null = null;
let announcedVersion = "";
let askedBundle = "";
let lastCheck = 0;
let followTimer: ReturnType<typeof setTimeout> | undefined;

export const updatesEnabled = () => getAppSetting(UPDATES_ENABLED_KEY, "true") !== "false";

export const stackVersion = (bundle: string | null) => (bundle ?? "").replace("krun-lab-", "");

export const stackFailed = () => {
  const run = updates.status?.run;
  return run?.state === "interrupted" || (run?.state === "finished" && run.code !== 0);
};

/** What the sidebar points at. A skipped version stays silent there. */
export function updateHint(): "running" | "failed" | "app" | "stack" | null {
  if (updates.status?.run.state === "running") return "running";
  if (stackFailed()) return "failed";
  if (updates.available && updates.available.version !== getAppSetting(SKIPPED_VERSION_KEY)) return "app";
  return updates.status?.offered ? "stack" : null;
}

const settingUp = () => updates.setupOpen || updates.status?.setup || getAppSetting(SETUP_KEY) !== "";

export function openUpdatePopup(popup: "app" | "stack") {
  updates.error = null;
  if (popup === "stack" && updates.status?.setup) {
    updates.setupOpen = true;
    return;
  }
  updates.popup = popup;
}

export async function refreshStatus(): Promise<void> {
  updates.status = await invokeThinShell<UpdateStatus>("update_status");
  const { run, migration } = updates.status;
  if ((run.state === "running" || migration.state === "running") && followTimer === undefined) follow();
}

function follow() {
  const installing = updates.status?.run.state === "running";
  followTimer = setTimeout(async () => {
    followTimer = undefined;
    try {
      await refreshStatus();
    } catch (e) {
      console.warn("VM package status unavailable:", e);
      follow();
      return;
    }
    if (installing && updates.status?.run.state !== "running" && !settingUp()) updates.popup = "stack";
  }, FOLLOW_MS);
}

export async function checkForUpdate(manual: boolean): Promise<void> {
  if (updates.checking || updates.downloading) return;
  updates.checking = true;
  updates.upToDate = false;
  updates.error = null;
  try {
    await refreshStatus();
    if (!updates.status?.updaterConfigured) return;
    const { check } = await import("@tauri-apps/plugin-updater");
    pending = await check({ timeout: 15_000 });
    lastCheck = Date.now();
    updates.available = pending && { version: pending.version, notes: pending.body ?? "" };
    updates.upToDate = !pending;
    if (!pending) return;
    if (manual) {
      updates.popup = "app";
    } else if (pending.version !== announcedVersion && updateHint() === "app") {
      updates.popup ??= "app";
    }
    announcedVersion = pending.version;
  } catch (e) {
    // Nobody asked for the automatic check, so being offline is no message.
    if (manual) updates.error = String(e);
    else console.debug("Update check failed:", e);
  } finally {
    updates.checking = false;
  }
}

/** Asks once per package and app start. The app update comes first, it may bring a newer package. */
function askForStack() {
  const { offered, bundled, run } = updates.status ?? {};
  if (updates.popup || settingUp() || !offered || !bundled || run?.state !== "idle" || bundled === askedBundle) return;
  askedBundle = bundled;
  updates.popup = "stack";
}

export function closeUpdatePopup() {
  updates.popup = null;
  updates.error = null;
  askForStack();
}

export async function skipVersion(): Promise<void> {
  if (updates.available) await setAppSetting(SKIPPED_VERSION_KEY, updates.available.version);
  closeUpdatePopup();
}

export async function installUpdate(): Promise<void> {
  if (!pending || updates.downloading) return;
  updates.downloading = true;
  updates.progress = null;
  updates.error = null;
  let total = 0;
  let received = 0;
  try {
    await pending.downloadAndInstall((event) => {
      if (event.event === "Started") total = event.data.contentLength ?? 0;
      if (event.event === "Progress") {
        received += event.data.chunkLength;
        if (total) updates.progress = Math.min(1, received / total);
      }
    });
    await invokeThinShell("app_restart");
  } catch (e) {
    updates.error = String(e);
    updates.downloading = false;
  }
}

export async function installStack(): Promise<void> {
  if (updates.startingStack) return;
  updates.startingStack = true;
  updates.error = null;
  try {
    await invokeThinShell("stack_install");
  } catch (e) {
    updates.error = String(e);
  }
  await refreshStatus().catch((e) => { updates.error = String(e); });
  updates.startingStack = false;
}

/** Forgets the result of a finished run. A failed one is offered again at the next start. */
export async function dismissStackRun(): Promise<void> {
  updates.popup = null;
  updates.error = null;
  await invokeThinShell("stack_dismiss");
  await refreshStatus();
}

export const loadAffectedContainers = () => invokeThinShell<AffectedContainer[]>("stack_containers");

/** Checks at start and then daily. Returns the teardown. */
export function startUpdateChecks(): () => void {
  if (!isRunningInTauri()) {
    updates.loaded = true;
    return () => {};
  }
  lastCheck = 0;
  askedBundle = "";

  const tick = async () => {
    if (updatesEnabled() && Date.now() - lastCheck >= DAY_MS) await checkForUpdate(false);
  };
  void (async () => {
    await refreshStatus().catch((e) => console.warn("Update status unavailable:", e));
    updates.loaded = true;
    if (updates.status && updates.status.run.state !== "idle" && !settingUp()) updates.popup = "stack";
    await tick();
    askForStack();
  })();
  const timer = setInterval(() => void tick(), TICK_MS);
  return () => {
    clearInterval(timer);
    clearTimeout(followTimer);
    followTimer = undefined;
  };
}
