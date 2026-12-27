//! O Wayland não deixa uma aplicação desfocar o que está por trás dela. No GNOME
//! quem o faz é a extensão Blur my Shell; aqui só ajustamos as definições dela.

use gtk::{gio, glib, prelude::*};
use std::{collections::HashMap, path::PathBuf};

const UUID: &str = "blur-my-shell@aunetx";
const ESQUEMA: &str = "org.gnome.shell.extensions.blur-my-shell";
const APP_ID: &str = "ao.caixas.Terminal";
const PIPELINE: &str = "pipeline_caixas";

#[derive(PartialEq)]
pub enum Estado {
    Pronto,
    Desativada,
    Ausente,
}

/// Procura um esquema GSettings na pasta da extensão e depois no sistema.
fn abrir(id: &str) -> Option<gio::Settings> {
    let pastas = [
        glib::user_data_dir().join("gnome-shell/extensions").join(UUID),
        PathBuf::from("/usr/share/gnome-shell/extensions").join(UUID),
    ];
    let sistema = gio::SettingsSchemaSource::default();
    let esquema = pastas
        .iter()
        .filter_map(|p| {
            gio::SettingsSchemaSource::from_directory(p.join("schemas"), sistema.as_ref(), false).ok()
        })
        .find_map(|fonte| fonte.lookup(id, false))
        .or_else(|| sistema.as_ref()?.lookup(id, true))?;
    Some(gio::Settings::new_full(&esquema, None::<&gio::SettingsBackend>, None))
}

pub fn estado() -> Estado {
    if abrir(&format!("{ESQUEMA}.applications")).is_none() {
        return Estado::Ausente;
    }
    let ativa = gio::SettingsSchemaSource::default()
        .and_then(|s| s.lookup("org.gnome.shell", true))
        .map(|_| gio::Settings::new("org.gnome.shell"))
        .is_some_and(|s| {
            s.strv("enabled-extensions").iter().any(|e| e == UUID)
                && !s.boolean("disable-user-extensions")
        });
    if ativa { Estado::Pronto } else { Estado::Desativada }
}

fn tem(s: &gio::Settings, chave: &str) -> bool {
    s.settings_schema().is_some_and(|e| e.has_key(chave))
}

/// Troca o número que segue `'nome': <` no texto de um GVariant.
fn trocar(texto: &str, nome: &str, valor: &str) -> String {
    let marca = format!("'{nome}': <");
    let mut partes = texto.split(&marca);
    let mut saida = partes.next().unwrap_or_default().to_string();
    for parte in partes {
        let fim = parte.find('>').unwrap_or(0);
        saida.push_str(&marca);
        saida.push_str(valor);
        saida.push_str(&parte[fim..]);
    }
    saida
}

/// Cria um "pipeline" só do Caixas, para não mexer no desfoque do painel.
fn gravar_pipeline(geral: &gio::Settings, raio: u32) -> Option<()> {
    type Pipelines = HashMap<String, HashMap<String, glib::Variant>>;
    let mut todos: Pipelines = geral.value("pipelines").get()?;
    let mut nosso = todos.get("pipeline_default")?.clone();
    let efeitos = nosso.get("effects")?;
    let mut texto = efeitos.print(true).to_string();
    for nome in ["radius", "unscaled_radius"] {
        texto = trocar(&texto, nome, &raio.to_string());
    }
    texto = trocar(&texto, "brightness", "1.0");
    let novos = glib::Variant::parse(Some(efeitos.type_()), &texto).ok()?;
    nosso.insert("effects".into(), novos);
    nosso.insert("name".into(), "Caixas".to_variant());
    todos.insert(PIPELINE.into(), nosso);
    geral.set_value("pipelines", &todos.to_variant()).ok()
}

/// `raio` 0 retira o Caixas da lista de janelas desfocadas.
pub fn aplicar(raio: u32) {
    let Some(apps) = abrir(&format!("{ESQUEMA}.applications")) else { return };
    let mut lista: Vec<String> = apps.strv("whitelist").iter().map(|s| s.to_string()).collect();
    let presente = lista.iter().any(|a| a == APP_ID);
    let gravar_lista = |lista: &[String]| {
        let lista: Vec<&str> = lista.iter().map(String::as_str).collect();
        let _ = apps.set_strv("whitelist", lista);
    };

    if raio == 0 {
        if presente {
            lista.retain(|a| a != APP_ID);
            gravar_lista(&lista);
        }
        return;
    }

    let pipeline = abrir(ESQUEMA)
        .filter(|g| tem(g, "pipelines"))
        .and_then(|g| gravar_pipeline(&g, raio));
    if pipeline.is_some() && tem(&apps, "pipeline") {
        let _ = apps.set_string("pipeline", PIPELINE);
        if tem(&apps, "pipeline-auto-mode") {
            let _ = apps.set_boolean("pipeline-auto-mode", false);
        }
    } else if tem(&apps, "sigma") {
        // Versões antigas da extensão.
        let _ = apps.set_boolean("customize", true);
        let _ = apps.set_int("sigma", raio as i32);
    }

    for (chave, valor) in [("blur", true), ("static-blur", false), ("dynamic-opacity", false)] {
        if tem(&apps, chave) {
            let _ = apps.set_boolean(chave, valor);
        }
    }
    // A transparência é a nossa; o texto fica totalmente nítido.
    if tem(&apps, "opacity") {
        let _ = apps.set_int("opacity", 255);
    }
    if !presente {
        lista.push(APP_ID.into());
        gravar_lista(&lista);
    }
}
