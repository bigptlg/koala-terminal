//! Ctrl+clique abre os endereços que aparecem no terminal.

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use vte::prelude::*;

const PCRE2_CASELESS: u32 = 0x0000_0008;
const PCRE2_MULTILINE: u32 = 0x0000_0400;

// Aceita parênteses aos pares (ex.: Wikipédia) e deixa de fora a pontuação final.
const ENDERECO: &str = r#"\b(?:https?://|ftp://|mailto:|www\.)(?:\([^\s()<>"'`]*\)|[^\s()<>"'`])*(?:\([^\s()<>"'`]*\)|[^\s()<>"'`.,;:!?\]}])"#;

/// O texto do terminal não é de confiança: só abrimos estes esquemas, para que
/// uma ligação escondida não possa abrir ficheiros ou outros programas.
fn para_abrir(texto: &str) -> Option<String> {
    let minusculas = texto.to_ascii_lowercase();
    if minusculas.starts_with("www.") {
        return Some(format!("https://{texto}"));
    }
    ["http://", "https://", "ftp://", "mailto:"]
        .iter()
        .any(|e| minusculas.starts_with(e))
        .then(|| texto.to_string())
}

pub fn ativar(t: &vte::Terminal) {
    // Ligações com texto próprio (OSC 8), como as do `ls --hyperlink` ou do `gh`.
    t.set_allow_hyperlink(true);
    if let Ok(regex) = vte::Regex::for_match(ENDERECO, PCRE2_MULTILINE | PCRE2_CASELESS) {
        let marca = t.match_add_regex(&regex, 0);
        t.match_set_cursor_name(marca, "pointer");
    }

    let clique = gtk::GestureClick::new();
    clique.set_button(gdk::BUTTON_PRIMARY);
    // Antes do terminal, que de outro modo começava uma seleção.
    clique.set_propagation_phase(gtk::PropagationPhase::Capture);
    let fraco = t.downgrade();
    clique.connect_pressed(move |clique, _, x, y| {
        if !clique.current_event_state().contains(gdk::ModifierType::CONTROL_MASK) {
            return;
        }
        let Some(t) = fraco.upgrade() else { return };
        let texto = t.check_hyperlink_at(x, y).or_else(|| t.check_match_at(x, y).0);
        let Some(endereco) = texto.and_then(|s| para_abrir(&s)) else { return };
        clique.set_state(gtk::EventSequenceState::Claimed);
        let contexto = WidgetExt::display(&t).app_launch_context();
        glib::spawn_future_local(async move {
            if let Err(e) = gio::AppInfo::launch_default_for_uri_future(&endereco, Some(&contexto)).await {
                eprintln!("koala: não foi possível abrir {endereco}: {e}");
            }
        });
    });
    t.add_controller(clique);
}
