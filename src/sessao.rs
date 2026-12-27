//! Os separadores abertos, para os repor no arranque seguinte.

use crate::contentor;
use crate::fechados::Fechado;
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, fs, os::fd::AsRawFd, path::PathBuf};

#[derive(Serialize, Deserialize, Default)]
struct Sessao {
    #[serde(default)]
    janelas: Vec<Fechado>,
}

thread_local! {
    static TRINCO: RefCell<Option<fs::File>> = const { RefCell::new(None) };
    static ULTIMA: RefCell<String> = const { RefCell::new(String::new()) };
}

fn ficheiro() -> PathBuf {
    contentor::pasta(".sessao.toml")
}

/// Só o primeiro Koala aberto repõe e grava a sessão; senão, um segundo
/// duplicava os separadores e gravava por cima.
pub fn reclamar() -> bool {
    if fs::create_dir_all(contentor::pasta("")).is_err() {
        return false;
    }
    let Ok(f) = fs::File::create(contentor::pasta(".sessao.lock")) else { return false };
    // SAFETY: o descritor está aberto; o trinco dura enquanto o ficheiro viver.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return false;
    }
    TRINCO.set(Some(f));
    true
}

fn dono() -> bool {
    TRINCO.with_borrow(Option::is_some)
}

pub fn ler() -> Vec<Fechado> {
    fs::read_to_string(ficheiro())
        .ok()
        .and_then(|t| toml::from_str::<Sessao>(&t).ok())
        .unwrap_or_default()
        .janelas
}

pub fn gravar(janelas: Vec<Fechado>) {
    if !dono() {
        return;
    }
    let Ok(texto) = toml::to_string(&Sessao { janelas }) else { return };
    if ULTIMA.with_borrow(|u| *u == texto) {
        return;
    }
    // Escrever ao lado e mudar o nome: um corte de energia não a deixa a meio.
    let temporario = ficheiro().with_extension("novo");
    if fs::write(&temporario, &texto).and_then(|()| fs::rename(&temporario, ficheiro())).is_ok() {
        ULTIMA.set(texto);
    }
}
