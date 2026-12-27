//! O que está a correr em primeiro plano num terminal.

use std::{fs, os::fd::AsRawFd, path::PathBuf};
use vte::prelude::*;

fn grupo(t: &vte::Terminal) -> Option<i32> {
    let pty = t.pty()?;
    // SAFETY: o descritor pertence ao PTY, que está vivo durante a chamada.
    let grupo = unsafe { libc::tcgetpgrp(pty.fd().as_raw_fd()) };
    (grupo > 0).then_some(grupo)
}

/// A pasta onde o utilizador está, para abrir separadores no mesmo sítio.
pub fn pasta(t: &vte::Terminal) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{}/cwd", grupo(t)?)).ok().filter(|p| p.is_dir())
}

/// O nome do comando em execução; `None` quando a shell está só à espera.
pub fn comando_ativo(t: &vte::Terminal, shell: &str) -> Option<String> {
    let linha = fs::read(format!("/proc/{}/cmdline", grupo(t)?)).ok()?;
    let argumentos: Vec<String> = linha
        .split(|b| *b == 0)
        .filter(|a| !a.is_empty())
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    ocupado(&argumentos, shell)
}

fn nome_de(caminho: &str) -> &str {
    let nome = caminho.rsplit('/').next().unwrap_or(caminho);
    nome.trim_start_matches('-')
}

fn ocupado(argumentos: &[String], shell: &str) -> Option<String> {
    let programa = nome_de(argumentos.first()?);
    // A ponte do sudo é um guião: mostra-se o nome que o utilizador escreveu.
    if programa.starts_with("python") && argumentos.iter().take(3).any(|a| a.ends_with("/bin/sudo")) {
        return Some("sudo".into());
    }
    if programa == nome_de(shell) {
        // Uma shell sem guião é o prompt; `bash guiao.sh` é um comando.
        let mut resto = argumentos[1..].iter();
        let mut parada = true;
        while let Some(a) = resto.next() {
            if a == "--rcfile" {
                resto.next();
            } else if a == "-c" || !a.starts_with('-') {
                parada = false;
            }
        }
        if parada {
            return None;
        }
    }
    Some(programa.to_string())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn distingue_o_prompt_de_um_comando() {
        let ver = |a: &[&str]| ocupado(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "/bin/bash");
        assert_eq!(ver(&["/bin/bash", "--rcfile", "/x/.rc"]), None);
        assert_eq!(ver(&["-bash"]), None);
        assert_eq!(ver(&["sleep", "10"]).as_deref(), Some("sleep"));
        assert_eq!(ver(&["/bin/bash", "guiao.sh"]).as_deref(), Some("bash"));
        assert_eq!(ver(&["bash", "-c", "sleep 1"]).as_deref(), Some("bash"));
    }
}
