//! Temas escuro, claro, imagem, vidro e azul, aplicados a todas as janelas abertas.

use crate::config::{Config, Cores};
use crate::{fundo, vidro};
use gtk::{gdk, glib, prelude::*};
use std::cell::{Cell, RefCell};
use vte::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Tema {
    Escuro,
    Claro,
    Imagem,
    Vidro,
    Azul,
}

pub const TEMAS: [Tema; 5] = [Tema::Escuro, Tema::Claro, Tema::Imagem, Tema::Vidro, Tema::Azul];

impl Tema {
    pub fn nome(self) -> &'static str {
        match self {
            Tema::Escuro => "Escuro",
            Tema::Claro => "Claro",
            Tema::Imagem => "Imagem",
            Tema::Vidro => "Vidro",
            Tema::Azul => "Azul",
        }
    }

    pub fn chave(self) -> String {
        self.nome().to_lowercase()
    }
}

thread_local! {
    static ATUAL: Cell<(Tema, f64)> = const { Cell::new((Tema::Escuro, 0.75)) };
    static RAIO: Cell<u32> = const { Cell::new(30) };
    static IMAGEM: RefCell<String> = const { RefCell::new(String::new()) };
    static FUNDOS: RefCell<Vec<glib::WeakRef<gtk::Picture>>> = const { RefCell::new(Vec::new()) };
    static CORES: RefCell<Option<Cores>> = const { RefCell::new(None) };
    static LINHAS: Cell<i64> = const { Cell::new(10_000) };
    static CURSOR: RefCell<(String, bool)> = const { RefCell::new((String::new(), true)) };
    static ZOOM: Cell<f64> = const { Cell::new(1.0) };
    static FONTE: RefCell<String> = const { RefCell::new(String::new()) };
    static CSS: gtk::CssProvider = gtk::CssProvider::new();
    static TERMINAIS: RefCell<Vec<glib::WeakRef<vte::Terminal>>> = const { RefCell::new(Vec::new()) };
}

/// Chamado uma vez, depois de o GTK arrancar.
pub fn iniciar(config: &Config) {
    // «translucido» é o nome antigo do tema Imagem.
    let gravado = if config.tema == "translucido" { "imagem" } else { &config.tema };
    let tema = TEMAS.into_iter().find(|t| t.chave() == gravado).unwrap_or(Tema::Escuro);
    ATUAL.set((tema, config.opacidade.clamp(0.2, 1.0)));
    RAIO.set(config.desfoque.min(100));
    IMAGEM.set(config.fundo.clone());
    FONTE.set(config.fonte.clone());
    ZOOM.set(config.zoom.clamp(0.5, 3.0));
    CORES.set(config.cores.clone());
    LINHAS.set(config.linhas.max(-1));
    CURSOR.set((config.cursor.clone(), config.cursor_pisca));
    if let Some(ecra) = gdk::Display::default() {
        CSS.with(|css| {
            gtk::style_context_add_provider_for_display(
                &ecra,
                css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            )
        });
    }
    aplicar_css();
    pedir_desfoque();
    // A janela pode ainda não existir no GNOME, ou a extensão ser ativada depois.
    glib::timeout_add_seconds_local(2, || {
        if ATUAL.get().0 == Tema::Vidro {
            pedir_desfoque();
        }
        glib::ControlFlow::Continue
    });
}

/// O slider vai de 0 a 100; a extensão aceita raios até 80.
fn pedir_desfoque() {
    let raio = if ATUAL.get().0 == Tema::Vidro { RAIO.get() * 4 / 5 } else { 0 };
    vidro::pedir(raio, aplicar_css);
}

/// Regista um terminal para acompanhar as mudanças de tema.
pub fn registar(t: &vte::Terminal) {
    colorir(t);
    escrever(t);
    ajustar(t);
    TERMINAIS.with_borrow_mut(|lista| {
        lista.retain(|w| w.upgrade().is_some());
        lista.push(t.downgrade());
    });
}

