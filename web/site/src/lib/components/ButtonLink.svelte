<script lang="ts">
  import type { Snippet } from "svelte";
  import ArrowRightIcon from "phosphor-svelte/lib/ArrowRightIcon";
  import ArrowUpRightIcon from "phosphor-svelte/lib/ArrowUpRightIcon";

  interface Props {
    href: string;
    variant?: "primary" | "secondary";
    external?: boolean;
    icon?: "arrow" | "external" | "none";
    children: Snippet;
  }

  let {
    href,
    variant = "primary",
    external = false,
    icon,
    children,
  }: Props = $props();

  const resolvedIcon = $derived(
    icon ?? (external ? "external" : variant === "primary" ? "arrow" : "none"),
  );
</script>

<a
  class="button {variant}"
  {href}
  target={external ? "_blank" : undefined}
  rel={external ? "noopener noreferrer" : undefined}
>
  <span>{@render children()}</span>
  {#if resolvedIcon === "arrow"}
    <ArrowRightIcon size={17} aria-hidden="true" />
  {:else if resolvedIcon === "external"}
    <ArrowUpRightIcon size={16} aria-hidden="true" />
  {/if}
</a>

<style>
  .button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.55rem;
    min-height: 46px;
    padding: 0.62rem 1.2rem;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font-size: 0.94rem;
    font-weight: 600;
    line-height: 1.4;
    text-decoration: none;
    transition:
      background-color var(--duration-fast) var(--ease-out),
      border-color var(--duration-fast) var(--ease-out),
      color var(--duration-fast) var(--ease-out);
  }

  .primary {
    color: var(--accent-contrast);
    background: var(--accent);
  }

  .primary:hover {
    color: var(--accent-contrast);
    background: var(--accent-hover);
  }

  .secondary {
    color: var(--text);
    background: var(--surface);
    border-color: var(--border-strong);
  }

  .secondary:hover {
    color: var(--text);
    background: #fff;
    border-color: var(--text-muted);
  }
</style>
