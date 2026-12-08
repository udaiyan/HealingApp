<script lang="ts">
    import { onMount } from "svelte";
    import { listen } from "@tauri-apps/api/event";
    import { invoke } from "@tauri-apps/api/core";
    import Welcome from "./routes/Welcome.svelte";
    import HealerSelect from "./routes/HealerSelect.svelte";
    import Chat from "./routes/Chat.svelte";
    import History from "./routes/History.svelte";
    import Settings from "./routes/Settings.svelte";
    import { getActiveHealer, getSettings } from "./lib/tauri";
    import type { HealerInfo } from "./lib/types";

    type Route = "loading" | "welcome" | "healers" | "chat" | "history" | "settings" | "models-loading";

    let route = $state<Route>("loading");
    let activeHealer = $state<HealerInfo | null>(null);
    let error = $state<string | null>(null);

    async function checkModelsAndProceed() {
        const loaded = await invoke<boolean>("check_models_loaded");
        if (!loaded) {
            route = "models-loading";
            return false;
        }
        return true;
    }

    async function refresh() {
        try {
            const [settings, healer] = await Promise.all([
                getSettings(),
                getActiveHealer(),
            ]);
            activeHealer = healer;

            const modelsReady = await checkModelsAndProceed();
            if (!modelsReady) return;

            if (!settings.terms_accepted) {
                route = "welcome";
            } else if (!healer) {
                route = "healers";
            } else {
                route = "chat";
            }
        } catch (e) {
            error = String(e);
            route = "welcome";
        }
    }

    onMount(async () => {
        // Listen for model load success
        const unlistenReady = await listen("models-ready", () => {
            refresh();
        });
        const unlistenMissing = await listen("models-missing", () => {
            // Models failed to load, go to welcome/chat and let them fail gracefully or go to settings
            refresh();
        });

        await refresh();

        return () => {
            unlistenReady();
            unlistenMissing();
        };
    });

    async function onWelcomed() { await refresh(); }
    async function onHealerSelected() { await refresh(); }
    function onChangeHealer() { route = "healers"; }
    function onOpenHistory() { route = "history"; }
    function onOpenSettings() { route = "settings"; }
    function onBackToChat() { route = "chat"; }
</script>

{#if error}
    <div class="loading-screen"><p class="error">{error}</p></div>
{:else if route === "loading"}
    <div class="loading-screen"><p>Starting…</p></div>
{:else if route === "models-loading"}
    <div class="loading-screen">
        <div class="spinner"></div>
        <h2>Preparing AI Engine</h2>
        <p>Loading local models. This may take a minute on the first run.</p>
    </div>
{:else if route === "welcome"}
    <Welcome onAccepted={onWelcomed} />
{:else if route === "healers"}
    <HealerSelect
            activeId={activeHealer?.id ?? null}
            onSelected={onHealerSelected}
            onBack={activeHealer ? onBackToChat : undefined}
    />
{:else if route === "chat"}
    {#if activeHealer}
        <nav class="topnav">
            <div class="brand">Healing Client</div>
            <div class="links">
                <span class="healer-name">{activeHealer.name}</span>
                <button class="nav-btn" onclick={onOpenSettings}>Settings</button>
                <button class="nav-btn" onclick={onOpenHistory}>History</button>
                <button class="nav-btn" onclick={onChangeHealer}>Change healer</button>
            </div>
        </nav>
        <Chat healer={activeHealer} />
    {/if}
{:else if route === "history"}
    {#if activeHealer}
        <nav class="topnav">
            <div class="brand">Healing Client</div>
            <div class="links">
                <button class="nav-btn" onclick={onOpenSettings}>Settings</button>
                <button class="nav-btn" onclick={onBackToChat}>Back to chat</button>
            </div>
        </nav>
    {/if}
    <History onBack={onBackToChat} />
{:else if route === "settings"}
    <Settings onBack={onBackToChat} />
{/if}

<div class="footer-notice">
    Demonstration software. Not a medical device. Do not use for health decisions.
</div>

<style>
    .loading-screen {
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        min-height: 80vh;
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
    .error { color: #c53030; }
    .topnav {
        display: flex; justify-content: space-between; align-items: center;
        padding: 1rem 2rem; background: white; border-bottom: 1px solid #e2e8f0;
        box-shadow: 0 1px 3px rgba(0,0,0,0.02);
    }
    .brand { font-weight: 700; font-size: 1.1rem; color: #3b826f; }
    .links { display: flex; gap: 0.75rem; align-items: center; }
    .healer-name { font-size: 0.85rem; color: #718096; }
    .nav-btn {
        padding: 0.4rem 0.8rem; border: 1px solid #e2e8f0;
        background: white; border-radius: 6px; cursor: pointer; font-size: 0.85rem;
        color: #4a5568; transition: all 0.2s;
    }
    .nav-btn:hover { background: #f7fafc; border-color: #cbd5e0; }
</style>