// Plugin Vite propre à l'application desktop.
//
// Actif seulement pour le build Tauri (voir vite.config.js). Le dossier
// desktop/ n'est pas écrasé par la synchronisation avec le dépôt monochrome :
// index.html et styles.css, eux, le sont, d'où ce plugin qui transforme la
// page au moment du build au lieu de la modifier.
//
// Rôle : embarquer la police Inter dans l'application, au lieu de la
// télécharger chez Google à chaque lancement.
//
// - les liens vers Google Fonts (Inter et les 23 familles Noto Sans) sont
//   retirés de la page. Les caractères non latins (japonais, arabe, thaï...)
//   s'affichent avec les polices du système, déjà dans la pile de polices de
//   styles.css (`system-ui`, `Segoe UI`...). Le choix d'une police Google dans
//   les réglages de l'app continue de fonctionner (il charge la police à la
//   demande) ;
// - Inter est servie depuis le paquet `@fontsource-variable/inter`, sous le
//   nom « Inter » que styles.css demande déjà : rien d'autre à changer. Une
//   seule police variable couvre toutes les graisses (100 à 900).

import fs from 'node:fs';
import { createRequire } from 'node:module';

const FONTS_ID = 'virtual:desktop-fonts';
const RESOLVED_FONTS_ID = '\0' + FONTS_ID;

const INTER_PACKAGE = '@fontsource-variable/inter';

/**
 * Sous-ensembles de la police : nom de fichier, puis plage Unicode couverte.
 * Valeurs de @fontsource-variable/inter 5.3.0 (wght.css). Le navigateur ne
 * charge un sous-ensemble que si la page contient un de ses caractères.
 */
const INTER_SUBSETS = [
    ['cyrillic-ext', 'U+0460-052F,U+1C80-1C8A,U+20B4,U+2DE0-2DFF,U+A640-A69F,U+FE2E-FE2F'],
    ['cyrillic', 'U+0301,U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116'],
    ['greek-ext', 'U+1F00-1FFF'],
    ['greek', 'U+0370-0377,U+037A-037F,U+0384-038A,U+038C,U+038E-03A1,U+03A3-03FF'],
    [
        'vietnamese',
        'U+0102-0103,U+0110-0111,U+0128-0129,U+0168-0169,U+01A0-01A1,U+01AF-01B0,U+0300-0301,U+0303-0304,U+0308-0309,U+0323,U+0329,U+1EA0-1EF9,U+20AB',
    ],
    [
        'latin-ext',
        'U+0100-02BA,U+02BD-02C5,U+02C7-02CC,U+02CE-02D7,U+02DD-02FF,U+0304,U+0308,U+0329,U+1D00-1DBF,U+1E00-1E9F,U+1EF2-1EFF,U+2020,U+20A0-20AB,U+20AD-20C0,U+2113,U+2C60-2C7F,U+A720-A7FF',
    ],
    [
        'latin',
        'U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD',
    ],
];

/** Module virtuel : déclare les @font-face d'Inter, avec les URL finales des fichiers. */
function fontsModule() {
    const imports = INTER_SUBSETS.map(
        ([name], index) => `import font${index} from '${INTER_PACKAGE}/files/inter-${name}-wght-normal.woff2?url';`
    );

    const faces = INTER_SUBSETS.map(
        ([, range], index) =>
            `    '@font-face{font-family:"Inter";font-style:normal;font-display:swap;font-weight:100 900;` +
            `src:url(' + font${index} + ') format("woff2-variations");unicode-range:${range}}',`
    );

    return [
        ...imports,
        '',
        'const style = document.createElement("style");',
        'style.id = "desktop-inter-font";',
        'style.textContent = [',
        ...faces,
        '].join("\\n");',
        'document.head.prepend(style);',
    ].join('\n');
}

export default function desktopPlugin() {
    return {
        name: 'monochrome-desktop',

        resolveId(id) {
            return id === FONTS_ID ? RESOLVED_FONTS_ID : null;
        },

        load(id) {
            return id === RESOLVED_FONTS_ID ? fontsModule() : null;
        },

        transformIndexHtml: {
            // Avant que Vite ne lise la page : le script ajouté est ainsi
            // traité comme n'importe quel script du projet.
            order: 'pre',
            handler(html) {
                const withoutGoogleFonts = html
                    // Versions <noscript> des feuilles de style Google.
                    .replace(/<noscript>\s*(?:<link\b[^>]*fonts\.googleapis\.com[^>]*>\s*)+<\/noscript>\s*/g, '')
                    // preconnect, preload et feuilles de style (Inter et Noto Sans).
                    .replace(/<link\b[^>]*fonts\.(?:googleapis|gstatic)\.com[^>]*>\s*/g, '');

                return withoutGoogleFonts.replace(
                    '</head>',
                    `        <script type="module">import '${FONTS_ID}';</script>\n    </head>`
                );
            },
        },

        // La licence d'Inter (SIL OFL 1.1) doit accompagner la police.
        generateBundle() {
            try {
                const licensePath = createRequire(import.meta.url).resolve(`${INTER_PACKAGE}/LICENSE`);

                this.emitFile({
                    type: 'asset',
                    fileName: 'licenses/Inter-OFL.txt',
                    source: fs.readFileSync(licensePath),
                });
            } catch (error) {
                this.warn(`Licence d'Inter introuvable : ${error.message}`);
            }
        },
    };
}
