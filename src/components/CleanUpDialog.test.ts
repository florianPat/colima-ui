import { beforeEach, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";

const { gapOp } = vi.hoisted(() => ({ gapOp: vi.fn() }));
vi.mock("../lib/api/gapClient", () => ({ gapOp, gapExecute: vi.fn(), gapDecide: vi.fn(), gapSubscribe: vi.fn(() => () => {}) }));
vi.mock("../lib/globalToast", () => ({ globalToast: vi.fn() }));

import CleanUpDialog from "./CleanUpDialog.svelte";

const usage = {
  containers: { count: 2, bytes: 1024 },
  images: { count: 0, bytes: 0 },
  buildCache: { count: 5, bytes: 2048 },
  anonymousVolumes: { count: 3, bytes: 4096 },
  volumes: [],
};
const mutations = () => gapOp.mock.calls.filter(([kind]) => kind === "mutation").map(([, op]) => op);

beforeEach(() => {
  gapOp.mockReset();
  gapOp.mockImplementation(async (_kind: string, op: string) => (op === "diskUsage" ? usage : "ok"));
});

it("deletes only the build cache unless more is checked", async () => {
  const onClose = vi.fn();
  render(CleanUpDialog, { onClose });
  await fireEvent.click(await screen.findByRole("button", { name: "Delete (2 KB)" }));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(mutations()).toEqual(["pruneBuildCache"]);
});

it("removes containers last, so nothing beyond the shown volumes goes", async () => {
  const onClose = vi.fn();
  render(CleanUpDialog, { onClose });
  await fireEvent.click(await screen.findByRole("checkbox", { name: /Stopped containers/ }));
  await fireEvent.click(screen.getByRole("checkbox", { name: /anonymous volumes/ }));
  expect(screen.getByRole("checkbox", { name: /Unused images/ })).toBeDisabled();
  await fireEvent.click(screen.getByRole("button", { name: /^Delete/ }));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
  expect(mutations()).toEqual(["pruneVolumes", "pruneBuildCache", "pruneContainers"]);
});

it("stays open and names what failed", async () => {
  gapOp.mockImplementation(async (_kind: string, op: string) => {
    if (op === "diskUsage") return usage;
    throw new Error("daemon gone");
  });
  const onClose = vi.fn();
  render(CleanUpDialog, { onClose });
  await fireEvent.click(await screen.findByRole("button", { name: /^Delete/ }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Build cache: Error: daemon gone");
  expect(onClose).not.toHaveBeenCalled();
});
