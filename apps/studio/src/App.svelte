<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import Unlock from "./routes/Unlock.svelte";
  import ProtocolList from "./routes/ProtocolList.svelte";
  import ProtocolForm from "./routes/ProtocolForm.svelte";

  type Route =
          | { name: "loading" }
          | { name: "unlock" }
          | { name: "list" }
          | { name: "form"; editId: string | null };

  let route: Route = $state({ name: "loading" });

  onMount(async () => {
    // Listen for the backend to finish loading models
    const unlisten = await listen("models-loaded", () => {
      route = { name: "unlock" };
    });

    // Fallback: If models were already loaded before we mounted
    const loaded = await invoke<boolean>("check_models_loaded");
    if (loaded) {
      route = { name: "unlock" };
    }

    return () => unlisten();
  });

  function onUnlocked() {
    route = { name: "list" };
  }
  function onNewProtocol() {
    route = { name: "form", editId: null };
  }
  function onEditProtocol(id: string) {
    route = { name: "form", editId: id };
  }
  function onSaved() {
    route = { name: "list" };
  }
  function onCancel() {
    route = { name: "list" };
  }
  function onRestored() {
    route = { name: "unlock" };
  }
</script>

{#if route.name === "loading"}
  <div class="loading-screen">
    <div class="spinner"></div>
    <h2>Preparing Studio</h2>
    <p>Loading local AI models. This may take a minute.</p>
  </div>
{:else if route.name === "unlock"}
  <Unlock onUnlocked={onUnlocked} />
{:else if route.name === "list"}
  <ProtocolList
          onNew={onNewProtocol}
          onEdit={onEditProtocol}
          onRestored={onRestored}
  />
{:else if route.name === "form"}
  <ProtocolForm editId={route.editId} onSaved={onSaved} onCancel={onCancel} />
{/if}

<style>
  .loading-screen {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 100vh;
    text-align: center;
    color: #4a5568;
  }
  .loading-screen h2 {
    margin: 1rem 0 0.5rem;
    font-size: 1.4rem;
  }
  .loading-screen p {
    color: #718096;
  }
  .spinner {
    width: 40px;
    height: 40px;
    border: 4px solid #e2e8f0;
    border-top: 4px solid #3b826f;
    border-radius: 50%;
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    0% { transform: rotate(0deg); }
    100% { transform: rotate(360deg); }
  }
</style>