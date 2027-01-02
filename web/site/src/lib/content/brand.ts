export const brand = {
  name: "hust-cli",
  wordmark: "hust",
  author: "Serene Lee",
  license: "MIT OR Apache-2.0",
  siteUrl: "https://bytecascade-lee.github.io/hust-cli/",
  repoOwner: "bytecascade-Lee",
  repoName: "hust-cli",
  cnbRepo: "ordinary-glory/hust-cli",
  defaultBranch: "develop",
} as const;

const repoBase = `https://github.com/${brand.repoOwner}/${brand.repoName}`;
const cnbBase = `https://cnb.cool/${brand.cnbRepo}`;
const docBase = `${repoBase}/blob/${brand.defaultBranch}`;

export const links = {
  github: repoBase,
  cnb: cnbBase,
  releases: `${repoBase}/releases`,
  cnbReleases: `${cnbBase}/-/releases`,
  issues: `${repoBase}/issues`,
  readme: `${docBase}/README.md`,
  docs: {
    usage: `${docBase}/docs/cli/README.md`,
    reference: `${docBase}/docs/cli/reference.md`,
    thirdPartyNotices: `${docBase}/THIRD_PARTY_NOTICES.md`,
    licenseMit: `${docBase}/LICENSE-MIT`,
    licenseApache: `${docBase}/LICENSE-APACHE-2.0`,
  },
} as const;

export const asciiLogo = [
  "██╗  ██╗██╗   ██╗███████╗████████╗     ██████╗██╗     ██╗",
  "██║  ██║██║   ██║██╔════╝╚══██╔══╝    ██╔════╝██║     ██║",
  "███████║██║   ██║███████╗   ██║       ██║     ██║     ██║",
  "██╔══██║██║   ██║╚════██║   ██║       ██║     ██║     ██║",
  "██║  ██║╚██████╔╝███████║   ██║       ╚██████╗███████╗██║",
  "╚═╝  ╚═╝ ╚═════╝ ╚══════╝   ╚═╝        ╚═════╝╚══════╝╚═╝",
] as const;
