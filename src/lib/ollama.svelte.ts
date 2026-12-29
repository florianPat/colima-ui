/** The Ollama of this Mac. It outlives the page, so a download continues when the user navigates away. */

import { invokeThinShell } from "./api/client";
import { isRunningInTauri } from "./env";

export const OLLAMA_URL = "http://127.0.0.1:11434";
/** Works although Ollama listens on the loopback address only: the VM's gateway forwards to it. */
export const OLLAMA_CONTAINER_URL = "http://host.docker.internal:11434";

export interface OllamaModel {
  name: string;
  size: number;
  parameters: string;
  quantization: string;
  loaded: boolean;
}

interface Tag {
  name: string;
  size: number;
  details?: { parameter_size?: string; quantization_level?: string };
}

export const ollama = $state({
  loaded: false,
  installation: null as "app" | "brew" | null,
  version: null as string | null,
  models: [] as OllamaModel[],
  pull: null as { name: string; status: string; progress: number | null } | null,
  error: null as string | null,
});

let abortPull: AbortController | null = null;

async function request(path: string, init?: RequestInit): Promise<Response> {
  const response = await fetch(OLLAMA_URL + path, init);
  if (response.ok) return response;
  const { error } = await response.json().catch(() => ({ error: undefined }));
  throw new Error(error ?? `Ollama: HTTP ${response.status}`);
}

const get = async <T>(path: string): Promise<T> => (await request(path, { signal: AbortSignal.timeout(3000) })).json();

export async function refreshOllama(): Promise<void> {
  if (isRunningInTauri()) ollama.installation = await invokeThinShell<"app" | "brew" | null>("ollama_installation");
  try {
    ollama.version = (await get<{ version: string }>("/api/version")).version;
  } catch {
    // Nobody listens: that is the state "stopped", not a failure.
    ollama.version = null;
    ollama.models = [];
    ollama.loaded = true;
    return;
  }
  const [tags, running] = await Promise.all([
    get<{ models: Tag[] }>("/api/tags"),
    get<{ models: { name: string }[] }>("/api/ps"),
  ]);
  const loaded = new Set(running.models.map((m) => m.name));
  ollama.models = tags.models.map((m) => ({
    name: m.name,
    size: m.size,
    parameters: m.details?.parameter_size ?? "",
    quantization: m.details?.quantization_level ?? "",
    loaded: loaded.has(m.name),
  }));
  ollama.loaded = true;
}

export async function switchOllama(on: boolean): Promise<void> {
  await invokeThinShell("ollama_switch", { on });
  for (let i = 0; i < 20; i++) {
    await refreshOllama();
    if ((ollama.version !== null) === on) return;
    await new Promise((resolve) => { setTimeout(resolve, 500); });
  }
  throw new Error(on ? "Ollama did not start." : "Ollama still runs, it was started somewhere else.");
}

export async function pullOllamaModel(name: string): Promise<void> {
  if (ollama.pull) return;
  ollama.pull = { name, status: "", progress: null };
  ollama.error = null;
  abortPull = new AbortController();
  try {
    const response = await request("/api/pull", {
      method: "POST",
      body: JSON.stringify({ model: name }),
      signal: abortPull.signal,
    });
    const reader = response.body!.pipeThrough(new TextDecoderStream()).getReader();
    let rest = "";
    let finished = false;
    for (;;) {
      const { done, value } = await reader.read();
      const lines = (rest + (value ?? "")).split("\n");
      rest = done ? "" : lines.pop()!;
      for (const line of lines.filter(Boolean)) {
        const message = JSON.parse(line) as { status?: string; error?: string; total?: number; completed?: number };
        if (message.error) throw new Error(message.error);
        finished = message.status === "success";
        ollama.pull = {
          name,
          status: message.status ?? "",
          progress: message.total ? (message.completed ?? 0) / message.total : null,
        };
      }
      if (done) break;
    }
    if (!finished) throw new Error("The download ended early.");
  } catch (e) {
    if (!abortPull.signal.aborted) ollama.error = String(e);
  } finally {
    ollama.pull = null;
    abortPull = null;
    await refreshOllama();
  }
}

/** Ollama keeps the finished parts, a later download continues there. */
export const cancelOllamaPull = () => abortPull?.abort();

export async function deleteOllamaModel(name: string): Promise<void> {
  await request("/api/delete", { method: "DELETE", body: JSON.stringify({ model: name }) });
  await refreshOllama();
}
