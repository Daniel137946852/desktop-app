// Pont lecture <-> zone de notification pour Monochrome Desktop.
//
// Injecté par Tauri dans la fenêtre principale (voir lib.rs). Il fait deux
// choses, sans modifier le code de l'application web :
//
// 1. il expose `window.__monochromeDesktop.media(action)`, appelée par Rust
//    (menu du tray, touches multimédia) : « playpause », « next » ou
//    « previous ». Il clique sur les vrais boutons du lecteur, donc le
//    comportement est exactement celui d'un clic de l'utilisateur ;
// 2. il signale à Rust le morceau en cours (commande `desktop_now_playing`)
//    pour le menu et l'infobulle du tray, et pour savoir quand prendre les
//    touches multimédia au système.
//
// Il n'est pas écrasé par la synchronisation avec le dépôt monochrome :
// le dossier desktop/ n'en fait pas partie.

(() => {
    'use strict';

    const internals = window.__TAURI_INTERNALS__;
    if (!internals || typeof internals.invoke !== 'function') return;

    // Le script peut être exécuté plusieurs fois (rechargement de page).
    if (window.__monochromeMediaBridge) return;
    window.__monochromeMediaBridge = true;

    const DEBOUNCE_MS = 400;
    const CHECK_MS = 5000;

    const desktop = (window.__monochromeDesktop = window.__monochromeDesktop || {});

    function invoke(command, args) {
        try {
            return Promise.resolve(internals.invoke(command, args)).catch(() => {});
        } catch {
            return Promise.resolve();
        }
    }

    function activeElement() {
        const video = document.getElementById('video-player');
        if (video && !video.paused && !video.ended) return video;
        return document.getElementById('audio-player');
    }

    function click(element) {
        if (!element) return false;
        element.click();
        return true;
    }

    // --- 1. Commandes reçues de Rust -------------------------------------

    desktop.media = (action) => {
        if (action === 'next') {
            click(document.getElementById('next-btn'));
        } else if (action === 'previous') {
            click(document.getElementById('prev-btn'));
        } else if (action === 'playpause') {
            const button =
                document.querySelector('.player-controls .play-pause-btn') ||
                document.querySelector('.play-pause-btn');

            if (click(button)) return;

            // Repli si l'interface a changé : on agit sur le lecteur lui-même.
            const element = activeElement();
            if (!element) return;
            if (element.paused) {
                element.play().catch(() => {});
            } else {
                element.pause();
            }
        }
    };

    // --- 2. Morceau en cours, envoyé à Rust ------------------------------

    /** Titre et artiste du morceau, ou null si rien n'est chargé. */
    function readTrack() {
        const element = activeElement();
        if (!element || !(element.currentSrc || element.src)) return null;

        const meta = navigator.mediaSession && navigator.mediaSession.metadata;

        let title = meta && meta.title ? String(meta.title) : '';
        let artist = meta && meta.artist ? String(meta.artist) : '';

        // Repli : le titre de la page est « Titre • Artistes » pendant la lecture.
        if (!title) {
            const separator = document.title.indexOf(' • ');
            if (separator > 0) {
                title = document.title.slice(0, separator);
                artist = artist || document.title.slice(separator + 3);
            }
        }

        if (!title || title === 'Unknown Title') return null;
        if (artist === 'Unknown Artist') artist = '';

        return { title, artist, playing: !element.paused && !element.ended };
    }

    let timer = 0;
    let lastKey = null;

    function sync() {
        const track = readTrack() || { title: '', artist: '', playing: false };
        const key = [track.title, track.artist, track.playing].join('\u0001');

        if (key === lastKey) return;
        lastKey = key;

        invoke('desktop_now_playing', {
            title: track.title,
            artist: track.artist,
            playing: track.playing,
        });
    }

    function schedule() {
        clearTimeout(timer);
        timer = setTimeout(sync, DEBOUNCE_MS);
    }

    // Les événements média ne remontent pas, mais la phase de capture les
    // intercepte sur document, quel que soit l'élément qui les émet.
    for (const name of ['play', 'playing', 'pause', 'ended', 'emptied', 'loadedmetadata']) {
        document.addEventListener(name, schedule, true);
    }

    setInterval(sync, CHECK_MS);
})();
