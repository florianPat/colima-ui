<script lang="ts">
  import type { Snippet } from "svelte";
  import { dialogFocus } from "../lib/dialogFocus";

  let { label, width, onClose, children }: {
    label: string;
    width?: string;
    onClose: () => void;
    children: Snippet;
  } = $props();
</script>

<div class="modal-overlay" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
  <div class="modal" role="dialog" aria-modal="true" aria-label={label} tabindex="-1" style:width {@attach dialogFocus(() => onClose())}>
    {@render children()}
  </div>
</div>

<style>
  .modal:focus {
    outline: none;
  }
</style>
