// @vitest-environment node

import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.mock("./env", () => ({ isRunningInTauri: () => false }));
import { cancelOllamaPull, ollama, pullOllamaModel, refreshOllama } from "./ollama.svelte";

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
let pull: (init: RequestInit) => Response | Promise<Response>;
let up = true;

function stream(chunks: string[], signal?: AbortSignal | null) {
  return new Response(new ReadableStream({
    start(controller) {
      chunks.forEach((chunk) => controller.enqueue(new TextEncoder().encode(chunk)));
      if (!signal) controller.close();
      signal?.addEventListener("abort", () => controller.error(signal.reason));
    },
  }));
}

beforeEach(() => {
  up = true;
  Object.assign(ollama, { loaded: false, version: null, models: [], pull: null, error: null });
  vi.stubGlobal("fetch", vi.fn(async (url: string, init: RequestInit) => {
    if (!up) throw new TypeError("Load failed");
    if (url.endsWith("/api/version")) return json({ version: "0.40.0" });
    if (url.endsWith("/api/tags")) return json({ models: [{ name: "a:1b", size: 5, details: { parameter_size: "1B" } }, { name: "b", size: 6 }] });
    if (url.endsWith("/api/ps")) return json({ models: [{ name: "b" }] });
    return pull(init);
  }));
});
afterEach(() => vi.unstubAllGlobals());

it("lists models and marks the loaded one", async () => {
  await refreshOllama();
  expect(ollama.models.map((m) => [m.name, m.parameters, m.loaded])).toEqual([["a:1b", "1B", false], ["b", "", true]]);
});

it("treats a refused connection as stopped", async () => {
  await refreshOllama();
  up = false;
  await refreshOllama();
  expect(ollama).toMatchObject({ loaded: true, version: null, models: [], error: null });
});

it("reads progress lines that are split between chunks", async () => {
  pull = () => stream(['{"status":"pulling abc","total":10,"comp', 'leted":5}\n{"status":"success"}\n']);
  await pullOllamaModel("a");
  expect(ollama).toMatchObject({ pull: null, error: null });
});

it.each([
  ["an unknown model", ['{"status":"pulling manifest"}\n{"error":"file does not exist"}\n'], /file does not exist/],
  ["a stream that ends early", ['{"status":"pulling abc","total":10,"completed":5}\n'], /ended early/],
])("reports %s", async (_, chunks, message) => {
  pull = () => stream(chunks);
  await pullOllamaModel("a");
  expect(ollama.error).toMatch(message);
});

it("shows progress and cancels without an error", async () => {
  pull = (init) => stream(['{"status":"pulling abc","total":10,"completed":5}\n'], init.signal);
  const done = pullOllamaModel("a");
  await vi.waitFor(() => expect(ollama.pull?.progress).toBe(0.5));
  cancelOllamaPull();
  await done;
  expect(ollama).toMatchObject({ pull: null, error: null });
});
