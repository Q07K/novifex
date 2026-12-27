import './tokens.css'
import './style.css'
import './layout/spread.css'
import { createApp } from 'vue'
import App from './App.vue'
import Waiting from './layout/Waiting.vue'
import { focusOnClick } from './ui/click-focus.js'

// An artifact could load this page inside itself to borrow its rights. Then nothing starts.
if (window.top === window) {
  focusOnClick()
  createApp(location.search === '?waiting' ? Waiting : App).mount('#app')
}
