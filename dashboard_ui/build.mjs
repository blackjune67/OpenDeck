import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { build } from "vite";

// Rust embeds these tracked files. Leave unchanged assets and their timestamps intact.
let outDir;
const { output } = await build({
  build: { write: false },
  plugins: [{
    name: "dashboard-output-directory",
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir);
    },
  }],
});

for (const asset of output) {
  const path = resolve(outDir, asset.fileName);
  const bytes = Buffer.from(asset.type === "chunk" ? asset.code : asset.source);
  try {
    if (bytes.equals(await readFile(path))) continue;
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    await mkdir(dirname(path), { recursive: true });
  }
  await writeFile(path, bytes);
}
