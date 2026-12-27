//! Faz o `sudo` funcionar dentro dos contentores (ver `ponte.py`).

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::{env, fs, io, path::PathBuf, process, sync::OnceLock, thread, time::Duration};

const PYTHON: &str = "/usr/bin/python3";

fn arrancar() -> io::Result<PathBuf> {
    // Pasta privada do utilizador, visível dentro dos contentores.
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("sem XDG_RUNTIME_DIR"))?;
    let raiz = base.join(format!("koala-{}", process::id()));
    let _ = fs::remove_dir_all(&raiz); // restos de um processo antigo com o mesmo número
    let bin = raiz.join("bin");
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&bin)?;

    let guiao = include_str!("ponte.py");
    let servidor = raiz.join("ponte.py");
    fs::write(&servidor, guiao)?;
    let sudo = bin.join("sudo");
    fs::write(&sudo, format!("#!{PYTHON} -I\n{guiao}"))?;
    fs::set_permissions(&sudo, fs::Permissions::from_mode(0o700))?;

    process::Command::new(PYTHON)
        .arg("-I")
        .arg(&servidor)
        .arg(&raiz)
        .stdin(process::Stdio::null())
        .spawn()?;
    // Para o primeiro `sudo` já encontrar a ponte.
    let socket = raiz.join("sudo.sock");
    for _ in 0..100 {
        if socket.exists() {
            return Ok(bin);
        }
        thread::sleep(Duration::from_millis(10));
    }
    Err(io::Error::other("a ponte não respondeu"))
}

/// A pasta a pôr no início do PATH dos contentores; a ponte arranca uma vez.
pub fn pasta() -> Option<&'static PathBuf> {
    static PASTA: OnceLock<Option<PathBuf>> = OnceLock::new();
    PASTA
        .get_or_init(|| {
            arrancar()
                .map_err(|e| eprintln!("koala: o sudo não vai funcionar nos contentores: {e}"))
                .ok()
        })
        .as_ref()
}
