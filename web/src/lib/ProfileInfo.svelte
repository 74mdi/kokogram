<script lang="ts">
  import Icon from './Icon.svelte';
  import Avatar from './Avatar.svelte';
  import { store } from './store.svelte';
  import { presenceWords } from './presence';

  let { user, onclose }: { user: string; onclose: () => void } = $props();
  // The block button's label is a claim about the account's blocked list, so it is only drawn when that list is known.
  // The store already refuses to answer for a failed ask (blockedError, with the old list kept); this panel now says so
  // in place of the button, and offers the ask again.
  // The action's own failure used to land in the chat view's error line, behind this dialog: it is shown here instead.
  let blockErr = $state('');
  async function toggleBlock() {
    blockErr = '';
    const before = store.error;
    await store.setBlocked(user, !store.isBlocked(user));
    if (store.error && store.error !== before) {
      blockErr = store.error;
      store.error = '';
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings profile" open aria-label="Profile information">
    <header><h2>Profile</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    <div class="profile-head"><Avatar {user} size={72} /><div><h3>{#if store.names[user]}{store.names[user]} <small class="uname">@{user}</small>{:else}@{user}{/if}</h3><p class="note">{presenceWords(store.link, store.isOnline(user))}</p></div></div>
    <p class="note">Messages with @{user} are end-to-end encrypted. The server cannot read their text or attachments.</p>
    <p class="note">Profile pictures are shared only through encrypted chat messages and stay on your devices.</p>
    <div class="field">
      {#if store.blockedError}
        <p class="note" role="alert">{store.blockedError}</p>
        <button type="button" onclick={() => void store.refreshBlocked()}>try again</button>
      {:else}
        <button type="button" onclick={toggleBlock}>
          {store.isBlocked(user) ? 'Unblock @' + user : 'Block @' + user}
        </button>
        <p class="note">
          {#if store.isBlocked(user)}
            Their messages are refused by the server while they are blocked. Unblocking lets them through again.
          {:else}
            Blocking stops their messages reaching you. You can undo it here whenever you want.
          {/if}
        </p>
      {/if}
      {#if blockErr}<p class="note" role="alert">{blockErr}</p>{/if}
    </div>
  </dialog>
</div>
