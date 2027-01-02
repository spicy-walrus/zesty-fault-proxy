<script module lang="ts">
  /** `News` in src-tauri/src/newer.rs. */
  export interface News {
    version: string;
    ours: string;
    command: string;
  }
</script>

<script lang="ts">
  import Icon from "./Icon.svelte";

  let { news, onnotnow }: { news: News; onnotnow: () => void } = $props();
  let how = $state(false);
  let copied = $state(false);

  async function copy() {
    copied = await navigator.clipboard.writeText(news.command).then(() => true, () => false);
    setTimeout(() => (copied = false), 1400);
  }
</script>

<div class="strip">
  <div class="newer">
    <p role="status">zesty {news.version} is there. You have {news.ours}.</p>
    {#if how}
      <p><strong>Stop your apps first, then zesty.</strong> A restart forgets the hosts you named, and until you name them again, writes there are real.</p>
      <p>Then run this in a terminal, and open this window again:</p>
      <p class="command"><code>{news.command}</code><button class={{ copied }} onclick={() => void copy()}><Icon name={copied ? "check" : "copy"} />{copied ? "Copied" : "Copy"}</button></p>
    {/if}
  </div>
  {#if !how}<button onclick={() => (how = true)}>How to update</button>{/if}
  <button onclick={onnotnow}>Not now</button>
</div>

<style>
  .newer {
    flex: 1;
    min-width: 0;
  }
  p {
    margin: 0;
  }
  p + p {
    margin-top: 6px;
  }
  .command {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .command button {
    flex: none;
  }
  code {
    white-space: normal;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
