<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import { store } from './store.svelte';

  let { user, changed = false, onclose }: { user: string; changed?: boolean; onclose: () => void } = $props();
  let numbers = $state<{ device: number; number: string }[]>([]);
  // The numbers come from this browser's own store, not the server, so the wording is about this browser. On a
  // security surface a failed read must not read as "nothing to compare": the person came here to check a contact, and
  // "no keys yet" is a claim this screen would be making without having read anything.
  let numbersKnown = $state(false);
  let numbersErr = $state('');
  async function loadNumbers() {
    numbersErr = '';
    try {
      numbers = await store.safetyNumbers(user);
      numbersKnown = true;
    } catch (e) {
      numbersKnown = false;
      numbersErr = 'could not read the safety numbers this browser holds: ' + (e instanceof Error ? e.message : 'the browser did not answer');
    }
  }
  onMount(() => void loadNumbers());
  async function accept() {
    await store.acceptKeyChange(user);
    onclose();
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings" open aria-label="Safety number">
    <header><h2>Safety number</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    {#if changed}
      <p class="err" role="alert">{user}'s encryption key changed, so nothing new was sent to them, and what they sent is waiting rather than shown. This happens when they set up a new device or reinstall. Compare the number below with theirs, in person or by a call, then accept the new key and the waiting message opens.</p>
    {:else}
      <p class="note">Compare these numbers with {user}, in person or by a call. If they match on both phones, nobody is in the middle.</p>
    {/if}
    {#if numbersKnown}
      {#each numbers as n (n.device)}<p class="safety" dir="ltr">{n.number}</p>{:else}<p class="note">No keys to compare yet. They appear after the first message.</p>{/each}
    {:else if numbersErr}
      <p class="note" role="alert">{numbersErr}</p>
      <div class="seg"><button onclick={() => void loadNumbers()}>try again</button></div>
    {:else}
      <p class="note">reading the safety numbers this browser holds</p>
    {/if}
    {#if changed}<button class="btn" onclick={accept}>Accept the new key</button>{/if}
  </dialog>
</div>
