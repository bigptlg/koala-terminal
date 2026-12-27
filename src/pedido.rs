//! Argumentos da linha de comandos que abrem terminais, e a entrega de `--tab`
//! ao Koala já aberto.

use crate::contentor;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::{net::Shutdown, path::PathBuf, time::Duration};

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct Pedido {
    pub separador: bool,
    pub pasta: Option<PathBuf>,
    pub titulo: Option<String>,
    pub comando: Option<Vec<String>>,
}

/// `None` se não forem argumentos para abrir um terminal (ex.: `koala lista`).
pub fn ler(args: &[String]) -> Option<Pedido> {
    let mut p = Pedido::default();
    let mut resto = args.iter();
    while let Some(a) = resto.next() {
        let (opcao, junto) = match a.split_once('=') {
            Some((o, v)) if o.starts_with("--") => (o, Some(v.to_string())),
            _ => (a.as_str(), None),
        };
        match opcao {
            "--tab" if junto.is_none() => p.separador = true,
            "--working-directory" => p.pasta = Some(junto.or_else(|| resto.next().cloned())?.into()),
            "--title" => p.titulo = Some(junto.or_else(|| resto.next().cloned())?),
            "-e" | "-x" | "--" if junto.is_none() => {
                let comando: Vec<String> = resto.by_ref().cloned().collect();
                p.comando = Some(match comando.as_slice() {
                    [] => return None,
                    // Um único texto com espaços é uma linha de comandos.
                    [linha] if linha.contains(' ') => vec!["sh".into(), "-c".into(), linha.clone()],
                    _ => comando,
                });
            }
            _ => return None,
        }
    }
    Some(p)
}

// Nesta pasta os contentores não entram: um programa lá dentro não pode pedir
// ao Koala que corra comandos cá fora.
fn caminho() -> PathBuf {
    contentor::pasta(".abas.sock")
}

/// `true` se o Koala já aberto recebeu o pedido.
pub fn entregar(p: &Pedido) -> bool {
    let tentar = || -> io::Result<bool> {
        let mut l = UnixStream::connect(caminho())?;
        l.set_read_timeout(Some(Duration::from_secs(3)))?;
        l.write_all(toml::to_string(p).map_err(io::Error::other)?.as_bytes())?;
        l.shutdown(Shutdown::Write)?;
        let mut resposta = String::new();
        l.read_to_string(&mut resposta)?;
        Ok(resposta == "ok")
    };
    tentar().unwrap_or(false)
}

/// Só o dono do trinco da sessão chama isto, por isso o socket antigo é lixo.
pub fn escutar() -> io::Result<UnixListener> {
    let _ = std::fs::remove_file(caminho());
    let l = UnixListener::bind(caminho())?;
    l.set_nonblocking(true)?;
    Ok(l)
}

pub fn receber(l: &UnixListener) -> Option<Pedido> {
    let (mut c, _) = l.accept().ok()?;
    c.set_nonblocking(false).ok()?;
    c.set_read_timeout(Some(Duration::from_millis(500))).ok()?;
    let mut texto = String::new();
    (&mut c).take(65536).read_to_string(&mut texto).ok()?;
    let pedido = toml::from_str(&texto).ok()?;
    c.write_all(b"ok").ok()?;
    Some(pedido)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn de(a: &[&str]) -> Option<Pedido> {
        ler(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn le_os_argumentos() {
        let p = de(&["--tab", "--title=Ola", "--working-directory", "/tmp", "--", "ls", "--tab"]).unwrap();
        assert!(p.separador);
        assert_eq!(p.titulo.as_deref(), Some("Ola"));
        assert_eq!(p.pasta, Some("/tmp".into()));
        assert_eq!(p.comando, Some(vec!["ls".into(), "--tab".into()]));
        assert_eq!(de(&["lista"]), None);
        assert_eq!(de(&["--title"]), None);
        assert_eq!(de(&["-e"]), None);
    }
}
