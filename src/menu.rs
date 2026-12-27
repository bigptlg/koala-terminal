//! Menu do botão direito, desenhado à medida do Koala.

use crate::lingua::t as tr;
use crate::atalhos::{self, Acao};
use crate::config::Contentor;
use crate::{contentor, fechados, ligacoes, processo};
use gtk::prelude::*;
use gtk::{gdk, glib, pango};
use std::{cell::RefCell, rc::Rc};
use vte::prelude::*;

/// O que o menu não consegue fazer só com o terminal.
pub struct Acoes {
    pub localizar: Box<dyn Fn()>,
    pub historico: Box<dyn Fn()>,
    pub renomear: Box<dyn Fn()>,
    pub mover: Box<dyn Fn()>,
    pub mover_outra: Box<dyn Fn()>,
    pub ha_outra: Box<dyn Fn() -> bool>,
    pub ecra: Box<dyn Fn()>,
    pub novo: Box<dyn Fn()>,
    pub janela: Box<dyn Fn()>,
    pub reabrir: Box<dyn Fn()>,
    pub novo_contentor: Box<dyn Fn()>,
    pub fechar: Box<dyn Fn()>,
    pub colar: Box<dyn Fn()>,
    pub guardar: Box<dyn Fn()>,
    pub dividir_lado: Box<dyn Fn()>,
    pub dividir_baixo: Box<dyn Fn()>,
    pub contentores: Box<dyn Fn() -> Vec<Contentor>>,
    pub abrir_no: Box<dyn Fn(&str)>,
}

/// Ícone por cima do nome.
fn mosaico(icone: &str, nome: &str) -> gtk::Button {
    let conteudo = gtk::Box::new(gtk::Orientation::Vertical, 5);
    conteudo.append(&gtk::Image::from_icon_name(icone));
    conteudo.append(&gtk::Label::new(Some(nome)));
    gtk::Button::builder().child(&conteudo).has_frame(false).css_classes(["mosaico"]).build()
}

/// Ícone, nome e atalho numa linha.
fn linha(icone: &str, nome: &str, atalho: &str) -> gtk::Button {
    let conteudo = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    conteudo.append(&gtk::Image::from_icon_name(icone));
    conteudo.append(&gtk::Label::builder().label(nome).xalign(0.0).hexpand(true).build());
    let tecla = gtk::Label::new(Some(atalho));
    tecla.add_css_class("tecla");
    conteudo.append(&tecla);
    gtk::Button::builder().child(&conteudo).has_frame(false).css_classes(["linha"]).build()
}

fn titulo(texto: &str) -> gtk::Label {
    gtk::Label::builder().label(texto).xalign(0.0).css_classes(["grupo"]).build()
}

fn grupo(linhas: &[&gtk::Button]) -> gtk::Box {
    let grupo = gtk::Box::new(gtk::Orientation::Vertical, 2);
    for l in linhas {
        grupo.append(*l);
    }
    grupo
}

/// Fecha o menu e só depois executa.
fn ligar(botao: &gtk::Button, menu: &gtk::Popover, fazer: impl Fn() + 'static) {
    let menu = menu.downgrade();
    botao.connect_clicked(move |_| {
        if let Some(menu) = menu.upgrade() {
            menu.popdown();
        }
        fazer();
    });
}

