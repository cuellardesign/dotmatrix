// Compila el núcleo para el navegador y deja el resultado en src/wasm.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const cargo = (...args) => execFileSync("cargo", args, { cwd: root, stdio: "inherit" });

const wasm = "target/wasm32-unknown-unknown/release/dotmatrix_web.wasm";
cargo("build", "--release", "--quiet", "--target", "wasm32-unknown-unknown", "-p", "dotmatrix-web");
cargo("run", "--release", "--quiet", "-p", "dotmatrix-bindgen", "--", wasm, "web/src/wasm");
