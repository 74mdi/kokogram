<script lang="ts">
  import { onMount } from 'svelte';
  import { store } from '$lib/store.svelte';
  import Login from '$lib/Login.svelte';
  import Chat from '$lib/Chat.svelte';
  import Recovery from '$lib/Recovery.svelte';
  onMount(() => {
    void store.init();
  });
</script>

{#if store.otherTab}
  <main class="crash"><h1>Kokogram is open in another tab</h1><p>Your keys are in use there. This tab continues when that one closes.</p></main>
{:else if !store.ready}
  <main class="splash" aria-busy="true"><img src="/splash.svg" alt="" width="96" height="96" /><p>Loading Kokogram</p></main>
{:else if store.signedIn && store.recoveryPending}<Recovery />
{:else if store.signedIn}<Chat />{:else}<Login />{/if}
