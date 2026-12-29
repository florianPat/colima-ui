<script lang="ts">
  import { onMount } from "svelte";
  import { sysMethods } from "../lib/api";
  import { invokeThinShell } from "../lib/api/client";
  import { t } from "../lib/i18n.svelte";
  import { getAppSetting, setAppSetting } from "../lib/settingsStore.svelte";
  import { refreshStatus, SETUP_KEY, updates } from "../lib/updates.svelte";
  import StackRun from "./StackRun.svelte";

  let { onClose }: { onClose: () => void } = $props();

  /** Mirrors `SetupInfo` in `src-tauri/src/commands/stack.rs`. */
  interface SetupInfo {
    cpus: number;
    memory: number;
    disk: number;
    maxCpus: number;
    maxMemory: number;
    freeGib: number | null;
    dockerCli: boolean;
    sources: string[];
  }
  interface Plan {
    ok: boolean;
    lines: string[];
  }

  let info = $state<SetupInfo | null>(null);
  let options = $state({ cpus: 4, memory: 4, disk: 100, autostart: true, activate: true });
  let busy = $state(false);
  let error = $state("");
  let source = $state("");
  let images = $state(true);
  let plan = $state<Plan | null>(null);
  let dataDone = $state(false);
  let tools = $state<Plan | null>(null);
  let preparing = $state(false);

  const status = $derived(updates.status);
  const run = $derived(status?.run);
  const migration = $derived(status?.migration);
  const installed = $derived(!status?.setup && (run?.state === "idle" || (run?.state === "finished" && run.code === 0)));
  const phase = $derived.by(() => {
    if (migration && migration.state !== "idle") return "data";
    if (run && run.state !== "idle") return "install";
    if (status?.setup) return "check";
    if (!status?.adopted) return "install";
    return dataDone || info?.sources.length === 0 ? "done" : "data";
  });
  const phases = $derived([
    { id: "check", label: t("setup.phase_check", { default: "Check" }) },
    { id: "install", label: t("setup.phase_install", { default: "Install" }) },
    { id: "data", label: t("setup.phase_data", { default: "Data" }) },
    { id: "done", label: t("setup.phase_done", { default: "Done" }) },
  ]);
  const phaseIndex = $derived(phases.findIndex((p) => p.id === phase));

  const isVolume = (line: string) => line.startsWith("would copy ") && !line.startsWith("would copy local image ");
  const isImage = (line: string) => line.startsWith("would pull ") || line.startsWith("would copy local image ");
  const wholeDisk = $derived(plan?.lines.some((line) => line.startsWith("would stop ")) ?? false);
  const volumeCount = $derived(plan?.lines.filter(isVolume).length ?? 0);
  const imageCount = $derived(plan?.lines.filter(isImage).length ?? 0);
  const canCopy = $derived(wholeDisk || volumeCount + imageCount > 0);

  const migrationLines = $derived(migration?.log.trimEnd().split("\n") ?? []);
  const copied = $derived(migrationLines.filter((line) => /^(copying|pulling) /.test(line) && !line.startsWith("copying image ")).length);
  const migrationFailed = $derived(migration?.state === "interrupted" || (migration?.state === "finished" && migration.code !== 0));

  const engineName = (id: string) =>
    id === "desktop" ? "Docker Desktop" : id === "orbstack" ? "OrbStack" : id.replace(/^colima:?/, "Colima ").trim();

  async function act(action: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    error = "";
    try {
      await action();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function loadInfo() {
    info = await invokeThinShell<SetupInfo>("stack_setup_info");
    source ||= info.sources[0] ?? "";
  }

  onMount(() => act(async () => {
    await loadInfo();
    const saved = getAppSetting(SETUP_KEY);
    if (saved) Object.assign(options, JSON.parse(saved));
    else if (info) Object.assign(options, { cpus: info.cpus, memory: info.memory, disk: info.disk, activate: !info.sources.length });
  }));

  const installDocker = () => act(async () => {
    for (const name of ["docker", "docker-compose", "docker-buildx", "docker-credential-helper"] as const) {
      const result = await sysMethods.installDep(name, "brew");
      if (!result.success) throw new Error(result.output);
    }
    await loadInfo();
  });

  const install = () => act(async () => {
    await setAppSetting(SETUP_KEY, JSON.stringify(options));
    await invokeThinShell("stack_setup", { ...options });
    await refreshStatus();
  });

  const restart = () => act(async () => {
    await invokeThinShell("stack_dismiss");
    if (status?.adopted) await refreshStatus();
    else await invokeThinShell("app_restart");
  });

  const loadPlan = () => act(async () => {
    plan = null;
    await invokeThinShell("stack_migration_dismiss");
    await refreshStatus();
    plan = await invokeThinShell<Plan>("stack_migration_plan", { source, images });
  });

  const migrate = () => act(async () => {
    await invokeThinShell("stack_migrate", { source, images });
    await refreshStatus();
  });

  const finishData = () => act(async () => {
    await invokeThinShell("stack_migration_dismiss");
    await refreshStatus();
    dataDone = true;
  });

  const close = () => act(async () => {
    await setAppSetting("colimaui_setup_complete", "true");
    await setAppSetting(SETUP_KEY, "");
    onClose();
  });

  $effect(() => {
    if (phase === "done" && info?.sources.includes("desktop")) {
      // A VM package older than the check cannot answer; then there is nothing to offer.
      invokeThinShell<Plan>("stack_docker_tools", { fix: false }).then((result) => { tools = result; }, () => {});
    }
  });

  const prepareRemoval = () => act(async () => {
    preparing = true;
    try {
      tools = await invokeThinShell<Plan>("stack_docker_tools", { fix: true });
      if (!tools.ok) throw new Error(tools.lines.join("\n"));
    } finally {
      preparing = false;
    }
  });

  const activate = () => act(async () => {
    await invokeThinShell("stack_activate");
    // `act` ignores nested calls, so this closes only after the switch worked.
    setTimeout(close);
  });
</script>

<div class="wizard-overlay">
  <div class="wizard-card setup" role="dialog" aria-modal="true" aria-labelledby="setup-title">
    <ol class="phases">
      {#each phases as p, i (p.id)}
        <li class={{ done: i < phaseIndex, current: i === phaseIndex }} aria-current={i === phaseIndex ? "step" : undefined}>{p.label}</li>
      {/each}
    </ol>

    {#if phase === "check"}
      <img src="/colima_icon.png" alt="" class="wizard-logo" />
      <h2 id="setup-title">{t("setup.check_title", { default: "Set up Docker on this Mac" })}</h2>
      <p>{t("setup.check_intro", { default: "ColimaUI installs its VM package into your home folder. It needs no administrator password and leaves other Docker installations unchanged." })}</p>
      {#if info}
        {#if info.sources.length}
          <p>{t("setup.found", { default: "Found: {engines}. You can copy existing data in the next step.", engines: info.sources.map(engineName).join(", ") })}</p>
        {/if}
        {#if info.freeGib !== null}
          <p>{t("setup.free", { default: "{free} GB free, at least 15 GB are needed.", free: info.freeGib })}</p>
        {/if}
        {#if !info.dockerCli}
          <div class="notice" role="alert">
            <p>{t("setup.no_docker", { default: "The docker command is missing. ColimaUI can install it with Homebrew." })}</p>
            <button type="button" class="btn btn-primary" disabled={busy} onclick={installDocker}>
              {t("setup.install_docker", { default: "Install docker" })}
            </button>
          </div>
        {/if}
        <details>
          <summary>
            {t("setup.vm_size", { default: "VM: {cpus} CPUs, {memory} GB memory, up to {disk} GB disk", cpus: options.cpus, memory: options.memory, disk: options.disk })}
          </summary>
          <div class="sizes">
            <label>{t("setup.cpus", { default: "CPUs" })}
              <input class="input" type="number" min="1" max={info.maxCpus} bind:value={options.cpus} />
            </label>
            <label>{t("setup.memory", { default: "Memory (GB)" })}
              <input class="input" type="number" min="2" max={info.maxMemory} bind:value={options.memory} />
            </label>
            <label>{t("setup.disk", { default: "Disk (GB)" })}
              <input class="input" type="number" min="20" max="2000" bind:value={options.disk} />
            </label>
          </div>
        </details>
        <label class="checkbox-label">
          <input type="checkbox" class="checkbox" bind:checked={options.autostart} />
          <span>{t("setup.autostart", { default: "Start the VM at login" })}</span>
        </label>
      {/if}
    {:else if phase === "install"}
      <h2 id="setup-title">
        {installed
          ? t("setup.installed_title", { default: "The VM is running" })
          : run?.state === "interrupted" || run?.state === "finished"
            ? t("setup.failed_title", { default: "The installation failed" })
            : t("setup.install_title", { default: "Installing the VM package" })}
      </h2>
      {#if installed}
        <p>{t("setup.restart_hint", { default: "ColimaUI restarts once to connect to the new VM." })}</p>
      {:else if run?.state === "running"}
        <p>{t("setup.running_hint", { default: "This takes a few minutes. It continues even if you quit ColimaUI." })}</p>
      {/if}
      <StackRun {run} labelledby="setup-title" />
    {:else if phase === "data"}
      <h2 id="setup-title">{t("setup.data_title", { default: "Copy existing Docker data" })}</h2>
      {#if migration?.state === "running"}
        <p>{t("setup.copying_hint", { default: "The copy continues even if you quit ColimaUI." })}</p>
        <progress value={plan && !wholeDisk ? copied : undefined} max={Math.max(1, volumeCount + imageCount)} aria-labelledby="setup-title"></progress>
        <p class="mono">{migrationLines[migrationLines.length - 1]}</p>
      {:else if migration && migration.state !== "idle"}
        <p role={migrationFailed ? "alert" : "status"}>
          {migration.state === "interrupted"
            ? t("setup.copy_interrupted", { default: "The copy was interrupted. Check again and copy the rest." })
            : migrationFailed
              ? t("setup.copy_partly", { default: "Not everything was copied. The log names what is missing. You can check again and copy the rest." })
              : t("setup.copy_done", { default: "The data was copied." })}
        </p>
        <details open={migrationFailed}>
          <summary>{t("updates.log", { default: "Log" })}</summary>
          <pre class="log-viewer">{migration.log}</pre>
        </details>
      {:else}
        <p>{t("setup.data_intro", { default: "The source is only read. Volumes and images are copied. Containers are not, you create them again with docker compose up." })}</p>
        <fieldset disabled={busy}>
          <legend>{t("setup.copy_from", { default: "Copy from" })}</legend>
          {#each info?.sources ?? [] as id (id)}
            <label class="checkbox-label">
              <input type="radio" name="setup-source" value={id} bind:group={source} onchange={() => { plan = null; }} />
              <span>{engineName(id)}</span>
            </label>
          {/each}
        </fieldset>
        <label class="checkbox-label">
          <input type="checkbox" class="checkbox" bind:checked={images} disabled={busy} onchange={() => { plan = null; }} />
          <span>{t("setup.images", { default: "Copy images too" })}</span>
        </label>
        {#if busy && !plan}
          <p role="status">{t("setup.planning", { default: "Reading the source…" })}</p>
        {/if}
        {#if plan}
          <p role="status">
            {wholeDisk
              ? t("setup.plan_disk", { default: "The whole data disk is cloned, with containers. The other Colima profile is stopped for this." })
              : canCopy
                ? t("setup.plan", { default: "Ready to copy: {volumes} volumes, {images} images.", volumes: volumeCount, images: imageCount })
                : plan.ok
                  ? t("setup.plan_empty", { default: "There is nothing left to copy." })
                  : t("setup.plan_failed", { default: "Copying is not possible yet. The details name the reason." })}
          </p>
          {#if canCopy && !plan.ok}
            <p role="alert">{t("setup.plan_partly", { default: "Some volumes are in use and will be skipped. Stop their containers and check again to include them." })}</p>
          {/if}
          <details open={!plan.ok}>
            <summary>{t("setup.details", { default: "Details" })}</summary>
            <pre class="log-viewer">{plan.lines.join("\n")}</pre>
          </details>
        {/if}
      {/if}
    {:else}
      <h2 id="setup-title">{t("setup.done_title", { default: "Docker is ready" })}</h2>
      {#if info?.sources.length}
        <p>{t("setup.activate_hint", { default: "Should the docker command in the terminal use the new VM? You can switch back at any time with docker context use." })}</p>
      {:else}
        <p>{t("setup.done_hint", { default: "The docker command in the terminal uses the new VM." })}</p>
      {/if}
      {#if tools?.ok}
        <p role="status">{t("setup.desktop_free", { default: "The docker command works without Docker Desktop. Removing Docker Desktop deletes its volumes and images, so check your projects on the new VM first." })}</p>
      {:else if tools}
        <div class="notice">
          <p>{t("setup.desktop_needed", { default: "The docker command still needs programs from Docker Desktop. Install them with Homebrew to be able to remove Docker Desktop later." })}</p>
          <button type="button" class="btn btn-ghost" disabled={busy} onclick={prepareRemoval}>
            {preparing ? t("setup.desktop_preparing", { default: "Installing…" }) : t("setup.desktop_prepare", { default: "Install with Homebrew" })}
          </button>
        </div>
      {/if}
    {/if}

    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    <div class="wizard-actions">
      {#if phase === "check"}
        <button type="button" class="btn btn-ghost" disabled={busy} onclick={close}>{t("updates.later", { default: "Later" })}</button>
        <button type="button" class="btn btn-primary" disabled={busy || !info?.dockerCli} onclick={install}>
          {t("setup.start", { default: "Set up" })}
        </button>
      {:else if phase === "install" && installed}
        <button type="button" class="btn btn-primary" disabled={busy} onclick={restart}>{t("setup.restart", { default: "Restart ColimaUI" })}</button>
      {:else if phase === "install" && run?.state !== "running"}
        <button type="button" class="btn btn-ghost" disabled={busy} onclick={close}>{t("updates.later", { default: "Later" })}</button>
        <button type="button" class="btn btn-primary" disabled={busy} onclick={install}>{t("updates.retry", { default: "Try again" })}</button>
      {:else if phase === "data" && migration?.state !== "running"}
        {#if migration?.state === "idle"}
          <button type="button" class="btn btn-ghost" disabled={busy} onclick={finishData}>{t("setup.skip", { default: "Skip" })}</button>
          <button type="button" class={["btn", canCopy ? "btn-ghost" : "btn-primary"]} disabled={busy || !source} onclick={loadPlan}>
            {plan ? t("setup.check_again", { default: "Check again" }) : t("setup.show_plan", { default: "Show what would be copied" })}
          </button>
          {#if canCopy}
            <button type="button" class="btn btn-primary" disabled={busy} onclick={migrate}>{t("setup.copy", { default: "Copy" })}</button>
          {/if}
        {:else}
          {#if migrationFailed}
            <button type="button" class="btn btn-ghost" disabled={busy || !source} onclick={loadPlan}>{t("setup.check_again", { default: "Check again" })}</button>
          {/if}
          <button type="button" class="btn btn-primary" disabled={busy} onclick={finishData}>{t("setup.continue", { default: "Continue" })}</button>
        {/if}
      {:else if phase === "done"}
        {#if info?.sources.length}
          <button type="button" class="btn btn-ghost" disabled={busy} onclick={close}>{t("setup.keep", { default: "Keep the current engine" })}</button>
          <button type="button" class="btn btn-primary" disabled={busy} onclick={activate}>{t("setup.activate", { default: "Use the new VM" })}</button>
        {:else}
          <button type="button" class="btn btn-primary" disabled={busy} onclick={close}>{t("setup.finish", { default: "Finish" })}</button>
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .setup {
    display: flex;
    flex-direction: column;
    gap: 12px;
    font-size: var(--text-sm);
    line-height: 1.6;
    color: var(--text-secondary);
  }
  .setup p,
  .setup h2,
  .setup :global(.wizard-logo) {
    margin-block: 0;
  }
  h2 {
    font-size: var(--text-xl);
    color: var(--text-primary);
  }
  .phases {
    display: flex;
    gap: 20px;
    margin: 0 0 8px;
    padding: 0;
    list-style-position: inside;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }
  .phases .done {
    color: var(--accent-green);
  }
  .phases .current {
    color: var(--text-primary);
    font-weight: 600;
  }
  .notice {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--accent-yellow);
    border-radius: var(--radius-md);
  }
  .notice .btn {
    flex-shrink: 0;
  }
  .sizes {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-top: 8px;
  }
  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 20px;
    margin: 0;
    padding: 0;
    border: 0;
  }
  progress {
    width: 100%;
    accent-color: var(--accent-blue);
  }
  .mono {
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    overflow-wrap: anywhere;
  }
  .log-viewer {
    max-height: 240px;
    overflow: auto;
    white-space: pre-wrap;
    margin: 8px 0 0;
  }
  .error {
    color: var(--accent-red);
    overflow-wrap: anywhere;
  }
</style>
