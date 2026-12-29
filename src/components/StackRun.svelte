<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import type { DetachedRun } from "../lib/updates.svelte";

  let { run, labelledby }: { run: DetachedRun | undefined; labelledby: string } = $props();

  const steps = $derived([
    { prefix: "checks", label: t("updates.step_checks", { default: "Check requirements" }) },
    { prefix: "installing", label: t("updates.step_copy", { default: "Copy files" }) },
    { prefix: "colima profile", label: t("updates.step_vm", { default: "Start the VM" }) },
    { prefix: "guest provisioning", label: t("updates.step_guest", { default: "Set up the VM" }) },
    { prefix: "verification", label: t("updates.step_verify", { default: "Check the result" }) },
  ]);
  const currentStep = $derived(
    Math.max(0, steps.filter((s) => run?.steps.some((line) => line.startsWith(s.prefix))).length - 1),
  );
  const failed = $derived(run?.state === "interrupted" || (run?.state === "finished" && run.code !== 0));
  const finished = $derived(run?.state === "finished" && run.code === 0);

  const failure = $derived.by(() => {
    if (run?.state === "interrupted") {
      return t("updates.fail_interrupted", { default: "The installation was interrupted, for example by a shutdown. Try again to finish it." });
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
        return t("updates.fail_6", { default: "The files are installed, but the final check found a problem." });
      default:
        return t("updates.fail_other", { default: "The installation stopped unexpectedly (exit code {code}).", code: run?.code ?? "?" });
    }
  });

  const scrollToEnd = (node: HTMLElement) => { node.scrollTop = node.scrollHeight; };
</script>

{#if failed}
  <p role="alert">{failure}</p>
{:else if !finished}
  <progress value={currentStep + 0.5} max={steps.length} aria-labelledby={labelledby}></progress>
  <ol>
    {#each steps as step, i (step.prefix)}
      <li class={{ done: i < currentStep, current: i === currentStep }} aria-current={i === currentStep ? "step" : undefined}>
        {step.label}
      </li>
    {/each}
  </ol>
{/if}
{#if run?.log}
  <details open={failed}>
    <summary>{t("updates.log", { default: "Log" })}</summary>
    {#key run.log}
      <pre class="log-viewer update-log" {@attach scrollToEnd}>{run.log}</pre>
    {/key}
  </details>
{/if}

<style>
  p {
    margin: 0;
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
</style>
