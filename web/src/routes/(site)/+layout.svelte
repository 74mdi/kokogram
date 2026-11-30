<script lang="ts">
  import '$lib/site.css';
  import { page } from '$app/state';
  import { repoUrl } from '$lib/links';
  import Toast from '$lib/Toast.svelte';
  let { children } = $props();
  const here = (p: string) => (page.url.pathname === p || page.url.pathname.startsWith(p + '/') ? 'page' : undefined);
</script>

<a class="skip" href="#main">Skip to content</a>
<header class="bar">
  <div class="bar-in">
    <a class="brand" href="/">kokogram</a>
    <nav aria-label="Main">
      <a href="/docs/self-hosting" aria-current={here('/docs')}>Docs</a>
      <a href="/app/" data-sveltekit-reload>Web app</a>
      <a href="/download" aria-current={here('/download')}>Download</a>
    </nav>
  </div>
</header>
<Toast />
<main id="main"><div class="wrap">{@render children()}</div></main>
<footer>
  <div class="wrap">
    <span>Kokogram, MIT license</span>
    {#if repoUrl}<a href={repoUrl}>Source</a>{/if}
    <a href="/docs/privacy">Privacy</a>
    <a href="/docs/api">API</a>
  </div>
</footer>
