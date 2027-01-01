import './app.css';
import { mount } from 'svelte';
import { themeEngine } from './lib/theme/store.svelte';
import App from './App.svelte';

if (/android/i.test(navigator.userAgent)) {
  document.documentElement.classList.add('is-android');
}

themeEngine.init();

mount(App, {
  target: document.getElementById('app')!,
});
