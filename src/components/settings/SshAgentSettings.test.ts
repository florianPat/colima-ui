import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { invoke, toast } = vi.hoisted(() => ({ invoke: vi.fn(), toast: vi.fn() }));
vi.mock("../../lib/api/client", async (original) => ({ ...(await original<object>()), invokeThinShell: invoke, isTauri: () => true }));
vi.mock("../../lib/globalToast", () => ({ globalToast: toast }));

import SshAgentSettings from "./SshAgentSettings.svelte";

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

it("switches the agent on, then to the host keys of the Mac, then off", async () => {
  invoke.mockImplementation(async (_cmd: string, args?: { mode: string }) => args?.mode ?? "off");
  render(SshAgentSettings);
  const agent = await screen.findByRole("checkbox", { name: /Share the SSH agent/ });
  expect(agent).not.toBeChecked();
  expect(screen.queryByRole("checkbox", { name: /known_hosts/ })).toBeNull();
  await fireEvent.click(agent);
  expect(invoke).toHaveBeenLastCalledWith("stack_ssh_agent", { mode: "on" });
  const hosts = await screen.findByRole("checkbox", { name: /known_hosts/ });
  await waitFor(() => expect(hosts).toBeEnabled());
  expect(hosts).not.toBeChecked();
  await fireEvent.click(hosts);
  expect(invoke).toHaveBeenLastCalledWith("stack_ssh_agent", { mode: "mac-hosts" });
  await waitFor(() => expect(agent).toBeEnabled());
  await fireEvent.click(agent);
  expect(invoke).toHaveBeenLastCalledWith("stack_ssh_agent", { mode: "off" });
});

it("goes back and says why when the VM does not run", async () => {
  invoke.mockResolvedValueOnce("off").mockRejectedValueOnce("the VM does not run");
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
