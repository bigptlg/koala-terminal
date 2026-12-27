//! «Localizar»: barra flutuante sobre o terminal que procura no histórico do separador atual.

use crate::lingua::t as tr;
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::rc::Rc;
use vte::prelude::*;

// Valores das opções do PCRE2; o VTE exige sempre MULTILINE na pesquisa.
const PCRE2_CASELESS: u32 = 0x0000_0008;
const PCRE2_MULTILINE: u32 = 0x0000_0400;

type Terminal = Rc<dyn Fn() -> Option<vte::Terminal>>;

pub struct Localizar {
    /// A colocar por cima do terminal, num `gtk::Overlay`.
    pub raiz: gtk::Revealer,
    entrada: gtk::Text,
    terminal: Terminal,
    procurar: Rc<dyn Fn(bool, bool)>,
}

impl Localizar {
    /// Mostra a barra, com o cursor na caixa de texto.
    pub fn mostrar(&self) {
        self.raiz.set_visible(true);
        self.raiz.set_reveal_child(true);
        self.entrada.grab_focus();
        self.entrada.select_region(0, -1);
        if !self.entrada.text().is_empty() {
            (self.procurar)(true, true);
        }
    }

    pub fn fechar(&self) {
        fechar(&self.raiz, &self.terminal);
    }

    pub fn aberta(&self) -> bool {
        self.raiz.reveals_child()
    }
}

fn fechar(raiz: &gtk::Revealer, terminal: &Terminal) {
    raiz.set_reveal_child(false);
    raiz.set_visible(false);
    if let Some(t) = terminal() {
        t.search_set_regex(None, 0);
        t.unselect_all();
        t.grab_focus();
    }
}

fn botao(icone: &str, dica: &str) -> gtk::Button {
    gtk::Button::builder()
        .icon_name(icone)
        .tooltip_text(dica)
        .has_frame(false)
        .css_classes(["redondo"])
        .build()
}

fn opcao(texto: &str, dica: &str, ativa: bool) -> gtk::ToggleButton {
    gtk::ToggleButton::builder()
        .label(texto)
        .tooltip_text(dica)
        .active(ativa)
        .has_frame(false)
        .css_classes(["ficha"])
        .build()
}

