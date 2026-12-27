//! Memória do que foi fechado, para o poder reabrir (também depois de sair do Koala).

use crate::contentor;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const MAXIMO: usize = 10;

/// Um painel: folha (com pasta) ou divisão (com dois filhos).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Painel {
    pub pasta: Option<PathBuf>,
    pub vertical: bool,
    pub filhos: Vec<Painel>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Separador {
    pub contentor: String,
    pub pasta: Option<PathBuf>,
    /// Nome dado pelo utilizador ao separador.
    #[serde(default)]
    pub titulo: Option<String>,
    /// Só quando o separador está dividido.
    #[serde(default)]
    pub paineis: Option<Painel>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Fechado {
    pub janela: bool,
    pub separadores: Vec<Separador>,
}

#[derive(Serialize, Deserialize, Default)]
struct Historico {
    #[serde(default)]
    lista: Vec<Fechado>,
}

// Ao lado dos contentores, que por dentro não veem esta pasta.
fn ficheiro() -> PathBuf {
    contentor::pasta(".fechados.toml")
}

fn ler() -> Historico {
    fs::read_to_string(ficheiro())
        .ok()
        .and_then(|texto| toml::from_str(&texto).ok())
        .unwrap_or_default()
}

fn gravar(historico: &Historico) {
    let caminho = ficheiro();
    let resultado = fs::create_dir_all(caminho.parent().unwrap()).and_then(|()| {
        let texto = toml::to_string(historico).map_err(std::io::Error::other)?;
        fs::write(&caminho, texto)
    });
    if let Err(e) = resultado {
        eprintln!("koala: não foi possível guardar o histórico: {e}");
    }
}

pub fn guardar(fechado: Fechado) {
    let mut historico = ler();
    historico.lista.push(fechado);
    let excesso = historico.lista.len().saturating_sub(MAXIMO);
    historico.lista.drain(..excesso);
    gravar(&historico);
}

/// O próximo a reabrir, sem o retirar.
pub fn ultimo() -> Option<Fechado> {
    ler().lista.pop()
}

pub fn tirar() -> Option<Fechado> {
    let mut historico = ler();
    let fechado = historico.lista.pop()?;
    gravar(&historico);
    Some(fechado)
}
