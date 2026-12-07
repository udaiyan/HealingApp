<script lang="ts">
    import { onMount } from "svelte";
    import Welcome from "./routes/Welcome.svelte";
    import HealerSelect from "./routes/HealerSelect.svelte";
    import Chat from "./routes/Chat.svelte";
    import History from "./routes/History.svelte";
    import Settings from "./routes/Settings.svelte";
    import { getActiveHealer, getSettings } from "./lib/tauri";
    import type { HealerInfo } from "./lib/types";

    type Route = "loading" | "welcome" | "healers" | "chat" | "history" | "settings";

    let route = $state<Route>("loading");
    let activeHealer = $state<HealerInfo | null>(null);
    let error = $state<string | null>(null);

    async function refresh() {
        try {
            const [settings, healer] = await Promise.all([
                getSettings(),
                getActiveHealer(),
            ]);
            activeHealer = healer;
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

    onMount(refresh);

    async function onWelcomed() { await refresh(); }
    async function onHealerSelected() { await refresh(); }
    function onChangeHealer() { route = "healers"; }
    function onOpenHistory() { route = "history"; }
    function onOpenSettings() { route = "settings"; }
    function onBackToChat() { route = "chat"; }
</script>

{#if error}
    <div class="loading"><p class="error">{error}</p></div>
{:else if route === "loading"}
    <div class="loading"><p>Loading…</p></div>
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
    .loading { padding: 3rem; text-align: center; }
    .error { color: #c53030; }
    .topnav {
        display: flex; justify-content: space-between; align-items: center;
        padding: 0.75rem 2rem; background: white; border-bottom: 1px solid #e2e2e2;
    }
    .brand { font-weight: 600; color: #2b6cb0; }
    .links { display: flex; gap: 0.75rem; align-items: center; }
    .healer-name { font-size: 0.85rem; color: #718096; }
    .nav-btn {
        padding: 0.4rem 0.8rem; border: 1px solid #cbd5e0;
        background: white; border-radius: 4px; cursor: pointer; font-size: 0.85rem;
    }
    .nav-btn:hover { background: #f7f8fa; }
</style>