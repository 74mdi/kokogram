<script lang="ts">
  import Icon from './Icon.svelte';
  import { Api, type MemberInfo } from './api';
  import { store } from './store.svelte';
  import { slot } from './identity';
  let { server, name, onclose }: { server: number; name: string; onclose: () => void } = $props();
  let info = $state<MemberInfo | null>(null);
  let error = $state('');
  let copied = $state(false);
  let dlg: HTMLDialogElement | undefined = $state();
  $effect(() => {
    dlg?.showModal();
    new Api(store.base, store.token).memberInfo(server, name).then((i) => (info = i), (e) => (error = e instanceof Error ? e.message : 'Could not load.'));
  });
  const day = (t: number) => new Date(t).toLocaleDateString([], { year: 'numeric', month: 'short', day: 'numeric' });
  async function copy() {
    try {
      await navigator.clipboard.writeText(name);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      error = 'Copy is blocked by the browser.';
    }
  }
</script>

<dialog class="card" bind:this={dlg} aria-label="About {name}" onclose={onclose} onclick={(e) => e.target === dlg && dlg?.close()}>
  <header>
    <strong class={'c' + slot(name).color}>{name}</strong>
    <button class="ic" aria-label="Close" title="Close" onclick={() => dlg?.close()}><Icon name="close" /></button>
  </header>
  {#if info}
    <dl>
      <dt>Status</dt><dd>{info.online ? 'online' : 'offline'}</dd>
      <dt>Role</dt><dd>{info.role}</dd>
      <dt>Joined</dt><dd>{day(info.joined)}</dd>
      <dt>Account</dt><dd>created {day(info.account_created)}</dd>
      <dt>Messages</dt><dd>{info.messages} here</dd>
    </dl>
  {:else if error}<p class="err" role="alert">{error}</p>{:else}<p class="note">Loading</p>{/if}
  <button class="btn" onclick={copy}><Icon name={copied ? 'check' : 'copy'} />{copied ? 'Copied' : 'Copy username'}</button>
</dialog>
