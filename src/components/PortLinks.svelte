<script lang="ts">
  import { openExternal } from "../lib/external-links";
  import { publishedPorts } from "../lib/publishedPorts";

  let { ports }: { ports: string } = $props();
</script>

{#each publishedPorts(ports) as port, i (port.label)}
  {i > 0 ? ", " : ""}
  {#if port.url}
    <a
      href={port.url}
      title={port.url}
      onkeydown={(e) => e.stopPropagation()}
      onclick={(e) => { e.preventDefault(); e.stopPropagation(); void openExternal(port.url!); }}
    >{port.label}</a>
  {:else}{port.label}{/if}
{:else}—{/each}

<style>
  a {
    color: var(--accent-blue);
    text-decoration: none;
  }

  a:hover,
  a:focus-visible {
    text-decoration: underline;
  }
</style>
