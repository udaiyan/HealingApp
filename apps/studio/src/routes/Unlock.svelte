<script lang="ts">
  import { unlock } from "../lib/tauri";

  let { onUnlocked }: { onUnlocked: () => void } = $props();

  let password = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function submit(e: Event) {
    e.preventDefault();
    busy = true;
    error = null;
    try {
      await unlock(password);
      onUnlocked();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="center">
  <div class="card">
    <h1>Healing Studio</h1>
    <p class="notice">
      Demonstration software. Not a medical device. Do not use for health decisions.
    </p>
    <form onsubmit={submit}>
      <label>
        Studio password
        <input
                type="password"
                bind:value={password}
                disabled={busy}
                autocomplete="current-password"
        />
      </label>
      {#if error}<p class="error">{error}</p>{/if}
      <button type="submit" disabled={busy || password.length < 8}>
        {busy ? "Unlocking…" : "Unlock"}
      </button>
    </form>
    <p class="hint">
      If this is the first time, the password you type becomes your Studio password.
      There is no recovery. Write it down.
    </p>
  </div>
</div>

<style>
  .center {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100vh;
    padding: 2rem;
  }
  .card {
    background: #fff;
    padding: 2.5rem;
    border-radius: 16px;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.05);
    max-width: 28rem;
    width: 100%;
  }
  h1 {
    margin: 0 0 1rem;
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
    font-size: 0.9rem;
    color: #742a2a;
    margin: 0 0 1.5rem;
  }
  label {
    display: block;
    margin-bottom: 1rem;
    font-size: 0.9rem;
    font-weight: 600;
    color: #4a5568;
  }
  input {
    width: 100%;
    padding: 0.75rem;
    border: 1px solid #cbd5e0;
    border-radius: 8px;
    font-size: 1rem;
    margin-top: 0.5rem;
    box-sizing: border-box;
    outline: none;
  }
  input:focus { border-color: #3b826f; }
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
  .error {
    color: #c53030;
    font-size: 0.85rem;
    margin: 0 0 1rem;
  }
  .hint {
    font-size: 0.85rem;
    color: #718096;
    margin: 1.5rem 0 0;
  }
</style>