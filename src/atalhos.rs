//! Atalhos de teclado configuráveis, guardados em `[atalhos]` no config.toml.

use crate::config::Config;
use gtk::{gdk, glib};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Acao {
    NovoSeparador, NovaJanela, Reabrir, Fechar, Renomear, Seguinte, Anterior,
    Copiar, Colar, Tudo, ApagarPalavra, Localizar, Historico,
    DividirLado, DividirBaixo, Esquerda, Direita, Cima, Baixo,
    Ampliar, Reduzir, TamanhoNormal, EcraInteiro, Tema, Definicoes,
}

/// Ação, chave no ficheiro, nome no ecrã e teclas de origem.
pub type Entrada = (Acao, &'static str, &'static str, &'static [&'static str]);

pub const TABELA: &[Entrada] = &[
    (Acao::NovoSeparador, "novo-separador", "Novo separador", &["<Control>t"]),
    (Acao::NovaJanela, "nova-janela", "Nova janela", &["<Control>n", "<Control><Shift>n"]),
    (Acao::Reabrir, "reabrir", "Reabrir o fechado", &["<Control><Shift>t"]),
    (Acao::Fechar, "fechar", "Fechar separador", &["<Control>w", "<Control><Shift>w"]),
    (Acao::Renomear, "renomear", "Renomear separador", &["<Control><Shift>r"]),
    (Acao::Seguinte, "seguinte", "Separador seguinte", &["<Control>Tab", "<Control>Page_Down"]),
    (Acao::Anterior, "anterior", "Separador anterior", &["<Control><Shift>Tab", "<Control>Page_Up"]),
    (Acao::Copiar, "copiar", "Copiar", &["<Control><Shift>c"]),
    (Acao::Colar, "colar", "Colar", &["<Control><Shift>v"]),
    (Acao::Tudo, "selecionar-tudo", "Selecionar tudo", &["<Control><Shift>a"]),
    (Acao::ApagarPalavra, "apagar-palavra", "Apagar palavra", &["<Control>BackSpace"]),
    (Acao::Localizar, "localizar", "Localizar", &["<Control><Shift>f"]),
    (Acao::Historico, "historico", "Ver histórico", &["<Control><Shift>h"]),
    (Acao::DividirLado, "dividir-lado", "Dividir lado a lado", &["<Control><Shift>e"]),
    (Acao::DividirBaixo, "dividir-baixo", "Dividir em cima e baixo", &["<Control><Shift>o"]),
    (Acao::Esquerda, "painel-esquerda", "Painel à esquerda", &["<Control><Shift>Left"]),
    (Acao::Direita, "painel-direita", "Painel à direita", &["<Control><Shift>Right"]),
    (Acao::Cima, "painel-cima", "Painel de cima", &["<Control><Shift>Up"]),
    (Acao::Baixo, "painel-baixo", "Painel de baixo", &["<Control><Shift>Down"]),
    (Acao::Ampliar, "ampliar", "Ampliar", &["<Control>plus", "<Control><Shift>plus", "<Control>equal", "<Control>KP_Add"]),
    (Acao::Reduzir, "reduzir", "Reduzir", &["<Control>minus", "<Control><Shift>minus", "<Control>KP_Subtract"]),
    (Acao::TamanhoNormal, "tamanho-normal", "Tamanho normal", &["<Control>0", "<Control>KP_0"]),
    (Acao::EcraInteiro, "ecra-inteiro", "Ecrã inteiro", &["F11"]),
    (Acao::Tema, "tema-seguinte", "Tema seguinte", &["<Control><Shift>m"]),
    (Acao::Definicoes, "definicoes", "Definições", &["<Control>comma"]),
];

type Mapa = BTreeMap<String, Vec<String>>;

thread_local! {
    static PROPRIOS: RefCell<Mapa> = const { RefCell::new(BTreeMap::new()) };
    static CAPTURA: RefCell<Option<Rc<dyn Fn(Option<String>)>>> = const { RefCell::new(None) };
}

pub fn iniciar(config: &Config) {
    PROPRIOS.set(config.atalhos.clone());
}

fn entrada(acao: Acao) -> &'static Entrada {
    TABELA.iter().find(|e| e.0 == acao).expect("todas as ações estão na tabela")
}

fn teclas(proprios: &Mapa, e: &Entrada) -> Vec<String> {
    proprios.get(e.1).cloned().unwrap_or_else(|| e.3.iter().map(|s| s.to_string()).collect())
}

fn normalizar(tecla: gdk::Key, estado: gdk::ModifierType) -> (gdk::Key, gdk::ModifierType) {
    use gdk::ModifierType as M;
    let tecla = if tecla == gdk::Key::ISO_Left_Tab { gdk::Key::Tab } else { tecla.to_lower() };
    (tecla, estado & (M::CONTROL_MASK | M::SHIFT_MASK | M::ALT_MASK | M::SUPER_MASK))
}

