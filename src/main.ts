import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';

if (/android/i.test(navigator.userAgent)) {
  document.documentElement.classList.add('is-android');
}

mount(App, {
  target: document.getElementById('app')!,
});
