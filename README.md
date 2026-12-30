# Dotmatrix

**A Game Boy you can play, rewind and look inside.** Written from scratch in Rust, running in your browser.

### [Play it now](https://cuellardesign.github.io/dotmatrix/)

![Dotmatrix rewinding a game while its memory, CPU and graphics update live](docs/inside.gif)

- **Play.** Keyboard, gamepad or touch, with sound and saved games. Games you open never leave your browser.
- **Rewind.** Hold <kbd>R</kbd> and the game runs backwards, frame by frame and bit-exact.
- **Look inside.** Press <kbd>D</kbd> to watch all 64 KB of memory light up as they change, step through instructions, or see the screen being drawn line by line in slow motion.

The core has **no dependencies and no `unsafe`**, and it is fully deterministic: same game, same buttons, same result. That is what makes rewinding and debugging exact.

The interface is in Spanish.

![Dotmatrix running Tobu Tobu Girl](docs/web.png)

*[Tobu Tobu Girl](https://tangramgames.itch.io/tobutobugirl) by Tangram Games: MIT code, CC BY 4.0 graphics and music.*

## Accuracy

Measured with the community's test ROMs ([c-sp/game-boy-test-roms](https://github.com/c-sp/game-boy-test-roms) v7.0). `node scripts/accuracy.mjs` runs them and writes this table, failures included.

<!-- accuracy:start -->
**126 of 126 test ROMs pass.**

| Suite | Passing | What it checks |
|---|---|---|
| Blargg `cpu_instrs` | 12 of 12 | Every CPU instruction |
| Blargg `instr_timing`, `mem_timing` | 4 of 4 | Instruction and memory timing |
| Blargg `dmg_sound` | 13 of 13 | The four sound channels and their quirks |
| `halt_bug` | 1 of 1 | A bug in the original chip, by screenshot |
| `dmg-acid2` | 1 of 1 | Background, window and sprites, pixel by pixel |
| Mooneye `timer` | 13 of 13 | Timers and their edge cases |
| Mooneye `ppu` | 12 of 12 | Fine screen timing |
| Mooneye `oam_dma` | 6 of 6 | Sprite table copies |
| Mooneye `sprite_priority` | 1 of 1 | Which sprite goes on top, by screenshot |
| Mooneye `mbc1`, `mbc2`, `mbc5` | 28 of 28 | Cartridge chips |
| Mooneye, CPU and boot state | 35 of 35 | Instructions, interrupts, HALT and power-on values |
<!-- accuracy:end -->

Not covered: Blargg's `oam_bug` and the Mealybug Tearoom mid-scanline tests have not been run, and the MBC3 chip and its clock only have tests written for this project. Game Boy Color games and the link cable are out of scope.

## Run it

No games are included. The web version downloads Tobu Tobu Girl the first time and verifies its checksum.

### In the browser

You need [Rust](https://rustup.rs), [Node](https://nodejs.org) 24 or later, and the web target: `rustup target add wasm32-unknown-unknown`.

```
cd web
npm install
npm run dev
```

`npm run movil` serves it to phones on the same Wi-Fi. It uses a self-signed certificate, so the phone will show a warning.

### On the desktop

```
cargo run --release -p dotmatrix-desktop -- game.gb
```

You can also drop a game onto the window. On Linux, install `libasound2-dev` and `libudev-dev` first. Only Windows has been tested.

| Key | Desktop | Browser |
|---|---|---|
| Arrows | D-pad | D-pad |
| X / Z | A / B | A / B |
| Enter / Backspace | Start / Select | Start / Select |
| R (hold) | Rewind | Rewind |
| P / M | Pause / mute | Pause / mute |
| C | Change colours | Change colours |
| Save / load state | F5 / F9 | G / V |
| Look inside | – | D |
| Open a game | O | Options menu |
| Full screen | F11 | Options menu |

Cartridge saves use the standard `.sav` format, next to the game. In the browser they are kept in IndexedDB.

### From the command line

Run a game without a window and save what it shows and plays:

```
cargo run --release -p dotmatrix-cli -- game.gb --frames 600 --captura out.png --audio out.wav
```

## How it is built

| Part | What it does |
|---|---|
| [`crates/core`](crates/core) | The console: CPU, graphics, sound, cartridges, save states, rewind and disassembler |
| [`crates/web`](crates/web) | Bridge from the core to WebAssembly |
| [`crates/bindgen`](crates/bindgen) | Generates the JavaScript for that bridge |
| [`crates/desktop`](crates/desktop) | Desktop window |
| [`crates/cli`](crates/cli) | Screenshots and recordings without a window |
| [`web`](web) | The page and the debugger, in TypeScript with no framework |

To run the tests, unzip the ROM collection into `test-roms/`:

```
cargo test --workspace
```

and, inside `web/`, `npm run prepare-files` followed by `npm test`.

## Credits

Built with AI (Claude) and directed by Diego, from [Cuéllar Design](https://github.com/cuellardesign).

Thanks to [Pan Docs](https://gbdev.io/pandocs/), and to the authors of the test ROMs: Shay Green (Blargg), Joonas Javanainen (Mooneye) and Matt Currie (dmg-acid2). The page uses the [Gabarito](https://github.com/naipefoundry/gabarito) typeface (OFL).

[MIT licence](LICENSE). Independent project, not affiliated with Nintendo. Game Boy is a trademark of Nintendo.
