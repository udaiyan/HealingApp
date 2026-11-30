<script lang="ts">
  import { onMount } from "svelte";
  import { listProtocols } from "../lib/tauri";
  import type { ProtocolRow } from "../lib/types";

  let {
    onNew,
    onEdit,
  }: { onNew: () => void; onEdit: (id: string) => void } = $props();

  let protocols = $state<ProtocolRow[]>([]);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      protocols = await listProtocols();
    } catch (e) {
      error = String(e);
    }
  });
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
          <button class="row" onclick={() => onEdit(p.id)}>
            <div class="title">{p.title}</div>
            <div class="meta">
              <span class="status {p.status}">{p.status}</span>
              <span>v{p.version}</span>
            </div>
            <div class="summary">{p.summary}</div>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .page {
    max-width: 60rem;
    margin: 0 auto;
    padding: 2rem;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 1rem;
  }
  h1 {
    margin: 0;
  }
  .list {
    list-style: none;
    padding: 0;
  }
  .row {
    display: block;
    width: 100%;
    text-align: left;
    background: #fff;
    border: 1px solid #e2e2e2;
    border-radius: 6px;
    padding: 1rem;
    margin-bottom: 0.75rem;
    cursor: pointer;
    font: inherit;
  }
  .row:hover {
    border-color: #2b6cb0;
  }
  .title {
    font-weight: 600;
    margin-bottom: 0.25rem;
  }
  .meta {
    display: flex;
    gap: 0.5rem;
    font-size: 0.75rem;
    color: #666;
    margin-bottom: 0.25rem;
  }
  .status.draft {
    color: #b7791f;
  }
  .status.approved {
    color: #2f855a;
  }
  .status.retired {
    color: #718096;
  }
  .summary {
    font-size: 0.85rem;
    color: #444;
  }
  .error {
    color: #c53030;
  }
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