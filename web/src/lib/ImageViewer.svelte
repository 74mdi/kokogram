<script lang="ts">
  import Icon from './Icon.svelte';
  import type { Img } from './e2e';

  let { image, onclose }: { image: Img; onclose: () => void } = $props();
  const src = $derived(`data:${image.mime};base64,${image.data}`);
  const filename = $derived(`kokogram-${image.w}x${image.h}.${image.mime.split('/')[1] ?? 'bin'}`);
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />

<div class="viewer" role="dialog" aria-modal="true" aria-label="Image preview" tabindex="-1" onclick={(e) => e.target === e.currentTarget && onclose()} onkeydown={(e) => e.key === 'Escape' && onclose()}>
  <div class="viewer-in">
    <img src={src} alt="Full-size message attachment" />
    <div class="viewer-actions">
      <a class="mini" href={src} download={filename}>Download</a>
      <button class="ic" aria-label="Close image preview" title="Close" onclick={onclose}><Icon name="close" /></button>
    </div>
  </div>
</div>
