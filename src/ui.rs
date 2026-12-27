//! Janela com separadores, um contentor por separador.

use crate::config::{Config, Contentor, ANFITRIAO};
use crate::confirmar;
use crate::contentor;
use crate::definicoes;
use crate::fechados::{self, Fechado, Separador};
use crate::historico;
use crate::ligacoes;
use crate::localizar;
use crate::menu;
use crate::processo;
use crate::tema;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::{cell::Cell, cell::RefCell, path::PathBuf, rc::Rc};
use vte::prelude::*;

const COR_ANFITRIAO: &str = "#8f8f9d";

/// Contentor (`None`: sem isolamento) e pasta de um separador a abrir.
type Inicial = (Option<Contentor>, Option<PathBuf>);

struct App {
    config: RefCell<Config>,
    janela: gtk::ApplicationWindow,
    separadores: gtk::Notebook,
    menu: gtk::Box,
    popover: gtk::Popover,
    localizar: localizar::Localizar,
    historico: Rc<historico::Historico>,
    definicoes: definicoes::Definicoes,
    confirmar: confirmar::Confirmar,
}

pub fn correr(config: Config, comando: Option<Vec<String>>) -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("ao.koala.Terminal")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        tema::iniciar(&config);
        // Um comando pedido por outro programa corre sem contentor.
        let primeiro = config.contentores.first().filter(|_| comando.is_none()).cloned();
        construir(app, config.clone(), vec![(primeiro, None)], comando.clone());
    });
    app.run_with_args::<&str>(&[])
}

fn construir(
    aplicacao: &gtk::Application,
    config: Config,
    iniciais: Vec<Inicial>,
    comando: Option<Vec<String>>,
) {
    let janela = gtk::ApplicationWindow::builder()
        .application(aplicacao)
        .title("Koala")
        .default_width(900)
        .default_height(560)
        .css_classes(["background", "koala"])
        .build();
    let separadores = gtk::Notebook::builder().scrollable(true).show_border(false).build();

    let menu = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let popover = gtk::Popover::builder().child(&menu).build();
    let botao = gtk::MenuButton::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("Novo separador")
        .popover(&popover)
        .build();
    let barra = gtk::HeaderBar::new();
    barra.pack_start(&botao);
    barra.pack_end(&botao_tema());
    let botao_definicoes = gtk::Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text("Definições (Ctrl+,)")
        .build();
    barra.pack_end(&botao_definicoes);
    let procurar = gtk::Button::builder()
        .icon_name("system-search-symbolic")
        .tooltip_text("Localizar (Ctrl+Shift+F)")
        .build();
    barra.pack_end(&procurar);

    // Barra de título vazia: a nossa fica no conteúdo, sobre o fundo.
    let vazia = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    vazia.set_visible(false);
    janela.set_titlebar(Some(&vazia));

    let conteudo = gtk::Box::new(gtk::Orientation::Vertical, 0);
    conteudo.append(&barra);
    separadores.set_vexpand(true);
    // Localizar e Definições flutuam por cima dos terminais.
    let palco = gtk::Overlay::builder().child(&separadores).build();
    conteudo.append(&palco);

    let imagem = gtk::Picture::builder().content_fit(gtk::ContentFit::Cover).build();
    let camadas = gtk::Overlay::builder()
        .child(&imagem)
        .overflow(gtk::Overflow::Hidden)
        .css_classes(["conteudo"])
        .build();
    camadas.add_overlay(&conteudo);
    camadas.set_measure_overlay(&conteudo, true);
    janela.set_child(Some(&camadas));
    tema::registar_fundo(&imagem);

    // Os terminais estão nos separadores; os painéis não podem manter o App vivo.
    let atual = {
        let separadores = separadores.downgrade();
        move || {
            let s = separadores.upgrade()?;
            s.nth_page(s.current_page())?.last_child().and_downcast::<vte::Terminal>()
        }
    };
    let localizar = localizar::criar(atual.clone());
    let paginas_historico = separadores.downgrade();
    let historico = historico::criar(move || {
        let s = paginas_historico.upgrade()?;
        let pagina = s.nth_page(s.current_page())?;
        let t = pagina.last_child().and_downcast::<vte::Terminal>()?;
        Some((t, pagina.widget_name().to_string()))
    });
    let ao_cancelar = atual.clone();
    let confirmar = confirmar::criar(&separadores, move || {
        if let Some(t) = ao_cancelar() {
            t.grab_focus();
        }
    });
    let definicoes = definicoes::criar(move || {
        if let Some(t) = atual() {
            t.grab_focus();
        }
    });
    palco.add_overlay(&localizar.raiz);
    palco.add_overlay(&historico.raiz);
    palco.add_overlay(&definicoes.raiz);
    palco.add_overlay(&confirmar.raiz);

    let app = Rc::new(App {
        config: RefCell::new(config),
        janela: janela.clone(),
        separadores,
        menu,
        popover,
        localizar,
        historico,
        definicoes,
        confirmar,
    });
    let fraco = Rc::downgrade(&app);
    procurar.connect_clicked(move |_| {
        if let Some(app) = fraco.upgrade() {
            abrir_localizar(&app);
        }
    });
    let fraco = Rc::downgrade(&app);
    botao_definicoes.connect_clicked(move |_| {
        if let Some(app) = fraco.upgrade() {
            abrir_definicoes(&app);
        }
    });
    preencher_menu(&app);
    atalhos(&app);
    // Ao mudar ou fechar separadores, o teclado volta para o terminal.
    let fraco = Rc::downgrade(&app);
    app.separadores.connect_switch_page(move |_, pagina, _| {
        if let Some(app) = fraco.upgrade() {
            if app.localizar.aberta() {
                // Ainda é o separador anterior: limpa-lhe a seleção.
                app.localizar.fechar();
            }
            if app.historico.aberto() {
                app.historico.fechar();
            }
        }
        if let Some(t) = pagina.last_child() {
            glib::idle_add_local_once(move || {
                t.grab_focus();
            });
        }
    });

    let mut comando = comando;
    for (contentor, pasta) in iniciais {
        abrir_em(&app, contentor, comando.take(), pasta);
    }
    janela.present();

    // Os botões só guardam referências fracas: é a janela que mantém o App vivo.
    // Ao fechar, largamos o App para que os terminais desta janela terminem.
    let vivo = RefCell::new(Some(app));
    let confirmado = Rc::new(Cell::new(false));
    janela.connect_close_request(move |janela| {
        if !confirmado.get() {
            if let Some(app) = vivo.borrow().as_ref() {
                let ativos = comandos_ativos(app);
                if !ativos.is_empty() {
                    let (janela, confirmado) = (janela.clone(), confirmado.clone());
                    app.confirmar.perguntar("Fechar a janela?", &ativos, move || {
                        confirmado.set(true);
                        janela.close();
                    });
                    return glib::Propagation::Stop;
                }
            }
        }
        if let Some(app) = vivo.borrow().as_ref() {
            let separadores: Vec<Separador> = paginas(app).iter().map(retrato).collect();
            if !separadores.is_empty() {
                fechados::guardar(Fechado { janela: true, separadores });
            }
        }
        vivo.borrow_mut().take();
        glib::Propagation::Proceed
    });
}

