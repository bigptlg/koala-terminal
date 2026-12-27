//! Janela com separadores, um contentor por separador.

use crate::config::{Config, Contentor, ANFITRIAO};
use crate::contentor;
use crate::definicoes;
use crate::ligacoes;
use crate::localizar;
use crate::tema;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::{cell::RefCell, rc::Rc};
use vte::prelude::*;

const COR_ANFITRIAO: &str = "#8f8f9d";

struct App {
    config: RefCell<Config>,
    janela: gtk::ApplicationWindow,
    separadores: gtk::Notebook,
    menu: gtk::Box,
    popover: gtk::Popover,
    localizar: localizar::Localizar,
    definicoes: definicoes::Definicoes,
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
        construir(app, config.clone(), primeiro, comando.clone());
    });
    app.run_with_args::<&str>(&[])
}

fn construir(
    aplicacao: &gtk::Application,
    config: Config,
    primeiro: Option<Contentor>,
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
    let definicoes = definicoes::criar(move || {
        if let Some(t) = atual() {
            t.grab_focus();
        }
    });
    palco.add_overlay(&localizar.raiz);
    palco.add_overlay(&definicoes.raiz);

    let app = Rc::new(App {
        config: RefCell::new(config),
        janela: janela.clone(),
        separadores,
        menu,
        popover,
        localizar,
        definicoes,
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
        }
        if let Some(t) = pagina.last_child() {
            glib::idle_add_local_once(move || {
                t.grab_focus();
            });
        }
    });

    abrir_com(&app, primeiro, comando);
    janela.present();

    // Os botões só guardam referências fracas: é a janela que mantém o App vivo.
    // Ao fechar, largamos o App para que os terminais desta janela terminem.
    let vivo = RefCell::new(Some(app));
    janela.connect_close_request(move |_| {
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
    t.set_font(Some(&gtk::pango::FontDescription::from_string("Monospace 11")));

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
    abrir_com(app, escolhido, None);
}

/// Como `abrir`, mas pode executar um comando em vez da shell.
fn abrir_com(app: &Rc<App>, escolhido: Option<Contentor>, pedido: Option<Vec<String>>) {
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

    let indice = app.separadores.append_page(&pagina, Some(&titulo));
    app.separadores.set_tab_reorderable(&pagina, true);

    // Referências fracas à página: com fortes, o terminal nunca era libertado
    // e a shell continuava a correr depois de fechar o separador.
    let (fraco, p) = (Rc::downgrade(app), pagina.downgrade());
    fechar.connect_clicked(move |_| {
        if let (Some(app), Some(p)) = (fraco.upgrade(), p.upgrade()) {
            remover(&app, &p);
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
        None => Ok(comando),
    };
    match argv {
        Ok(argv) => {
            let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
            let t2 = t.clone();
            t.spawn_async(
                vte::PtyFlags::DEFAULT,
                None,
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
    app.localizar.mostrar();
}

fn abrir_definicoes(app: &App) {
    if app.localizar.aberta() {
        app.localizar.fechar();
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
        let Some(pagina) = pagina_atual(&app) else { return glib::Propagation::Proceed };

        if tecla == gdk::Key::comma {
            abrir_definicoes(&app);
            return glib::Propagation::Stop;
        }

        // Ctrl+N (com ou sem Shift): nova janela no mesmo contentor.
        if tecla.to_lower() == gdk::Key::n {
            nova_janela(&app, &pagina);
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
            remover(&app, &pagina);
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
                abrir(&app, escolhido);
            }
            return glib::Propagation::Stop;
        }

        // Com o teclado na caixa de localizar, copiar e colar são os dela.
        let terminal = terminal_atual(&app).filter(|t| t.has_focus());
        match (tecla.to_lower(), terminal) {
            (gdk::Key::f, _) => abrir_localizar(&app),
            (gdk::Key::m, _) => tema::seguinte(),
            (gdk::Key::t, _) => {
                let atual = app.config.borrow().procurar(&pagina.widget_name()).cloned();
                abrir(&app, atual);
            }
            (gdk::Key::c, Some(t)) => t.copy_clipboard_format(vte::Format::Text),
            (gdk::Key::v, Some(t)) => t.paste_clipboard(),
            (gdk::Key::a, Some(t)) => t.select_all(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    app.janela.add_controller(teclas);
}

fn nova_janela(app: &App, pagina: &gtk::Box) {
    let Some(aplicacao) = app.janela.application() else { return };
    let config = app.config.borrow().clone();
    let atual = config.procurar(&pagina.widget_name()).cloned();
    construir(&aplicacao, config, atual, None);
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
