import type { DockerContainer } from "./api";

export type ContainerProblem = "unhealthy" | "restarting";

/** Docker keeps State "running" for a failing health check; only Status tells. */
export function containerProblem(c: Pick<DockerContainer, "State" | "Status">): ContainerProblem | null {
  if (c.State === "restarting") return "restarting";
  if (c.State === "running" && c.Status?.includes("(unhealthy)")) return "unhealthy";
  return null;
}
