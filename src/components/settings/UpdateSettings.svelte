<script lang="ts">
  import { onMount } from "svelte";
  import { isRunningInTauri } from "../../lib/env";
  import { openExternal, REPO_URL } from "../../lib/external-links";
  import { t } from "../../lib/i18n.svelte";
  import { setAppSetting } from "../../lib/settingsStore.svelte";
  import {
    APP_VERSION,
    checkForUpdate,
    openUpdatePopup,
    refreshStatus,
    stackVersion,
    updates,
    UPDATES_ENABLED_KEY,
    updatesEnabled,
  } from "../../lib/updates.svelte";
  import DockerTools from "../DockerTools.svelte";
  import Icon from "../Icon.svelte";
  import StackRemoval from "./StackRemoval.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const inApp = isRunningInTauri();
  const configured = $derived(updates.status?.updaterConfigured ?? false);
  const busy = $derived(updates.status?.run.state === "running");

  onMount(() => {
    if (inApp) refreshStatus().catch((e) => console.warn("Update status unavailable:", e));
  });
</script>

<SettingsSection title={t("updates.title", { default: "Updates" })}>
  {#if !inApp}
    <p>{t("updates.browser_only", { default: "Automatic updates are available in the desktop app." })}</p>
  {:else}
    <div class="update-row">
      <span>Packlama</span>
      <span class="update-version">
        {APP_VERSION}{updates.available ? ` → ${updates.available.version}` : ""}
      </span>
      {#if updates.available}
        <button type="button" class="btn btn-primary" onclick={() => openUpdatePopup("app")}>
          {t("updates.show", { default: "Show update" })}
        </button>
      {/if}
    </div>
    {#if updates.status?.installed}
      <div class="update-row">
        <span>{t("updates.stack", { default: "VM package" })}</span>
        <span class="update-version">
          {stackVersion(updates.status.installed)}{updates.status.offered ? ` → ${stackVersion(updates.status.bundled)}` : ""}
        </span>
        {#if updates.status.offered || busy}
          <button type="button" class="btn btn-primary" onclick={() => openUpdatePopup("stack")}>
            {t("updates.show", { default: "Show update" })}
          </button>
        {/if}
      </div>
      {#if !busy}
        <DockerTools />
        <StackRemoval />
      {/if}
    {:else if updates.status?.setup}
      <div class="update-row">
        <span>{t("updates.stack", { default: "VM package" })}</span>
        <span class="update-version">{t("setup.missing", { default: "not installed" })}</span>
        <button type="button" class="btn btn-primary" onclick={() => openUpdatePopup("stack")}>
          {t("setup.start", { default: "Set up" })}
        </button>
      </div>
    {/if}

    {#if configured}
      <label class="checkbox-label">
        <input
          type="checkbox"
          class="checkbox"
          checked={updatesEnabled()}
          onchange={(e) => setAppSetting(UPDATES_ENABLED_KEY, String(e.currentTarget.checked))}
        />
        <span>{t("updates.auto", { default: "Check for updates automatically" })}</span>
      </label>
      <p class="checkbox-hint">
        {t("updates.auto_hint", { default: "At start and once a day. GitHub sees your IP address when Packlama checks." })}
      </p>
    {:else if updates.status}
      <p>{t("updates.no_key", { default: "This build has no update key, so Packlama cannot update itself. New versions are on GitHub." })}</p>
    {/if}
  {/if}

  <div class="update-row">
    {#if configured}
      <button type="button" class="btn btn-ghost" disabled={updates.checking || updates.downloading} onclick={() => checkForUpdate(true)}>
        <Icon name="Refresh" size={14} />
        {updates.checking
          ? t("updates.checking", { default: "Checking…" })
          : t("updates.check", { default: "Check for updates" })}
      </button>
    {/if}
    <button type="button" class="btn btn-ghost" onclick={() => void openExternal(`${REPO_URL}/releases`)}>
      {t("updates.open_releases", { default: "Open GitHub Releases" })}
    </button>
    <span role="status">
      {#if updates.upToDate}
        {t("updates.up_to_date_version", { default: "You are on the latest version (v{version}).", version: APP_VERSION })}
      {/if}
    </span>
  </div>
  {#if updates.error && !updates.popup}
    <p role="alert">
      {t("updates.check_failed", { default: "Could not check for updates." })} {updates.error}
    </p>
    <p>{t("updates.network_hint", { default: "Could not reach GitHub. Check your internet connection or proxy settings (HTTPS_PROXY / SSL_CERT_FILE), or download releases manually on GitHub." })}</p>
  {/if}
</SettingsSection>

<style>
  .update-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    min-height: 36px;
    margin-block: 6px;
    font-size: var(--text-sm);
  }
  .update-version {
    font-family: var(--font-mono);
    color: var(--text-secondary);
  }
  p {
    font-size: var(--text-sm);
    color: var(--text-secondary);
    overflow-wrap: anywhere;
  }
</style>
