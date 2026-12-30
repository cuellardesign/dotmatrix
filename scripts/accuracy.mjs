// Pasa las ROMs de prueba y escribe la tabla de precisión del README con lo que
// salga, fallos incluidos. Con --check no escribe: falla si la tabla no está al día.
import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const readme = `${root}README.md`;
const [START, END] = ["<!-- accuracy:start -->", "<!-- accuracy:end -->"];

const GROUPS = [
  ["Blargg `cpu_instrs`", /^blargg::cpu_instrs/, "Every CPU instruction"],
  ["Blargg `instr_timing`, `mem_timing`", /^blargg::(instr|mem)_timing/, "Instruction and memory timing"],
  ["Blargg `dmg_sound`", /^blargg::dmg_sound/, "The four sound channels and their quirks"],
  ["`halt_bug`", /blargg_halt_bug/, "A bug in the original chip, by screenshot"],
  ["`dmg-acid2`", /acid2/, "Background, window and sprites, pixel by pixel"],
  ["Mooneye `timer`", /^mooneye::timer/, "Timers and their edge cases"],
  ["Mooneye `ppu`", /^mooneye::ppu/, "Fine screen timing"],
  ["Mooneye `oam_dma`", /^mooneye::oam_dma/, "Sprite table copies"],
  ["Mooneye `sprite_priority`", /sprite_priority/, "Which sprite goes on top, by screenshot"],
  ["Mooneye `mbc1`, `mbc2`, `mbc5`", /^mooneye::mbc/, "Cartridge chips"],
  ["Mooneye, CPU and boot state", /^mooneye::/, "Instructions, interrupts, HALT and power-on values"],
];

const args = ["test", "-p", "dotmatrix-core", "-p", "dotmatrix-cli", "--no-fail-fast"];
const { stdout, error } = spawnSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 26 });
if (error) throw error;

const totals = GROUPS.map(() => ({ passed: 0, failed: [] }));
for (const [, name, result] of stdout.matchAll(/^test (\S+) \.\.\. (ok|FAILED)/gm)) {
  const group = GROUPS.findIndex(([, pattern]) => pattern.test(name));
  if (group < 0) continue;
  if (result === "ok") totals[group].passed++;
  else totals[group].failed.push(name.split("::").at(-1));
}
const empty = GROUPS.filter((_, i) => totals[i].passed + totals[i].failed.length === 0);
if (empty.length) throw new Error(`Sin resultados de: ${empty.map(([name]) => name).join(", ")}`);

const rows = GROUPS.map(([name, , about], i) => {
  const { passed, failed } = totals[i];
  const failures = failed.length ? `. Failing: ${failed.map((test) => `\`${test}\``).join(", ")}` : "";
  return `| ${name} | ${passed} of ${passed + failed.length} | ${about}${failures} |`;
});
const sum = totals.reduce((count, { passed }) => count + passed, 0);
const all = totals.reduce((count, { passed, failed }) => count + passed + failed.length, 0);
const table = [`**${sum} of ${all} test ROMs pass.**`, "", "| Suite | Passing | What it checks |", "|---|---|---|", ...rows].join("\n");

const text = readFileSync(readme, "utf8").replaceAll("\r\n", "\n");
const [from, to] = [text.indexOf(START), text.indexOf(END)];
if (from < 0 || to < 0) throw new Error("El README no tiene las marcas de la tabla");
const updated = `${text.slice(0, from + START.length)}\n${table}\n${text.slice(to)}`;
if (!process.argv.includes("--check")) writeFileSync(readme, updated);
else if (updated !== text) throw new Error("La tabla del README no está al día: ejecuta node scripts/accuracy.mjs");
console.log(`${sum} de ${all}`);
