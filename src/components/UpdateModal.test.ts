import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { invoke, check, settings } = vi.hoisted(() => ({
  invoke: vi.fn(),
  check: vi.fn(),
  settings: {} as Record<string, string>,
}));
vi.mock("../lib/api/client", async (original) => ({ ...(await original<object>()), invokeThinShell: invoke }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check }));
vi.mock("../lib/env", () => ({ isRunningInTauri: () => true }));
vi.mock("../lib/settingsStore.svelte", () => ({
  getAppSetting: (key: string, fallback = "") => settings[key] ?? fallback,
  setAppSetting: async (key: string, value: string) => { settings[key] = value; },
}));

import UpdateModal from "./UpdateModal.svelte";
import { checkForUpdate, startUpdateChecks, updateHint, updates, type UpdateStatus } from "../lib/updates.svelte";

const idle = { state: "idle", bundle: "", code: null, steps: [], log: "" } as UpdateStatus["run"];
let status: UpdateStatus;
let stop = () => {};

const offer = (version: string, body = "") => ({ version, body, downloadAndInstall: vi.fn().mockResolvedValue(undefined) });
const commands = () => invoke.mock.calls.map(([cmd]) => cmd);

beforeEach(() => {
  vi.clearAllMocks();
  for (const key of Object.keys(settings)) delete settings[key];
  Object.assign(updates, { status: null, available: null, checking: false, downloading: false, error: null, popup: null });
  status = { updaterConfigured: true, updateNeedsAdmin: false, installed: "krun-lab-20261229-3", bundled: "krun-lab-20261229-3", offered: false, setup: false, adopted: true, run: idle, migration: idle };
  check.mockResolvedValue(null);
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "update_status") return structuredClone(status);
    if (cmd === "stack_containers") return [{ name: "web", returns: true }, { name: "db", returns: false }];
    return undefined;
  });
});

afterEach(() => {
  stop();
  stop = () => {};
  cleanup();
});

describe("app update", () => {
  it("renders hostile notes as text and drops javascript: links", async () => {
    check.mockResolvedValue(offer("99.0.0", '# v99.0.0\n\n<img src=x onerror="alert(1)"> <script>alert(2)</script>\n[click](javascript:alert(3))'));
    const { container } = render(UpdateModal);
    await checkForUpdate(true);
    await screen.findByText("v99.0.0");

    expect(container.querySelector("img, script")).toBeNull();
    expect(container.textContent).toContain('<img src=x onerror="alert(1)">');
    expect(screen.getByText("click").getAttribute("href")).not.toMatch(/javascript/i);
  });

  it("installs and restarts with one click", async () => {
    const update = offer("99.0.0");
    check.mockResolvedValue(update);
    render(UpdateModal);
    await checkForUpdate(true);
    await fireEvent.click(await screen.findByRole("button", { name: "Update" }));

    await waitFor(() => expect(commands()).toContain("app_restart"));
    expect(update.downloadAndInstall).toHaveBeenCalledTimes(1);
  });

  it("shows a failed install and does not restart", async () => {
    const update = offer("99.0.0");
    update.downloadAndInstall.mockRejectedValue("signature mismatch");
    check.mockResolvedValue(update);
    render(UpdateModal);
    await checkForUpdate(true);
    await fireEvent.click(await screen.findByRole("button", { name: "Update" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("signature mismatch");
    expect(commands()).not.toContain("app_restart");
  });

  it("keeps a skipped version quiet until somebody asks", async () => {
    check.mockResolvedValue(offer("98.0.0"));
    render(UpdateModal);
    stop = startUpdateChecks();
    await fireEvent.click(await screen.findByRole("button", { name: "Skip this version" }));

    await checkForUpdate(false);
    expect(updates.popup).toBeNull();
    expect(updateHint()).toBeNull();
    await checkForUpdate(true);
    expect(updates.popup).toBe("app");
  });

  it("says beforehand when macOS will ask for an administrator", async () => {
    check.mockResolvedValue(offer("99.0.0"));
    render(UpdateModal);
    await checkForUpdate(true);
    await screen.findByRole("button", { name: "Update" });
    expect(screen.queryByText(/administrator's password/)).toBeNull();
    status = { ...status, updateNeedsAdmin: true };
    await checkForUpdate(true);
    expect(await screen.findByText(/administrator's password/)).toBeTruthy();
  });

  it("makes no request without a key or when switched off", async () => {
    status.updaterConfigured = false;
    await checkForUpdate(true);
    status.updaterConfigured = true;
    settings["updates.enabled"] = "false";
    stop = startUpdateChecks();
    await waitFor(() => expect(updates.status?.updaterConfigured).toBe(true));
    expect(check).not.toHaveBeenCalled();
  });
});

describe("VM package", () => {
  it("asks first and names the containers", async () => {
    Object.assign(status, { offered: true, bundled: "krun-lab-20261229-10" });
    render(UpdateModal);
    stop = startUpdateChecks();

    expect(await screen.findByText("VM package 20261229-3 → 20261229-10")).toBeInTheDocument();
    expect(await screen.findByText("web")).toBeInTheDocument();
    expect(screen.getByText("db")).toBeInTheDocument();
    await fireEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(commands()).not.toContain("stack_install");
    expect(updateHint()).toBe("stack");
  });

  it("is asked after the app update, once", async () => {
    Object.assign(status, { offered: true, bundled: "krun-lab-20261229-10" });
    check.mockResolvedValue(offer("97.0.0"));
    render(UpdateModal);
    stop = startUpdateChecks();

    await screen.findByRole("button", { name: "Skip this version" });
    await fireEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(updates.popup).toBe("stack");
    await fireEvent.click(await screen.findByRole("button", { name: "Later" }));
    await checkForUpdate(true);
    await fireEvent.click(await screen.findByRole("button", { name: "Later" }));
    expect(updates.popup).toBeNull();
  });

  it("reconnects to a running update and reports its end", async () => {
    status.run = { state: "running", bundle: "krun-lab-20261229-4", code: null, steps: ["checks", "installing into /x"], log: "== checks\n" };
    render(UpdateModal);
    stop = startUpdateChecks();
    expect(await screen.findByText("Copy files")).toHaveAttribute("aria-current", "step");

    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(updates.popup).toBeNull();
    status.run = { ...status.run, state: "finished", code: 0 };
    expect(await screen.findByText("VM package is up to date", {}, { timeout: 3000 })).toBeInTheDocument();
  });

  it.each([
    [2, /nothing was changed/],
    [3, /Copying the files failed/],
    [4, /did not start/],
    [5, /setting it up failed/],
    [6, /final check/],
    [1, /exit code 1/],
    [null, /interrupted/],
  ])("explains exit code %s and starts again", async (code, message) => {
    status.offered = true;
    status.run = { state: code === null ? "interrupted" : "finished", bundle: "krun-lab-20261229-4", code, steps: ["checks"], log: "error: x" };
    render(UpdateModal);
    stop = startUpdateChecks();
    expect(await screen.findByRole("alert")).toHaveTextContent(message);
    expect(updateHint()).toBe("failed");
    await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(commands()).toContain("stack_install");
  });
});
