<script lang="ts">
  import { onMount } from "svelte";
  import { getProtocol, saveDraft } from "../lib/tauri";
  import type { SaveDraftInput } from "../lib/types";

  let {
    editId,
    onSaved,
    onCancel,
  }: {
    editId: string | null;
    onSaved: () => void;
    onCancel: () => void;
  } = $props();

  let title = $state("");
  let summary = $state("");
  let symptomPhrases = $state<string[]>([""]);
  let stopAdvice = $state("");
  let seeDoctor = $state("");
  let practices = $state<string[]>([]);
  let steps = $state<
    { instruction: string; duration_seconds: number | null; caution: string | null }[]
  >([{ instruction: "", duration_seconds: null, caution: null }]);
  let questions = $state<string[]>([]);
  let screening = $state<
    { text: string; blocking_answer: boolean; blocked_message: string }[]
  >([]);

  let error = $state<string | null>(null);
  let busy = $state(false);
  let loading = $state(true);

  onMount(async () => {
    if (editId) {
      try {
        const b = await getProtocol(editId);
        title = b.protocol.title;
        summary = b.protocol.summary;
        symptomPhrases = b.phrases.length ? b.phrases.map((p: any) => p.text) : [""];
        stopAdvice = b.protocol.stop_advice;
        seeDoctor = b.protocol.see_doctor;
        practices = b.practices.map((p: any) => p[0]);
        steps = b.steps.length
          ? b.steps.map((s: any) => ({
              instruction: s.step.instruction,
              duration_seconds: s.step.duration_seconds,
              caution: s.step.caution,
            }))
          : [{ instruction: "", duration_seconds: null, caution: null }];
        questions = b.questions.map((q: any) => q.text);
        screening = b.screening.map((q: any) => ({
          text: q.text,
          blocking_answer: q.blocking_answer,
          blocked_message: q.blocked_message,
        }));
      } catch (e) {
        error = String(e);
      }
    }
    loading = false;
  });

  async function save() {
    busy = true;
    error = null;
    try {
      const input: SaveDraftInput = {
        id: editId,
        title,
        summary,
        symptom_phrases: symptomPhrases.map((s) => s.trim()).filter((s) => s.length > 0),
        stop_advice: stopAdvice,
        see_doctor: seeDoctor,
        practices,
        steps: steps
          .filter((s) => s.instruction.trim().length > 0)
          .map((s) => ({
            instruction: s.instruction.trim(),
            duration_seconds: s.duration_seconds,
            caution: s.caution && s.caution.trim() ? s.caution.trim() : null,
          })),
        questions: questions.map((q) => q.trim()).filter((q) => q.length > 0),
        screening: screening
          .filter((q) => q.text.trim().length > 0)
          .map((q) => ({
            text: q.text.trim(),
            blocking_answer: q.blocking_answer,
            blocked_message: q.blocked_message.trim() || "Cannot proceed.",
          })),
      };
      await saveDraft(input);
      onSaved();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function togglePractice(p: string) {
    if (practices.includes(p)) {
      practices = practices.filter((x) => x !== p);
    } else {
      practices = [...practices, p];
    }
  }
</script>

{#if loading}
  <p style="padding: 2rem;">Loading…</p>
{:else}
  <div class="page">
    <header>
      <h1>{editId ? "Edit protocol" : "New protocol"}</h1>
      <div class="actions">
        <button onclick={onCancel} disabled={busy}>Cancel</button>
        <button class="primary" onclick={save} disabled={busy || title.length === 0}>
          {busy ? "Saving…" : "Save draft"}
        </button>
      </div>
    </header>

    {#if error}
      <p class="error">{error}</p>
    {/if}

    <section>
      <label>
        Title
        <input bind:value={title} placeholder="e.g. Gentle neck stretch" />
      </label>
      <label>
        Summary
        <textarea bind:value={summary} rows="2"></textarea>
      </label>
    </section>

    <section>
      <h2>Symptom phrases</h2>
      <p class="hint">Words a client might use.</p>
      {#each symptomPhrases as _, i}
        <div class="row-input">
          <input bind:value={symptomPhrases[i]} placeholder="e.g. stiff neck" />
          <button
            onclick={() =>
              (symptomPhrases = symptomPhrases.filter((_, j) => j !== i))}
          >
            Remove
          </button>
        </div>
      {/each}
      <button onclick={() => (symptomPhrases = [...symptomPhrases, ""])}>
        Add phrase
      </button>
    </section>

    <section>
      <h2>Steps</h2>
      {#each steps as _, i}
        <div class="step">
          <label>
            Instruction
            <textarea bind:value={steps[i].instruction} rows="2"></textarea>
          </label>
          <div class="row-input">
            <label>
              Duration (seconds, optional)
              <input type="number" bind:value={steps[i].duration_seconds} min="0" />
            </label>
            <label>
              Caution (optional)
              <input bind:value={steps[i].caution} />
            </label>
          </div>
          <button onclick={() => (steps = steps.filter((_, j) => j !== i))}>
            Remove step
          </button>
        </div>
      {/each}
      <button
        onclick={() =>
          (steps = [
            ...steps,
            { instruction: "", duration_seconds: null, caution: null },
          ])}
      >
        Add step
      </button>
    </section>

    <section>
      <h2>Practices</h2>
      {#each ["herbs", "diet", "movement", "other"] as p}
        <label class="check">
          <input
            type="checkbox"
            checked={practices.includes(p)}
            onchange={() => togglePractice(p)}
          />
          {p}
        </label>
      {/each}
    </section>

    <section>
      <h2>Clarifying questions</h2>
      <p class="hint">Questions the app may ask the client.</p>
      {#each questions as _, i}
        <div class="row-input">
          <input bind:value={questions[i]} />
          <button onclick={() => (questions = questions.filter((_, j) => j !== i))}>
            Remove
          </button>
        </div>
      {/each}
      <button onclick={() => (questions = [...questions, ""])}>Add question</button>
    </section>

    <section>
      <h2>Screening questions</h2>
      {#each screening as _, i}
        <div class="step">
          <label>
            Question
            <input bind:value={screening[i].text} />
          </label>
          <label class="check">
            <input type="checkbox" bind:checked={screening[i].blocking_answer} />
            A "yes" answer stops here
          </label>
          <label>
            Message shown if blocked
            <input bind:value={screening[i].blocked_message} />
          </label>
          <button onclick={() => (screening = screening.filter((_, j) => j !== i))}>
            Remove
          </button>
        </div>
      {/each}
      <button
        onclick={() =>
          (screening = [
            ...screening,
            { text: "", blocking_answer: false, blocked_message: "" },
          ])}
      >
        Add screening question
      </button>
    </section>

    <section>
      <label>
        Stop advice
        <textarea bind:value={stopAdvice} rows="2"></textarea>
      </label>
      <label>
        When to see a doctor
        <textarea bind:value={seeDoctor} rows="2"></textarea>
      </label>
    </section>
  </div>
{/if}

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
    margin-bottom: 1.5rem;
    gap: 1rem;
  }
  h1 {
    margin: 0;
  }
  h2 {
    font-size: 1rem;
    margin: 1rem 0 0.5rem;
  }
  section {
    margin-bottom: 1.5rem;
  }
  label {
    display: block;
    margin-bottom: 0.75rem;
    font-size: 0.9rem;
  }
  label.check {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    margin-right: 1rem;
  }
  input,
  textarea {
    width: 100%;
    padding: 0.5rem;
    border: 1px solid #ccc;
    border-radius: 4px;
    font-size: 0.95rem;
    margin-top: 0.25rem;
    box-sizing: border-box;
    font-family: inherit;
  }
  button {
    padding: 0.4rem 0.8rem;
    background: #edf2f7;
    border: 1px solid #cbd5e0;
    border-radius: 4px;
    cursor: pointer;
    font-size: 0.9rem;
    font: inherit;
  }
  button.primary {
    background: #2b6cb0;
    color: white;
    border-color: #2b6cb0;
  }
  button:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
  .actions {
    display: flex;
    gap: 0.5rem;
  }
  .row-input {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.5rem;
    align-items: flex-start;
  }
  .row-input > *:first-child {
    flex: 1;
  }
  .step {
    border: 1px solid #e2e2e2;
    border-radius: 6px;
    padding: 1rem;
    margin-bottom: 1rem;
    background: #fafafa;
  }
  .hint {
    font-size: 0.8rem;
    color: #666;
    margin: 0 0 0.5rem;
  }
  .error {
    color: #c53030;
  }
</style>