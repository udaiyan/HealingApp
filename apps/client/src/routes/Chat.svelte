<script lang="ts">
    import { onMount } from "svelte";
    import {
        answerScreening,
        completeSession,
        confirmMatch,
        sendMessage,
        startSession,
    } from "../lib/tauri";
    import type { HealerInfo, MatchRow, RegionInfo } from "../lib/types";
    import StepViewer from "./StepViewer.svelte";

    let { healer }: { healer: HealerInfo } = $props();

    type Phase =
        | { kind: "starting" }
        | { kind: "greeting" }
        | { kind: "thinking"; lastUserText: string }
        | {
        kind: "match";
        lastUserText: string;
        matches: MatchRow[];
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
            } else if (res.kind === "match" && res.matches) {
                phase = {
                    kind: "match",
                    lastUserText: text,
                    matches: res.matches,
                };
            }
        } catch (e) {
            error = String(e);
            phase = { kind: "greeting" };
        } finally {
            busy = false;
        }
    }

    async function onConfirm(protocolId: string, title: string) {
        if (!sessionId) return;
        busy = true;
        error = null;
        try {
            const res = await confirmMatch(sessionId, protocolId, true);
            if (res.kind === "no_match") {
                phase = { kind: "no_match", lastUserText: "match failed" };
            } else if (res.kind === "ready_to_view") {
                protocolTitle = title;
                phase = { kind: "viewing", protocolTitle: title };
            } else if (res.kind === "screening") {
                protocolTitle = title;
                phase = {
                    kind: "screening",
                    lastUserText: "confirm",
                    protocolTitle: title,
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
            const res = await answerScreening(sessionId, phase.questionId, yes);
            if (res.kind === "blocked") {
                phase = {
                    kind: "blocked",
                    lastUserText: "screening",
                    message: res.blocked_message ?? "You cannot proceed with this protocol.",
                };
            } else if (res.kind === "next") {
                phase = {
                    kind: "screening",
                    lastUserText: "screening",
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
                Describe it in your own words. {healer.name} has not been vetted by this app.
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
            <span class="spinner-text">Thinking…</span>
        </div>
    {:else if phase.kind === "match"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app">
            <p class="label">Which of these describes your problem?</p>

            <div class="matches-list">
                {#each phase.matches as match, i}
                    <div class="match-card" class:first={i === 0}>
                        <div class="match-title">{match.title}</div>
                        <div class="match-summary">{match.summary}</div>
                        <div class="match-footer">
                            <span class="match-score">match score {match.score.toFixed(2)}</span>
                            <button class="primary" onclick={() => onConfirm(match.protocol_id, match.title)} disabled={busy}>
                                Choose this
                            </button>
                        </div>
                    </div>
                {/each}
            </div>

            <div class="row" style="margin-top: 1rem;">
                <button class="secondary" onclick={() => phase = { kind: "no_match", lastUserText: phase.lastUserText }} disabled={busy}>
                    None of these match
                </button>
            </div>
        </div>
    {:else if phase.kind === "screening"}
        <div class="bubble user">{phase.lastUserText}</div>
        <div class="bubble app">
            <p class="label">Screening for: {phase.protocolTitle}</p>
            <p class="question">{phase.questionText}</p>
            <div class="row">
                <button class="primary" onclick={() => onAnswerScreening(true)} disabled={busy}>Yes</button>
                <button class="secondary" onclick={() => onAnswerScreening(false)} disabled={busy}>No</button>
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
            <p>I don't have a protocol for that. Please contact your healer directly if you would like their advice.</p>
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
        gap: 1.25rem;
    }
    .intro h1 {
        font-size: 1.8rem;
        margin: 0 0 0.5rem;
        color: #2d3748;
        font-weight: 700;
        letter-spacing: -0.02em;
    }
    .muted { color: #718096; font-size: 0.95rem; }
    .composer { display: flex; flex-direction: column; gap: 0.75rem; margin-top: 1rem; }
    .composer textarea {
        width: 100%;
        padding: 1rem;
        font: inherit;
        border: 1px solid #cbd5e0;
        border-radius: 12px;
        resize: vertical;
        box-shadow: 0 2px 6px rgba(0,0,0,0.02);
        outline: none;
    }
    .composer textarea:focus { border-color: #3b826f; }
    .composer button {
        align-self: flex-end;
        padding: 0.7rem 1.5rem;
        background: #3b826f;
        color: white;
        border: none;
        border-radius: 8px;
        cursor: pointer;
        font-size: 1rem;
        font-weight: 600;
    }
    .composer button:hover:not(:disabled) { background: #2f6b5b; }
    .composer button:disabled { opacity: 0.5; cursor: not-allowed; }

    .bubble {
        max-width: 85%;
        padding: 1.25rem 1.5rem;
        border-radius: 16px;
        line-height: 1.6;
        box-shadow: 0 2px 8px rgba(0,0,0,0.02);
    }
    .bubble.user {
        align-self: flex-end;
        background: #3b826f;
        color: white;
        border-bottom-right-radius: 4px;
    }
    .bubble.app {
        align-self: flex-start;
        background: white;
        border: 1px solid #e2e8f0;
        border-bottom-left-radius: 4px;
    }
    .bubble.urgent { border-color: #fc8181; background: #fff5f5; }
    .bubble.blocked { border-color: #f6e05e; background: #fffff0; }
    .bubble.complete { border-color: #68d391; background: #f0fff4; }

    .label {
        font-size: 0.8rem;
        color: #718096;
        text-transform: uppercase;
        letter-spacing: 0.05em;
        margin: 0 0 0.75rem;
        font-weight: 600;
    }

    .matches-list {
        display: flex;
        flex-direction: column;
        gap: 0.75rem;
    }
    .match-card {
        background: #f7fafc;
        padding: 1rem;
        border-radius: 8px;
        border: 1px solid #edf2f7;
    }
    .match-card.first {
        border-color: #3b826f;
        background: #f0f7f5;
    }
    .match-title { font-weight: 600; font-size: 1.1rem; margin-bottom: 0.35rem; color: #2d3748; }
    .match-summary { font-size: 0.95rem; color: #4a5568; }
    .match-footer {
        display: flex;
        justify-content: space-between;
        align-items: center;
        margin-top: 0.75rem;
    }
    .match-score { font-size: 0.75rem; color: #a0aec0; }

    .question { font-size: 1.1rem; margin: 0.5rem 0 1.25rem; color: #2d3748; }
    .row { display: flex; gap: 0.75rem; flex-wrap: wrap; }

    button.primary {
        padding: 0.5rem 1rem; border-radius: 8px; border: 1px solid #3b826f;
        background: #3b826f; color: white; cursor: pointer; font-weight: 600;
        transition: background 0.2s; font-size: 0.9rem;
    }
    button.primary:hover:not(:disabled) { background: #2f6b5b; }
    button.secondary {
        padding: 0.5rem 1rem; border-radius: 8px; border: 1px solid #cbd5e0;
        background: white; color: #4a5568; cursor: pointer; font-size: 0.9rem;
    }
    button.secondary:hover:not(:disabled) { background: #f7fafc; }
    button:disabled { opacity: 0.5; cursor: not-allowed; }

    .spinner-text { color: #718096; font-style: italic; }
    .urgent h2 { color: #c53030; margin: 0 0 0.5rem; font-size: 1.3rem; }
    .urgent-message { white-space: pre-wrap; font-size: 1rem; margin: 0 0 1rem; }
    .numbers { list-style: none; padding: 0; margin: 0 0 1rem; }
    .numbers li { padding: 0.5rem 0; border-bottom: 1px solid #fed7d7; }
    .numbers li:last-child { border: none; }
    .blocked h2 { color: #b7791f; margin: 0 0 0.5rem; font-size: 1.3rem; }
    .complete h2 { color: #2f855a; margin: 0 0 0.5rem; font-size: 1.3rem; }
    .error { color: #c53030; font-size: 0.9rem; margin-top: 1rem; }
</style>