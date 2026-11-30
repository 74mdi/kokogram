<script lang="ts">
  import { onMount } from 'svelte';
  import { store } from '$lib/store.svelte';
  import Login from '$lib/Login.svelte';
  import Chat from '$lib/Chat.svelte';
  onMount(() => {
    void store.init();
  });
</script>

{#if store.token}<Chat />{:else}<Login />{/if}
