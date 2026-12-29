import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("../../lib/api/client", async (original) => ({ ...(await original<object>()), invokeThinShell: invoke }));

import CopyBack from "./CopyBack.svelte";
import { refreshStatus, updates } from "../../lib/updates.svelte";

const idle = { state: "idle", bundle: "", code: null, steps: [], log: "" };
let migration: Record<string, unknown>;
let sources: string[];
const onClose = vi.fn();
const button = (name: string) => screen.findByRole("button", { name });

beforeEach(() => {
  vi.clearAllMocks();
  updates.status = null;
  migration = idle;
  sources = ["desktop"];
  invoke.mockImplementation(async (cmd: string, args?: { replace: boolean }) => {
    if (cmd === "stack_setup_info") return { sources };
    if (cmd === "update_status") return { run: idle, migration };
    if (cmd === "stack_copy_back_plan") {
      return { ok: true, lines: ["would copy new_db", args!.replace ? "would copy old_db and replace the one on desktop-linux" : "skip old_db: already exists on desktop-linux (use --force to replace)"] };
    }
    if (cmd === "stack_copy_back") migration = { ...idle, state: "finished", bundle: "back:desktop", code: 0, log: "copying new_db\n  ok" };
    if (cmd === "stack_migration_dismiss") migration = idle;
    return undefined;
  });
});
afterEach(cleanup);

it("warns about old volumes and copies after the plan", async () => {
  render(CopyBack, { onClose });
  await fireEvent.click(await button("Show what would be copied"));
  expect(await screen.findByText("1 volumes already exist there and keep their old contents.")).toBeInTheDocument();
  await fireEvent.click(await screen.findByRole("checkbox", { name: /Replace volumes/ }));
  expect(screen.queryByRole("button", { name: "Copy" })).toBeNull();
  await fireEvent.click(await button("Show what would be copied"));
  await fireEvent.click(await button("Copy"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("stack_copy_back", { target: "desktop", images: true, replace: true }));
  expect(await screen.findByText("The data was copied.")).toBeInTheDocument();
  await fireEvent.click(await button("Continue"));
  await waitFor(() => expect(onClose).toHaveBeenCalled());
});

it("shows a failed copy again after a restart of the app", async () => {
  migration = { ...idle, state: "finished", bundle: "back:desktop", code: 1, log: "skip x: in use" };
  await refreshStatus();
  render(CopyBack, { onClose });
  expect(await screen.findByRole("alert")).toHaveTextContent("Not everything was copied");
});

it("says when there is no other engine", async () => {
  sources = [];
  render(CopyBack, { onClose });
  expect(await screen.findByText(/No other Docker was found/)).toBeInTheDocument();
});
