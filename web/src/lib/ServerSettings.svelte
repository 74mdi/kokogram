<script lang="ts">
  import Icon from './Icon.svelte';
  import { Api } from './api';
  import { untrack } from 'svelte';
  import { store } from './store.svelte';
  import type { ServerInfo, ServerIcon } from './protocol';

  let { server, onclose }: { server: ServerInfo; onclose: () => void } = $props();
  const FONTS = { sans: 'system-ui, sans-serif', serif: 'Georgia, serif', mono: 'ui-monospace, monospace', cursive: 'cursive' } as const;
  const s0 = untrack(() => server);
  let name = $state(s0.name);
  let letter = $state(s0.icon?.letter ?? s0.name.slice(0, 1));
  let font = $state<ServerIcon['font']>(s0.icon?.font ?? 'sans');
  let fg = $state(s0.icon?.fg ?? '#e6e6e6');
  let bg = $state(s0.icon?.bg ?? '#3a3a3a');
  let renaming = $state<{ id: number; name: string } | null>(null);
  let confirmDel = $state<number | null>(null);
  let invite = $state('');
  let leaving = $state(false);
  let typed = $state('');
  let newCat = $state('');
  let renCat = $state<{ id: number; name: string } | null>(null);
  // Newest first, so a category you just made is at the top.
  const cats = $derived([...(server.categories ?? [])].reverse());
  let error = $state('');
  const admin = $derived(server.role !== 'Member');
  const api = () => new Api(store.base, store.token);
  const letterOk = $derived([...letter].length === 1 && !/\s/.test(letter));

  async function run(f: () => Promise<unknown>) {
    error = '';
    try {
      await f();
      await store.refresh();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed.';
    }
  }
  const save = () => run(() => api().serverSettings(server.id, { name: name.trim(), icon: { letter, font, fg, bg } }));
  const reset = () => run(() => api().serverSettings(server.id, { icon: null }));
  const owner = $derived(server.role === 'Owner');
  const leave = () => run(() => (owner ? api().deleteServer(server.id, typed) : api().leaveServer(server.id))).then(() => !error && onclose());
  const makeInvite = () => run(async () => (invite = (await api().invite(server.id)).code));
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <dialog class="settings" open aria-label="Server settings">
    <header><h2>Server settings</h2><button class="ic" aria-label="Close" onclick={onclose}><Icon name="close" /></button></header>
    {#if admin}
      <div class="field">
        <label class="fname" for="sname">Name</label>
        <input id="sname" bind:value={name} maxlength="48" autocomplete="off" />
      </div>
      <h3>Icon</h3>
      <div class="srow">
        <span class="swatch" style:background={bg} style:color={fg} style:font-family={FONTS[font]}>{letter}</span>
        <input aria-label="Icon letter" bind:value={letter} maxlength="2" size="2" />
        <select aria-label="Icon font" bind:value={font}>{#each Object.keys(FONTS) as f}<option>{f}</option>{/each}</select>
        <input type="color" aria-label="Text color" bind:value={fg} />
        <input type="color" aria-label="Background color" bind:value={bg} />
      </div>
      <div class="srow">
        <button class="btn" onclick={save} disabled={!letterOk || !name.trim()}>Save</button>
        <button class="btn ghost" onclick={reset}>Reset icon</button>
      </div>
      <h3>Categories</h3>
      {#each cats as k (k.id)}
        <div class="srow">
          {#if renCat?.id === k.id}
            <input aria-label="Category name" bind:value={renCat.name} maxlength="32" onkeydown={(e) => { if (e.key === 'Enter') { const r = renCat; renCat = null; r && run(() => api().renameCategory(r.id, r.name)); } else if (e.key === 'Escape') { e.stopPropagation(); renCat = null; } }} />
          {:else}
            <span>{k.name}</span>
            <button class="ic" aria-label="Rename category {k.name}" title="Rename" onclick={() => (renCat = { id: k.id, name: k.name })}><Icon name="edit" /></button>
            <button class="ic" aria-label="Delete category {k.name}" title="Delete (channels are kept)" onclick={() => run(() => api().deleteCategory(k.id))}><Icon name="trash" /></button>
          {/if}
        </div>
      {/each}
      <form class="srow" onsubmit={(e) => { e.preventDefault(); const n = newCat.trim(); newCat = ''; if (n) run(() => api().createCategory(server.id, n)); }}>
        <input aria-label="New category name" placeholder="New category" bind:value={newCat} maxlength="32" />
        <button class="btn ghost" disabled={!newCat.trim()}>Add</button>
      </form>
      <h3>Channels</h3>
      {#each server.channels as c}
        <div class="srow">
          {#if renaming?.id === c.id}
            <input aria-label="Channel name" bind:value={renaming.name} maxlength="32" onkeydown={(e) => { if (e.key === 'Enter') { const r = renaming; renaming = null; r && run(() => api().renameChannel(r.id, r.name)); } else if (e.key === 'Escape') { e.stopPropagation(); renaming = null; } }} />
          {:else}
            <span># {c.name}</span>
            <select aria-label="Category of {c.name}" value={c.category ?? ''} onchange={(e) => { const v = e.currentTarget.value; run(() => api().setChannelCategory(c.id, v === '' ? null : Number(v))); }}>
              <option value="">no category</option>{#each cats as k}<option value={k.id}>{k.name}</option>{/each}
            </select>
            <button class="ic" aria-label="Rename {c.name}" title="Rename" onclick={() => (renaming = { id: c.id, name: c.name })}><Icon name="edit" /></button>
            {#if confirmDel === c.id}
              <button class="btn ghost" onclick={() => { confirmDel = null; run(() => api().deleteChannel(c.id)); }}>Delete {c.name} and its messages</button>
            {:else}
              <button class="ic" aria-label="Delete {c.name}" title="Delete" disabled={server.channels.length < 2} onclick={() => (confirmDel = c.id)}><Icon name="trash" /></button>
            {/if}
          {/if}
        </div>
      {/each}
    {/if}
    <h3>Members</h3>
    {#each server.members as [n, r]}
      <div class="srow"><span>{n}{r !== 'Member' ? ' (' + r.toLowerCase() + ')' : ''}</span>
        {#if admin && r === 'Member'}<button class="ic" aria-label="Kick {n}" title="Kick" onclick={() => run(() => api().kick(server.id, n))}><Icon name="close" /></button>{/if}
      </div>
    {/each}
    <h3>Invite</h3>
    <div class="srow"><button class="btn ghost" onclick={makeInvite}>New invite link</button>{#if invite}<code>{invite}</code>{/if}</div>
    <h3>{owner ? 'Delete server' : 'Leave server'}</h3>
    {#if !leaving}
      <div class="srow"><button class="btn ghost danger" onclick={() => (leaving = true)}>{owner ? 'Delete this server' : 'Leave this server'}</button></div>
    {:else if owner}
      <p>Deletes {server.name} with every channel and message, for everyone. This cannot be undone. Type its name to confirm.</p>
      <form class="srow" onsubmit={(e) => { e.preventDefault(); if (typed === server.name) leave(); }}>
        <input aria-label="Server name" bind:value={typed} autocomplete="off" />
        <button class="btn ghost danger" disabled={typed !== server.name}>Delete</button>
        <button type="button" class="btn ghost" onclick={() => { leaving = false; typed = ''; }}>Cancel</button>
      </form>
    {:else}
      <div class="srow">
        <button class="btn ghost danger" onclick={leave}>Leave {server.name}</button>
        <button class="btn ghost" onclick={() => (leaving = false)}>Cancel</button>
      </div>
    {/if}
    {#if error}<p class="err" role="alert">{error}</p>{/if}
  </dialog>
</div>
