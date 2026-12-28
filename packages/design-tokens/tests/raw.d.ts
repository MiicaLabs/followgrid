declare module "*.css?raw" {
  const css: string;
  export default css;
}

interface ImportMeta {
  glob(pattern: string | string[], options: { query: "?raw"; import: "default"; eager: true }): Record<string, string>;
}
