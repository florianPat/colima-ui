<script lang="ts">
  import { startVm, stoppedVm, vmStart } from "../lib/startVm.svelte";
  import { t } from "../lib/i18n.svelte";

  let { strip = false, onStarted }: { strip?: boolean; onStarted?: () => void } = $props();

  let vm = $derived(stoppedVm());

  async function start(profile: string) {
    await startVm(profile);
    onStarted?.();
  }
</script>

{#if vm}
  <div class={{ "start-vm-strip": strip }}>
    {#if strip}
      <span>{t('vm.stopped', { name: vm.name, default: 'The VM "{name}" is off' })}</span>
    {/if}
    <button class="btn btn-primary" disabled={vmStart.busy} aria-busy={vmStart.busy} onclick={() => start(vm.name)}>
      {#if vmStart.busy}<span class="spinner"></span>{/if}
      {vmStart.busy ? t('vm.starting', { default: 'Starting VM…' }) : t('vm.start', { default: 'Start VM' })}
    </button>
  </div>
{/if}

<style>
  .start-vm-strip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 16px;
    margin-bottom: 24px;
    border: 1px solid var(--border-primary);
    border-radius: var(--radius-md);
    background: var(--bg-secondary);
  }

  .spinner {
    width: 14px;
    height: 14px;
  }
</style>
