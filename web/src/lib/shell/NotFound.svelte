<script lang="ts">
let { title, href, label }: { title: string; href: string; label: string } = $props();
</script>

<section class="missing">
  <h1 class="title">{title}</h1>
  <a {href}>{label}</a>
</section>

<style>
  .missing {
    display: grid;
    flex: 1;
    place-content: center;
    gap: var(--space-4);
    text-align: center;
  }

  .title {
    color: var(--fg-bright);
  }

  .missing a {
    color: var(--purple);
  }
</style>