fn redesenhar() {
    aplicar_css();
    TERMINAIS.with_borrow(|lista| {
        for t in lista.iter().filter_map(|w| w.upgrade()) {
            colorir(&t);
        }
    });
}

fn ajustar(t: &vte::Terminal) {
    t.set_scrollback_lines(LINHAS.get() as _);
    let (forma, pisca) = cursor();
    t.set_cursor_shape(match forma.as_str() {
        "barra" => vte::CursorShape::Ibeam,
        "sublinhado" => vte::CursorShape::Underline,
        _ => vte::CursorShape::Block,
    });
    t.set_cursor_blink_mode(if pisca { vte::CursorBlinkMode::On } else { vte::CursorBlinkMode::Off });
}

fn para_cada_terminal(fazer: fn(&vte::Terminal)) {
    TERMINAIS.with_borrow(|lista| {
        for t in lista.iter().filter_map(|w| w.upgrade()) {
            fazer(&t);
        }
    });
}

pub fn linhas() -> i64 {
    LINHAS.get()
}

pub fn definir_linhas(linhas: i64) {
    LINHAS.set(linhas);
    para_cada_terminal(ajustar);
    guardar();
}

pub fn cursor() -> (String, bool) {
    CURSOR.with_borrow(Clone::clone)
}

pub fn definir_cursor(forma: &str, pisca: bool) {
    CURSOR.set((forma.to_string(), pisca));
    para_cada_terminal(ajustar);
    guardar();
}

pub fn cores_proprias() -> Option<Cores> {
    CORES.with_borrow(Clone::clone)
}

pub fn definir_cores(cores: Option<Cores>) {
    CORES.set(cores);
    redesenhar();
    guardar();
}

fn escrever(t: &vte::Terminal) {
    FONTE.with_borrow(|f| t.set_font(Some(&gtk::pango::FontDescription::from_string(f))));
    t.set_font_scale(ZOOM.get());
}

fn reescrever() {
    TERMINAIS.with_borrow(|lista| {
        for t in lista.iter().filter_map(|w| w.upgrade()) {
            escrever(&t);
        }
    });
    guardar();
}

pub fn fonte() -> String {
    FONTE.with_borrow(String::clone)
}

pub fn definir_fonte(fonte: String) {
    FONTE.set(fonte);
    reescrever();
}

/// Um passo para cima ou para baixo; `None` volta ao tamanho normal.
pub fn ampliar(passo: Option<f64>) {
    let zoom = passo.map_or(1.0, |p| ((ZOOM.get() + p) * 10.0).round() / 10.0);
    ZOOM.set(zoom.clamp(0.5, 3.0));
    reescrever();
}

/// Regista o fundo de uma janela.
pub fn registar_fundo(imagem: &gtk::Picture) {
    FUNDOS.with_borrow_mut(|lista| {
        lista.retain(|w| w.upgrade().is_some());
        lista.push(imagem.downgrade());
    });
    atualizar_fundos();
}

/// Desfoque 0 (ou sem imagem) deixa a janela realmente transparente.
fn atualizar_fundos() {
    let textura = (ATUAL.get().0 == Tema::Imagem && RAIO.get() > 0)
        .then(|| IMAGEM.with_borrow(|i| fundo::criar(i, RAIO.get())))
        .flatten();
    FUNDOS.with_borrow(|lista| {
        for imagem in lista.iter().filter_map(|w| w.upgrade()) {
            imagem.set_paintable(textura.as_ref());
            imagem.set_visible(textura.is_some());
        }
    });
}

/// Muda o tema e grava a escolha na configuração.
pub fn mudar(tema: Tema) {
    ATUAL.set((tema, ATUAL.get().1));
    redesenhar();
    pedir_desfoque();
    atualizar_fundos();
    guardar();
}

pub fn atual() -> Tema {
    ATUAL.get().0
}

pub fn opacidade() -> f64 {
    ATUAL.get().1
}

pub fn raio() -> u32 {
    RAIO.get()
}

pub fn definir_opacidade(valor: f64) {
    ATUAL.set((ATUAL.get().0, valor.clamp(0.2, 1.0)));
    mostrar_transparencia();
}

