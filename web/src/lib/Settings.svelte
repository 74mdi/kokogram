<script lang="ts">
  import Icon from './Icon.svelte';
  import Avatar from './Avatar.svelte';
  import { prepareAvatar } from './image';
  import { ui, commit, THEMES, SHAPES } from './ui.svelte';

  import { onMount } from 'svelte';
  import { store } from './store.svelte';
  import type { DeviceInfo } from './api';
  import { pushSupported, pushEnabled, enablePush, disablePush } from './webpush';
  import { noteSupported } from './notify';

  import Phrase from './Phrase.svelte';
  let phrase = $state('');
  let shown = $state(false);
  let recoveryPass = $state('');
  let recoveryErr = $state('');
  let recoveryBusy = $state(false);
  // The phrase read used to drop its failure too: with no answer the section fell through to "This browser does not hold
  // your recovery phrase", which is a claim about this browser's store made without reading it. Three states, like the
  // others - and the wording is about this browser, because that is where the phrase is kept, not on the server.
  let phraseAsked = $state(false);
  let phraseErr = $state('');
  async function loadPhrase() {
    phraseErr = '';
    phraseAsked = false;
    try {
      phrase = (await store.recoveryPhrase()) ?? '';
    } catch (e) {
      phraseErr = 'could not read the recovery phrase this browser holds: ' + (e instanceof Error ? e.message : 'the browser did not answer');
    }
    phraseAsked = true;
  }
  onMount(() => void loadPhrase());
  async function makePhrase(e: SubmitEvent) {
    e.preventDefault();
    recoveryErr = '';
    recoveryBusy = true;
    try {
      phrase = await store.newRecoveryPhrase(recoveryPass);
      recoveryPass = '';
      shown = true;
    } catch (err) {
      recoveryErr = err instanceof Error ? err.message : 'Could not make a new phrase.';
    }
    recoveryBusy = false;
  }

  // A failed ask is not an empty answer. The devices list used to be filled by a promise whose rejection was dropped,
  // so a browser that could not reach the server drew the Devices section with no devices in it - the screen saying the
  // account has one device, which it had not asked. The same shape sat on the push control: a failed ask left it
  // reading "Turn on" whether alerts were on or not.
  let devices = $state<DeviceInfo[]>([]);
  let devicesKnown = $state(false);
  let devicesErr = $state('');
  async function loadDevices() {
    devicesErr = '';
    try {
      devices = await store.devices();
      devicesKnown = true;
    } catch (e) {
      devicesKnown = false;
      devicesErr = 'could not ask the server which devices are linked: ' + (e instanceof Error ? e.message : 'the server could not be reached');
    }
  }
  onMount(() => void loadDevices());
  let push = $state(false);
  let pushKnown = $state(false);
  let pushAskErr = $state('');
  let pushErr = $state('');
  async function loadPush() {
    pushAskErr = '';
    try {
      push = await pushEnabled();
      pushKnown = true;
    } catch (e) {
      pushKnown = false;
      pushAskErr = 'could not ask this browser whether alerts are on: ' + (e instanceof Error ? e.message : 'the browser did not answer');
    }
  }
  onMount(() => void loadPush());
  async function togglePush() {
    pushErr = '';
    try {
      if (push) await disablePush();
      else await enablePush();
      push = !push;
    } catch (e) {
      pushErr = e instanceof Error ? e.message : 'Could not change notifications.';
    }
  }
  let noteErr = $state('');
  async function toggleLocal() {
    noteErr = '';
    try {
      if (!store.notifyPrefs.on) {
        // Asked from this click, which is the gesture a browser wants before it will allow an alert.
        const p = await Notification.requestPermission();
        if (p !== 'granted') {
          noteErr = 'This browser is not allowing notifications for this site, so nothing can be shown. Allow them in the address bar, then try again.';
          return;
        }
      }
      store.setNotify({ ...store.notifyPrefs, on: !store.notifyPrefs.on });
    } catch {
      noteErr = 'Could not change notifications.';
    }
  }

  let nameDraft = $state(store.names[store.me] ?? '');
  let nameErr = $state('');
  async function saveName() {
    nameErr = '';
    try {
      await store.setName(nameDraft.trim() ? nameDraft.trim() : null);
    } catch (e) {
      nameErr = e instanceof Error ? e.message : 'Could not set the name.';
    }
  }
  let avatarErr = $state('');
  async function pickAvatar(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    avatarErr = '';
    try {
      await store.setAvatar(await prepareAvatar(file));
    } catch (err) {
      avatarErr = err instanceof Error ? err.message : 'Could not set the picture.';
    }
  }
  let { onclose }: { onclose: () => void } = $props();

  const accents: { name: string; value: string }[] = [
    { name: 'Theme default', value: '' },
    { name: 'Blue', value: '#8fb4e8' },
    { name: 'Green', value: '#8fd0a0' },
    { name: 'Amber', value: '#e6c274' },
    { name: 'Rose', value: '#d897b8' },
    { name: 'Violet', value: '#b897d8' },
    { name: 'Teal', value: '#97d8d8' },
  ];

  function pick(kind: 'theme' | 'shape', v: string) {
    if (kind === 'theme') ui.theme = v as typeof ui.theme;
    else ui.shape = v as typeof ui.shape;
    commit();
  }
  function accent(v: string) {
    ui.accent = v;
    commit();
  }
  function esc(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
  }
