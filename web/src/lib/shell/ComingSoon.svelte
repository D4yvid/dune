<script lang="ts">
let { title, line = 'Coming soon.' }: { title: string; line?: string } = $props();
</script>

<section class="soon">
  <h1 class="title">{title}</h1>
  <p class="line">{line}</p>
</section>

<style>
  .soon {
    min-height: 0;
    display: grid;
    flex: 1;
    place-content: center;
    gap: var(--space-2);
    padding: var(--space-7);
    text-align: center;
  }

  .title {
    color: var(--fg-bright);
  }

  .line {
    color: var(--grey);
  }
</style>
