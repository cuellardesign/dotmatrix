//! `dotmatrix-bindgen entrada.wasm carpeta`: lo mismo que `wasm-bindgen --target
//! web`, sin tener que instalar ese programa aparte.
#![forbid(unsafe_code)]

use std::error::Error;
use wasm_bindgen_cli_support::Bindgen;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let (Some(input), Some(output), None) = (args.next(), args.next(), args.next()) else {
        return Err("uso: dotmatrix-bindgen entrada.wasm carpeta".into());
    };
    Bindgen::new()
        .input_path(input)
        .web(true)?
        .typescript(true)
        .generate(output)?;
    Ok(())
}
