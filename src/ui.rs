//! Janela com separadores, um contentor por separador.

use crate::arrastar;
use crate::atalhos::{self, Acao};
use crate::config::{Config, Contentor, ANFITRIAO};
use crate::confirmar;
use crate::contentor;
use crate::definicoes;
use crate::fechados::{self, Fechado, Painel, Separador};
use crate::historico;
use crate::ligacoes;
use crate::lingua::t as tr;
use crate::localizar;
use crate::menu;
use crate::paineis;
use crate::pedido::{self, Pedido};
use crate::processo;
use crate::sessao;
use crate::tema;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::time::{Duration, Instant};
use std::{cell::Cell, cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, rc::Weak};
use vte::prelude::*;

const COR_ANFITRIAO: &str = "#8f8f9d";

/// Contentor (`None`: sem isolamento), pasta e nome de um separador a abrir.
type Inicial = (Option<Contentor>, Option<PathBuf>, Option<String>, Option<Painel>);

fn iniciais_de(config: &Config, separadores: Vec<Separador>) -> Vec<Inicial> {
    separadores
        .into_iter()
        .filter_map(|s| {
            // Um contentor entretanto apagado não passa a abrir sem isolamento.
            let contentor = if s.contentor == ANFITRIAO {
                None
            } else {
                Some(config.procurar(&s.contentor)?.clone())
            };
            Some((contentor, s.pasta.filter(|p| p.is_dir()), s.titulo, s.paineis))
        })
        .collect()
}

thread_local! {
    static JANELAS: RefCell<Vec<Weak<App>>> = const { RefCell::new(Vec::new()) };
}

/// A janela onde o separador está agora (pode ter sido movido).
fn dono(pagina: &gtk::Box) -> Option<Rc<App>> {
    JANELAS.with_borrow(|j| {
        j.iter().filter_map(Weak::upgrade).find(|a| a.separadores.page_num(pagina).is_some())
    })
}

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

pub fn correr(config: Config, pedido: Pedido) -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("ao.koala.Terminal")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        tema::iniciar(&config);
        atalhos::iniciar(&config);
        let principal =
            pedido.comando.is_none() && std::env::var_os("CAIXA").is_none() && sessao::reclamar();
        let mut anteriores = Vec::new();
        if principal && config.restaurar_sessao {
            for janela in sessao::ler() {
                let iniciais = iniciais_de(&config, janela.separadores);
                if !iniciais.is_empty() {
                    anteriores.push(iniciais);
                }
            }
        }
        let restaurou = !anteriores.is_empty();
        for iniciais in anteriores {
            construir(app, config.clone(), iniciais, None);
        }
        // O separador pedido; depois de repor, só se pediram algo em concreto.
        let aqui = std::env::current_dir()
            .ok()
            .filter(|p| p != &crate::config::home() && p.as_os_str() != "/");
        let concreto = pedido.pasta.is_some() || pedido.titulo.is_some() || pedido.separador;
        if !restaurou || concreto || aqui.is_some() {
            // Um comando pedido por outro programa corre sem contentor.
            let contentor = config.contentores.first().filter(|_| pedido.comando.is_none()).cloned();
            let pasta = pedido.pasta.clone().or(if restaurou { aqui } else { None });
            let inicial = (contentor, pasta, pedido.titulo.clone(), None);
            match janelas().pop() {
                Some(janela) => {
                    abrir_em(&janela, inicial.0, None, inicial.1, inicial.2, None);
                }
                None => {
                    construir(app, config.clone(), vec![inicial], pedido.comando.clone());
                }
            }
        }
        if principal {
            receber_separadores();
        }
        vigiar(app, config.avisar_segundos);
    });
    app.run_with_args::<&str>(&[])
}

