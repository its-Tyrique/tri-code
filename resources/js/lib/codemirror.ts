// CodeMirror 6 for the Editor Window: the extensions every file gets, a theme and syntax colours
// drawn from the app's CSS tokens (so it follows the Theme with no JS), and main's built-in
// languages, each loaded when a file of its type first opens.

import { closeBrackets, closeBracketsKeymap } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap, indentWithTab, toggleComment } from '@codemirror/commands';
import {
    bracketMatching,
    foldGutter,
    foldKeymap,
    HighlightStyle,
    indentOnInput,
    LanguageDescription,
    LanguageSupport,
    StreamLanguage,
    type StreamParser,
    syntaxHighlighting,
} from '@codemirror/language';
import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
import { EditorState, type Extension } from '@codemirror/state';
import {
    drawSelection,
    EditorView,
    highlightActiveLine,
    highlightActiveLineGutter,
    highlightSpecialChars,
    keymap,
    lineNumbers,
} from '@codemirror/view';
import { tags as t } from '@lezer/highlight';

/** The look, as DESIGN.md's Editor Window draws it: plain CSS on the app's tokens. */
const theme = EditorView.theme({
    '&': { height: '100%', color: 'var(--foreground)', backgroundColor: 'var(--background)', fontSize: '13px' },
    '&.cm-focused': { outline: 'none' },
    '.cm-scroller': { fontFamily: 'var(--code-font)', lineHeight: '19px' },
    '.cm-content': { caretColor: 'var(--primary)', padding: '6px 0 14px' },
    '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--primary)', borderLeftWidth: '2px' },
    '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, ::selection': {
        backgroundColor: 'color-mix(in srgb, var(--primary) 26%, transparent) !important',
    },
    '.cm-gutters': {
        backgroundColor: 'var(--background)',
        color: 'color-mix(in srgb, var(--muted-foreground) 70%, transparent)',
        border: 'none',
    },
    '.cm-lineNumbers .cm-gutterElement': { padding: '0 10px 0 12px', minWidth: '40px' },
    '.cm-activeLine': { backgroundColor: 'color-mix(in srgb, var(--primary) 7%, transparent)' },
    '.cm-activeLineGutter': { backgroundColor: 'transparent', color: 'var(--foreground)' },
    '.cm-foldGutter .cm-gutterElement': { color: 'var(--muted-foreground)', padding: '0 4px' },
    '.cm-foldPlaceholder': {
        backgroundColor: 'var(--card)',
        border: '1px solid var(--border)',
        color: 'var(--muted-foreground)',
    },
    '.cm-matchingBracket': {
        backgroundColor: 'color-mix(in srgb, var(--primary) 20%, transparent)',
        outline: '1px solid color-mix(in srgb, var(--primary) 50%, transparent)',
    },
    '.cm-nonmatchingBracket': { color: 'var(--destructive)' },
    '.cm-selectionMatch': { backgroundColor: 'color-mix(in srgb, var(--warning) 18%, transparent)' },
    '.cm-searchMatch': {
        backgroundColor: 'color-mix(in srgb, var(--warning) 28%, transparent)',
        outline: '1px solid color-mix(in srgb, var(--warning) 55%, transparent)',
    },
    '.cm-searchMatch-selected': { backgroundColor: 'color-mix(in srgb, var(--primary) 35%, transparent)' },
    '.cm-panels': { backgroundColor: 'var(--card)', color: 'var(--foreground)' },
    '.cm-panels.cm-panels-top': { borderBottom: '1px solid var(--border)' },
    '.cm-panels.cm-panels-bottom': { borderTop: '1px solid var(--border)' },
    '.cm-panel.cm-search': { fontFamily: 'var(--font-sans)', fontSize: '12px', padding: '4px 8px' },
    '.cm-panel.cm-search input, .cm-panel.cm-search button': { fontFamily: 'inherit', fontSize: '12px' },
    '.cm-textfield': {
        backgroundColor: 'var(--background)',
        border: '1px solid var(--border)',
        borderRadius: '4px',
        color: 'var(--foreground)',
    },
    '.cm-button': {
        backgroundImage: 'none',
        backgroundColor: 'var(--card)',
        border: '1px solid var(--border)',
        borderRadius: '4px',
        color: 'var(--foreground)',
    },
    '.cm-tooltip': {
        backgroundColor: 'var(--popover)',
        border: '1px solid var(--border)',
        borderRadius: '6px',
        color: 'var(--popover-foreground)',
    },
    '.cm-specialChar': { color: 'var(--destructive)' },
});