</script>

<svelte:window onkeydown={esc} />

<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings" open aria-label="Settings">
    <header>
      <h2>Settings</h2>
      <button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button>
    </header>

    <h3 class="group">Appearance</h3>
    <div class="field">
      <span class="fname" id="s-theme">Theme</span>
      <div class="seg" role="group" aria-labelledby="s-theme">
        {#each THEMES as t}
          <button aria-pressed={ui.theme === t} onclick={() => pick('theme', t)}>{t[0].toUpperCase() + t.slice(1)}</button>
        {/each}
      </div>
    </div>

    <div class="field">
      <span class="fname" id="s-accent">Accent color</span>
      <div class="swatches" role="group" aria-labelledby="s-accent">
        {#each accents as a}
          <button
            class="swatch"
            class:def={a.value === ''}
            style:background={a.value || undefined}
            aria-label={a.name}
            title={a.name}
            aria-pressed={ui.accent === a.value}
            onclick={() => accent(a.value)}
          ></button>
        {/each}
        <label class="swatch custom" title="Custom color">
          <span class="sr">Custom color</span>
          <input type="color" value={ui.accent || '#8fb4e8'} oninput={(e) => accent(e.currentTarget.value)} />
        </label>
      </div>
    </div>

    <div class="field">
      <span class="fname" id="s-shape">Button and panel shape</span>
      <div class="seg" role="group" aria-labelledby="s-shape">
        {#each SHAPES as s}
          <button aria-pressed={ui.shape === s} onclick={() => pick('shape', s)}>
            <span class="shape-demo" data-shape={s}></span>{s[0].toUpperCase() + s.slice(1)}
          </button>
        {/each}
      </div>
    </div>

    <p class="note">Saved on your account so your other devices follow. Only these three choices are stored, never messages.</p>
    {#if store.appearanceError}<p class="note" role="alert">{store.appearanceError}</p>{/if}

    <h3 class="group">Privacy</h3>
    <div class="field">
      {#if store.privacyError}
        <p class="note" role="alert">{store.privacyError}</p>
        <div class="seg"><button onclick={() => void store.refreshPrivacy()}>try again</button></div>
      {:else if !store.privacyKnown}
        <p class="note">asking the server which settings this account has</p>
      {/if}
      <span class="fname" id="s-presence">Show when I am online</span>
      <div class="seg" role="group" aria-labelledby="s-presence">
        <button aria-pressed={store.privacy.presence} onclick={() => void store.setPrivacy('presence', true)}>On</button>
        <button aria-pressed={!store.privacy.presence} onclick={() => void store.setPrivacy('presence', false)}>Off</button>
      </div>
      <span class="fname" id="s-receipts">Send read receipts</span>
      <div class="seg" role="group" aria-labelledby="s-receipts">
        <button aria-pressed={store.privacy.read_receipts} onclick={() => void store.setPrivacy('read_receipts', true)}>On</button>
        <button aria-pressed={!store.privacy.read_receipts} onclick={() => void store.setPrivacy('read_receipts', false)}>Off</button>
      </div>
      <span class="fname" id="s-typing">Send typing indicators</span>
      <div class="seg" role="group" aria-labelledby="s-typing">
        <button aria-pressed={store.privacy.typing} onclick={() => void store.setPrivacy('typing', true)}>On</button>
        <button aria-pressed={!store.privacy.typing} onclick={() => void store.setPrivacy('typing', false)}>Off</button>
      </div>
      <p class="note">These sync across your devices. Turning them off hides you; you still see people who share theirs.</p>
    </div>

    <h3 class="group">Shortcuts</h3>
    <p class="note">Ctrl/⌘ N opens a new chat. Ctrl/⌘ , opens settings. Escape closes an open panel. Enter sends a message; Shift+Enter adds a line.</p>

    <h3 class="group">Display name</h3>
    <div class="field">
      <div class="seg" role="group" aria-label="Display name">
        <input bind:value={nameDraft} maxlength="32" placeholder="your name" aria-label="Display name" oninput={() => (nameErr = '')} />
        <button onclick={() => void saveName()}>Save</button>
      </div>
      {#if nameErr}<p class="note" role="alert">{nameErr}</p>{/if}
      <p class="note">Shown to the people you chat with, sealed like a message. The server never sees it. Leave it empty and they see your username.</p>
    </div>

    <h3 class="group">Profile picture</h3>
    <div class="field">
      <div class="seg" role="group" aria-label="Profile picture">
        <Avatar user={store.me} size={32} />
        <label class="mini"><input type="file" accept="image/*" hidden onchange={pickAvatar} />Choose</label>
        {#if store.avatars[store.me]}<button onclick={() => void store.setAvatar(null)}>Remove</button>{/if}
      </div>
      {#if avatarErr}<p class="note" role="alert">{avatarErr}</p>{/if}
      <p class="note">Cropped to a small square and sent sealed to the people you chat with. The server never sees it.</p>
    </div>

    {#if noteSupported() || pushSupported()}
      <h3 class="group">Notifications</h3>
      {#if noteSupported()}
        <div class="field">
          <span class="fname" id="s-local">While this tab is in the background</span>
          <div class="seg" role="group" aria-labelledby="s-local">
            <button aria-pressed={store.notifyPrefs.on} onclick={toggleLocal}>{store.notifyPrefs.on ? 'On, tap to turn off' : 'Turn on'}</button>
          </div>
          {#if noteErr}<p class="note" role="alert">{noteErr}</p>{/if}
          <p class="note">Drawn by this browser from what this device already holds, so nothing extra is sent anywhere. Tap it to open the chat.</p>
        </div>
        <div class="field">
          <span class="fname" id="s-what">What the alert says</span>
          <div class="seg" role="group" aria-labelledby="s-what">
            <button aria-pressed={!store.notifyPrefs.hide} onclick={() => store.setNotify({ ...store.notifyPrefs, hide: false })}>Who and what</button>
            <button aria-pressed={store.notifyPrefs.hide} onclick={() => store.setNotify({ ...store.notifyPrefs, hide: true })}>New message only</button>
          </div>
          <p class="note">{store.notifyPrefs.hide ? 'The alert says "New message" and nothing else.' : 'The alert shows who wrote and what they said.'}</p>
        </div>
      {/if}
      {#if pushSupported()}
        <div class="field">
          <span class="fname" id="s-push">When the app is closed</span>
          {#if pushKnown}
            <div class="seg" role="group" aria-labelledby="s-push">
              <button aria-pressed={push} onclick={togglePush}>{push ? 'On, tap to turn off' : 'Turn on'}</button>
            </div>
          {:else if pushAskErr}
            <p class="note" role="alert">{pushAskErr}</p>
            <div class="seg"><button onclick={() => void loadPush()}>try again</button></div>
          {:else}
            <p class="note">asking this browser whether alerts are on</p>
          {/if}
          {#if pushErr}<p class="note" role="alert">{pushErr}</p>{/if}
          <p class="note">A generic "New message" alert when the app is closed. It never carries a name or text.</p>
        </div>
      {/if}
    {/if}

    <h3 class="group">Recovery phrase</h3>
    <div class="field">
      {#if phrase}
        <p class="note">Twelve words that sign you back in if you lose your password. Anyone who has them can take over your account, so keep them private.</p>
        <div class="seg"><button aria-pressed={shown} onclick={() => (shown = !shown)}>{shown ? 'Hide' : 'Show'}</button></div>
        {#if shown}<Phrase {phrase} />{/if}
        <p class="note">It restores access only, not message history.</p>
      {:else if phraseErr}
        <p class="note" role="alert">{phraseErr}</p>
        <div class="seg"><button onclick={() => void loadPhrase()}>try again</button></div>
      {:else if !phraseAsked}
        <p class="note">reading the recovery phrase this browser holds</p>
      {:else}
        <p class="note">This browser does not hold your recovery phrase. It is kept only on the device that made it. Make a new one with your password. The old phrase stops working.</p>
        <form class="stack" onsubmit={makePhrase}>
          <label>Password<input type="password" autocomplete="current-password" bind:value={recoveryPass} required /></label>
          <p class="err" role="alert">{recoveryErr}</p>
          <button class="btn" disabled={recoveryBusy}>Make a new phrase</button>
        </form>
      {/if}
    </div>

    <h3 class="group">Devices</h3>
    <div class="field">
      {#if devicesKnown}
        {#each devices as d (d.id)}
          <p class="note">{d.name}{d.current ? ' (this one)' : ''}, last active {new Date(d.last_active).toLocaleDateString()}</p>
        {/each}
      {:else if devicesErr}
        <p class="note" role="alert">{devicesErr}</p>
        <div class="seg"><button onclick={() => void loadDevices()}>try again</button></div>
      {:else}
        <p class="note">asking the server which devices are linked</p>
      {/if}
      <p class="note">Each device has its own keys. Messages are sealed once per device.</p>
    </div>
  </dialog>
</div>
