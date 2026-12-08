<script lang="ts">
    import { acceptTerms } from "../lib/tauri";

    let { onAccepted }: { onAccepted: () => void } = $props();

    let ageOk = $state(false);
    let consentOk = $state(false);
    let regionId = $state("uk");
    let busy = $state(false);
    let error = $state<string | null>(null);

    const regions = [
        { id: "uk", label: "United Kingdom" },
        { id: "usa", label: "United States" },
        { id: "other", label: "Other region" },
    ];

    let canContinue = $derived(ageOk && consentOk && !busy);

    async function submit(e: Event) {
        e.preventDefault();
        if (!canContinue) return;
        busy = true;
        error = null;
        try {
            await acceptTerms(regionId);
            onAccepted();
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }
</script>

<div class="page">
    <div class="card">
        <h1>Welcome</h1>
        <div class="notice">
            <strong>Demonstration software. Not a medical device.</strong>
            Do not use for health decisions. If you have a medical emergency, call your
            local emergency number.
        </div>

        <p class="intro">
            This app matches a description you type to a protocol written by a healer,
            then shows their exact steps. The app does not diagnose, and the healer has
            not been vetted by this app.
        </p>

        <form onsubmit={submit}>
            <fieldset>
                <legend>Confirmation</legend>
                <label class="check">
                    <input type="checkbox" bind:checked={ageOk} />
                    I am 18 or older.
                </label>
                <label class="check">
                    <input type="checkbox" bind:checked={consentOk} />
                    I understand this is demonstration software and not medical advice.
                </label>
            </fieldset>

            <fieldset>
                <legend>Region</legend>
                <div class="radio-group">
                    {#each regions as r}
                        <label class="radio">
                            <input type="radio" name="region" value={r.id} bind:group={regionId} />
                            {r.label}
                        </label>
                    {/each}
                </div>
                <p class="hint">Used to show the right emergency number.</p>
            </fieldset>

            {#if error}
                <p class="error">{error}</p>
            {/if}

            <button type="submit" disabled={!canContinue}>
                {busy ? "Saving…" : "Continue"}
            </button>
        </form>
    </div>
</div>

<style>
    .page {
        min-height: 80vh;
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 2rem;
    }
    .card {
        background: white;
        padding: 2.5rem;
        border-radius: 16px;
        box-shadow: 0 4px 20px rgba(0, 0, 0, 0.05);
        max-width: 32rem;
        width: 100%;
    }
    h1 {
        margin: 0 0 1.5rem;
        font-size: 1.8rem;
        color: #2d3748;
        font-weight: 700;
        letter-spacing: -0.02em;
    }
    .notice {
        background: #fff5f5;
        border-left: 4px solid #fc8181;
        padding: 1rem;
        border-radius: 6px;
        margin-bottom: 1.5rem;
        font-size: 0.9rem;
        color: #742a2a;
    }
    .intro {
        color: #4a5568;
        font-size: 0.95rem;
        margin-bottom: 2rem;
    }
    fieldset {
        border: none;
        padding: 0;
        margin: 0 0 1.5rem;
    }
    legend {
        font-weight: 600;
        padding: 0;
        margin-bottom: 0.75rem;
        color: #2d3748;
    }
    label.check {
        display: flex;
        align-items: center;
        gap: 0.75rem;
        margin-bottom: 0.75rem;
        cursor: pointer;
        color: #4a5568;
    }
    .radio-group {
        display: flex;
        gap: 1.5rem;
    }
    label.radio {
        display: flex;
        align-items: center;
        gap: 0.5rem;
        cursor: pointer;
        color: #4a5568;
    }
    .hint {
        font-size: 0.85rem;
        color: #a0aec0;
        margin: 0.5rem 0 0;
    }
    .error {
        color: #c53030;
        font-size: 0.9rem;
        margin-bottom: 1rem;
    }
    button {
        width: 100%;
        padding: 0.8rem;
        font-size: 1rem;
        font-weight: 600;
        background: #3b826f;
        color: white;
        border: none;
        border-radius: 8px;
        cursor: pointer;
        transition: background 0.2s;
    }
    button:hover:not(:disabled) { background: #2f6b5b; }
    button:disabled { opacity: 0.5; cursor: not-allowed; }
</style>