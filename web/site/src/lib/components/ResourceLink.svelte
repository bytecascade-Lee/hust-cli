<script lang="ts">
  import ArrowUpRightIcon from "phosphor-svelte/lib/ArrowUpRightIcon";
  import BookOpenIcon from "phosphor-svelte/lib/BookOpenIcon";
  import LifebuoyIcon from "phosphor-svelte/lib/LifebuoyIcon";
  import ListChecksIcon from "phosphor-svelte/lib/ListChecksIcon";
  import PackageIcon from "phosphor-svelte/lib/PackageIcon";
  import ShieldCheckIcon from "phosphor-svelte/lib/ShieldCheckIcon";
  import CnbLogo from "./CNBLogo.svelte";
  import type { Resource } from "../content/site";

  let { resource }: { resource: Resource } = $props();

  const icons = {
    book: BookOpenIcon,
    list: ListChecksIcon,
    shield: ShieldCheckIcon,
    package: PackageIcon,
    cnb: CnbLogo,
    support: LifebuoyIcon,
  } as const;

  const Icon = $derived(icons[resource.icon]);
</script>

<a
  class="resource"
  href={resource.href}
  target="_blank"
  rel="noopener noreferrer"
>
  <span class="head">
    <span class="icon" aria-hidden="true">
      <Icon size={20} />
    </span>
    <span class="title">{resource.title}</span>
    <span class="arrow" aria-hidden="true">
      <ArrowUpRightIcon size={16} />
    </span>
  </span>
  <span class="description">{resource.description}</span>
</a>

<style>
  .resource {
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
    width: 100%;
    height: 100%;
    padding: 1.2rem 1.3rem;
    color: var(--text);
    text-decoration: none;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    transition:
      background-color var(--duration-fast) var(--ease-out),
      border-color var(--duration-fast) var(--ease-out);
  }

  .resource:hover {
    color: var(--text);
    background: #fff;
    border-color: var(--border-strong);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }

  .icon {
    display: inline-flex;
    flex: none;
    color: var(--accent);
  }

  .title {
    font-size: 0.96rem;
    font-weight: 600;
    line-height: 1.4;
  }

  .arrow {
    display: inline-flex;
    flex: none;
    margin-left: auto;
    color: var(--text-subtle);
    transition: color var(--duration-fast) var(--ease-out);
  }

  .resource:hover .arrow {
    color: var(--accent);
  }

  .description {
    color: var(--text-muted);
    font-size: 0.87rem;
    line-height: 1.7;
  }
</style>
