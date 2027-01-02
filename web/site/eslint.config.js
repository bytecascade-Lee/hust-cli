import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import ts from "@typescript-eslint/eslint-plugin";
import tsParser from "@typescript-eslint/parser";
import globals from "globals";

/**
 * ESLint 只负责语义检查，格式统一交给 Prettier。
 */

const tsRules = {
  ...ts.configs.recommended.rules,
  "no-undef": "off",
  "no-unused-vars": "off",
  "@typescript-eslint/no-unused-vars": [
    "error",
    { argsIgnorePattern: "^_", varsIgnorePattern: "^_", caughtErrors: "none" },
  ],
};

export default [
  {
    ignores: [".svelte-kit/", "build/", "node_modules/"],
  },
  js.configs.recommended,
  ...svelte.configs["flat/recommended"],
  {
    files: ["**/*.{js,mjs,cjs}"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "module",
      globals: { ...globals.node },
    },
  },
  {
    files: ["**/*.ts"],
    languageOptions: {
      parser: tsParser,
      ecmaVersion: "latest",
      sourceType: "module",
      globals: { ...globals.browser, ...globals.node },
    },
    plugins: { "@typescript-eslint": ts },
    rules: tsRules,
  },
  {
    files: ["**/*.svelte"],
    languageOptions: {
      parserOptions: { parser: tsParser },
    },
    plugins: { "@typescript-eslint": ts },
    rules: {
      ...tsRules,
      // 单页静态站点：链接要么是页内锚点，要么是外部绝对地址，不需要 resolve()
      "svelte/no-navigation-without-resolve": ["error", { ignoreLinks: true }],
      "svelte/no-unused-svelte-ignore": "off",
    },
  },
];
