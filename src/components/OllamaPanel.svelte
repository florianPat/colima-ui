<script lang="ts">
  import { activateProvider, setProviderField } from "../lib/aiProviderConfig";
  import { sysMethods } from "../lib/api";
  import { isRunningInTauri } from "../lib/env";
  import { formatBytes } from "../lib/formatters";
  import { globalToast } from "../lib/globalToast";
  import { t } from "../lib/i18n.svelte";
  import {
    cancelOllamaPull,
    deleteOllamaModel,
    ollama,
    OLLAMA_CONTAINER_URL,
    OLLAMA_URL,
    pullOllamaModel,
    refreshOllama,
    switchOllama,
  } from "../lib/ollama.svelte";
  import { setAppSetting } from "../lib/settingsStore.svelte";
  import { setVisibleInterval } from "../lib/visibleInterval";
  import { uiState } from "../store.svelte";
  import { confirm } from "../store/confirm.svelte";
  import Icon from "./Icon.svelte";

  const SUGGESTED = ["llama3.2", "qwen2.5-coder:7b", "gemma3", "deepseek-r1:8b"];

  let name = $state("");
  let busy = $state(false);
  const running = $derived(ollama.version !== null);

  async function act(action: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    ollama.error = null;
    try {
      await action();
    } catch (e) {
      ollama.error = String(e);
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    const refresh = () => { refreshOllama().catch((e) => { ollama.error = String(e); }); };
    refresh();
    return setVisibleInterval(refresh, 10_000);
  });

  const install = () => act(async () => {
    const result = await sysMethods.installDep("ollama", "brew");
    if (!result.success) throw new Error(result.output);
    await switchOllama(true);
  });

  function pull(e: SubmitEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    void pullOllamaModel(name.trim());
    name = "";
  }

  async function remove(model: string) {
    const yes = await confirm({
      title: t("ollama.delete_title", { default: "Delete model" }),
      message: t("ollama.delete_confirm", { default: "Delete {name}? To use it again you have to download it.", name: model }),
      confirmText: t("ollama.delete", { default: "Delete" }),
      variant: "danger",
    });
    if (yes) await act(() => deleteOllamaModel(model));
  }

  function useInAssistant(model: string) {
    activateProvider("ollama-local");
    setProviderField("ollama-local", "model", model);
    void setAppSetting("ai_provider", "ollama-local");
    void setAppSetting("ai_model", model);
    uiState.aiPanelOpen = true;
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      globalToast("success", t("ollama.copied", { default: "Address copied" }), { record: false });
    } catch {
      globalToast("info", t("errors.copy_failed", { default: "Could not access the clipboard" }));
    }
  }
</script>