/// Texto Pango com uma bolinha da cor do contentor.
fn etiqueta(nome: &str, cor: &str) -> gtk::Label {
    let (r, g, b) = contentor::rgb(cor);
    let label = gtk::Label::new(None);
    label.set_markup(&format!(
        "<span foreground=\"#{r:02x}{g:02x}{b:02x}\">●</span>  {}",
        glib::markup_escape_text(nome)
    ));
    label.set_xalign(0.0);
    label
}

fn item(menu: &gtk::Box, filho: &gtk::Label) -> gtk::Button {
    let botao = gtk::Button::builder().child(filho).has_frame(false).build();
    menu.append(&botao);
    botao
}

fn preencher_menu(app: &Rc<App>) {
    while let Some(filho) = app.menu.first_child() {
        app.menu.remove(&filho);
    }
    let mut opcoes: Vec<Option<Contentor>> =
        app.config.borrow().contentores.iter().cloned().map(Some).collect();
    opcoes.push(None);

    for opcao in opcoes {
        let label = match &opcao {
            Some(c) => etiqueta(&c.nome, &c.cor),
            None => etiqueta("sem contentor", COR_ANFITRIAO),
        };
        let fraco = Rc::downgrade(app);
        item(&app.menu, &label).connect_clicked(move |_| {
            if let Some(app) = fraco.upgrade() {
                app.popover.popdown();
                abrir(&app, opcao.clone());
            }
        });
    }

    app.menu.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let fraco = Rc::downgrade(app);
    item(&app.menu, &gtk::Label::new(Some("Novo contentor…"))).connect_clicked(move |_| {
        if let Some(app) = fraco.upgrade() {
            app.popover.popdown();
            novo_contentor(&app);
        }
    });
}

