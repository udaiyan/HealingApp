<script lang="ts">
  import { onMount } from "svelte";
  import {
    approveProtocol,
    backupStudio,
    listProtocols,
    publishPack,
    restoreStudio,
    retireProtocol,
    tryMatch,
  } from "../lib/tauri";
  import type { ProtocolRow, TryMatchResult } from "../lib/types";

  let {
    onNew,
    onEdit,
    onRestored,
  }: {
    onNew: () => void;
    onEdit: (id: string) => void;
    onRestored: () => void;
  } = $props();

  let protocols = $state<ProtocolRow[]>([]);
  let error = $state<string | null>(null);
  let info = $state<string | null>(null);
  let busyId = $state<string | null>(null);
  let actionBusy = $state(false);

  let tryText = $state("");
  let tryOpen = $state(false);
  let tryBusy = $state(false);
  let tryResult = $state<TryMatchResult | null>(null);

  async function refresh() {
    try {
      protocols = await listProtocols();
    } catch (e) {
      error = String(e);
    }
  }

  onMount(refresh);

  async function onApprove(id: string) {
    busyId = id;
    error = null;
    try {
      await approveProtocol(id);
      await refresh();
    } catch (e) {
      error = String(e);
    } finally {
      busyId = null;
    }
  }

  async function onRetire(id: string) {
    if (!confirm("Retire this protocol? Existing clients will no longer see it.")) {
      return;
    }
    busyId = id;
    error = null;
    try {
      await retireProtocol(id);
      await refresh();
    } catch (e) {
      error = String(e);
    } finally {
      busyId = null;
    }
  }

  async function onPublish() {
    actionBusy = true;
    error = null;
    info = null;
    try {
      const res = await publishPack();
      if (res) {
        info = `Published v${res.pack_version} to ${res.path} (${res.file_count} files).`;
      }
    } catch (e) {
      error = String(e);
    } finally {
      actionBusy = false;
    }
  }

  async function onBackup() {
    actionBusy = true;
    error = null;
    info = null;
    try {
      const res = await backupStudio();
      if (res) {
        const kb = Math.round(res.size_bytes / 1024);
        info = `Backup written to ${res.path} (${kb} KB).`;
      }
    } catch (e) {
      error = String(e);
    } finally {
      actionBusy = false;
    }
  }

  async function onRestore() {
    if (
            !confirm(
                    "Restore will overwrite current data with the backup. Continue?",
            )
    ) {
      return;
    }
    actionBusy = true;
    error = null;
    info = null;
    try {
      const res = await restoreStudio();
      if (!res.cancelled) {
        onRestored();
      }
    } catch (e) {
      error = String(e);
    } finally {
      actionBusy = false;
    }
  }

  async function onTry() {
    tryBusy = true;
    error = null;
    tryResult = null;
    try {
      tryResult = await tryMatch(tryText, "uk");
    } catch (e) {
      error = String(e);
    } finally {
      tryBusy = false;
    }
  }

  let hasApproved = $derived(protocols.some((p) => p.status === "approved"));
</script>

