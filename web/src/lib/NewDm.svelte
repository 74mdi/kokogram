<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { Api } from './api';
  import { store } from './store.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let q = $state('');
  let hits = $state<string[]>([]);
  let error = $state('');
  let input: HTMLInputElement | undefined = $state();
  let seq = 0;
  const api = () => new Api(store.base, store.token);
  onMount(() => input?.focus());
  $effect(() => {
    const term = q.trim();
    const mine = ++seq;
    const t = setTimeout(() => {
      api().searchUsers(term).then((r) => mine === seq && (hits = r), () => {});
    }, 120);
    return () => clearTimeout(t);
  });
  async function open(name: string) {
    try {
      const { channel_id } = await api().openDm(name);
      await store.refresh();
      await store.select(channel_id);
      onclose();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Could not open.';
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings" open aria-label="New message">
    <header><h2>New message</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    <div class="field">
      <label class="fname" for="dmq">Find a user</label>
      <input id="dmq" bind:this={input} bind:value={q} autocomplete="off" onkeydown={(e) => e.key === 'Enter' && hits[0] && open(hits[0])} />
    </div>
    <div class="pick">{#each hits as n}<button onclick={() => open(n)}>{n}{n === store.me ? ' (you)' : ''}</button>{:else}<p class="note">No users match.</p>{/each}</div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </dialog>
</div>
