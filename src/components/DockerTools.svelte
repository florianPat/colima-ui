<script lang="ts">
  import { onMount } from "svelte";
  import { invokeThinShell } from "../lib/api/client";
  import { t } from "../lib/i18n.svelte";

  interface Report {
    ok: boolean;
    lines: string[];
  }

  let report = $state<Report | null>(null);
  let installing = $state(false);
  let error = $state("");

  onMount(() => {
    // A VM package older than the check cannot answer; then there is nothing to offer.
    invokeThinShell<Report>("stack_docker_tools", { fix: false }).then((result) => { report = result; }, () => {});
  });

  async function install() {
    installing = true;
    error = "";
    try {
      report = await invokeThinShell<Report>("stack_docker_tools", { fix: true });
      if (!report.ok) error = report.lines.join("\n");
    } catch (e) {
      error = String(e);
    } finally {
      installing = false;
    }
  }
</script>

{#if report?.ok}
  <p role="status">{t("setup.desktop_free", { default: "The docker command works without Docker Desktop. Removing Docker Desktop deletes its volumes and images, so check your projects on the new VM first." })}</p>
{:else if report}
  <div class="notice">
    <p>{t("setup.desktop_needed", { default: "The docker command still needs programs from Docker Desktop. Install them with Homebrew to be able to remove Docker Desktop later." })}</p>
    <button type="button" class="btn btn-ghost" disabled={installing} onclick={install}>
      {installing ? t("setup.desktop_preparing", { default: "Installing…" }) : t("setup.desktop_prepare", { default: "Install with Homebrew" })}
    </button>
  </div>
{/if}
{#if error}
  <p role="alert">{error}</p>
{/if}

<style>
  p {
    font-size: var(--text-sm);
    color: var(--text-secondary);
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
</style>
