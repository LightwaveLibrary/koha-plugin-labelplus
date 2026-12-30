import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';
import { load } from './engine.js';

const target = document.getElementById('app');
load().then(
  () => { target.textContent = ''; mount(App, { target }); },
  (e) => { console.error(e); target.firstElementChild.textContent = /content security/i.test(e.message)
    ? 'Koha’s content security policy is blocking Label Plus. Ask your Koha administrator to add \'wasm-unsafe-eval\' to script-src in the staff csp_header_value, in koha-conf.xml.'
    : `Label Plus could not start in this browser. ${e.message ?? e}`; },
);
