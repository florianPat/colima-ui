<script lang="ts">
  import { onMount } from "svelte";
  import { invokeThinShell } from "../../lib/api/client";
  import { t } from "../../lib/i18n.svelte";
  import { refreshStatus, updates } from "../../lib/updates.svelte";

  let { onClose }: { onClose: () => void } = $props();

  interface Report {
    ok: boolean;
    lines: string[];
  }

  let targets = $state<string[] | null>(null);
  let target = $state("");
  let images = $state(true);
  let replace = $state(false);
  let plan = $state<Report | null>(null);
  let busy = $state(false);
  let error = $state("");

  const run = $derived(updates.status?.migration);
  const own = $derived(run?.bundle.startsWith("back:") ?? false);
  const failed = $derived(run?.state === "interrupted" || (run?.state === "finished" && run.code !== 0));
  const lines = $derived(run?.log.trimEnd().split("\n") ?? []);
  const canCopy = $derived(plan?.lines.some((line) => /^would (copy|pull) /.test(line)) ?? false);
  const existing = $derived(plan?.lines.filter((line) => line.startsWith("skip ") && line.includes(": already exists on ")).length ?? 0);

  const engineName = (id: string) =>
    id === "desktop" ? "Docker Desktop" : id === "orbstack" ? "OrbStack" : id.replace(/^colima:?/, "Colima ").trim();

  async function act(action: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = "";
    try {
      await action();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  onMount(() => act(async () => {
    targets = (await invokeThinShell<{ sources: string[] }>("stack_setup_info")).sources;
    target = targets[0] ?? "";
  }));

  const options = () => ({ target, images, replace });
  const changed = () => { plan = null; };
  const check = () => act(async () => { plan = await invokeThinShell<Report>("stack_copy_back_plan", options()); });
  const copy = () => act(async () => {
    await invokeThinShell("stack_copy_back", options());
    plan = null;
    await refreshStatus();
  });
  const finish = () => act(async () => {
    if (own) {
      await invokeThinShell("stack_migration_dismiss");
      await refreshStatus();
    }
    onClose();
  });
</script>

<div class="copy-back">
  {#if own && run?.state === "running"}
    <p role="status">{t("setup.copying_hint", { default: "The copy continues even if you quit Packlama." })}</p>
    <pre class="log-viewer">{lines[lines.length - 1]}</pre>
  {:else if own && run?.state !== "idle"}
    <p role={failed ? "alert" : "status"}>
      {failed
        ? t("setup.copy_partly", { default: "Not everything was copied. The log names what is missing. You can check again and copy the rest." })
        : t("setup.copy_done", { default: "The data was copied." })}
    </p>
    <pre class="log-viewer">{run?.log}</pre>
    <button type="button" class="btn btn-primary" disabled={busy} onclick={finish}>{t("setup.continue", { default: "Continue" })}</button>
  {:else if targets?.length === 0}
    <p>{t("removal.no_target", { default: "No other Docker was found. Install Docker Desktop or another engine and start it first." })}</p>
    <button type="button" class="btn btn-ghost" onclick={finish}>{t("common.close", { default: "Close" })}</button>
  {:else if targets}
    <p>{t("removal.copy_hint", { default: "Copies volumes and images. The other Docker must be running. Stop the containers of this VM first, their volumes are skipped otherwise." })}</p>
    <fieldset disabled={busy}>
      <legend>{t("removal.copy_to", { default: "Copy to" })}</legend>
      {#each targets as id (id)}
        <label class="checkbox-label">
          <input type="radio" name="copy-target" value={id} bind:group={target} onchange={changed} />
          <span>{engineName(id)}</span>
        </label>
      {/each}
    </fieldset>
    <label class="checkbox-label">
      <input type="checkbox" class="checkbox" bind:checked={images} disabled={busy} onchange={changed} />
      <span>{t("setup.images", { default: "Copy images too" })}</span>
    </label>
    <label class="checkbox-label">
      <input type="checkbox" class="checkbox" bind:checked={replace} disabled={busy} onchange={changed} />
      <span>{t("removal.replace", { default: "Replace volumes that already exist there. Their present contents are deleted." })}</span>
    </label>
    {#if existing}
      <p role="alert">{t("removal.existing", { default: "{count} volumes already exist there and keep their old contents.", count: existing })}</p>
    {/if}
    {#if plan}
      <pre class="log-viewer">{plan.lines.join("\n")}</pre>
    {/if}
    <div class="actions">
      <button type="button" class="btn btn-ghost" disabled={busy} onclick={finish}>{t("common.cancel", { default: "Cancel" })}</button>
      <button type="button" class={["btn", canCopy ? "btn-ghost" : "btn-primary"]} disabled={busy} onclick={check}>
        {busy ? t("setup.planning", { default: "Reading the source…" }) : t("setup.show_plan", { default: "Show what would be copied" })}
      </button>
      {#if canCopy}
        <button type="button" class="btn btn-primary" disabled={busy} onclick={copy}>{t("setup.copy", { default: "Copy" })}</button>
      {/if}
    </div>
  {/if}
  {#if error}
    <p role="alert">{error}</p>
  {/if}
</div>

<style>
  .copy-back {
    margin-block: 10px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-block: 6px;
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
  }
  legend,
  p {
    font-size: var(--text-sm);
    color: var(--text-secondary);
    overflow-wrap: anywhere;
  }
  pre {
    max-height: 280px;
    overflow: auto;
    white-space: pre-wrap;
  }
</style>
