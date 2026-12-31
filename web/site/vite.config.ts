import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vite";

function basePath(): "" | `/${string}` {
  const value = (process.env.BASE_PATH ?? "").trim();
  if (!value) return "";
  if (!value.startsWith("/") || value === "/" || value.endsWith("/")) {
    throw new Error(
      `BASE_PATH 必须为空，或以 / 开头且不以 / 结尾；当前为 ${JSON.stringify(value)}`,
    );
  }
  return value as `/${string}`;
}

export default defineConfig({
  server: {
    port: 14701,
    open: true,
  },
  plugins: [
    sveltekit({
      adapter: adapter({
        fallback: "404.html",
      }),
      paths: {
        base: basePath(),
      },
      compilerOptions: {
        // Force runes mode for the project, except for libraries. Can be removed in svelte 6.
        runes: ({ filename }) =>
          filename.split(/[/\\]/).includes("node_modules") ? undefined : true,
      },
    }),
  ],
});
