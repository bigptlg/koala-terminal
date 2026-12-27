//! Secções das Definições para cores, cursor, histórico e atalhos.

use crate::lingua::t as tr;
use crate::{atalhos, tema};
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::{cell::Cell, rc::Rc};

fn titulo(pai: &gtk::Box, texto: &str) -> gtk::Box {
    let label = gtk::Label::builder().label(texto).xalign(0.0).css_classes(["titulo"]).build();
    pai.append(&label);
    let cartao = gtk::Box::new(gtk::Orientation::Vertical, 8);
    cartao.add_css_class("cartao");
    pai.append(&cartao);
    cartao
}

fn linha(pai: &gtk::Box, nome: &str, controlo: &impl IsA<gtk::Widget>) {
    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    caixa.append(&gtk::Label::builder().label(nome).xalign(0.0).hexpand(true).build());
    caixa.append(controlo);
    pai.append(&caixa);
}

fn amostra(dica: &str) -> gtk::ColorDialogButton {
    let dialogo = gtk::ColorDialog::builder().title(dica).with_alpha(false).build();
    let botao = gtk::ColorDialogButton::new(Some(dialogo));
    botao.set_tooltip_text(Some(dica));
    botao
}

fn hex(c: gdk::RGBA) -> String {
    let n = |v: f32| (v * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", n(c.red()), n(c.green()), n(c.blue()))
}

fn cores(pai: &gtk::Box) {
    let cartao = titulo(pai, tr("Cores"));
    let ligado = gtk::Switch::builder()
        .active(tema::cores_proprias().is_some())
        .valign(gtk::Align::Center)
        .build();
    linha(&cartao, tr("Cores personalizadas"), &ligado);

    let grupo = gtk::Box::new(gtk::Orientation::Vertical, 8);
    cartao.append(&grupo);
    let principais: Vec<_> = [tr("Texto"), tr("Fundo"), tr("Cursor")]
        .into_iter()
        .map(|nome| {
            let b = amostra(nome);
            linha(&grupo, nome, &b);
            b
        })
        .collect();
    grupo.append(&gtk::Label::builder().label(tr("Paleta (normais e vivas)")).xalign(0.0).build());
    let grelha = gtk::Grid::builder().column_spacing(2).row_spacing(2).column_homogeneous(true).build();
    let paleta: Vec<_> = (0..16)
        .map(|i| {
            let b = amostra(&format!("{} {i}", tr("Cor")));
            b.add_css_class("cor-paleta");
            grelha.attach(&b, i % 4, i / 4, 1, 1);
            b
        })
        .collect();
    grupo.append(&grelha);
    let repor = gtk::Button::with_label(tr("Copiar as cores do tema"));
    grupo.append(&repor);

    let todas: Rc<Vec<gtk::ColorDialogButton>> = Rc::new(principais.into_iter().chain(paleta).collect());
    // Evita gravar enquanto somos nós a preencher os botões.
    let a_preencher = Rc::new(Cell::new(false));
    let preencher = {
        let (todas, a_preencher) = (todas.clone(), a_preencher.clone());
        move || {
            let c = tema::cores_proprias().unwrap_or_else(tema::cores_do_tema);
            a_preencher.set(true);
            for (b, h) in todas.iter().zip([&c.texto, &c.fundo, &c.cursor].into_iter().chain(&c.paleta)) {
                if let Ok(cor) = gdk::RGBA::parse(h.as_str()) {
                    b.set_rgba(&cor);
                }
            }
            a_preencher.set(false);
        }
    };
    preencher();
    grupo.set_visible(ligado.is_active());

    for (i, b) in todas.iter().enumerate() {
        let a_preencher = a_preencher.clone();
        b.connect_rgba_notify(move |b| {
            if a_preencher.get() {
                return;
            }
            let mut c = tema::cores_proprias().unwrap_or_else(tema::cores_do_tema);
            let valor = hex(b.rgba());
            match i {
                0 => c.texto = valor,
                1 => c.fundo = valor,
                2 => c.cursor = valor,
                _ => {
                    c.paleta.resize(16, "#808080".into());
                    c.paleta[i - 3] = valor;
                }
            }
            tema::definir_cores(Some(c));
        });
    }
    let p = preencher.clone();
    repor.connect_clicked(move |_| {
        tema::definir_cores(Some(tema::cores_do_tema()));
        p();
    });
    ligado.connect_active_notify(move |s| {
        tema::definir_cores(s.is_active().then(tema::cores_do_tema));
        grupo.set_visible(s.is_active());
        preencher();
    });
}

const LINHAS: [(&str, i64); 5] =
    [("1 000", 1_000), ("10 000", 10_000), ("50 000", 50_000), ("100 000", 100_000), ("Sem limite", -1)];
const CURSORES: [(&str, &str); 3] = [("Bloco", "bloco"), ("Barra", "barra"), ("Sublinhado", "sublinhado")];

fn terminal(pai: &gtk::Box) {
    let cartao = titulo(pai, tr("Terminal"));
    let historico = gtk::DropDown::from_strings(&LINHAS.map(|l| tr(l.0)));
    // Um valor escrito à mão no ficheiro fica sem nada selecionado, e não é alterado.
    let posicao = LINHAS.iter().position(|l| l.1 == tema::linhas());
    historico.set_selected(posicao.map_or(gtk::INVALID_LIST_POSITION, |p| p as u32));
    linha(&cartao, tr("Linhas de histórico"), &historico);
    historico.connect_selected_notify(|d| {
        if let Some(l) = LINHAS.get(d.selected() as usize) {
            tema::definir_linhas(l.1);
        }
    });

    let cursor = gtk::DropDown::from_strings(&CURSORES.map(|c| tr(c.0)));
    let (forma, pisca) = tema::cursor();
    cursor.set_selected(CURSORES.iter().position(|c| c.1 == forma).unwrap_or(0) as u32);
    linha(&cartao, tr("Cursor"), &cursor);
    let piscar = gtk::Switch::builder().active(pisca).valign(gtk::Align::Center).build();
    linha(&cartao, tr("Cursor a piscar"), &piscar);
    let p = piscar.downgrade();
    cursor.connect_selected_notify(move |d| {
        if let (Some(c), Some(p)) = (CURSORES.get(d.selected() as usize), p.upgrade()) {
            tema::definir_cursor(c.1, p.is_active());
        }
    });
    piscar.connect_active_notify(move |s| tema::definir_cursor(&tema::cursor().0, s.is_active()));
}

fn secao_atalhos(pai: &gtk::Box) {
    let cartao = titulo(pai, tr("Atalhos"));
    let ajuda = gtk::Label::builder()
        .label(tr("Clique e carregue nas teclas. Esc cancela, Backspace remove."))
        .wrap(true)
        .max_width_chars(34)
        .xalign(0.0)
        .css_classes(["apagado"])
        .build();
    cartao.append(&ajuda);
    let botoes: Rc<Vec<(atalhos::Acao, gtk::Button)>> = Rc::new(
        atalhos::TABELA
            .iter()
            .map(|e| {
                let b = gtk::Button::new();
                linha(&cartao, tr(e.2), &b);
                (e.0, b)
            })
            .collect(),
    );
    let fracos: Vec<_> = botoes.iter().map(|(a, b)| (*a, b.downgrade())).collect();
    let atualizar: Rc<dyn Fn()> = Rc::new(move || {
        for (a, b) in &fracos {
            if let Some(b) = b.upgrade() {
                let r = atalhos::rotulo(*a);
                b.set_label(if r.is_empty() { "—" } else { &r });
            }
        }
    });
    atualizar();
    for (acao, botao) in botoes.iter() {
        let (acao, atualizar) = (*acao, atualizar.clone());
        botao.connect_clicked(move |b| {
            let atualizar = atualizar.clone();
            atalhos::capturar(acao, move || atualizar());
            b.set_label(tr("Carregue…"));
        });
    }
    let repor = gtk::Button::with_label(tr("Repor os atalhos"));
    cartao.append(&repor);
    let a = atualizar.clone();
    repor.connect_clicked(move |_| {
        atalhos::cancelar_captura();
        atalhos::repor();
        a();
    });
    // Outra janela pode ter mudado os atalhos.
    cartao.connect_map(move |_| {
        let atualizar = atualizar.clone();
        glib::idle_add_local_once(move || atualizar());
    });
}

pub fn juntar(pai: &gtk::Box) {
    cores(pai);
    terminal(pai);
    secao_atalhos(pai);
}
