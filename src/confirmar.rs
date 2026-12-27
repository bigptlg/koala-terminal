//! Pergunta antes de fechar, num cartão por cima dos terminais.

use gtk::prelude::*;
use gtk::{gdk, glib};
use std::{cell::RefCell, rc::Rc};

type Acao = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

pub struct Confirmar {
    /// A colocar por cima dos terminais, num `gtk::Overlay`.
    pub raiz: gtk::Box,
    titulo: gtk::Label,
    comandos: gtk::Box,
    cancelar: gtk::Button,
    texto: gtk::Label,
    fechar: gtk::Button,
    /// O que fica por trás não pode receber o teclado enquanto se pergunta.
    atras: gtk::Widget,
    sim: Acao,
}

impl Confirmar {
    pub fn perguntar(&self, titulo: &str, comandos: &[String], sim: impl FnOnce() + 'static) {
        self.mostrar(titulo, "Isto ainda está a correr e vai ser interrompido:", "Fechar", comandos, sim);
    }

    pub fn mostrar(
        &self,
        titulo: &str,
        mensagem: &str,
        botao: &str,
        comandos: &[String],
        sim: impl FnOnce() + 'static,
    ) {
        self.texto.set_text(crate::lingua::t(mensagem));
        self.fechar.set_label(crate::lingua::t(botao));
        self.titulo.set_text(titulo);
        while let Some(filho) = self.comandos.first_child() {
            self.comandos.remove(&filho);
        }
        for comando in comandos {
            let ficha = gtk::Label::new(Some(comando));
            ficha.add_css_class("comando");
            self.comandos.append(&ficha);
        }
        *self.sim.borrow_mut() = Some(Box::new(sim));
        self.atras.set_can_focus(false);
        self.raiz.set_visible(true);
        self.cancelar.grab_focus();
    }

    pub fn aberto(&self) -> bool {
        self.raiz.is_visible()
    }
}

/// `ao_cancelar` devolve o teclado ao terminal.
pub fn criar(atras: &impl IsA<gtk::Widget>, ao_cancelar: impl Fn() + 'static) -> Confirmar {
    let titulo = gtk::Label::builder().wrap(true).css_classes(["cabecalho"]).build();
    let texto = gtk::Label::new(None);
    texto.set_wrap(true);
    texto.set_max_width_chars(34);
    texto.set_justify(gtk::Justification::Center);
    texto.add_css_class("apagado");
    let comandos = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    comandos.set_halign(gtk::Align::Center);
    let cancelar = gtk::Button::builder().label(crate::lingua::t("Cancelar")).build();
    let mensagem = texto.clone();
    let fechar = gtk::Button::builder().label("Fechar").css_classes(["destruir"]).build();
    let botoes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    botoes.set_homogeneous(true);
    botoes.set_margin_top(4);
    botoes.append(&cancelar);
    botoes.append(&fechar);

    let cartao = gtk::Box::new(gtk::Orientation::Vertical, 12);
    cartao.add_css_class("dialogo");
    cartao.set_size_request(320, -1);
    cartao.set_halign(gtk::Align::Center);
    cartao.set_valign(gtk::Align::Center);
    cartao.set_hexpand(true);
    cartao.append(&titulo);
    cartao.append(&texto);
    cartao.append(&comandos);
    cartao.append(&botoes);
    let raiz = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    raiz.add_css_class("veu");
    raiz.set_visible(false);
    raiz.append(&cartao);

    let atras: gtk::Widget = atras.clone().upcast();
    let sim: Acao = Default::default();
    let esconder = {
        let (raiz, atras) = (raiz.downgrade(), atras.downgrade());
        move || {
            if let (Some(raiz), Some(atras)) = (raiz.upgrade(), atras.upgrade()) {
                raiz.set_visible(false);
                atras.set_can_focus(true);
            }
        }
    };
    let (e, s) = (esconder.clone(), sim.clone());
    cancelar.connect_clicked(move |_| {
        s.borrow_mut().take();
        e();
        ao_cancelar();
    });
    let botao = fechar.clone();
    let s = sim.clone();
    fechar.connect_clicked(move |_| {
        esconder();
        // Retirada antes de correr: pode fechar a janela inteira.
        let acao = s.borrow_mut().take();
        if let Some(acao) = acao {
            acao();
        }
    });
    let teclas = gtk::EventControllerKey::new();
    let c = cancelar.downgrade();
    teclas.connect_key_pressed(move |_, tecla, _, _| match c.upgrade() {
        Some(c) if tecla == gdk::Key::Escape => {
            c.emit_clicked();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    });
    raiz.add_controller(teclas);

    Confirmar { raiz, titulo, comandos, cancelar, texto: mensagem, fechar: botao, atras, sim }
}
