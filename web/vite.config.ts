import basicSsl from "@vitejs/plugin-basic-ssl";
import { defineConfig } from "vite";

export default defineConfig(({ mode }) => ({
  // Rutas relativas: vale para la raíz de un dominio y para GitHub Pages.
  base: "./",
  // Desde el móvil, los navegadores solo dan sonido por https.
  plugins: mode === "movil" ? [basicSsl()] : [],
  server: { port: 4395, strictPort: true },
  preview: { port: 4396, strictPort: true },
  build: { target: "es2023" },
}));
