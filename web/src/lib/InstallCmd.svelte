<script lang="ts">
  import CopyButton from "./CopyButton.svelte";
  const cmd = "curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash";
</script>

<div class="install">
  <code>{cmd}</code>
  <CopyButton text={cmd} what="Command copied" />
</div>

<style>
  .install {
    display: flex;
    align-items: center;
    gap: var(--s2);
    max-width: 100%;
    width: fit-content;
    margin: var(--s4) 0 0;
    padding: var(--s2) var(--s2) var(--s2) var(--s4);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--r-md);
  }
  code {
    background: none;
    padding: 0;
    overflow-x: auto;
    white-space: nowrap;
    scrollbar-width: none;
  }
  code::-webkit-scrollbar {
    display: none;
  }
  @media (max-width: 600px) {
    code {
      white-space: normal;
      overflow-wrap: anywhere;
    }
  }
</style>
