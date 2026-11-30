<script lang="ts">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import Row from './Row.svelte';
  import { store, KEEP } from './store.svelte';
  import { messageOk } from './rules';
  import Settings from './Settings.svelte';
  import { setBadge } from './push';
  import { slot } from './identity';
  import CreateServer from './CreateServer.svelte';
  import MemberCard from './MemberCard.svelte';
  import ServerSettings from './ServerSettings.svelte';
  import NewDm from './NewDm.svelte';
  import { Api } from './api';
  import type { ChannelInfo } from './protocol';
  import { panels, startDrag, nudge } from './panels.svelte';

  let draft = $state('');
  let editing = $state<number | null>(null);
  let replyTo = $state<number | null>(null);
  let drawer = $state(false);
  let settings = $state(false);
  let creating = $state(false);
  let srvSettings = $state(false);
  let newDm = $state(false);
  let pick = $state(0);
  let area: HTMLTextAreaElement | undefined = $state();
  const FONTS: Record<string, string> = { sans: 'system-ui, sans-serif', serif: 'Georgia, serif', mono: 'ui-monospace, monospace', cursive: 'cursive' };
  const token = $derived(/(^|\s)@([A-Za-z0-9_.-]*)$/.exec(draft));
  const cands = $derived.by(() => {
    if (!token || !server || editing !== null) return [] as string[];
    const p = token[2].toLowerCase();
    const names = server.members.map(([n]) => n);
    if (server.role !== 'Member') names.unshift('everyone');
    return names.filter((n) => n.toLowerCase().startsWith(p) && n.toLowerCase() !== p).slice(0, 6);
  });
  $effect(() => { void cands.length; pick = 0; });
  function complete(name: string) {
    draft = draft.replace(/@([A-Za-z0-9_.-]*)$/, '@' + name + ' ');
    area?.focus();
  }
  let cardFor = $state<string | null>(null);
  let vw = $state(1280);
  let list: HTMLElement | undefined = $state();
  let stick = true;

  const server = $derived(store.data?.servers.find((s) => s.channels.some((c) => c.id === store.channelId)));
  const channel = $derived(store.channels().find((c) => c.id === store.channelId));
  const msgs = $derived(store.channelId === null ? [] : (store.messages[store.channelId] ?? []));
  const showMembers = $derived(!!server && panels.membersOpen);
  const cols = $derived(panels.columns(vw, !!server));
  const who = $derived(Math.min(16, Math.max(4, ...msgs.map((m) => m.author.length), store.me.length)));
  const mine = $derived(store.pending.filter((p) => p.channel_id === store.channelId));
  const typers = $derived(Object.entries(store.typing[store.channelId ?? -1] ?? {}).filter(([n, t]) => t > now && n !== store.me).map(([n]) => n));
  let now = $state(Date.now());
  // Drafts survive a reload and follow the channel: load on switch, save shortly after typing stops.
  let draftFor: number | null = null;
  $effect(() => setBadge(store.unreadTotal()));
  $effect(() => {
    void panels.listOpen;
    void panels.membersOpen;
    panels.save();
  });
  $effect(() => {
    const id = store.channelId;
    if (id === null || id === draftFor) return;
    draftFor = id;
    editing = null;
    replyTo = null;
    draft = '';
    store.getDraft(id).then((d) => {
      if (draftFor === id && !draft) draft = d ?? '';
    });
  });
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  function saveDraft() {
    clearTimeout(saveTimer);
    const id = store.channelId;
    if (id === null || editing !== null) return;
    const text = draft;
    saveTimer = setTimeout(() => store.setDraft(id, text), 400);
  }
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  const title = (c: { name: string }, dm: boolean) => (dm ? c.name.replace(store.me, '').replace(/[,:\s]+/g, ' ').trim() || c.name : c.name);
  const mentions = (t: string) => new RegExp(`(^|\\s)@${store.me.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![a-z0-9_.-])`, 'i').test(t);

  $effect(() => {
    void msgs.length;
    void mine.length;
    if (stick) tick().then(() => list && (list.scrollTop = list.scrollHeight));
  });

  function onscroll() {
    if (!list) return;
    stick = list.scrollHeight - list.scrollTop - list.clientHeight < 40;
    if (list.scrollTop < 80 && store.channelId !== null && store.hasMore[store.channelId] && msgs.length < KEEP) {
      const h = list.scrollHeight;
      store.loadOlder(store.channelId).then(() => tick().then(() => list && (list.scrollTop += list.scrollHeight - h)));
    }
  }

  const byId = $derived(new Map(msgs.map((x) => [x.id, x])));
  const replying = $derived(replyTo === null ? null : (byId.get(replyTo) ?? null));
  let flash = $state<number | null>(null);
  /** Scrolls the original into view, easing unless the user asked for less motion. */
  function jump(id: number) {
    const el = list?.querySelector<HTMLElement>('#m' + id);
    if (!el) return;
    stick = false;
    el.scrollIntoView({ behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'center' });
    flash = id;
    setTimeout(() => flash === id && (flash = null), 1400);
  }
  let cmdNote = $state('');
  async function joinInvite(code: string) {
    try {
      const { server_id } = await new Api(store.base, store.token).join(code);
      await store.refresh();
      const joined = store.data?.servers.find((s) => s.id === server_id);
      if (joined?.channels[0]) store.select(joined.channels[0].id);
    } catch (e) {
      store.error = e instanceof Error ? e.message : 'Could not join.';
    }
  }
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (store.channelId === null || !messageOk(draft)) return;
    if (draft.startsWith('/') && editing === null) {
      const { slashCommand } = await import('./actions');
      const out = await slashCommand(draft, server?.id ?? null, server?.name ?? '');
      if (out !== null) {
        cmdNote = out;
        draft = '';
        clearTimeout(saveTimer);
        store.setDraft(store.channelId, '');
        setTimeout(() => (cmdNote = ''), 6000);
        return;
      }
    }
    if (editing !== null) store.edit(editing, draft.trim());
    else store.send(store.channelId, draft.trim(), replyTo);
    draft = '';
    editing = null;
    replyTo = null;
    stick = true;
    clearTimeout(saveTimer);
    store.setDraft(store.channelId, '');
  }
  function keydown(e: KeyboardEvent) {
    if (cands.length) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        pick = (pick + (e.key === 'ArrowDown' ? 1 : cands.length - 1)) % cands.length;
        return;
      }
      if (e.key === 'Enter' || e.key === 'Tab') {
        e.preventDefault();
        complete(cands[pick]);
        return;
      }
    }
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      (e.currentTarget as HTMLTextAreaElement).form?.requestSubmit();
    } else if (e.key === 'Escape') {
      editing = null;
      replyTo = null;
      draft = '';
    }
  }
  async function create(name: string | null) {
    creating = false;
    if (name?.trim()) {
      const { createServer } = await import('./actions');
      await createServer(name.trim());
    }
  }
