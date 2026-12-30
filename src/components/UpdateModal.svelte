<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import { notesSince } from "../lib/releaseNotes";
  import {
    APP_VERSION,
    closeUpdatePopup,
    dismissStackRun,
    installStack,
    installUpdate,
    loadAffectedContainers,
    skipVersion,
    stackFailed,
    stackVersion,
    updates,
    type AffectedContainer,
  } from "../lib/updates.svelte";
  import AiMessageBody from "./ai/AiMessageBody.svelte";
  import StackRun from "./StackRun.svelte";

  const run = $derived(updates.status?.run);
  const notes = $derived(
    updates.available ? notesSince(updates.available.notes, APP_VERSION, updates.available.version) : [],
  );
  const view = $derived(
    updates.popup !== "stack"
      ? updates.popup
      : run?.state === "running" || updates.startingStack
        ? "running"
        : run?.state === "idle" || !run
          ? "offer"
          : "result",
  );

  let containers = $state<AffectedContainer[] | null>(null);
  let containersFailed = $state(false);
  $effect(() => {
    if (view !== "offer") return;
    containers = null;
    containersFailed = false;
    loadAffectedContainers().then(
      (list) => { containers = list; },
      () => { containersFailed = true; },
    );
  });
  const returning = $derived(containers?.filter((c) => c.returns) ?? []);
  const staying = $derived(containers?.filter((c) => !c.returns) ?? []);

  const title = $derived(
    view === "app"
      ? t("updates.app_title", { default: "ColimaUI {from} → {to}", from: APP_VERSION, to: updates.available?.version ?? "" })
      : view === "offer"
        ? t("updates.stack_title", {
            default: "VM package {from} → {to}",
            from: stackVersion(updates.status?.installed ?? null),
            to: stackVersion(updates.status?.bundled ?? null),
          })
        : view === "result"
          ? stackFailed()
            ? t("updates.stack_failed", { default: "VM package update failed" })
            : t("updates.stack_done", { default: "VM package is up to date" })
          : t("updates.stack_running", { default: "Updating the VM package" }),
  );

  function close() {
    if (updates.downloading) return;
    if (view === "result") void dismissStackRun();
    else closeUpdatePopup();
  }

  const focusDialog = (node: HTMLElement) => node.focus();
</script>

<svelte:window onkeydown={(e) => { if (view && e.key === "Escape") close(); }} />

{#if view}
  <div class="modal-overlay" role="presentation">
    <div class="modal update-modal" role="dialog" aria-modal="true" aria-labelledby="update-title" tabindex="-1" {@attach focusDialog}>
      <div class="modal-header">
        <span class="modal-title" id="update-title">{title}</span>
      </div>

      <div class="update-body">
        {#if view === "app"}
          <p>{t("updates.app_effect", { default: "ColimaUI restarts. Your containers keep running." })}</p>
          {#if updates.status?.updateNeedsAdmin}
            <p>{t("updates.app_needs_admin", { default: "macOS asks for an administrator's password, because ColimaUI is in a folder that your account cannot change. To update without it, quit ColimaUI, copy it to a folder named Applications in your home folder and open it from there." })}</p>
          {/if}
          <div class="update-notes">
            {#each notes as section (section.version)}
              <section>
                <h3>v{section.version}</h3>
                <AiMessageBody content={section.body} />
              </section>
            {:else}
              <p>{t("updates.no_notes", { default: "This release has no notes." })}</p>
            {/each}
          </div>
          {#if updates.downloading}
            <progress value={updates.progress} aria-label={t("updates.installing", { default: "Installing…" })}></progress>
          {/if}
        {:else if view === "offer"}
          <p>{t("updates.stack_effect", { default: "The update restarts the VM, sometimes twice. This takes a few minutes. All running containers stop." })}</p>
          {#if containersFailed}
            <p>{t("updates.containers_unknown", { default: "The running containers could not be read. Only those with the restart policy always or unless-stopped come back by themselves." })}</p>
          {:else if !containers}
            <p>{t("updates.containers_loading", { default: "Reading the running containers…" })}</p>
          {:else if !containers.length}
            <p>{t("updates.containers_none", { default: "No containers are running." })}</p>
          {/if}
          {#if staying.length}
            <h3>{t("updates.containers_stay", { default: "Stay stopped, start them yourself ({count})", count: staying.length })}</h3>
            <p class="update-names">{staying.map((c) => c.name).join(", ")}</p>
          {/if}
          {#if returning.length}
            <h3>{t("updates.containers_return", { default: "Come back by themselves ({count})", count: returning.length })}</h3>
            <p class="update-names">{returning.map((c) => c.name).join(", ")}</p>
          {/if}
        {:else if view === "running"}
          <p>{t("updates.running_hint", { default: "You can close this window or quit ColimaUI. The update continues." })}</p>
          <StackRun {run} labelledby="update-title" />
        {:else}
          {#if !stackFailed()}
            <p>{t("updates.done_hint", { default: "The VM runs with version {version}. Start the containers that have no restart policy yourself.", version: stackVersion(run?.bundle ?? null) })}</p>
          {/if}
          <StackRun {run} labelledby="update-title" />
        {/if}
        {#if updates.error}
          <p class="update-error" role="alert">{updates.error}</p>
        {/if}
      </div>

      <div class="modal-footer">
        {#if view === "app"}
          <button type="button" class="btn btn-ghost" disabled={updates.downloading} onclick={skipVersion}>
            {t("updates.skip", { default: "Skip this version" })}
          </button>
          <button type="button" class="btn btn-ghost" disabled={updates.downloading} onclick={close}>
            {t("updates.later", { default: "Later" })}
          </button>
          <button type="button" class="btn btn-primary" disabled={updates.downloading} onclick={installUpdate}>
            {updates.downloading ? t("updates.installing", { default: "Installing…" }) : t("updates.update", { default: "Update" })}
          </button>
        {:else if view === "offer"}
          <button type="button" class="btn btn-ghost" onclick={close}>{t("updates.later", { default: "Later" })}</button>
          <button type="button" class="btn btn-primary" onclick={installStack}>
            {t("updates.stack_now", { default: "Restart VM and update" })}
          </button>
        {:else}
          <button type="button" class="btn btn-ghost" onclick={close}>{t("updates.close", { default: "Close" })}</button>
          {#if view === "result" && stackFailed()}
            <button type="button" class="btn btn-primary" onclick={installStack}>
              {t("updates.retry", { default: "Try again" })}
            </button>
          {/if}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .update-modal {
    width: min(92vw, 600px);
    max-height: 86dvh;
    display: flex;
    flex-direction: column;
  }
  .update-modal:focus {
    outline: none;
  }
  .update-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    overflow-y: auto;
    font-size: var(--text-sm);
    line-height: 1.6;
    color: var(--text-secondary);
  }
  .update-body p,
  .update-body h3 {
    margin: 0;
  }
  .update-body h3 {
    font-size: var(--text-sm);
    color: var(--text-primary);
  }
  .update-notes {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .update-notes h3 {
    margin-bottom: 4px;
    padding-bottom: 4px;
    border-bottom: 1px solid var(--border-primary);
    font-size: var(--text-xl);
  }
  .update-names {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    overflow-wrap: anywhere;
  }
  progress {
    width: 100%;
    accent-color: var(--accent-blue);
  }
  .update-error {
    color: var(--accent-red);
    overflow-wrap: anywhere;
  }
</style>
