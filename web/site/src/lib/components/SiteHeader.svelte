<script lang="ts">
  import GithubLogoIcon from "phosphor-svelte/lib/GithubLogoIcon";
  import CnbLogo from "./CNBLogo.svelte";
  import { brand, links } from "../content/brand";
  import { navigation } from "../content/site";
</script>

<header class="site-header">
  <div class="container inner">
    <a class="brand" href="#top" aria-label={`${brand.name} 返回顶部`}>
      <span class="brand-mark" aria-hidden="true"></span>
      <span class="brand-word">
        {brand.wordmark}<span class="brand-suffix">-cli</span>
      </span>
    </a>

    <nav class="nav" aria-label="页面导航">
      {#each navigation as item (item.href)}
        <a href={item.href}>{item.label}</a>
      {/each}
    </nav>

    <div class="actions">
      <a
        class="repo-link"
        href={links.github}
        target="_blank"
        rel="noopener noreferrer"
        aria-label="在 GitHub 查看 hust-cli（新窗口打开）"
        title="GitHub"
      >
        <GithubLogoIcon size={19} aria-hidden="true" />
      </a>
      <a
        class="repo-link"
        href={links.cnb}
        target="_blank"
        rel="noopener noreferrer"
        aria-label="在 CNB 查看 hust-cli（新窗口打开）"
        title="CNB"
      >
        <CnbLogo size={18} />
      </a>
    </div>
  </div>
</header>

<style>
  .site-header {
    position: sticky;
    top: 0;
    z-index: 20;
    background: var(--bg);
    border-bottom: 1px solid var(--border);
  }

  .inner {
    display: flex;
    align-items: center;
    gap: 1.5rem;
    height: var(--header-height);
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
    flex: none;
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 1.1rem;
    font-weight: 700;
    letter-spacing: -0.02em;
    text-decoration: none;
  }

  .brand:hover {
    color: var(--text);
  }

  .brand-mark {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 2px;
    background: var(--accent);
  }

  .brand-suffix {
    color: var(--text-muted);
    font-weight: 500;
  }

  .nav {
    display: flex;
    align-items: center;
    gap: 1.5rem;
    margin-left: auto;
    font-size: 0.92rem;
  }

  .nav a {
    padding: 0.35rem 0;
    color: var(--text-muted);
    text-decoration: none;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .nav a:hover {
    color: var(--accent);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    flex: none;
    /* 与左侧文字导航拉开一点距离，形成分组 */
    margin-left: 0.75rem;
  }

  .repo-link {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: 34px;
    height: 34px;
    padding: 0;
    color: var(--text-muted);
    text-decoration: none;
    transition: color var(--duration-fast) var(--ease-out);
  }

  .repo-link:hover {
    color: var(--accent);
  }

  @media (max-width: 560px) {
    .inner {
      gap: 0.65rem;
    }

    .nav {
      gap: 0.75rem;
      font-size: 0.86rem;
    }

    .actions {
      gap: 0.35rem;
      margin-left: 0.35rem;
    }

    .repo-link {
      width: 34px;
      height: 34px;
    }
  }

  @media (max-width: 420px) {
    .brand-suffix {
      display: none;
    }
  }
</style>
