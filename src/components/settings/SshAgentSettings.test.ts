import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { invoke, toast } = vi.hoisted(() => ({ invoke: vi.fn(), toast: vi.fn() }));
vi.mock("../../lib/api/client", async (original) => ({ ...(await original<object>()), invokeThinShell: invoke, isTauri: () => true }));
vi.mock("../../lib/globalToast", () => ({ globalToast: toast }));

import SshAgentSettings from "./SshAgentSettings.svelte";

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

it("switches the agent on", async () => {
  invoke.mockImplementation(async (_cmd: string, args?: { on: boolean }) => args?.on ?? false);
  render(SshAgentSettings);
  const box = await screen.findByRole("checkbox");
  expect(box).not.toBeChecked();
  await fireEvent.click(box);
  await waitFor(() => expect(box).toBeEnabled());
  expect(invoke).toHaveBeenLastCalledWith("stack_ssh_agent", { on: true });
  expect(box).toBeChecked();
});

it("goes back and says why when the VM does not run", async () => {
  invoke.mockResolvedValueOnce(false).mockRejectedValueOnce("the VM does not run");
  render(SshAgentSettings);
  const box = await screen.findByRole("checkbox");
  await fireEvent.click(box);
  await waitFor(() => expect(toast).toHaveBeenCalledWith("error", "the VM does not run"));
  expect(box).not.toBeChecked();
});

it("offers nothing with an older VM package", async () => {
  invoke.mockRejectedValue("too old");
  render(SshAgentSettings);
  await waitFor(() => expect(invoke).toHaveBeenCalled());
  expect(screen.queryByRole("checkbox")).toBeNull();
});