fn terminal() -> vte::Terminal {
    let t = vte::Terminal::new();
    t.set_hexpand(true);
    t.set_vexpand(true);
    t.set_scrollback_lines(10_000);
    ligacoes::ativar(&t);
    tema::registar(&t);
    t
}

fn botao_tema() -> gtk::MenuButton {
    let lista = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let popover = gtk::Popover::builder().child(&lista).build();
    for escolha in tema::TEMAS {
        let opcao = gtk::Button::builder().label(escolha.nome()).has_frame(false).build();
        let p = popover.downgrade();
        opcao.connect_clicked(move |_| {
            if let Some(p) = p.upgrade() {
                p.popdown();
            }
            tema::mudar(escolha);
        });
        lista.append(&opcao);
    }
    gtk::MenuButton::builder()
        .label("Tema")
        .tooltip_text("Mudar de tema (Ctrl+Shift+M)")
        .popover(&popover)
        .build()
}

/// Abre um separador; `None` é o terminal normal, sem isolamento.
fn abrir(app: &Rc<App>, escolhido: Option<Contentor>) {
    // O separador novo começa na pasta do actual.
    let pasta = terminal_atual(app).and_then(|t| processo::pasta(&t));
    abrir_em(app, escolhido, None, pasta);
}

/// Pode executar um comando em vez da shell. Sem `pasta`, fica a pasta de onde o Koala foi aberto.
fn abrir_em(
    app: &Rc<App>,
    escolhido: Option<Contentor>,
    pedido: Option<Vec<String>>,
    pasta: Option<PathBuf>,
) {
    let (nome, cor) = match &escolhido {
        Some(c) => (c.nome.clone(), c.cor.clone()),
        None => (ANFITRIAO.to_string(), COR_ANFITRIAO.to_string()),
    };
    let t = terminal();

    // Linha colorida por cima do terminal, como nos separadores do Firefox.
    let linha = gtk::DrawingArea::builder().content_height(3).hexpand(true).build();
    let (r, g, b) = contentor::rgb(&cor);
    linha.set_draw_func(move |_, cr, _, _| {
        cr.set_source_rgb(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
        let _ = cr.paint();
    });
    let pagina = gtk::Box::new(gtk::Orientation::Vertical, 0);
    pagina.set_widget_name(&nome);
    pagina.append(&linha);
    pagina.append(&t);

    let titulo = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let texto = if escolhido.is_some() { nome.as_str() } else { "sem contentor" };
    titulo.append(&etiqueta(texto, &cor));
    let fechar = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .has_frame(false)
        .build();
    titulo.append(&fechar);

    menu_de_contexto(app, &pagina, &t);
    let indice = app.separadores.append_page(&pagina, Some(&titulo));
    app.separadores.set_tab_reorderable(&pagina, true);

    // Referências fracas à página: com fortes, o terminal nunca era libertado
    // e a shell continuava a correr depois de fechar o separador.
    let (fraco, p) = (Rc::downgrade(app), pagina.downgrade());
    fechar.connect_clicked(move |_| {
        if let (Some(app), Some(p)) = (fraco.upgrade(), p.upgrade()) {
            fechar_separador(&app, &p);
        }
    });
    let (fraco, p) = (Rc::downgrade(app), pagina.downgrade());
    t.connect_child_exited(move |_, _| {
        if let (Some(app), Some(p)) = (fraco.upgrade(), p.upgrade()) {
            remover(&app, &p);
        }
    });

    let comando = pedido.unwrap_or_else(|| vec![contentor::shell()]);
    let argv = match &escolhido {
        Some(c) => contentor::argumentos(&app.config.borrow(), c, &comando),
        None => Ok(contentor::argumentos_anfitriao(comando)),
    };
    match argv {
        Ok(argv) => {
            let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
            let t2 = t.clone();
            t.spawn_async(
                vte::PtyFlags::DEFAULT,
                pasta.as_deref().and_then(|p| p.to_str()),
                &argv,
                &[],
                glib::SpawnFlags::SEARCH_PATH,
                || {},
                -1,
                gio::Cancellable::NONE,
                move |r| {
                    if let Err(e) = r {
                        t2.feed(format!("Não foi possível iniciar: {e}\r\n").as_bytes());
                    }
                },
            );
        }
        Err(e) => t.feed(format!("koala: {e}\r\n").as_bytes()),
    }

    app.separadores.set_current_page(Some(indice));
    t.grab_focus();
}

fn remover(app: &Rc<App>, pagina: &gtk::Box) {
    if let Some(i) = app.separadores.page_num(pagina) {
        app.separadores.remove_page(Some(i));
    }
    if app.separadores.n_pages() == 0 {
        app.janela.close();
    }
}

/// O necessário para voltar a abrir este separador.
fn retrato(pagina: &gtk::Box) -> Separador {
    let terminal = pagina.last_child().and_downcast::<vte::Terminal>();
    Separador {
        contentor: pagina.widget_name().to_string(),
        pasta: terminal.and_then(|t| processo::pasta(&t)),
    }
}

fn paginas(app: &App) -> Vec<gtk::Box> {
    (0..app.separadores.n_pages())
        .filter_map(|i| app.separadores.nth_page(Some(i))?.downcast::<gtk::Box>().ok())
        .collect()
}

/// Fecha a pedido do utilizador; pergunta primeiro se houver um comando a correr.
fn fechar_separador(app: &Rc<App>, pagina: &gtk::Box) {
    // Tirado agora: depois de fechado já não há onde ler a pasta.
    let separador = retrato(pagina);
    let guardar = move || fechados::guardar(Fechado { janela: false, separadores: vec![separador] });
    let Some(comando) = comando_da_pagina(pagina) else {
        guardar();
        remover(app, pagina);
        return;
    };
    let (fraco, pagina) = (Rc::downgrade(app), pagina.downgrade());
    app.confirmar.perguntar("Fechar o separador?", &[comando], move || {
        if let (Some(app), Some(pagina)) = (fraco.upgrade(), pagina.upgrade()) {
            guardar();
            remover(&app, &pagina);
        }
    });
}

/// Reabre o último separador ou janela que foi fechado.
fn reabrir(app: &Rc<App>) {
    let Some(fechado) = fechados::tirar() else { return };
    let config = app.config.borrow().clone();
    let iniciais: Vec<Inicial> = fechado
        .separadores
        .into_iter()
        .filter_map(|s| {
            // Um contentor entretanto apagado não passa a abrir sem isolamento.
            let contentor = if s.contentor == ANFITRIAO {
                None
            } else {
                Some(config.procurar(&s.contentor)?.clone())
            };
            Some((contentor, s.pasta.filter(|p| p.is_dir())))
        })
        .collect();
    if iniciais.is_empty() {
        return;
    }
    if fechado.janela {
        if let Some(aplicacao) = app.janela.application() {
            construir(&aplicacao, config, iniciais, None);
        }
    } else {
        for (contentor, pasta) in iniciais {
            abrir_em(app, contentor, None, pasta);
        }
    }
}

fn comando_da_pagina(pagina: &gtk::Box) -> Option<String> {
    let t = pagina.last_child().and_downcast::<vte::Terminal>()?;
    processo::comando_ativo(&t, &contentor::shell())
}

fn comandos_ativos(app: &App) -> Vec<String> {
    paginas(app).iter().filter_map(comando_da_pagina).collect()
}

fn menu_de_contexto(app: &Rc<App>, pagina: &gtk::Box, t: &vte::Terminal) {
    // Cada ação só corre se a janela (e, onde preciso, o separador) ainda existir.
    let com_app = |fazer: fn(&Rc<App>)| -> Box<dyn Fn()> {
        let fraco = Rc::downgrade(app);
        Box::new(move || {
            if let Some(app) = fraco.upgrade() {
                fazer(&app);
            }
        })
    };
    let com_pagina = |fazer: fn(&Rc<App>, &gtk::Box)| -> Box<dyn Fn()> {
        let (fraco, p) = (Rc::downgrade(app), pagina.downgrade());
        Box::new(move || {
            if let (Some(app), Some(p)) = (fraco.upgrade(), p.upgrade()) {
                fazer(&app, &p);
            }
        })
    };
    let lista = Rc::downgrade(app);
    let escolher = Rc::downgrade(app);
    menu::criar(t, menu::Acoes {
        localizar: com_app(|app| abrir_localizar(app)),
        historico: com_app(abrir_historico),
        novo: com_pagina(novo_separador),
        janela: com_pagina(|app, p| nova_janela(app, p)),
        reabrir: com_app(reabrir),
        novo_contentor: com_app(novo_contentor),
        fechar: com_pagina(fechar_separador),
        contentores: Box::new(move || {
            lista.upgrade().map(|app| app.config.borrow().contentores.clone()).unwrap_or_default()
        }),
        abrir_no: Box::new(move |nome| {
            if let Some(app) = escolher.upgrade() {
                let escolhido = app.config.borrow().procurar(nome).cloned();
                if escolhido.is_some() {
                    abrir(&app, escolhido);
                }
            }
        }),
    });
}

/// Outro separador no mesmo contentor e na mesma pasta.
fn novo_separador(app: &Rc<App>, pagina: &gtk::Box) {
    let atual = app.config.borrow().procurar(&pagina.widget_name()).cloned();
    abrir(app, atual);
}

fn pagina_atual(app: &App) -> Option<gtk::Box> {
    let i = app.separadores.current_page()?;
    app.separadores.nth_page(Some(i))?.downcast().ok()
}

fn terminal_atual(app: &App) -> Option<vte::Terminal> {
    pagina_atual(app)?.last_child().and_downcast()
}

fn abrir_localizar(app: &App) {
    if app.definicoes.aberta() {
        app.definicoes.alternar();
    }
    if app.historico.aberto() {
        app.historico.fechar();
    }
    app.localizar.mostrar();
}

fn abrir_historico(app: &Rc<App>) {
    // Só o histórico do bash é lido.
    if !contentor::shell().ends_with("bash") {
        return;
    }
    if app.definicoes.aberta() {
        app.definicoes.alternar();
    }
    if app.localizar.aberta() {
        app.localizar.fechar();
    }
    app.historico.mostrar();
}

fn abrir_definicoes(app: &App) {
    if app.localizar.aberta() {
        app.localizar.fechar();
    }
    if app.historico.aberto() {
        app.historico.fechar();
    }
    app.definicoes.alternar();
}

fn atalhos(app: &Rc<App>) {
    let teclas = gtk::EventControllerKey::new();
    teclas.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fraco = Rc::downgrade(app);
    teclas.connect_key_pressed(move |_, tecla, codigo, estado| {
        let Some(app) = fraco.upgrade() else { return glib::Propagation::Proceed };
        let ctrl = estado.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = estado.contains(gdk::ModifierType::SHIFT_MASK);
        if !ctrl || estado.contains(gdk::ModifierType::ALT_MASK) {
            return glib::Propagation::Proceed;
        }
        // Enquanto se confirma, os atalhos ficam parados.
        if app.confirmar.aberto() {
            return glib::Propagation::Stop;
        }
        let Some(pagina) = pagina_atual(&app) else { return glib::Propagation::Proceed };

        if tecla == gdk::Key::comma {
            abrir_definicoes(&app);
            return glib::Propagation::Stop;
        }

        // Ctrl+Tab e Ctrl+PageDown: separador seguinte; com Shift ou PageUp, o anterior.
        let passo = match tecla {
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab => Some(if shift { -1 } else { 1 }),
            gdk::Key::Page_Down => Some(1),
            gdk::Key::Page_Up => Some(-1),
            _ => None,
        };
        if let Some(passo) = passo {
            let total = app.separadores.n_pages() as i32;
            if let Some(i) = app.separadores.current_page() {
                app.separadores.set_current_page(Some((i as i32 + passo).rem_euclid(total) as u32));
            }
            return glib::Propagation::Stop;
        }
        match tecla {
            gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => tema::ampliar(Some(0.1)),
            gdk::Key::minus | gdk::Key::KP_Subtract => tema::ampliar(Some(-0.1)),
            gdk::Key::_0 | gdk::Key::KP_0 if !shift => tema::ampliar(None),
            _ => {
                // Não é de ampliação: continua para os outros atalhos.
                return outros_atalhos(&app, &pagina, tecla, codigo, shift);
            }
        }
        glib::Propagation::Stop
    });
    app.janela.add_controller(teclas);
}

fn outros_atalhos(
    app: &Rc<App>,
    pagina: &gtk::Box,
    tecla: gdk::Key,
    codigo: u32,
    shift: bool,
) -> glib::Propagation {
        // Ctrl+N (com ou sem Shift): nova janela no mesmo contentor.
        if tecla.to_lower() == gdk::Key::n {
            nova_janela(app, pagina);
            return glib::Propagation::Stop;
        }
        // Ctrl+T: novo separador. Ctrl+Shift+T: reabrir o que foi fechado.
        if tecla.to_lower() == gdk::Key::t {
            if shift {
                reabrir(app);
            } else {
                novo_separador(app, pagina);
            }
            return glib::Propagation::Stop;
        }
        // Ctrl+Backspace: apaga a palavra anterior (envia o mesmo que Ctrl+W).
        if tecla == gdk::Key::BackSpace && !shift {
            return match pagina.last_child().and_downcast::<vte::Terminal>() {
                Some(t) if t.has_focus() => {
                    t.feed_child(b"\x17");
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            };
        }
        // Ctrl+W (com ou sem Shift): fecha o separador, como no navegador.
        // Para apagar a palavra anterior há o Ctrl+Backspace, acima.
        if tecla.to_lower() == gdk::Key::w {
            fechar_separador(app, pagina);
            return glib::Propagation::Stop;
        }
        if !shift {
            return glib::Propagation::Proceed;
        }
        // Ctrl+Shift+1..9. Usamos a posição física da tecla (10 a 18), porque
        // com Shift o símbolo muda conforme o teclado (!, ", #...).
        if (10..=18).contains(&codigo) {
            let escolhido = app.config.borrow().contentores.get((codigo - 10) as usize).cloned();
            if escolhido.is_some() {
                abrir(app, escolhido);
            }
            return glib::Propagation::Stop;
        }

        // Com o teclado na caixa de localizar, copiar e colar são os dela.
        let terminal = terminal_atual(app).filter(|t| t.has_focus());
        match (tecla.to_lower(), terminal) {
            (gdk::Key::f, _) => abrir_localizar(app),
            (gdk::Key::m, _) => tema::seguinte(),
            (gdk::Key::h, _) => abrir_historico(app),
            (gdk::Key::c, Some(t)) => t.copy_clipboard_format(vte::Format::Text),
            (gdk::Key::v, Some(t)) => t.paste_clipboard(),
            (gdk::Key::a, Some(t)) => t.select_all(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
}

fn nova_janela(app: &App, pagina: &gtk::Box) {
    let Some(aplicacao) = app.janela.application() else { return };
    let config = app.config.borrow().clone();
    let atual = config.procurar(&pagina.widget_name()).cloned();
    construir(&aplicacao, config, vec![(atual, retrato(pagina).pasta)], None);
}

fn novo_contentor(app: &Rc<App>) {
    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 10);
    for lado in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom,
                 gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        lado(caixa.upcast_ref(), 16);
    }
    let nome = gtk::Entry::builder().placeholder_text("nome, ex.: cliente-x").build();
    let cores = ["#37adff", "#00c79a", "#51cd00", "#ffcb00", "#ff9f00", "#ff613d", "#ff4bda", "#af51f5"];
    let nomes_cores = ["Azul", "Turquesa", "Verde", "Amarelo", "Laranja", "Vermelho", "Rosa", "Roxo"];
    let cor = gtk::DropDown::from_strings(&nomes_cores);
    cor.set_selected(2);
    let erro = gtk::Label::builder().wrap(true).max_width_chars(36).build();
    let criar = gtk::Button::with_label("Criar e abrir");
    criar.add_css_class("suggested-action");
    for w in [nome.upcast_ref::<gtk::Widget>(), cor.upcast_ref(), erro.upcast_ref(), criar.upcast_ref()] {
        caixa.append(w);
    }

    let dialogo = gtk::Window::builder()
        .title("Novo contentor")
        .transient_for(&app.janela)
        .modal(true)
        .resizable(false)
        .default_width(300)
        .child(&caixa)
        .build();

    let (fraco, d, n) = (Rc::downgrade(app), dialogo.clone(), nome.clone());
    criar.connect_clicked(move |_| {
        let Some(app) = fraco.upgrade() else { return };
        let texto = n.text().trim().to_string();
        let escolhida = cores[cor.selected() as usize];
        // Relê o ficheiro para não apagar alterações feitas pela linha de comandos.
        let resultado = Config::carregar().and_then(|mut config| {
            config.adicionar(&texto, escolhida)?;
            Ok(config)
        });
        match resultado {
            Ok(config) => {
                let criado = config.procurar(&texto).cloned();
                *app.config.borrow_mut() = config;
                preencher_menu(&app);
                d.close();
                abrir(&app, criado);
            }
            Err(e) => erro.set_text(&e.to_string()),
        }
    });
    let c = criar.clone();
    nome.connect_activate(move |_| c.emit_clicked());
    dialogo.present();
}