/** DESIGN.md's syntax colours: keywords violet, strings success, functions primary, types and
 * constants aqua, numbers #ff9e64 (a Project colour), comments muted and italic. */
const highlight = HighlightStyle.define([
    {
        tag: [t.keyword, t.modifier, t.controlKeyword, t.operatorKeyword, t.definitionKeyword, t.moduleKeyword],
        color: 'var(--violet)',
    },
    { tag: [t.string, t.special(t.string), t.regexp, t.character], color: 'var(--success)' },
    {
        tag: [t.comment, t.lineComment, t.blockComment, t.docComment],
        color: 'var(--muted-foreground)',
        fontStyle: 'italic',
    },
    { tag: [t.number, t.unit], color: '#ff9e64' },
    { tag: [t.function(t.variableName), t.function(t.propertyName), t.macroName], color: 'var(--primary)' },
    {
        tag: [t.typeName, t.className, t.namespace, t.tagName, t.bool, t.null, t.atom, t.constant(t.variableName)],
        color: 'var(--aqua)',
    },
    { tag: [t.attributeName, t.labelName], color: 'color-mix(in srgb, var(--primary) 60%, var(--foreground))' },
    { tag: t.heading, color: 'var(--primary)', fontWeight: '700' },
    { tag: t.emphasis, fontStyle: 'italic' },
    { tag: t.strong, fontWeight: '700' },
    { tag: t.link, color: 'var(--primary)', textDecoration: 'underline' },
    { tag: t.invalid, color: 'var(--destructive)' },
]);

const legacy = (load: () => Promise<StreamParser<unknown>>) => async () =>
    new LanguageSupport(StreamLanguage.define(await load()));

