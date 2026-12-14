import rust from "@wasm-tool/rollup-plugin-rust";
import copy from "rollup-plugin-copy";
import serve from "rollup-plugin-serve";
import livereload from "rollup-plugin-livereload";
import terser from "@rollup/plugin-terser";

const is_watch = !!process.env.ROLLUP_WATCH;

export default {
    input: {
        index: "./Cargo.toml",
    },
    output: {
        dir: "dist/js",
        format: "iife",
        // Production source maps не включаем (docs/frontend/spa-foundation.md, §11).
        sourcemap: is_watch,
    },
    plugins: [
        // URL .wasm считается относительно <script src="/js/index.js">
        // (document.currentScript), поэтому вложенные маршруты вроде
        // /organizations/42 работают без отдельной настройки пути.
        rust(),

        copy({
            targets: [
                { src: "index.html", dest: "dist" },
                { src: "style.css", dest: "dist" },
            ],
            hook: "writeBundle",
        }),

        is_watch && serve({
            contentBase: "dist",
            open: true,
            // SPA fallback: прямое открытие любого маршрута отдаёт index.html.
            historyApiFallback: true,
        }),

        is_watch && livereload("dist"),

        !is_watch && terser(),
    ],
};
