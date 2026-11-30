<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';

  let { onclose }: { onclose: (name: string | null) => void } = $props();
  let name = $state('');
  let input: HTMLInputElement | undefined = $state();
  const ok = $derived(name.trim().length > 0 && name.trim().length <= 48);
  onMount(() => input?.focus());

  function esc(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose(null);
  }
  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (ok) onclose(name.trim());
  }
</script>

<svelte:window onkeydown={esc} />

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose(null)}>
  <dialog class="settings" open aria-label="Create a server">
    <header>
      <h2>Create a server</h2>
      <button class="ic" aria-label="Close" onclick={() => onclose(null)}><Icon name="close" /></button>
    </header>
    <form class="field" onsubmit={submit}>
      <label class="fname" for="srvname">Server name</label>
      <input id="srvname" bind:this={input} bind:value={name} maxlength="48" autocomplete="off" />
      <button class="btn" type="submit" disabled={!ok}>Create</button>
    </form>
  </dialog>
</div>
