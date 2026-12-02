<script lang="ts">
    import { onMount } from "svelte";
    import { deleteHistory, exportHistory, listHistory } from "../lib/tauri";
    import type { HistoryRow } from "../lib/types";

    let { onBack }: { onBack: () => void } = $props();

    let rows = $state<HistoryRow[]>([]);
    let error = $state<string | null>(null);
    let info = $state<string | null>(null);
    let busy = $state(false);

    async function refresh() {
        try {
            rows = await listHistory();
        } catch (e) {
            error = String(e);
        }
    }

    onMount(refresh);

    async function onExport() {
        busy = true;
        info = null;
        error = null;
        try {
            const path = await exportHistory();
            if (path) info = `Exported to ${path}`;
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }

    async function onDelete() {
        if (
            !confirm(
                "Delete all session history on this computer? This cannot be undone.",
            )
        ) {
            return;
        }
        busy = true;
        error = null;
        try {
            await deleteHistory();
            rows = [];
            info = "History deleted.";
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }

    function outcomeLabel(o: string): string {
        switch (o) {
            case "completed":
                return "Completed";
            case "worse":
                return "Stopped (felt worse)";
            case "blocked":
                return "Blocked by screening";
            case "urgent":
                return "Urgent help shown";
            default:
                return o;
        }
    }

    function fmtTime(iso: string): string {
        try {
            return new Date(iso).toLocaleString();
        } catch {
            return iso;
        }
    }
</script>

<div class="page">
    <header>
        <h1>History</h1>
        <div class="actions">
            <button onclick={onBack} disabled={busy}>Back</button>
            <button onclick={onExport} disabled={busy || rows.length === 0}>
                Export CSV…
            </button>
            <button class="danger" onclick={onDelete} disabled={busy || rows.length === 0}>
                Delete all
            </button>
        </div>
    </header>

    {#if error}
        <p class="error">{error}</p>
    {/if}
    {#if info}
        <p class="info">{info}</p>
    {/if}

    {#if rows.length === 0}
        <p class="muted">No sessions recorded yet.</p>
    {:else}
        <ul class="list">
            {#each rows as r (r.id)}
                <li>
                    <div class="row1">
                        <span class="when">{fmtTime(r.started_at)}</span>
                        <span class="outcome {r.outcome}">{outcomeLabel(r.outcome)}</span>
                    </div>
                    <div class="row2">
                        {#if r.healer_name}<strong>{r.healer_name}</strong>{/if}
                        {#if r.protocol_title} · {r.protocol_title}{/if}
                    </div>
                    <div class="row3">{r.client_text_preview}</div>
                </li>
            {/each}
        </ul>
    {/if}
</div>

<style>
    .page {
        max-width: 44rem;
        margin: 0 auto;
        padding: 2rem 1.5rem;
    }
    header {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-bottom: 1.5rem;
        gap: 1rem;
        flex-wrap: wrap;
    }
    h1 {
        margin: 0;
        font-size: 1.5rem;
    }
    .actions {
        display: flex;
        gap: 0.5rem;
    }
    .actions button {
        padding: 0.45rem 0.9rem;
        border: 1px solid #cbd5e0;
        background: white;
        border-radius: 4px;
        cursor: pointer;
        font-size: 0.85rem;
    }
    .actions button.danger {
        background: #fff5f5;
        border-color: #fc8181;
        color: #c53030;
    }
    .list {
        list-style: none;
        padding: 0;
        margin: 0;
    }
    .list li {
        background: white;
        border: 1px solid #e2e2e2;
        border-radius: 6px;
        padding: 1rem 1.25rem;
        margin-bottom: 0.75rem;
    }
    .row1 {
        display: flex;
        justify-content: space-between;
        margin-bottom: 0.25rem;
        font-size: 0.85rem;
        color: #718096;
    }
    .outcome.completed {
        color: #2f855a;
    }
    .outcome.worse {
        color: #c53030;
    }
    .outcome.blocked {
        color: #b7791f;
    }
    .outcome.urgent {
        color: #c53030;
        font-weight: 600;
    }
    .row2 {
        font-size: 0.9rem;
        color: #2d3748;
        margin-bottom: 0.25rem;
    }
    .row3 {
        font-size: 0.85rem;
        color: #4a5568;
    }
    .muted {
        color: #718096;
        text-align: center;
        padding: 3rem;
    }
    .error {
        color: #c53030;
    }
    .info {
        color: #2f855a;
    }
</style>