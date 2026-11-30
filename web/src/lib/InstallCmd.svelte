<script lang="ts">
  import Icon from "./Icon.svelte";

  const cmd = "curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash";
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function copy() {
    try {
      await navigator.clipboard.writeText(cmd);
    } catch {
      const t = document.createElement("textarea");
      t.value = cmd;
      document.body.appendChild(t);
      t.select();
      document.execCommand("copy");
      t.remove();
    }
    copied = true;
    clearTimeout(timer);
    timer = setTimeout(() => (copied = false), 1800);
  }
</script>

<div class="install">
  <code>{cmd}</code>
  <button type="button" onclick={copy} aria-label="Copy the command">
    <Icon name={copied ? "check" : "copy"} />
    <span aria-live="polite">{copied ? "Copied" : "Copy"}</span>
  </button>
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
  button {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
    flex: none;
    min-height: 36px;
    min-width: 92px;
    justify-content: center;
    padding: 0 var(--s3);
    border: 0;
    border-radius: var(--r-md);
    background: var(--ink);
    color: var(--bg);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
  }
  button:hover {
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ink) 18%, transparent);
  }
</style>
