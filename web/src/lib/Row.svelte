<script lang="ts">
  import { parse, render, isRtl } from './markdown';
  import Icon from './Icon.svelte';
  import { slot } from './identity';
  import type { Msg } from './idb';
  import type { Img } from './e2e';
  import { IMAGE_TEXT } from './rules';
  import { pendingWords, pendingState } from './pending';
  let { m, id, flash = false, read = false, quote = null, onquote, onreply, mine, dim = false, onedit, ondelete, mention, onimage, pendingDelete = false, waiting = false, prep = undefined, reason = undefined, failed = false, ondiscard = undefined, onretry = undefined }: { m: Pick<Msg, 'author' | 'content' | 'created' | 'edited' | 'deleted' | 'image'>; pendingDelete?: boolean; waiting?: boolean; prep?: string; reason?: string; failed?: boolean; ondiscard?: () => void; onretry?: () => void; id?: number; flash?: boolean; quote?: { author: string; content: string } | null; onquote?: () => void; onreply?: () => void; mine: boolean; dim?: boolean; onedit?: () => void; ondelete?: () => void; mention?: string; onimage?: (image: Img) => void; read?: boolean } = $props();
  // The row's own state, decided by the one rule the three clients share.
  const held = $derived(pendingState(failed, reason, waiting, prep));
  const heldWords = $derived(pendingWords(held, reason));
  const time = (t: number) => new Date(t * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
  /** Builds DOM nodes, never markup. See markdown.ts. */
  function body(node: HTMLElement, params: { text: string; mention?: string }) {
    const draw = ({ text, mention: currentMention }: typeof params) => node.replaceChildren(render(document, parse(text), currentMention));
    draw(params);
    const reveal = (e: Event) => {
      const el = (e.target as HTMLElement).closest('.spoiler');
      if (el && (e.type === 'click' || (e as KeyboardEvent).key === 'Enter' || (e as KeyboardEvent).key === ' ')) el.classList.add('shown');
    };
    node.addEventListener('click', reveal);
    node.addEventListener('keydown', reveal);
    return { update: draw };
  }
</script>

<li class="msg" id={id === undefined ? undefined : 'm' + id} class:flash class:dim>
  <span class="time">{time(m.created)}</span>
  <span class={'who c' + slot(m.author).color} title={m.author}>{m.author}</span>
  <div class="text">
    {#if m.deleted}<em class="gone">message deleted</em>{#if pendingDelete}<small class="ed" title="your other devices still show this message until the delete reaches them">still going out</small>{/if}{:else}{#if quote}<button type="button" class="quote" onclick={onquote} aria-label="Go to the message {quote.author} wrote"><b class={'c' + slot(quote.author).color}>{quote.author}</b> <span>{quote.content}</span></button>{/if}{#if m.image}<button class="pic-open" type="button" aria-label="Open full-size image" onclick={() => onimage?.(m.image!)}><img class="pic" src="data:{m.image.mime};base64,{m.image.data}" alt="Sent by {m.author}" loading="lazy" /></button>{/if}{#if !(m.image && m.content === IMAGE_TEXT)}<div use:body={{ text: m.content, mention }} dir={isRtl(m.content) ? 'rtl' : 'ltr'}></div>{/if}{#if held !== 'sending'}<span class="held">{#if held === 'refused' && onretry}<button type="button" class="linkish danger" onclick={onretry} aria-label="Try sending the message again">{heldWords}</button>{:else}<small class="ed">{heldWords}</small>{/if}{#if (held === 'waiting' || held === 'unprepared' || held === 'refused') && ondiscard}<button type="button" class="linkish" onclick={ondiscard} aria-label="Discard the message">discard</button>{/if}</span>{:else}<small class="ed">{heldWords}</small>{/if}{#if m.edited}<span class="ed">edited</span>{/if}{#if read}<span class="ed">read</span>{/if}{/if}
  </div>
  {#if !m.deleted && (onreply || (mine && onedit))}
    <span class="acts">
      {#if onreply}<button class="ic" aria-label="Reply" title="Reply" onclick={onreply}><Icon name="reply" /></button>{/if}
      {#if mine && onedit}<button class="ic" aria-label="Edit message" title="Edit" onclick={onedit}><Icon name="edit" /></button><button class="ic" aria-label="Delete message" title="Delete" onclick={ondelete}><Icon name="trash" /></button>{/if}
    </span>
  {/if}
</li>
