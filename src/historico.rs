//! «Histórico»: painel com os comandos já escritos no contentor do separador atual.
//! Clicar num comando escreve-o no terminal, sem o executar.

use crate::lingua::t as tr;
use crate::config::{home, ANFITRIAO};
use crate::{contentor, processo};
use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use std::{cell::RefCell, collections::HashSet, fs, path::PathBuf, rc::Rc};
use vte::prelude::*;

const MAXIMO: usize = 500;

/// O terminal atual e o nome do seu contentor.
type Atual = Rc<dyn Fn() -> Option<(vte::Terminal, String)>>;

pub struct Historico {
    /// A colocar por cima do terminal, num `gtk::Overlay`.
    pub raiz: gtk::Revealer,
    entrada: gtk::SearchEntry,
    lista: gtk::Box,
    aviso: gtk::Label,
    comandos: RefCell<Vec<String>>,
    atual: Atual,
}

impl Historico {
    pub fn mostrar(self: &Rc<Self>) {
        let Some((_, nome)) = (self.atual)() else { return };
        let texto = fs::read(ficheiro(&nome)).unwrap_or_default();
        *self.comandos.borrow_mut() = ler(&String::from_utf8_lossy(&texto));
        self.entrada.set_text("");
        self.filtrar();
        self.raiz.set_visible(true);
        self.raiz.set_reveal_child(true);
        self.entrada.grab_focus();
    }

    pub fn fechar(&self) {
        self.raiz.set_reveal_child(false);
        self.raiz.set_visible(false);
        if let Some((t, _)) = (self.atual)() {
            t.grab_focus();
        }
    }

    pub fn aberto(&self) -> bool {
        self.raiz.reveals_child()
    }

    /// Escreve o comando na linha atual, para rever antes de carregar em Enter.
    fn escrever(&self, comando: &str) {
        let Some((t, _)) = (self.atual)() else { return };
        // Com um programa a correr, o texto iria parar a esse programa.
        if processo::comando_ativo(&t, &contentor::shell()).is_some() {
            self.aviso.set_text(tr("Há um programa a correr neste separador."));
            self.aviso.set_visible(true);
            return;
        }
        self.fechar();
        t.paste_text(comando);
    }

    fn filtrar(self: &Rc<Self>) {
        while let Some(filho) = self.lista.first_child() {
            self.lista.remove(&filho);
        }
        let procura = self.entrada.text().to_lowercase();
        let comandos = self.comandos.borrow();
        let mut algum = false;
        for c in comandos.iter().filter(|c| c.to_lowercase().contains(&procura)) {
            algum = true;
            let rotulo = gtk::Label::builder()
                .label(c)
                .xalign(0.0)
                .ellipsize(pango::EllipsizeMode::End)
                .max_width_chars(48)
                .css_classes(["monospace"])
                .build();
            let botao = gtk::Button::builder()
                .child(&rotulo)
                .has_frame(false)
                .tooltip_text(c)
                .build();
            let (fraco, comando) = (Rc::downgrade(self), c.clone());
            botao.connect_clicked(move |_| {
                if let Some(h) = fraco.upgrade() {
                    h.escrever(&comando);
                }
            });
            self.lista.append(&botao);
        }
        self.aviso.set_text(if comandos.is_empty() { tr("Ainda não há comandos.") } else { tr("Sem resultados.") });
        self.aviso.set_visible(!algum);
    }

    /// O primeiro comando da lista filtrada (para o Enter).
    fn primeiro(&self) -> Option<String> {
        let botao = self.lista.first_child()?.downcast::<gtk::Button>().ok()?;
        botao.tooltip_text().map(Into::into)
    }
}

fn ficheiro(nome: &str) -> PathBuf {
    if nome == ANFITRIAO {
        home().join(".bash_history")
    } else {
        contentor::pasta(nome).join(".bash_history")
    }
}

/// Do mais recente para o mais antigo, sem repetidos nem caracteres de controlo
/// (uma mudança de linha escondida executaria o comando ao colar).
fn ler(texto: &str) -> Vec<String> {
    let mut vistos = HashSet::new();
    texto
        .lines()
        .rev()
        // Com HISTTIMEFORMAT o bash grava «#1700000000» antes de cada comando.
        .filter(|l| !l.strip_prefix('#').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
        .map(|l| l.replace('\t', " ").chars().filter(|c| !c.is_control()).collect::<String>())
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && vistos.insert(l.clone()))
        .take(MAXIMO)
        .collect()
}

pub fn criar(atual: impl Fn() -> Option<(vte::Terminal, String)> + 'static) -> Rc<Historico> {
    let entrada = gtk::SearchEntry::builder()
        .placeholder_text(tr("Procurar comando"))
        .hexpand(true)
        .build();
    let sair = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .tooltip_text(tr("Fechar (Esc)"))
        .has_frame(false)
        .build();
    let cima = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    cima.append(&entrada);
    cima.append(&sair);

    let lista = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let rolar = gtk::ScrolledWindow::builder()
        .child(&lista)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(320)
        .build();
    let aviso = gtk::Label::builder().xalign(0.0).visible(false).build();

    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caixa.add_css_class("flutuante");
    caixa.set_size_request(420, -1);
    caixa.append(&cima);
    caixa.append(&aviso);
    caixa.append(&rolar);
    let raiz = gtk::Revealer::builder()
        .child(&caixa)
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(48)
        .margin_end(14)
        .visible(false)
        .build();

    let historico = Rc::new(Historico {
        raiz: raiz.clone(),
        entrada: entrada.clone(),
        lista: lista.clone(),
        aviso,
        comandos: Default::default(),
        atual: Rc::new(atual),
    });

    let fraco = Rc::downgrade(&historico);
    entrada.connect_changed(move |_| {
        if let Some(h) = fraco.upgrade() {
            h.filtrar();
        }
    });
    let fraco = Rc::downgrade(&historico);
    entrada.connect_activate(move |_| {
        if let Some(h) = fraco.upgrade() {
            if let Some(c) = h.primeiro() {
                h.escrever(&c);
            }
        }
    });
    let fraco = Rc::downgrade(&historico);
    sair.connect_clicked(move |_| {
        if let Some(h) = fraco.upgrade() {
            h.fechar();
        }
    });
    let teclas = gtk::EventControllerKey::new();
    teclas.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fraco = Rc::downgrade(&historico);
    teclas.connect_key_pressed(move |_, tecla, _, _| match (tecla, fraco.upgrade()) {
        (gdk::Key::Escape, Some(h)) => {
            h.fechar();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    });
    raiz.add_controller(teclas);

    historico
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mais_recentes_primeiro_sem_repetidos_e_sem_controlos() {
        let texto = "ls\n#1700000000\ngit status\nls\n\necho a\rrm x\n# nota\n";
        assert_eq!(ler(texto), ["# nota", "echo arm x", "ls", "git status"]);
    }
}
