<script lang="ts">
  import CopyButton from './CopyButton.svelte';
  let { phrase }: { phrase: string } = $props();
  const words = $derived(phrase.split(' '));
</script>

<div class="phrase">
  <ol>
    {#each words as w}
      <li><span>{w}</span></li>
    {/each}
  </ol>
  <CopyButton text={phrase} what="Recovery phrase copied" />
</div>

<style>
  .phrase {
    display: grid;
    gap: var(--s3);
    justify-items: start;
  }
  ol {
    list-style: none;
    counter-reset: w;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--s1) var(--s3);
    width: 100%;
    margin: 0;
    padding: var(--s3);
    background: var(--surface);
    border-radius: var(--r-md);
    user-select: all;
  }
  li {
    counter-increment: w;
    display: flex;
    gap: var(--s2);
    min-width: 0;
  }
  li::before {
    content: counter(w);
    min-width: 2ch;
    text-align: right;
    color: var(--ink3);
  }
  li span {
    overflow-wrap: anywhere;
  }
</style>