/// A ação ligada a esta combinação, se houver.
pub fn procurar(tecla: gdk::Key, estado: gdk::ModifierType) -> Option<Acao> {
    let premida = normalizar(tecla, estado);
    PROPRIOS.with_borrow(|p| {
        TABELA
            .iter()
            .find(|e| {
                teclas(p, e).iter().any(|a| {
                    gtk::accelerator_parse(a).is_some_and(|(k, m)| normalizar(k, m) == premida)
                })
            })
            .map(|e| e.0)
    })
}

/// Texto do primeiro atalho, por exemplo «Ctrl+Shift+H»; vazio se não houver.
pub fn rotulo(acao: Acao) -> String {
    PROPRIOS
        .with_borrow(|p| teclas(p, entrada(acao)).first().and_then(|a| gtk::accelerator_parse(a)))
        .map(|(k, m)| gtk::accelerator_get_label(k, m).to_string())
        .unwrap_or_default()
}

/// Dá a `acao` esta combinação (`None`: sem atalho), tirando-a a quem a tivesse.
fn atribuir(proprios: &mut Mapa, acao: Acao, nova: Option<&str>) {
    if let Some(nova) = nova {
        for e in TABELA.iter().filter(|e| e.0 != acao) {
            let antes = teclas(proprios, e);
            let depois: Vec<String> = antes.iter().filter(|a| *a != nova).cloned().collect();
            if depois.len() != antes.len() {
                proprios.insert(e.1.into(), depois);
            }
        }
    }
    proprios.insert(entrada(acao).1.into(), nova.into_iter().map(String::from).collect());
}

fn gravar() {
    let proprios = PROPRIOS.with_borrow(Clone::clone);
    let resultado = Config::carregar().and_then(|mut c| {
        c.atalhos = proprios;
        c.guardar()
    });
    if let Err(e) = resultado {
        eprintln!("koala: não foi possível guardar os atalhos: {e}");
    }
}

pub fn repor() {
    PROPRIOS.set(Mapa::new());
    gravar();
}

/// A próxima combinação vai para `acao`; `feito` é chamado no fim.
pub fn capturar(acao: Acao, feito: impl Fn() + 'static) {
    cancelar_captura();
    let feito = Rc::new(feito);
    CAPTURA.set(Some(Rc::new(move |nova: Option<String>| {
        // `Some("")` apaga o atalho; `None` cancela.
        if let Some(nova) = nova {
            PROPRIOS.with_borrow_mut(|p| {
                atribuir(p, acao, Some(nova.as_str()).filter(|n| !n.is_empty()))
            });
            gravar();
        }
        feito();
    })));
}

pub fn cancelar_captura() {
    if let Some(fim) = CAPTURA.take() {
        fim(None);
    }
}

/// Chamado pela janela antes dos atalhos; `true` se a tecla era para a captura.
pub fn tratar_captura(tecla: gdk::Key, estado: gdk::ModifierType) -> bool {
    if CAPTURA.with_borrow(Option::is_none) {
        return false;
    }
    let (tecla, mods) = normalizar(tecla, estado);
    // Carregar só em Ctrl, Shift, etc. ainda não é uma combinação.
    let nome = tecla.name().map(|n| n.to_string()).unwrap_or_default();
    if ["Control", "Shift", "Alt", "Super", "Meta", "ISO_Level3"].iter().any(|m| nome.starts_with(m)) {
        return true;
    }
    let nova = if tecla == gdk::Key::Escape && mods.is_empty() {
        None
    } else if tecla == gdk::Key::BackSpace && mods.is_empty() {
        Some(String::new())
    } else {
        let funcao = nome.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
        let com_modificador = mods.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK);
        // Uma letra sozinha deixaria de poder ser escrita no terminal.
        if !funcao && !com_modificador {
            return true;
        }
        Some(gtk::accelerator_name(tecla, mods).to_string())
    };
    if let Some(fim) = CAPTURA.take() {
        glib::idle_add_local_once(move || fim(nova));
    }
    true
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn um_atalho_so_pertence_a_uma_acao() {
        let mut p = Mapa::new();
        atribuir(&mut p, Acao::Historico, Some("<Control>t"));
        assert_eq!(teclas(&p, entrada(Acao::Historico)), ["<Control>t"]);
        assert!(teclas(&p, entrada(Acao::NovoSeparador)).is_empty());
        atribuir(&mut p, Acao::Historico, None);
        assert!(teclas(&p, entrada(Acao::Historico)).is_empty());
    }
}
