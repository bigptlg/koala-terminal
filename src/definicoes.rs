//! «Definições»: painel lateral dentro da janela, com o resultado à vista.

use crate::lingua::t as tr;
use crate::{atalhos, opcoes, predefinido, sistema, tema};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

pub struct Definicoes {
    /// A colocar por cima do terminal, num `gtk::Overlay`.
    pub raiz: gtk::Revealer,
    fechar: gtk::Button,
}

impl Definicoes {
    pub fn alternar(&self) {
        if self.aberta() {
            self.fechar.emit_clicked();
        } else {
            self.raiz.set_visible(true);
            self.raiz.set_reveal_child(true);
            self.fechar.grab_focus();
        }
    }

    pub fn aberta(&self) -> bool {
        self.raiz.reveals_child()
    }
}

fn nota(texto: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(texto)
        .wrap(true)
        .max_width_chars(34)
        .xalign(0.0)
        .build();
    label.add_css_class("apagado");
    label
}

fn titulo(pai: &gtk::Box, texto: &str) {
    let label = gtk::Label::builder().label(texto).xalign(0.0).build();
    label.add_css_class("titulo");
    pai.append(&label);
}

fn cartao(pai: &gtk::Box) -> gtk::Box {
    let cartao = gtk::Box::new(gtk::Orientation::Vertical, 10);
    cartao.add_css_class("cartao");
    pai.append(&cartao);
    cartao
}

/// Uma grelha de miniaturas, uma por tema.
fn temas(pai: &gtk::Box) -> Vec<gtk::ToggleButton> {
    let grelha = gtk::Grid::builder()
        .column_spacing(8)
        .row_spacing(8)
        .column_homogeneous(true)
        .build();
    let mut botoes: Vec<gtk::ToggleButton> = Vec::new();
    for (i, t) in tema::TEMAS.into_iter().enumerate() {
        let amostra = gtk::Box::new(gtk::Orientation::Vertical, 4);
        amostra.add_css_class("amostra");
        amostra.add_css_class(&format!("amostra-{}", t.chave()));
        for largura in [26, 44] {
            let risco = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            risco.add_css_class("risco");
            risco.set_size_request(largura, 3);
            risco.set_halign(gtk::Align::Start);
            amostra.append(&risco);
        }
        let conteudo = gtk::Box::new(gtk::Orientation::Vertical, 5);
        conteudo.append(&amostra);
        conteudo.append(&gtk::Label::new(Some(tr(t.nome()))));
        let botao = gtk::ToggleButton::builder()
            .child(&conteudo)
            .has_frame(false)
            .active(t == tema::atual())
            .css_classes(["miniatura"])
            .build();
        if let Some(primeiro) = botoes.first() {
            botao.set_group(Some(primeiro));
        }
        botao.connect_toggled(move |b| {
            if b.is_active() && tema::atual() != t {
                tema::mudar(t);
            }
        });
        grelha.attach(&botao, (i % 3) as i32, (i / 3) as i32, 1, 1);
        botoes.push(botao);
    }
    pai.append(&grelha);
    botoes
}

/// Nome e valor em cima, barra por baixo.
fn deslizador(pai: &gtk::Box, nome: &str, min: f64, valor: f64, mudar: fn(f64)) -> gtk::Box {
    let rotulo = gtk::Label::builder().label(nome).xalign(0.0).hexpand(true).build();
    let numero = gtk::Label::new(Some(&format!("{valor:.0}%")));
    numero.add_css_class("apagado");
    let cabecalho = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    cabecalho.append(&rotulo);
    cabecalho.append(&numero);
    let escala = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, 100.0, 1.0);
    escala.set_value(valor);
    escala.connect_value_changed(move |e| {
        numero.set_text(&format!("{:.0}%", e.value()));
        mudar(e.value());
    });
    let grupo = gtk::Box::new(gtk::Orientation::Vertical, 2);
    grupo.append(&cabecalho);
    grupo.append(&escala);
    pai.append(&grupo);
    grupo
}

fn escolher_imagem(pai: Option<gtk::Window>) {
    let filtro = gtk::FileFilter::new();
    filtro.set_name(Some(tr("Imagens")));
    filtro.add_pixbuf_formats();
    let filtros = gio::ListStore::new::<gtk::FileFilter>();
    filtros.append(&filtro);
    gtk::FileDialog::builder().title(tr("Imagem de fundo")).filters(&filtros).build().open(
        pai.as_ref(),
        gio::Cancellable::NONE,
        |resultado| {
            if let Some(caminho) = resultado.ok().and_then(|f| f.path()) {
                tema::definir_imagem(caminho.to_string_lossy().into_owned());
            }
        },
    );
}

