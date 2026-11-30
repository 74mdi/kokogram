<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { store } from './store.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let group = $state(false);
  let name = $state('');
  let chosen = $state<string[]>([]);
  let q = $state('');
  let hits = $state<string[]>([]);
  let error = $state('');
  let busy = $state(false);
  let input: HTMLInputElement | undefined = $state();
  let seq = 0;
  onMount(() => input?.focus());
  $effect(() => {
    const term = q.trim();
    const mine = ++seq;
    const t = setTimeout(() => {
      store.searchUsers(term).then((r) => mine === seq && (hits = r), () => {});
    }, 120);
    return () => clearTimeout(t);
  });
  async function open(who: string) {
    try {
      await store.openChat(who);
      onclose();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Could not open.';
    }
  }
  function choose(who: string) {
    if (who !== store.me && !chosen.includes(who)) chosen = [...chosen, who];
    q = '';
    input?.focus();
  }
  async function create() {
    busy = true;
    error = '';
    try {
      await store.createGroup(name.trim(), chosen);
      onclose();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Could not make the group.';
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings" open aria-label={group ? 'New group' : 'New chat'}>
    <header><h2>{group ? 'New group' : 'New chat'}</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    {#if group}
      <div class="field">
        <label class="fname" for="gname">Group name</label>
        <input id="gname" bind:value={name} maxlength="40" autocomplete="off" />
      </div>
    {/if}
    <div class="field">
      <label class="fname" for="dmq">{group ? 'Add people' : 'Find a user'}</label>
      <input id="dmq" bind:this={input} bind:value={q} autocomplete="off" onkeydown={(e) => e.key === 'Enter' && hits[0] && (group ? choose(hits[0]) : open(hits[0]))} />
    </div>
    {#if group && chosen.length}
      <div class="pick">{#each chosen as n}<button onclick={() => (chosen = chosen.filter((x) => x !== n))} aria-label="Remove {n}">{n} <Icon name="close" /></button>{/each}</div>
    {/if}
    <div class="pick">{#each hits.filter((n) => !group || (n !== store.me && !chosen.includes(n))) as n}<button onclick={() => (group ? choose(n) : open(n))}>{n}{n === store.me ? ' (you)' : ''}</button>{:else}<p class="note">No users match.</p>{/each}</div>
    {#if error}<p class="err" role="alert">{error}</p>{/if}
    {#if group}
      <button class="btn" disabled={busy || name.trim() === '' || chosen.length === 0 || chosen.length > 7} onclick={create}>Create group</button>
      <p class="note">Up to 8 people. Messages are encrypted, but the server knows the group name and who is in it.</p>
    {/if}
    <button class="mini" onclick={() => { group = !group; error = ''; }}>{group ? 'Chat with one person instead' : 'Make a group instead'}</button>
  </dialog>
</div>
