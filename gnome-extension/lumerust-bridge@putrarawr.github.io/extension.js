import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const SURFACE_APP_ID = 'lumerust-surface';
const DBUS_NAME = 'io.github.putrarawr.LumeRust';
const DBUS_PATH = '/io/github/putrarawr/LumeRust';
const DBUS_IFACE = 'io.github.putrarawr.LumeRust';

export default class LumeRustBridgeExtension extends Extension {
    enable() {
        this._signals = [];
        this._lastFullscreen = false;
        this._lastMaximized = false;

        this._signals.push([
            global.display,
            global.display.connect('window-created', (_display, win) => {
                this._handleWindow(win);
                this._syncWindowStates();
            }),
        ]);

        this._signals.push([
            global.display,
            global.display.connect('notify::focus-window', () => {
                this._syncWindowStates();
            }),
        ]);

        this._signals.push([
            global.window_manager,
            global.window_manager.connect('size-change', () => {
                this._syncWindowStates();
            }),
        ]);

        for (const actor of global.get_window_actors()) {
            this._handleWindow(actor.meta_window);
        }
        this._syncWindowStates();
    }

    disable() {
        for (const [obj, id] of this._signals ?? []) {
            obj.disconnect(id);
        }
        this._signals = [];
    }

    _isLumeRustWindow(win) {
        if (!win) return false;
        const wmClass = (win.get_wm_class() ?? '').toLowerCase();
        const wmInstance = (win.get_wm_class_instance() ?? '').toLowerCase();
        const title = (win.get_title() ?? '').toLowerCase();
        return (
            wmClass.includes(SURFACE_APP_ID) ||
            wmInstance.includes(SURFACE_APP_ID) ||
            title.includes('lumerust wallpaper surface')
        );
    }

    _handleWindow(win) {
        if (!this._isLumeRustWindow(win)) return;

        // Keep wallpaper surface pinned behind normal windows and across workspaces
        win.stick();
        win.make_below();

        const actor = win.get_compositor_private();
        if (actor && Main.layoutManager._backgroundGroup) {
            const parent = actor.get_parent();
            if (parent && parent !== Main.layoutManager._backgroundGroup) {
                parent.remove_child(actor);
                Main.layoutManager._backgroundGroup.add_child(actor);
            }
            actor.set_reactive(false);
        }
    }

    _syncWindowStates() {
        let hasFullscreen = false;
        let hasMaximized = false;

        for (const actor of global.get_window_actors()) {
            const win = actor.meta_window;
            if (!win || this._isLumeRustWindow(win) || win.minimized) continue;
            if (win.get_window_type() !== Meta.WindowType.NORMAL) continue;

            if (win.is_fullscreen()) {
                hasFullscreen = true;
            }
            if (win.get_maximized() === Meta.MaximizeFlags.BOTH) {
                hasMaximized = true;
            }
        }

        if (hasFullscreen !== this._lastFullscreen) {
            this._lastFullscreen = hasFullscreen;
            this._callDaemon('SetFullscreenState', hasFullscreen);
        }
        if (hasMaximized !== this._lastMaximized) {
            this._lastMaximized = hasMaximized;
            this._callDaemon('SetMaximizedState', hasMaximized);
        }
    }

    _callDaemon(method, value) {
        try {
            Gio.DBus.session.call(
                DBUS_NAME,
                DBUS_PATH,
                DBUS_IFACE,
                method,
                new GLib.Variant('(b)', [value]),
                null,
                Gio.DBusCallFlags.NO_AUTO_START,
                1000,
                null,
                () => {}
            );
        } catch (_err) {
            // Daemon may not be running yet; ignore silently
        }
    }
}
