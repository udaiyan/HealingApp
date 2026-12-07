<script lang="ts">
    import { onMount } from "svelte";
    import { getSettings, pickModelFile, setModelPaths } from "../lib/tauri";

    let { onBack }: { onBack: () => void } = $props();

    let embedderPath = $state<string | null>(null);
    let chooserPath = $state<string | null>(null);
    let busy = $state(false);
    let error = $state<string | null>(null);
    let success = $state<string | null>(null);

    onMount(async () => {
        try {
            const s = await getSettings();
            embedderPath = s.embedder_path;
            chooserPath = s.chooser_path;
        } catch (e) {
            error = String(e);
        }
    });

    async function pickEmbedder() {
        const p = await pickModelFile();
        if (p) embedderPath = p;
    }

    async function pickChooser() {
        const p = await pickModelFile();
        if (p) chooserPath = p;
    }

    async function save() {
        if (!embedderPath || !chooserPath) return;
        busy = true;
        error = null;
        success = null;
        try {
            await setModelPaths(embedderPath, chooserPath);
            success = "Models updated. Please restart the app to apply.";
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }
</script>

<div class="page">
    <header>
        <h1>Settings</h1>
        <button onclick={onBack} disabled={busy}>Back</button>
    </header>

    <div class="card">
        <h2>AI Models</h2>
        <p class="hint">Select the GGUF model files you downloaded.</p>

        <div class="field">
            <label>Embedder (Qwen3)</label>
            <div class="row">
                <input type="text" value={embedderPath || "Not selected"} disabled />
                <button onclick={pickEmbedder} disabled={busy}>Browse…</button>
            </div>
        </div>

        <div class="field">
            <label>Chooser (Gemma)</label>
            <div class="row">
                <input type="text" value={chooserPath || "Not selected"} disabled />
                <button onclick={pickChooser} disabled={busy}>Browse…</button>
            </div>
        </div>

        {#if error}<p class="error">{error}</p>{/if}
        {#if success}<p class="success">{success}</p>{/if}

        <button
                class="primary"
                onclick={save}
                disabled={busy || !embedderPath || !chooserPath}
        >
            {busy ? "Saving…" : "Save Settings"}
        </button>
    </div>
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
    }
    h1 { margin: 0; }
    h2 { font-size: 1.1rem; margin-top: 0; }
    .card {
        background: white;
        padding: 1.5rem;
        border-radius: 8px;
        border: 1px solid #e2e2e2;
    }
    .hint { color: #718096; font-size: 0.9rem; margin-bottom: 1.5rem; }
    .field { margin-bottom: 1.5rem; }
    label { display: block; font-weight: 600; margin-bottom: 0.5rem; font-size: 0.9rem; }
    .row { display: flex; gap: 0.5rem; }
    .row input {
        flex: 1; padding: 0.5rem; border: 1px solid #ccc; border-radius: 4px;
        background: #f7fafc; font-size: 0.85rem; color: #4a5568;
    }
    .row button {
        padding: 0.5rem 1rem; background: white; border: 1px solid #cbd5e0;
        border-radius: 4px; cursor: pointer;
    }
    button.primary {
        width: 100%; padding: 0.8rem; background: #2b6cb0; color: white;
        border: none; border-radius: 4px; cursor: pointer; font-size: 1rem;
        margin-top: 1rem;
    }
    button:disabled { opacity: 0.5; cursor: not-allowed; }
    .error { color: #c53030; font-size: 0.9rem; }
    .success { color: #2f855a; font-size: 0.9rem; }
</style>