</script>

<svelte:window bind:innerWidth={vw} />
<div class="shell" style:grid-template-columns={cols} style:--who="{who}ch">
  <nav class="rail" aria-label="Servers and direct messages">
    <button class="tile" aria-label="Direct messages" title="Direct messages" aria-current={!server} onclick={() => { const d = store.data?.dms[0]; if (d) { drawer = true; store.select(d.id); } else newDm = true; }}><Icon name="dm" /></button>
    {#each store.data?.servers ?? [] as s}
      <button class="tile" aria-label={s.name} title={s.name} class:icon={!!s.icon} style={s.icon ? `background:${s.icon.bg};color:${s.icon.fg};font-family:${FONTS[s.icon.font]}` : ''} aria-current={s.channels.some((c) => c.id === store.channelId)} onclick={() => { drawer = true; s.channels[0] && store.select(s.channels[0].id); }}>{s.icon ? s.icon.letter : s.name.slice(0, 1).toLowerCase()}</button>
    {/each}
    <button class="tile" aria-label="Create server" title="Create server" onclick={() => (creating = true)}><Icon name="plus" /></button>
    <div class="grow"></div>
    <button class="tile" aria-label="Settings" title="Settings" onclick={() => (settings = true)}><Icon name="settings" /></button>
  </nav>
  <nav class="chans" class:open={drawer} class:closed={!panels.listOpen} aria-label="Channels">
    <h2>{server?.name ?? 'Direct messages'}</h2>
    {#snippet chanRow(c: ChannelInfo)}
      <button class="chan" aria-current={c.id === store.channelId} onclick={() => { drawer = false; store.select(c.id); }}>
        {#if server}<Icon name="hash" />{:else}<i class="dot" class:on={store.isOnline(title(c, true))} role="img" aria-label={store.isOnline(title(c, true)) ? 'online' : 'offline'}></i>{/if}<span>{title(c, !server)}</span>{#if c.unread > 0}<b class="badge" aria-label="{c.unread} unread">{c.unread}</b>{/if}
      </button>
    {/snippet}
    {#if server}
      {#each server.channels.filter((c) => c.category == null || !(server.categories ?? []).some((k) => k.id === c.category)) as c (c.id)}{@render chanRow(c)}{/each}
      {#each [...(server.categories ?? [])].reverse() as k (k.id)}
        <h3 class="cat">{k.name}</h3>
        {#each server.channels.filter((c) => c.category === k.id) as c (c.id)}{@render chanRow(c)}{/each}
      {/each}
    {:else}
      {#each store.data?.dms ?? [] as c (c.id)}{@render chanRow(c)}{/each}
    {/if}
    {#if server}<button class="chan" onclick={() => (srvSettings = true)}><Icon name="settings" /><span>Server settings</span></button>
    {:else}<button class="chan" onclick={() => (newDm = true)}><Icon name="plus" /><span>New message</span></button>{/if}
    <div class="grow"></div>
    <button class="chan" onclick={() => store.signOut()}><Icon name="logout" /><span>Sign out {store.me}</span></button>
  </nav>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a focusable separator is the ARIA window splitter pattern) -->
  <div class="grip g1" class:closed={!panels.listOpen} role="separator" aria-orientation="vertical" aria-label="Resize channels panel" aria-valuenow={panels.listW} aria-valuemin="140" aria-valuemax="360" tabindex="0" onpointerdown={(e) => startDrag(e, 'list')} onkeydown={(e) => nudge(e, 'list')} ondblclick={() => (panels.listOpen = false)}></div>
  <section class="pane" aria-label="Messages">
    <header class="top">
      <button class="ic tog" aria-label="Channels panel" title="Channels panel" aria-expanded={vw <= 760 ? drawer : panels.listOpen} onclick={() => (vw <= 760 ? (drawer = !drawer) : (panels.listOpen = !panels.listOpen))}><Icon name="menu" /></button>
      <h1>{channel ? title(channel, !server) : ''}</h1>
      <span class="link" data-state={store.link} title={store.link === 'online' ? 'online' : undefined} role="status" aria-live="polite">
        <i class="dot" aria-hidden="true"></i>{#if store.link === 'connecting'}<span>connecting</span>{:else if store.link === 'offline'}<span>offline, sending later</span>{:else if store.link === 'auth'}<span>sign in again</span>{/if}
      </span>
      {#if server}<button class="ic tog" aria-label="Members panel" title="Members panel" aria-expanded={panels.membersOpen} onclick={() => (panels.membersOpen = !panels.membersOpen)}><Icon name="members" /></button>{/if}
    </header>
    <ol class="msgs" bind:this={list} {onscroll} aria-live="polite" aria-relevant="additions" aria-label="Message list">
      {#each msgs as m, i (m.id)}
        <Row {m} id={m.id} flash={flash === m.id} quote={m.reply_to === null ? null : (byId.get(m.reply_to) ?? null)} onquote={() => m.reply_to !== null && jump(m.reply_to)} onreply={() => { replyTo = m.id; editing = null; area?.focus(); }} grouped={false} mine={m.author === store.me} mention={m.author !== store.me && mentions(m.content)} onjoin={joinInvite} members={server?.members ?? []} onmention={(n) => (cardFor = n)} onedit={() => { editing = m.id; replyTo = null; draft = m.content; }} ondelete={() => store.remove(m.id)} />
      {/each}
      {#each mine as p (p.client_id)}
        <Row m={{ author: store.me, content: p.content, created: p.created, edited: null, deleted: false }} grouped={false} mine={false} mention={false} dim />
      {/each}
    </ol>
    <p class="typing" aria-live="polite">{typers.length ? typers.join(', ') + (typers.length > 1 ? ' are typing' : ' is typing') : ''}</p>
    {#if store.error}<p class="err" role="alert">{store.error}</p>{/if}
    {#if cmdNote}<p class="typing" role="status">{cmdNote}</p>{/if}
    {#if cands.length}
      <div class="pop" role="listbox" aria-label="Mention suggestions">
        {#each cands as n, i}<button type="button" role="option" aria-selected={i === pick} onmousedown={(e) => { e.preventDefault(); complete(n); }}>@{n}</button>{/each}
      </div>
    {/if}
    {#if replying}
      <div class="replying"><span>Replying to <b class={'c' + slot(replying.author).color}>{replying.author}</b> <span class="snip">{replying.content}</span></span><button type="button" class="ic" aria-label="Cancel reply" title="Cancel reply" onclick={() => (replyTo = null)}><Icon name="close" /></button></div>
    {/if}
    <form class="composer" onsubmit={submit}>
      <label class="sr" for="msg">Message</label>
      <textarea id="msg" bind:this={area} rows="1" placeholder={editing !== null ? 'Edit message, Esc to cancel' : 'Message'} bind:value={draft} onkeydown={keydown} oninput={() => { saveDraft(); if (store.channelId !== null) store.sendTyping(store.channelId); }}></textarea>
      <button class="send" aria-label="Send" title="Send" disabled={!messageOk(draft)}><Icon name="send" /></button>
    </form>
  </section>
  {#if showMembers}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a focusable separator is the ARIA window splitter pattern) -->
  <div class="grip g2" role="separator" aria-orientation="vertical" aria-label="Resize members panel" aria-valuenow={panels.membersW} aria-valuemin="140" aria-valuemax="360" tabindex="0" onpointerdown={(e) => startDrag(e, 'members')} onkeydown={(e) => nudge(e, 'members')} ondblclick={() => (panels.membersOpen = false)}></div>
    <aside class="members" aria-label="Members">
      <h2>Members <span class="n">{server?.members.length}</span></h2>
      {#each server?.members ?? [] as [name, role]}
        <button class="mem" onclick={() => (cardFor = name)} title={name}><i class="dot" class:on={store.isOnline(name)} role="img" aria-label={store.isOnline(name) ? 'online' : 'offline'}></i><span class={'c' + slot(name).color}>{name}</span>{#if role !== 'Member'}<Icon name="shield" />{/if}</button>
      {/each}
    </aside>
  {/if}
  {#if cardFor && server}<MemberCard server={server.id} name={cardFor} onclose={() => (cardFor = null)} />{/if}
  {#if settings}<Settings onclose={() => (settings = false)} />{/if}
  {#if srvSettings && server}<ServerSettings {server} onclose={() => (srvSettings = false)} />{/if}
  {#if newDm}<NewDm onclose={() => (newDm = false)} />{/if}
  {#if creating}<CreateServer onclose={create} />{/if}
</div>