pub fn definir_raio(valor: u32) {
    RAIO.set(valor.min(100));
    mostrar_transparencia();
}

/// Mexer na opacidade ou no desfoque, fora do vidro, passa para o tema Imagem.
fn mostrar_transparencia() {
    if ATUAL.get().0 != Tema::Vidro {
        ATUAL.set((Tema::Imagem, ATUAL.get().1));
    }
    redesenhar();
    atualizar_fundos();
    pedir_desfoque();
}

/// A imagem de fundo só existe no tema Imagem.
pub fn definir_imagem(caminho: String) {
    IMAGEM.set(caminho);
    ATUAL.set((Tema::Imagem, ATUAL.get().1));
    redesenhar();
    atualizar_fundos();
    pedir_desfoque();
    guardar();
}

pub fn guardar() {
    let gravado = Config::carregar().and_then(|mut config| {
        config.tema = ATUAL.get().0.chave();
        config.opacidade = (ATUAL.get().1 * 100.0).round() / 100.0;
        config.desfoque = RAIO.get();
        config.fundo = IMAGEM.with_borrow(String::clone);
        config.fonte = fonte();
        config.zoom = ZOOM.get();
        config.cores = cores_proprias();
        config.linhas = LINHAS.get();
        (config.cursor, config.cursor_pisca) = cursor();
        config.guardar()
    });
    if let Err(e) = gravado {
        eprintln!("koala: não foi possível guardar o tema: {e}");
    }
}

pub fn seguinte() {
    let atual = TEMAS.iter().position(|t| *t == ATUAL.get().0).unwrap_or(0);
    mudar(TEMAS[(atual + 1) % TEMAS.len()]);
}

/// Texto, fundo e paleta do tema, sem as alterações do utilizador.
fn do_tema(tema: Tema) -> (gdk::RGBA, gdk::RGBA, [gdk::RGBA; 16]) {
    let cor = |hex: &str| gdk::RGBA::parse(hex).expect("cor válida");
    match tema {
        Tema::Claro => (
            cor("#1c1b22"),
            cor("#fafafa"),
            [
                "#2e3436", "#b3000c", "#2f7a00", "#8f6200", "#1f55a8", "#75437b", "#00707a", "#8a8d87",
                "#555753", "#d3131d", "#3c8a0a", "#9c6d00", "#2a6cc4", "#8f5490", "#00808c", "#5f615c",
            ],
        ),
        // Tomorrow Night Blue
        Tema::Azul => (
            cor("#ffffff"),
            cor("#002451"),
            [
                "#111111", "#ff9da4", "#d1f1a9", "#ffeead", "#bbdaff", "#ebbbff", "#99ffff", "#cccccc",
                "#7285b7", "#ff7882", "#b8f171", "#ffe580", "#80baff", "#d778ff", "#78ffff", "#ffffff",
            ],
        ),
        Tema::Escuro | Tema::Imagem | Tema::Vidro => (
            cor("#e8e8ec"),
            cor("#1c1b22"),
            [
                "#2e3436", "#cc0000", "#4e9a06", "#c4a000", "#3465a4", "#75507b", "#06989a", "#d3d7cf",
                "#555753", "#ef2929", "#8ae234", "#fce94f", "#729fcf", "#ad7fa8", "#34e2e2", "#eeeeec",
            ],
        ),
    }
    .into_paleta(cor)
}

trait IntoPaleta {
    fn into_paleta(self, cor: impl Fn(&str) -> gdk::RGBA) -> (gdk::RGBA, gdk::RGBA, [gdk::RGBA; 16]);
}

impl IntoPaleta for (gdk::RGBA, gdk::RGBA, [&str; 16]) {
    fn into_paleta(self, cor: impl Fn(&str) -> gdk::RGBA) -> (gdk::RGBA, gdk::RGBA, [gdk::RGBA; 16]) {
        (self.0, self.1, self.2.map(cor))
    }
}

