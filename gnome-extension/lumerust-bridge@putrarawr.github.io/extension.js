import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Graphene from 'gi://Graphene';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import { Extension, InjectionManager } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Background from 'resource:///org/gnome/shell/ui/background.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Workspace from 'resource:///org/gnome/shell/ui/workspace.js';
import * as WorkspaceThumbnail from 'resource:///org/gnome/shell/ui/workspaceThumbnail.js';

const SURFACE_TAG = 'io.github.putrarawr.LumeRustSurface';
const SURFACE_APP_ID = 'lumerust-surface';
const DBUS_NAME = 'io.github.putrarawr.LumeRust';
const DBUS_PATH = '/io/github/putrarawr/LumeRust';
const DBUS_IFACE = 'io.github.putrarawr.LumeRust';
const POLL_INTERVAL_MS = 500;
const FADE_MS = 600;

function isLumeRustWindow(win) {
    if (!win) return false;
    const title = win.get_title?.() ?? win.title ?? '';
    const wmClass = (win.get_wm_class?.() ?? '').toLowerCase();
    const wmInstance = (win.get_wm_class_instance?.() ?? '').toLowerCase();
    return (
        title.includes(SURFACE_TAG) ||
        wmClass.includes(SURFACE_APP_ID) ||
        wmInstance.includes(SURFACE_APP_ID)
    );
}

const LiveWallpaperClone = GObject.registerClass(
    class LiveWallpaperClone extends St.Widget {
        constructor(backgroundActor, getAllWindowActors) {
            super({
                layout_manager: new Clutter.BinLayout(),
                width: backgroundActor.width,
                height: backgroundActor.height,
                x_expand: true,
                y_expand: true,
                opacity: 0,
                reactive: false,
            });

            this._backgroundActor = backgroundActor;
            this._monitorIndex = backgroundActor.monitor ?? 0;
            this._getAllWindowActors = getAllWindowActors;
            this._isDisposed = false;
            this._pollId = 0;
            this._clone = null;
            this._sourceDestroyId = 0;

            backgroundActor.layout_manager = new Clutter.BinLayout();
            backgroundActor.add_child(this);

            this.connect('destroy', () => {
                this._isDisposed = true;
                this._clearPoll();
                this._destroyClone();
            });

            this._attachRenderer();
        }

        _clearPoll() {
            if (this._pollId) {
                GLib.source_remove(this._pollId);
                this._pollId = 0;
            }
        }

        _destroyClone() {
            if (this._clone) {
                if (this._sourceDestroyId && this._clone.source) {
                    try {
                        this._clone.source.disconnect(this._sourceDestroyId);
                    } catch (_e) {
                        // Source already finalized
                    }
                    this._sourceDestroyId = 0;
                }
                this._clone.set_source(null);
                this._clone.destroy();
                this._clone = null;
            }
        }

        _findRendererActor() {
            const actors = this._getAllWindowActors().filter(actor =>
                isLumeRustWindow(actor.meta_window)
            );
            if (actors.length === 0) return null;

            const exact = actors.find(
                actor => actor.meta_window.get_monitor?.() === this._monitorIndex
            );
            return exact ?? actors[0];
        }

        _attachRenderer() {
            if (this._isDisposed) return;

            const attempt = () => {
                if (this._isDisposed) {
                    this._pollId = 0;
                    return GLib.SOURCE_REMOVE;
                }

                const renderer = this._findRendererActor();
                if (!renderer) {
                    return GLib.SOURCE_CONTINUE;
                }

                this._destroyClone();
                // Stretch the clone over the whole monitor background. Mutter may clamp
                // the renderer window to the work area (minus top bar), which used to
                // leave a strip of the static GNOME wallpaper visible at the bottom.
                this._clone = new Clutter.Clone({
                    source: renderer,
                    pivot_point: new Graphene.Point({ x: 0.5, y: 0.5 }),
                    x_expand: true,
                    y_expand: true,
                    x_align: Clutter.ActorAlign.FILL,
                    y_align: Clutter.ActorAlign.FILL,
                    width: this._backgroundActor.width,
                    height: this._backgroundActor.height,
                });

                this._clone.connect('destroy', () => {
                    this._clone = null;
                });

                this._sourceDestroyId = renderer.connect('destroy', () => {
                    this._sourceDestroyId = 0;
                    this.opacity = 0;
                    if (this._clone) {
                        this._clone.set_source(null);
                        this._clone.destroy();
                        this._clone = null;
                    }
                    if (!this._isDisposed) {
                        this._attachRenderer();
                    }
                });

                this.add_child(this._clone);
                this.ease({
                    opacity: 255,
                    duration: FADE_MS,
                    mode: Clutter.AnimationMode.EASE_OUT_QUAD,
                });

                this._backgroundActor?.queue_redraw?.();
                renderer.queue_redraw?.();
                GLib.timeout_add(GLib.PRIORITY_DEFAULT, 200, () => {
                    if (!this._isDisposed) {
                        this._backgroundActor?.queue_redraw?.();
                    }
                    return GLib.SOURCE_REMOVE;
                });

                this._pollId = 0;
                return GLib.SOURCE_REMOVE;
            };

            if (attempt() === GLib.SOURCE_CONTINUE) {
                this._clearPoll();
                this._pollId = GLib.timeout_add(
                    GLib.PRIORITY_DEFAULT,
                    POLL_INTERVAL_MS,
                    attempt
                );
            }
        }
    }
);

