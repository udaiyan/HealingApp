<script lang="ts">
  import { onMount } from "svelte";
  import { getProtocol, pickMedia, saveDraft } from "../lib/tauri";
  import type { DraftMediaInput, SaveDraftInput } from "../lib/types";

  let {
    editId,
    onSaved,
    onCancel,
  }: { editId: string | null; onSaved: () => void; onCancel: () => void } = $props();

  type StepState = {
    instruction: string;
    duration_seconds: number | null;
    caution: string | null;
    media: DraftMediaInput[];
  };

  let title = $state("");
  let summary = $state("");
  let symptomPhrases = $state<string[]>([""]);
  let stopAdvice = $state("");
  let seeDoctor = $state("");
  let practices = $state<string[]>([]);
  let steps = $state<StepState[]>([{ instruction: "", duration_seconds: null, caution: null, media: [] }]);
  let questions = $state<string[]>([]);
  let screening = $state<{ text: string; blocking_answer: boolean; blocked_message: string }[]>([]);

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
                  media: s.media.map((m: any) => ({
                    path: m.path,
                    mime: m.mime,
                    caption: m.caption,
                    sha256: m.sha256,
                  })),
                }))
                : [{ instruction: "", duration_seconds: null, caution: null, media: [] }];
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

  async function addMedia(stepIndex: number) {
    try {
      const picked = await pickMedia();
      if (!picked) return;
      steps[stepIndex].media = [
        ...steps[stepIndex].media,
        { path: picked.path, mime: picked.mime, sha256: picked.sha256, caption: "" },
      ];
      steps = [...steps];
    } catch (e) {
      error = String(e);
    }
  }

  function removeMedia(stepIndex: number, mediaIndex: number) {
    steps[stepIndex].media = steps[stepIndex].media.filter((_, i) => i !== mediaIndex);
    steps = [...steps];
  }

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
                  media: s.media,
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
    practices = practices.includes(p) ? practices.filter((x) => x !== p) : [...practices, p];
  }
</script>

