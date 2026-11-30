// Pont Discord Rich Presence pour Monochrome Desktop.
//
// Ce script est injecté par Tauri dans la fenêtre principale (voir lib.rs,
// `initialization_script`). Il ne modifie pas le code de l'application web :
// il se contente de l'observer (lecteurs audio/vidéo, Media Session, titre de
// la page) et de transmettre le morceau en cours aux commandes Rust
// `discord_update_song` et `discord_clear_activity`.
//
// Il n'est pas écrasé par la synchronisation avec le dépôt monochrome :
// le dossier desktop/ n'en fait pas partie.

(() => {
    'use strict';

    const internals = window.__TAURI_INTERNALS__;
    if (!internals || typeof internals.invoke !== 'function') return;

    // Le script peut être exécuté plusieurs fois (rechargement de page).
    if (window.__monochromeDiscordBridge) return;
    window.__monochromeDiscordBridge = true;

    /** Regroupe les événements rapprochés (la Media Session est vidée puis remplie). */
    const DEBOUNCE_MS = 400;
    /** Vérification périodique : changement de morceau sans événement, seek. */
    const CHECK_MS = 5000;
    /** Écart de position (secondes) au-delà duquel on considère qu'il y a eu un seek. */
    const SEEK_THRESHOLD_S = 3;

    let timer = 0;
    /** @type {{ key: string, position: number, at: number } | null} */
    let lastSent = null;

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

    /** Plus grande pochette annoncée par la Media Session, en https seulement. */
    function pickArtwork(artwork) {
        let best = '';
        let bestWidth = -1;

        for (const item of artwork || []) {
            if (!item || typeof item.src !== 'string' || !item.src.startsWith('https://')) continue;

            const width = parseInt(String(item.sizes || '').split('x')[0], 10) || 0;
            if (width > bestWidth) {
                best = item.src;
                bestWidth = width;
            }
        }

        return best;
    }

    /** Titre, artiste et pochette du morceau, ou null si on ne sait pas. */
    function readTrack() {
        const meta = navigator.mediaSession && navigator.mediaSession.metadata;

        let title = meta && meta.title ? String(meta.title) : '';
        let artist = meta && meta.artist ? String(meta.artist) : '';
        const artwork = meta ? pickArtwork(meta.artwork) : '';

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

        return { title, artist, artwork };
    }

    function snapshot() {
        const element = activeElement();
        if (!element || !(element.currentSrc || element.src)) return null;

        const track = readTrack();
        if (!track) return null;

        return {
            ...track,
            playing: !element.paused && !element.ended,
            position: Math.max(0, element.currentTime || 0),
            duration: Number.isFinite(element.duration) ? element.duration : 0,
        };
    }

    /** Envoie l'état à Rust seulement s'il a changé. */
    function sync() {
        const current = snapshot();

        if (!current) {
            if (lastSent) {
                lastSent = null;
                invoke('discord_clear_activity', {});
            }
            return;
        }

        const key = [current.title, current.artist, current.artwork, current.playing, Math.round(current.duration)].join('\u0001');
        const now = Date.now();

        if (lastSent && lastSent.key === key) {
            // Même morceau, même état : on ne renvoie que si la position a sauté (seek).
            if (!current.playing) return;

            const expected = lastSent.position + (now - lastSent.at) / 1000;
            if (Math.abs(current.position - expected) < SEEK_THRESHOLD_S) return;
        }

        lastSent = { key, position: current.position, at: now };

        invoke('discord_update_song', {
            title: current.title,
            artist: current.artist,
            artwork: current.artwork,
            position: current.position,
            duration: current.duration,
            playing: current.playing,
        });
    }

    function schedule() {
        clearTimeout(timer);
        timer = setTimeout(sync, DEBOUNCE_MS);
    }

    // Les événements média ne remontent pas, mais la phase de capture les
    // intercepte sur document, quel que soit l'élément qui les émet.
    for (const name of ['play', 'playing', 'pause', 'ended', 'seeked', 'emptied', 'loadedmetadata', 'durationchange']) {
        document.addEventListener(name, schedule, true);
    }

    setInterval(sync, CHECK_MS);
})();
