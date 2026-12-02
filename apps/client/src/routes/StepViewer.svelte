<script lang="ts">
    import { onDestroy, onMount } from "svelte";
    import { convertFileSrc } from "@tauri-apps/api/core";
    import { getStep, reportWorse } from "../lib/tauri";
    import type { RegionInfo, StepView } from "../lib/types";

    let {
        sessionId,
        protocolTitle,
        onComplete,
        onStopped,
    }: {
        sessionId: string;
        protocolTitle: string;
        onComplete: () => void;
        onStopped: (region: RegionInfo, stopAdvice: string) => void;
    } = $props();

    let index = $state(0);
    let step = $state<StepView | null>(null);
    let loading = $state(true);
    let error = $state<string | null>(null);
    let remaining = $state<number | null>(null);
    let timer: ReturnType<typeof setInterval> | null = null;

    async function loadStep(i: number) {
        loading = true;
        error = null;
        try {
            step = await getStep(sessionId, i);
            index = i;
            if (step.duration_seconds && step.duration_seconds > 0) {
                remaining = step.duration_seconds;
                startTimer();
            } else {
                remaining = null;
                stopTimer();
            }
        } catch (e) {
            error = String(e);
        } finally {
            loading = false;
        }
    }

    function startTimer() {
        stopTimer();
        timer = setInterval(() => {
            if (remaining === null) return;
            if (remaining > 0) {
                remaining = remaining - 1;
            } else {
                stopTimer();
            }
        }, 1000);
    }

    function stopTimer() {
        if (timer) {
            clearInterval(timer);
            timer = null;
        }
    }

    onMount(() => {
        loadStep(0);
    });

    onDestroy(() => stopTimer());

    async function onNext() {
        if (!step) return;
        if (index + 1 >= step.total) {
            onComplete();
        } else {
            await loadStep(index + 1);
        }
    }

    async function onBack() {
        if (index > 0) {
            await loadStep(index - 1);
        }
    }

    async function onStop() {
        if (!confirm("Stop this protocol?")) return;
        try {
            const res = await reportWorse(sessionId);
            onStopped(res.region, res.stop_advice || "Stop this protocol.");
        } catch (e) {
            error = String(e);
        }
    }

    function formatTime(s: number): string {
        const m = Math.floor(s / 60);
        const sec = s % 60;
        return `${m}:${sec.toString().padStart(2, "0")}`;
    }
</script>

<div class="viewer">
    <div class="header">
        <div class="crumb">{protocolTitle}</div>
        {#if step}
            <div class="progress">Step {step.position} of {step.total}</div>
        {/if}
    </div>

    {#if loading}
        <p class="muted">Loading step…</p>
    {:else if error}
        <p class="error">{error}</p>
    {:else if step}
        <div class="body">
            <div class="instruction">{step.instruction}</div>

            {#if step.caution}
                <div class="caution">⚠ {step.caution}</div>
            {/if}

            {#each step.media as m}
                <figure class="media">
                    {#if m.mime.startsWith("image/")}
                        <img src={convertFileSrc(m.abs_path)} alt={m.caption} />
                    {:else if m.mime.startsWith("video/")}
                        <video controls>
                            <source src={convertFileSrc(m.abs_path)} type={m.mime} />
                        </video>
                    {:else}
                        <p class="muted">Unsupported media type: {m.mime}</p>
                    {/if}
                    {#if m.caption}
                        <figcaption>{m.caption}</figcaption>
                    {/if}
                </figure>
            {/each}

            {#if remaining !== null}
                <div class="timer">
                    <span class="timer-label">Time remaining:</span>
                    <span class="timer-value">{formatTime(remaining)}</span>
                </div>
            {/if}
        </div>

        <div class="controls">
            <button onclick={onBack} disabled={index === 0}>Back</button>
            <button class="danger" onclick={onStop}>Stop, I feel worse</button>
            <button class="primary" onclick={onNext}>
                {index + 1 >= step.total ? "Finish" : "Next"}
            </button>
        </div>
    {/if}
</div>

<style>
    .viewer {
        max-width: 46rem;
        margin: 0 auto;
        padding: 1.5rem;
    }
    .header {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-bottom: 1.5rem;
        padding-bottom: 0.75rem;
        border-bottom: 1px solid #e2e2e2;
    }
    .crumb {
        font-weight: 600;
        color: #2d3748;
    }
    .progress {
        font-size: 0.85rem;
        color: #718096;
    }
    .body {
        background: white;
        padding: 2rem;
        border-radius: 10px;
        border: 1px solid #e2e2e2;
        margin-bottom: 1.5rem;
        min-height: 20rem;
    }
    .instruction {
        font-size: 1.4rem;
        line-height: 1.5;
        margin-bottom: 1.5rem;
    }
    .caution {
        background: #fff8e6;
        border-left: 4px solid #f0d878;
        padding: 0.75rem 1rem;
        border-radius: 4px;
        margin-bottom: 1rem;
        font-size: 0.95rem;
    }
    .media {
        margin: 1rem 0;
        text-align: center;
    }
    .media img,
    .media video {
        max-width: 100%;
        max-height: 24rem;
        border-radius: 8px;
    }
    .media figcaption {
        font-size: 0.85rem;
        color: #718096;
        margin-top: 0.5rem;
    }
    .timer {
        margin-top: 1.5rem;
        display: flex;
        align-items: baseline;
        gap: 0.75rem;
    }
    .timer-label {
        color: #718096;
        font-size: 0.9rem;
    }
    .timer-value {
        font-size: 2rem;
        font-weight: 600;
        color: #2b6cb0;
        font-variant-numeric: tabular-nums;
    }
    .controls {
        display: flex;
        gap: 0.75rem;
        justify-content: space-between;
    }
    .controls button {
        padding: 0.8rem 1.5rem;
        border: 1px solid #cbd5e0;
        background: white;
        border-radius: 6px;
        cursor: pointer;
        font-size: 1rem;
    }
    .controls button.primary {
        background: #2b6cb0;
        color: white;
        border-color: #2b6cb0;
        flex: 1;
    }
    .controls button.danger {
        background: #fff5f5;
        border-color: #fc8181;
        color: #c53030;
    }
    .controls button:disabled {
        opacity: 0.4;
        cursor: not-allowed;
    }
    .muted {
        color: #718096;
    }
    .error {
        color: #c53030;
        background: #fff5f5;
        padding: 1rem;
        border-radius: 6px;
        border: 1px solid #fc8181;
    }
</style>