fn construir(
    aplicacao: &gtk::Application,
    config: Config,
    iniciais: Vec<Inicial>,
    comando: Option<Vec<String>>,
) -> Rc<App> {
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
        .tooltip_text(tr("Novo separador"))
        .popover(&popover)
        .build();
    let barra = gtk::HeaderBar::new();
    barra.pack_start(&botao);
    barra.pack_end(&botao_tema());
    let botao_definicoes = gtk::Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text(tr("Definições"))
        .build();
    barra.pack_end(&botao_definicoes);
    let procurar = gtk::Button::builder()
        .icon_name("system-search-symbolic")
        .tooltip_text(tr("Localizar"))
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
            paineis::ativo(&s.nth_page(s.current_page())?.downcast().ok()?)
        }
    };
    let localizar = localizar::criar(atual.clone());
    let paginas_historico = separadores.downgrade();
    let historico = historico::criar(move || {
        let s = paginas_historico.upgrade()?;
        let pagina = s.nth_page(s.current_page())?.downcast::<gtk::Box>().ok()?;
        let t = paineis::ativo(&pagina)?;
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
    ligar_atalhos(&app);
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
        pagina.remove_css_class(tr("terminou"));
        if let Some(t) = pagina.downcast_ref::<gtk::Box>().and_then(paineis::ativo) {
            glib::idle_add_local_once(move || {
                t.grab_focus();
            });
        }
    });

    JANELAS.with_borrow_mut(|j| {
        j.retain(|a| a.upgrade().is_some());
        j.push(Rc::downgrade(&app));
    });
    // Separadores com o mesmo grupo podem ser arrastados de uma janela para outra.
    app.separadores.set_group_name(Some("koala"));
    // Largado fora de qualquer janela: nasce uma nova.
    let fraco = Rc::downgrade(&app);
    app.separadores.connect_create_window(move |_, _| {
        let app = fraco.upgrade()?;
        Some(janela_vazia(&app)?.separadores.clone())
    });
    // Uma janela que fica sem separadores fecha-se.
    let fraco = Rc::downgrade(&app);
    app.separadores.connect_page_removed(move |_, _, _| {
        let fraco = fraco.clone();
        glib::idle_add_local_once(move || {
            if let Some(app) = fraco.upgrade() {
                if app.separadores.n_pages() == 0 {
                    app.janela.close();
                }
            }
        });
    });

    let mut comando = comando;
    for (contentor, pasta, titulo, paineis) in iniciais {
        abrir_em(&app, contentor, comando.take(), pasta, titulo, paineis);
    }
    janela.present();

    // Os botões só guardam referências fracas: é a janela que mantém o App vivo.
    // Ao fechar, largamos o App para que os terminais desta janela terminem.
    let devolver = app.clone();
    let vivo = RefCell::new(Some(app));
    let confirmado = Rc::new(Cell::new(false));
    janela.connect_close_request(move |janela| {
        if !confirmado.get() {
            if let Some(app) = vivo.borrow().as_ref() {
                let ativos = comandos_ativos(app);
                if !ativos.is_empty() {
                    let (janela, confirmado) = (janela.clone(), confirmado.clone());
                    app.confirmar.perguntar(tr("Fechar a janela?"), &ativos, move || {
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
                // A última janela fica para a próxima vez.
                if outra_janela(app).is_none() {
                    sessao::gravar(vec![Fechado { janela: true, separadores: separadores.clone() }]);
                }
                fechados::guardar(Fechado { janela: true, separadores });
            } else if janelas().is_empty() {
                // Fechou-se tudo de propósito: da próxima vez começa de novo.
                sessao::gravar(Vec::new());
            }
        }
        vivo.borrow_mut().take();
        glib::Propagation::Proceed
    });
    devolver
}

fn janela_vazia(app: &App) -> Option<Rc<App>> {
    let aplicacao = app.janela.application()?;
    let config = app.config.borrow().clone();
    Some(construir(&aplicacao, config, Vec::new(), None))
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
            None => etiqueta(tr("sem contentor"), COR_ANFITRIAO),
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
    item(&app.menu, &gtk::Label::new(Some(tr("Novo contentor…")))).connect_clicked(move |_| {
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
    ligacoes::ativar(&t);
    arrastar::ativar(&t);
    tema::registar(&t);
    // O mesmo para o botão do meio.
    let meio = gtk::GestureClick::new();
    meio.set_button(gdk::BUTTON_MIDDLE);
    meio.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fraco = t.downgrade();
    meio.connect_pressed(move |g, _, _, _| {
        if let Some(t) = fraco.upgrade() {
            g.set_state(gtk::EventSequenceState::Claimed);
            t.grab_focus();
            colar(&t, true);
        }
    });
    t.add_controller(meio);
    t
}

fn botao_tema() -> gtk::MenuButton {
    let lista = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let popover = gtk::Popover::builder().child(&lista).build();
    for escolha in tema::TEMAS {
        let opcao = gtk::Button::builder().label(tr(escolha.nome())).has_frame(false).build();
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
        .label(tr("Tema"))
        .tooltip_text(tr("Mudar de tema"))
        .popover(&popover)
        .build()
}

/// Abre um separador; `None` é o terminal normal, sem isolamento.
fn abrir(app: &Rc<App>, escolhido: Option<Contentor>) {
    // O separador novo começa na pasta do actual.
    let pasta = terminal_atual(app).and_then(|t| processo::pasta(&t));
    abrir_em(app, escolhido, None, pasta, None, None);
}

/// Pode executar um comando em vez da shell. Sem `pasta`, fica a pasta de onde o Koala foi aberto.
fn abrir_em(
    app: &Rc<App>,
    escolhido: Option<Contentor>,
    pedido: Option<Vec<String>>,
    pasta: Option<PathBuf>,
    personalizado: Option<String>,
    disposicao: Option<Painel>,
) {
    let (nome, cor) = match &escolhido {
        Some(c) => (c.nome.clone(), c.cor.clone()),
        None => (ANFITRIAO.to_string(), COR_ANFITRIAO.to_string()),
    };
    // Linha colorida por cima do terminal, como nos separadores do Firefox.
    let linha = gtk::DrawingArea::builder().content_height(3).hexpand(true).build();
    let (r, g, b) = contentor::rgb(&cor);
    linha.set_draw_func(move |_, cr, _, _| {
        cr.set_source_rgb(r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
        let _ = cr.paint();
    });
    let pagina = gtk::Box::new(gtk::Orientation::Vertical, 0);
    pagina.set_widget_name(&nome);
    pagina.add_css_class("pagina");
    pagina.append(&linha);

    let titulo = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let texto = if escolhido.is_some() { nome.as_str() } else { tr("sem contentor") };
    let rotulo = etiqueta(texto, &cor);
    rotulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    rotulo.set_width_chars(16);
    rotulo.set_max_width_chars(32);
    if let Some(n) = &personalizado {
        nomear(&rotulo, n, &cor, texto);
    }
    titulo.append(&rotulo);
    let fechar = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .has_frame(false)
        .build();
    titulo.append(&fechar);

    let indice = app.separadores.append_page(&pagina, Some(&titulo));
    app.separadores.set_tab_reorderable(&pagina, true);
    app.separadores.set_tab_detachable(&pagina, pode_arrastar());

    // Duplo clique no separador muda-lhe o nome.
    let duplo = gtk::GestureClick::new();
    let p = pagina.downgrade();
    duplo.connect_pressed(move |_, vezes, _, _| {
        if let (2, Some(p)) = (vezes, p.upgrade()) {
            if let Some(app) = dono(&p) {
                renomear(&app, &p);
            }
        }
    });
    titulo.add_controller(duplo);

    // Referências fracas à página: com fortes, o terminal nunca era libertado
    // e a shell continuava a correr depois de fechar o separador.
    let p = pagina.downgrade();
    fechar.connect_clicked(move |_| {
        if let Some(p) = p.upgrade() {
            if let Some(app) = dono(&p) {
                fechar_separador(&app, &p);
            }
        }
    });
    let arvore = match &disposicao {
        Some(d) => montar(app, &pagina, escolhido.as_ref(), d),
        None => painel(app, &pagina, escolhido.as_ref(), pedido, pasta).upcast(),
    };
    pagina.append(&arvore);

    app.separadores.set_current_page(Some(indice));
    if let Some(t) = paineis::ativo(&pagina) {
        t.grab_focus();
    }
}

fn montar(app: &Rc<App>, pagina: &gtk::Box, escolhido: Option<&Contentor>, d: &Painel) -> gtk::Widget {
    if let [a, b] = d.filhos.as_slice() {
        let p = paineis::ramo(d.vertical);
        p.set_start_child(Some(&montar(app, pagina, escolhido, a)));
        p.set_end_child(Some(&montar(app, pagina, escolhido, b)));
        p.upcast()
    } else {
        let pasta = d.pasta.clone().filter(|p| p.is_dir());
        painel(app, pagina, escolhido, None, pasta).upcast()
    }
}

/// Um terminal a correr, pronto a entrar no separador.
fn painel(
    app: &Rc<App>,
    pagina: &gtk::Box,
    escolhido: Option<&Contentor>,
    pedido: Option<Vec<String>>,
    pasta: Option<PathBuf>,
) -> gtk::Box {
    let t = terminal();
    let folha = paineis::folha(&t);
    menu_de_contexto(pagina, &t);
    let p = pagina.downgrade();
    t.connect_child_exited(move |t, _| {
        if let Some(p) = p.upgrade() {
            if let Some(app) = dono(&p) {
                fechar_painel(&app, &p, t);
            }
        }
    });

    let comando = pedido.unwrap_or_else(|| vec![contentor::shell()]);
    let argv = match escolhido {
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
                        t2.feed(format!("{}: {e}\r\n", tr("Não foi possível iniciar")).as_bytes());
                    }
                },
            );
        }
        Err(e) => t.feed(format!("koala: {e}\r\n").as_bytes()),
    }

    folha
}

fn fechar_painel(app: &Rc<App>, pagina: &gtk::Box, t: &vte::Terminal) {
    let Some(folha) = t.parent() else { return };
    match paineis::remover(&folha) {
        Some(_) => {
            if let Some(t) = paineis::ativo(pagina) {
                t.grab_focus();
            }
        }
        None => remover(app, pagina),
    }
}

/// Fecha o painel em uso, ou o separador se só tiver um.
fn fechar_atual(app: &Rc<App>, pagina: &gtk::Box) {
    let Some(t) = paineis::ativo(pagina) else { return };
    if paineis::terminais(pagina).len() < 2 {
        return fechar_separador(app, pagina);
    }
    let Some(comando) = processo::comando_ativo(&t, &contentor::shell()) else {
        return fechar_painel(app, pagina, &t);
    };
    let (fraco, pagina, t) = (Rc::downgrade(app), pagina.downgrade(), t.downgrade());
    app.confirmar.perguntar(tr("Fechar o painel?"), &[comando], move || {
        if let (Some(app), Some(pagina), Some(t)) = (fraco.upgrade(), pagina.upgrade(), t.upgrade()) {
            fechar_painel(&app, &pagina, &t);
        }
    });
}

fn dividir(app: &Rc<App>, pagina: &gtk::Box, vertical: bool) {
    let Some(atual) = paineis::ativo(pagina) else { return };
    let Some(antiga) = atual.parent() else { return };
    // Sem espaço para dois.
    let livre = if vertical { antiga.height() } else { antiga.width() };
    if livre < 160 {
        return;
    }
    // Sempre no mesmo contentor do separador: as contas não se misturam.
    let nome = pagina.widget_name().to_string();
    let escolhido = app.config.borrow().procurar(&nome).cloned();
    if escolhido.is_none() && nome != ANFITRIAO {
        return;
    }
    let nova = painel(app, pagina, escolhido.as_ref(), None, processo::pasta(&atual));
    paineis::dividir(&antiga, &nova, vertical);
    let t = nova.first_child();
    glib::idle_add_local_once(move || {
        if let Some(t) = t {
            t.grab_focus();
        }
    });
}

fn instantaneo() -> Vec<Fechado> {
    janelas()
        .iter()
        .map(|a| Fechado { janela: true, separadores: paginas(a).iter().map(retrato).collect() })
        .collect()
}

fn janelas() -> Vec<Rc<App>> {
    JANELAS.with_borrow(|j| {
        j.iter().filter_map(Weak::upgrade).filter(|a| a.separadores.n_pages() > 0).collect()
    })
}

/// Os pedidos de `koala --tab`.
fn receber_separadores() {
    let escuta = match pedido::escutar() {
        Ok(e) => e,
        Err(e) => return eprintln!("koala: --tab: {e}"),
    };
    glib::timeout_add_local(Duration::from_millis(150), move || {
        while let Some(p) = pedido::receber(&escuta) {
            let abertas = janelas();
            let Some(app) = abertas.iter().find(|a| a.janela.is_active()).or(abertas.last()) else {
                break;
            };
            let contentor = app.config.borrow().contentores.first().filter(|_| p.comando.is_none()).cloned();
            abrir_em(app, contentor, p.comando, p.pasta, p.titulo, None);
            app.janela.present();
        }
        glib::ControlFlow::Continue
    });
}

/// Cola, perguntando primeiro se o texto tiver mais de uma linha.
fn colar(t: &vte::Terminal, primario: bool) {
    if !t.is_input_enabled() {
        return;
    }
    let area = if primario { t.primary_clipboard() } else { t.clipboard() };
    let fraco = t.downgrade();
    area.read_text_async(gio::Cancellable::NONE, move |r| {
        let (Some(t), Ok(Some(texto))) = (fraco.upgrade(), r) else { return };
        let avisar = Config::carregar().map_or(true, |c| c.avisar_colar);
        let app = paineis::pagina_de(t.upcast_ref()).and_then(|p| dono(&p));
        let (true, Some(app)) = (avisar && texto.contains(['\n', '\r']), app) else {
            return t.paste_text(&texto);
        };
        let linhas = texto.lines().count().max(1);
        let amostra: Vec<String> = texto
            .lines()
            .filter(|l| !l.trim().is_empty())
            .take(3)
            .map(|l| l.chars().take(30).collect())
            .collect();
        let fraco = t.downgrade();
        app.confirmar.mostrar(
            &format!("{} ({linhas})", tr("Colar várias linhas?")),
            tr("Os comandos podem ser executados assim que forem colados."),
            tr("Colar"),
            &amostra,
            move || {
                if let Some(t) = fraco.upgrade() {
                    t.paste_text(&texto);
                    t.grab_focus();
                }
            },
        );
    });
}

/// Grava num ficheiro de texto o que está no ecrã e no histórico do terminal.
fn guardar_saida(app: &Rc<App>, pagina: &gtk::Box) {
    let Some(t) = paineis::ativo(pagina) else { return };
    let dialogo = gtk::FileDialog::builder()
        .title(tr("Guardar a saída"))
        .initial_name("koala.txt")
        .build();
    let fraco = Rc::downgrade(app);
    dialogo.save(Some(&app.janela), gio::Cancellable::NONE, move |r| {
        // Cancelar não é um erro.
        let Ok(ficheiro) = r else { return };
        let resultado = ficheiro
            .replace(None, false, gio::FileCreateFlags::PRIVATE, gio::Cancellable::NONE)
            .and_then(|saida| {
                t.write_contents_sync(&saida, vte::WriteFlags::Default, gio::Cancellable::NONE)?;
                saida.close(gio::Cancellable::NONE)
            });
        if let (Err(e), Some(app)) = (resultado, fraco.upgrade()) {
            gtk::AlertDialog::builder()
                .message(tr("Não foi possível guardar"))
                .detail(e.to_string())
                .build()
                .show(Some(&app.janela));
        }
    });
}

/// Meio em meio segundo: acerta os títulos, avisa do que terminou e grava a sessão.
fn vigiar(aplicacao: &gtk::Application, avisar: u64) {
    let fraco = aplicacao.downgrade();
    let mut ocupados: HashMap<vte::Terminal, (Instant, String)> = HashMap::new();
    let mut voltas = 0u32;
    glib::timeout_add_local(Duration::from_millis(500), move || {
        let Some(aplicacao) = fraco.upgrade() else { return glib::ControlFlow::Break };
        let shell = contentor::shell();
        let mut vivos = HashMap::new();
        for app in janelas() {
            for pagina in paginas(&app) {
                for t in paineis::terminais(&pagina) {
                    let antes = ocupados.remove(&t);
                    match (processo::comando_ativo(&t, &shell), antes) {
                        // «bwrap» é só o contentor a arrancar.
                        (Some(c), antes) if c != "bwrap" => {
                            vivos.insert(t, (antes.map_or_else(Instant::now, |a| a.0), c));
                        }
                        (_, Some((inicio, comando))) => {
                            let visto = app.janela.is_active() && pagina_atual(&app).as_ref() == Some(&pagina);
                            let durou = inicio.elapsed().as_secs();
                            if avisar > 0 && durou >= avisar && !visto {
                                avisar_fim(&aplicacao, &app, &pagina, &comando, durou);
                            }
                        }
                        _ => {}
                    }
                }
                if app.janela.is_active() && pagina_atual(&app).as_ref() == Some(&pagina) {
                    pagina.remove_css_class(tr("terminou"));
                }
                atualizar_titulo(&app, &pagina, &shell);
            }
        }
        ocupados = vivos;
        voltas += 1;
        // Sem separadores não se grava: fica o que o fecho da janela deixou.
        if voltas % 4 == 0 {
            let agora = instantaneo();
            if !agora.is_empty() {
                sessao::gravar(agora);
            }
        }
        glib::ControlFlow::Continue
    });
}

fn avisar_fim(aplicacao: &gtk::Application, app: &App, pagina: &gtk::Box, comando: &str, segundos: u64) {
    pagina.add_css_class(tr("terminou"));
    let aviso = gio::Notification::new(&format!("{comando} {}", tr("terminou")));
    let onde = rotulo_de(app, pagina).map(|r| r.text().to_string()).unwrap_or_default();
    aviso.set_body(Some(&format!("{onde}\n{} {} min {} s", tr("Demorou"), segundos / 60, segundos % 60)));
    aplicacao.send_notification(None, &aviso);
}

/// «● contentor · comando», ou a pasta quando a shell está à espera.
fn atualizar_titulo(app: &App, pagina: &gtk::Box, shell: &str) {
    let Some(rotulo) = rotulo_de(app, pagina) else { return };
    let Some(t) = paineis::ativo(pagina) else { return };
    let nome = pagina.widget_name().to_string();
    let (cor, base) = match app.config.borrow().procurar(&nome) {
        Some(c) => (c.cor.clone(), c.nome.clone()),
        None => (COR_ANFITRIAO.to_string(), tr("sem contentor").to_string()),
    };
    // Um nome escolhido pelo utilizador fica como está.
    let escolhido = rotulo.widget_name();
    let texto = if let Some(n) = escolhido.strip_prefix(PREFIXO) {
        n.to_string()
    } else {
        let detalhe = processo::comando_ativo(&t, shell).filter(|c| c != "bwrap").or_else(|| {
            let pasta = processo::pasta(&t)?;
            if pasta == crate::config::home() {
                return Some("~".into());
            }
            Some(pasta.file_name().map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned()))
        });
        detalhe.map_or_else(|| base.clone(), |d| format!("{base} · {d}"))
    };
    let marca = if !t.is_input_enabled() {
        "🔒 "
    } else if pagina.has_css_class(tr("terminou")) {
        "✔ "
    } else {
        ""
    };
    let (r, g, b) = contentor::rgb(&cor);
    let novo = format!(
        "<span foreground=\"#{r:02x}{g:02x}{b:02x}\">●</span>  {marca}{}",
        glib::markup_escape_text(&texto)
    );
    if rotulo.label() != novo {
        rotulo.set_markup(&novo);
    }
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
    let terminal = paineis::ativo(pagina);
    let paineis = pagina.last_child().filter(|w| w.is::<gtk::Paned>()).map(|w| paineis::retrato(&w));
    Separador {
        paineis,
        titulo: dono(pagina)
            .and_then(|a| rotulo_de(&a, pagina))
            .map(|r| r.widget_name().to_string())
            .filter(|n| n.starts_with(PREFIXO))
            .map(|n| n[PREFIXO.len()..].to_string()),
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
    let comandos = comandos_da_pagina(pagina);
    if comandos.is_empty() {
        guardar();
        remover(app, pagina);
        return;
    }
    let (fraco, pagina) = (Rc::downgrade(app), pagina.downgrade());
    app.confirmar.perguntar(tr("Fechar o separador?"), &comandos, move || {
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
    let iniciais = iniciais_de(&config, fechado.separadores);
    if iniciais.is_empty() {
        return;
    }
    if fechado.janela {
        if let Some(aplicacao) = app.janela.application() {
            construir(&aplicacao, config, iniciais, None);
        }
    } else {
        for (contentor, pasta, titulo, paineis) in iniciais {
            abrir_em(app, contentor, None, pasta, titulo, paineis);
        }
    }
}

fn comandos_da_pagina(pagina: &gtk::Box) -> Vec<String> {
    let shell = contentor::shell();
    paineis::terminais(pagina).iter().filter_map(|t| processo::comando_ativo(t, &shell)).collect()
}

fn comandos_ativos(app: &App) -> Vec<String> {
    paginas(app).iter().flat_map(comandos_da_pagina).collect()
}

fn menu_de_contexto(pagina: &gtk::Box, t: &vte::Terminal) {
    // Cada ação procura a janela atual do separador, que pode ter sido movido.
    let com_pagina = |fazer: fn(&Rc<App>, &gtk::Box)| -> Box<dyn Fn()> {
        let p = pagina.downgrade();
        Box::new(move || {
            if let Some(p) = p.upgrade() {
                if let Some(app) = dono(&p) {
                    fazer(&app, &p);
                }
            }
        })
    };
    let (lista, escolher) = (pagina.downgrade(), pagina.downgrade());
    menu::criar(t, menu::Acoes {
        localizar: com_pagina(|app, _| abrir_localizar(app)),
        historico: com_pagina(|app, _| abrir_historico(app)),
        renomear: com_pagina(renomear),
        mover: com_pagina(mover_para_nova_janela),
        mover_outra: com_pagina(mover_para_outra_janela),
        ha_outra: {
            let p = pagina.downgrade();
            Box::new(move || p.upgrade().and_then(|p| dono(&p)).is_some_and(|a| outra_janela(&a).is_some()))
        },
        ecra: com_pagina(|app, _| ecra_inteiro(app)),
        novo: com_pagina(novo_separador),
        janela: com_pagina(|app, p| nova_janela(app, p)),
        reabrir: com_pagina(|app, _| reabrir(app)),
        novo_contentor: com_pagina(|app, _| novo_contentor(app)),
        fechar: com_pagina(fechar_atual),
        guardar: com_pagina(guardar_saida),
        colar: {
            let fraco = t.downgrade();
            Box::new(move || {
                if let Some(t) = fraco.upgrade() {
                    colar(&t, false);
                }
            })
        },
        dividir_lado: com_pagina(|app, p| dividir(app, p, false)),
        dividir_baixo: com_pagina(|app, p| dividir(app, p, true)),
        contentores: Box::new(move || {
            lista.upgrade().and_then(|p| dono(&p))
                .map(|app| app.config.borrow().contentores.clone())
                .unwrap_or_default()
        }),
        abrir_no: Box::new(move |nome| {
            if let Some(app) = escolher.upgrade().and_then(|p| dono(&p)) {
                let escolhido = app.config.borrow().procurar(nome).cloned();
                if escolhido.is_some() {
                    abrir(&app, escolhido);
                }
            }
        }),
    });
}

/// Marca, no nome interno da etiqueta, um nome escolhido pelo utilizador.
const PREFIXO: &str = "nome:";

fn rotulo_de(app: &App, pagina: &gtk::Box) -> Option<gtk::Label> {
    app.separadores.tab_label(pagina)?.first_child().and_downcast()
}

/// Escreve o nome na etiqueta; vazio volta a mostrar o do contentor.
fn nomear(rotulo: &gtk::Label, novo: &str, cor: &str, original: &str) {
    let novo = novo.trim();
    let (r, g, b) = contentor::rgb(cor);
    rotulo.set_markup(&format!(
        "<span foreground=\"#{r:02x}{g:02x}{b:02x}\">●</span>  {}",
        glib::markup_escape_text(if novo.is_empty() { original } else { novo })
    ));
    rotulo.set_widget_name(&if novo.is_empty() { String::new() } else { format!("{PREFIXO}{novo}") });
}

fn renomear(app: &Rc<App>, pagina: &gtk::Box) {
    let Some(rotulo) = rotulo_de(app, pagina) else { return };
    let nome = pagina.widget_name().to_string();
    let (cor, original) = match app.config.borrow().procurar(&nome) {
        Some(c) => (c.cor.clone(), c.nome.clone()),
        None => (COR_ANFITRIAO.to_string(), tr("sem contentor").to_string()),
    };
    let atual = rotulo.widget_name();
    let entrada = gtk::Entry::builder()
        .text(atual.strip_prefix(PREFIXO).unwrap_or_default())
        .placeholder_text(tr("nome e Enter (vazio repõe)"))
        .max_length(40)
        .build();
    let caixa = gtk::Popover::builder().child(&entrada).build();
    caixa.set_parent(&rotulo);
    let c = caixa.downgrade();
    let r = rotulo.downgrade();
    entrada.connect_activate(move |e| {
        if let (Some(c), Some(r)) = (c.upgrade(), r.upgrade()) {
            nomear(&r, &e.text(), &cor, &original);
            c.popdown();
        }
    });
    let p = pagina.downgrade();
    caixa.connect_closed(move |c| {
        let (c, p) = (c.clone(), p.clone());
        glib::idle_add_local_once(move || {
            c.unparent();
            if let Some(t) = p.upgrade().and_then(|p| p.last_child()) {
                t.grab_focus();
            }
        });
    });
    caixa.popup();
    entrada.grab_focus();
}

/// Passa o separador, com tudo o que está a correr, para outra janela.
fn mover(origem: &App, destino: &App, pagina: &gtk::Box) {
    let (Some(titulo), Some(i)) = (origem.separadores.tab_label(pagina), origem.separadores.page_num(pagina)) else {
        return;
    };
    origem.separadores.remove_page(Some(i));
    let novo = destino.separadores.append_page(pagina, Some(&titulo));
    destino.separadores.set_tab_reorderable(pagina, true);
    destino.separadores.set_tab_detachable(pagina, pode_arrastar());
    destino.separadores.set_current_page(Some(novo));
}

/// Em X11 o GTK não termina um arrasto largado no ambiente de trabalho: o separador
/// ficava preso e invisível. Aí, muda-se de janela só pelo menu.
fn pode_arrastar() -> bool {
    gdk::Display::default().is_some_and(|d| d.type_().name() != "GdkX11Display")
}

/// A janela a seguir a esta, se houver mais do que uma.
fn outra_janela(app: &Rc<App>) -> Option<Rc<App>> {
    let abertas: Vec<Rc<App>> = JANELAS.with_borrow(|j| {
        j.iter().filter_map(Weak::upgrade).filter(|a| a.separadores.n_pages() > 0).collect()
    });
    let esta = abertas.iter().position(|a| Rc::ptr_eq(a, app))?;
    (abertas.len() > 1).then(|| abertas[(esta + 1) % abertas.len()].clone())
}

fn mover_para_outra_janela(app: &Rc<App>, pagina: &gtk::Box) {
    if let Some(destino) = outra_janela(app) {
        mover(app, &destino, pagina);
        destino.janela.present();
    }
}

fn mover_para_nova_janela(app: &Rc<App>, pagina: &gtk::Box) {
    // Com um só separador, já está numa janela só dele.
    if app.separadores.n_pages() < 2 {
        return;
    }
    if let Some(destino) = janela_vazia(app) {
        mover(app, &destino, pagina);
    }
}

fn ecra_inteiro(app: &App) {
    if app.janela.is_fullscreen() {
        app.janela.unfullscreen();
    } else {
        app.janela.fullscreen();
    }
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
    paineis::ativo(&pagina_atual(app)?)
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

fn ligar_atalhos(app: &Rc<App>) {
    let teclas = gtk::EventControllerKey::new();
    teclas.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fraco = Rc::downgrade(app);
    teclas.connect_key_pressed(move |_, tecla, codigo, estado| {
        let Some(app) = fraco.upgrade() else { return glib::Propagation::Proceed };
        // Nas Definições, a escolher um atalho novo.
        if atalhos::tratar_captura(tecla, estado) {
            return glib::Propagation::Stop;
        }
        // Shift+Insert cola pelo VTE; passa a ter o mesmo aviso.
        if tecla == gdk::Key::Insert && estado.contains(gdk::ModifierType::SHIFT_MASK) {
            if let Some(t) = terminal_atual(&app).filter(|t| t.has_focus()) {
                colar(&t, true);
                return glib::Propagation::Stop;
            }
        }
        let acao = atalhos::procurar(tecla, estado);
        // Ctrl+Shift+1..9 (fixos). Usamos a posição física da tecla (10 a 18),
        // porque com Shift o símbolo muda conforme o teclado (!, ", #...).
        let ctrl_shift = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
        let numero = (estado.contains(ctrl_shift) && (10..=18).contains(&codigo)).then(|| codigo - 10);
        // Alt+1..9: saltar para esse separador.
        let alt = estado.contains(gdk::ModifierType::ALT_MASK)
            && !estado.intersects(ctrl_shift | gdk::ModifierType::SUPER_MASK);
        let salto = (acao.is_none() && alt && (10..=18).contains(&codigo)).then(|| codigo - 10);
        if let Some(n) = salto.filter(|n| *n < app.separadores.n_pages()) {
            if !app.confirmar.aberto() {
                app.separadores.set_current_page(Some(n));
            }
            return glib::Propagation::Stop;
        }
        if acao.is_none() && numero.is_none() {
            return glib::Propagation::Proceed;
        }
        // Enquanto se confirma, os atalhos ficam parados.
        if app.confirmar.aberto() {
            return glib::Propagation::Stop;
        }
        let Some(pagina) = pagina_atual(&app) else { return glib::Propagation::Proceed };
        match acao {
            Some(acao) => executar(&app, &pagina, acao),
            None => {
                let escolhido = numero.and_then(|n| app.config.borrow().contentores.get(n as usize).cloned());
                if escolhido.is_some() {
                    abrir(&app, escolhido);
                }
                glib::Propagation::Stop
            }
        }
    });
    app.janela.add_controller(teclas);
}

fn mudar_separador(app: &App, passo: i32) {
    let total = app.separadores.n_pages() as i32;
    if let Some(i) = app.separadores.current_page() {
        app.separadores.set_current_page(Some((i as i32 + passo).rem_euclid(total) as u32));
    }
}

fn executar(app: &Rc<App>, pagina: &gtk::Box, acao: Acao) -> glib::Propagation {
    // Com o teclado numa caixa de texto, copiar, colar, etc. são os dela.
    let terminal = terminal_atual(app).filter(|t| t.has_focus());
    match (acao, terminal) {
        (Acao::Copiar, Some(t)) => t.copy_clipboard_format(vte::Format::Text),
        (Acao::Colar, Some(t)) => colar(&t, false),
        (Acao::Tudo, Some(t)) => t.select_all(),
        // Apaga a palavra anterior (envia o mesmo que Ctrl+W).
        (Acao::ApagarPalavra, Some(t)) => t.feed_child(b"\x17"),
        (Acao::Copiar | Acao::Colar | Acao::Tudo | Acao::ApagarPalavra, None) => {
            return glib::Propagation::Proceed
        }
        (Acao::NovoSeparador, _) => novo_separador(app, pagina),
        (Acao::NovaJanela, _) => nova_janela(app, pagina),
        (Acao::Reabrir, _) => reabrir(app),
        (Acao::Fechar, _) => fechar_atual(app, pagina),
        (Acao::DividirLado, _) => dividir(app, pagina, false),
        (Acao::DividirBaixo, _) => dividir(app, pagina, true),
        (Acao::Esquerda, _) => paineis::mover_foco(pagina, -1.0, 0.0),
        (Acao::Direita, _) => paineis::mover_foco(pagina, 1.0, 0.0),
        (Acao::Cima, _) => paineis::mover_foco(pagina, 0.0, -1.0),
        (Acao::Baixo, _) => paineis::mover_foco(pagina, 0.0, 1.0),
        (Acao::Renomear, _) => renomear(app, pagina),
        (Acao::Seguinte, _) => mudar_separador(app, 1),
        (Acao::Anterior, _) => mudar_separador(app, -1),
        (Acao::Localizar, _) => abrir_localizar(app),
        (Acao::Historico, _) => abrir_historico(app),
        (Acao::Ampliar, _) => tema::ampliar(Some(0.1)),
        (Acao::Reduzir, _) => tema::ampliar(Some(-0.1)),
        (Acao::TamanhoNormal, _) => tema::ampliar(None),
        (Acao::EcraInteiro, _) => ecra_inteiro(app),
        (Acao::Tema, _) => tema::seguinte(),
        (Acao::Definicoes, _) => abrir_definicoes(app),
    }
    glib::Propagation::Stop
}

fn nova_janela(app: &App, pagina: &gtk::Box) {
    let Some(aplicacao) = app.janela.application() else { return };
    let config = app.config.borrow().clone();
    let atual = config.procurar(&pagina.widget_name()).cloned();
    construir(&aplicacao, config, vec![(atual, retrato(pagina).pasta, None, None)], None);
}

fn novo_contentor(app: &Rc<App>) {
    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 10);
    for lado in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom,
                 gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        lado(caixa.upcast_ref(), 16);
    }
    let nome = gtk::Entry::builder().placeholder_text(tr("nome, ex.: cliente-x")).build();
    let cores = ["#37adff", "#00c79a", "#51cd00", "#ffcb00", "#ff9f00", "#ff613d", "#ff4bda", "#af51f5"];
    let nomes_cores = [tr("Azul"), tr("Turquesa"), tr("Verde"), tr("Amarelo"), tr("Laranja"), tr("Vermelho"), tr("Rosa"), tr("Roxo")];
    let cor = gtk::DropDown::from_strings(&nomes_cores.map(tr));
    cor.set_selected(2);
    let erro = gtk::Label::builder().wrap(true).max_width_chars(36).build();
    let criar = gtk::Button::with_label(tr("Criar e abrir"));
    criar.add_css_class("suggested-action");
    for w in [nome.upcast_ref::<gtk::Widget>(), cor.upcast_ref(), erro.upcast_ref(), criar.upcast_ref()] {
        caixa.append(w);
    }

    let dialogo = gtk::Window::builder()
        .title(tr("Novo contentor"))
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
