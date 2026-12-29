<script lang="ts">
  import { onMount } from "svelte";
  import { invokeThinShell } from "../../lib/api/client";
  import { t } from "../../lib/i18n.svelte";
  import { refreshStatus } from "../../lib/updates.svelte";
  import { confirm } from "../../store/confirm.svelte";

  interface Report {
    ok: boolean;
    lines: string[];
  }

  let active = $state<boolean | null>(null);
  let working = $state<"" | "switch" | "plan" | "uninstall">("");
  let plan = $state<Report | null>(null);
  let result = $state<Report | null>(null);
  let error = $state("");

  async function act(kind: "switch" | "plan" | "uninstall", action: () => Promise<unknown>) {
    if (working) return;
    working = kind;
    error = "";
    try {
      await action();
    } catch (e) {
      error = String(e);
    } finally {
      working = "";
    }
  }

  /** Colima's own log lines help only when something failed. */
  const readable = ({ ok, lines }: Report) => lines.filter((line) => !ok || !line.startsWith("time=")).join("\n");

  const loadActive = async () => { active = await invokeThinShell<boolean>("stack_active"); };
  onMount(() => { loadActive().catch((e) => { error = String(e); }); });

  const switchEngine = () => act("switch", async () => {
    plan = null;
    result = await invokeThinShell<Report>("stack_switch", { on: !active });
    await loadActive();
  });

  const showPlan = () => act("plan", async () => {
    result = null;
    plan = await invokeThinShell<Report>("stack_uninstall_plan");
  });

  const uninstall = () => act("uninstall", async () => {
    const yes = await confirm({
      title: t("removal.confirm_title", { default: "Delete the VM and its data?" }),
      message: t("removal.confirm", { default: "All volumes, containers and images in this VM are deleted. This cannot be undone." }),
      confirmText: t("removal.delete", { default: "Delete VM and data" }),
      variant: "danger",
    });
    if (!yes) return;
    const report = await invokeThinShell<Report>("stack_uninstall");
    if (!report.ok) throw new Error(report.lines.join("\n"));
    await refreshStatus();
    await invokeThinShell("app_restart");
  });
</script>

<div class="actions">
  {#if active !== null}
    <button type="button" class="btn btn-ghost" disabled={working !== ""} onclick={switchEngine}>
      {working === "switch"
        ? t("removal.switching", { default: "Switching…" })
        : active
          ? t("removal.back", { default: "Stop and use the previous Docker" })
          : t("removal.again", { default: "Use this VM again" })}
    </button>
  {/if}
  <button type="button" class="btn btn-ghost" disabled={working !== ""} onclick={showPlan}>
    {t("removal.uninstall", { default: "Uninstall VM" })}
  </button>
</div>
{#if active}
  <p>{t("removal.back_hint", { default: "Switching back keeps the VM and its data. You can use it again at any time." })}</p>
{/if}
{#if result}
  <pre class="log-viewer" role={result.ok ? "status" : "alert"}>{readable(result)}</pre>
{/if}
{#if plan}
  <pre class="log-viewer">{plan.lines.join("\n")}</pre>
  <div class="actions">
    <button type="button" class="btn btn-ghost" disabled={working !== ""} onclick={() => { plan = null; }}>
      {t("removal.keep", { default: "Keep the VM" })}
    </button>
    {#if plan.ok}
      <button type="button" class="btn btn-danger" disabled={working !== ""} onclick={uninstall}>
        {working === "uninstall" ? t("removal.deleting", { default: "Deleting…" }) : t("removal.delete", { default: "Delete VM and data" })}
      </button>
    {/if}
  </div>
{/if}
{#if error}
  <p role="alert">{error}</p>
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-block: 6px;
  }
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
