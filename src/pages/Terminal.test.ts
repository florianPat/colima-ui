import { describe, it, expect, vi } from "vitest";
import { render } from "@testing-library/svelte";
import Terminal from "./Terminal.svelte";
import { k8sApi } from "../lib/api";
import { uiState } from "../store.svelte";

vi.mock("../lib/api/client", async (original) => ({
  ...(await original<typeof import("../lib/api/client")>()),
  isTauri: () => true,
}));
vi.mock("./TerminalInstance.svelte", () => ({ default: () => {} }));

describe("Terminal page", () => {
  it("asks Kubernetes for pods once when it is opened", async () => {
    const pods = vi.spyOn(k8sApi, "pods").mockImplementation(async () => '{"items":[]}');
    uiState.currentPage = "terminal";
    const { unmount } = render(Terminal);

    await new Promise((resolve) => { setTimeout(resolve, 50); });
    unmount();
    expect(pods).toHaveBeenCalledTimes(1);
  });
});
