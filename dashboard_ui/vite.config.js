import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// 빌드 결과는 ../dashboard_dist 로 나가며 저장소에 포함된다 (사용자는 Node 불필요). 고친 뒤 npm run build.
export default defineConfig({
  plugins: [react()],
  base: "./",
  build: {
    outDir: "../dashboard_dist",
    emptyOutDir: true,
    // 글꼴(woff2)은 index.css 안에 data URI로 넣는다: Rust 서버는 아래 세 파일만 서빙한다
    assetsInlineLimit: (file) => (file.endsWith(".woff2") ? true : undefined),
    // 이름을 고정한다: Rust 서버가 이 파일들을 바이너리에 그대로 넣어 둔다 (src/dashboard/web.rs)
    rollupOptions: { output: { entryFileNames: "assets/index.js", assetFileNames: "assets/index[extname]" } },
  },
  server: { proxy: { "/api": "http://127.0.0.1:8765" } },
});
