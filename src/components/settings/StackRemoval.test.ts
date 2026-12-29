import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { invoke, confirm } = vi.hoisted(() => ({ invoke: vi.fn(), confirm: vi.fn() }));
vi.mock("../../lib/api/client", async (original) => ({ ...(await original<object>()), invokeThinShell: invoke }));
vi.mock("../../store/confirm.svelte", () => ({ confirm }));

import StackRemoval from "./StackRemoval.svelte";

let active: boolean;
let plan: { ok: boolean; lines: string[] };
let removed: { ok: boolean; lines: string[] };
const commands = () => invoke.mock.calls.map(([cmd]) => cmd);
const button = (name: string) => screen.findByRole("button", { name });

beforeEach(() => {
  vi.clearAllMocks();
  active = true;
  plan = { ok: true, lines: ["volumes (1):", "  shop_db"] };
  removed = { ok: true, lines: [] };
  invoke.mockImplementation(async (cmd: string, args?: { on: boolean }) => {
    if (cmd === "stack_active") return active;
    if (cmd === "stack_switch") { active = args!.on; return { ok: true, lines: ['time="x" level=info msg="stopping"', "docker context: desktop-linux"] }; }
    if (cmd === "stack_uninstall_plan") return plan;
    if (cmd === "stack_uninstall") return removed;
    return cmd === "update_status" ? { run: { state: "idle" }, migration: { state: "idle", bundle: "" } } : undefined;
  });
});
afterEach(cleanup);

it("switches back and to the VM again", async () => {
  render(StackRemoval);
  await fireEvent.click(await button("Stop and use the previous Docker"));
  expect(await screen.findByText("docker context: desktop-linux")).toBeInTheDocument();
  await fireEvent.click(await button("Use this VM again"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("stack_switch", { on: true }));
});

it("deletes only after the list and a confirmation", async () => {
  render(StackRemoval);
  expect(screen.queryByRole("button", { name: "Delete VM and data" })).toBeNull();
  await fireEvent.click(await button("Uninstall VM"));
  expect(await screen.findByText(/shop_db/)).toBeInTheDocument();
  confirm.mockResolvedValueOnce(false);
  await fireEvent.click(await button("Delete VM and data"));
  await waitFor(async () => expect(await button("Delete VM and data")).toBeEnabled());
  expect(commands()).not.toContain("stack_uninstall");
  confirm.mockResolvedValueOnce(true);
  await fireEvent.click(await button("Delete VM and data"));
  await waitFor(() => expect(commands()).toContain("app_restart"));
});

it("offers no deletion when the list failed", async () => {
  plan = { ok: false, lines: ["error: unknown option --dry-run"] };
  render(StackRemoval);
  await fireEvent.click(await button("Uninstall VM"));
  expect(await screen.findByText(/unknown option/)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Delete VM and data" })).toBeNull();
});

it("shows why the deletion failed and does not restart", async () => {
  removed = { ok: false, lines: ["error: still mounted"] };
  confirm.mockResolvedValueOnce(true);
  render(StackRemoval);
  await fireEvent.click(await button("Uninstall VM"));
  await fireEvent.click(await button("Delete VM and data"));
  expect(await screen.findByRole("alert")).toHaveTextContent("still mounted");
  expect(commands()).not.toContain("app_restart");
});

it("keeps the Homebrew packages when asked to", async () => {
  plan.lines.push("Homebrew packages (1):", "  docker");
  confirm.mockResolvedValueOnce(true);
  render(StackRemoval);
  await fireEvent.click(await button("Uninstall VM"));
  await fireEvent.click(await screen.findByRole("checkbox", { name: /Also remove the Homebrew packages/ }));
  await fireEvent.click(await button("Delete VM and data"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("stack_uninstall", { keepTools: true }));
});