{#snippet address(label: string, url: string)}
  <div class="row">
    <span class="label">{label}</span>
    <code>{url}</code>
    <button type="button" class="btn btn-ghost" onclick={() => copy(url)}>{t("ollama.copy", { default: "Copy" })}</button>
  </div>
{/snippet}

<section class="card">
  <div class="row">
    <strong role="status">
      {running
        ? t("ollama.running", { default: "Ollama {version} is running", version: ollama.version ?? "" })
        : !ollama.loaded
          ? t("ollama.checking", { default: "Checking Ollama…" })
          : ollama.installation || !isRunningInTauri()
            ? t("ollama.stopped", { default: "Ollama is not running" })
            : t("ollama.missing", { default: "Ollama is not installed" })}
    </strong>
    {#if ollama.loaded && isRunningInTauri()}
      {#if running && ollama.installation}
        <button type="button" class="btn btn-ghost" disabled={busy || !!ollama.pull} onclick={() => act(() => switchOllama(false))}>
          {t("ollama.stop", { default: "Stop" })}
        </button>
      {:else if ollama.installation}
        <button type="button" class="btn btn-primary" disabled={busy} onclick={() => act(() => switchOllama(true))}>
          {busy ? t("ollama.starting", { default: "Starting…" }) : t("ollama.start", { default: "Start" })}
        </button>
      {:else if !running}
        <button type="button" class="btn btn-primary" disabled={busy} onclick={install}>
          {busy ? t("ollama.installing", { default: "Installing…" }) : t("ollama.install", { default: "Install with Homebrew" })}
        </button>
      {/if}
    {/if}
  </div>
  <p>{t("ollama.why_mac", { default: "Ollama runs on the Mac, not in the VM, because only there it can use the whole graphics chip." })}</p>
  {#if running}
    {@render address(t("ollama.from_mac", { default: "From the Mac" }), OLLAMA_URL)}
    {@render address(t("ollama.from_container", { default: "From a container" }), OLLAMA_CONTAINER_URL)}
  {/if}
  {#if ollama.error}
    <p class="error" role="alert">{ollama.error}</p>
  {/if}
</section>

{#if running}
  <section class="card">
    <h2>{t("ollama.download", { default: "Download a model" })}</h2>
    {#if ollama.pull}
      <div class="row">
        <span>{ollama.pull.name}</span>
        <progress value={ollama.pull.progress} aria-label={ollama.pull.name}></progress>
        <span class="label">
          {ollama.pull.progress === null ? ollama.pull.status : `${Math.floor(ollama.pull.progress * 100)} %`}
        </span>
        <button type="button" class="btn btn-ghost" onclick={cancelOllamaPull}>{t("ollama.cancel", { default: "Cancel" })}</button>
      </div>
      <p>{t("ollama.parts", { default: "A model has several parts, the percentage counts for the current one." })}</p>
    {:else}
      <form class="row" onsubmit={pull}>
        <input
          class="input"
          bind:value={name}
          list="ollama-suggested"
          aria-label={t("ollama.model_name", { default: "Model name" })}
          placeholder="llama3.2"
          autocomplete="off"
          spellcheck="false"
        />
        <datalist id="ollama-suggested">
          {#each SUGGESTED as model (model)}<option value={model}></option>{/each}
        </datalist>
        <button type="submit" class="btn btn-primary" disabled={!name.trim()}>{t("ollama.pull", { default: "Download" })}</button>
      </form>
    {/if}
  </section>

  <section class="card">
    <h2>{t("ollama.installed", { default: "Installed models" })}</h2>
    {#each ollama.models as model (model.name)}
      <div class="row model">
        <span class="name">{model.name}</span>
        {#if model.loaded}
          <span class="badge badge-running">{t("ollama.in_memory", { default: "in memory" })}</span>
        {/if}
        <span class="label">{[formatBytes(model.size), model.parameters, model.quantization].filter(Boolean).join(" · ")}</span>
        <button type="button" class="btn btn-ghost" onclick={() => useInAssistant(model.name)}>
          {t("ollama.use", { default: "Use in the AI assistant" })}
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon"
          disabled={busy}
          aria-label={t("ollama.delete_named", { default: "Delete {name}", name: model.name })}
          onclick={() => remove(model.name)}
        >
          <Icon name="Trash" size={14} />
        </button>
      </div>
    {:else}
      <p>{t("ollama.none", { default: "No model yet. llama3.2 is a small one to start with, about 2 GB." })}</p>
    {/each}
  </section>
{/if}

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 12px;
    font-size: var(--text-sm);
  }
  .row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }
  h2 {
    margin: 0;
    font-size: var(--text-base);
  }
  p {
    margin: 0;
    color: var(--text-secondary);
  }
  .label {
    color: var(--text-muted);
  }
  code {
    font-family: var(--font-mono);
  }
  .name {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .model + .model {
    padding-top: 10px;
    border-top: 1px solid var(--border-primary);
  }
  .input {
    flex: 1;
    min-width: 200px;
  }
  progress {
    flex: 1;
    min-width: 120px;
    accent-color: var(--accent-blue);
  }
  .error {
    color: var(--accent-red);
    overflow-wrap: anywhere;
  }
</style>