<div class="page">
  <header>
    <h1>Protocols</h1>
    <div class="actions">
      <button
              class="ghost"
              disabled={actionBusy}
              onclick={onBackup}
              title="Save a zip of everything in Studio's data folder"
      >
        Backup…
      </button>
      <button
              class="ghost"
              disabled={actionBusy}
              onclick={onRestore}
              title="Overwrite current data from a backup zip"
      >
        Restore…
      </button>
      <button
              class="publish"
              disabled={actionBusy || !hasApproved}
              onclick={onPublish}
              title="Write a signed .healpack for clients to import"
      >
        Publish pack…
      </button>
      <button class="primary" onclick={onNew}>New protocol</button>
    </div>
  </header>

  {#if error}
    <p class="error">{error}</p>
  {/if}
  {#if info}
    <p class="info">{info}</p>
  {/if}

  {#if protocols.length === 0}
    <p>No protocols yet. Click "New protocol" to create one.</p>
  {:else}
    <ul class="list">
      {#each protocols as p (p.id)}
        <li>
          <div class="row">
            <button class="row-main" onclick={() => onEdit(p.id)}>
              <div class="title">{p.title}</div>
              <div class="meta">
                <span class="status {p.status}">{p.status}</span>
                <span>v{p.version}</span>
                {#if p.approved_at}<span>approved {p.approved_at.slice(0, 10)}</span>{/if}
              </div>
              <div class="summary">{p.summary}</div>
            </button>
            <div class="row-actions">
              {#if p.status === "draft"}
                <button
                        class="approve"
                        disabled={busyId === p.id}
                        onclick={() => onApprove(p.id)}
                >
                  Approve
                </button>
              {:else if p.status === "approved"}
                <button
                        disabled={busyId === p.id}
                        onclick={() => onRetire(p.id)}
                >
                  Retire
                </button>
              {/if}
            </div>
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  <section class="try">
    <button class="try-toggle" onclick={() => (tryOpen = !tryOpen)}>
      {tryOpen ? "▾" : "▸"} Try it
    </button>
    {#if tryOpen}
      <div class="try-body">
        <p class="hint">
          Type a sentence a client might use. The local embedding model will find the best match.
        </p>
        <div class="try-row">
          <input
                  bind:value={tryText}
                  placeholder="my head is pounding behind the eyes"
                  onkeydown={(e) => {
              if (e.key === "Enter") onTry();
            }}
          />
          <button disabled={tryBusy || tryText.trim().length === 0} onclick={onTry}>
            {tryBusy ? "Matching…" : "Try"}
          </button>
        </div>
        {#if tryResult?.urgent}
          <div class="urgent">
            <strong>Red flag:</strong> {tryResult.urgent}
          </div>
        {:else if tryResult}
          {#if tryResult.matches.length === 0}
            <p class="hint">No matches.</p>
          {:else}
            <ol class="matches">
              {#each tryResult.matches as m (m.protocol_id)}
                <li>
                  <div class="m-title">{m.title}</div>
                  <div class="m-score">
                    score {m.score.toFixed(2)} · phrase "{m.best_phrase}"
                  </div>
                </li>
              {/each}
            </ol>
          {/if}
        {/if}
      </div>
    {/if}
  </section>
</div>

<style>
  .page { max-width: 60rem; margin: 0 auto; padding: 2rem; }
  header {
    display: flex; justify-content: space-between; align-items: center;
    margin-bottom: 1rem; gap: 1rem; flex-wrap: wrap;
  }
  h1 { margin: 0; }
  .actions { display: flex; gap: 0.5rem; flex-wrap: wrap; }
  .list { list-style: none; padding: 0; }
  .row {
    display: flex; gap: 0.75rem; align-items: stretch;
    background: #fff; border: 1px solid #e2e2e2;
    border-radius: 6px; margin-bottom: 0.75rem; overflow: hidden;
  }
  .row-main {
    flex: 1; text-align: left; background: none;
    border: none; padding: 1rem; cursor: pointer; font: inherit;
  }
  .row-main:hover { background: #f7f8fa; }
  .title { font-weight: 600; margin-bottom: 0.25rem; }
  .meta { display: flex; gap: 0.5rem; font-size: 0.75rem; color: #666; margin-bottom: 0.25rem; }
  .status.draft { color: #b7791f; }
  .status.approved { color: #2f855a; }
  .status.retired { color: #718096; }
  .summary { font-size: 0.85rem; color: #444; }
  .row-actions {
    display: flex; align-items: center; padding: 0 1rem;
    background: #fafafa; border-left: 1px solid #eee;
  }
  .row-actions button {
    padding: 0.4rem 0.8rem; border-radius: 4px;
    border: 1px solid #cbd5e0; background: white;
    cursor: pointer; font-size: 0.85rem;
  }
  .row-actions button.approve { background: #2f855a; color: white; border-color: #2f855a; }
  button { font: inherit; }
  button.primary {
    padding: 0.5rem 1rem; background: #2b6cb0; color: white;
    border: none; border-radius: 4px; cursor: pointer; font-size: 0.9rem;
  }
  button.publish {
    padding: 0.5rem 1rem; background: #2f855a; color: white;
    border: none; border-radius: 4px; cursor: pointer; font-size: 0.9rem;
  }
  button.ghost {
    padding: 0.5rem 0.9rem; background: white; color: #2d3748;
    border: 1px solid #cbd5e0; border-radius: 4px; cursor: pointer; font-size: 0.85rem;
  }
  button:disabled { opacity: 0.6; cursor: not-allowed; }
  .error { color: #c53030; }
  .info { color: #2f855a; }
  .try { margin-top: 2rem; border-top: 1px solid #eee; padding-top: 1rem; }
  .try-toggle {
    background: none; border: none; cursor: pointer;
    font-size: 0.95rem; font-weight: 600; color: #2d3748; padding: 0.25rem 0;
  }
  .try-body { margin-top: 0.75rem; }
  .try-row { display: flex; gap: 0.5rem; margin: 0.5rem 0; }
  .try-row input {
    flex: 1; padding: 0.5rem; border: 1px solid #ccc;
    border-radius: 4px; font-size: 0.95rem;
  }
  .try-row button {
    padding: 0.5rem 1rem; background: #2b6cb0; color: white;
    border: none; border-radius: 4px; cursor: pointer;
  }
  .urgent {
    background: #fff5f5; border: 1px solid #fc8181; color: #742a2a;
    padding: 0.75rem; border-radius: 4px; margin-top: 0.5rem;
  }
  .matches { padding-left: 1.5rem; margin: 0.5rem 0 0; }
  .matches li { margin-bottom: 0.5rem; }
  .m-title { font-weight: 600; }
  .m-score { font-size: 0.75rem; color: #666; }
  .hint { font-size: 0.8rem; color: #666; margin: 0; }
</style>