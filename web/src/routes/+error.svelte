<script lang="ts">
  import { page } from '$app/state';
  import { copyText } from '$lib/toast.svelte';

  const diagnostic = () => {
    const error = page.error;
    return [`kokogram web error`, `status: ${page.status}`, `message: ${error?.message ?? 'unknown error'}`, `url: ${page.url.pathname}`, `user-agent: ${typeof navigator === 'undefined' ? 'unknown' : navigator.userAgent}`].join('\n');
  };
</script>

<svelte:head><title>Kokogram — something went wrong</title></svelte:head>
<main class="error-page">
  <img src="/splash.svg" alt="Kokogram" width="80" height="80" />
  <h1>That page did not load</h1>
  <p>Nothing was sent. Try again, or copy a diagnostic without message text or encryption keys.</p>
  <div class="error-actions">
    <button class="btn" onclick={() => location.reload()}>Try again</button>
    <button class="btn quiet" onclick={() => void copyText(diagnostic(), 'Diagnostic copied')}>Copy diagnostic</button>
  </div>
</main>
