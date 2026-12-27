//! O que antes pedia scripts, feito a partir da própria aplicação.

use gtk::{gio, prelude::*};
use std::{ffi::OsStr, fs, io, path::Path, process::Command};

/// Corre como administrador, pelo diálogo de palavra-passe do sistema (pkexec).
const PREPARAR: &str = r#"set -e
if command -v apt-get >/dev/null; then
  apt-get update
  apt-get install -y bubblewrap
  # Só para a opção «Abrir no Koala» dos Ficheiros: se falhar, segue.
  apt-get install -y python3-nautilus || true
elif command -v dnf >/dev/null; then
  dnf install -y bubblewrap
elif command -v pacman >/dev/null; then
  pacman -S --needed --noconfirm bubblewrap
elif command -v zypper >/dev/null; then
  zypper --non-interactive install bubblewrap
else
  exit 1
fi
# O Ubuntu 24.04 (base do Zorin 18) bloqueia o bwrap através do AppArmor.
if [ "$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null)" = 1 ]; then
  apt-get install -y apparmor-profiles apparmor-utils
  install -m 0644 /usr/share/apparmor/extra-profiles/bwrap-userns-restrict /etc/apparmor.d/bwrap-userns-restrict
  apparmor_parser -r /etc/apparmor.d/bwrap-userns-restrict
fi
"#;

const VIDRO: &str = "koala-vidro@local";

/// Os contentores funcionam neste computador?
pub fn contentores_prontos() -> bool {
    Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "true"])
        .output()
        .is_ok_and(|s| s.status.success())
}

/// Instala o que falta, sem bloquear a janela; `fim` recebe o resultado.
pub fn preparar(fim: impl FnOnce(bool) + 'static) {
    let argv = ["pkexec", "/bin/sh", "-c", PREPARAR].map(OsStr::new);
    match gio::Subprocess::newv(&argv, gio::SubprocessFlags::NONE) {
        Ok(processo) => processo.wait_check_async(gio::Cancellable::NONE, move |r| {
            fim(r.is_ok() && contentores_prontos());
        }),
        Err(_) => fim(false),
    }
}

/// Põe o AppImage no menu de aplicações, com o logo.
pub fn integrar_no_menu(programa: &str) -> io::Result<()> {
    let dados = crate::config::home().join(".local/share");
    let icone = dados.join("icons/hicolor/scalable/apps/ao.koala.Terminal.svg");
    let entrada = dados.join("applications/ao.koala.Terminal.desktop");
    // Um gestor de AppImages (ex.: Portix) já o pôs no menu: não duplicar.
    if gerido_por_outro(&dados.join("applications")) {
        if fs::read_to_string(&entrada).is_ok_and(|t| !de_gestor(&t)) {
            fs::remove_file(&entrada)?;
        }
        return Ok(());
    }
    fs::create_dir_all(icone.parent().unwrap())?;
    fs::create_dir_all(entrada.parent().unwrap())?;
    fs::write(&icone, include_str!("../assets/logo.svg"))?;
    fs::write(
        entrada,
        format!(
            "[Desktop Entry]\nType=Application\nName=Koala\nComment=Terminal com contentores\n\
             Exec=\"{programa}\"\nIcon={}\nCategories=System;TerminalEmulator;\n\
             StartupWMClass=ao.koala.Terminal\n",
            icone.display()
        ),
    )
}

/// Os gestores de AppImages (Portix incluído) acrescentam `X-AppImage-Version`.
fn de_gestor(entrada: &str) -> bool {
    entrada.lines().any(|l| l.starts_with("X-AppImage-Version="))
}

fn gerido_por_outro(aplicacoes: &Path) -> bool {
    fs::read_dir(aplicacoes).into_iter().flatten().flatten().any(|f| {
        f.path().extension().is_some_and(|e| e == "desktop")
            && fs::read_to_string(f.path()).is_ok_and(|t| {
                de_gestor(&t) && t.lines().any(|l| l == "StartupWMClass=ao.koala.Terminal")
            })
    })
}

/// Instala e ativa a extensão do desfoque; o GNOME só a carrega na próxima sessão.
pub fn instalar_vidro() -> io::Result<()> {
    let pasta = Path::new(&crate::config::home())
        .join(".local/share/gnome-shell/extensions")
        .join(VIDRO);
    fs::create_dir_all(&pasta)?;
    fs::write(pasta.join("extension.js"), include_str!("../extensao/koala-vidro@local/extension.js"))?;
    fs::write(pasta.join("metadata.json"), include_str!("../extensao/koala-vidro@local/metadata.json"))?;
    fs::write(pasta.join("LICENSE"), include_str!("../extensao/koala-vidro@local/LICENSE"))?;

    let shell = gio::SettingsSchemaSource::default()
        .and_then(|f| f.lookup("org.gnome.shell", true))
        .ok_or_else(|| io::Error::other("este sistema não usa o GNOME"))?;
    let shell = gio::Settings::new_full(&shell, None::<&gio::SettingsBackend>, None);
    let mut ativas: Vec<String> = shell.strv("enabled-extensions").iter().map(|s| s.to_string()).collect();
    if !ativas.iter().any(|e| e == VIDRO) {
        ativas.push(VIDRO.into());
        shell
            .set_strv("enabled-extensions", ativas.iter().map(String::as_str).collect::<Vec<_>>())
            .map_err(|e| io::Error::other(e.to_string()))?;
        gio::Settings::sync();
    }
    Ok(())
}
