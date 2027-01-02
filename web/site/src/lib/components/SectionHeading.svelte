<script lang="ts">
  interface Props {
    id: string;
    title: string;
    description?: string;
    eyebrow?: string;
  }

  let { id, title, description, eyebrow }: Props = $props();
</script>

<div class="heading">
  {#if eyebrow}
    <p class="eyebrow">{eyebrow}</p>
  {/if}
  <h2 {id}>{title}</h2>
  {#if description}
    <p class="description">{description}</p>
  {/if}
</div>

<style>
  .heading {
    max-width: 840px;
    margin-bottom: clamp(2rem, 4vw, 2.75rem);
  }

  .eyebrow {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    margin-bottom: 0.7rem;
    color: var(--accent);
    font-family: var(--font-mono);
    font-size: 0.78rem;
    letter-spacing: 0.08em;
  }

  .eyebrow::before {
    content: "";
    width: 1.4rem;
    height: 1px;
    background: currentColor;
  }

  h2 {
    color: var(--text);
    font-size: clamp(1.75rem, 3vw, 2.25rem);
    font-weight: 700;
    line-height: 1.25;
    letter-spacing: -0.025em;
    text-wrap: balance;
  }

  .description {
    margin-top: 0.85rem;
    color: var(--text-muted);
    font-size: 0.98rem;
    line-height: 1.8;
    text-wrap: balance;
  }
</style>
