import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, cleanup, screen, fireEvent, waitFor } from "@testing-library/svelte";

const { mockGapOp, mockGlobalToast } = vi.hoisted(() => ({
  mockGapOp: vi.fn(),
  mockGlobalToast: vi.fn(),
}));

vi.mock("../lib/api/gapClient", () => ({
  gapOp: mockGapOp,
  gapExecute: vi.fn(),
  gapDecide: vi.fn(),
  gapSubscribe: vi.fn(() => () => {}),
}));

vi.mock("../lib/globalToast", () => ({
  globalToast: mockGlobalToast,
}));

vi.mock("../store/capabilities.svelte", () => ({
  blockingCapability: vi.fn().mockReturnValue(undefined),
  capabilityNotice: vi.fn().mockReturnValue({ title: "", text: "" }),
}));

import Volumes from "./Volumes.svelte";
import { resourceState } from "../store.svelte";

describe("Volumes.svelte", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    resourceState.volumes = [
      {
        Name: "pg_data",
        Driver: "local",
        Mountpoint: "/var/lib/docker/volumes/pg_data/_data",
        Scope: "local",
        Labels: "",
      },
    ];
    resourceState.volumesLoading = false;
    mockGapOp.mockImplementation(async (_kind: string, op: string) => {
      if (op === "volumes") return resourceState.volumes;
      if (op === "runtimeInfo") return "docker";
      if (op === "inspectVolume") return '[{"Name":"pg_data"}]';
      return "ok";
    });
  });

  afterEach(() => {
    cleanup();
  });

  it("renders volume table rows and dispatches volume creation via GAP", async () => {
    render(Volumes);

    expect(await screen.findByText("pg_data")).toBeInTheDocument();
    const createToggle = screen.getByRole("button", { name: /New Volume|Create Volume/i });
    await fireEvent.click(createToggle);

    const nameInput = screen.getByPlaceholderText("my-volume");
    await fireEvent.input(nameInput, { target: { value: "redis_data" } });
    await fireEvent.click(screen.getByRole("button", { name: /^Create$/i }));

    await waitFor(() => {
      expect(mockGapOp).toHaveBeenCalledWith("mutation", "createVolume", {
        name: "redis_data",
        driver: "local",
      });
    });
  });

  it("shows size, project and use, sorts by size and folds anonymous volumes", async () => {
    const volume = (Name: string, Labels = "") => ({ Name, Driver: "local", Mountpoint: "", Scope: "local", Labels });
    const hash = "0a65b6cec8c4d95b687a499ece56265505e5d5535a70668b711839b87d20dfca";
    const volumes = [volume("a_small", "x=1,com.docker.compose.project=shop"), volume("b_big"), volume(hash, "com.docker.volume.anonymous=")];
    mockGapOp.mockImplementation(async (_kind: string, op: string) => {
      if (op === "volumes") return volumes;
      if (op === "diskUsage") {
        return { volumes: [
          { name: "a_small", bytes: 1024, containers: 1 },
          { name: "b_big", bytes: 2048, containers: 0 },
          { name: hash, bytes: 4096, containers: 0 },
        ] };
      }
      return "docker";
    });
    render(Volumes);

    expect(await screen.findByRole("row", { name: /a_small shop 1 KB 1 container/ })).toBeInTheDocument();
    expect(screen.getByRole("row", { name: /b_big — 2 KB unused/ })).toBeInTheDocument();
    expect(screen.queryByText("0a65b6cec8c4…")).not.toBeInTheDocument();

    await fireEvent.click(screen.getByRole("button", { name: /^Size/ }));
    expect(screen.getAllByRole("row")[1]).toHaveTextContent("b_big");

    await fireEvent.click(screen.getByRole("button", { name: /Anonymous volumes \(1\)/ }));
    expect(screen.getByText("0a65b6cec8c4…")).toBeInTheDocument();
  });
});
