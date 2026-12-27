//! Desfoque sem extensões: o Wayland não deixa ler o que está atrás da
//! janela, por isso desenhamos nós o papel de parede (ou outra imagem)
//! desfocado, por baixo do terminal.

use gtk::{gdk, gdk_pixbuf::Pixbuf, gio, glib, prelude::*};
use std::{cell::RefCell, path::PathBuf};

/// Imagem reduzida: chega para um fundo desfocado e é rápida de processar.
#[derive(Clone)]
struct Imagem {
    pontos: Vec<u8>, // RGBA
    largura: usize,
    altura: usize,
}

thread_local! {
    static ORIGINAL: RefCell<Option<(PathBuf, Imagem)>> = const { RefCell::new(None) };
}

/// O papel de parede atual do GNOME.
fn papel_de_parede() -> Option<PathBuf> {
    let esquemas = gio::SettingsSchemaSource::default()?;
    esquemas.lookup("org.gnome.desktop.background", true)?;
    let fundo = gio::Settings::new("org.gnome.desktop.background");

    let escuro = esquemas.lookup("org.gnome.desktop.interface", true).is_some_and(|e| {
        e.has_key("color-scheme")
            && gio::Settings::new("org.gnome.desktop.interface").string("color-scheme")
                == "prefer-dark"
    });
    let chave = if escuro && fundo.settings_schema().is_some_and(|e| e.has_key("picture-uri-dark")) {
        "picture-uri-dark"
    } else {
        "picture-uri"
    };
    let caminho = gio::File::for_uri(&fundo.string(chave)).path()?;

    // Alguns fundos são um XML (muda com a hora): usamos a primeira imagem.
    if caminho.extension().is_some_and(|e| e == "xml") {
        let xml = std::fs::read_to_string(&caminho).ok()?;
        let inicio = xml.find("<file>")? + "<file>".len();
        let fim = inicio + xml[inicio..].find("</file>")?;
        return Some(PathBuf::from(xml[inicio..fim].trim()));
    }
    Some(caminho)
}

fn ler(caminho: &PathBuf) -> Option<Imagem> {
    let pix = Pixbuf::from_file_at_scale(caminho, 640, 640, true).ok()?;
    let pix = pix.add_alpha(false, 0, 0, 0).ok()?;
    let (largura, altura) = (pix.width() as usize, pix.height() as usize);
    let passo = pix.rowstride() as usize;
    let bytes = pix.read_pixel_bytes();
    let pontos = (0..altura)
        .flat_map(|y| bytes[y * passo..y * passo + largura * 4].iter().copied())
        .collect();
    Some(Imagem { pontos, largura, altura })
}

/// Média móvel ao longo de `n` pontos separados por `salto` bytes.
fn linha(origem: &[u8], destino: &mut [u8], inicio: usize, salto: usize, n: usize, raio: usize) {
    for canal in 0..4 {
        let ler = |i: isize| origem[inicio + i.clamp(0, n as isize - 1) as usize * salto + canal] as u32;
        let r = raio as isize;
        let mut soma: u32 = (-r..=r).map(ler).sum();
        for i in 0..n as isize {
            destino[inicio + i as usize * salto + canal] = (soma / (2 * raio as u32 + 1)) as u8;
            soma = soma + ler(i + r + 1) - ler(i - r);
        }
    }
}

/// Três passagens de média aproximam bem um desfoque gaussiano.
fn desfocar(imagem: &mut Imagem, raio: usize) {
    let (l, a) = (imagem.largura, imagem.altura);
    let mut meio = imagem.pontos.clone();
    for _ in 0..3 {
        for y in 0..a {
            linha(&imagem.pontos, &mut meio, y * l * 4, 4, l, raio);
        }
        for x in 0..l {
            linha(&meio, &mut imagem.pontos, x * 4, l * 4, a, raio);
        }
    }
}

/// `escolhida` vazia significa o papel de parede. `intensidade` vai de 1 a 100.
pub fn criar(escolhida: &str, intensidade: u32) -> Option<gdk::Texture> {
    let caminho = if escolhida.is_empty() {
        papel_de_parede()?
    } else {
        PathBuf::from(escolhida)
    };
    let mut imagem = ORIGINAL.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|(c, _)| *c != caminho) {
            *cache = Some((caminho.clone(), ler(&caminho)?));
        }
        cache.as_ref().map(|(_, i)| i.clone())
    })?;
    desfocar(&mut imagem, (intensidade as usize * 24).div_ceil(100).max(1));
    Some(
        gdk::MemoryTexture::new(
            imagem.largura as i32,
            imagem.altura as i32,
            gdk::MemoryFormat::R8g8b8a8,
            &glib::Bytes::from_owned(imagem.pontos),
            imagem.largura * 4,
        )
        .upcast(),
    )
}
