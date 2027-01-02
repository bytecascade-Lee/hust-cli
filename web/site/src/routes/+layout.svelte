<script lang="ts">
  import type { LayoutProps } from "./$types";
  import "../lib/styles/tokens.css";
  import "../lib/styles/base.css";
  import SiteFooter from "../lib/components/SiteFooter.svelte";
  import SiteHeader from "../lib/components/SiteHeader.svelte";
  import { siteMeta } from "../lib/content/site";

  let { children }: LayoutProps = $props();
</script>

<svelte:head>
  <title>{siteMeta.title}</title>
  <meta name="description" content={siteMeta.description} />
  <link rel="canonical" href={siteMeta.url} />
  <meta property="og:type" content="website" />
  <meta property="og:locale" content="zh_CN" />
  <meta property="og:site_name" content="hust-cli" />
  <meta property="og:title" content={siteMeta.title} />
  <meta property="og:description" content={siteMeta.description} />
  <meta property="og:url" content={siteMeta.url} />
  <meta name="twitter:card" content="summary" />
  <meta name="twitter:title" content={siteMeta.title} />
  <meta name="twitter:description" content={siteMeta.description} />
</svelte:head>

<a class="skip-link" href="#main">跳到主要内容</a>
<SiteHeader />
{@render children()}
<SiteFooter />

<style>
  .skip-link {
    position: absolute;
    top: 0.75rem;
    left: 0.75rem;
    z-index: 100;
    padding: 0.55rem 0.9rem;
    color: var(--bg);
    font-size: 0.9rem;
    text-decoration: none;
    background: var(--text);
    border-radius: var(--radius-sm);
    transform: translateY(-150%);
  }

  .skip-link:focus-visible {
    color: var(--bg);
    outline-color: var(--accent-contrast);
    transform: translateY(0);
  }
</style>
