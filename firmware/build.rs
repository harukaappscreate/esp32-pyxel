/// Pyxel's library, the game, and the C library parts that they need.
fn pyxel() {
    // Filled by build.sh (tools/make-lib.sh, python/build.mk).
    let dir = format!("{}/../lib", std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let game = "../games/cube_dash/cube_dash.c";
    let mut c = cc::Build::new();
    c.compiler("xtensa-esp32s3-elf-gcc").archiver("xtensa-esp-elf-ar").opt_level(2).warnings(false);
    c.flag("-mlongcalls").flag("-mtext-section-literals").flag("-fno-builtin").flag("-ffunction-sections").flag("-w");
    // The game's Pyxel calls that python/modboard.c changes.
    c.define("pyxel_c_init", "port_c_init").define("pyxel_c_run", "port_c_run");
    c.include("../include");
    for f in ["src/sys.c", game] {
        c.file(f);
        println!("cargo:rerun-if-changed={f}");
    }
    let out = std::env::var("OUT_DIR").unwrap();
    for (i, o) in c.compile_intermediates().iter().enumerate() {
        let to = format!("{out}/c{i}.o");
        std::fs::copy(o, &to).unwrap();
        println!("cargo:rustc-link-arg={to}");
    }
    for name in ["pyxel.o", "mpy.o"] {
        println!("cargo:rustc-link-arg={dir}/{name}");
        println!("cargo:rerun-if-changed={dir}/{name}");
    }
    println!("cargo:rerun-if-changed={dir}/romfs.bin");
    for name in ["libm.a", "libc.a", "libgcc.a"] {
        println!("cargo:rustc-link-arg={dir}/{name}");
    }
}

/// What core 1 runs for every line of the panel goes into the internal SRAM:
/// esp-hal's linker script includes this file in its section for code in SRAM.
///
/// Not the USB driver: when that was in SRAM, too, the computer did not find
/// the board any more. (It was not found out why. Perhaps the change from the
/// USB of the boot program to this one got too quick.)
fn core1_in_sram() {
    let out = std::env::var("OUT_DIR").unwrap();
    let mut text = String::new();
    for f in [
        "*core1_main*",
        "*serve_usb*",
        "*7picture*",
        "*SpiDma*",
        "*do_prepare*",
        "*request_function_clock*",
        "*release_function_clock*",
        "*request_apb_clk*",
        "*release_apb_clk*",
        "*mapped_to_raw*",
        "*port_now_us*",
    ] {
        text += &format!("*(.literal.{f} .text.{f})\n");
    }
    std::fs::write(format!("{out}/rwtext_hook.x"), text).unwrap();
    println!("cargo:rustc-link-search={out}");
}

/// What is not copied to the PSRAM (cold.txt) comes behind everything else.
fn cold_behind() {
    let out = std::env::var("OUT_DIR").unwrap();
    let text = "SECTIONS {
  .text.cold : ALIGN(4) {
    _cold_start = ABSOLUTE(.);
    *(.cold.*)
    . = ALIGN(4);
    _cold_end = ABSOLUTE(.);
  } > ROTEXT
}
";
    std::fs::write(format!("{out}/cold.x"), text).unwrap();
}

fn main() {
    linker_be_nice();
    cold_behind();
    core1_in_sram();
    pyxel();
    check_xtensa_linker_available();
    // make sure linkall.x is the last linker script (otherwise might cause problems with flip-link)
    println!("cargo:rustc-link-arg=-Tlinkall.x");
    println!("cargo:rustc-link-arg=-Tcold.x");
}

#[cfg(unix)]
fn check_xtensa_linker_available() {
    println!("cargo:rerun-if-env-changed=PATH");

    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rerun-if-env-changed={}", cargo_linker_env_var(&target));

    let linker = xtensa_linker(&target);

    let error = match std::process::Command::new(&linker).arg("--version").output() {
        Ok(_) => return,
        Err(error) => error,
    };

    let export_file = std::env::var("HOME")
        .map(|home| format!("{home}/export-esp.sh"))
        .unwrap_or_else(|_| "$HOME/export-esp.sh".to_string());

    panic!(
        "Xtensa linker `{linker}` was not found in PATH or could not be executed: {error}.\n\n\
         Xtensa targets on Unix require espup's environment export file to be sourced before building.\n\
         Try: `source {export_file}`\n\n\
         If the export file does not exist, run `espup install` first.\n\
         For more details, see:\n\
         https://github.com/esp-rs/espup?tab=readme-ov-file#environment-variables-setup"
    );
}

#[cfg(not(unix))]
fn check_xtensa_linker_available() {}

#[cfg(unix)]
fn xtensa_linker(target: &str) -> String {
    if let Some(linker) = cargo_configured_linker(target) {
        return linker;
    }

    target
        .strip_prefix("xtensa-")
        .and_then(|target| target.strip_suffix("-none-elf"))
        .map(|chip| format!("xtensa-{chip}-elf-gcc"))
        .unwrap_or_else(|| "xtensa-esp32-elf-gcc".to_string())
}

#[cfg(unix)]
fn cargo_configured_linker(target: &str) -> Option<String> {
    std::env::var(cargo_linker_env_var(target)).ok()
}

#[cfg(unix)]
fn cargo_linker_env_var(target: &str) -> String {
    let target = target.replace('-', "_").to_ascii_uppercase();
    format!("CARGO_TARGET_{target}_LINKER")
}

fn linker_be_nice() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        let kind = &args[1];
        let what = &args[2];

        match kind.as_str() {
            "undefined-symbol" => match what.as_str() {
                what if what.starts_with("_defmt_") => {
                    eprintln!();
                    eprintln!(
                        "💡 `defmt` not found - make sure `defmt.x` is added as a linker script and you have included `use defmt_rtt as _;`"
                    );
                    eprintln!();
                }
                "_stack_start" => {
                    eprintln!();
                    eprintln!("💡 Is the linker script `linkall.x` missing?");
                    eprintln!();
                }
                what if what.starts_with("esp_rtos_") => {
                    eprintln!();
                    eprintln!(
                        "💡 `esp-radio` has no scheduler enabled. Make sure you have initialized `esp-rtos` or provided an external scheduler."
                    );
                    eprintln!();
                }
                "embedded_test_linker_file_not_added_to_rustflags" => {
                    eprintln!();
                    eprintln!(
                        "💡 `embedded-test` not found - make sure `embedded-test.x` is added as a linker script for tests"
                    );
                    eprintln!();
                }
                "free"
                | "malloc"
                | "calloc"
                | "get_free_internal_heap_size"
                | "malloc_internal"
                | "realloc_internal"
                | "calloc_internal"
                | "free_internal" => {
                    eprintln!();
                    eprintln!(
                        "💡 Did you forget the `esp-alloc` dependency or didn't enable the `compat` feature on it?"
                    );
                    eprintln!();
                }
                _ => (),
            },
            // we don't have anything helpful for "missing-lib" yet
            _ => {
                std::process::exit(1);
            }
        }

        std::process::exit(0);
    }

    println!("cargo:rustc-link-arg=-Wl,--error-handling-script={}", std::env::current_exe().unwrap().display());
}
