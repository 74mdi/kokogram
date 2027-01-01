<script lang="ts">
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import Avatar from './Avatar.svelte';
  import Row from './Row.svelte';
  import { store, KEEP } from './store.svelte';
  import { messageOk } from './rules';
  import { prepareImage } from './image';
  import type { Img } from './e2e';
  import Settings from './Settings.svelte';
  import SafetyNumber from './SafetyNumber.svelte';
  import Search from './Search.svelte';
  import NewChat from './NewChat.svelte';
  import GroupInfo from './GroupInfo.svelte';
  import ImageViewer from './ImageViewer.svelte';
  import ProfileInfo from './ProfileInfo.svelte';
  import { setBadge } from './badge';
  import { slot } from './identity';
  import { linkText } from './link';
  import { presenceDot } from './presence';
  import { toast } from './toast.svelte';
  import type { ChatInfo } from './protocol';

  // What the dot's line says. Never "sending later" with nothing in the outbox: see link.ts.
  let linkWords = $derived(linkText(store.link, store.queued));

  let draft = $state('');
  let picked = $state<Img | null>(null);
  /// A chat action that failed says so and stays said: the menu closing with nothing changed is the person believing it
  /// worked. The notice has no timer, unlike the copy confirmations.
  async function chatAction(f: () => Promise<void>, what: string) {
    try {
      await f();
    } catch (e) {
      toast.problem(what + ': ' + (e instanceof Error ? e.message : 'the server could not be reached'));
    }
  }

  async function pick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    try {
      picked = await prepareImage(f);
      store.error = '';
    } catch (err) {
      store.error = err instanceof Error ? err.message : 'Could not use that picture.';
    }
  }
  let editing = $state<number | null>(null);
  let replyTo = $state<number | null>(null);
  let drawer = $state(false);
  let settings = $state(false);
  // Signing out wipes this browser: the keys, and every message it holds. That is a real loss with no undo, so the
  // button asks first and says what it costs.
  let leaving = $state(false);
  let newChat = $state(false);
  let verify = $state(false);
  let searching = $state(false);
  let members = $state(false);
  let actions = $state(false);
  let image = $state<Img | null>(null);
  let profile = $state(false);
  let area: HTMLTextAreaElement | undefined = $state();
  let list: HTMLElement | undefined = $state();
  let stick = true;
  let now = $state(Date.now());

  const chat = $derived(store.chats.find((c) => c.id === store.chatId));
  const msgs = $derived(store.chatId === null ? [] : (store.messages[store.chatId] ?? []));
  const who = $derived(Math.min(20, Math.max(7, ...msgs.map((m) => m.author.length), store.me.length)) + 5);
  const typers = $derived(Object.entries(store.typing[store.chatId ?? -1] ?? {}).filter(([n, t]) => t > now && n !== store.me).map(([n]) => n));
  const byId = $derived(new Map(msgs.map((x) => [x.id, x])));
  // The last message of yours the other person has read gets the marker.
  const readId = $derived(store.chatId === null ? null : (store.peerRead[store.chatId] ?? null));
  const lastReadMine = $derived(readId === null ? null : (msgs.filter((m) => m.author === store.me && m.id <= readId).at(-1)?.id ?? null));
  const replying = $derived(replyTo === null ? null : (byId.get(replyTo) ?? null));
  let flash = $state<number | null>(null);
  // Who you can call out: the word after the last @, in a group, matched against the members.
  const mentionHits = $derived.by(() => {
    if (chat?.kind !== 'group' || editing !== null) return [] as string[];
    const at = draft.lastIndexOf('@');
    if (at < 0) return [] as string[];
    const token = draft.slice(at + 1);
    if (/\s/.test(token)) return [] as string[];
    return (chat.members ?? [])
      .filter((m) => m !== store.me && m.toLowerCase().startsWith(token.toLowerCase()))
      .sort()
      .slice(0, 6);
  });
  function pickMention(name: string) {
    const at = draft.lastIndexOf('@');
    draft = (at < 0 ? draft : draft.slice(0, at)) + '@' + name + ' ';
    // The field keeps the keyboard: nothing here rebuilds it, and focus is asked for anyway.
    area?.focus();
  }

  let showArchived = $state(false);
  /** What a chat is called here: the person's display name when they set one, and their username otherwise. */
  const title = (c: ChatInfo) => (c.kind === 'self' ? 'Note to self' : (store.names[c.peer] ?? c.peer));

  $effect(() => setBadge(store.unreadTotal()));
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  // Drafts survive a reload and follow the chat: load on switch, save shortly after typing stops.
  let draftFor: number | null = null;
  $effect(() => {
    const id = store.chatId;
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
    const id = store.chatId;
    if (id === null || editing !== null) return;
    const text = draft;
    saveTimer = setTimeout(() => store.setDraft(id, text), 400);
  }

  $effect(() => {
    void msgs.length;
    void store.pending.length;
    if (stick) tick().then(() => list && (list.scrollTop = list.scrollHeight));
  });

  function onscroll() {
    if (!list) return;
    stick = list.scrollHeight - list.scrollTop - list.clientHeight < 40;
    if (list.scrollTop < 80 && store.chatId !== null && store.hasMore[store.chatId] && msgs.length < KEEP) {
      const h = list.scrollHeight;
      store.loadOlder(store.chatId).then(() => tick().then(() => list && (list.scrollTop += list.scrollHeight - h)));
    }
  }

  /** Scrolls the original into view, easing unless the user asked for less motion. */
  function jump(id: number) {
    const el = list?.querySelector<HTMLElement>('#m' + id);
    if (!el) return;
    stick = false;
    el.scrollIntoView({ behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'center' });
    flash = id;
    setTimeout(() => flash === id && (flash = null), 1400);
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (store.chatId === null || (draft.trim() !== '' ? !messageOk(draft) : !picked || editing !== null)) return;
    const text = draft;
    if (editing !== null) void store.edit(editing, draft.trim());
    else if (!(await store.send(store.chatId, text.trim(), replyTo, picked ?? undefined))) {
      // The message is not in the outbox, so it is nowhere: put the words back rather than clearing a composer over a
      // message that was never sent. The line above it says why.
      draft = text;
      stick = true;
      return;
    }
    draft = '';
    picked = null;
    editing = null;
    replyTo = null;
    stick = true;
    clearTimeout(saveTimer);
    void store.setDraft(store.chatId, '');
  }
  function keydown(e: KeyboardEvent) {
    if (mentionHits.length > 0 && (e.key === 'Tab' || (e.key === 'Enter' && !e.shiftKey))) {
      e.preventDefault();
      pickMention(mentionHits[0]);
      return;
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

  function shortcuts(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    const editingText = target?.matches('input, textarea, select, [contenteditable="true"]');
    if (e.key === 'Escape') {
      if (editingText && target === area) return;
      if (settings || newChat || members || verify || drawer || actions) {
        e.preventDefault();
        settings = false;
        newChat = false;
        members = false;
        verify = false;
        drawer = false;
        actions = false;
      }
      return;
    }
    if (editingText || !(e.metaKey || e.ctrlKey)) return;
    if (e.key.toLowerCase() === 'n') {
      e.preventDefault();
      newChat = true;
    } else if (e.key === ',') {
      e.preventDefault();
      settings = true;
    }
  }

  function closeActions(e: MouseEvent) {
    if (actions && !(e.target as Element | null)?.closest('.chat-actions')) actions = false;
  }
</script>

<svelte:window onkeydown={shortcuts} onclick={closeActions} />

<div class="shell" style:--who="{who}ch">
  <nav class="chans" class:open={drawer} aria-label="Chats">
    <h2>Chats</h2>
    {#if store.deviceNotice}
      <div class="announce" role="status">
        <p>{store.deviceNotice}</p>
        <button class="mini" onclick={() => store.dismissDeviceNotice()}>Got it</button>
      </div>
    {/if}
    {#if store.queueNotice}
      <div class="announce" role="status">
        <p>{store.queueNotice}</p>
        <button class="mini" onclick={() => store.dismissQueueNotice()}>Got it</button>
      </div>
    {/if}
    {#if store.notice}
      <div class="announce" role="status">
        <p>{store.notice}</p>
        {#if store.noticeChat !== null}<button class="mini" onclick={() => void store.select(store.noticeChat!)}>Open</button>{/if}
      </div>
    {/if}
    {#each store.chats as c (c.id)}
      {@const n = store.unread[c.id] ?? 0}
      <button class="chan" aria-current={c.id === store.chatId} onclick={() => { drawer = false; void store.select(c.id); }}>
        {#if c.kind === 'dm'}<Avatar user={c.peer} size={18} />{@const pd = presenceDot(store.link, true, store.isOnline(c.peer))}{#if pd}<i class="dot" class:on={pd === 'here'} class:warn={pd === 'you-offline'} role="img" aria-label={pd === 'here' ? 'online' : store.link === 'reconnecting' ? 'reconnecting' : 'you are offline'}></i>{/if}{/if}<span><b class="t">{title(c)}</b>{#if store.preview[c.id]}<small dir="auto">{store.preview[c.id]}</small>{/if}</span>{#if c.pinned}<em class="flag" title="Pinned">pin</em>{/if}{#if c.muted}<em class="flag" title="Muted">muted</em>{/if}{#if store.previewPic[c.id]}<img class="thumb" src={store.previewPic[c.id]} alt="" />{/if}{#if n > 0}<b class="badge" class:quiet={c.muted} aria-label="{n} unread">{n}</b>{/if}
      </button>
    {/each}
    {#if store.archived.length}
      <button class="chan" aria-expanded={showArchived} onclick={() => (showArchived = !showArchived)}><span>Archived ({store.archived.length})</span></button>
      {#if showArchived}
        {#each store.archived as c (c.id)}
          {@const na = store.unread[c.id] ?? 0}
          <div class="chan arch"><span>{title(c)}</span>{#if na > 0}<b class="badge" class:quiet={c.muted} aria-label="{na} unread">{na}</b>{/if}<button class="mini" onclick={() => void chatAction(() => store.setChat(c.id, { archived: false }), 'that chat was not restored')}>Restore</button></div>
        {/each}
      {/if}
    {/if}
    <button class="chan" onclick={() => (newChat = true)}><Icon name="plus" /><span>New chat</span></button>
    <div class="grow"></div>
    <button class="chan" onclick={() => (settings = true)}><Icon name="settings" /><span>Settings</span></button>
    {#if leaving}
      <div class="announce" role="alertdialog" aria-label="Sign out">
        <p>Sign out of {store.me}? This browser forgets its keys and every message it holds. They are not on the server, so they cannot be fetched back.</p>
        <button class="mini" onclick={() => void store.signOut()}>Sign out and forget</button>
        <button class="mini" onclick={() => (leaving = false)}>Cancel</button>
      </div>
    {:else}
      <button class="chan" onclick={() => (leaving = true)}><Icon name="logout" /><span>Sign out {store.me}</span></button>
    {/if}
  </nav>
  <section class="pane" aria-label="Messages">
    <header class="top">
      <button class="ic tog menu-btn" aria-label="Chats" aria-expanded={drawer} onclick={() => (drawer = !drawer)}><Icon name="menu" /></button>
      {#if chat}<button class="top-person" onclick={() => chat.kind === 'dm' && (profile = true)} aria-label={chat.kind === 'dm' ? 'Open profile' : undefined}><Avatar user={title(chat)} size={28} /><h1>{title(chat)}</h1>{#if chat.kind === 'dm' && store.names[chat.peer]}<small class="uname">{chat.peer}</small>{/if}</button>{/if}
      <span class="link" data-state={store.link} title={store.link === 'online' ? 'online' : undefined} role="status" aria-live="polite">
        <i class="dot" aria-hidden="true"></i>{#if linkWords}<span>{linkWords}</span>{/if}
      </span>
      {#if chat}
        <div class="chat-actions">
          <button class="ic tog" aria-label="More chat actions" aria-haspopup="menu" aria-expanded={actions} onclick={() => (actions = !actions)}><Icon name="more" /></button>
          {#if actions}
            <div class="top-menu" role="menu" aria-label="Chat actions">
              <button role="menuitem" onclick={() => { actions = false; void chatAction(() => store.setChat(chat.id, { pinned: !chat.pinned }), chat.pinned ? 'that chat was not unpinned' : 'that chat was not pinned'); }}><Icon name="pin" /><span>{chat.pinned ? 'Unpin chat' : 'Pin chat'}</span></button>
              <button role="menuitem" onclick={() => { actions = false; void chatAction(() => store.setChat(chat.id, { muted: !chat.muted }), chat.muted ? 'that chat was not unmuted' : 'that chat was not muted'); }}><Icon name="bell-off" /><span>{chat.muted ? 'Unmute chat' : 'Mute chat'}</span></button>
              {#if chat.kind === 'group'}<button role="menuitem" onclick={() => { actions = false; members = true; }}><Icon name="members" /><span>View members</span></button>{/if}
              <button role="menuitem" onclick={() => { actions = false; void chatAction(() => store.setChat(chat.id, { archived: true }), 'that chat was not archived'); }}><Icon name="back" /><span>Archive chat</span></button>
            </div>
          {/if}
        </div>
      {/if}
      <button class="ic tog" aria-label="Search messages" title="Search messages" onclick={() => (searching = true)}><Icon name="search" /></button>
      {#if chat?.kind === 'dm'}<button class="ic tog" aria-label="Safety number" title="Safety number" onclick={() => (verify = true)}><Icon name="shield" /></button>{/if}
    </header>
    {#if searching}<Search onclose={() => (searching = false)} />{/if}
    <ol class="msgs" bind:this={list} {onscroll} aria-live="polite" aria-relevant="additions" aria-label="Message list">
      {#each msgs as m (m.id)}
        {@const q = m.reply_to === null ? null : (byId.get(m.reply_to) ?? null)}
        <Row {m} id={m.id} flash={flash === m.id} pendingDelete={store.pendingDeletes.includes(m.client_id)} quote={q} mention={chat?.kind === 'group' ? store.me : undefined} onimage={(v) => (image = v)} onquote={() => m.reply_to !== null && jump(m.reply_to)} onreply={() => { replyTo = m.id; editing = null; area?.focus(); }} mine={m.author === store.me} read={m.id === lastReadMine} onedit={() => { editing = m.id; replyTo = null; draft = m.content; }} ondelete={() => store.remove(m.id)} />
      {/each}
      {#each store.pending as p (p.client_id)}
        <Row m={{ author: store.me, content: p.content, image: p.image, created: Math.floor(p.created / 1e6), edited: null, deleted: false }} mention={chat?.kind === 'group' ? store.me : undefined} mine={false} dim waiting={store.link !== 'online'} prep={p.prep} reason={p.waiting} failed={p.failed} ondiscard={() => store.discardPending(p.client_id)} onretry={() => store.retryPending(p.client_id)} />
      {/each}
    </ol>
    <p class="typing" aria-live="polite">{typers.length ? typers.join(', ') + (typers.length > 1 ? ' are typing' : ' is typing') : ''}</p>
    {#if store.pendingDelete}
      <p class="held" role="status">Deleting that message. <button type="button" class="linkish" onclick={() => store.undoDelete()}>undo</button></p>
    {/if}
    {#if chat?.kind === 'dm' && store.isBlocked(title(chat))}
      <p class="err" role="status">You blocked {title(chat)}. Their messages are refused. <button type="button" class="linkish" onclick={() => store.setBlocked(title(chat), false)}>unblock</button></p>
    {/if}
    {#if store.error}<p class="err" role="alert">{store.error}</p>{/if}
    {#if replying}
      <div class="replying"><span>Replying to <b class={'c' + slot(replying.author).color}>{replying.author}</b> <span class="snip">{replying.content}</span></span><button type="button" class="ic" aria-label="Cancel reply" title="Cancel reply" onclick={() => (replyTo = null)}><Icon name="close" /></button></div>
    {/if}
    {#if picked}
      <div class="replying"><img class="thumb" src="data:{picked.mime};base64,{picked.data}" alt="Selected for sending" /><button type="button" class="ic" aria-label="Remove picture" title="Remove picture" onclick={() => (picked = null)}><Icon name="close" /></button></div>
    {/if}
    {#if mentionHits.length > 0}
      <div class="mentions" role="listbox" aria-label="People you can mention">
        {#each mentionHits as name (name)}
          <button type="button" role="option" aria-selected="false" onclick={() => pickMention(name)}>@{name}</button>
        {/each}
      </div>
    {/if}
    <form class="composer" onsubmit={submit}>
      <label class="sr" for="msg">Message</label>
      <textarea id="msg" bind:this={area} rows="1" placeholder={editing !== null ? 'Edit message, Esc to cancel' : 'Message'} bind:value={draft} onkeydown={keydown} disabled={chat?.kind === 'dm' && store.isBlocked(title(chat))} oninput={() => { saveDraft(); if (store.chatId !== null) store.sendTyping(store.chatId); }}></textarea>
      <label class="attach" class:unavailable={editing !== null} title="Attach a picture" aria-label="Attach a picture"><Icon name="image" /><input type="file" accept="image/*" class="sr" onchange={pick} disabled={editing !== null} /></label>
      <button class="send" aria-label="Send" title="Send" disabled={!(messageOk(draft) || (picked && draft.trim() === '' && editing === null))}><Icon name="send" /></button>
    </form>
  </section>
  {#if settings}<Settings onclose={() => (settings = false)} />{/if}
  {#if newChat}<NewChat onclose={() => (newChat = false)} />{/if}
  {#if members && chat?.kind === 'group'}<GroupInfo {chat} onclose={() => (members = false)} />{/if}
  {#if verify && chat}<SafetyNumber user={chat.peer} onclose={() => (verify = false)} />{/if}
  {#if image}<ImageViewer {image} onclose={() => (image = null)} />{/if}
  {#if profile && chat?.kind === 'dm'}<ProfileInfo user={chat.peer} onclose={() => (profile = false)} />{/if}
  {#if store.keyChanged}<SafetyNumber user={store.keyChanged} changed onclose={() => (store.keyChanged = null)} />{/if}
</div>
