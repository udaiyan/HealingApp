<script lang="ts">
    import { onMount } from "svelte";
    import {
        importPackDialog,
        listHealers,
        setActiveHealer,
    } from "../lib/tauri";
    import type { HealerInfo } from "../lib/types";

    let {
        activeId,
        onSelected,
        onBack,
    }: {
        activeId: string | null;
        onSelected: () => void;
        onBack?: () => void;
    } = $props();

    let healers = $state<HealerInfo[]>([]);
    let busy = $state(false);
    let error = $state<string | null>(null);
    let info = $state<string | null>(null);

    async function refresh() {
        try {
            healers = await listHealers();
        } catch (e) {
            error = String(e);
        }
    }

    onMount(refresh);

    async function onImport() {
        busy = true;
        error = null;
        info = null;
        try {
            const res = await importPackDialog();
            if (res) {
                info = res.replaced_existing
                    ? `Updated ${res.healer_name} to version ${res.pack_version} (${res.protocol_count} protocols).`
                    : `Imported ${res.healer_name} (${res.protocol_count} protocols).`;
                await refresh();
            }
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }

    async function onPick(id: string) {
        busy = true;
        error = null;
        try {
            await setActiveHealer(id);
            onSelected();
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }
</script>

<div class="page">
    <div class="card">
        <h1>Choose a healer</h1>
        <p class="hint">
            A healer publishes a <code>.healpack</code> file. Import it to use their
            protocols.
        </p>

        {#if healers.length === 0}
            <div class="empty">
                <p>No healers are installed yet.</p>
                <button class="primary" onclick={onImport} disabled={busy}>
                    {busy ? "Importing…" : "Import a pack…"}
                </button>
            </div>
        {:else}
            <ul class="list">
                {#each healers as h (h.id)}
                    <li class:active={h.id === activeId}>
                        <button
                                class="card-btn"
                                onclick={() => onPick(h.id)}
                                disabled={busy}
                        >
                            <div class="row1">
                                <span class="name">{h.name}</span>
                                {#if h.id === activeId}
                                    <span class="badge">Active</span>
                                {/if}
                            </div>
                            <div class="row2">
                                {h.protocol_count} approved protocol{h.protocol_count === 1
                                ? ""
                                : "s"} · pack v{h.pack_version}
                            </div>
                            <div class="row3">key {h.public_key_b64.slice(0, 16)}…</div>
                        </button>
                    </li>
                {/each}
            </ul>

            <div class="actions">
                <button onclick={onImport} disabled={busy}>Import another pack…</button>
                {#if onBack}
                    <button onclick={onBack} disabled={busy}>Back to chat</button>
                {/if}
            </div>
        {/if}

        {#if info}
            <p class="info">{info}</p>
        {/if}
        {#if error}
            <p class="error">{error}</p>
        {/if}

        <p class="notice">
            Importing a pack trusts the healer's signing key on first use. The app has
            not vetted this healer.
        </p>
    </div>
</div>

<style>
    .page {
        min-height: 80vh;
        display: flex;
        align-items: flex-start;
        justify-content: center;
        padding: 2rem;
    }
    .card {
        background: white;
        padding: 2rem;
        border-radius: 8px;
        box-shadow: 0 2px 12px rgba(0, 0, 0, 0.08);
        max-width: 40rem;
        width: 100%;
    }
    h1 {
        margin: 0 0 0.5rem;
        font-size: 1.6rem;
    }
    .hint {
        color: #718096;
        font-size: 0.9rem;
        margin: 0 0 1.5rem;
    }
    code {
        background: #edf2f7;
        padding: 0.1rem 0.35rem;
        border-radius: 3px;
        font-size: 0.85em;
    }
    .empty {
        text-align: center;
        padding: 2rem;
        border: 1px dashed #cbd5e0;
        border-radius: 8px;
    }
    .list {
        list-style: none;
        padding: 0;
        margin: 0 0 1rem;
    }
    .list li {
        margin-bottom: 0.75rem;
    }
    .card-btn {
        width: 100%;
        text-align: left;
        background: white;
        border: 1px solid #e2e2e2;
        border-radius: 6px;
        padding: 1rem 1.25rem;
        cursor: pointer;
        font: inherit;
    }
    .card-btn:hover {
        border-color: #2b6cb0;
    }
    .list li.active .card-btn {
        border-color: #2b6cb0;
        background: #ebf4ff;
    }
    .row1 {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-bottom: 0.25rem;
    }
    .name {
        font-weight: 600;
        font-size: 1.05rem;
    }
    .badge {
        background: #2f855a;
        color: white;
        font-size: 0.7rem;
        padding: 0.1rem 0.5rem;
        border-radius: 10px;
    }
    .row2 {
        font-size: 0.85rem;
        color: #4a5568;
    }
    .row3 {
        font-size: 0.75rem;
        color: #a0aec0;
        font-family: monospace;
        margin-top: 0.25rem;
    }
    .actions {
        display: flex;
        gap: 0.5rem;
        margin-top: 1rem;
    }
    .actions button {
        flex: 1;
        padding: 0.6rem 1rem;
        background: white;
        border: 1px solid #cbd5e0;
        border-radius: 4px;
        cursor: pointer;
    }
    button.primary {
        background: #2b6cb0;
        color: white;
        border: none;
        padding: 0.6rem 1.2rem;
        border-radius: 4px;
        cursor: pointer;
        font-size: 0.95rem;
    }
    button:disabled {
        opacity: 0.6;
        cursor: not-allowed;
    }
    .info {
        color: #2f855a;
        font-size: 0.9rem;
        margin: 0.5rem 0;
    }
    .error {
        color: #c53030;
        font-size: 0.9rem;
        margin: 0.5rem 0;
    }
    .notice {
        font-size: 0.8rem;
        color: #718096;
        margin-top: 1.5rem;
        padding-top: 1rem;
        border-top: 1px solid #edf2f7;
    }
</style>