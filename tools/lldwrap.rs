// 本地链接器包装：rust-lld(lld-link) + 从系统 DLL 生成的 import lib + CRT 启动桩对象。
// 仅用于本环境无 VS C++ Build Tools 时构建；正式开发请装 MSVC 工具链后删除 .cargo/config.toml 的 linker 覆盖。
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let sysroot_out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .output()
        .expect("rustc not found");
    let sysroot = String::from_utf8_lossy(&sysroot_out.stdout).trim().replace('\\', "/");
    let lld = format!("{}/lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe", sysroot);
    let here: PathBuf = env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let implibs = here.join("implibs");
    let libpath = format!("-libpath:{}", implibs.to_string_lossy());

    let args: Vec<String> = env::args().skip(1).collect();
    // rustc 会把参数放进 response file (@path)，需要展开才能判断 /DLL。
    let mut all_args = args.clone();
    let debug = std::env::var("LLDWRAP_DEBUG").is_ok();
    for a in &args {
        if let Some(p) = a.strip_prefix('@').or_else(|| a.strip_prefix("/@")) {
            match fs::read(p) {
                Ok(bytes) => {
                    // Windows 上 rustc 生成的 response file 可能是 UTF-16LE。
                    let content = if bytes.starts_with(&[0xFF, 0xFE]) {
                        let u: Vec<u16> = bytes[2..]
                            .chunks_exact(2)
                            .map(|c| u16::from_le_bytes([c[0], c[1]]))
                            .collect();
                        String::from_utf16_lossy(&u)
                    } else {
                        String::from_utf8_lossy(&bytes).into_owned()
                    };
                    if debug { eprintln!("[lldwrap] response file {} ({} chars)", p, content.len()); }
                    for line in content.lines() {
                        let t = line.trim().trim_matches('"');
                        if !t.is_empty() {
                            all_args.push(t.to_string());
                        }
                    }
                }
                Err(e) => {
                    if debug { eprintln!("[lldwrap] cannot read {} : {}", p, e); }
                }
            }
        }
    }
    let is_dll = all_args.iter().any(|a| {
        let l = a.to_ascii_lowercase();
        l == "/dll" || l == "-dll" || l == "--dll"
    });
    let crt_name = if is_dll { "crtstart_dll.obj" } else { "crtstart.obj" };
    if debug {
        eprintln!("[lldwrap] dll={} crt={} all={:?}", is_dll, crt_name, &all_args);
    }

    let crt = here.join(crt_name);
    let mut cmd = Command::new(&lld);
    cmd.arg("-flavor").arg("link").arg(&libpath).args(&args);
    if crt.exists() {
        cmd.arg(crt.to_string_lossy().to_string());
    }
    cmd.arg("kernelbase.lib");
    let status = cmd.status().expect("failed to run rust-lld");
    std::process::exit(status.code().unwrap_or(1));
}
