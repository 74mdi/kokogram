<script lang="ts">
  import Icon from './Icon.svelte';
  import { toast } from './toast.svelte';
</script>

<div class="toasts" role="status" aria-live="polite">
  {#if toast.message}
    {#key toast.serial}
      <div class="toast">
        <span>{toast.message}</span>
        <button type="button" class="x" aria-label="Close" onclick={() => toast.close()}><Icon name="close" /></button>
      </div>
    {/key}
  {/if}
</div>

<style>
  .toasts {
    position: fixed;
    top: var(--s3);
    left: var(--s3);
    z-index: var(--layer-toast);
    max-width: calc(100vw - 2 * var(--s3));
  }
  .toast {
    display: flex;
    align-items: center;
    gap: var(--s3);
    padding: var(--s1) var(--s1) var(--s1) var(--s4);
    background: var(--ink);
    color: var(--bg);
    border-radius: var(--r-md);
    font-size: var(--t-sm);
    animation: in 140ms ease-out;
  }
  .x {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border: 0;
    background: transparent;
    color: inherit;
    border-radius: var(--r-md);
    cursor: pointer;
    opacity: 0.7;
  }
  .x:hover,
  .x:focus-visible {
    opacity: 1;
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .toast {
      animation: none;
    }
  }
</style>
