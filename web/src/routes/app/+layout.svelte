<script lang="ts">
  import '$lib/site.css';
  import '$lib/app.css';
  import { onMount } from 'svelte';
  import { apply } from '$lib/ui.svelte';
  import Toast from '$lib/Toast.svelte';
  import { copyText } from '$lib/toast.svelte';
  let { children } = $props();
  /** Wipe what this browser keeps for kokogram (session, settings, cache) and start clean. */
  async function reset() {
    localStorage.clear();
    sessionStorage.clear();
    for (const d of (await indexedDB.databases?.()) ?? []) if (d.name) indexedDB.deleteDatabase(d.name);
    location.reload();
  }
  onMount(() => {
    apply();
    if (!import.meta.env.DEV && 'serviceWorker' in navigator) void navigator.serviceWorker.register('/service-worker.js').catch(() => {});
  });
</script>

<svelte:head><title>Kokogram</title><meta name="robots" content="noindex" /></svelte:head>
<Toast />
<svelte:boundary>
  {@render children()}
  {#snippet failed(error)}
    <main class="crash">
      <h1>kokogram hit an error</h1>
      <p>{error instanceof Error ? error.message : String(error)}</p>
      <button onclick={() => location.reload()}>reload</button>
      <button onclick={() => void copyText([`kokogram web error`, `message: ${error instanceof Error ? error.message : String(error)}`, `path: ${location.pathname}`, `user-agent: ${navigator.userAgent}`].join('\n'), 'Diagnostic copied')}>copy diagnostic</button>
      <button onclick={reset}>reset local data</button>
    </main>
  {/snippet}
</svelte:boundary>
