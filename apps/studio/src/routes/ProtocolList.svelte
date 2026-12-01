<script lang="ts">
  import { onMount } from "svelte";
  import {
    approveProtocol,
    listProtocols,
    retireProtocol,
  } from "../lib/tauri";
  import type { ProtocolRow } from "../lib/types";

  let {
    onNew,
    onEdit,
  }: { onNew: () => void; onEdit: (id: string) => void } = $props();

  let protocols = $state<ProtocolRow[]>([]);
  let error = $state<string | null>(null);
  let busyId = $state<string | null>(null);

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
</script>

<div class="page">
  <header>
    <h1>Protocols</h1>
    <button class="primary" onclick={onNew}>New protocol</button>
  </header>
  {#if error}
    <p class="error">{error}</p>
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
</div>

<style>
  .page { max-width: 60rem; margin: 0 auto; padding: 2rem; }
  header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1rem; }
  h1 { margin: 0; }
  .list { list-style: none; padding: 0; }
  .row {
    display: flex;
    gap: 0.75rem;
    align-items: stretch;
    background: #fff;
    border: 1px solid #e2e2e2;
    border-radius: 6px;
    margin-bottom: 0.75rem;
    overflow: hidden;
  }
  .row-main {
    flex: 1;
    text-align: left;
    background: none;
    border: none;
    padding: 1rem;
    cursor: pointer;
    font: inherit;
  }
  .row-main:hover { background: #f7f8fa; }
  .title { font-weight: 600; margin-bottom: 0.25rem; }
  .meta { display: flex; gap: 0.5rem; font-size: 0.75rem; color: #666; margin-bottom: 0.25rem; }
  .status.draft { color: #b7791f; }
  .status.approved { color: #2f855a; }
  .status.retired { color: #718096; }
  .summary { font-size: 0.85rem; color: #444; }
  .row-actions {
    display: flex;
    align-items: center;
    padding: 0 1rem;
    background: #fafafa;
    border-left: 1px solid #eee;
  }
  .row-actions button {
    padding: 0.4rem 0.8rem;
    border-radius: 4px;
    border: 1px solid #cbd5e0;
    background: white;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .row-actions button.approve { background: #2f855a; color: white; border-color: #2f855a; }
  .error { color: #c53030; }
  button.primary {
    padding: 0.5rem 1rem;
    background: #2b6cb0;
    color: white;
    border: none;
    border-radius: 4px;
    cursor: pointer;
    font-size: 0.9rem;
  }
</style>