/// As cores do tema atual, como ponto de partida para as personalizar.
pub fn cores_do_tema() -> Cores {
    let (letra, fundo, paleta) = do_tema(ATUAL.get().0);
    let hex = |c: gdk::RGBA| {
        let n = |v: f32| (v * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", n(c.red()), n(c.green()), n(c.blue()))
    };
    Cores { texto: hex(letra), fundo: hex(fundo), cursor: hex(letra), paleta: paleta.map(hex).to_vec() }
}

fn colorir(t: &vte::Terminal) {
    let (tema, opacidade) = ATUAL.get();
    let (mut letra, mut fundo, mut paleta) = do_tema(tema);
    if matches!(tema, Tema::Imagem | Tema::Vidro) {
        // O azul das pastas perde-se sobre fundos claros que transpareçam.
        paleta[4] = gdk::RGBA::parse("#8ab4f8").expect("cor válida");
    }
    let mut cursor = None;
    if let Some(c) = cores_proprias() {
        // Uma cor mal escrita no ficheiro deixa a do tema.
        let ler = |h: &str| gdk::RGBA::parse(h).ok();
        letra = ler(&c.texto).unwrap_or(letra);
        fundo = ler(&c.fundo).unwrap_or(fundo);
        cursor = ler(&c.cursor);
        for (destino, h) in paleta.iter_mut().zip(&c.paleta) {
            *destino = ler(h).unwrap_or(*destino);
        }
    }
    if matches!(tema, Tema::Imagem | Tema::Vidro) {
        fundo.set_alpha(opacidade as f32);
    }
    let referencias: Vec<&gdk::RGBA> = paleta.iter().collect();
    t.set_colors(Some(&letra), Some(&fundo), &referencias);
    t.set_color_cursor(cursor.as_ref());
}

fn aplicar_css() {
    let (tema, a) = ATUAL.get();
    // janela, barra de título, separadores, separador ativo, texto, menus
    let (janela, barra, abas, ativa, letra, menu) = match tema {
        Tema::Escuro => (
            "#1c1b22".to_string(), "#2b2a33".to_string(), "#23222b".to_string(),
            "#42414d", "#fbfbfe", "#2b2a33",
        ),
        Tema::Claro => (
            "#fafafa".to_string(), "#ebebef".to_string(), "#e0e0e6".to_string(),
            "#ffffff", "#15141a", "#ffffff",
        ),
        Tema::Azul => (
            "#002451".to_string(), "#001126".to_string(), "#001733".to_string(),
            "#002451", "#ffffff", "#001c40",
        ),
        // No tema Imagem e no vidro a janela é transparente; cada zona pinta o seu próprio véu.
        Tema::Imagem | Tema::Vidro => (
            "transparent".to_string(), format!("rgba(43,42,51,{a})"), format!("rgba(35,34,43,{a})"),
            "rgba(255,255,255,0.16)", "#fbfbfe", "#2b2a33",
        ),
    };
    // Num tema opaco, a janela acompanha o fundo escolhido.
    let janela = match cores_proprias() {
        Some(c) if janela != "transparent" && gdk::RGBA::parse(c.fundo.as_str()).is_ok() => c.fundo,
        _ => janela,
    };
    let css = format!(
        "window.koala {{ background: {janela}; }}
         window.koala .cor-paleta button {{ min-width: 0; padding: 2px; }}
         window.koala .conteudo {{ border-radius: 12px; }}
         window.koala.maximized .conteudo, window.koala.fullscreen .conteudo {{ border-radius: 0; }}
         window.koala headerbar {{ background: {barra}; color: {letra}; box-shadow: none; border: none; }}
         window.koala headerbar button {{ color: {letra}; background: transparent; border-color: transparent; box-shadow: none; }}
         window.koala headerbar button:hover, window.koala headerbar button:checked {{ background: {ativa}; }}
         window.koala vte-terminal {{ background: transparent; }}
         window.koala notebook, window.koala notebook > stack {{ background: transparent; border: none; }}
         window.koala notebook > header {{ background: {abas}; border: none; }}
         window.koala notebook > header tab {{ color: {letra}; }}
         window.koala notebook > header tab:checked {{ background: {ativa}; }}
         window.koala popover > contents, window.koala popover > arrow {{ background: {menu}; color: {letra}; }}
         window.koala popover button {{ color: {letra}; }}
         window.koala .folha scrollbar {{ background: transparent; border: none; }}
         window.koala paned > separator {{ background: {ativa}; }}"
    );
    let mut css = css;
    css.push_str(&css_paineis(tema));
    // A camada desfocada é retangular: cantos redondos mostrariam as pontas.
    if tema == Tema::Vidro && vidro::ativo() {
        css.push_str("window.koala .conteudo { border-radius: 0; }");
    }
    CSS.with(|p| p.load_from_string(&css));
}

/// Barra de localizar e painel de definições, nas cores do tema.
fn css_paineis(tema: Tema) -> String {
    // fundo, texto, realce (o ciano do logo), texto sobre o realce, véu dos cartões
    let (fundo, letra, realce, sobre, veu) = match tema {
        Tema::Claro => ("#ffffff", "#15141a", "#0b7f96", "#ffffff", "rgba(3,6,46,0.05)"),
        Tema::Azul => ("#001c40", "#ffffff", "#3cd2ea", "#03062e", "rgba(255,255,255,0.07)"),
        _ => ("#24232c", "#fbfbfe", "#3cd2ea", "#03062e", "rgba(255,255,255,0.06)"),
    };
    format!(
        "window.koala .flutuante, window.koala .painel {{ background: {fundo}; color: {letra};
             border: 1px solid alpha({letra}, 0.12); box-shadow: 0 10px 30px rgba(0,0,0,0.35); }}
         window.koala .flutuante {{ border-radius: 16px; padding: 10px; }}
         window.koala .painel {{ border-radius: 18px 0 0 18px; border-right-width: 0; padding: 16px 12px 12px 16px; }}
         window.koala .flutuante button, window.koala .painel button {{ color: {letra}; background: {veu};
             border: 1px solid transparent; box-shadow: none; border-radius: 10px; min-height: 26px; }}
         window.koala .flutuante button:hover, window.koala .painel button:hover {{ background: alpha({letra}, 0.13); }}
         window.koala .flutuante button.redondo, window.koala .painel button.redondo {{ background: transparent;
             border-radius: 999px; min-width: 28px; min-height: 28px; padding: 0; }}
         window.koala .flutuante button.redondo:hover, window.koala .painel button.redondo:hover {{ background: {veu}; }}
         window.koala .flutuante button.ficha {{ border-radius: 999px; padding: 0 12px; font-size: 0.88em; }}
         window.koala .flutuante button.ficha:checked {{ background: alpha({realce}, 0.18); border-color: {realce}; color: {realce}; }}
         window.koala .campo {{ background: {veu}; border: 1px solid transparent; border-radius: 999px; padding: 6px 12px; }}
         window.koala .campo:focus-within {{ border-color: {realce}; }}
         window.koala .campo.erro {{ border-color: #ff6b6b; }}
         window.koala .campo text {{ caret-color: {realce}; }}
         window.koala .apagado {{ opacity: 0.6; font-size: 0.9em; }}
         window.koala .cabecalho {{ font-size: 1.25em; font-weight: 800; }}
         window.koala .titulo {{ font-weight: 700; margin-top: 6px; }}
         window.koala .cartao {{ background: {veu}; border-radius: 14px; padding: 12px; }}
         window.koala .painel button.miniatura {{ background: transparent; padding: 4px; border-width: 2px; border-radius: 12px; font-size: 0.85em; }}
         window.koala .painel button.miniatura:checked {{ border-color: {realce}; }}
         window.koala .amostra {{ border-radius: 8px; padding: 9px; min-height: 24px; border: 1px solid alpha({letra}, 0.15); }}
         window.koala .amostra .risco {{ border-radius: 2px; background: #e8e8ec; }}
         window.koala .amostra-escuro {{ background: #1c1b22; }}
         window.koala .amostra-claro {{ background: #fafafa; }}
         window.koala .amostra-claro .risco {{ background: #1c1b22; }}
         window.koala .amostra-imagem {{ background: linear-gradient(135deg, #6a4c93, #1c1b22); }}
         window.koala .amostra-vidro {{ background: linear-gradient(135deg, rgba(120,190,220,0.55), rgba(60,70,110,0.45)); }}
         window.koala .amostra-azul {{ background: #002451; }}
         window.koala .painel scale trough {{ background-color: alpha({letra}, 0.18); background-image: none; border: none; min-height: 4px; border-radius: 999px; }}
         window.koala .painel scale highlight {{ background-color: {realce}; background-image: none; border: none; min-height: 4px; border-radius: 999px; }}
         window.koala .painel scale slider {{ background: {letra}; border: none; box-shadow: none; }}
         window.koala .painel switch {{ background: alpha({letra}, 0.2); border: none; }}
         window.koala .painel switch:checked {{ background: {realce}; }}
         window.koala popover.contexto > contents {{ background: {fundo}; color: {letra}; border-radius: 16px; font-family: sans-serif;
             padding: 10px; border: 1px solid alpha({letra}, 0.12); box-shadow: 0 10px 30px rgba(0,0,0,0.35); }}
         window.koala popover.contexto button {{ color: {letra}; background: {veu}; border: 1px solid transparent;
             box-shadow: none; border-radius: 10px; min-height: 26px; font-weight: normal; }}
         window.koala popover.contexto button:hover {{ background: alpha({letra}, 0.13); }}
         window.koala popover.contexto button:disabled {{ opacity: 0.35; }}
         window.koala popover.contexto button.mosaico {{ padding: 8px 10px; font-size: 0.85em; }}
         window.koala popover.contexto button.mosaico:hover {{ border-color: {realce}; color: {realce}; }}
         window.koala popover.contexto button.linha {{ background: transparent; padding: 4px 10px; }}
         window.koala popover.contexto button.linha:hover {{ background: {veu}; }}
         window.koala popover.contexto button.perigo:hover {{ background: rgba(255,107,107,0.16); color: #ff6b6b; }}
         window.koala popover.contexto button.principal {{ background: {realce}; color: {sobre}; font-weight: 700; }}
         window.koala popover.contexto button.ficha {{ border-radius: 999px; padding: 2px 8px; font-size: 0.88em; }}
         window.koala popover.contexto flowboxchild {{ padding: 0; }}
         window.koala popover.contexto separator {{ background: alpha({letra}, 0.12); }}
         window.koala .grupo {{ opacity: 0.55; font-size: 0.82em; font-weight: 700; margin-left: 4px; }}
         window.koala .tecla {{ opacity: 0.5; font-size: 0.82em; }}
         window.koala .endereco {{ color: {realce}; font-size: 0.9em; }}
         window.koala .veu {{ background: rgba(0,0,0,0.45); }}
         window.koala .dialogo {{ background: {fundo}; color: {letra}; border-radius: 20px; padding: 22px;
             border: 1px solid alpha({letra}, 0.12); box-shadow: 0 18px 50px rgba(0,0,0,0.45); }}
         window.koala .dialogo button {{ color: {letra}; background: {veu}; border: 1px solid transparent;
             box-shadow: none; border-radius: 999px; min-height: 32px; }}
         window.koala .dialogo button:hover {{ background: alpha({letra}, 0.13); }}
         window.koala .dialogo button:focus-visible {{ outline: 2px solid {realce}; outline-offset: 1px; }}
         window.koala .dialogo button.destruir {{ background: #e5484d; color: #ffffff; font-weight: 700; }}
         window.koala .dialogo button.destruir:hover {{ background: #f2555a; }}
         window.koala .comando {{ font-family: monospace; background: {veu}; border-radius: 999px; padding: 3px 12px; }}
         window.koala .painel button.principal {{ background: {realce}; color: {sobre}; font-weight: 700; }}"
    )
}
