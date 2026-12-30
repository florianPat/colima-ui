import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, expect, it, vi } from "vitest";
import type { SystemInfo } from "../lib/api";
import { dashboardState } from "../store.svelte";
import Models from "./Models.svelte";

vi.mock("../lib/api", async (original) => ({
  ...(await original<typeof import("../lib/api")>()),
  modelsApi: { listModels: vi.fn().mockResolvedValue([]) },
  colimaApi: { listInstances: vi.fn().mockResolvedValue([]) },
}));
vi.mock("../components/OllamaPanel.svelte", () => ({ default: () => {} }));

const runner = () => screen.getByRole<HTMLSelectElement>("combobox").value;
const answer = (default_profile: string) => { dashboardState.systemInfo = { default_profile } as SystemInfo; };

beforeEach(() => { dashboardState.systemInfo = null; });

it("offers Ollama on the krun stack although the page opened before the backend answered", async () => {
  render(Models);
  expect(runner()).toBe("");
  answer("krun");
  await vi.waitFor(() => expect(runner()).toBe("ollama"));
});

it("keeps the runner the user chose when the backend answers again", async () => {
  answer("krun");
  render(Models);
  await fireEvent.change(screen.getByRole("combobox"), { target: { value: "ramalama" } });
  answer("krun");
  await new Promise((resolve) => { setTimeout(resolve, 20); });
  expect(runner()).toBe("ramalama");
});
