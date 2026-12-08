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
    if (!confirm("Restore will overwrite current data with the backup. Continue?")) return;
    actionBusy = true;
    error = null;
    info = null;
    try {
      const res = await restoreStudio();
      if (!res.cancelled) onRestored();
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
      <button class="secondary" disabled={actionBusy} onclick={onBackup} title="Save a zip of everything in Studio's data folder">Backup…</button>
      <button class="secondary" disabled={actionBusy} onclick={onRestore} title="Overwrite current data from a backup zip">Restore…</button>
      <button class="publish" disabled={actionBusy || !hasApproved} onclick={onPublish} title="Write a signed .healpack for clients to import">Publish pack…</button>
      <button class="primary" onclick={onNew}>New protocol</button>
    </div>
  </header>

  {#if error}<p class="error">{error}</p>{/if}
  {#if info}<p class="info">{info}</p>{/if}

  {#if protocols.length === 0}
    <p class="muted">No protocols yet. Click "New protocol" to create one.</p>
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
                <button class="approve" disabled={busyId === p.id} onclick={() => onApprove(p.id)}>Approve</button>
              {:else if p.status === "approved"}
                <button class="secondary" disabled={busyId === p.id} onclick={() => onRetire(p.id)}>Retire</button>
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
        <p class="hint">Type a sentence a client might use. The local embedding model will find the best match.</p>
        <div class="try-row">
          <input
                  bind:value={tryText}
                  placeholder="my head is pounding behind the eyes"
                  onkeydown={(e) => { if (e.key === "Enter") onTry(); }}
          />
          <button class="primary" disabled={tryBusy || tryText.trim().length === 0} onclick={onTry}>
            {tryBusy ? "Matching…" : "Try"}
          </button>
        </div>
        {#if tryResult?.urgent}
          <div class="urgent"><strong>Red flag:</strong> {tryResult.urgent}</div>
        {:else if tryResult}
          {#if tryResult.matches.length === 0}
            <p class="hint">No matches.</p>
          {:else}
            <ol class="matches">
              {#each tryResult.matches as m (m.protocol_id)}
                <li>
                  <div class="m-title">{m.title}</div>
                  <div class="m-score">score {m.score.toFixed(2)} · phrase "{m.best_phrase}"</div>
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
  header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1.5rem; gap: 1rem; flex-wrap: wrap; }
  h1 { margin: 0; font-size: 1.8rem; color: #2d3748; font-weight: 700; letter-spacing: -0.02em; }
  .actions { display: flex; gap: 0.75rem; flex-wrap: wrap; }
  .list { list-style: none; padding: 0; }
  .row {
    display: flex; gap: 0.75rem; align-items: stretch; background: #fff;
    border: 1px solid #e2e8f0; border-radius: 12px; margin-bottom: 0.75rem;
    overflow: hidden; box-shadow: 0 2px 6px rgba(0,0,0,0.02); transition: all 0.2s;
  }
  .row:hover { border-color: #3b826f; }
  .row-main { flex: 1; text-align: left; background: none; border: none; padding: 1.25rem; cursor: pointer; font: inherit; }
  .title { font-weight: 600; font-size: 1.1rem; color: #2d3748; margin-bottom: 0.35rem; }
  .meta { display: flex; gap: 0.75rem; font-size: 0.8rem; color: #718096; margin-bottom: 0.35rem; }
  .status.draft { color: #b7791f; font-weight: 600; }
  .status.approved { color: #2f855a; font-weight: 600; }
  .status.retired { color: #a0aec0; font-weight: 600; }
  .summary { font-size: 0.9rem; color: #4a5568; }
  .row-actions { display: flex; align-items: center; padding: 0 1.25rem; background: #f7fafc; border-left: 1px solid #edf2f7; }

  button { font: inherit; }
  button.primary { padding: 0.6rem 1.25rem; background: #3b826f; color: white; border: none; border-radius: 8px; cursor: pointer; font-size: 0.9rem; font-weight: 600; transition: background 0.2s; }
  button.primary:hover:not(:disabled) { background: #2f6b5b; }
  button.publish { padding: 0.6rem 1.25rem; background: #2f855a; color: white; border: none; border-radius: 8px; cursor: pointer; font-size: 0.9rem; font-weight: 600; transition: background 0.2s; }
  button.publish:hover:not(:disabled) { background: #276749; }
  button.secondary { padding: 0.6rem 1rem; background: white; color: #4a5568; border: 1px solid #cbd5e0; border-radius: 8px; cursor: pointer; font-size: 0.9rem; }
  button.secondary:hover:not(:disabled) { background: #f7fafc; }
  button.approve { padding: 0.5rem 1rem; border-radius: 6px; border: 1px solid #2f855a; background: #2f855a; color: white; cursor: pointer; font-size: 0.85rem; font-weight: 600; }
  button.approve:hover:not(:disabled) { background: #276749; }
  button:disabled { opacity: 0.5; cursor: not-allowed; }

  .error { color: #c53030; margin-bottom: 1rem; }
  .info { color: #2f855a; margin-bottom: 1rem; }
  .muted { color: #718096; padding: 2rem; text-align: center; }

  .try { margin-top: 2rem; border-top: 1px solid #edf2f7; padding-top: 1.5rem; }
  .try-toggle { background: none; border: none; cursor: pointer; font-size: 1rem; font-weight: 600; color: #2d3748; padding: 0.25rem 0; }
  .try-body { margin-top: 1rem; background: white; padding: 1.5rem; border-radius: 12px; border: 1px solid #e2e8f0; box-shadow: 0 2px 6px rgba(0,0,0,0.02); }
  .try-row { display: flex; gap: 0.75rem; margin: 0.5rem 0; }
  .try-row input { flex: 1; padding: 0.6rem 1rem; border: 1px solid #cbd5e0; border-radius: 8px; font-size: 0.95rem; outline: none; }
  .try-row input:focus { border-color: #3b826f; }
  .urgent { background: #fff5f5; border: 1px solid #fc8181; color: #742a2a; padding: 1rem; border-radius: 8px; margin-top: 1rem; }
  .matches { padding-left: 1.5rem; margin: 1rem 0 0; }
  .matches li { margin-bottom: 0.5rem; }
  .m-title { font-weight: 600; color: #2d3748; }
  .m-score { font-size: 0.8rem; color: #718096; }
  .hint { font-size: 0.85rem; color: #718096; margin: 0; }
</style>