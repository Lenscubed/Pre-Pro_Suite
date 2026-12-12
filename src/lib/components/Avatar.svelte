<script lang="ts">
  // Someone's small profile picture, or their initials on their own color
  // when they haven't set one.
  import { thread } from "$lib/comments.svelte";
  import { pictureUrl } from "$lib/pictures.svelte";
  import { personColor } from "$lib/personColor";

  let { name, size = 28 }: { name: string; size?: number } = $props();

  let url = $state("");
  $effect(() => {
    const blob = thread.avatars[name.trim().toLowerCase()];
    url = "";
    if (blob) pictureUrl(blob).then((u) => thread.avatars[name.trim().toLowerCase()] === blob && (url = u), () => {});
  });

  const initials = $derived(
    name.trim().split(/\s+/).filter(Boolean).slice(0, 2).map((w) => [...w][0]?.toUpperCase() ?? "").join("") || "?",
  );
  const color = $derived(personColor(name));
</script>

{#if url}
  <img class="avatar pic" src={url} alt="" style:width="{size}px" style:height="{size}px" style:--c={color} />
{:else}
  <span class="avatar initials" aria-hidden="true" style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.4}px"
    style:--c={color}>{initials}</span>
{/if}

<style>
  .avatar { border-radius: 50%; flex: none; object-fit: cover; display: inline-block; }
  /* A thin ring in their color, so a picture still says who it is at a glance. */
  .pic { box-shadow: 0 0 0 1.5px var(--c); }
  .initials {
    display: inline-grid; place-items: center; font-weight: 700; color: #fff;
    background: var(--c);
  }
</style>
