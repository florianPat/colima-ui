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

  const steps = $derived([
    { prefix: "checks", label: t("updates.step_checks", { default: "Check requirements" }) },
    { prefix: "installing", label: t("updates.step_copy", { default: "Copy files" }) },
    { prefix: "colima profile", label: t("updates.step_vm", { default: "Restart the VM" }) },
    { prefix: "guest provisioning", label: t("updates.step_guest", { default: "Set up the VM" }) },
    { prefix: "verification", label: t("updates.step_verify", { default: "Check the result" }) },
  ]);
  const currentStep = $derived(
    Math.max(0, steps.filter((s) => run?.steps.some((line) => line.startsWith(s.prefix))).length - 1),
  );

  const failure = $derived.by(() => {
    if (run?.state === "interrupted") {
      return t("updates.fail_interrupted", { default: "The update was interrupted, for example by a shutdown. Try again to finish it." });
    }
    switch (run?.code) {
      case 2:
        return t("updates.fail_2", { default: "A requirement is missing, so nothing was changed. The last line of the log names it." });
      case 3:
        return t("updates.fail_3", { default: "Copying the files failed. The VM was not restarted, but the package is incomplete." });
      case 4:
        return t("updates.fail_4", { default: "The new files are in place, but the VM did not start." });
      case 5:
        return t("updates.fail_5", { default: "The VM started, but setting it up failed. This step may need the internet." });
      case 6:
        return t("updates.fail_6", { default: "The update was installed, but the final check found a problem." });
      default:
        return t("updates.fail_other", { default: "The update stopped unexpectedly (exit code {code}).", code: run?.code ?? "?" });
    }
  });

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
  const scrollToEnd = (node: HTMLElement) => { node.scrollTop = node.scrollHeight; };
</script>

<svelte:window onkeydown={(e) => { if (view && e.key === "Escape") close(); }} />

{#snippet log(open: boolean)}
  {#if run?.log}
    <details {open}>
      <summary>{t("updates.log", { default: "Log" })}</summary>
      {#key run.log}
        <pre class="log-viewer update-log" {@attach scrollToEnd}>{run.log}</pre>
      {/key}
    </details>
  {/if}
{/snippet}

{#if view}
  <div class="modal-overlay" role="presentation">
    <div class="modal update-modal" role="dialog" aria-modal="true" aria-labelledby="update-title" tabindex="-1" {@attach focusDialog}>
      <div class="modal-header">
        <span class="modal-title" id="update-title">{title}</span>
      </div>

      <div class="update-body">
        {#if view === "app"}
          <p>{t("updates.app_effect", { default: "ColimaUI restarts. Your containers keep running." })}</p>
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
          <progress value={currentStep + 0.5} max={steps.length} aria-labelledby="update-title"></progress>
          <ol>
            {#each steps as step, i (step.prefix)}
              <li class={{ done: i < currentStep, current: i === currentStep }} aria-current={i === currentStep ? "step" : undefined}>
                {step.label}
              </li>
            {/each}
          </ol>
          {@render log(false)}
        {:else if stackFailed()}
          <p role="alert">{failure}</p>
          {@render log(true)}
        {:else}
          <p>{t("updates.done_hint", { default: "The VM runs with version {version}. Start the containers that have no restart policy yourself.", version: stackVersion(run?.bundle ?? null) })}</p>
          {@render log(false)}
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
  ol {
    margin: 0;
    padding-left: 20px;
    color: var(--text-muted);
  }
  .done {
    color: var(--accent-green);
  }
  .current {
    color: var(--text-primary);
    font-weight: 600;
  }
  .update-log {
    max-height: 240px;
    overflow: auto;
    white-space: pre-wrap;
    margin: 8px 0 0;
  }
  .update-error {
    color: var(--accent-red);
    overflow-wrap: anywhere;
  }
</style>
