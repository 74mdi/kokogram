<script lang="ts">
  import Icon from './Icon.svelte';
  import { ui, commit, THEMES, SHAPES } from './ui.svelte';

  import { onMount } from 'svelte';
  import { store } from './store.svelte';
  import { pushState, enablePush, disablePush } from './push';

  let pstate = $state<'unsupported' | 'denied' | 'on' | 'off' | 'busy'>('off');
  let perr = $state('');
  onMount(async () => (pstate = await pushState()));
  async function togglePush() {
    perr = '';
    const was = pstate;
    pstate = 'busy';
    try {
      if (was === 'on') await disablePush(store.client());
      else perr = (await enablePush(store.client())) ?? '';
    } catch {
      perr = 'Could not change notifications.';
    }
    pstate = await pushState();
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

    <h3 class="group">Notifications</h3>
    <div class="field">
      <span class="fname" id="s-push">Push on this browser</span>
      {#if pstate === 'unsupported'}
        <p class="note">This browser does not support push notifications.</p>
      {:else if pstate === 'denied'}
        <p class="note">Blocked in the browser settings for this site.</p>
      {:else}
        <div class="seg" role="group" aria-labelledby="s-push">
          <button aria-pressed={pstate === 'on'} disabled={pstate === 'busy'} onclick={togglePush}>{pstate === 'on' ? 'On, tap to turn off' : 'Turn on'}</button>
        </div>
        <p class="note">Sent only when no Kokogram tab is open. The notification says "New message", never the text.</p>
        {#if perr}<p class="note" role="alert">{perr}</p>{/if}
      {/if}
    </div>
  </dialog>
</div>