/// Cria a barra (escondida). `terminal` devolve o terminal onde procurar.
pub fn criar(terminal: impl Fn() -> Option<vte::Terminal> + 'static) -> Localizar {
    let terminal: Terminal = Rc::new(terminal);
    let lupa = gtk::Image::from_icon_name("system-search-symbolic");
    lupa.add_css_class("apagado");
    let entrada = gtk::Text::builder()
        .placeholder_text(tr("Procurar no histórico"))
        .hexpand(true)
        .width_chars(22)
        .max_width_chars(22)
        .build();
    let estado = gtk::Label::new(None);
    estado.add_css_class("apagado");
    let anterior = botao("go-up-symbolic", tr("Ocorrência anterior (Enter)"));
    let seguinte = botao("go-down-symbolic", tr("Ocorrência seguinte (Shift+Enter)"));
    let sair = botao("window-close-symbolic", tr("Fechar (Esc)"));

    let campo = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    campo.add_css_class("campo");
    campo.append(&lupa);
    campo.append(&entrada);
    campo.append(&estado);

    let cima = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    cima.append(&campo);
    cima.append(&anterior);
    cima.append(&seguinte);
    cima.append(&sair);

    let maiusculas = opcao("Aa", tr("Distinguir maiúsculas"), false);
    let palavra = opcao(tr("Palavra"), tr("Só palavra completa"), false);
    let regex = opcao(".*", "Expressão regular", false);
    let circular = opcao(tr("↻ Dar a volta"), tr("Ao chegar ao fim do histórico, continuar do outro lado"), true);
    let baixo = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    for o in [&maiusculas, &palavra, &regex, &circular] {
        baixo.append(o);
    }

    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caixa.add_css_class("flutuante");
    caixa.append(&cima);
    caixa.append(&baixo);
    let raiz = gtk::Revealer::builder()
        .child(&caixa)
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(48)
        .margin_end(14)
        .visible(false)
        .build();

    // `recomecar` volta ao fim do histórico: usado quando muda o que se procura.
    let procurar: Rc<dyn Fn(bool, bool)> = {
        let terminal = terminal.clone();
        let (entrada, estado) = (entrada.downgrade(), estado.downgrade());
        let campo = campo.downgrade();
        let (maiusculas, palavra) = (maiusculas.downgrade(), palavra.downgrade());
        let (regex, circular) = (regex.downgrade(), circular.downgrade());
        Rc::new(move |para_cima: bool, recomecar: bool| {
            let (Some(entrada), Some(estado), Some(campo), Some(t)) =
                (entrada.upgrade(), estado.upgrade(), campo.upgrade(), terminal())
            else {
                return;
            };
            let marcada = |c: &glib::WeakRef<gtk::ToggleButton>| {
                c.upgrade().is_some_and(|c| c.is_active())
            };
            let avisar = |aviso: &str| {
                estado.set_text(aviso);
                if aviso.is_empty() {
                    campo.remove_css_class("erro");
                } else {
                    campo.add_css_class("erro");
                }
            };
            avisar("");
            if recomecar {
                t.unselect_all();
            }
            let texto = entrada.text();
            if texto.is_empty() {
                t.search_set_regex(None, 0);
                return;
            }
            let mut padrao = if marcada(&regex) {
                texto.to_string()
            } else {
                glib::Regex::escape_string(&texto).to_string()
            };
            if marcada(&palavra) {
                // Em vez de \b, que falha em termos como «-la».
                padrao = format!(r"(?<!\w)(?:{padrao})(?!\w)");
            }
            let mut opcoes = PCRE2_MULTILINE;
            if !marcada(&maiusculas) {
                opcoes |= PCRE2_CASELESS;
            }
            let Ok(compilada) = vte::Regex::for_search(&padrao, opcoes) else {
                // Expressão regular inválida (ou ainda a meio de ser escrita).
                avisar("inválida");
                t.search_set_regex(None, 0);
                return;
            };
            t.search_set_regex(Some(&compilada), 0);
            t.search_set_wrap_around(marcada(&circular));
            let achou = if para_cima {
                t.search_find_previous()
            } else {
                t.search_find_next()
            };
            if !achou {
                avisar(tr("sem resultados"));
            }
        })
    };

    let p = procurar.clone();
    entrada.connect_changed(move |_| p(true, true));
    for o in [&maiusculas, &palavra, &regex] {
        let p = procurar.clone();
        o.connect_toggled(move |_| p(true, true));
    }
    let p = procurar.clone();
    anterior.connect_clicked(move |_| p(true, false));
    let p = procurar.clone();
    seguinte.connect_clicked(move |_| p(false, false));
    let (r, t) = (raiz.downgrade(), terminal.clone());
    sair.connect_clicked(move |_| {
        if let Some(r) = r.upgrade() {
            fechar(&r, &t);
        }
    });

    let teclas = gtk::EventControllerKey::new();
    teclas.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (r, e) = (raiz.downgrade(), entrada.downgrade());
    let (p, t) = (procurar.clone(), terminal.clone());
    teclas.connect_key_pressed(move |_, tecla, _, estado| {
        let na_entrada = e.upgrade().is_some_and(|e| e.has_focus());
        match tecla {
            gdk::Key::Escape => {
                if let Some(r) = r.upgrade() {
                    fechar(&r, &t);
                }
            }
            gdk::Key::Return | gdk::Key::KP_Enter if na_entrada => {
                p(!estado.contains(gdk::ModifierType::SHIFT_MASK), false);
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    raiz.add_controller(teclas);

    Localizar { raiz, entrada, terminal, procurar }
}
