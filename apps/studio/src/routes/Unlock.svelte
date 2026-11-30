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
    padding: 2rem;
    border-radius: 8px;
    box-shadow: 0 2px 12px rgba(0, 0, 0, 0.08);
    max-width: 28rem;
    width: 100%;
  }
  h1 {
    margin: 0 0 1rem;
    font-size: 1.5rem;
  }
  .notice {
    background: #fff8e6;
    border: 1px solid #f0d878;
    padding: 0.75rem;
    border-radius: 4px;
    font-size: 0.85rem;
    margin: 0 0 1.5rem;
  }
  label {
    display: block;
    margin-bottom: 1rem;
    font-size: 0.9rem;
  }
  input {
    width: 100%;
    padding: 0.5rem;
    border: 1px solid #ccc;
    border-radius: 4px;
    font-size: 1rem;
    margin-top: 0.35rem;
    box-sizing: border-box;
  }
  button {
    width: 100%;
    padding: 0.7rem;
    font-size: 1rem;
    background: #2b6cb0;
    color: white;
    border: none;
    border-radius: 4px;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
  .error {
    color: #c53030;
    font-size: 0.85rem;
    margin: 0 0 1rem;
  }
  .hint {
    font-size: 0.8rem;
    color: #666;
    margin: 1rem 0 0;
  }
</style>