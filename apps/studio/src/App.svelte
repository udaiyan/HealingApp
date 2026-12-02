<script lang="ts">
  import Unlock from "./routes/Unlock.svelte";
  import ProtocolList from "./routes/ProtocolList.svelte";
  import ProtocolForm from "./routes/ProtocolForm.svelte";

  type Route =
    | { name: "unlock" }
    | { name: "list" }
    | { name: "form"; editId: string | null };

  let route: Route = $state({ name: "unlock" });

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

{#if route.name === "unlock"}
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