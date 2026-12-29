import { describe, it, expect } from "vitest";
import { containerProblem } from "./containerHealth";

describe("containerProblem", () => {
  it.each([
    ["running", "Up 2 hours (healthy)", null],
    ["running", "Up 2 hours", null],
    ["running", "Up 3 seconds (health: starting)", null],
    ["running", "Up 2 hours (unhealthy)", "unhealthy"],
    ["restarting", "Restarting (1) 5 seconds ago", "restarting"],
    ["exited", "Exited (0) 2 days ago", null],
  ])("%s / %s", (State, Status, expected) => {
    expect(containerProblem({ State, Status })).toBe(expected);
  });
});