/** Main's built-in languages, by extension or whole file name. */
export const languages = [
    LanguageDescription.of({
        name: 'TypeScript',
        extensions: ['ts', 'mts', 'cts'],
        load: () => import('@codemirror/lang-javascript').then((m) => m.javascript({ typescript: true })),
    }),
    LanguageDescription.of({
        name: 'TSX',
        extensions: ['tsx'],
        load: () => import('@codemirror/lang-javascript').then((m) => m.javascript({ typescript: true, jsx: true })),
    }),
    LanguageDescription.of({
        name: 'JavaScript',
        extensions: ['js', 'mjs', 'cjs'],
        load: () => import('@codemirror/lang-javascript').then((m) => m.javascript()),
    }),
    LanguageDescription.of({
        name: 'JSX',
        extensions: ['jsx'],
        load: () => import('@codemirror/lang-javascript').then((m) => m.javascript({ jsx: true })),
    }),
    LanguageDescription.of({
        name: 'JSON',
        extensions: ['json', 'jsonc', 'json5'],
        filename: /^\.(babelrc|prettierrc|eslintrc)$/,
        load: () => import('@codemirror/lang-json').then((m) => m.json()),
    }),
    LanguageDescription.of({
        name: 'CSS',
        extensions: ['css', 'scss', 'less'],
        load: () => import('@codemirror/lang-css').then((m) => m.css()),
    }),
    LanguageDescription.of({
        name: 'HTML',
        extensions: ['html', 'htm', 'svelte', 'vue'],
        load: () => import('@codemirror/lang-html').then((m) => m.html()),
    }),
    LanguageDescription.of({
        name: 'XML',
        extensions: ['xml', 'svg', 'plist', 'xaml', 'csproj'],
        load: () => import('@codemirror/lang-xml').then((m) => m.xml()),
    }),
    LanguageDescription.of({
        name: 'Markdown',
        extensions: ['md', 'markdown', 'mdx'],
        load: () => import('@codemirror/lang-markdown').then((m) => m.markdown()),
    }),
    LanguageDescription.of({
        name: 'Rust',
        extensions: ['rs'],
        load: () => import('@codemirror/lang-rust').then((m) => m.rust()),
    }),
    LanguageDescription.of({
        name: 'Python',
        extensions: ['py', 'pyi'],
        load: () => import('@codemirror/lang-python').then((m) => m.python()),
    }),
    LanguageDescription.of({
        name: 'Go',
        extensions: ['go'],
        load: () => import('@codemirror/lang-go').then((m) => m.go()),
    }),
    LanguageDescription.of({
        name: 'YAML',
        extensions: ['yaml', 'yml'],
        load: () => import('@codemirror/lang-yaml').then((m) => m.yaml()),
    }),
    LanguageDescription.of({
        name: 'SQL',
        extensions: ['sql'],
        load: () => import('@codemirror/lang-sql').then((m) => m.sql()),
    }),
    LanguageDescription.of({
        name: 'TOML',
        extensions: ['toml'],
        filename: /^Cargo\.lock$/,
        load: legacy(() => import('@codemirror/legacy-modes/mode/toml').then((m) => m.toml)),
    }),
    LanguageDescription.of({
        name: 'Shell',
        extensions: ['sh', 'bash', 'zsh'],
        filename: /^\.(bashrc|zshrc|profile|envrc)$/,
        load: legacy(() => import('@codemirror/legacy-modes/mode/shell').then((m) => m.shell)),
    }),
    LanguageDescription.of({
        name: 'PowerShell',
        extensions: ['ps1', 'psm1'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/powershell').then((m) => m.powerShell)),
    }),
    LanguageDescription.of({
        name: 'Dockerfile',
        filename: /^(Dockerfile|Containerfile)(\..*)?$/,
        load: legacy(() => import('@codemirror/legacy-modes/mode/dockerfile').then((m) => m.dockerFile)),
    }),
    LanguageDescription.of({
        name: 'Lua',
        extensions: ['lua'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/lua').then((m) => m.lua)),
    }),
    LanguageDescription.of({
        name: 'Ruby',
        extensions: ['rb'],
        filename: /^(Gemfile|Rakefile)$/,
        load: legacy(() => import('@codemirror/legacy-modes/mode/ruby').then((m) => m.ruby)),
    }),
    LanguageDescription.of({
        name: 'Swift',
        extensions: ['swift'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/swift').then((m) => m.swift)),
    }),
    LanguageDescription.of({
        name: 'C',
        extensions: ['c', 'h'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.c)),
    }),
    LanguageDescription.of({
        name: 'C++',
        extensions: ['cpp', 'cc', 'cxx', 'hpp', 'hh'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.cpp)),
    }),
    LanguageDescription.of({
        name: 'C#',
        extensions: ['cs'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.csharp)),
    }),
    LanguageDescription.of({
        name: 'Java',
        extensions: ['java'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.java)),
    }),
    LanguageDescription.of({
        name: 'Kotlin',
        extensions: ['kt', 'kts'],
        load: legacy(() => import('@codemirror/legacy-modes/mode/clike').then((m) => m.kotlin)),
    }),
];

/** The language for a file name, if it is one of the built-in ones. */
export function languageOf(name: string): LanguageDescription | null {
    return LanguageDescription.matchFilename(languages, name);
}

/** What every file gets: line numbers, folding, history, search, bracket matching and the theme.
 * `isReadOnly` lets the file be read, searched and selected, never changed. */
export function editorExtensions(isReadOnly: boolean): Extension {
    return [
        lineNumbers(),
        highlightActiveLineGutter(),
        foldGutter(),
        highlightSpecialChars(),
        history(),
        drawSelection(),
        indentOnInput(),
        bracketMatching(),
        closeBrackets(),
        highlightActiveLine(),
        highlightSelectionMatches(),
        search({ top: true }),
        syntaxHighlighting(highlight),
        keymap.of([
            ...closeBracketsKeymap,
            ...defaultKeymap,
            ...searchKeymap,
            ...historyKeymap,
            ...foldKeymap,
            { key: 'Mod-/', run: toggleComment },
            indentWithTab,
        ]),
        theme,
        EditorState.readOnly.of(isReadOnly),
    ];
}
