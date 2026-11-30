<script lang="ts">
  import Icon from './Icon.svelte';
  import { copyText } from './toast.svelte';
  let { text, label = 'Copy', what = 'Copied' }: { text: string; label?: string; what?: string } = $props();
  let done = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  async function copy() {
    done = await copyText(text, what);
    clearTimeout(timer);
    timer = setTimeout(() => (done = false), 1800);
  }
</script>

<button type="button" class="copy" onclick={copy}>
  <Icon name={done ? 'check' : 'copy'} />
  <span>{done ? 'Copied' : label}</span>
</button>

<style>
  .copy {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--s2);
    min-height: 36px;
    min-width: 92px;
    padding: 0 var(--s3);
    border: 0;
    border-radius: var(--r-md);
    background: var(--ink);
    color: var(--bg);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }
  .copy span {
    min-width: 0;
    white-space: nowrap;
  }
  .copy:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
