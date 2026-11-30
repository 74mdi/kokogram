<script lang="ts">
  import Icon from './Icon.svelte';
  import Avatar from './Avatar.svelte';
  import { store } from './store.svelte';

  let { user, onclose }: { user: string; onclose: () => void } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings profile" open aria-label="Profile information">
    <header><h2>Profile</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    <div class="profile-head"><Avatar {user} size={72} /><div><h3>@{user}</h3><p class="note">{store.isOnline(user) ? 'online now' : 'offline'}</p></div></div>
    <p class="note">Messages with @{user} are end-to-end encrypted. The server cannot read their text or attachments.</p>
    <p class="note">Profile pictures are shared only through encrypted chat messages and stay on your devices.</p>
  </dialog>
</div>
