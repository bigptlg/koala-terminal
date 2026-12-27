//! Quem vê o que está atrás da janela é o GNOME Shell: pedimos o desfoque à
//! extensão «Koala Vidro» por D-Bus. Só enviamos o PID e o raio.

use gtk::{gio, glib, prelude::*};
use std::cell::Cell;

thread_local! {
    static ATIVO: Cell<bool> = const { Cell::new(false) };
}

/// A extensão confirmou o desfoque no último pedido?
pub fn ativo() -> bool {
    ATIVO.get()
}

/// `raio` 0 desliga. `depois` é chamado quando a resposta muda o estado.
pub fn pedir(raio: u32, depois: fn()) {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else { return };
    bus.call(
        Some("org.gnome.Shell"),
        "/ao/koala/Vidro",
        "ao.koala.Vidro",
        "Apply",
        Some(&(std::process::id(), raio).to_variant()),
        Some(glib::VariantTy::new("(b)").expect("tipo válido")),
        gio::DBusCallFlags::NONE,
        2000,
        gio::Cancellable::NONE,
        move |resposta| {
            let ativo = resposta.ok().and_then(|v| v.get::<(bool,)>()).is_some_and(|r| r.0);
            if ATIVO.replace(ativo) != ativo {
                depois();
            }
        },
    );
}
