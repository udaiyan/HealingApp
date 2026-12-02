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
        <h1>Healing Client</h1>
        <div class="notice">
            <strong>Demonstration software. Not a medical device.</strong>
            Do not use for health decisions. If you have a medical emergency, call your
            local emergency number.
        </div>

        <p>
            This app matches a description you type to a protocol written by a healer,
            then shows their exact steps. The app does not diagnose, and the healer has
            not been vetted by this app.
        </p>

        <form onsubmit={submit}>
            <fieldset>
                <legend>Confirm before continuing</legend>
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
                <legend>Where are you?</legend>
                {#each regions as r}
                    <label class="check">
                        <input type="radio" name="region" value={r.id} bind:group={regionId} />
                        {r.label}
                    </label>
                {/each}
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
        padding: 2rem;
        border-radius: 8px;
        box-shadow: 0 2px 12px rgba(0, 0, 0, 0.08);
        max-width: 34rem;
        width: 100%;
    }
    h1 {
        margin: 0 0 1rem;
        font-size: 1.6rem;
    }
    .notice {
        background: #fff8e6;
        border: 1px solid #f0d878;
        padding: 0.75rem 1rem;
        border-radius: 4px;
        margin-bottom: 1rem;
        font-size: 0.9rem;
        line-height: 1.5;
    }
    fieldset {
        border: none;
        padding: 0;
        margin: 0 0 1rem;
    }
    legend {
        font-weight: 600;
        padding: 0;
        margin-bottom: 0.5rem;
    }
    label.check {
        display: flex;
        align-items: center;
        gap: 0.5rem;
        margin-bottom: 0.5rem;
    }
    .hint {
        font-size: 0.8rem;
        color: #718096;
        margin: 0.25rem 0 0;
    }
    .error {
        color: #c53030;
        font-size: 0.9rem;
    }
    button {
        width: 100%;
        padding: 0.8rem;
        font-size: 1rem;
        background: #2b6cb0;
        color: white;
        border: none;
        border-radius: 4px;
        cursor: pointer;
        margin-top: 0.5rem;
    }
    button:disabled {
        opacity: 0.5;
        cursor: not-allowed;
    }
</style>