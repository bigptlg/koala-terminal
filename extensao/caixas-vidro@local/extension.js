// Adaptado da extensão «RustyFiles Glass» (MIT, ver LICENSE).
import Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import St from 'gi://St';
import Meta from 'gi://Meta';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const APP = 'ao.caixas.Terminal';
const xml = `<node><interface name="ao.caixas.Vidro">
<method name="Apply"><arg type="u" direction="in"/><arg type="u" direction="in"/>
<arg type="b" direction="out"/></method></interface></node>`;

export default class CaixasVidro extends Extension {
    enable() {
        this._layers = new Map();
        this._bus = Gio.DBusExportedObject.wrapJSObject(xml, this);
        this._bus.export(Gio.DBus.session, '/ao/caixas/Vidro');
    }

    // Põe (raio > 0) ou tira (raio 0) o desfoque das janelas do processo.
    Apply(pid, radius) {
        let active = false;
        for (const actor of global.get_window_actors()) {
            const win = actor.meta_window;
            if (!win || win.get_pid() !== pid || win.get_window_type() !== Meta.WindowType.NORMAL)
                continue;
            if (win.get_wm_class() !== APP && win.get_gtk_application_id() !== APP)
                continue;
            if (!radius) {
                this._remove(actor);
                continue;
            }
            let record = this._layers.get(actor);
            if (!record)
                record = this._add(actor, win);
            const r = Math.min(radius, 80);
            if (record.effect.radius !== r) {
                record.effect.radius = r;
                record.layer.queue_redraw();
            }
            active = true;
        }
        return active;
    }

    _add(actor, win) {
        const layer = new St.Widget({reactive: false, can_focus: false,
            style: 'background-color: rgba(0,0,0,0.005);'});
        const effect = new Shell.BlurEffect({mode: Shell.BlurMode.BACKGROUND, brightness: 1.0});
        layer.add_effect(effect);
        // A janela inclui margens de sombra: o desfoque cobre só a moldura.
        const resize = () => {
            const frame = win.get_frame_rect();
            const buffer = win.get_buffer_rect();
            layer.set_position(frame.x - buffer.x, frame.y - buffer.y);
            layer.set_size(frame.width, frame.height);
        };
        actor.insert_child_at_index(layer, 0);
        const record = {layer, effect, signals: [
            [actor, actor.connect('destroy', () => this._remove(actor, true))],
            [win, win.connect('size-changed', resize)],
            [actor, actor.connect('notify::width', resize)],
        ]};
        this._layers.set(actor, record);
        resize();
        return record;
    }

    _remove(actor, destroying = false) {
        const record = this._layers.get(actor);
        if (!record)
            return;
        this._layers.delete(actor);
        for (const [object, id] of record.signals) {
            if (!destroying || object !== actor)
                object.disconnect(id);
        }
        if (!destroying)
            record.layer.destroy();
    }

    disable() {
        this._bus.unexport();
        this._bus = null;
        for (const actor of [...this._layers.keys()])
            this._remove(actor);
        this._layers = null;
    }
}
