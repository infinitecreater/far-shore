// 本地链接器包装：rust-lld(lld-link) + 系统 DLL import lib + CRT 启动桩。
// 项目零 proc-macro 依赖（全部为 EXE/bin），无需解析 response file 判断 /DLL。
use std::env;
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
    let crt = here.join("crtstart.obj");
    let mut cmd = Command::new(&lld);
    cmd.arg("-flavor").arg("link").arg(&libpath).args(&args);
    if crt.exists() {
        cmd.arg(crt.to_string_lossy().to_string());
    }
    cmd.arg("kernelbase.lib");
    let status = cmd.status().expect("failed to run rust-lld");
    std::process::exit(status.code().unwrap_or(1));
}
