<script lang="ts">
  import { onMount } from "svelte";
  import { invokeThinShell, isTauri } from "../../lib/api/client";
  import { globalToast } from "../../lib/globalToast";
  import SettingsSection from "./SettingsSection.svelte";

  type Mode = "off" | "on" | "mac-hosts";

  // Stays null when a VM package older than the setting is installed; then there is nothing to offer.
  let mode = $state<Mode | null>(null);
  let shared = $state(false);
  let macHosts = $state(false);
  let busy = $state(false);

  function show(value: Mode) {
    mode = value;
    shared = value !== "off";
    macHosts = value === "mac-hosts";
  }

  onMount(() => {
    if (isTauri()) invokeThinShell<Mode>("stack_ssh_agent").then(show, () => {});
  });

  async function apply() {
    const before = mode!;
    busy = true;
    try {
      show(await invokeThinShell<Mode>("stack_ssh_agent", { mode: !shared ? "off" : macHosts ? "mac-hosts" : "on" }));
    } catch (e) {
      show(before);
      globalToast("error", String(e));
    } finally {
      busy = false;
    }
  }
</script>

{#if mode !== null}
  <SettingsSection
    title="SSH Agent"
    description="Containers can use the SSH keys of your Mac without a mount or a variable in the project. The private keys stay on the Mac."
  >
    <label class="checkbox-label">
      <input type="checkbox" class="checkbox" bind:checked={shared} disabled={busy} onchange={apply} aria-describedby="ssh-agent-hint" />
      <span>Share the SSH agent with all containers</span>
    </label>
    <p class="checkbox-hint" id="ssh-agent-hint">
      Any container, also one from an image you do not know, can then sign in with your keys. Restart running containers for a change to take effect.
    </p>
    {#if mode !== "off"}
      <label class="checkbox-label">
        <input type="checkbox" class="checkbox" bind:checked={macHosts} disabled={busy} onchange={apply} aria-describedby="ssh-hosts-hint" />
        <span>Trust the servers in my known_hosts file</span>
      </label>
      <p class="checkbox-hint" id="ssh-hosts-hint">
        Replaces the built-in host keys of GitHub, GitLab, Bitbucket, Azure DevOps and Codeberg. Every container can then read which servers you know.
      </p>
    {/if}
  </SettingsSection>
{/if}
