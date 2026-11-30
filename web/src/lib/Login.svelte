<script lang="ts">
  import { store } from './store.svelte';
  import { mixedContent, normalizeUsername, passwordOk, usernameMessage, PASSWORD_MIN } from './rules';
  let mode = $state<'login' | 'register' | 'recover'>('login');
  let phrase = $state('');
  let username = $state('');
  let password = $state('');
  let busy = $state(false);
  let local = $state('');
  let changing = $state(false);
  let url = $state('');
  function saveServer() {
    try {
      store.setServer(url);
      changing = false;
      local = '';
    } catch (e) {
      local = e instanceof Error ? e.message : 'Enter an http or https address.';
    }
  }
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    local = '';
    const n = normalizeUsername(username);
    if (!n.ok) return void (local = usernameMessage[n.error]);
    if (mode !== 'login' && !passwordOk(password)) return void (local = `Use at least ${PASSWORD_MIN} characters.`);
    busy = true;
    if (mode === 'recover') await store.recover(n.name, phrase, password);
    else await store.auth(mode, n.name, password);
    busy = false;
  }
</script>

<main class="login">
  <form onsubmit={submit} aria-labelledby="t">
    <p class="brand">Kokogram</p>
    <p class="mean">from "coucou", a friendly French hello</p>
    <h1 id="t">{mode === 'login' ? 'Sign in' : mode === 'register' ? 'Create account' : 'Recover your account'}</h1>
    <label>Username<input name="username" autocomplete="username" autocapitalize="none" spellcheck="false" bind:value={username} required /></label>
    {#if mode === 'recover'}
      <label>Recovery phrase<textarea name="phrase" rows="3" autocapitalize="none" autocomplete="off" spellcheck="false" placeholder="12 words, separated by spaces" bind:value={phrase} required></textarea></label>
    {/if}
    <label>{mode === 'recover' ? 'New password' : 'Password'}<input name="password" type="password" autocomplete={mode === 'login' ? 'current-password' : 'new-password'} bind:value={password} required /></label>
    <p class="err" role="alert">{local || store.error}</p>
    <button class="btn primary" disabled={busy}>{mode === 'login' ? 'Sign in' : mode === 'register' ? 'Create account' : 'Recover account'}</button>
    {#if mode === 'login'}<button type="button" class="switch" onclick={() => { mode = 'recover'; local = ''; store.error = ''; }}>Forgot your password? <span>Use your recovery phrase</span></button>{/if}
    <button type="button" class="switch" onclick={() => { mode = mode === 'login' ? 'register' : 'login'; local = ''; store.error = ''; }}>
      {mode === 'login' ? 'New here?' : mode === 'register' ? 'Have an account?' : 'Remembered it?'} <span>{mode === 'login' ? 'Create an account' : 'Sign in'}</span>
    </button>
    {#if changing}
      <label>Server address
        <span class="server"><input name="server" inputmode="url" autocapitalize="none" spellcheck="false" placeholder="https://your-server.example" bind:value={url} onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); saveServer(); } }} /><button type="button" class="btn" onclick={saveServer}>Use</button></span>
      </label>
      {#if mixedContent(location.protocol, url)}<p class="err" role="note">Browsers block plain http servers from an https page like this one, so this will most likely fail. Use an https address, or open the app from your own server over http.</p>{/if}
    {/if}
    <p class="fine">Server: {store.base}. <button type="button" class="switch" onclick={() => { changing = !changing; url = store.base; }}><span>{changing ? 'Cancel' : 'Change'}</span></button> Messages are end-to-end encrypted. Your keys stay in this browser.</p>
  </form>
</main>