{#if loading}
  <p style="padding: 2rem;">Loading…</p>
{:else}
  <div class="page">
    <header>
      <h1>{editId ? "Edit protocol" : "New protocol"}</h1>
      <div class="actions">
        <button class="secondary" onclick={onCancel} disabled={busy}>Cancel</button>
        <button class="primary" onclick={save} disabled={busy || title.length === 0}>{busy ? "Saving…" : "Save draft"}</button>
      </div>
    </header>

    {#if error}<p class="error">{error}</p>{/if}

    <section>
      <label>Title <input bind:value={title} placeholder="e.g. Gentle neck stretch" /></label>
      <label>Summary <textarea bind:value={summary} rows="2"></textarea></label>
    </section>

    <section>
      <h2>Symptom phrases</h2>
      <p class="hint">Words a client might use.</p>
      {#each symptomPhrases as _, i}
        <div class="row-input">
          <input bind:value={symptomPhrases[i]} placeholder="e.g. stiff neck" />
          <button class="danger" onclick={() => (symptomPhrases = symptomPhrases.filter((_, j) => j !== i))}>Remove</button>
        </div>
      {/each}
      <button class="secondary" onclick={() => (symptomPhrases = [...symptomPhrases, ""])}>Add phrase</button>
    </section>

    <section>
      <h2>Steps</h2>
      {#each steps as _, i}
        <div class="step">
          <label>Instruction <textarea bind:value={steps[i].instruction} rows="2"></textarea></label>
          <div class="row-input">
            <label>Duration (seconds, optional) <input type="number" bind:value={steps[i].duration_seconds} min="0" /></label>
            <label>Caution (optional) <input bind:value={steps[i].caution} /></label>
          </div>

          <div class="media">
            <h3>Media</h3>
            {#if steps[i].media.length === 0}
              <p class="hint">No media attached.</p>
            {:else}
              <ul class="media-list">
                {#each steps[i].media as m, mi}
                  <li>
                    <span class="mime">{m.mime}</span>
                    <code>{m.path}</code>
                    <input placeholder="Caption" bind:value={steps[i].media[mi].caption} />
                    <button class="danger" onclick={() => removeMedia(i, mi)}>Remove</button>
                  </li>
                {/each}
              </ul>
            {/if}
            <button class="secondary" onclick={() => addMedia(i)}>Attach file…</button>
          </div>

          <button class="danger" onclick={() => (steps = steps.filter((_, j) => j !== i))}>Remove step</button>
        </div>
      {/each}
      <button class="secondary" onclick={() => (steps = [...steps, { instruction: "", duration_seconds: null, caution: null, media: [] }])}>Add step</button>
    </section>

    <section>
      <h2>Practices</h2>
      {#each ["herbs", "diet", "movement", "other"] as p}
        <label class="check">
          <input type="checkbox" checked={practices.includes(p)} onchange={() => togglePractice(p)} />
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
          <button class="danger" onclick={() => (questions = questions.filter((_, j) => j !== i))}>Remove</button>
        </div>
      {/each}
      <button class="secondary" onclick={() => (questions = [...questions, ""])}>Add question</button>
    </section>

    <section>
      <h2>Screening questions</h2>
      {#each screening as _, i}
        <div class="step">
          <label>Question <input bind:value={screening[i].text} /></label>
          <label class="check">
            <input type="checkbox" bind:checked={screening[i].blocking_answer} />
            A "yes" answer stops here
          </label>
          <label>Message shown if blocked <input bind:value={screening[i].blocked_message} /></label>
          <button class="danger" onclick={() => (screening = screening.filter((_, j) => j !== i))}>Remove</button>
        </div>
      {/each}
      <button class="secondary" onclick={() => (screening = [...screening, { text: "", blocking_answer: false, blocked_message: "" }])}>Add screening question</button>
    </section>

    <section>
      <label>Stop advice <textarea bind:value={stopAdvice} rows="2"></textarea></label>
      <label>When to see a doctor <textarea bind:value={seeDoctor} rows="2"></textarea></label>
    </section>
  </div>
{/if}

<style>
  .page { max-width: 60rem; margin: 0 auto; padding: 2rem; }
  header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1.5rem; gap: 1rem; }
  h1 { margin: 0; font-size: 1.8rem; color: #2d3748; font-weight: 700; letter-spacing: -0.02em; }
  h2 { font-size: 1.1rem; margin: 1.5rem 0 0.75rem; color: #2d3748; }
  h3 { font-size: 0.95rem; margin: 0 0 0.5rem; color: #4a5568; }
  section { margin-bottom: 2rem; background: white; padding: 1.5rem; border-radius: 12px; border: 1px solid #e2e8f0; box-shadow: 0 2px 6px rgba(0,0,0,0.02); }
  label { display: block; margin-bottom: 1rem; font-size: 0.9rem; font-weight: 600; color: #4a5568; }
  label.check { display: inline-flex; align-items: center; gap: 0.5rem; margin-right: 1rem; font-weight: normal; }
  input, textarea { width: 100%; padding: 0.6rem; border: 1px solid #cbd5e0; border-radius: 6px; font-size: 0.95rem; margin-top: 0.35rem; box-sizing: border-box; font-family: inherit; outline: none; }
  input:focus, textarea:focus { border-color: #3b826f; }

  button.primary { background: #3b826f; color: white; border: 1px solid #3b826f; padding: 0.6rem 1.25rem; border-radius: 8px; cursor: pointer; font-size: 0.9rem; font-weight: 600; }
  button.primary:hover:not(:disabled) { background: #2f6b5b; }
  button.secondary { background: white; color: #4a5568; border: 1px solid #cbd5e0; padding: 0.5rem 1rem; border-radius: 6px; cursor: pointer; font-size: 0.9rem; }
  button.secondary:hover:not(:disabled) { background: #f7fafc; }
  button.danger { background: #fff5f5; border: 1px solid #fc8181; color: #c53030; padding: 0.5rem 0.8rem; border-radius: 6px; cursor: pointer; font-size: 0.85rem; }
  button.danger:hover:not(:disabled) { background: #fed7d7; }
  button:disabled { opacity: 0.5; cursor: not-allowed; }

  .actions { display: flex; gap: 0.75rem; }
  .row-input { display: flex; gap: 0.5rem; margin-bottom: 0.75rem; align-items: flex-start; }
  .row-input > *:first-child { flex: 1; }
  .step { border: 1px solid #edf2f7; border-radius: 8px; padding: 1.25rem; margin-bottom: 1rem; background: #f7fafc; }
  .media { margin: 1rem 0; padding: 1rem; background: white; border: 1px dashed #cbd5e0; border-radius: 8px; }
  .media-list { list-style: none; padding: 0; margin: 0 0 0.75rem; }
  .media-list li { display: flex; gap: 0.75rem; align-items: center; padding: 0.5rem 0; border-bottom: 1px solid #edf2f7; }
  .media-list .mime { font-size: 0.75rem; color: #718096; min-width: 5rem; font-weight: 600; }
  .media-list code { font-size: 0.75rem; color: #a0aec0; }
  .media-list input { flex: 1; margin-top: 0; }
  .hint { font-size: 0.85rem; color: #718096; margin: 0 0 0.75rem; }
  .error { color: #c53030; margin-bottom: 1rem; }
</style>