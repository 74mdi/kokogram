<script lang="ts">
  import Icon from './Icon.svelte';
  import Avatar from './Avatar.svelte';
  import { store } from './store.svelte';
  import { presenceWords } from './presence';

  let { user, onclose }: { user: string; onclose: () => void } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings profile" open aria-label="Profile information">
    <header><h2>Profile</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    <div class="profile-head"><Avatar {user} size={72} /><div><h3>{#if store.names[user]}{store.names[user]} <small class="uname">@{user}</small>{:else}@{user}{/if}</h3><p class="note">{presenceWords(store.link, store.isOnline(user))}</p></div></div>
    <p class="note">Messages with @{user} are end-to-end encrypted. The server cannot read their text or attachments.</p>
    <p class="note">Profile pictures are shared only through encrypted chat messages and stay on your devices.</p>
    <div class="field">
      <button type="button" onclick={() => store.setBlocked(user, !store.isBlocked(user))}>
        {store.isBlocked(user) ? 'Unblock @' + user : 'Block @' + user}
      </button>
      <p class="note">
        {#if store.blockedError}
          {store.blockedError}
        {:else if store.isBlocked(user)}
          Their messages are refused by the server while they are blocked. Unblocking lets them through again.
        {:else}
          Blocking stops their messages reaching you. You can undo it here whenever you want.
        {/if}
      </p>
    </div>
  </dialog>
</div>
