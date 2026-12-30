<script lang="ts">
  import { onMount } from "svelte";
  import { invokeThinShell, isTauri } from "../../lib/api/client";
  import { globalToast } from "../../lib/globalToast";
  import SettingsSection from "./SettingsSection.svelte";

  // Stays null when a VM package older than the setting is installed; then there is nothing to offer.
  let on = $state<boolean | null>(null);
  let busy = $state(false);

  onMount(() => {
    if (isTauri()) invokeThinShell<boolean>("stack_ssh_agent").then((value) => { on = value; }, () => {});
  });

  async function toggle(event: Event & { currentTarget: HTMLInputElement }) {
    const box = event.currentTarget;
    busy = true;
    try {
      on = await invokeThinShell<boolean>("stack_ssh_agent", { on: box.checked });
    } catch (e) {
      globalToast("error", String(e));
    } finally {
      box.checked = on === true;
      busy = false;
    }
  }
</script>

{#if on !== null}
  <SettingsSection
    title="SSH Agent"
    description="Containers can use the SSH keys of your Mac without a mount or a variable in the project. The private keys stay on the Mac."
  >
    <label class="checkbox-label">
      <input type="checkbox" class="checkbox" checked={on} disabled={busy} onchange={toggle} aria-describedby="ssh-agent-hint" />
      <span>Share the SSH agent with all containers</span>
    </label>
    <p class="checkbox-hint" id="ssh-agent-hint">
      Any container, also one from an image you do not know, can then sign in with your keys. Restart running containers for a change to take effect.
    </p>
  </SettingsSection>
{/if}
