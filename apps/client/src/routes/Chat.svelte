<script lang="ts">
    import { onMount } from "svelte";
    import {
        answerScreening,
        completeSession,
        confirmMatch,
        sendMessage,
        startSession,
    } from "../lib/tauri";
    import type { HealerInfo, RegionInfo } from "../lib/types";
    import StepViewer from "./StepViewer.svelte";

    let { healer }: { healer: HealerInfo } = $props();

    type Phase =
        | { kind: "starting" }
        | { kind: "greeting" }
        | { kind: "thinking"; lastUserText: string }
        | {
        kind: "match";
        lastUserText: string;
        protocolId: string;
        title: string;
        summary: string;
        score: number;
    }
        | {
        kind: "screening";
        lastUserText: string;
        protocolTitle: string;
        questionId: string;
        questionText: string;
    }
        | { kind: "viewing"; protocolTitle: string }
        | {
        kind: "urgent";
        lastUserText: string;
        message: string;
        region: RegionInfo;
    }
        | { kind: "no_match"; lastUserText: string }
        | { kind: "blocked"; lastUserText: string; message: string }
        | { kind: "complete"; protocolTitle: string };

    let phase = $state<Phase>({ kind: "starting" });
    let sessionId = $state<string | null>(null);
    let input = $state("");
    let error = $state<string | null>(null);
    let busy = $state(false);
    let protocolTitle = $state<string>("");

    onMount(async () => {
        try {
            const res = await startSession();
            sessionId = res.session_id;
            phase = { kind: "greeting" };
        } catch (e) {
            error = String(e);
        }
    });

    async function onSubmit(e: Event) {
        e.preventDefault();
        const text = input.trim();
        if (!text || !sessionId) return;
        input = "";
        busy = true;
        error = null;
        phase = { kind: "thinking", lastUserText: text };
        try {
            const res = await sendMessage(sessionId, text);
            if (res.kind === "urgent") {
                phase = {
                    kind: "urgent",
                    lastUserText: text,
                    message: res.urgent_message ?? "",
                    region: res.region!,
                };
            } else if (res.kind === "no_match") {
                phase = { kind: "no_match", lastUserText: text };
            } else if (res.kind === "match") {
                phase = {
                    kind: "match",
                    lastUserText: text,
                    protocolId: res.protocol_id!,
                    title: res.title ?? "",
                    summary: res.summary ?? "",
                    score: res.score ?? 0,
                };
            }
        } catch (e) {
            error = String(e);
            phase = { kind: "greeting" };
        } finally {
            busy = false;
        }
    }

    async function onConfirm(yes: boolean) {
        if (!sessionId || phase.kind !== "match") return;
        busy = true;
        error = null;
        try {
            const res = await confirmMatch(sessionId, phase.protocolId, yes);
            if (res.kind === "no_match") {
                phase = { kind: "no_match", lastUserText: phase.lastUserText };
            } else if (res.kind === "ready_to_view") {
                protocolTitle = phase.title;
                phase = { kind: "viewing", protocolTitle: phase.title };
            } else if (res.kind === "screening") {
                protocolTitle = phase.title;
                phase = {
                    kind: "screening",
                    lastUserText: phase.lastUserText,
                    protocolTitle: phase.title,
                    questionId: res.screening_question!.question_id,
                    questionText: res.screening_question!.text,
                };
            }
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }

    async function onAnswerScreening(yes: boolean) {
        if (!sessionId || phase.kind !== "screening") return;
        busy = true;
        error = null;
        try {
            const res = await answerScreening(
                sessionId,
                phase.questionId,
                yes,
            );
            if (res.kind === "blocked") {
                phase = {
                    kind: "blocked",
                    lastUserText: phase.lastUserText,
                    message: res.blocked_message ?? "You cannot proceed with this protocol.",
                };
            } else if (res.kind === "next") {
                phase = {
                    kind: "screening",
                    lastUserText: phase.lastUserText,
                    protocolTitle: phase.protocolTitle,
                    questionId: res.screening_question!.question_id,
                    questionText: res.screening_question!.text,
                };
            } else if (res.kind === "ready_to_view") {
                phase = { kind: "viewing", protocolTitle: phase.protocolTitle };
            }
        } catch (e) {
            error = String(e);
        } finally {
            busy = false;
        }
    }

    async function onStepsCompleted() {
        if (!sessionId) return;
        const title = protocolTitle;
        try {
            await completeSession(sessionId);
        } catch (e) {
            error = String(e);
        }
        sessionId = null;
        phase = { kind: "complete", protocolTitle: title };
    }

    async function onStartFresh() {
        sessionId = null;
        phase = { kind: "starting" };
        error = null;
        try {
            const res = await startSession();
            sessionId = res.session_id;
            phase = { kind: "greeting" };
        } catch (e) {
            error = String(e);
        }
    }

    function onStopped(region: RegionInfo, stopAdvice: string) {
        phase = {
            kind: "urgent",
            lastUserText: "(you stopped the protocol)",
            message: `${stopAdvice}\n\nCall ${region.emergency} if you are very unwell.`,
            region,
        };
    }
</script>

<div class="chat">
    {#if phase.kind === "starting"}
        <p class="muted">Starting session…</p>
    {:else if phase.kind === "greeting"}
        <div class="intro">
            <h1>What is troubling you today?</h1>
            <p class="muted">
                Describe it in your own words. {healer.name} has not been vetted by this
                app.
            </p>
        </div>
        <form class="composer" onsubmit={onSubmit}>
      <textarea
              bind:value={input}
              rows="3"
              placeholder="e.g. my head is pounding behind the eyes"
              disabled={busy}
              onkeydown={(e) => {
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            onSubmit(e);
          }
        }}
      ></textarea>
            <button type="submit" disabled={busy || input.trim().length === 0}>
                Send
            </button>
        </form>
    {:else if phase.kind === "thinking"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app">
            <span class="spinner">Thinking…</span>
        </div>
    {:else if phase.kind === "match"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app">
            <p class="label">Did you mean this?</p>
            <div class="match-card">
                <div class="match-title">{phase.title}</div>
                <div class="match-summary">{phase.summary}</div>
                <div class="match-score">match score {phase.score.toFixed(2)}</div>
            </div>
            <div class="row">
                <button
                        class="primary"
                        onclick={() => onConfirm(true)}
                        disabled={busy}>Yes, that's my problem</button
                >
                <button onclick={() => onConfirm(false)} disabled={busy}>
                    No, something else
                </button>
            </div>
        </div>
    {:else if phase.kind === "screening"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app">
            <p class="label">Screening for: {phase.protocolTitle}</p>
            <p class="question">{phase.questionText}</p>
            <div class="row">
                <button
                        class="primary"
                        onclick={() => onAnswerScreening(true)}
                        disabled={busy}>Yes</button
                >
                <button onclick={() => onAnswerScreening(false)} disabled={busy}>
                    No
                </button>
            </div>
        </div>
    {:else if phase.kind === "viewing"}
        <StepViewer
                sessionId={sessionId!}
                protocolTitle={phase.protocolTitle}
                onComplete={onStepsCompleted}
                onStopped={onStopped}
        />
    {:else if phase.kind === "urgent"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app urgent">
            <h2>Please get help now</h2>
            <p class="urgent-message">{phase.message}</p>
            <ul class="numbers">
                <li><strong>Emergency:</strong> {phase.region.emergency}</li>
                {#if phase.region.urgent !== phase.region.emergency}
                    <li><strong>Urgent advice:</strong> {phase.region.urgent}</li>
                {/if}
                <li><strong>Crisis support:</strong> {phase.region.crisis}</li>
            </ul>
            <button class="primary" onclick={onStartFresh}>Start over</button>
        </div>
    {:else if phase.kind === "no_match"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app">
            <p>
                I don't have a protocol for that. Please contact your healer directly if
                you would like their advice.
            </p>
            <button class="primary" onclick={onStartFresh}>Try another description</button>
        </div>
    {:else if phase.kind === "blocked"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app blocked">
            <h2>Not safe to continue</h2>
            <p>{phase.message}</p>
            <p class="muted">Please speak to your doctor or your healer directly.</p>
            <button class="primary" onclick={onStartFresh}>Start over</button>
        </div>
    {:else if phase.kind === "complete"}
        <div class="bubble app complete">
            <h2>Session complete</h2>
            <p class="muted">Protocol: {phase.protocolTitle}</p>
            <p>If you feel worse, contact your doctor.</p>
            <button class="primary" onclick={onStartFresh}>New session</button>
        </div>
    {/if}

    {#if error}
        <p class="error">{error}</p>
    {/if}
</div>

<style>
    .chat {
        max-width: 44rem;
        margin: 0 auto;
        padding: 2rem 1.5rem;
        display: flex;
        flex-direction: column;
        gap: 1rem;
    }
    .intro h1 {
        font-size: 1.6rem;
        margin: 0 0 0.5rem;
    }
    .muted {
        color: #718096;
        font-size: 0.9rem;
    }
    .composer {
        display: flex;
        flex-direction: column;
        gap: 0.5rem;
    }
    .composer textarea {
        width: 100%;
        padding: 0.8rem;
        font: inherit;
        border: 1px solid #cbd5e0;
        border-radius: 8px;
        resize: vertical;
    }
    .composer button {
        align-self: flex-end;
        padding: 0.6rem 1.4rem;
        background: #2b6cb0;
        color: white;
        border: none;
        border-radius: 4px;
        cursor: pointer;
        font-size: 1rem;
    }
    .bubble {
        max-width: 90%;
        padding: 1rem 1.25rem;
        border-radius: 12px;
        line-height: 1.5;
    }
    .bubble.user {
        align-self: flex-end;
        background: #2b6cb0;
        color: white;
        border-bottom-right-radius: 4px;
    }
    .bubble.app {
        align-self: flex-start;
        background: white;
        border: 1px solid #e2e2e2;
        border-bottom-left-radius: 4px;
    }
    .bubble.urgent {
        border-color: #fc8181;
        background: #fff5f5;
    }
    .bubble.blocked {
        border-color: #f0d878;
        background: #fff8e6;
    }
    .bubble.complete {
        border-color: #68d391;
        background: #f0fff4;
    }
    .label {
        font-size: 0.85rem;
        color: #718096;
        text-transform: uppercase;
        letter-spacing: 0.05em;
        margin: 0 0 0.5rem;
    }
    .match-card {
        background: #edf2f7;
        padding: 0.75rem 1rem;
        border-radius: 6px;
        margin-bottom: 0.75rem;
    }
    .match-title {
        font-weight: 600;
        font-size: 1.05rem;
        margin-bottom: 0.25rem;
    }
    .match-summary {
        font-size: 0.9rem;
        color: #4a5568;
    }
    .match-score {
        font-size: 0.75rem;
        color: #a0aec0;
        margin-top: 0.25rem;
    }
    .question {
        font-size: 1.05rem;
        margin: 0.25rem 0 1rem;
    }
    .row {
        display: flex;
        gap: 0.5rem;
        flex-wrap: wrap;
    }
    .row button,
    .bubble.app > button {
        padding: 0.6rem 1.2rem;
        border-radius: 4px;
        border: 1px solid #cbd5e0;
        background: white;
        cursor: pointer;
        font-size: 0.95rem;
        color: #1a202c; /* add explicit default text color */
    }
    .row button.primary,
    .bubble.app > button.primary {
        background: #2b6cb0;
        color: white;
        border-color: #2b6cb0;
    }
    button:disabled {
        opacity: 0.5;
        cursor: not-allowed;
    }
    .spinner {
        color: #718096;
    }
    .urgent h2 {
        color: #c53030;
        margin: 0 0 0.5rem;
    }
    .urgent-message {
        white-space: pre-wrap;
        font-size: 1rem;
        margin: 0 0 1rem;
    }
    .numbers {
        list-style: none;
        padding: 0;
        margin: 0 0 1rem;
    }
    .numbers li {
        padding: 0.4rem 0;
        border-bottom: 1px solid #fed7d7;
    }
    .numbers li:last-child {
        border: none;
    }
    .blocked h2 {
        color: #b7791f;
        margin: 0 0 0.5rem;
    }
    .complete h2 {
        color: #2f855a;
        margin: 0 0 0.5rem;
    }
    .error {
        color: #c53030;
        font-size: 0.9rem;
    }
</style>