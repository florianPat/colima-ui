<script lang="ts">
  import type { Snippet } from "svelte";
  import { globalToast } from "../lib/globalToast";
  import { t } from "../lib/i18n.svelte";
  import { parseLog } from "../lib/logLines";

  let { text, controls }: { text: string; controls?: Snippet } = $props();

  let search = $state("");
  let wrap = $state(true);
  let follow = $state(true);

  let lines = $derived(parseLog(text));
  let shown = $derived(
    search ? lines.filter((line) => line.text.toLowerCase().includes(search.toLowerCase())) : lines,
  );

  const scrollToEnd = (node: HTMLElement) => {
    if (follow && shown.length) node.scrollTop = node.scrollHeight;
  };

  async function copy() {
    try {
      await navigator.clipboard.writeText(shown.map((line) => line.text).join("\n"));
      globalToast("success", t("logs.copied", { default: "Log copied" }), { record: false });
    } catch {
      globalToast("info", t("errors.copy_failed", { default: "Could not access the clipboard" }));
    }
  }
</script>

<div class="log-toolbar">
  {@render controls?.()}
  <input
    type="search"
    class="input"
    bind:value={search}
    placeholder={t("logs.search", { default: "Show only lines with…" })}
    aria-label={t("logs.search", { default: "Show only lines with…" })}
  />
  <label><input type="checkbox" class="checkbox" bind:checked={wrap} /> {t("logs.wrap", { default: "Wrap lines" })}</label>
  <label><input type="checkbox" class="checkbox" bind:checked={follow} /> {t("logs.follow", { default: "Follow" })}</label>
  <button class="btn btn-ghost" disabled={!shown.length} onclick={copy}>{t("logs.copy", { default: "Copy" })}</button>
</div>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class={["log-viewer", { nowrap: !wrap }]}
  role="region"
  aria-label={t("logs.title", { default: "Log" })}
  tabindex="0"
  {@attach scrollToEnd}
>
  {#each shown as line (line.number)}
    <div class={["log-line", line.level && `log-${line.level}`]}><span class="log-number">{line.number}</span>{line.text}</div>
  {:else}
    {search ? t("logs.no_match", { default: "No line contains this text" }) : t("logs.empty", { default: "No logs available" })}
  {/each}
</div>

<style>
  .log-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-bottom: 12px;
    font-size: var(--text-xs);
  }

  .log-toolbar input[type="search"] {
    flex: 1 1 160px;
    width: auto;
  }

  .log-toolbar label {
    display: flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }

  .log-toolbar .btn {
    padding: 4px 8px;
    font-size: var(--text-xs);
  }

  .log-viewer {
    max-height: 50vh;
    overflow: auto;
  }

  .nowrap {
    white-space: pre;
  }

  .nowrap .log-line {
    width: max-content;
    min-width: 100%;
  }

  .log-number {
    margin-right: 8px;
    color: var(--text-muted);
    user-select: none;
  }
</style>
