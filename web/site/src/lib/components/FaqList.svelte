<script lang="ts">
  import CaretDownIcon from "phosphor-svelte/lib/CaretDownIcon";
  import type { FaqItem } from "../content/faq";

  let { items }: { items: readonly FaqItem[] } = $props();

  function segments(answer: string) {
    return answer
      .split(/(`[^`]+`)/g)
      .filter((part) => part.length > 0)
      .map((part) =>
        part.startsWith("`") && part.endsWith("`") && part.length > 2
          ? { kind: "code" as const, value: part.slice(1, -1) }
          : { kind: "text" as const, value: part },
      );
  }
</script>

<div class="faq-list">
  {#each items as item (item.question)}
    <details class="faq-item">
      <summary>
        <span>{item.question}</span>
        <span class="caret-wrap" aria-hidden="true">
          <CaretDownIcon size={18} />
        </span>
      </summary>
      <p>
        {#each segments(item.answer) as segment, index (index)}
          {#if segment.kind === "code"}
            <code>{segment.value}</code>
          {:else}
            {segment.value}
          {/if}
        {/each}
      </p>
    </details>
  {/each}
</div>

<style>
  .faq-list {
    max-width: 860px;
    border-top: 1px solid var(--border);
  }

  .faq-item {
    border-bottom: 1px solid var(--border);
  }

  summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1.5rem;
    padding: 1.1rem 0;
    color: var(--text);
    font-size: 0.98rem;
    font-weight: 600;
    line-height: 1.5;
    list-style: none;
    cursor: pointer;
    transition: color var(--duration-fast) var(--ease-out);
  }

  summary::-webkit-details-marker {
    display: none;
  }

  summary:hover {
    color: var(--accent);
  }

  .caret-wrap {
    display: inline-flex;
    flex: none;
    color: var(--text-muted);
    transition: transform var(--duration-fast) var(--ease-out);
  }

  .faq-item[open] .caret-wrap {
    transform: rotate(180deg);
  }

  .faq-item p {
    max-width: 72ch;
    padding: 0 2.25rem 1.2rem 0;
    color: var(--text-muted);
    font-size: 0.93rem;
    line-height: 1.85;
  }

  .faq-item code {
    padding: 0.1em 0.35em;
    color: var(--text);
    font-size: 0.86em;
    background: var(--bg-muted);
    border: 1px solid var(--border);
    border-radius: 4px;
  }

  @media (max-width: 560px) {
    summary {
      gap: 1rem;
      padding: 1rem 0;
    }

    .faq-item p {
      padding-right: 0;
      font-size: 0.9rem;
    }
  }
</style>
