// Lints .svelte files only: Vite Plus (`vp check`) lints and formats everything else but skips Svelte.
import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import globals from 'globals';
import ts from 'typescript-eslint';
import svelteConfig from './svelte.config.js';

export default ts.config(js.configs.recommended, ...ts.configs.recommended, ...svelte.configs.recommended, {
    files: ['**/*.svelte', '**/*.svelte.ts'],
    languageOptions: {
        globals: globals.browser,
        parserOptions: {
            projectService: true,
            extraFileExtensions: ['.svelte'],
            parser: ts.parser,
            svelteConfig,
        },
    },
});
