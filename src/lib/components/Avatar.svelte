<script lang="ts">
  // Someone's small profile picture, or their initials on a color picked
  // from their name when they haven't set one.
  import { thread } from "$lib/comments.svelte";
  import { pictureUrl } from "$lib/pictures.svelte";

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
  const hue = $derived([...name.toLowerCase()].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

{#if url}
  <img class="avatar" src={url} alt="" style:width="{size}px" style:height="{size}px" />
{:else}
  <span class="avatar initials" aria-hidden="true" style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.4}px"
    style:--h={hue}>{initials}</span>
{/if}

<style>
  .avatar { border-radius: 50%; flex: none; object-fit: cover; display: inline-block; }
  .initials {
    display: inline-grid; place-items: center; font-weight: 700; color: #fff;
    background: hsl(var(--h) 45% 45%);
  }
</style>
