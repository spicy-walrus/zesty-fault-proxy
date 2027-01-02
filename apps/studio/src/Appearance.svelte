<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { BAR } from "./here.ts";
  import Icon from "./Icon.svelte";
  import { DARK, EDITIONS, LIGHT, called, follow, macDark, pick, wear, worn, type Look } from "./look.ts";
  import type { Setting } from "./Now.svelte";
  import Outcome from "./Outcome.svelte";

  /** `plain`: the switch for the menu bar's icon, as the Rust half has it. */
  let { plain, onplain }: { plain: Setting | undefined; onplain: (on: boolean) => void } = $props();

  // The way back, for as long as the sheet is open.
  const before = worn();
  let now = $state.raw(before);
  let unkept = $state(false);

  /** Worn and kept at once, as any setting of a Mac. */
  async function choose(next: Look) {
    now = next;
    wear(next);
    unkept = !(await invoke<boolean>("look_keep", { look: next }).catch(() => false));
  }
</script>

{#snippet moods(title: string, names: Record<string, string>, place: 0 | 1)}
  <fieldset>
    <legend>{title}</legend>
    {#each Object.entries(names) as [mood, name] (mood)}
      <label data-mood={mood}>
        <input type="radio" name={now.pair ? `mood-${place}` : "mood"} checked={(now.pair ? now.pair[place] : now.mood) === mood} onchange={() => void choose(pick(now, mood))} />
        <span class="name">{name}<span class="tick"><Icon name="check" /></span></span>
        <span class="shapes" aria-hidden="true"><Outcome name="served" bare /><Outcome name="throttled" bare /><Outcome name="blocked" bare /></span>
      </label>
    {/each}
  </fieldset>
{/snippet}

<label class="switch"><strong>Same as the Mac</strong><input {@attach box => box.focus()} type="checkbox" role="switch" checked={!!now.pair} onchange={e => void choose(follow(now, e.currentTarget.checked, macDark()))} /></label>
{#if now.pair}<p class="quiet">One light mood and one dark one: the Mac says which is seen.</p>{/if}
{@render moods("Dark moods", DARK, 1)}
{@render moods("Light moods", LIGHT, 0)}
<fieldset class="two">
  <legend>Edition</legend>
  {#each Object.entries(EDITIONS) as [edition, name] (edition)}
    <label data-edition={edition}>
      <input type="radio" name="edition" checked={now.edition === edition} onchange={() => void choose({ ...now, edition })} />
      <span class="name">{name}<span class="tick"><Icon name="check" /></span></span>
    </label>
  {/each}
</fieldset>
<p class="quiet">It colours the mark, the stripe at the top, the buttons under the pointer and the icon in {BAR}. What happened to a request keeps its colour in all of them.</p>
{#if plain}
  <label class="switch"><strong>{plain.name}</strong><input type="checkbox" role="switch" checked={plain.on === true} disabled={plain.on === null} onchange={e => { const box = e.currentTarget, on = box.checked; box.checked = plain.on === true; onplain(on); }} /></label>
{/if}
{#if unkept}<p role="alert">This couldn’t be kept: the next start of the app has the old one again.</p>{/if}
{#if JSON.stringify(now) !== JSON.stringify(before)}<p><button onclick={() => void choose(before)}><Icon name="back" />Back to {called(before)}</button></p>{/if}

<style>
  fieldset {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin: 14px 0 0;
    border: 0;
    padding: 0;
  }
  .two {
    grid-template-columns: 1fr 1fr;
  }
  legend {
    margin-bottom: 6px;
    padding: 0;
    color: var(--muted);
  }
  /* Each is painted as what it stands for. */
  fieldset label {
    position: relative;
    display: grid;
    gap: 6px;
    border: 1px solid var(--muted);
    border-top: 4px solid var(--brand);
    border-radius: 9px;
    padding: 8px 10px;
    background: var(--win);
    color: var(--text);
    font-weight: 600;
    font-size: 13px;
    cursor: pointer;
  }
  fieldset label:has(:checked) {
    box-shadow: 0 0 0 2px var(--text);
  }
  fieldset label:has(:focus-visible) {
    outline: 3px solid var(--edge);
    outline-offset: 3px;
  }
  fieldset input {
    position: absolute;
    opacity: 0;
  }
  .name {
    display: flex;
    justify-content: space-between;
  }
  .tick {
    visibility: hidden;
  }
  :checked ~ .name .tick {
    visibility: visible;
  }
  .shapes {
    display: flex;
    gap: 8px;
  }
  .quiet {
    margin: 10px 0 14px;
    color: var(--muted);
    font-size: 13px;
  }
  .switch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
    border-top: 1px solid var(--line);
    padding-top: 12px;
  }
</style>
