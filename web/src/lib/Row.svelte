<script lang="ts">
  import { parse, render, isRtl } from './markdown';
  import Icon from "./Icon.svelte";
  import { slot } from './identity';
  import type { Message, Role } from './protocol';
  let { m, id, flash = false, quote = null, onquote, onreply, grouped, mine, mention, dim = false, onedit, ondelete, members = [], onmention, onjoin }: { m: Pick<Message, 'author' | 'content' | 'created' | 'edited' | 'deleted'>; id?: number; flash?: boolean; quote?: { author: string; content: string } | null; onquote?: () => void; onreply?: () => void; grouped: boolean; mine: boolean; mention: boolean; dim?: boolean; onedit?: () => void; ondelete?: () => void; members?: [string, Role][]; onmention?: (name: string) => void; onjoin?: (code: string) => void } = $props();
  const inviteCode = $derived(/ with invite code ([0-9a-f]{12})\b/.exec(m.content)?.[1]);
  const time = (t: number) => new Date(t).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
  /** Builds DOM nodes, never markup. See markdown.ts. */
  const AT = /(^|\s)@([A-Za-z0-9_.-]+)/g;
  /** Wraps @name of a known member (and @everyone from an admin) in an accent span. Text nodes only, never markup. */
  function decorate(root: HTMLElement) {
    const known = new Map(members.map(([n]) => [n.toLowerCase(), n]));
    const adminAuthor = members.some(([n, r]) => n === m.author && r !== 'Member');
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    const nodes: Text[] = [];
    for (let n = walker.nextNode(); n; n = walker.nextNode()) if (!(n.parentElement?.closest('code,pre,a'))) nodes.push(n as Text);
    for (const t of nodes) {
      const src = t.data;
      const frag = document.createDocumentFragment();
      let last = 0;
      for (const hit of src.matchAll(AT)) {
        const tag = hit[2].toLowerCase();
        const who = known.get(tag);
        const every = tag === 'everyone' && adminAuthor;
        if (!who && !every) continue;
        const at = (hit.index ?? 0) + hit[1].length;
        frag.append(src.slice(last, at));
        const el = document.createElement(who ? 'button' : 'span');
        el.className = 'mention';
        el.textContent = '@' + hit[2];
        if (who) {
          el.setAttribute('type', 'button');
          el.addEventListener('click', () => onmention?.(who));
        }
        frag.append(el);
        last = at + 1 + hit[2].length;
      }
      if (last === 0) continue;
      frag.append(src.slice(last));
      t.replaceWith(frag);
    }
  }
  function body(node: HTMLElement, text: string) {
    const draw = (t: string) => {
      node.replaceChildren(render(document, parse(t)));
      decorate(node);
    };
    draw(text);
    const reveal = (e: Event) => {
      const el = (e.target as HTMLElement).closest('.spoiler');
      if (el && (e.type === 'click' || (e as KeyboardEvent).key === 'Enter' || (e as KeyboardEvent).key === ' ')) el.classList.add('shown');
    };
    node.addEventListener('click', reveal);
    node.addEventListener('keydown', reveal);
    return { update: draw };
  }
</script>

<li class="msg" id={id === undefined ? undefined : 'm' + id} class:grouped class:flash class:dim class:mention>
  <span class="time">{grouped ? '' : time(m.created)}</span>
  <span class={"who " + (grouped ? '' : 'c' + slot(m.author).color)} title={m.author}>{grouped ? '' : m.author}</span>
  <div class="text">
    {#if m.deleted}<em class="gone">message deleted</em>{:else}{#if quote}<button type="button" class="quote" onclick={onquote} aria-label="Go to the message {quote.author} wrote"><b class={'c' + slot(quote.author).color}>{quote.author}</b> <span>{quote.content}</span></button>{/if}<div use:body={m.content} dir={isRtl(m.content) ? 'rtl' : 'ltr'}></div>{#if m.edited}<span class="ed">edited</span>{/if}{#if inviteCode && onjoin && !mine}<button class="btn join" type="button" onclick={() => onjoin?.(inviteCode)}>Join server</button>{/if}{/if}
  </div>
  {#if !m.deleted && (onreply || (mine && onedit))}
    <span class="acts">
      {#if onreply}<button class="ic" aria-label="Reply" title="Reply" onclick={onreply}><Icon name="reply" /></button>{/if}
      {#if mine && onedit}<button class="ic" aria-label="Edit message" title="Edit" onclick={onedit}><Icon name="edit" /></button><button class="ic" aria-label="Delete message" title="Delete" onclick={ondelete}><Icon name="trash" /></button>{/if}
    </span>
  {/if}
</li>
