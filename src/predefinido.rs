//! Torna o Koala o terminal predefinido do GNOME, ou repõe o anterior.
//! Só mexe nas definições do utilizador e guarda os valores antigos.

use gtk::{gio, glib, prelude::*};
use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

const TECLAS: &str = "org.gnome.settings-daemon.plugins.media-keys";
const ATALHO: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const CAMINHO: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/koala/";
// Atalho criado quando a aplicação se chamava Caixas.
const CAMINHO_ANTIGO: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/caixas/";
const TERMINAL: &str = "org.gnome.desktop.default-applications.terminal";

#[derive(Serialize, Deserialize)]
struct Anterior {
    esquema: String,
    chave: String,
    /// Sem valor: a chave estava na predefinição do sistema.
    valor: Option<String>,
    /// Só nos atalhos personalizados, que têm um caminho próprio.
    #[serde(default)]
    caminho: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Estado {
    anteriores: Vec<Anterior>,
}

fn ficheiro() -> PathBuf {
    crate::config::home().join(".config/koala/terminal-anterior.toml")
}

/// Extensão dos Ficheiros; precisa do pacote python3-nautilus.
fn extensao() -> PathBuf {
    crate::config::home().join(".local/share/nautilus-python/extensions/koala.py")
}

/// Variáveis da sessão: há programas (ex.: RustyFiles) que só leem $TERMINAL.
fn ambiente() -> PathBuf {
    crate::config::home().join(".config/environment.d/koala.conf")
}

/// Cria o comando `koala`, apontando para `programa` (útil com o AppImage).
/// Não substitui um ficheiro verdadeiro que já lá esteja (o do instalar.sh).
fn comando(programa: &str) -> io::Result<PathBuf> {
    let ligacao = crate::config::home().join(".local/bin/koala");
    if ligacao.as_path() != std::path::Path::new(programa) {
        fs::create_dir_all(ligacao.parent().unwrap())?;
        if ligacao.is_symlink() {
            fs::remove_file(&ligacao)?;
        }
        if !ligacao.exists() {
            std::os::unix::fs::symlink(programa, &ligacao)?;
        }
    }
    Ok(ligacao)
}

pub fn ativo() -> bool {
    ficheiro().exists()
}

fn definicoes(esquema: &str, caminho: Option<&str>) -> io::Result<gio::Settings> {
    let esquema = gio::SettingsSchemaSource::default()
        .and_then(|fonte| fonte.lookup(esquema, true))
        .ok_or_else(|| io::Error::other(format!("este sistema não tem as definições {esquema}")))?;
    Ok(gio::Settings::new_full(&esquema, None::<&gio::SettingsBackend>, caminho))
}

fn gravar<T: Into<glib::Variant>>(d: &gio::Settings, chave: &str, valor: T) -> io::Result<()> {
    d.set_value(chave, &valor.into())
        .map_err(|e| io::Error::other(format!("{chave}: {e}")))
}

pub fn ativar() -> io::Result<()> {
    let teclas = definicoes(TECLAS, None)?;
    let atalho = definicoes(ATALHO, Some(CAMINHO))?;
    let terminal = definicoes(TERMINAL, None)?;
    let programa = programa_atual()?;
    let tem_tecla = teclas.settings_schema().is_some_and(|e| e.has_key("terminal"));

    // Só na primeira vez, para não guardar os nossos próprios valores.
    if !ativo() {
        let mut estado = Estado::default();
        let mut guardar = |d: &gio::Settings, esquema: &str, chave: &str| {
            estado.anteriores.push(Anterior {
                esquema: esquema.into(),
                chave: chave.into(),
                valor: d.user_value(chave).map(|v| v.print(true).to_string()),
                caminho: None,
            });
        };
        guardar(&terminal, TERMINAL, "exec");
        guardar(&terminal, TERMINAL, "exec-arg");
        if tem_tecla {
            guardar(&teclas, TECLAS, "terminal");
        }
        fs::create_dir_all(ficheiro().parent().unwrap())?;
        fs::write(ficheiro(), toml::to_string(&estado).map_err(io::Error::other)?)?;
    }

    // Primeiro libertar o Ctrl+Alt+T: enquanto estiver ocupado, o GNOME
    // recusa o nosso atalho e não volta a tentar.
    if tem_tecla {
        gravar(&teclas, "terminal", Vec::<String>::new())?;
    }
    libertar_outros(&teclas)?;
    // Retirar o nosso, para o GNOME o registar de novo mesmo que já existisse.
    let mut lista: Vec<String> = teclas.strv("custom-keybindings").iter().map(|s| s.to_string()).collect();
    lista.retain(|c| c != CAMINHO && c != CAMINHO_ANTIGO);
    gravar(&teclas, "custom-keybindings", lista.clone())?;
    gio::Settings::sync();
    std::thread::sleep(std::time::Duration::from_secs(1));

    // O Ctrl+Alt+T passa a ser um atalho nosso.
    gravar(&atalho, "name", "Koala")?;
    gravar(&atalho, "command", glib::shell_quote(&programa).to_string_lossy().as_ref())?;
    gravar(&atalho, "binding", "<Primary><Alt>t")?;
    lista.push(CAMINHO.into());
    gravar(&teclas, "custom-keybindings", lista)?;
    gravar(&terminal, "exec", programa.as_str())?;
    gravar(&terminal, "exec-arg", "-e")?;
    gio::Settings::sync();

    integrar(&programa)
}

fn programa_atual() -> io::Result<String> {
    // No AppImage, o executável atual está numa pasta temporária.
    let programa = env::var_os("APPIMAGE").map(PathBuf::from).map_or_else(env::current_exe, Ok)?;
    Ok(programa.to_string_lossy().into_owned())
}

/// Ao abrir: quem já tinha o Koala ativado recebe o que as versões novas
/// acrescentam, e os caminhos acompanham um AppImage que mudou de sítio.
pub fn atualizar() -> io::Result<()> {
    if ativo() {
        let programa = programa_atual()?;
        integrar(&programa)?;
        seguir(&programa)?;
    }
    Ok(())
}

/// O AppImage mudou de sítio (ex.: instalado pelo Portix): o Ctrl+Alt+T acompanha.
fn seguir(programa: &str) -> io::Result<()> {
    let atalho = definicoes(ATALHO, Some(CAMINHO))?;
    let comando = glib::shell_quote(programa).to_string_lossy().into_owned();
    if atalho.string("command") != comando.as_str() {
        gravar(&atalho, "command", comando.as_str())?;
        gravar(&definicoes(TERMINAL, None)?, "exec", programa)?;
        gio::Settings::sync();
    }
    Ok(())
}

/// Menu, comando `koala`, $TERMINAL e a opção dos Ficheiros.
fn integrar(programa: &str) -> io::Result<()> {
    if env::var_os("APPIMAGE").is_some() {
        crate::sistema::integrar_no_menu(programa)?;
    }
    let ligacao = comando(programa)?;
    fs::create_dir_all(ambiente().parent().unwrap())?;
    fs::write(ambiente(), format!("TERMINAL=\"{}\"\n", ligacao.display()))?;

    let texto = include_str!("ficheiros.py").replace("@PROGRAMA@", &format!("{programa:?}"))
        .replace("Abrir no Koala", crate::lingua::t("Abrir no Koala"));
    fs::create_dir_all(extensao().parent().unwrap())?;
    fs::write(extensao(), texto)
}

/// Tira o Ctrl+Alt+T a outros atalhos personalizados, guardando o valor.
fn libertar_outros(teclas: &gio::Settings) -> io::Result<()> {
    let mut estado: Estado =
        toml::from_str(&fs::read_to_string(ficheiro())?).map_err(io::Error::other)?;
    for caminho in teclas.strv("custom-keybindings").iter().map(|s| s.to_string()) {
        if caminho == CAMINHO || caminho == CAMINHO_ANTIGO {
            continue;
        }
        let d = definicoes(ATALHO, Some(&caminho))?;
        let tecla = d.string("binding").to_lowercase();
        let ocupa = ["<primary><alt>t", "<control><alt>t", "<ctrl><alt>t", "<alt><primary>t", "<alt><control>t"]
            .contains(&tecla.as_str());
        if ocupa {
            estado.anteriores.push(Anterior {
                esquema: ATALHO.into(),
                chave: "binding".into(),
                valor: d.user_value("binding").map(|v| v.print(true).to_string()),
                caminho: Some(caminho),
            });
            // Gravar o estado antes de mexer, para nunca perder o original.
            fs::write(ficheiro(), toml::to_string(&estado).map_err(io::Error::other)?)?;
            gravar(&d, "binding", "")?;
        }
    }
    Ok(())
}

pub fn repor() -> io::Result<()> {
    if !ativo() {
        return Ok(());
    }
    let estado: Estado = toml::from_str(&fs::read_to_string(ficheiro())?).map_err(io::Error::other)?;
    // Tira apenas o nosso atalho; os outros do utilizador ficam.
    let teclas = definicoes(TECLAS, None)?;
    let lista: Vec<String> = teclas
        .strv("custom-keybindings")
        .iter()
        .map(|s| s.to_string())
        .filter(|c| c != CAMINHO && c != CAMINHO_ANTIGO)
        .collect();
    gravar(&teclas, "custom-keybindings", lista)?;
    let atalho = definicoes(ATALHO, Some(CAMINHO))?;
    for chave in ["name", "command", "binding"] {
        atalho.reset(chave);
    }
    for a in estado.anteriores {
        let d = definicoes(&a.esquema, a.caminho.as_deref())?;
        match a.valor {
            Some(texto) => {
                let valor = glib::Variant::parse(None, &texto).map_err(io::Error::other)?;
                gravar(&d, &a.chave, valor)?;
            }
            None => d.reset(&a.chave),
        }
    }
    gio::Settings::sync();
    for nosso in [extensao(), ambiente()] {
        match fs::remove_file(nosso) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    fs::remove_file(ficheiro())
}
