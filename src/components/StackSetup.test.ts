import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { invoke, settings } = vi.hoisted(() => ({ invoke: vi.fn(), settings: {} as Record<string, string> }));
vi.mock("../lib/api/client", async (original) => ({ ...(await original<object>()), invokeThinShell: invoke }));
vi.mock("../lib/env", () => ({ isRunningInTauri: () => true }));
vi.mock("../lib/settingsStore.svelte", () => ({
  getAppSetting: (key: string, fallback = "") => settings[key] ?? fallback,
  setAppSetting: async (key: string, value: string) => { settings[key] = value; },
}));

import StackSetup from "./StackSetup.svelte";
import { refreshStatus, SETUP_KEY, updates, type UpdateStatus } from "../lib/updates.svelte";

const idle = { state: "idle", bundle: "", code: null, steps: [], log: "" } as UpdateStatus["run"];
let status: UpdateStatus;
let info: Record<string, unknown>;
let plan: { ok: boolean; lines: string[] };
const onClose = vi.fn();

const commands = () => invoke.mock.calls.map(([cmd]) => cmd);
const button = (name: string) => screen.findByRole("button", { name });
async function show() {
  await refreshStatus();
  return render(StackSetup, { onClose });
}

beforeEach(() => {
  vi.clearAllMocks();
  for (const key of Object.keys(settings)) delete settings[key];
  updates.status = null;
  status = {
    updaterConfigured: true, updateNeedsAdmin: false, installed: null, bundled: "krun-lab-20261229-4", offered: false,
    setup: true, adopted: false, run: idle, migration: idle,
  };
  info = { cpus: 10, memory: 16, disk: 100, maxCpus: 10, maxMemory: 32, freeGib: 50, dockerCli: true, sources: ["desktop"] };
  plan = { ok: true, lines: ["would copy a_db", "would pull redis:7 (linux/arm64) by digest, or copy it if that fails"] };
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "update_status") return structuredClone(status);
    if (cmd === "stack_setup_info") return info;
    if (cmd === "stack_migration_plan") return plan;
    if (cmd === "stack_setup") status.run = { ...idle, state: "finished", code: 0 };
    if (cmd === "stack_dismiss") status.run = idle;
    return undefined;
  });
});
afterEach(cleanup);

it("keeps the current engine active and remembers the options", async () => {
  await show();
  await waitFor(async () => expect(await button("Set up")).toBeEnabled());
  await fireEvent.click(await button("Set up"));

  const options = { cpus: 10, memory: 16, disk: 100, autostart: true, activate: false };
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("stack_setup", options));
  expect(JSON.parse(settings[SETUP_KEY])).toEqual(options);
});

it("activates the VM at once when there is no other engine", async () => {
  info.sources = [];
  await show();
  await waitFor(async () => expect(await button("Set up")).toBeEnabled());
  await fireEvent.click(await button("Set up"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("stack_setup", expect.objectContaining({ activate: true })));
});

it("asks for the docker command first", async () => {
  info.dockerCli = false;
  await show();
  expect(await button("Install docker")).toBeInTheDocument();
  expect(await button("Set up")).toBeDisabled();
});

it("retries a failed run with the saved options", async () => {
  const saved = { cpus: 2, memory: 4, disk: 60, autostart: false, activate: true };
  settings[SETUP_KEY] = JSON.stringify(saved);
  status.run = { ...idle, state: "finished", code: 4, steps: ["checks"], log: "error: x" };
  await show();
  expect(await screen.findByRole("alert")).toHaveTextContent("the VM did not start");
  await waitFor(async () => expect(await button("Try again")).toBeEnabled());
  await fireEvent.click(await button("Try again"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("stack_setup", saved));
});

it("restarts the app after the installation", async () => {
  Object.assign(status, { setup: false, installed: "krun-lab-20261229-4", run: { ...idle, state: "finished", code: 0 } });
  await show();
  await waitFor(async () => expect(await button("Restart Packlama")).toBeEnabled());
  await fireEvent.click(await button("Restart Packlama"));
  await waitFor(() => expect(commands()).toContain("app_restart"));
  expect(commands().indexOf("stack_dismiss")).toBeLessThan(commands().indexOf("app_restart"));
});

it("copies only after showing the plan", async () => {
  Object.assign(status, { setup: false, adopted: true, installed: "krun-lab-20261229-4" });
  await show();
  expect(screen.queryByRole("button", { name: "Copy" })).toBeNull();
  await waitFor(async () => expect(await button("Show what would be copied")).toBeEnabled());
  await fireEvent.click(await button("Show what would be copied"));
  expect(await screen.findByText("Ready to copy: 1 volumes, 1 images.")).toBeInTheDocument();
  await fireEvent.click(await button("Copy"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("stack_migrate", { source: "desktop", images: true }));
});

it("offers no copy when the source cannot be read", async () => {
  Object.assign(status, { setup: false, adopted: true, installed: "krun-lab-20261229-4" });
  plan = { ok: false, lines: ["krun-migrate: cannot reach docker context 'desktop-linux' (is Docker Desktop running?)"] };
  await show();
  await waitFor(async () => expect(await button("Show what would be copied")).toBeEnabled());
  await fireEvent.click(await button("Show what would be copied"));
  expect(await screen.findByText(/cannot reach docker context/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Copy" })).toBeNull();
});

it("switches docker to the VM and ends the setup", async () => {
  Object.assign(status, { setup: false, adopted: true, installed: "krun-lab-20261229-4" });
  settings[SETUP_KEY] = "{}";
  await show();
  await waitFor(async () => expect(await button("Skip")).toBeEnabled());
  await fireEvent.click(await button("Skip"));
  await fireEvent.click(await button("Use the new VM"));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(commands()).toContain("stack_activate");
  expect(settings[SETUP_KEY]).toBe("");
});

it("makes docker independent of Docker Desktop", async () => {
  Object.assign(status, { setup: false, adopted: true, installed: "krun-lab-20261229-8" });
  const answer = invoke.getMockImplementation()!;
  invoke.mockImplementation(async (cmd: string, args?: { fix: boolean }) =>
    cmd === "stack_docker_tools" ? { ok: args?.fix, lines: [] } : answer(cmd));
  await show();
  await waitFor(async () => expect(await button("Skip")).toBeEnabled());
  await fireEvent.click(await button("Skip"));
  await fireEvent.click(await button("Install with Homebrew"));
  expect(await screen.findByText(/works without Docker Desktop/)).toBeInTheDocument();
});

it("does not mention Docker Desktop when it is not there", async () => {
  Object.assign(status, { setup: false, adopted: true, installed: "krun-lab-20261229-8" });
  info.sources = ["orbstack"];
  await show();
  await waitFor(async () => expect(await button("Skip")).toBeEnabled());
  await fireEvent.click(await button("Skip"));
  expect(await button("Use the new VM")).toBeInTheDocument();
  expect(commands()).not.toContain("stack_docker_tools");
});
