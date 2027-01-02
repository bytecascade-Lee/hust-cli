<script lang="ts">
  import { brand, links } from "../content/brand";

  const columns = [
    {
      title: "项目",
      items: [
        { label: "GitHub", href: links.github },
        { label: "CNB", href: links.cnb },
        { label: "Releases", href: links.releases },
        { label: "Issues", href: links.issues },
      ],
    },
    {
      title: "文档",
      items: [
        { label: "使用说明", href: links.docs.usage },
        { label: "命令参考", href: links.docs.reference },
      ],
    },
    {
      title: "许可证",
      items: [
        { label: "MIT", href: links.docs.licenseMit },
        { label: "Apache-2.0", href: links.docs.licenseApache },
        { label: "第三方许可证", href: links.docs.thirdPartyNotices },
      ],
    },
  ] as const;
</script>

<footer class="site-footer">
  <div class="container footer-inner">
    <div class="brand-col">
      <a class="brand" href="#top" aria-label={`${brand.name} 返回顶部`}>
        <span class="brand-mark" aria-hidden="true"></span>
        <span>
          {brand.wordmark}<span class="brand-suffix">-cli</span>
        </span>
      </a>
      <p>
        华中科技大学校园服务命令行工具。<br />
        在终端里查课表、成绩、余额与更多校园服务。
      </p>
    </div>

    <nav class="footer-nav" aria-label="页脚导航">
      {#each columns as column (column.title)}
        <div class="column">
          <h2>{column.title}</h2>
          <ul>
            {#each column.items as item (item.href)}
              <li>
                <a href={item.href} target="_blank" rel="noopener noreferrer">
                  {item.label}
                </a>
              </li>
            {/each}
          </ul>
        </div>
      {/each}
    </nav>
  </div>

  <div class="container bottom">
    <p>
      Copyright © 2026~2027 {brand.author}, licensed under {brand.license}.
    </p>
  </div>
</footer>

<style>
  .site-footer {
    padding: clamp(2.5rem, 5vw, 3.5rem) 0 2rem;
    background: var(--surface);
    border-top: 1px solid var(--border);
  }

  .footer-inner {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1.75fr);
    gap: clamp(2rem, 5vw, 4rem);
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
    color: var(--text);
    font-family: var(--font-mono);
    font-size: 1.05rem;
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

  .brand-col p {
    max-width: 32ch;
    margin-top: 0.85rem;
    color: var(--text-muted);
    font-size: 0.87rem;
    line-height: 1.8;
  }

  .footer-nav {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 1.5rem;
  }

  h2 {
    margin-bottom: 0.75rem;
    color: var(--text-subtle);
    font-family: var(--font-mono);
    font-size: 0.72rem;
    font-weight: 500;
    letter-spacing: 0.08em;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  a {
    color: var(--text-muted);
    font-size: 0.87rem;
    text-decoration: none;
    transition: color var(--duration-fast) var(--ease-out);
  }

  a:hover {
    color: var(--accent);
  }

  .bottom {
    margin-top: clamp(2rem, 4vw, 2.75rem);
    padding-top: 1.25rem;
    color: var(--text-subtle);
    font-size: 0.8rem;
    text-align: center;
    border-top: 1px solid var(--border);
  }

  @media (max-width: 760px) {
    .footer-inner {
      grid-template-columns: 1fr;
    }

    .footer-nav {
      gap: 1.25rem;
    }
  }

  @media (max-width: 480px) {
    .footer-nav {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      row-gap: 1.5rem;
    }
  }
</style>