/// É o VTE que abre o menu, para respeitar os programas que usam o rato
/// (nesses, use Shift + botão direito).
pub fn criar(t: &vte::Terminal, acoes: Acoes) {
    let menu = gtk::Popover::builder().has_arrow(false).css_classes(["contexto"]).build();
    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 8);

    // Só aparece quando se carrega em cima de um endereço.
    let ligacao: Rc<RefCell<Option<String>>> = Default::default();
    let endereco = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::Middle)
        .max_width_chars(30)
        .css_classes(["endereco"])
        .build();
    let abrir = gtk::Button::builder().label(tr("Abrir")).hexpand(true).css_classes(["principal"]).build();
    let copiar_ligacao = gtk::Button::builder().label(tr("Copiar endereço")).hexpand(true).build();
    let botoes = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    botoes.append(&abrir);
    botoes.append(&copiar_ligacao);
    let cartao = gtk::Box::new(gtk::Orientation::Vertical, 8);
    cartao.add_css_class("cartao");
    cartao.append(&endereco);
    cartao.append(&botoes);
    caixa.append(&cartao);

    let (l, fraco) = (ligacao.clone(), t.downgrade());
    ligar(&abrir, &menu, move || {
        if let (Some(e), Some(t)) = (l.borrow().clone(), fraco.upgrade()) {
            ligacoes::abrir(&t, e);
        }
    });
    let (l, fraco) = (ligacao.clone(), t.downgrade());
    ligar(&copiar_ligacao, &menu, move || {
        if let (Some(e), Some(t)) = (l.borrow().as_ref(), fraco.upgrade()) {
            t.clipboard().set_text(e);
        }
    });

    let copiar = mosaico("edit-copy-symbolic", tr("Copiar"));
    let colar = mosaico("edit-paste-symbolic", tr("Colar"));
    let tudo = mosaico("edit-select-all-symbolic", tr("Tudo"));
    let localizar = mosaico("system-search-symbolic", tr("Localizar"));
    let mosaicos = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    mosaicos.set_homogeneous(true);
    for m in [&copiar, &colar, &tudo, &localizar] {
        mosaicos.append(m);
    }
    caixa.append(&mosaicos);

    let fraco = t.downgrade();
    ligar(&copiar, &menu, move || {
        if let Some(t) = fraco.upgrade() {
            t.copy_clipboard_format(vte::Format::Text);
        }
    });
    ligar(&colar, &menu, acoes.colar);
    let fraco = t.downgrade();
    ligar(&tudo, &menu, move || {
        if let Some(t) = fraco.upgrade() {
            t.select_all();
        }
    });
    ligar(&localizar, &menu, acoes.localizar);

    let historico = linha("document-open-recent-symbolic", tr("Ver histórico"), "");
    let ecra = linha("view-fullscreen-symbolic", tr("Ecrã inteiro"), "");
    caixa.append(&grupo(&[&historico, &ecra]));
    ligar(&ecra, &menu, acoes.ecra);
    ligar(&historico, &menu, acoes.historico);

    let novo = linha("tab-new-symbolic", tr("Novo separador"), "");
    let janela = linha("window-new-symbolic", tr("Nova janela"), "");
    let reabrir = linha("edit-undo-symbolic", tr("Reabrir separador"), "");
    let nome_reabrir = reabrir
        .child()
        .and_then(|c| c.first_child()?.next_sibling())
        .and_downcast::<gtk::Label>()
        .expect("a linha tem ícone, nome e atalho");
    let lado = linha("view-dual-symbolic", tr("Dividir lado a lado"), "");
    let baixo = linha("view-continuous-symbolic", tr("Dividir em cima e baixo"), "");
    let guardar = linha("document-save-symbolic", tr("Guardar a saída…"), "");
    let html = linha("text-html-symbolic", tr("Copiar como HTML"), "");
    let leitura = linha("changes-prevent-symbolic", tr("Só de leitura"), "");
    let nome_leitura = leitura
        .child()
        .and_then(|c| c.first_child()?.next_sibling())
        .and_downcast::<gtk::Label>()
        .expect("a linha tem ícone, nome e atalho");
    let renomear = linha("document-edit-symbolic", tr("Renomear separador"), "");
    let mover = linha("go-jump-symbolic", tr("Mover para nova janela"), "");
    let mover_outra = linha("go-next-symbolic", tr("Mover para outra janela"), "");
    caixa.append(&grupo(&[&novo, &janela, &reabrir, &renomear, &mover, &mover_outra]));
    ligar(&mover_outra, &menu, acoes.mover_outra);
    caixa.append(&grupo(&[&lado, &baixo]));
    ligar(&lado, &menu, acoes.dividir_lado);
    ligar(&baixo, &menu, acoes.dividir_baixo);
    caixa.append(&grupo(&[&guardar, &html, &leitura]));
    ligar(&guardar, &menu, acoes.guardar);
    let fraco = t.downgrade();
    ligar(&html, &menu, move || {
        let Some(t) = fraco.upgrade() else { return };
        // Sem seleção, vai o que o terminal tem.
        let tudo = !t.has_selection();
        if tudo {
            t.select_all();
        }
        t.copy_clipboard_format(vte::Format::Html);
        if tudo {
            t.unselect_all();
        }
    });
    let fraco = t.downgrade();
    ligar(&leitura, &menu, move || {
        if let Some(t) = fraco.upgrade() {
            t.set_input_enabled(!t.is_input_enabled());
        }
    });
    let ha_outra = acoes.ha_outra;
    ligar(&renomear, &menu, acoes.renomear);
    ligar(&mover, &menu, acoes.mover);
    // Os atalhos podem mudar nas Definições: são escritos quando o menu abre.
    let com_atalho = [
        (historico.clone(), Acao::Historico),
        (ecra.clone(), Acao::EcraInteiro),
        (novo.clone(), Acao::NovoSeparador),
        (janela.clone(), Acao::NovaJanela),
        (reabrir.clone(), Acao::Reabrir),
        (renomear.clone(), Acao::Renomear),
        (lado.clone(), Acao::DividirLado),
        (baixo.clone(), Acao::DividirBaixo),
    ];
    ligar(&novo, &menu, acoes.novo);
    ligar(&janela, &menu, acoes.janela);
    ligar(&reabrir, &menu, acoes.reabrir);

    caixa.append(&titulo(tr("Abrir no contentor")));
    let fichas = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(3)
        .max_children_per_line(3)
        .column_spacing(4)
        .row_spacing(4)
        .build();
    caixa.append(&fichas);

    let limpar = linha("edit-clear-symbolic", tr("Limpar o ecrã"), "Ctrl+L");
    let apagar = linha("user-trash-symbolic", tr("Apagar tudo"), "");
    apagar.set_tooltip_text(Some(tr("Limpa o ecrã e o histórico deste separador")));
    let fechar = linha("window-close-symbolic", tr("Fechar painel ou separador"), "");
    fechar.add_css_class("perigo");
    let separador = gtk::Separator::new(gtk::Orientation::Horizontal);
    caixa.append(&separador);
    caixa.append(&grupo(&[&limpar, &apagar, &fechar]));
    let fraco = t.downgrade();
    ligar(&limpar, &menu, move || {
        // O mesmo que Ctrl+L: o que sai do ecrã continua no histórico.
        if let Some(t) = fraco.upgrade() {
            t.feed_child(b"\x0c");
        }
    });
    let fraco = t.downgrade();
    ligar(&apagar, &menu, move || {
        let Some(t) = fraco.upgrade() else { return };
        if processo::comando_ativo(&t, &contentor::shell()).is_some() {
            // Um programa a correr não deve receber teclas: limpa-se só a vista.
            t.feed(b"\x1b[H\x1b[2J\x1b[3J");
            return;
        }
        // No prompt: a shell redesenha-se (sem perder o que estava escrito) e
        // só depois se apaga o histórico.
        t.feed_child(b"\x0c");
        let fraco = t.downgrade();
        glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
            if let Some(t) = fraco.upgrade() {
                t.feed(b"\x1b[3J");
            }
        });
    });
    ligar(&fechar, &menu, acoes.fechar);

    // Os contentores podem mudar: as fichas são refeitas de cada vez que o menu abre.
    let abrir_no = Rc::new(acoes.abrir_no);
    let novo_contentor = Rc::new(acoes.novo_contentor);
    let contentores = acoes.contentores;
    let fraco = menu.downgrade();
    let preencher = move || {
        let Some(menu) = fraco.upgrade() else { return };
        fichas.remove_all();
        for c in contentores() {
            let (r, g, b) = contentor::rgb(&c.cor);
            let rotulo = gtk::Label::new(None);
            rotulo.set_markup(&format!(
                "<span foreground=\"#{r:02x}{g:02x}{b:02x}\">●</span> {}",
                glib::markup_escape_text(&c.nome)
            ));
            rotulo.set_ellipsize(pango::EllipsizeMode::End);
            let ficha = gtk::Button::builder().child(&rotulo).css_classes(["ficha"]).build();
            let abrir_no = abrir_no.clone();
            ligar(&ficha, &menu, move || abrir_no(&c.nome));
            fichas.append(&ficha);
        }
        let criar = gtk::Button::builder().label(tr("+ Novo…")).css_classes(["ficha"]).build();
        let novo_contentor = novo_contentor.clone();
        ligar(&criar, &menu, move || novo_contentor());
        fichas.append(&criar);
    };

    let rolar = gtk::ScrolledWindow::builder()
        .child(&caixa)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .propagate_natural_width(true)
        .max_content_height(640)
        .build();
    menu.set_child(Some(&rolar));
    t.set_context_menu(Some(&menu));

    // Corre antes de o VTE abrir o menu: acerta o que aparece e o que está disponível.
    let clique = gtk::GestureClick::new();
    clique.set_button(gdk::BUTTON_SECONDARY);
    clique.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fraco = t.downgrade();
    let fechar_linha = fechar.clone();
    clique.connect_pressed(move |_, _, x, y| {
        let Some(t) = fraco.upgrade() else { return };
        let fechar = (fechar_linha.clone(), Acao::Fechar);
        for (botao, acao) in com_atalho.iter().chain([&fechar]) {
            if let Some(tecla) = botao.child().and_then(|c| c.last_child()).and_downcast::<gtk::Label>() {
                tecla.set_text(&atalhos::rotulo(*acao));
            }
        }
        let achada = ligacoes::no_ponto(&t, x, y);
        cartao.set_visible(achada.is_some());
        colar.set_sensitive(t.is_input_enabled());
        nome_leitura.set_text(crate::lingua::t(if t.is_input_enabled() {
            tr("Só de leitura")
        } else {
            tr("Permitir escrever")
        }));
        endereco.set_text(achada.as_deref().unwrap_or_default());
        *ligacao.borrow_mut() = achada;
        copiar.set_sensitive(t.has_selection());
        mover_outra.set_visible(ha_outra());
        preencher();
        let ultimo = fechados::ultimo();
        reabrir.set_sensitive(ultimo.is_some());
        nome_reabrir.set_text(match ultimo {
            Some(f) if f.janela => tr("Reabrir janela"),
            _ => tr("Reabrir separador"),
        });
    });
    t.add_controller(clique);
}