export default class LumeRustBridgeExtension extends Extension {
    enable() {
        this._injectionManager = new InjectionManager();
        this._getAllWindowActors = () => global.get_window_actors();
        this._wallpaperActors = new Set();
        this._managedWindows = new Map();
        this._signals = [];
        this._lastFullscreen = false;
        this._lastMaximized = false;

        this._installOverrides();
        this._connectWindowSignals();

        for (const actor of this._getAllWindowActors()) {
            this._manageIfLumeRust(actor.meta_window);
        }

        this._reloadBackgrounds();
        this._syncWindowStates();
    }

    disable() {
        for (const [obj, id] of this._signals ?? []) {
            try {
                obj.disconnect(id);
            } catch (_e) {
                // Ignore disconnected objects
            }
        }
        this._signals = [];

        for (const [win, ids] of this._managedWindows ?? []) {
            for (const id of ids) {
                try {
                    win.disconnect(id);
                } catch (_e) {
                    // Ignore closed windows
                }
            }
        }
        this._managedWindows?.clear();

        if (this._injectionManager) {
            this._injectionManager.clear();
            this._injectionManager = null;
        }

        this._reloadBackgrounds();
    }

    _installOverrides() {
        const self = this;

        this._injectionManager.overrideMethod(
            Shell.Global.prototype,
            'get_window_actors',
            originalMethod => {
                self._getAllWindowActors = () => originalMethod.call(global);
                return function () {
                    return originalMethod
                        .call(this)
                        .filter(actor => !isLumeRustWindow(actor.meta_window));
                };
            }
        );

        this._injectionManager.overrideMethod(
            Background.BackgroundManager.prototype,
            '_createBackgroundActor',
            originalMethod => {
                return function () {
                    const backgroundActor = originalMethod.call(this);
                    const isLockScreen =
                        this._container?.style_class?.includes('screen-shield-background') ??
                        false;
                    if (isLockScreen) {
                        return backgroundActor;
                    }

                    const cloneActor = new LiveWallpaperClone(
                        backgroundActor,
                        self._getAllWindowActors
                    );
                    this._lumeRustWallpaper = cloneActor;
                    self._wallpaperActors.add(cloneActor);
                    cloneActor.connect('destroy', actor => {
                        self._wallpaperActors.delete(actor);
                        if (this._lumeRustWallpaper === actor) {
                            this._lumeRustWallpaper = null;
                        }
                    });
                    return backgroundActor;
                };
            }
        );

        this._injectionManager.overrideMethod(
            Workspace.Workspace.prototype,
            '_isOverviewWindow',
            originalMethod => {
                return function (window) {
                    if (isLumeRustWindow(window)) return false;
                    return originalMethod.call(this, window);
                };
            }
        );

        this._injectionManager.overrideMethod(
            WorkspaceThumbnail.WorkspaceThumbnail.prototype,
            '_isOverviewWindow',
            originalMethod => {
                return function (window) {
                    if (isLumeRustWindow(window)) return false;
                    return originalMethod.call(this, window);
                };
            }
        );

        this._injectionManager.overrideMethod(
            Meta.Display.prototype,
            'get_tab_list',
            originalMethod => {
                return function (type, workspace) {
                    return originalMethod
                        .call(this, type, workspace)
                        .filter(metaWindow => !isLumeRustWindow(metaWindow));
                };
            }
        );

        this._injectionManager.overrideMethod(
            Shell.WindowTracker.prototype,
            'get_window_app',
            originalMethod => {
                return function (window) {
                    if (isLumeRustWindow(window)) return null;
                    return originalMethod.call(this, window);
                };
            }
        );

        this._injectionManager.overrideMethod(
            Shell.App.prototype,
            'get_windows',
            originalMethod => {
                return function () {
                    return originalMethod
                        .call(this)
                        .filter(metaWindow => !isLumeRustWindow(metaWindow));
                };
            }
        );

        this._injectionManager.overrideMethod(
            Shell.App.prototype,
            'get_n_windows',
            _originalMethod => {
                return function () {
                    return this.get_windows().length;
                };
            }
        );

        this._injectionManager.overrideMethod(
            Shell.AppSystem.prototype,
            'get_running',
            originalMethod => {
                return function () {
                    return originalMethod
                        .call(this)
                        .filter(app => app.get_n_windows() > 0);
                };
            }
        );
    }

