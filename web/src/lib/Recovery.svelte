<script lang="ts">
  import { onMount } from 'svelte';
  import { store } from './store.svelte';
  import Phrase from './Phrase.svelte';
  let phrase = $state('');
  let saved = $state(false);
  // A failed read used to leave this screen with no phrase and a disabled Continue: the person is stuck, and nothing
  // says why. The line and the retry are what turn that into something they can act on.
  let phraseErr = $state('');
  async function loadPhrase() {
    phraseErr = '';
    try {
      phrase = (await store.recoveryPhrase()) ?? '';
    } catch (e) {
      phraseErr = 'could not read the recovery phrase this browser holds: ' + (e instanceof Error ? e.message : 'the browser did not answer');
    }
  }
  onMount(() => void loadPhrase());
</script>

<main class="login">
  <form onsubmit={(e) => { e.preventDefault(); void store.confirmRecoverySaved(); }} aria-labelledby="t">
    <p class="brand">Kokogram</p>
    <h1 id="t">Save your recovery phrase</h1>
    <p class="fine">If you forget your password, these 12 words get you back into your account. Nobody else can do that, and we cannot show them to you again from the server. Keep them somewhere safe and private.</p>
    {#if phrase}<Phrase {phrase} />{/if}
    {#if phraseErr}
      <p class="err" role="alert">{phraseErr}</p>
      <button type="button" class="btn" onclick={() => void loadPhrase()}>try again</button>
    {/if}
    <p class="fine">It restores access only. Your messages and keys stay on your devices, so a phone you lose takes its history with it.</p>
    <label class="check"><input type="checkbox" bind:checked={saved} /><span>I saved my recovery phrase</span></label>
    <button class="btn primary" disabled={!saved || !phrase}>Continue</button>
  </form>
</main>

<style>
  .check {
    display: flex;
    align-items: center;
    gap: var(--s2);
    color: var(--ink);
  }
  .check input {
    min-height: 0;
    width: 18px;
    height: 18px;
    padding: 0;
    accent-color: var(--ink);
  }
</style>
