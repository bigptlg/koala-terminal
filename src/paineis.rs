//! Cada separador é uma árvore de painéis. A folha é um terminal com a sua barra
//! de deslocamento; os ramos são `gtk::Paned`.

use crate::fechados::Painel;
use crate::processo;
use gtk::prelude::*;
use gtk::{glib, graphene};

const ATIVO: &str = "painel-ativo";

pub fn folha(t: &vte::Terminal) -> gtk::Box {
    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    caixa.add_css_class("folha");
    caixa.set_hexpand(true);
    caixa.set_vexpand(true);
    let barra = gtk::Scrollbar::new(gtk::Orientation::Vertical, t.vadjustment().as_ref());
    caixa.append(t);
    caixa.append(&barra);

    let foco = gtk::EventControllerFocus::new();
    let fraco = caixa.downgrade();
    foco.connect_enter(move |_| {
        let Some(folha) = fraco.upgrade() else { return };
        if let Some(pagina) = pagina_de(folha.upcast_ref()) {
            for t in terminais(&pagina) {
                if let Some(p) = t.parent() {
                    p.remove_css_class(ATIVO);
                }
            }
        }
        folha.add_css_class(ATIVO);
    });
    t.add_controller(foco);
    caixa
}

/// A página do separador (marcada com a classe «pagina») que contém o elemento.
pub fn pagina_de(w: &gtk::Widget) -> Option<gtk::Box> {
    let mut atual = Some(w.clone());
    while let Some(w) = atual {
        if w.has_css_class("pagina") {
            return w.downcast().ok();
        }
        atual = w.parent();
    }
    None
}

fn juntar(w: &gtk::Widget, lista: &mut Vec<vte::Terminal>) {
    if let Some(p) = w.downcast_ref::<gtk::Paned>() {
        for filho in [p.start_child(), p.end_child()].into_iter().flatten() {
            juntar(&filho, lista);
        }
    } else if let Some(t) = w.first_child().and_downcast::<vte::Terminal>() {
        lista.push(t);
    }
}

/// Todos os terminais de um separador.
pub fn terminais(pagina: &gtk::Box) -> Vec<vte::Terminal> {
    let mut lista = Vec::new();
    if let Some(raiz) = pagina.last_child() {
        juntar(&raiz, &mut lista);
    }
    lista
}

/// O painel onde o utilizador esteve por último.
pub fn ativo(pagina: &gtk::Box) -> Option<vte::Terminal> {
    let todos = terminais(pagina);
    todos
        .iter()
        .find(|t| t.parent().is_some_and(|p| p.has_css_class(ATIVO)))
        .or_else(|| todos.first())
        .cloned()
}

/// Põe `novo` no lugar de `antigo`, dentro do mesmo pai.
fn trocar(antigo: &gtk::Widget, novo: &gtk::Widget) {
    let Some(pai) = antigo.parent() else { return };
    if let Some(p) = pai.downcast_ref::<gtk::Paned>() {
        if p.start_child().as_ref() == Some(antigo) {
            p.set_start_child(Some(novo));
        } else {
            p.set_end_child(Some(novo));
        }
    } else if let Some(caixa) = pai.downcast_ref::<gtk::Box>() {
        let anterior = antigo.prev_sibling();
        caixa.remove(antigo);
        caixa.insert_child_after(novo, anterior.as_ref());
    }
}

pub fn ramo(vertical: bool) -> gtk::Paned {
    let orientacao = if vertical { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal };
    let p = gtk::Paned::new(orientacao);
    p.set_hexpand(true);
    p.set_vexpand(true);
    p.set_wide_handle(true);
    p.set_shrink_start_child(false);
    p.set_shrink_end_child(false);
    // Metade para cada lado, assim que se souber o tamanho.
    p.add_tick_callback(|p, _| {
        let total = if p.orientation() == gtk::Orientation::Vertical { p.height() } else { p.width() };
        if total <= 1 {
            return glib::ControlFlow::Continue;
        }
        p.set_position(total / 2);
        glib::ControlFlow::Break
    });
    p
}

/// Divide o painel `antiga`, pondo `nova` à direita ou em baixo.
pub fn dividir(antiga: &gtk::Widget, nova: &gtk::Box, vertical: bool) {
    let p = ramo(vertical);
    trocar(antiga, p.upcast_ref());
    p.set_start_child(Some(antiga));
    p.set_end_child(Some(nova));
}

/// Tira um painel; o vizinho fica com o espaço. Devolve o vizinho.
pub fn remover(folha: &gtk::Widget) -> Option<gtk::Widget> {
    let p = folha.parent().and_downcast::<gtk::Paned>()?;
    let (inicio, fim) = (p.start_child()?, p.end_child()?);
    let fica = if &inicio == folha { fim } else { inicio };
    p.set_start_child(None::<&gtk::Widget>);
    p.set_end_child(None::<&gtk::Widget>);
    trocar(p.upcast_ref(), &fica);
    Some(fica)
}

/// Passa o foco para o painel vizinho na direção (dx, dy).
pub fn mover_foco(pagina: &gtk::Box, dx: f32, dy: f32) {
    let centro = |t: &vte::Terminal| -> Option<graphene::Point> {
        Some(t.compute_bounds(pagina)?.center())
    };
    let Some(atual) = ativo(pagina) else { return };
    let Some(de) = centro(&atual) else { return };
    let vizinho = terminais(pagina)
        .into_iter()
        .filter(|t| t != &atual)
        .filter_map(|t| {
            let c = centro(&t)?;
            let (x, y) = (c.x() - de.x(), c.y() - de.y());
            let avanco = x * dx + y * dy;
            let desvio = (x * dy).abs() + (y * dx).abs();
            (avanco > 1.0).then_some((avanco + 2.0 * desvio, t))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, t)) = vizinho {
        t.grab_focus();
    }
}

/// A disposição e as pastas, para a sessão e para «reabrir».
pub fn retrato(w: &gtk::Widget) -> Painel {
    if let Some(p) = w.downcast_ref::<gtk::Paned>() {
        Painel {
            pasta: None,
            vertical: p.orientation() == gtk::Orientation::Vertical,
            filhos: [p.start_child(), p.end_child()].iter().flatten().map(retrato).collect(),
        }
    } else {
        let t = w.first_child().and_downcast::<vte::Terminal>();
        Painel { pasta: t.and_then(|t| processo::pasta(&t)), vertical: false, filhos: Vec::new() }
    }
}