fn aparencia(pai: &gtk::Box, raiz: &gtk::Revealer) {
    titulo(pai, tr("Tema"));
    let miniaturas = temas(pai);

    let ajustes = cartao(pai);
    let opacidade = deslizador(&ajustes, tr("Opacidade"), 20.0, tema::opacidade() * 100.0, |v| {
        tema::definir_opacidade(v / 100.0)
    });
    let raio = deslizador(&ajustes, tr("Desfoque"), 0.0, tema::raio() as f64, |v| {
        tema::definir_raio(v.round() as u32)
    });

    let imagem = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    imagem.set_homogeneous(true);
    let escolher = gtk::Button::with_label(tr("Escolher imagem…"));
    let repor = gtk::Button::with_label(tr("Papel de parede"));
    imagem.append(&escolher);
    imagem.append(&repor);
    ajustes.append(&imagem);
    repor.connect_clicked(|_| tema::definir_imagem(String::new()));
    escolher.connect_clicked(move |b| escolher_imagem(b.root().and_downcast::<gtk::Window>()));

    let aviso = nota("");
    ajustes.append(&aviso);
    let instalar = gtk::Button::with_label(tr("Instalar o desfoque"));
    ajustes.append(&instalar);
    let a = aviso.clone();
    instalar.connect_clicked(move |botao| match sistema::instalar_vidro() {
        Ok(()) => {
            a.set_text(tr("Instalado. Termine a sessão e volte a entrar."));
            botao.set_sensitive(false);
        }
        Err(e) => a.set_text(&format!("{}: {e}", tr("Não foi possível instalar"))),
    });

    // Só aparecem as opções que têm efeito no tema escolhido.
    let atualizar = move || {
        let atual = tema::atual();
        let com_imagem = atual == tema::Tema::Imagem;
        let vidro = atual == tema::Tema::Vidro;
        ajustes.set_visible(com_imagem || vidro);
        opacidade.set_visible(com_imagem || vidro);
        raio.set_visible(com_imagem || vidro);
        imagem.set_visible(com_imagem);
        aviso.set_visible(vidro);
        instalar.set_visible(vidro && !crate::vidro::ativo());
        // Isto repete-se: não apagar a mensagem de «Instalado».
        if instalar.is_sensitive() {
            aviso.set_text(if crate::vidro::ativo() {
                tr("Desfoque ativo.")
            } else {
                tr("Sem desfoque: falta a extensão.")
            });
        }
    };
    atualizar();
    // O tema também muda por atalho e pelo menu, e a extensão responde mais tarde.
    let fraco = raiz.downgrade();
    glib::timeout_add_local(std::time::Duration::from_millis(300), move || {
        let Some(raiz) = fraco.upgrade() else { return glib::ControlFlow::Break };
        if raiz.reveals_child() {
            if let Some(i) = tema::TEMAS.iter().position(|t| *t == tema::atual()) {
                miniaturas[i].set_active(true);
            }
            atualizar();
        }
        glib::ControlFlow::Continue
    });
}

fn secao_texto(pai: &gtk::Box) {
    titulo(pai, tr("Texto"));
    let cartao = cartao(pai);
    // Num terminal só fazem sentido os tipos de letra de largura fixa.
    let filtro = gtk::CustomFilter::new(|item| {
        item.downcast_ref::<gtk::pango::FontFamily>()
            .map(|f| f.is_monospace())
            .or_else(|| item.downcast_ref::<gtk::pango::FontFace>().map(|f| f.family().is_monospace()))
            .unwrap_or(false)
    });
    let dialogo = gtk::FontDialog::builder().title(tr("Tipo de letra")).filter(&filtro).build();
    let botao = gtk::FontDialogButton::new(Some(dialogo));
    botao.set_font_desc(&gtk::pango::FontDescription::from_string(&tema::fonte()));
    botao.connect_font_desc_notify(|b| {
        if let Some(fonte) = b.font_desc() {
            tema::definir_fonte(fonte.to_string());
        }
    });
    cartao.append(&botao);
    cartao.append(&nota(tr("Para ampliar e repor, veja Atalhos.")));
}

