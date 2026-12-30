<script lang="ts">
  import { onMount } from "svelte";
  import { dockerApi, systemApi, volumesApi, type DiskUsage } from "../lib/api";
  import { formatBytes } from "../lib/formatters";
  import { globalToast } from "../lib/globalToast";
  import { t } from "../lib/i18n.svelte";
  import Modal from "./Modal.svelte";

  let { onClose }: { onClose: () => void } = $props();

  type Part = "anonymousVolumes" | "images" | "buildCache" | "containers";

  let usage = $state<DiskUsage | null>(null);
  let error = $state("");
  let busy = $state(false);
  let checked = $state<Record<Part, boolean>>({ anonymousVolumes: false, images: false, buildCache: true, containers: false });

  // Containers go last: removing them first would turn more images and volumes into unused ones than the dialog shows.
  const parts: { id: Part; label: string; hint: string; prune: () => Promise<unknown> }[] = $derived([
    {
      id: "anonymousVolumes",
      label: t("cleanup.volumes", { default: "Unused anonymous volumes" }),
      hint: t("cleanup.volumes_hint", { default: "Their data is lost. Named volumes stay, delete those on the Volumes page." }),
      prune: volumesApi.pruneVolumes,
    },
    {
      id: "images",
      label: t("cleanup.images", { default: "Unused images" }),
      hint: t("cleanup.images_hint", { default: "Images without a container. Docker downloads or builds them again when needed." }),
      prune: dockerApi.pruneImages,
    },
    {
      id: "buildCache",
      label: t("cleanup.build_cache", { default: "Build cache" }),
      hint: t("cleanup.build_cache_hint", { default: "The next build of each image takes longer." }),
      prune: dockerApi.pruneBuildCache,
    },
    {
      id: "containers",
      label: t("cleanup.containers", { default: "Stopped containers" }),
      hint: t("cleanup.containers_hint", { default: "Also those of stopped projects. Files inside the containers are lost, volumes stay." }),
      prune: dockerApi.pruneContainers,
    },
  ]);

  let chosen = $derived(parts.filter((part) => checked[part.id] && usage?.[part.id].count));
  let total = $derived(chosen.reduce((sum, part) => sum + (usage?.[part.id].bytes ?? 0), 0));

  async function load() {
    try {
      usage = await systemApi.diskUsage();
      error = "";
    } catch (e) {
      error = String(e);
    }
  }

  onMount(load);

  function close() {
    if (!busy) onClose();
  }

  async function cleanUp() {
    busy = true;
    const failures: string[] = [];
    for (const part of chosen) {
      try {
        await part.prune();
      } catch (e) {
        failures.push(`${part.label}: ${e}`);
      }
    }
    busy = false;
    if (failures.length) {
      await load();
      error = failures.join("\n");
    } else {
      globalToast("success", t("cleanup.done", { default: "Clean-up finished" }));
      onClose();
    }
  }
</script>

<Modal label={t("cleanup.title", { default: "Clean up" })} width="min(520px, 95vw)" onClose={close}>
  <div class="modal-header"><h2 class="modal-title">{t("cleanup.title", { default: "Clean up" })}</h2></div>

  {#if usage}
    <ul>
      {#each parts as part (part.id)}
        {const { count, bytes } = $derived(usage[part.id])}
        <li>
          <label>
            <input type="checkbox" class="checkbox" bind:checked={checked[part.id]} disabled={busy || count === 0} />
            <span>
              <strong>{part.label}</strong> ({count})
              <small>{part.hint}</small>
            </span>
            <span class="size">{formatBytes(bytes)}</span>
          </label>
        </li>
      {/each}
    </ul>
  {:else if !error}
    <p>{t("cleanup.loading", { default: "Calculating sizes…" })}</p>
  {/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  <div class="modal-footer">
    <button class="btn btn-ghost" disabled={busy} onclick={close}>{t("cleanup.cancel", { default: "Cancel" })}</button>
    <button class="btn btn-danger" disabled={busy || !chosen.length} aria-busy={busy} onclick={cleanUp}>
      {busy
        ? t("cleanup.running", { default: "Cleaning up…" })
        : t("cleanup.delete", { default: "Delete ({size})", size: formatBytes(total) })}
    </button>
  </div>
</Modal>

<style>
  ul {
    display: grid;
    gap: 14px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  label {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    font-size: var(--text-sm);
    cursor: pointer;
  }

  small {
    display: block;
    margin-top: 2px;
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }

  .size {
    margin-left: auto;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .error {
    color: var(--accent-red);
    font-size: var(--text-sm);
    white-space: pre-line;
  }
</style>
