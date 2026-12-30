<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { store } from './store.svelte';
  import { around, highlight, when } from './search';
  import type { Msg } from './idb';

  let { onclose }: { onclose: () => void } = $props();
  let q = $state('');
  let hits = $state<Msg[]>([]);
  let field: HTMLInputElement | undefined = $state();
  let seq = 0;

  onMount(() => field?.focus());

  // Typing a letter should not fire a search per letter: wait until the fingers stop.
  let timer: ReturnType<typeof setTimeout> | undefined;
  function typed(v: string) {
    q = v;
    clearTimeout(timer);
    const mine = ++seq;
    timer = setTimeout(async () => {
      const found = await store.search(q);
      if (mine === seq) hits = found;
    }, 120);
  }

  // The store is the live answer: a message that arrives, is edited or is deleted while this is open changes what
  // the search should say, so the results follow it instead of standing as a record of the moment it was typed.
  $effect(() => {
    void store.messages;
    if (!q.trim()) return;
    const mine = ++seq;
    void store.search(q).then(
      (found) => {
        if (mine === seq) hits = found;
      },
      (e) => {
        // A search that failed is not a search that found nothing.
        if (mine !== seq) return;
        hits = [];
        searchErr = e instanceof Error ? e.message : 'the messages on this device could not be read';
      },
    );
  });

  let searchErr = $state('');
  $effect(() => {
    // A new term clears the last failure, so the line belongs to the search that produced it.
    void q;
    searchErr = '';
  });

  const name = (id: number) => {
    const c = store.chats.find((x) => x.id === id);
    if (!c) return 'chat';
    return c.kind === 'self' ? 'Note to self' : (store.names[c.peer] ?? c.peer);
  };

  async function open(chat: number) {
    await store.select(chat);
    onclose();
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings" open aria-label="Search messages">
    <header><h2>Search</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    <input class="field" bind:this={field} bind:value={q} oninput={(e) => typed(e.currentTarget.value)} placeholder="Search saved messages" aria-label="Search saved messages" />
    <ul class="hits" aria-live="polite">
      {#each hits as m (m.id)}
        <li>
          <button class="hit" onclick={() => open(m.chat_id)}>
            <span class="who">{name(m.chat_id)}</span>
            <span class="body">
              {#each highlight(around(m.content, q), q) as part}{#if part.hit}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}
            </span>
            <time datetime={new Date(m.created * 1000).toISOString()}>{when(m.created)}</time>
          </button>
        </li>
      {:else}
        {#if searchErr}
          <li class="note" role="alert">could not search the messages on this device: {searchErr}</li>
        {:else if q.trim()}
          <li class="note">Nothing matches "{q.trim()}".</li>
        {/if}
      {/each}
    </ul>
  </dialog>
</div>

<style>
  .field { width: 100%; margin: 0 0 10px; }
  .hits { list-style: none; margin: 0; padding: 0; max-height: 260px; overflow: auto; }
  .hit { display: grid; grid-template-columns: 1fr auto; gap: 2px 10px; width: 100%; text-align: left; padding: 7px 8px; border-radius: 8px; background: none; border: 0; cursor: pointer; }
  .hit:hover { background: var(--hover, rgba(127, 127, 127, 0.12)); }
  .who { font-size: 0.85em; font-weight: 600; }
  .body { grid-column: 1 / 2; font-size: 0.9em; overflow-wrap: anywhere; }
  .hit time { grid-row: 1; grid-column: 2; font-size: 0.75em; opacity: 0.7; white-space: nowrap; }
  mark { background: var(--accent, #3f8f5f); color: inherit; border-radius: 3px; padding: 0 1px; }
  .note { padding: 8px; font-size: 0.9em; opacity: 0.75; }
</style>
