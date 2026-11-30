<script lang="ts">
  import { order, titles } from '$lib/docs';
  let { data } = $props();
</script>

<svelte:head><title>{data.title}, Kokogram docs</title></svelte:head>

<div class="doc">
  <aside>
    <nav aria-label="Docs">
      {#each order as s}
        <a href="/docs/{s}" aria-current={s === data.slug ? 'page' : undefined}>{titles[s]}</a>
      {/each}
    </nav>
  </aside>
  <article class="prose">{@html data.html}</article>
</div>