/// Alterna entre o Koala e o terminal do sistema no Ctrl+Alt+T.
fn secao_sistema(pai: &gtk::Box) {
    titulo(pai, tr("Sistema"));
    let cartao_terminal = cartao(pai);
    let interruptor = gtk::Switch::builder()
        .active(predefinido::ativo())
        .valign(gtk::Align::Center)
        .build();
    let nome = gtk::Label::builder()
        .label(tr("Koala como terminal"))
        .xalign(0.0)
        .hexpand(true)
        .build();
    let topo = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    topo.append(&nome);
    topo.append(&interruptor);
    let estado = nota(tr("Ctrl+Alt+T e terminal predefinido."));
    cartao_terminal.append(&topo);
    cartao_terminal.append(&estado);
    let e = estado.clone();
    interruptor.connect_state_set(move |interruptor, ligar| {
        // Também é chamado quando repomos a posição depois de um erro.
        if ligar == predefinido::ativo() {
            return glib::Propagation::Proceed;
        }
        let (resultado, feito) = if ligar {
            (predefinido::ativar(), tr("O Ctrl+Alt+T abre o Koala. Termine a sessão para os outros programas."))
        } else {
            (predefinido::repor(), tr("Terminal nativo reposto."))
        };
        match resultado {
            Ok(()) => e.set_text(feito),
            Err(erro) => {
                e.set_text(&format!("{}: {erro}", tr("Não foi possível mudar")));
                let interruptor = interruptor.clone();
                glib::idle_add_local_once(move || interruptor.set_active(predefinido::ativo()));
            }
        }
        glib::Propagation::Proceed
    });

    if sistema::contentores_prontos() {
        return;
    }
    let cartao_contentores = cartao(pai);
    let aviso = nota(tr("Para usar os contentores falta preparar o sistema (uma só vez)."));
    let preparar = gtk::Button::with_label(tr("Preparar o sistema"));
    preparar.add_css_class("principal");
    cartao_contentores.append(&aviso);
    cartao_contentores.append(&preparar);
    preparar.connect_clicked(move |botao| {
        botao.set_sensitive(false);
        aviso.set_text(tr("A instalar…"));
        let (a, botao) = (aviso.clone(), botao.clone());
        sistema::preparar(move |pronto| {
            botao.set_sensitive(!pronto);
            a.set_text(if pronto {
                tr("Pronto. Abra um novo separador.")
            } else {
                tr("Não foi possível preparar. Tente novamente.")
            });
        });
    });
}

/// Cria o painel (escondido). `ao_fechar` devolve o teclado ao terminal.
pub fn criar(ao_fechar: impl Fn() + 'static) -> Definicoes {
    let cabecalho = gtk::Label::builder().label(tr("Definições")).xalign(0.0).hexpand(true).build();
    cabecalho.add_css_class("cabecalho");
    let fechar = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .tooltip_text(tr("Fechar (Esc)"))
        .has_frame(false)
        .css_classes(["redondo"])
        .build();
    let topo = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    topo.append(&cabecalho);
    topo.append(&fechar);

    let corpo = gtk::Box::new(gtk::Orientation::Vertical, 10);
    corpo.set_margin_end(4);
    let rolar = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&corpo)
        .build();

    let painel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    painel.add_css_class("painel");
    painel.set_size_request(320, -1);
    painel.append(&topo);
    painel.append(&rolar);
    let raiz = gtk::Revealer::builder()
        .child(&painel)
        .transition_type(gtk::RevealerTransitionType::SlideLeft)
        .halign(gtk::Align::End)
        .visible(false)
        .build();

    aparencia(&corpo, &raiz);
    secao_texto(&corpo);
    opcoes::juntar(&corpo);
    secao_sistema(&corpo);
    let criador = nota(tr("Criado por Pedro de Oliveira"));
    criador.set_xalign(0.5);
    criador.set_margin_top(8);
    corpo.append(&criador);

    let r = raiz.downgrade();
    fechar.connect_clicked(move |_| {
        if let Some(r) = r.upgrade() {
            r.set_reveal_child(false);
            r.set_visible(false);
            tema::guardar();
            atalhos::cancelar_captura();
            ao_fechar();
        }
    });
    let teclas = gtk::EventControllerKey::new();
    let f = fechar.downgrade();
    teclas.connect_key_pressed(move |_, tecla, _, _| {
        match f.upgrade() {
            Some(f) if tecla == gdk::Key::Escape => {
                f.emit_clicked();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    raiz.add_controller(teclas);

    Definicoes { raiz, fechar }
}
