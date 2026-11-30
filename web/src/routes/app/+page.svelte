<script lang="ts">
  import { onMount } from 'svelte';
  import { store } from '$lib/store.svelte';
  import Login from '$lib/Login.svelte';
  import Chat from '$lib/Chat.svelte';
  onMount(() => {
    void store.init();
  });
</script>

{#if store.otherTab}
  <main class="crash"><h1>Kokogram is open in another tab</h1><p>Your keys are in use there. This tab continues when that one closes.</p></main>
{:else if !store.ready}
  <main class="crash" aria-busy="true"><p>Loading</p></main>
{:else if store.signedIn}<Chat />{:else}<Login />{/if}
