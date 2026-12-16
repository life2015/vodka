// Build only the optional Windows HDR variants. They are embedded next to the
// matching host ABI so portable updates cannot leave half a replacement set.
// The regular shader-replace bundle stays compatible with stock VODKA.
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn compile() {
    let source = Path::new("../../shaders/hdr");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-changed={}", source.display());
    println!("cargo:rerun-if-env-changed=DXC");
    let compiler = dxc();
    if compiler.is_file() {
        println!("cargo:rerun-if-changed={}", compiler.display());
    }
    let mut inputs: Vec<_> = std::fs::read_dir(source)
        .expect("HDR source folder")
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_str().is_some_and(|s| s.ends_with(".pixel.hdr.hlsl")))
        .collect();
    inputs.sort();
    assert_eq!(inputs.len(), 14, "expected 12 HDR composites and two PQ output shaders");
    let mut table = String::from("&[\n");
    for path in inputs {
        let hash = path.file_name().unwrap().to_str().unwrap().strip_suffix(".pixel.hdr.hlsl").unwrap();
        assert!(hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        let name = format!("{hash}.pixel.hdr.dxil");
        let mut cmd = Command::new(&compiler);
        cmd.args(["-nologo", "-T", "ps_6_6", "-E", "main", "-HV", "2021", "-O3", "-Qstrip_reflect"]);
        if std::fs::read_to_string(&path).unwrap().contains("#include \"renodx/") {
            cmd.arg("-enable-16bit-types");
        }
        let run = cmd.arg(&path).arg("-Fo").arg(out.join(&name)).output()
            .unwrap_or_else(|e| panic!("start {}: {e}. Set DXC to the Windows SDK compiler", compiler.display()));
        assert!(run.status.success(), "{}: {}", path.display(), String::from_utf8_lossy(&run.stderr));
        table.push_str(&format!("    (\"{hash}\", include_bytes!(\"{name}\")),\n"));
    }
    table.push_str("]\n");
    std::fs::write(out.join("hdr_programs.rs"), table).unwrap();
}


fn dxc() -> PathBuf {
    if let Some(named) = std::env::var_os("DXC").filter(|d| !d.is_empty()) {
        return named.into();
    }
    #[cfg(windows)]
    {
        let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|version| version.path().join("x64").join("dxc.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        found.sort();
        if let Some(newest) = found.pop() {
            return newest;
        }
    }
    "dxc".into()
}
