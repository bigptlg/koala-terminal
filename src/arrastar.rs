//! Arrastar ficheiros para o terminal escreve os caminhos, já protegidos.

use gtk::prelude::*;
use gtk::{gdk, glib};
use vte::prelude::*;

/// Protege um caminho para a shell. `None` se tiver mudanças de linha ou outros
/// controlos, que poderiam executar comandos ao serem colados.
fn citar(caminho: &str) -> Option<String> {
    if caminho.chars().any(char::is_control) {
        return None;
    }
    let simples = caminho.chars().all(|c| c.is_alphanumeric() || "/._-+,@%".contains(c));
    Some(if simples && !caminho.is_empty() {
        caminho.to_string()
    } else {
        format!("'{}'", caminho.replace('\'', r"'\''"))
    })
}

pub fn ativar(t: &vte::Terminal) {
    let alvo = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let fraco = t.downgrade();
    alvo.connect_drop(move |_, valor: &glib::Value, _, _| {
        let (Some(t), Ok(lista)) = (fraco.upgrade(), valor.get::<gdk::FileList>()) else {
            return false;
        };
        let texto: String = lista
            .files()
            .iter()
            // Ficheiros remotos sem caminho local entram como endereço.
            .filter_map(|f| match f.path() {
                Some(p) => citar(p.to_str()?),
                None => citar(&f.uri()),
            })
            .map(|c| c + " ")
            .collect();
        if texto.is_empty() {
            return false;
        }
        t.paste_text(&texto);
        t.grab_focus();
        true
    });
    t.add_controller(alvo);
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn protege_caminhos() {
        assert_eq!(citar("/a/b.txt").unwrap(), "/a/b.txt");
        assert_eq!(citar("/a/o meu $x").unwrap(), "'/a/o meu $x'");
        assert_eq!(citar("/a/d'água").unwrap(), r"'/a/d'\''água'");
        assert_eq!(citar("/a/x\nrm -rf"), None);
    }
}
