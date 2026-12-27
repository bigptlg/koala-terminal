//! Configuração em ~/.config/koala/config.toml

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

/// Nome reservado para o terminal normal, sem isolamento.
pub const ANFITRIAO: &str = "anfitriao";

#[derive(Serialize, Deserialize, Clone)]
pub struct Contentor {
    pub nome: String,
    pub cor: String,
}

/// Cores escolhidas pelo utilizador, em "#rrggbb".
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Cores {
    pub texto: String,
    pub fundo: String,
    pub cursor: String,
    /// As 16 cores ANSI.
    pub paleta: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Pastas extra (relativas à pasta pessoal) a separar por contentor.
    pub isolar: Vec<String>,
    /// "escuro", "claro", "imagem", "vidro" ou "azul".
    pub tema: String,
    /// Opacidade do tema translúcido e vidro, de 0.2 a 1.0.
    pub opacidade: f64,
    /// Intensidade do desfoque no tema translúcido e vidro, de 0 (sem) a 100.
    pub desfoque: u32,
    /// Imagem a desfocar no translúcido; vazio usa o papel de parede.
    pub fundo: String,
    /// Tipo de letra e tamanho do terminal.
    pub fonte: String,
    /// Ampliação feita com Ctrl+ e Ctrl−, de 0.5 a 3.0.
    pub zoom: f64,
    /// Linhas de histórico do ecrã; -1 é sem limite.
    pub linhas: i64,
    /// "bloco", "barra" ou "sublinhado".
    pub cursor: String,
    pub cursor_pisca: bool,
    /// Repor os separadores da última vez.
    pub restaurar_sessao: bool,
    /// Avisar quando um comando com pelo menos estes segundos termina; 0 desliga.
    pub avisar_segundos: u64,
    /// Perguntar antes de colar mais de uma linha.
    pub avisar_colar: bool,
    /// "pt", "en", "es" ou "fr"; vazio segue o sistema.
    pub lingua: String,
    pub cores: Option<Cores>,
    /// Só os atalhos alterados; uma lista vazia desliga o atalho.
    pub atalhos: BTreeMap<String, Vec<String>>,
    #[serde(rename = "contentor")]
    pub contentores: Vec<Contentor>,
}

impl Default for Config {
    fn default() -> Self {
        let novo = |nome: &str, cor: &str| Contentor { nome: nome.into(), cor: cor.into() };
        Config {
            isolar: Vec::new(),
            tema: "escuro".into(),
            opacidade: 0.75,
            desfoque: 30,
            fundo: String::new(),
            fonte: "Monospace 11".into(),
            zoom: 1.0,
            linhas: 10_000,
            cursor: "bloco".into(),
            cursor_pisca: true,
            restaurar_sessao: true,
            avisar_segundos: 10,
            avisar_colar: true,
            lingua: String::new(),
            cores: None,
            atalhos: BTreeMap::new(),
            contentores: vec![novo("pessoal", "#37adff"), novo("trabalho", "#ff9f00")],
        }
    }
}

pub fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").expect("a variável HOME não está definida"))
}

fn ficheiro() -> PathBuf {
    home().join(".config/koala/config.toml")
}

impl Config {
    /// Lê a configuração; cria a predefinida na primeira execução.
    pub fn carregar() -> io::Result<Config> {
        match fs::read_to_string(ficheiro()) {
            Ok(texto) => {
                let config: Config = toml::from_str(&texto)
                    .map_err(|e| io::Error::other(format!("{}: {e}", ficheiro().display())))?;
                for c in &config.contentores {
                    validar(&c.nome)?;
                }
                Ok(config)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let config = Config::default();
                config.guardar()?;
                Ok(config)
            }
            Err(e) => Err(e),
        }
    }

    pub fn guardar(&self) -> io::Result<()> {
        let caminho = ficheiro();
        fs::create_dir_all(caminho.parent().unwrap())?;
        fs::write(caminho, toml::to_string_pretty(self).map_err(io::Error::other)?)
    }

    pub fn procurar(&self, nome: &str) -> Option<&Contentor> {
        self.contentores.iter().find(|c| c.nome == nome)
    }

    pub fn adicionar(&mut self, nome: &str, cor: &str) -> io::Result<()> {
        validar(nome)?;
        if self.procurar(nome).is_some() {
            return Err(io::Error::other(format!("o contentor '{nome}' já existe")));
        }
        self.contentores.push(Contentor { nome: nome.into(), cor: cor.into() });
        self.guardar()
    }
}

/// O nome vira uma pasta, por isso só aceitamos caracteres seguros.
pub fn validar(nome: &str) -> io::Result<()> {
    let ok = !nome.is_empty()
        && nome != ANFITRIAO
        && nome.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "nome inválido '{nome}': use letras sem acentos, números, '-' ou '_'"
        )))
    }
}
