// Connexion par le navigateur du système pour Monochrome Desktop.
//
// Injecté par Tauri dans la fenêtre principale (voir lib.rs et auth.rs).
// Google refuse la connexion dans une fenêtre intégrée à une application ;
// on réutilise donc le mécanisme « natif » de l'app mobile de Monochrome :
//
// 1. quand l'app demande au serveur l'adresse de connexion
//    (`POST .../api/auth/sign-in/social`), on modifie la requête pour que le
//    serveur renvoie vers `.../api/native/oauth/callback` (puis vers
//    `monochrome://auth-callback`) au lieu de revenir dans la page, et on
//    lui demande l'adresse sans redirection ;
// 2. l'adresse du fournisseur (Google, GitHub, Discord) est ouverte dans le
//    navigateur du système par Rust (`desktop_begin_login`) ;
// 3. au retour, Rust appelle `window.__monochromeDesktop.authCallback(url)` :
//    on enregistre le jeton comme le fait l'app mobile, puis on recharge.
//
// Le code de l'application web n'est pas modifié. Si le réglage « Sign in via
// system browser » du tray est décoché, tout passe comme avant.
//
// Il n'est pas écrasé par la synchronisation avec le dépôt monochrome :
// le dossier desktop/ n'en fait pas partie.

(() => {
    'use strict';

    const internals = window.__TAURI_INTERNALS__;
    if (!internals || typeof internals.invoke !== 'function') return;

    // Le script peut être exécuté plusieurs fois (rechargement de page).
    if (window.__monochromeAuthBridge) return;
    window.__monochromeAuthBridge = true;

    const SIGN_IN_PATH = '/api/auth/sign-in/social';
    const NATIVE_CALLBACK_PATH = '/api/native/oauth/callback';
    // Même clé que js/accounts/auth.js (LEGACY_AUTH_TOKEN_KEY).
    const AUTH_TOKEN_KEY = 'monochrome-auth-token';

    const desktop = (window.__monochromeDesktop = window.__monochromeDesktop || {});
    const originalFetch = window.fetch.bind(window);

    function call(command, args) {
        return Promise.resolve(internals.invoke(command, args));
    }

    function jsonResponse(body, status) {
        return new Response(JSON.stringify(body), {
            status,
            headers: { 'Content-Type': 'application/json' },
        });
    }

    /** Adresse et méthode de la requête, ou null si on ne sait pas les lire. */
    function describeRequest(input, init) {
        try {
            const href = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
            const method = String((init && init.method) || (input && input.method) || 'GET').toUpperCase();
            return { url: new URL(href, window.location.href), method };
        } catch {
            return null;
        }
    }

    /**
     * Remplace la connexion « dans la page » par une connexion dans le
     * navigateur du système. Rend la réponse à fournir à l'application, ou
     * null pour laisser passer la requête telle quelle.
     */
    async function signInWithSystemBrowser(request, init) {
        if (!init || typeof init.body !== 'string') return null;

        let payload;
        try {
            payload = JSON.parse(init.body);
        } catch {
            return null;
        }
        if (!payload || typeof payload.provider !== 'string') return null;

        // Réglage du tray : s'il est décoché, on ne touche à rien.
        if (!(await call('desktop_login_via_browser'))) return null;

        const callbackURL = request.url.origin + NATIVE_CALLBACK_PATH;
        const body = JSON.stringify({
            ...payload,
            callbackURL,
            errorCallbackURL: callbackURL,
            disableRedirect: true,
        });

        const response = await originalFetch(request.url.href, { ...init, body });
        const data = await response
            .clone()
            .json()
            .catch(() => null);
        const oauthUrl = data && (data.url || (data.data && data.data.url));

        // Refus du serveur : l'application affichera l'erreur comme d'habitude.
        if (!response.ok || typeof oauthUrl !== 'string' || !/^https:\/\//i.test(oauthUrl)) {
            return response;
        }

        try {
            await call('desktop_begin_login', { url: oauthUrl });
        } catch (error) {
            return jsonResponse({ message: String((error && error.message) || error) }, 500);
        }

        // « redirect: false » : l'application ne redirige pas la fenêtre.
        return jsonResponse({ ...data, redirect: false }, 200);
    }

    window.fetch = async function monochromeDesktopFetch(input, init) {
        const request = describeRequest(input, init);

        if (request && request.method === 'POST' && request.url.pathname.endsWith(SIGN_IN_PATH)) {
            try {
                const replacement = await signInWithSystemBrowser(request, init);
                if (replacement) return replacement;
            } catch (error) {
                console.warn('Connexion par le navigateur du système impossible, repli sur la méthode d\'origine :', error);
            }
        }

        return originalFetch(input, init);
    };

    /** Retour de la connexion : appelée par Rust avec l'adresse monochrome://auth-callback?... */
    desktop.authCallback = (urlString) => {
        let url;
        try {
            url = new URL(urlString);
        } catch {
            return;
        }

        let params = new URLSearchParams(url.search);
        if (!params.size && url.hash.startsWith('#')) {
            params = new URLSearchParams(url.hash.slice(1));
        }

        if (params.has('error')) {
            const description = params.get('error_description');
            const error = params.get('error') || 'unknown_error';
            alert(`Login failed: ${description ? `${error}: ${description}` : error}`);
            return;
        }

        const secret = params.get('secret');
        if (!secret) return;

        localStorage.setItem(AUTH_TOKEN_KEY, secret);
        window.location.reload();
    };
})();
