<script lang="ts">
  import { store } from './store.svelte';
  import { slot } from './identity';
  let { user, size = 20 }: { user: string; size?: number } = $props();
  const img = $derived(store.avatars[user]);
</script>

{#if img}
  <img class="avatar" src="data:{img.mime};base64,{img.data}" width={size} height={size} alt="" />
{:else}
  <i class={'avatar c' + slot(user).color} style:width="{size}px" style:height="{size}px" style:font-size="{Math.round(size * 0.55)}px" aria-hidden="true">{user.slice(0, 1).toUpperCase()}</i>
{/if}
