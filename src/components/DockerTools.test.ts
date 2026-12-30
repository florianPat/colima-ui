import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, expect, it, vi } from "vitest";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("../lib/api/client", async (original) => ({ ...(await original<object>()), invokeThinShell: invoke }));

import DockerTools from "./DockerTools.svelte";

afterEach(() => { cleanup(); invoke.mockReset(); });

it("shows why the installation failed and allows another try", async () => {
  invoke.mockResolvedValueOnce({ ok: false, lines: [] }).mockResolvedValueOnce({ ok: false, lines: ["error: Homebrew is needed"] });
  render(DockerTools);
  await fireEvent.click(await screen.findByRole("button", { name: "Install with Homebrew" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Homebrew is needed");
  expect(screen.getByRole("button", { name: "Install with Homebrew" })).toBeEnabled();
});

it("shows nothing with a VM package that cannot answer", async () => {
  invoke.mockRejectedValueOnce("no such file");
  const { container } = render(DockerTools);
  await Promise.resolve();
  expect(container).toHaveTextContent("");
});