    _connectWindowSignals() {
        this._signals.push([
            global.window_manager,
            global.window_manager.connect_after('map', (_wm, windowActor) => {
                const win = windowActor?.get_meta_window?.();
                this._manageIfLumeRust(win);
                this._syncWindowStates();
            }),
        ]);

        this._signals.push([
            global.display,
            global.display.connect('window-created', (_display, win) => {
                this._manageIfLumeRust(win);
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
    }

    _manageIfLumeRust(win) {
        if (!isLumeRustWindow(win) || this._managedWindows.has(win)) return;

        let readyToMinimize = false;
        const keepLow = () => {
            try {
                if (win.above) win.unmake_above();
                win.lower();
                if (readyToMinimize && !win.minimized) {
                    win.minimize();
                }
            } catch (_e) {
                // Window might be closing
            }
        };

        const ids = [];
        const actor = win.get_compositor_private?.();
        if (actor) {
            const ffId = actor.connect('first-frame', () => {
                readyToMinimize = true;
                keepLow();
                try {
                    actor.disconnect(ffId);
                } catch (_e) {
                    // Ignore
                }
            });
        }
        GLib.timeout_add(GLib.PRIORITY_DEFAULT, 350, () => {
            readyToMinimize = true;
            keepLow();
            return GLib.SOURCE_REMOVE;
        });

        ids.push(win.connect_after('shown', keepLow));
        ids.push(win.connect_after('raised', () => {
            try {
                win.lower();
            } catch (_e) {
                // Ignore
            }
        }));
        ids.push(win.connect('notify::above', () => {
            try {
                if (win.above) win.unmake_above();
            } catch (_e) {
                // Ignore
            }
        }));
        ids.push(win.connect('notify::minimized', () => {
            try {
                if (readyToMinimize && !win.minimized) win.minimize();
            } catch (_e) {
                // Ignore
            }
        }));
        ids.push(win.connect('unmanaged', () => {
            this._managedWindows.delete(win);
        }));

        this._managedWindows.set(win, ids);
        keepLow();
    }

    _reloadBackgrounds() {
        for (const actor of this._wallpaperActors) {
            try {
                actor.destroy();
            } catch (_e) {
                // Ignore
            }
        }
        this._wallpaperActors.clear();

        global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            try {
                Main.layoutManager._updateBackgrounds();
                Main.overview?._overview?._controls?._workspacesDisplay?._updateWorkspacesViews?.();
                if (Main.extensionManager?._enabledExtensions?.includes('blur-my-shell@aunetx')) {
                    Main.layoutManager.emit('monitors-changed');
                }
            } catch (_e) {
                // Shell might be shutting down
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    _syncWindowStates() {
        let hasFullscreen = false;
        let hasMaximized = false;

        for (const actor of this._getAllWindowActors()) {
            const win = actor.meta_window;
            if (!win || isLumeRustWindow(win) || win.minimized) continue;
            if (win.get_window_type() !== Meta.WindowType.NORMAL) continue;

            if (win.is_fullscreen()) {
                hasFullscreen = true;
            }
            const isMax =
                typeof win.is_maximized === 'function'
                    ? win.is_maximized()
                    : win.get_maximized() === Meta.MaximizeFlags.BOTH;
            if (isMax) {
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
            // Daemon may not be running yet
        }
    }
}
