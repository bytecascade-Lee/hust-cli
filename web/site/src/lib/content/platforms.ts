export type PlatformIcon = "windows" | "apple" | "linux";

export interface Platform {
  name: string;
  icon: PlatformIcon;
  architectures: readonly string[];
}

export const platforms: readonly Platform[] = [
  { name: "Windows", icon: "windows", architectures: ["x86_64", "arm64"] },
  { name: "macOS", icon: "apple", architectures: ["x86_64", "arm64"] },
  { name: "Linux", icon: "linux", architectures: ["x86_64", "arm64"] },
];
