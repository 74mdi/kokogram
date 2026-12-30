<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { store } from './store.svelte';
  import type { ChatInfo } from './protocol';

  let { chat, onclose }: { chat: ChatInfo; onclose: () => void } = $props();
  let q = $state('');
  let hits = $state<string[]>([]);
  let error = $state('');
  let input: HTMLInputElement | undefined = $state();
  let seq = 0;
  const members = $derived(chat.members ?? []);
  const owner = $derived(chat.owner === store.me);
  onMount(() => input?.focus());
  // Same rule as the new-chat panel: a failed lookup says so instead of showing nothing, and the hits from the last
  // successful one are cleared so Enter cannot add somebody the search did not just find.
  let searchErr = $state('');
  async function runSearch(term: string, mine: number) {
    searchErr = '';
    try {
      const r = await store.searchUsers(term);
      if (mine === seq) hits = r.filter((n) => !members.includes(n));
    } catch (e) {
      if (mine !== seq) return;
      hits = [];
      searchErr = 'could not look up people: ' + (e instanceof Error ? e.message : 'the server could not be reached');
    }
  }
  $effect(() => {
    const term = q.trim();
    const mine = ++seq;
    if (!owner) return;
    const t = setTimeout(() => void runSearch(term, mine), 120);
    return () => clearTimeout(t);
  });
  async function act(f: () => Promise<void>, done = false) {
    error = '';
    try {
      await f();
      q = '';
      if (done) onclose();
    } catch (e) {
      error = e instanceof Error ? e.message : 'That did not work.';
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings" open aria-label="Group members">
    <header><h2>{chat.peer}</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    <p class="note">Made by {chat.owner}. {members.length} of 8 people. Messages are encrypted; the server knows the name and who is in the group.</p>
    <div class="pick">
      {#each members as n (n)}
        <div class="member"><span>{#if store.names[n]}{store.names[n]} <small class="uname">{n}</small>{:else}{n}{/if}{n === store.me ? ' (you)' : ''}{n === chat.owner ? ', owner' : ''}</span>
          {#if owner && n !== store.me}<button class="mini" onclick={() => act(() => store.removeGroupMember(chat.id, n))}>Remove</button>{/if}
        </div>
      {/each}
    </div>
    {#if owner && members.length < 8}
      <div class="field">
        <label class="fname" for="gadd">Add someone</label>
        <input id="gadd" bind:this={input} bind:value={q} autocomplete="off" onkeydown={(e) => e.key === 'Enter' && hits[0] && act(() => store.addGroupMember(chat.id, hits[0]!))} />
      </div>
      <div class="pick">
        {#each hits as n}
          <button onclick={() => act(() => store.addGroupMember(chat.id, n))}>{n}</button>
        {:else}
          {#if searchErr}
            <p class="note" role="alert">{searchErr}</p>
            <button class="mini" onclick={() => void runSearch(q.trim(), ++seq)}>try again</button>
          {/if}
        {/each}
      </div>
    {/if}
    {#if !owner}<button class="btn" onclick={() => act(() => store.removeGroupMember(chat.id, store.me), true)}>Leave group</button>{/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </dialog>
</div>
